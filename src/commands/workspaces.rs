//! Top-level `workspaces` (alias `workspace`) and `scopes` (alias `scope`) planning and
//! dispatch.
//!
//! Workspaces are cross-product across AI Gateway and Red Team. The official AIRS
//! Workspace Service (`/airs/workspace/v1`, via [`scm::airs::gateway::WorkspaceServiceClient`])
//! is the primary control plane for `airs workspaces list|get|create|update`. The Gateway
//! data and admin planes (`/ai_gw/v2`, `/ai_gw/admin/v2`) remain directly accessible via
//! `--plane data|admin`, `--all`, `--status`, `archive`, or Gateway-only settings flags
//! (`--icon`, `--users`, `--defaults`, `--metadata`, `--usage-limits`, `--rate-limits`).

use super::gateway::{GwPlan, WorkspaceList};
use super::gateway_writes::attempt;
use super::{Invocation, Plan};
use crate::cli::{
    ScopesCommand, ScopesGroup, WorkspaceCreateArgs, WorkspaceGetArgs, WorkspaceListArgs,
    WorkspaceUpdateArgs, WorkspacesCommand, WorkspacesGroup,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, TOKEN_BUDGET, WorkspaceClients};
use crate::error::{CliError, InterruptContext};
use crate::gateway::provision::{self, Hints};
use crate::gateway::{self, GwPlane, MAX_SAFE_INTEGER, views, withhold};
use crate::json::OValue;
use crate::output::{self, Format, terminal_safe};
use crate::store::PROGRAM;
use crate::writes::Lines;
use scm::airs::gateway::WorkspaceServiceListOptions;
use scm::airs::gateway::models::official::{
    CreateWorkspaceRequest, UpdateWorkspaceRequest, Workspace,
};
use scm::data::{Nullable, Patch};
use scm::shared::iam::models::IamScopeCreateInput;
use scm::validation::Mode;
use serde_json::{Value, json};

/// A validated top-level `workspaces` plan targeting the official Workspace Service.
///
/// Gateway-plane workspace commands (`--plane data|admin`, `--all`, `--status`,
/// `archive`, or Gateway-only settings flags) and `scopes` commands reuse [`GwPlan`].
#[derive(Clone, Debug, PartialEq)]
pub enum WorkspacePlan {
    List {
        limit: Option<u32>,
        offset: Option<u64>,
        name: Option<String>,
        exact_name: Option<String>,
        format: Option<Format>,
    },
    Get {
        reference: String,
        format: Option<Format>,
    },
    Create {
        name: String,
        description: Option<String>,
        scope: Option<String>,
        existing: bool,
        warnings: Vec<String>,
        format: Option<Format>,
    },
    Update {
        reference: String,
        name: Option<String>,
        description: DescriptionPatch,
        format: Option<Format>,
    },
}

/// How `workspaces update` changes a Workspace Service description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DescriptionPatch {
    Keep,
    Set(String),
    Clear,
}

impl WorkspacePlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::List { .. } | Self::Get { .. } => InterruptContext::NoDataWritten,
            Self::Create { .. } | Self::Update { .. } => InterruptContext::NothingChanged,
        }
    }

    pub fn debug_policy(&self) -> crate::debug::DebugPolicy {
        crate::debug::DebugPolicy::Log
    }
}

/// Plane selection for top-level `airs workspaces`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopPlane {
    Service,
    Data,
    Admin,
}

fn parse_plane(value: Option<&String>, allow_data: bool) -> Result<Option<TopPlane>, CliError> {
    match value.map(String::as_str) {
        None => Ok(None),
        Some("service") => Ok(Some(TopPlane::Service)),
        Some("admin") => Ok(Some(TopPlane::Admin)),
        Some("data") if allow_data => Ok(Some(TopPlane::Data)),
        Some(other) => {
            let valid = if allow_data {
                "service, data, admin"
            } else {
                "service, admin"
            };
            Err(CliError::usage(format!(
                "Invalid --plane '{}'. Valid planes: {valid}",
                gateway::shown(other)
            )))
        }
    }
}

fn has_gateway_create_fields(args: &WorkspaceCreateArgs) -> bool {
    args.icon.is_some()
        || args.users.is_some()
        || args.fields.defaults.is_some()
        || args.fields.metadata.is_some()
        || args.fields.usage_limits.is_some()
        || args.fields.rate_limits.is_some()
}

fn has_gateway_update_fields(args: &WorkspaceUpdateArgs) -> bool {
    args.icon.is_some()
        || args.fields.defaults.is_some()
        || args.fields.metadata.is_some()
        || args.fields.usage_limits.is_some()
        || args.fields.rate_limits.is_some()
}

fn has_service_list_filters(args: &WorkspaceListArgs) -> bool {
    args.limit.is_some()
        || args.offset.is_some()
        || args.name.is_some()
        || args.exact_name.is_some()
}

/// Plan top-level `airs workspaces ...`.
pub fn plan(group: &WorkspacesGroup, explicit: Option<&str>) -> Result<Plan, CliError> {
    let format = output::validate_explicit(explicit)?;
    let Some(command) = &group.command else {
        return Ok(Plan::GroupHelp(&["workspaces"]));
    };
    match command {
        WorkspacesCommand::List(args) => plan_list(args, format),
        WorkspacesCommand::Get(args) => plan_get(args, format),
        WorkspacesCommand::Create(args) => plan_create(args, format),
        WorkspacesCommand::Update(args) => plan_update(args, format),
        WorkspacesCommand::Archive(args) | WorkspacesCommand::Delete(args) => {
            gateway::check_resolved_ref("<ref>", &args.reference)?;
            super::write_common::gate_on_terminals(
                args.force,
                &format!("archive workspace {}", args.reference),
            )?;
            Ok(Plan::Gateway(Box::new(GwPlan::WorkspaceArchive {
                reference: args.reference.clone(),
                force: args.force,
                deprecated: matches!(command, WorkspacesCommand::Delete(_)),
            })))
        }
    }
}

/// Plan top-level `airs scopes ...`.
pub fn plan_scopes(group: &ScopesGroup, explicit: Option<&str>) -> Result<Plan, CliError> {
    let format = output::validate_explicit(explicit)?;
    let Some(command) = &group.command else {
        return Ok(Plan::GroupHelp(&["scopes"]));
    };
    let gw_plan = match command {
        ScopesCommand::AccessPolicies(sub) => {
            return super::gateway_access_policies::plan(sub, format);
        }
        ScopesCommand::Assign(args) => GwPlan::AccessPolicy(Box::new(
            super::gateway_access_policies::plan_assign(args, format)?,
        )),
        ScopesCommand::List => GwPlan::ScopesList { format },
        ScopesCommand::Get(args) => {
            gateway::check_scope_name(&args.name)?;
            GwPlan::ScopesGet {
                name: args.name.clone(),
                format,
            }
        }
        ScopesCommand::Create(args) => {
            gateway::check_scope_name(&args.name)?;
            GwPlan::ScopeCreate {
                name: args.name.clone(),
                description: args.description.clone(),
                format,
            }
        }
        ScopesCommand::Bind(args) => {
            gateway::check_scope_name(&args.name)?;
            gateway::check_resolved_ref("--workspace", &args.workspace)?;
            GwPlan::ScopeBind {
                name: args.name.clone(),
                workspace: args.workspace.clone(),
                format,
            }
        }
        ScopesCommand::Unbind(args) => {
            gateway::check_scope_name(&args.name)?;
            gateway::check_resolved_ref("--workspace", &args.workspace)?;
            GwPlan::ScopeUnbind {
                name: args.name.clone(),
                workspace: args.workspace.clone(),
                format,
            }
        }
        ScopesCommand::Delete(args) => {
            gateway::check_scope_name(&args.name)?;
            super::write_common::gate_on_terminals(
                args.force,
                &format!("delete IAM scope {}", args.name),
            )?;
            GwPlan::ScopeDelete {
                name: args.name.clone(),
                force: args.force,
            }
        }
    };
    Ok(Plan::Gateway(Box::new(gw_plan)))
}

fn plan_list(args: &WorkspaceListArgs, format: Option<Format>) -> Result<Plan, CliError> {
    let selected = parse_plane(args.plane.as_ref(), true)?;
    let status = super::gateway::parse_status(args.status.as_ref())?;
    let wants_gateway =
        matches!(selected, Some(TopPlane::Data | TopPlane::Admin)) || args.all || status.is_some();

    if selected == Some(TopPlane::Service) && (args.all || status.is_some()) {
        return Err(CliError::usage(
            "--status and --all apply to the Gateway plane (--plane admin or --plane data)",
        ));
    }
    if wants_gateway {
        if has_service_list_filters(args) {
            return Err(CliError::usage(
                "--limit, --offset, --name, and --exact-name apply to the Workspace Service (--plane service)",
            ));
        }
        let gw_plane = match selected {
            Some(TopPlane::Data) => Some(GwPlane::Data),
            Some(TopPlane::Admin) => Some(GwPlane::Admin),
            _ => None,
        };
        if args.all && (gw_plane.is_some() || status.is_some()) {
            return Err(CliError::usage(
                "--all already merges admin-plane active + archived; drop --plane/--status",
            ));
        }
        let list = if args.all {
            WorkspaceList::All
        } else {
            WorkspaceList::One {
                plane: gw_plane.unwrap_or(GwPlane::Data),
                status,
            }
        };
        return Ok(Plan::Gateway(Box::new(GwPlan::WorkspacesList {
            list,
            format,
        })));
    }

    let limit = args
        .limit
        .as_deref()
        .map(|value| gateway::paging_integer("--limit", value, 1, 100))
        .transpose()?
        .map(|v| v as u32);
    let offset = args
        .offset
        .as_deref()
        .map(|value| gateway::paging_integer("--offset", value, 0, MAX_SAFE_INTEGER))
        .transpose()?;
    if args.name.is_some() && args.exact_name.is_some() {
        return Err(CliError::usage("Use --name or --exact-name, not both"));
    }
    if let Some(name) = &args.name
        && name.trim().is_empty()
    {
        return Err(CliError::usage("--name cannot be empty"));
    }
    if let Some(exact) = &args.exact_name
        && exact.trim().is_empty()
    {
        return Err(CliError::usage("--exact-name cannot be empty"));
    }
    Ok(Plan::Workspace(Box::new(WorkspacePlan::List {
        limit,
        offset,
        name: args.name.clone(),
        exact_name: args.exact_name.clone(),
        format,
    })))
}

fn plan_get(args: &WorkspaceGetArgs, format: Option<Format>) -> Result<Plan, CliError> {
    let selected = parse_plane(args.plane.as_ref(), true)?;
    match selected {
        Some(TopPlane::Data) => {
            gateway::check_workspace_ref(&args.reference)?;
            Ok(Plan::Gateway(Box::new(GwPlan::WorkspacesGet {
                reference: args.reference.clone(),
                plane: GwPlane::Data,
                format,
            })))
        }
        Some(TopPlane::Admin) => {
            gateway::check_workspace_ref(&args.reference)?;
            Ok(Plan::Gateway(Box::new(GwPlan::WorkspacesGet {
                reference: args.reference.clone(),
                plane: GwPlane::Admin,
                format,
            })))
        }
        None | Some(TopPlane::Service) => {
            gateway::check_resolved_ref("<ref>", &args.reference)?;
            Ok(Plan::Workspace(Box::new(WorkspacePlan::Get {
                reference: args.reference.clone(),
                format,
            })))
        }
    }
}

fn plan_create(args: &WorkspaceCreateArgs, format: Option<Format>) -> Result<Plan, CliError> {
    let selected = parse_plane(args.plane.as_ref(), false)?;
    let gw_fields = has_gateway_create_fields(args);
    if selected == Some(TopPlane::Service) && gw_fields {
        return Err(CliError::usage(
            "--icon, --users, --defaults, --metadata, --usage-limits, and --rate-limits require --plane admin",
        ));
    }
    if selected == Some(TopPlane::Admin) || gw_fields {
        let gw_args = crate::cli::GwWorkspaceCreateArgs {
            description: args.description.clone(),
            existing_scope: args.existing_scope,
            icon: args.icon.clone(),
            name: args.name.clone(),
            scope_name: args.scope_name.clone(),
            users: args.users.clone(),
            fields: args.fields.clone(),
        };
        return Ok(Plan::Gateway(Box::new(
            super::gateway::plan_workspace_create(&gw_args, format)?,
        )));
    }
    if args.existing_scope && args.scope_name.is_none() {
        return Err(CliError::usage("--existing-scope requires --scope-name"));
    }
    if let Some(scope) = &args.scope_name {
        gateway::check_scope_name(scope)?;
    }
    if args.name.trim().is_empty() {
        return Err(CliError::usage("--name cannot be empty"));
    }
    let scope_placeholder = args
        .scope_name
        .clone()
        .unwrap_or_else(|| "ws_placeholder_aaaaaa".to_owned());
    let mut checked = json!({
        "name": args.name,
        "scope_name": scope_placeholder,
    });
    if let Some(description) = &args.description {
        checked["description"] = Value::String(description.clone());
    }
    crate::gateway::body::validate(
        &checked,
        "POST",
        "/workspaces",
        CreateWorkspaceRequest::parse,
    )?;
    let warnings = args
        .scope_name
        .as_ref()
        .filter(|scope| provision::scope_name_looks_unrelated(&args.name, scope))
        .map(|scope| provision::unrelated_warning(scope, &args.name))
        .into_iter()
        .collect();
    Ok(Plan::Workspace(Box::new(WorkspacePlan::Create {
        name: args.name.clone(),
        description: args.description.clone(),
        scope: args.scope_name.clone(),
        existing: args.existing_scope,
        warnings,
        format,
    })))
}

fn plan_update(args: &WorkspaceUpdateArgs, format: Option<Format>) -> Result<Plan, CliError> {
    let selected = parse_plane(args.plane.as_ref(), false)?;
    let gw_fields = has_gateway_update_fields(args);
    if args.description.is_some() && args.clear_description {
        return Err(CliError::usage(
            "Use --description or --clear-description, not both",
        ));
    }
    if selected == Some(TopPlane::Service) && gw_fields {
        return Err(CliError::usage(
            "--icon, --defaults, --metadata, --usage-limits, and --rate-limits require --plane admin",
        ));
    }
    if selected == Some(TopPlane::Admin) || gw_fields {
        if args.clear_description {
            return Err(CliError::usage(
                "--clear-description applies to the Workspace Service (--plane service)",
            ));
        }
        let gw_args = crate::cli::GwWorkspaceUpdateArgs {
            reference: args.reference.clone(),
            description: args.description.clone(),
            force: args.force,
            icon: args.icon.clone(),
            name: args.name.clone(),
            fields: args.fields.clone(),
        };
        return Ok(Plan::Gateway(Box::new(
            super::gateway::plan_workspace_update(&gw_args, format)?,
        )));
    }
    gateway::check_resolved_ref("<ref>", &args.reference)?;
    let description = if args.clear_description {
        DescriptionPatch::Clear
    } else if let Some(text) = &args.description {
        DescriptionPatch::Set(text.clone())
    } else {
        DescriptionPatch::Keep
    };
    if args.name.is_none() && description == DescriptionPatch::Keep {
        return Err(CliError::usage(
            "Specify at least one of --name, --description, or --clear-description (or Gateway fields for --plane admin)",
        ));
    }
    if let Some(name) = &args.name
        && name.trim().is_empty()
    {
        return Err(CliError::usage("--name cannot be empty"));
    }
    Ok(Plan::Workspace(Box::new(WorkspacePlan::Update {
        reference: args.reference.clone(),
        name: args.name.clone(),
        description,
        format,
    })))
}

/// Dispatch a Workspace Service plan.
pub async fn dispatch(invocation: &mut Invocation, plan: WorkspacePlan) -> Result<(), CliError> {
    match plan {
        WorkspacePlan::List {
            limit,
            offset,
            name,
            exact_name,
            format,
        } => run_list(invocation, limit, offset, name, exact_name, format).await,
        WorkspacePlan::Get { reference, format } => run_get(invocation, &reference, format).await,
        WorkspacePlan::Create {
            name,
            description,
            scope,
            existing,
            warnings,
            format,
        } => {
            run_create(
                invocation,
                &name,
                description.as_deref(),
                scope,
                existing,
                &warnings,
                format,
            )
            .await
        }
        WorkspacePlan::Update {
            reference,
            name,
            description,
            format,
        } => run_update(invocation, &reference, name, description, format).await,
    }
}

async fn connect_service(
    invocation: &mut Invocation,
    explicit: Option<Format>,
) -> Result<(WorkspaceClients, Format), CliError> {
    let (context, format, _) = invocation.gateway_local_context(explicit)?;
    crate::tenant::config::require_management(&context.config, Some(context.name()))?;
    let clients = WorkspaceClients::build(
        &context.config,
        &invocation.session,
        &invocation.secrets,
        invocation.debug.as_ref(),
    )?;
    clients.authenticate(None, TOKEN_BUDGET).await?;
    Ok((clients, format))
}

pub(crate) fn write_options() -> scm::Result<scm::RequestOptions> {
    gateway::sdk_options(SINGLE_REQUEST_BUDGET)?.with_retries(0)
}

pub(crate) fn service_error(invocation: &Invocation, error: &scm::Error) -> CliError {
    invocation.management_error(error, SINGLE_REQUEST_BUDGET)
}

async fn run_list(
    invocation: &mut Invocation,
    limit: Option<u32>,
    offset: Option<u64>,
    name: Option<String>,
    exact_name: Option<String>,
    explicit: Option<Format>,
) -> Result<(), CliError> {
    let (clients, format) = connect_service(invocation, explicit).await?;
    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    let mut query = WorkspaceServiceListOptions::default();
    query.limit = limit;
    query.offset = offset;
    query.name = name;
    query.exact_name = exact_name;
    let answer = clients
        .workspaces
        .list(&query, Some(&options))
        .await
        .map_err(|error| service_error(invocation, &error))?;
    let mut raw = crate::json::model_value(&answer)?;
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    let rows = raw
        .get("workspaces")
        .and_then(OValue::as_array)
        .unwrap_or_default();
    let records: Vec<OValue> = rows.iter().map(views::workspace).collect();
    views::render_workspace_list(&mut invocation.output, &records, format)?;
    if let Some(total) = crate::json::number(&raw, "total_count")
        && total >= 0.0
        && (records.len() as f64) < total
    {
        invocation.output.status(&format!(
            "Showing {} of {} workspaces (use --offset / --limit to paginate)",
            records.len(),
            total as u64
        ));
    }
    Ok(())
}

/// Resolve a Workspace Service reference: UUID directly via `get`, else exact name via `list`.
pub(crate) async fn resolve_service_workspace(
    invocation: &Invocation,
    clients: &WorkspaceClients,
    reference: &str,
) -> Result<Workspace, CliError> {
    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    if gateway::check_uuid("workspaceId", reference).is_ok() {
        return clients
            .workspaces
            .get(reference, Some(&options))
            .await
            .map_err(|error| service_error(invocation, &error));
    }
    let mut query = WorkspaceServiceListOptions::default();
    query.exact_name = Some(reference.to_owned());
    let page = clients
        .workspaces
        .list(&query, Some(&options))
        .await
        .map_err(|error| service_error(invocation, &error))?;
    match page.workspaces.as_slice() {
        [] => Err(CliError::operational(format!(
            "Workspace '{}' was not found",
            gateway::shown(reference)
        ))),
        [one] => Ok(one.clone()),
        many => {
            let ids: Vec<&str> = many.iter().map(|ws| ws.id.as_str()).collect();
            Err(CliError::operational(format!(
                "Multiple workspaces match '{}': {} — pass a workspace UUID",
                gateway::shown(reference),
                ids.join(", ")
            )))
        }
    }
}

async fn run_get(
    invocation: &mut Invocation,
    reference: &str,
    explicit: Option<Format>,
) -> Result<(), CliError> {
    let (clients, format) = connect_service(invocation, explicit).await?;
    let ws = resolve_service_workspace(invocation, &clients, reference).await?;
    let mut raw = crate::json::model_value(&ws)?;
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    views::render_workspace_detail(&mut invocation.output, &views::workspace(&raw), format)
}

/// 3-step Workspace Service creation: IAM scope -> Workspace Service create -> bind IAM scope.
async fn run_create(
    invocation: &mut Invocation,
    name: &str,
    description: Option<&str>,
    scope: Option<String>,
    existing: bool,
    warnings: &[String],
    explicit: Option<Format>,
) -> Result<(), CliError> {
    for warning in warnings {
        invocation.output.warning(warning);
    }
    let scope_name = match scope {
        Some(scope) => scope,
        None => scm::airs::gateway::generate_workspace_scope_name(name).map_err(|_| {
            CliError::operational("AISEC_SDK_ERROR:Could not generate IAM scope name")
        })?,
    };
    let (clients, format) = connect_service(invocation, explicit)
        .await
        .map_err(super::nothing_changed)?;
    let shown_scope = terminal_safe(&scope_name).into_owned();

    // Step 1: create IAM scope (unless --existing-scope).
    let scope_created = if existing {
        false
    } else {
        let input = serde_json::from_value::<IamScopeCreateInput>(json!({
            "name": scope_name,
            "description": description.unwrap_or_default(),
            "resources": [],
        }))
        .map_err(|_| crate::gateway::body::schema_error("POST", "/scopes"))?;
        attempt(
            invocation,
            GwPlane::Iam,
            &Lines {
                unknown: format!("Outcome unknown: IAM scope {shown_scope} may have been created."),
                unreadable: format!(
                    "Outcome: IAM scope {shown_scope} was created, but the response could not be read."
                ),
                hint: Some(Hints::scope_unknown(&shown_scope)),
            },
            &InterruptContext::NothingChanged,
            &InterruptContext::Context(format!("IAM scope {shown_scope} may have been created")),
            async || clients.iam.create(&input, Some(&write_options()?)).await,
        )
        .await?;
        true
    };

    // Step 2: create workspace via Workspace Service (`POST /airs/workspace/v1/workspaces`).
    let mut builder = CreateWorkspaceRequest::builder()
        .name(name.to_owned())
        .scope_name(scope_name.clone());
    if let Some(desc) = description {
        builder = builder.description(Patch::Value(desc.to_owned()));
    }
    let request = builder
        .build_validated(Mode::Request)
        .map_err(|_| crate::gateway::body::schema_error("POST", "/workspaces"))?;
    let not_sent = if scope_created {
        InterruptContext::Context(format!(
            "IAM scope {shown_scope} was created; the workspace was not"
        ))
    } else {
        InterruptContext::NothingChanged
    };
    let sent = if scope_created {
        InterruptContext::Context(format!(
            "IAM scope {shown_scope} was created; the workspace may have been created (outcome unknown)"
        ))
    } else {
        InterruptContext::Context(
            "the workspace may have been created (outcome unknown)".to_owned(),
        )
    };
    let created = match crate::writes::attempt(async || {
        clients
            .workspaces
            .create(&request, Some(&write_options()?))
            .await
    })
    .await
    {
        Ok(ws) => ws,
        Err(error) => {
            let rejected = error.kind() != scm::ErrorKind::Cancelled
                && matches!(
                    error.remote_outcome(),
                    scm::RemoteOutcome::Rejected | scm::RemoteOutcome::NotSent
                )
                && !matches!(
                    crate::writes::classify(&error),
                    crate::writes::Failure::Unreadable
                );
            let failure = crate::writes::in_contexts(
                crate::writes::describe(
                    &error,
                    &Lines {
                        unknown: format!(
                            "Outcome unknown: the workspace may have been created; IAM scope {shown_scope} is kept."
                        ),
                        unreadable: format!(
                            "Outcome: the workspace was created, but the response could not be read; IAM scope {shown_scope} is not bound to it yet."
                        ),
                        hint: Some(format!(
                            "Check '{PROGRAM} workspaces list'; if the workspace exists, finish with '{PROGRAM} scopes bind {shown_scope} --workspace <id or name>'."
                        )),
                    },
                    &invocation.secrets,
                ),
                &not_sent,
                &sent,
            );
            if !(rejected && scope_created) {
                return Err(failure);
            }
            // Roll back the scope created in Step 1 on definite rejection.
            if invocation.output.pending_signal().is_some() {
                return Err(CliError::Interrupted(not_sent));
            }
            let deleted = crate::writes::attempt(async || {
                clients
                    .iam
                    .delete(&scope_name, Some(&write_options()?))
                    .await
            })
            .await;
            let extra = match deleted {
                Ok(()) => vec![format!(
                    "Outcome: the workspace was not created; IAM scope {shown_scope} was deleted again."
                )],
                Err(err) if err.kind() == scm::ErrorKind::Cancelled => {
                    return Err(CliError::Interrupted(InterruptContext::Context(format!(
                        "the workspace was not created; IAM scope {shown_scope} may still be present"
                    ))));
                }
                Err(_) => vec![
                    format!(
                        "Outcome: the workspace was not created; IAM scope {shown_scope} was created and is still present."
                    ),
                    format!(
                        "Delete it with '{PROGRAM} scopes delete {shown_scope}' or reuse it with --existing-scope."
                    ),
                ],
            };
            return Err(match failure {
                CliError::Operational(mut f) => {
                    f.details.extend(extra);
                    CliError::Operational(f)
                }
                other => other,
            });
        }
    };

    // Step 3: bind workspace UUID to IAM scope (`resource_type: "airs_workspace"`).
    let shown_id = terminal_safe(&created.id).into_owned();
    let binding_ctx = InterruptContext::Context(format!(
        "the workspace {shown_id} was created; IAM scope {shown_scope} may not bind it yet"
    ));
    invocation.interrupt = Some(binding_ctx.clone());
    match crate::writes::attempt(async || {
        clients
            .iam
            .bind_workspace(&scope_name, &created.id, Some(&write_options()?))
            .await
    })
    .await
    {
        Ok(bound) => {
            let confirmed = bound.resources.iter().any(|resource| {
                resource.resource_type == scm::shared::iam::IamScopeResourceType::AIRS_WORKSPACE
                    && resource.resource_id == created.id
            });
            if !confirmed {
                return Err(CliError::Operational(crate::error::Failure {
                    message: format!(
                        "IAM scope {shown_scope} was updated, but it does not bind workspace {shown_id}; another change may have replaced it. Finish with '{PROGRAM} scopes bind {shown_scope} --workspace {shown_id}'."
                    ),
                    status: None,
                    details: Vec::new(),
                }));
            }
        }
        Err(error) => {
            let rejected = matches!(
                crate::writes::classify(&error),
                crate::writes::Failure::Rejected(_) | crate::writes::Failure::Local
            );
            let failure = crate::writes::in_contexts(
                crate::writes::describe(
                    &error,
                    &Lines {
                        unknown: format!(
                            "Outcome unknown: IAM scope {shown_scope} may now bind workspace {shown_id}."
                        ),
                        unreadable: format!(
                            "Outcome: IAM scope {shown_scope} was bound to workspace {shown_id}, but the response could not be read."
                        ),
                        hint: Some(format!(
                            "Check '{PROGRAM} scopes get {shown_scope}' and finish with '{PROGRAM} scopes bind {shown_scope} --workspace {shown_id}'."
                        )),
                    },
                    &invocation.secrets,
                ),
                &binding_ctx,
                &binding_ctx,
            );
            return Err(if rejected {
                match failure {
                    CliError::Operational(mut f) => {
                        f.details.push(format!(
                            "The workspace {shown_id} was created, but IAM scope {shown_scope} could not be bound to it."
                        ));
                        f.details.push(format!(
                            "Finish with '{PROGRAM} scopes bind {shown_scope} --workspace {shown_id}'."
                        ));
                        CliError::Operational(f)
                    }
                    other => other,
                }
            } else {
                failure
            });
        }
    }

    invocation.committed = true;
    let mut raw = crate::json::model_value(&created)?;
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    let record = views::workspace(&raw);
    invocation
        .output
        .success(&format!("Workspace created: {shown_id}"));
    let scope_note = if scope_created {
        format!("IAM scope {shown_scope} created and bound to workspace {shown_id}.")
    } else {
        format!("IAM scope {shown_scope} bound to workspace {shown_id}.")
    };
    let status_text = created.status.as_str();
    invocation.output.status(&format!(
        "{scope_note} Provisioning status: {status_text} (check progress with '{PROGRAM} workspaces get {shown_id}'). Assign principals with '{PROGRAM} scopes assign {shown_scope} --principal <principal> --role <superuser|view_only_admin>'."
    ));
    views::render_workspace_detail(&mut invocation.output, &record, format)
}

async fn run_update(
    invocation: &mut Invocation,
    reference: &str,
    name: Option<String>,
    description: DescriptionPatch,
    explicit: Option<Format>,
) -> Result<(), CliError> {
    let (clients, format) = connect_service(invocation, explicit)
        .await
        .map_err(super::nothing_changed)?;
    let current = resolve_service_workspace(invocation, &clients, reference).await?;
    let id = current.id.clone();
    let final_name = name.unwrap_or(current.name);
    let final_desc = match description {
        DescriptionPatch::Keep => current.description,
        DescriptionPatch::Set(text) => Nullable::Value(text),
        DescriptionPatch::Clear => Nullable::Null,
    };
    let request = UpdateWorkspaceRequest::builder()
        .name(final_name)
        .description(final_desc)
        .build_validated(Mode::Request)
        .map_err(|_| crate::gateway::body::schema_error("PUT", &format!("/workspaces/{id}")))?;
    let shown_id = terminal_safe(&id).into_owned();
    let updated = crate::writes::attempt(async || {
        clients
            .workspaces
            .update(&id, &request, Some(&write_options()?))
            .await
    })
    .await
    .map_err(|error| {
        crate::writes::in_contexts(
            crate::writes::describe(
                &error,
                &Lines {
                    unknown: format!("Outcome unknown: the workspace {shown_id} may have been updated."),
                    unreadable: format!(
                        "Outcome: the workspace {shown_id} was updated, but the response could not be read."
                    ),
                    hint: Some(format!("Check it with '{PROGRAM} workspaces get {shown_id}'.")),
                },
                &invocation.secrets,
            ),
            &InterruptContext::NothingChanged,
            &InterruptContext::ChangeMayBeApplied,
        )
    })?;
    invocation.committed = true;
    let mut raw = crate::json::model_value(&updated)?;
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    invocation
        .output
        .success(&format!("Workspace updated: {shown_id}"));
    views::render_workspace_detail(&mut invocation.output, &views::workspace(&raw), format)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::FromArgMatches;

    fn plan_of(args: &[&str]) -> Result<Plan, CliError> {
        let mut full = vec!["airs"];
        full.extend_from_slice(args);
        let matches = crate::cli::command().try_get_matches_from(&full).unwrap();
        crate::commands::plan(&Cli::from_arg_matches(&matches).unwrap())
    }

    fn usage(args: &[&str]) -> String {
        match plan_of(args) {
            Err(CliError::Usage(msg)) => msg,
            Err(err) => panic!("expected usage error for {args:?}, got {err:?}"),
            Ok(_) => panic!("expected usage error for {args:?}, got Ok(Plan)"),
        }
    }

    #[test]
    fn top_level_workspaces_default_to_workspace_service() {
        assert!(matches!(
            plan_of(&["workspaces", "list"]),
            Ok(Plan::Workspace(p)) if matches!(*p, WorkspacePlan::List { limit: None, offset: None, .. })
        ));
        assert!(matches!(
            plan_of(&["workspace", "ls", "--limit", "10", "--offset", "20", "--name", "prod"]),
            Ok(Plan::Workspace(p)) if matches!(*p, WorkspacePlan::List { limit: Some(10), offset: Some(20), name: Some(_), .. })
        ));
        assert!(matches!(
            plan_of(&["workspaces", "get", "Production"]),
            Ok(Plan::Workspace(p)) if matches!(*p, WorkspacePlan::Get { ref reference, .. } if reference == "Production")
        ));
        assert!(matches!(
            plan_of(&["workspaces", "create", "--name", "Analytics"]),
            Ok(Plan::Workspace(p)) if matches!(*p, WorkspacePlan::Create { ref name, .. } if name == "Analytics")
        ));
        assert!(matches!(
            plan_of(&["workspaces", "update", "Production", "--clear-description"]),
            Ok(Plan::Workspace(p)) if matches!(*p, WorkspacePlan::Update { description: DescriptionPatch::Clear, .. })
        ));
    }

    #[test]
    fn gateway_plane_flags_and_settings_delegate_to_gateway_plan() {
        assert!(matches!(
            plan_of(&["workspaces", "list", "--plane", "admin"]),
            Ok(Plan::Gateway(p)) if matches!(*p, GwPlan::WorkspacesList { list: WorkspaceList::One { plane: GwPlane::Admin, status: None }, .. })
        ));
        assert!(matches!(
            plan_of(&["workspaces", "list", "--all"]),
            Ok(Plan::Gateway(p)) if matches!(*p, GwPlan::WorkspacesList { list: WorkspaceList::All, .. })
        ));
        assert!(matches!(
            plan_of(&["workspaces", "create", "--name", "Team", "--users", "u1,u2"]),
            Ok(Plan::Gateway(p)) if matches!(*p, GwPlan::WorkspaceCreate(_))
        ));
        assert!(matches!(
            plan_of(&["workspaces", "update", "ws-1", "--defaults", "{}", "--force"]),
            Ok(Plan::Gateway(p)) if matches!(*p, GwPlan::WorkspaceUpdate(_))
        ));
        assert!(matches!(
            plan_of(&["scopes", "list"]),
            Ok(Plan::Gateway(p)) if matches!(*p, GwPlan::ScopesList { .. })
        ));
        assert!(matches!(
            plan_of(&["scope", "get", "ws_prod_abc123"]),
            Ok(Plan::Gateway(p)) if matches!(*p, GwPlan::ScopesGet { .. })
        ));
    }

    #[test]
    fn plane_and_filter_conflicts_are_rejected_locally() {
        assert!(
            usage(&["workspaces", "list", "--plane", "service", "--all"]).contains("Gateway plane")
        );
        assert!(
            usage(&["workspaces", "list", "--plane", "admin", "--limit", "5"])
                .contains("Workspace Service")
        );
        assert!(usage(&["workspaces", "list", "--limit", "101"]).contains("100"));
        assert!(
            usage(&["workspaces", "list", "--name", "a", "--exact-name", "b"]).contains("not both")
        );
        assert!(
            usage(&[
                "workspaces",
                "create",
                "--name",
                "a",
                "--plane",
                "service",
                "--users",
                "u1"
            ])
            .contains("--plane admin")
        );
        assert!(
            usage(&[
                "workspaces",
                "update",
                "ws-1",
                "--description",
                "a",
                "--clear-description"
            ])
            .contains("not both")
        );
        assert!(usage(&["workspaces", "update", "ws-1"]).contains("--name"));
    }
}
