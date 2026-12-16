//! `airs workflows workspace-bootstrap`: guided 4-step workspace provisioning workflow.
//!
//! Steps (all enabled by default, each declaratively toggleable):
//! 1. Create an IAM scope (`POST /iam/v1/scopes`) — or verify/reuse via `--existing-scope`
//! 2. Create a Workspace Service workspace (`POST /airs/workspace/v1/workspaces`) — or
//!    resolve/reuse via `--workspace <ref>`
//! 3. Bind the workspace to the IAM scope (`PUT /iam/v1/scopes/{name}`) — skippable via
//!    `--skip-bind`
//! 4. Assign principals to the IAM scope (`POST /iam/v1/access_policies`) — assigns the
//!    active tenant's CLI service account (`mgmtClientId`) as `--self-role` (default
//!    `superuser`) unless `--no-assign-self` is set, plus any repeatable
//!    `--assign <principal>:<role>` entries.

use super::{
    AssignmentReceipt, AssignmentSource, StepReceipt, StepStatus, WorkflowReceipt, WorkflowStatus,
    render_partial_failure, render_receipt,
};
use crate::cli::WorkflowWorkspaceBootstrapArgs;
use crate::clients::{SINGLE_REQUEST_BUDGET, TOKEN_BUDGET, WorkspaceClients};
use crate::commands::gateway_writes::attempt;
use crate::commands::workspaces::{resolve_service_workspace, service_error, write_options};
use crate::commands::{Invocation, nothing_changed};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext};
use crate::gateway::provision::{self, Hints};
use crate::gateway::{self, GwPlane};
use crate::output::{Format, terminal_safe};
use crate::store::PROGRAM;
use crate::writes::Lines;
use scm::airs::gateway::models::official::CreateWorkspaceRequest;
use scm::data::Patch;
use scm::shared::iam::models::IamScopeCreateInput;
use scm::shared::iam::scope_resource_prn;
use scm::validation::Mode;
use serde_json::{Value, json};

const DEFAULT_SELF_ROLE: &str = "superuser";

/// Target workspace mode for `workspace-bootstrap`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkspaceTarget {
    Create { name: String },
    Existing { reference: String },
}

/// One validated `--assign <principal>:<role>` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplicitAssignment {
    pub principal: String,
    pub role: String,
}

/// Validated offline plan for `airs workflows workspace-bootstrap`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceBootstrapPlan {
    pub target: WorkspaceTarget,
    pub description: Option<String>,
    pub scope_name: Option<String>,
    pub existing_scope: bool,
    pub skip_bind: bool,
    pub assign_self: bool,
    pub self_role: String,
    pub assignments: Vec<ExplicitAssignment>,
    pub warnings: Vec<String>,
    pub dry_run: bool,
    pub format: Option<Format>,
}

impl WorkspaceBootstrapPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        if self.dry_run {
            InterruptContext::NoDataWritten
        } else {
            InterruptContext::NothingChanged
        }
    }

    pub fn debug_policy(&self) -> DebugPolicy {
        if self.dry_run {
            DebugPolicy::None
        } else {
            DebugPolicy::Log
        }
    }
}

/// Validate all flags before touching the tenant registry or network (exit code 2 on error).
pub fn plan(
    args: &WorkflowWorkspaceBootstrapArgs,
    format: Option<Format>,
) -> Result<WorkspaceBootstrapPlan, CliError> {
    let target = match (&args.name, &args.workspace) {
        (Some(_), Some(_)) => {
            return Err(CliError::usage(
                "Use --name (to create a workspace) or --workspace (to reuse an existing one), not both",
            ));
        }
        (None, None) => {
            return Err(CliError::usage(
                "Specify --name <name> to create a workspace, or --workspace <ref> to reuse an existing workspace",
            ));
        }
        (Some(name), None) => {
            if name.trim().is_empty() {
                return Err(CliError::usage("--name cannot be empty"));
            }
            WorkspaceTarget::Create { name: name.clone() }
        }
        (None, Some(reference)) => {
            gateway::check_resolved_ref("--workspace", reference)?;
            WorkspaceTarget::Existing {
                reference: reference.clone(),
            }
        }
    };

    if args.description.is_some()
        && args.existing_scope
        && matches!(target, WorkspaceTarget::Existing { .. })
    {
        return Err(CliError::usage(
            "--description applies only when creating a new scope or workspace (drop --description when both --existing-scope and --workspace are set)",
        ));
    }

    if args.existing_scope
        && args.scope_name.is_none()
        && matches!(target, WorkspaceTarget::Create { .. })
    {
        return Err(CliError::usage(
            "--existing-scope requires --scope-name when creating a new workspace",
        ));
    }

    if let Some(scope) = &args.scope_name {
        gateway::check_scope_name(scope)?;
    }

    if args.no_assign_self && args.self_role.is_some() {
        return Err(CliError::usage(
            "--self-role cannot be combined with --no-assign-self",
        ));
    }
    let self_role = match &args.self_role {
        Some(role) => {
            gateway::check_iam_field("--self-role", role)?;
            role.clone()
        }
        None => DEFAULT_SELF_ROLE.to_owned(),
    };

    let mut assignments = Vec::with_capacity(args.assign.len());
    for raw in &args.assign {
        assignments.push(parse_assignment(raw)?);
    }

    let mut warnings = Vec::new();
    if let WorkspaceTarget::Create { name } = &target {
        let scope_placeholder = args
            .scope_name
            .clone()
            .unwrap_or_else(|| "ws_placeholder_aaaaaa".to_owned());
        let mut checked = json!({
            "name": name,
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
        if let Some(scope) = &args.scope_name
            && provision::scope_name_looks_unrelated(name, scope)
        {
            warnings.push(provision::unrelated_warning(scope, name));
        }
    }

    Ok(WorkspaceBootstrapPlan {
        target,
        description: args.description.clone(),
        scope_name: args.scope_name.clone(),
        existing_scope: args.existing_scope,
        skip_bind: args.skip_bind,
        assign_self: !args.no_assign_self,
        self_role,
        assignments,
        warnings,
        dry_run: args.dry_run,
        format,
    })
}

fn parse_assignment(raw: &str) -> Result<ExplicitAssignment, CliError> {
    let mut parts = raw.split(':');
    let first = parts.next().unwrap_or_default();
    let second = parts.next();
    let extra = parts.next();
    let Some(role) = second else {
        return Err(invalid_assign(raw));
    };
    if first.is_empty() || role.is_empty() || extra.is_some() {
        return Err(invalid_assign(raw));
    }
    if first.chars().any(char::is_whitespace) || role.chars().any(char::is_whitespace) {
        return Err(invalid_assign(raw));
    }
    gateway::check_iam_field("--assign principal", first)?;
    gateway::check_iam_field("--assign role", role)?;
    Ok(ExplicitAssignment {
        principal: first.to_owned(),
        role: role.to_owned(),
    })
}

fn invalid_assign(raw: &str) -> CliError {
    CliError::usage(format!(
        "Invalid --assign '{}': expected '<principal>:<role>' (e.g. alice@example.com:view_only_admin)",
        gateway::shown(raw)
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlannedAssignment {
    principal: String,
    role: String,
    source: AssignmentSource,
}

fn build_assignment_list(
    self_principal: Option<(&str, &str)>,
    explicit: &[ExplicitAssignment],
) -> Vec<PlannedAssignment> {
    let mut out: Vec<PlannedAssignment> = Vec::new();
    let mut push_unique = |principal: &str, role: &str, source: AssignmentSource| {
        if !out
            .iter()
            .any(|item| item.principal == principal && item.role == role)
        {
            out.push(PlannedAssignment {
                principal: principal.to_owned(),
                role: role.to_owned(),
                source,
            });
        }
    };
    if let Some((principal, role)) = self_principal {
        push_unique(principal, role, AssignmentSource::SelfAccount);
    }
    for entry in explicit {
        push_unique(&entry.principal, &entry.role, AssignmentSource::Explicit);
    }
    out
}

/// Bind a workspace UUID to an IAM scope using `scm-sdk 0.7.0`'s verified
/// `IamScopesClient::bind_workspace` (`resource_type: "airs_workspace"`, omitted unset
/// `metadata`).
async fn bind_workspace_to_scope(
    iam: &scm::shared::iam::IamScopesClient,
    scope_name: &str,
    workspace_id: &str,
) -> scm::Result<scm::shared::iam::models::IamScope> {
    let opts = write_options()?;
    iam.bind_workspace(scope_name, workspace_id, Some(&opts))
        .await
}

fn scope_binds_workspace(scope: &scm::shared::iam::models::IamScope, workspace_id: &str) -> bool {
    scope.resources.iter().any(|resource| {
        resource.resource_type == scm::shared::iam::IamScopeResourceType::AIRS_WORKSPACE
            && resource.resource_id == workspace_id
    })
}

pub async fn run(
    invocation: &mut Invocation,
    plan: WorkspaceBootstrapPlan,
) -> Result<(), CliError> {
    for warning in &plan.warnings {
        invocation.output.warning(warning);
    }

    let (context, format, _) = invocation.gateway_local_context(plan.format)?;
    crate::tenant::config::require_management(&context.config, Some(context.name()))?;
    let tsg_id = context
        .config
        .effective_str("mgmtTsgId")
        .ok_or_else(|| CliError::operational("Tenant is missing mgmtTsgId"))?
        .to_owned();
    let self_client_id = if plan.assign_self {
        let client_id = context
            .config
            .effective_str("mgmtClientId")
            .ok_or_else(|| CliError::operational("Tenant is missing mgmtClientId"))?;
        gateway::check_iam_field("mgmtClientId", client_id)?;
        Some(client_id.to_owned())
    } else {
        None
    };

    let planned_assignments = build_assignment_list(
        self_client_id
            .as_deref()
            .map(|id| (id, plan.self_role.as_str())),
        &plan.assignments,
    );

    if plan.dry_run {
        return run_dry_run(invocation, &plan, &tsg_id, &planned_assignments, format);
    }

    let clients = WorkspaceClients::build(
        &context.config,
        &invocation.session,
        &invocation.secrets,
        invocation.debug.as_ref(),
    )
    .map_err(CliError::from)
    .map_err(nothing_changed)?;
    clients
        .authenticate(None, TOKEN_BUDGET)
        .await
        .map_err(nothing_changed)?;

    let mut receipt = WorkflowReceipt {
        workflow: "workspace-bootstrap",
        status: WorkflowStatus::Succeeded,
        dry_run: false,
        tsg_id: tsg_id.clone(),
        scope_name: None,
        resource_prn: None,
        workspace_id: None,
        workspace_name: None,
        steps: Vec::new(),
        assignments: Vec::new(),
        resume_commands: Vec::new(),
    };

    // Determine Step 1 + Step 2 execution order.
    // When reusing an existing workspace without an explicit --scope-name, resolve the
    // workspace first so we learn its bound scopeName before verifying the scope.
    let (scope_name, workspace_id) = match (&plan.target, &plan.scope_name) {
        (WorkspaceTarget::Existing { reference }, None) => {
            let ws = resolve_service_workspace(invocation, &clients, reference).await?;
            let scope = ws.scope_name.clone();
            let ws_id = ws.id.clone();
            let ws_name = ws.name.clone();

            let scope_step = ensure_scope(
                invocation,
                &clients,
                &scope,
                plan.description.as_deref(),
                plan.existing_scope,
            )
            .await?;

            receipt.scope_name = Some(scope.clone());
            receipt.resource_prn = scope_resource_prn(&tsg_id, &scope).ok();
            receipt.workspace_id = Some(ws_id.clone());
            receipt.workspace_name = Some(ws_name.clone());
            receipt.steps.push(scope_step);
            receipt.steps.push(StepReceipt {
                step: "create_workspace",
                status: StepStatus::Reused,
                target: ws_id.clone(),
                detail: format!(
                    "Reused existing workspace '{}' ({ws_id}, status: {})",
                    ws_name,
                    ws.status.as_str()
                ),
            });
            (scope, ws_id)
        }
        _ => {
            let scope = match &plan.scope_name {
                Some(explicit) => explicit.clone(),
                None => {
                    let WorkspaceTarget::Create { name } = &plan.target else {
                        unreachable!("Existing workspace with no scope_name handled above");
                    };
                    scm::airs::gateway::generate_workspace_scope_name(name).map_err(|_| {
                        CliError::operational("AISEC_SDK_ERROR:Could not generate IAM scope name")
                    })?
                }
            };

            let scope_step = ensure_scope(
                invocation,
                &clients,
                &scope,
                plan.description.as_deref(),
                plan.existing_scope,
            )
            .await?;
            let scope_created = scope_step.status == StepStatus::Created;
            receipt.scope_name = Some(scope.clone());
            receipt.resource_prn = scope_resource_prn(&tsg_id, &scope).ok();
            receipt.steps.push(scope_step);

            let ws_id = match &plan.target {
                WorkspaceTarget::Existing { reference } => {
                    let ws = resolve_service_workspace(invocation, &clients, reference).await?;
                    let ws_id = ws.id.clone();
                    let ws_name = ws.name.clone();
                    receipt.workspace_id = Some(ws_id.clone());
                    receipt.workspace_name = Some(ws_name.clone());
                    receipt.steps.push(StepReceipt {
                        step: "create_workspace",
                        status: StepStatus::Reused,
                        target: ws_id.clone(),
                        detail: format!(
                            "Reused existing workspace '{}' ({ws_id}, status: {})",
                            ws_name,
                            ws.status.as_str()
                        ),
                    });
                    ws_id
                }
                WorkspaceTarget::Create { name } => {
                    match create_workspace(
                        invocation,
                        &clients,
                        name,
                        plan.description.as_deref(),
                        &scope,
                        scope_created,
                    )
                    .await
                    {
                        Ok(created) => {
                            let ws_id = created.id.clone();
                            let ws_name = created.name.clone();
                            receipt.workspace_id = Some(ws_id.clone());
                            receipt.workspace_name = Some(ws_name.clone());
                            receipt.steps.push(StepReceipt {
                                step: "create_workspace",
                                status: StepStatus::Created,
                                target: ws_id.clone(),
                                detail: format!(
                                    "Created workspace '{}' ({ws_id}, status: {})",
                                    ws_name,
                                    created.status.as_str()
                                ),
                            });
                            ws_id
                        }
                        Err(CreateWorkspaceFailure::RolledBack(err)) => return Err(err),
                        Err(CreateWorkspaceFailure::RetainedScope { error, unknown }) => {
                            receipt.status = WorkflowStatus::Failed;
                            receipt.steps.push(StepReceipt {
                                step: "create_workspace",
                                status: if unknown {
                                    StepStatus::Unknown
                                } else {
                                    StepStatus::Failed
                                },
                                target: name.clone(),
                                detail:
                                    "Workspace creation did not complete; IAM scope was retained"
                                        .to_owned(),
                            });
                            receipt
                                .resume_commands
                                .push(format!("{PROGRAM} workspaces list"));
                            render_partial_failure(invocation, &receipt, format)?;
                            return Err(error);
                        }
                    }
                }
            };
            (scope, ws_id)
        }
    };

    let shown_scope = terminal_safe(&scope_name).into_owned();
    let shown_ws = terminal_safe(&workspace_id).into_owned();

    // Step 3: bind workspace to IAM scope (unless --skip-bind).
    if plan.skip_bind {
        receipt.steps.push(StepReceipt {
            step: "bind_scope",
            status: StepStatus::Skipped,
            target: format!("{scope_name} -> {workspace_id}"),
            detail: format!(
                "Skipped (--skip-bind); bind later with '{PROGRAM} scopes bind {shown_scope} --workspace {shown_ws}'"
            ),
        });
    } else {
        let binding_ctx = InterruptContext::Context(format!(
            "workspace {shown_ws} is present; IAM scope {shown_scope} may not bind it yet"
        ));
        invocation.interrupt = Some(binding_ctx.clone());
        match crate::writes::attempt(async || {
            bind_workspace_to_scope(&clients.iam, &scope_name, &workspace_id).await
        })
        .await
        {
            Ok(bound) if scope_binds_workspace(&bound, &workspace_id) => {
                receipt.steps.push(StepReceipt {
                    step: "bind_scope",
                    status: StepStatus::Bound,
                    target: format!("{scope_name} -> {workspace_id}"),
                    detail: format!(
                        "Bound airs_workspace:{workspace_id} to IAM scope {scope_name}"
                    ),
                });
            }
            Ok(_) => {
                let failure = CliError::Operational(crate::error::Failure {
                    message: format!(
                        "IAM scope {shown_scope} was updated, but it does not bind workspace {shown_ws}; another change may have replaced it."
                    ),
                    status: None,
                    details: vec![format!(
                        "Finish with '{PROGRAM} scopes bind {shown_scope} --workspace {shown_ws}'."
                    )],
                });
                receipt.status = WorkflowStatus::Failed;
                receipt.steps.push(StepReceipt {
                    step: "bind_scope",
                    status: StepStatus::Failed,
                    target: format!("{scope_name} -> {workspace_id}"),
                    detail: format!(
                        "IAM scope {scope_name} update did not retain airs_workspace:{workspace_id}"
                    ),
                });
                receipt.resume_commands.push(format!(
                    "{PROGRAM} scopes bind {scope_name} --workspace {workspace_id}"
                ));
                for pending in &planned_assignments {
                    receipt.steps.push(StepReceipt {
                        step: "assign_principal",
                        status: StepStatus::Skipped,
                        target: format!("{} ({})", pending.principal, pending.role),
                        detail: "Skipped after bind_scope failed".to_owned(),
                    });
                    receipt.assignments.push(AssignmentReceipt {
                        principal: pending.principal.clone(),
                        role: pending.role.clone(),
                        source: pending.source,
                        status: StepStatus::Skipped,
                        policy_id: None,
                    });
                    receipt.resume_commands.push(assign_command(
                        &scope_name,
                        &pending.principal,
                        &pending.role,
                    ));
                }
                render_partial_failure(invocation, &receipt, format)?;
                return Err(failure);
            }
            Err(error) => {
                let unknown = error.remote_outcome() == scm::RemoteOutcome::Unknown;
                let failure = crate::writes::in_contexts(
                    crate::writes::describe(
                        &error,
                        &Lines {
                            unknown: format!(
                                "Outcome unknown: IAM scope {shown_scope} may now bind workspace {shown_ws}."
                            ),
                            unreadable: format!(
                                "Outcome: IAM scope {shown_scope} was bound to workspace {shown_ws}, but the response could not be read."
                            ),
                            hint: Some(format!(
                                "Finish with '{PROGRAM} scopes bind {shown_scope} --workspace {shown_ws}'."
                            )),
                        },
                        &invocation.secrets,
                    ),
                    &binding_ctx,
                    &binding_ctx,
                );
                receipt.status = WorkflowStatus::Failed;
                receipt.steps.push(StepReceipt {
                    step: "bind_scope",
                    status: if unknown {
                        StepStatus::Unknown
                    } else {
                        StepStatus::Failed
                    },
                    target: format!("{scope_name} -> {workspace_id}"),
                    detail: format!(
                        "Failed to bind workspace {workspace_id} to IAM scope {scope_name}"
                    ),
                });
                receipt.resume_commands.push(format!(
                    "{PROGRAM} scopes bind {scope_name} --workspace {workspace_id}"
                ));
                for pending in &planned_assignments {
                    receipt.steps.push(StepReceipt {
                        step: "assign_principal",
                        status: StepStatus::Skipped,
                        target: format!("{} ({})", pending.principal, pending.role),
                        detail: "Skipped after bind_scope failed".to_owned(),
                    });
                    receipt.assignments.push(AssignmentReceipt {
                        principal: pending.principal.clone(),
                        role: pending.role.clone(),
                        source: pending.source,
                        status: StepStatus::Skipped,
                        policy_id: None,
                    });
                    receipt.resume_commands.push(assign_command(
                        &scope_name,
                        &pending.principal,
                        &pending.role,
                    ));
                }
                render_partial_failure(invocation, &receipt, format)?;
                return Err(failure);
            }
        }
    }

    // Step 4: assign principals / roles to the scope (`POST /iam/v1/access_policies`).
    if planned_assignments.is_empty() {
        receipt.steps.push(StepReceipt {
            step: "assign_principal",
            status: StepStatus::Skipped,
            target: "none".to_owned(),
            detail: "Skipped (--no-assign-self and no --assign specified)".to_owned(),
        });
    } else {
        let resource_prn = scope_resource_prn(&tsg_id, &scope_name)
            .unwrap_or_else(|_| format!("prn:{tsg_id}::::{scope_name}"));
        for (idx, pending) in planned_assignments.iter().enumerate() {
            let assign_ctx = InterruptContext::Context(format!(
                "workspace {shown_ws} and IAM scope {shown_scope} are present; assignment for {} ({}) may have been applied",
                terminal_safe(&pending.principal),
                terminal_safe(&pending.role)
            ));
            invocation.interrupt = Some(assign_ctx.clone());
            match crate::writes::attempt(async || {
                let opts = write_options()?;
                clients
                    .access_policies
                    .assign_scope(&pending.principal, &pending.role, &scope_name, Some(&opts))
                    .await
            })
            .await
            {
                Ok(policy) => {
                    let policy_id = policy.id.into_option();
                    let detail = match &policy_id {
                        Some(id) => format!(
                            "Assigned {} as {} on {resource_prn} (policy {id})",
                            pending.principal, pending.role
                        ),
                        None => format!(
                            "Assigned {} as {} on {resource_prn}",
                            pending.principal, pending.role
                        ),
                    };
                    receipt.steps.push(StepReceipt {
                        step: "assign_principal",
                        status: StepStatus::Assigned,
                        target: format!("{} ({})", pending.principal, pending.role),
                        detail,
                    });
                    receipt.assignments.push(AssignmentReceipt {
                        principal: pending.principal.clone(),
                        role: pending.role.clone(),
                        source: pending.source,
                        status: StepStatus::Assigned,
                        policy_id,
                    });
                }
                Err(error) if error.status() == Some(409) => {
                    invocation.output.status(&format!(
                        "Already assigned: {} ({}) on {shown_scope}",
                        terminal_safe(&pending.principal),
                        terminal_safe(&pending.role)
                    ));
                    receipt.steps.push(StepReceipt {
                        step: "assign_principal",
                        status: StepStatus::AlreadyPresent,
                        target: format!("{} ({})", pending.principal, pending.role),
                        detail: format!(
                            "{} already has {} on {resource_prn} (HTTP 409)",
                            pending.principal, pending.role
                        ),
                    });
                    receipt.assignments.push(AssignmentReceipt {
                        principal: pending.principal.clone(),
                        role: pending.role.clone(),
                        source: pending.source,
                        status: StepStatus::AlreadyPresent,
                        policy_id: None,
                    });
                }
                Err(error) => {
                    let unknown = error.remote_outcome() == scm::RemoteOutcome::Unknown;
                    let shown_p = terminal_safe(&pending.principal);
                    let shown_r = terminal_safe(&pending.role);
                    let failure = crate::writes::in_contexts(
                        crate::writes::describe(
                            &error,
                            &Lines {
                                unknown: format!(
                                    "Outcome unknown: access policy for {shown_p} ({shown_r}) on {shown_scope} may have been created."
                                ),
                                unreadable: format!(
                                    "Outcome: access policy for {shown_p} ({shown_r}) on {shown_scope} was created, but the response could not be read."
                                ),
                                hint: Some(format!(
                                    "Check '{PROGRAM} scopes access-policies list --scope {shown_scope}'."
                                )),
                            },
                            &invocation.secrets,
                        ),
                        &assign_ctx,
                        &assign_ctx,
                    );
                    receipt.status = WorkflowStatus::Failed;
                    receipt.steps.push(StepReceipt {
                        step: "assign_principal",
                        status: if unknown {
                            StepStatus::Unknown
                        } else {
                            StepStatus::Failed
                        },
                        target: format!("{} ({})", pending.principal, pending.role),
                        detail: format!(
                            "Failed to assign {} as {} on {resource_prn}",
                            pending.principal, pending.role
                        ),
                    });
                    receipt.assignments.push(AssignmentReceipt {
                        principal: pending.principal.clone(),
                        role: pending.role.clone(),
                        source: pending.source,
                        status: if unknown {
                            StepStatus::Unknown
                        } else {
                            StepStatus::Failed
                        },
                        policy_id: None,
                    });
                    receipt.resume_commands.push(assign_command(
                        &scope_name,
                        &pending.principal,
                        &pending.role,
                    ));
                    for remaining in &planned_assignments[idx + 1..] {
                        receipt.steps.push(StepReceipt {
                            step: "assign_principal",
                            status: StepStatus::Skipped,
                            target: format!("{} ({})", remaining.principal, remaining.role),
                            detail: "Skipped after an earlier assignment failed".to_owned(),
                        });
                        receipt.assignments.push(AssignmentReceipt {
                            principal: remaining.principal.clone(),
                            role: remaining.role.clone(),
                            source: remaining.source,
                            status: StepStatus::Skipped,
                            policy_id: None,
                        });
                        receipt.resume_commands.push(assign_command(
                            &scope_name,
                            &remaining.principal,
                            &remaining.role,
                        ));
                    }
                    render_partial_failure(invocation, &receipt, format)?;
                    return Err(failure);
                }
            }
        }
    }

    invocation.committed = true;
    invocation.output.success(&format!(
        "Workspace bootstrap complete: {shown_ws} (scope: {shown_scope})"
    ));
    render_receipt(invocation, &receipt, format)
}

fn run_dry_run(
    invocation: &mut Invocation,
    plan: &WorkspaceBootstrapPlan,
    tsg_id: &str,
    planned_assignments: &[PlannedAssignment],
    format: Format,
) -> Result<(), CliError> {
    let scope_name = match (&plan.scope_name, &plan.target) {
        (Some(explicit), _) => Some(explicit.clone()),
        (None, WorkspaceTarget::Create { name }) => Some(
            scm::airs::gateway::generate_workspace_scope_name(name).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not generate IAM scope name")
            })?,
        ),
        (None, WorkspaceTarget::Existing { .. }) => None,
    };
    let resource_prn = scope_name
        .as_deref()
        .and_then(|scope| scope_resource_prn(tsg_id, scope).ok());
    let scope_display = scope_name
        .as_deref()
        .unwrap_or("<resolved from existing workspace>");
    let prn_display = resource_prn
        .as_deref()
        .unwrap_or("<prn resolved from workspace scope>");

    let (ws_name, ws_target_label, ws_step) = match &plan.target {
        WorkspaceTarget::Create { name } => (
            Some(name.clone()),
            name.clone(),
            StepReceipt {
                step: "create_workspace",
                status: StepStatus::Planned,
                target: name.clone(),
                detail: format!(
                    "Would create Workspace Service workspace '{name}' with scope {scope_display}"
                ),
            },
        ),
        WorkspaceTarget::Existing { reference } => (
            None,
            reference.clone(),
            StepReceipt {
                step: "create_workspace",
                status: StepStatus::Reused,
                target: reference.clone(),
                detail: format!("Would reuse existing workspace '{reference}'"),
            },
        ),
    };

    let scope_step = if plan.existing_scope {
        StepReceipt {
            step: "create_scope",
            status: StepStatus::Reused,
            target: scope_display.to_owned(),
            detail: format!("Would verify and reuse existing IAM scope {scope_display}"),
        }
    } else {
        StepReceipt {
            step: "create_scope",
            status: StepStatus::Planned,
            target: scope_display.to_owned(),
            detail: format!("Would create IAM scope {scope_display}"),
        }
    };

    let bind_step = if plan.skip_bind {
        StepReceipt {
            step: "bind_scope",
            status: StepStatus::Skipped,
            target: format!("{scope_display} -> {ws_target_label}"),
            detail: "Would skip binding (--skip-bind)".to_owned(),
        }
    } else {
        StepReceipt {
            step: "bind_scope",
            status: StepStatus::Planned,
            target: format!("{scope_display} -> {ws_target_label}"),
            detail: format!(
                "Would bind workspace '{ws_target_label}' to IAM scope {scope_display}"
            ),
        }
    };

    let mut steps = vec![scope_step, ws_step, bind_step];
    let mut assignments = Vec::new();
    if planned_assignments.is_empty() {
        steps.push(StepReceipt {
            step: "assign_principal",
            status: StepStatus::Skipped,
            target: "none".to_owned(),
            detail: "Would skip principal assignments (--no-assign-self and no --assign)"
                .to_owned(),
        });
    } else {
        for item in planned_assignments {
            steps.push(StepReceipt {
                step: "assign_principal",
                status: StepStatus::Planned,
                target: format!("{} ({})", item.principal, item.role),
                detail: format!(
                    "Would assign {} as {} on {prn_display}",
                    item.principal, item.role
                ),
            });
            assignments.push(AssignmentReceipt {
                principal: item.principal.clone(),
                role: item.role.clone(),
                source: item.source,
                status: StepStatus::Planned,
                policy_id: None,
            });
        }
    }

    let receipt = WorkflowReceipt {
        workflow: "workspace-bootstrap",
        status: WorkflowStatus::Planned,
        dry_run: true,
        tsg_id: tsg_id.to_owned(),
        scope_name,
        resource_prn,
        workspace_id: None,
        workspace_name: ws_name,
        steps,
        assignments,
        resume_commands: Vec::new(),
    };
    invocation
        .output
        .status("Dry run: no API requests were sent.");
    render_receipt(invocation, &receipt, format)
}

async fn ensure_scope(
    invocation: &mut Invocation,
    clients: &WorkspaceClients,
    scope_name: &str,
    description: Option<&str>,
    existing_scope: bool,
) -> Result<StepReceipt, CliError> {
    let shown = terminal_safe(scope_name).into_owned();
    if existing_scope {
        let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
        clients
            .iam
            .get(scope_name, Some(&options))
            .await
            .map_err(|error| service_error(invocation, &error))?;
        return Ok(StepReceipt {
            step: "create_scope",
            status: StepStatus::Reused,
            target: scope_name.to_owned(),
            detail: format!("Reused existing IAM scope {scope_name}"),
        });
    }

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
            unknown: format!("Outcome unknown: IAM scope {shown} may have been created."),
            unreadable: format!(
                "Outcome: IAM scope {shown} was created, but the response could not be read."
            ),
            hint: Some(Hints::scope_unknown(&shown)),
        },
        &InterruptContext::NothingChanged,
        &InterruptContext::Context(format!("IAM scope {shown} may have been created")),
        async || clients.iam.create(&input, Some(&write_options()?)).await,
    )
    .await?;
    Ok(StepReceipt {
        step: "create_scope",
        status: StepStatus::Created,
        target: scope_name.to_owned(),
        detail: format!("Created IAM scope {scope_name}"),
    })
}

enum CreateWorkspaceFailure {
    RolledBack(CliError),
    RetainedScope { error: CliError, unknown: bool },
}

async fn create_workspace(
    invocation: &mut Invocation,
    clients: &WorkspaceClients,
    name: &str,
    description: Option<&str>,
    scope_name: &str,
    scope_created: bool,
) -> Result<scm::airs::gateway::models::official::Workspace, CreateWorkspaceFailure> {
    let shown_scope = terminal_safe(scope_name).into_owned();
    let mut builder = CreateWorkspaceRequest::builder()
        .name(name.to_owned())
        .scope_name(scope_name.to_owned());
    if let Some(desc) = description {
        builder = builder.description(Patch::Value(desc.to_owned()));
    }
    let request = builder.build_validated(Mode::Request).map_err(|_| {
        CreateWorkspaceFailure::RolledBack(crate::gateway::body::schema_error(
            "POST",
            "/workspaces",
        ))
    })?;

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

    match crate::writes::attempt(async || {
        clients
            .workspaces
            .create(&request, Some(&write_options()?))
            .await
    })
    .await
    {
        Ok(ws) => Ok(ws),
        Err(error) => {
            let unknown = error.remote_outcome() == scm::RemoteOutcome::Unknown;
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
                return Err(if scope_created {
                    CreateWorkspaceFailure::RetainedScope {
                        error: failure,
                        unknown,
                    }
                } else {
                    CreateWorkspaceFailure::RolledBack(failure)
                });
            }
            if invocation.output.pending_signal().is_some() {
                return Err(CreateWorkspaceFailure::RolledBack(CliError::Interrupted(
                    not_sent,
                )));
            }
            let deleted = crate::writes::attempt(async || {
                clients
                    .iam
                    .delete(scope_name, Some(&write_options()?))
                    .await
            })
            .await;
            let (rolled_back, extra) = match deleted {
                Ok(()) => (
                    true,
                    vec![format!(
                        "Outcome: the workspace was not created; IAM scope {shown_scope} was deleted again."
                    )],
                ),
                Err(err) if err.kind() == scm::ErrorKind::Cancelled => {
                    return Err(CreateWorkspaceFailure::RolledBack(CliError::Interrupted(
                        InterruptContext::Context(format!(
                            "the workspace was not created; IAM scope {shown_scope} may still be present"
                        )),
                    )));
                }
                Err(_) => (
                    false,
                    vec![
                        format!(
                            "Outcome: the workspace was not created; IAM scope {shown_scope} was created and is still present."
                        ),
                        format!(
                            "Delete it with '{PROGRAM} scopes delete {shown_scope}' or reuse it with --existing-scope."
                        ),
                    ],
                ),
            };
            let enriched = match failure {
                CliError::Operational(mut f) => {
                    f.details.extend(extra);
                    CliError::Operational(f)
                }
                other => other,
            };
            Err(if rolled_back {
                CreateWorkspaceFailure::RolledBack(enriched)
            } else {
                CreateWorkspaceFailure::RetainedScope {
                    error: enriched,
                    unknown: false,
                }
            })
        }
    }
}

fn assign_command(scope_name: &str, principal: &str, role: &str) -> String {
    format!("{PROGRAM} scopes assign {scope_name} --principal {principal} --role {role}")
}
