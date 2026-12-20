//! Planning and execution for top-level `airs tenancy` (aliases `tsgs`, `tsg`)
//! targeting `/tenancy/v1/tenant_service_groups`.

use super::{Invocation, Plan, write_common as wc};
use crate::cli::{
    TenancyCommand, TenancyGroup, TsgAncestorsArgs, TsgChildrenArgs, TsgCreateArgs, TsgDeleteArgs,
    TsgIdArgs, TsgListArgs, TsgUpdateArgs,
};
use crate::clients::{PlatformClients, SINGLE_REQUEST_BUDGET, TOKEN_BUDGET};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext, Operation};
use crate::output::{self, Format, terminal_safe};
use crate::strata::render::{Column, render_item, render_list};
use crate::strata::{map_error, read_options, request_options};
use crate::tenant::config::require_strata;
use scm::shared::tenancy::{
    TenantServiceGroupCreateRequest, TenantServiceGroupUpdateRequest, TsgAncestorsOptions,
    TsgChildrenOptions, TsgSortOrder,
};

/// Validated plan for `airs tenancy` commands.
pub enum TenancyPlan {
    List {
        hierarchy: bool,
        format: Option<Format>,
    },
    Get {
        tsg_id: String,
        format: Option<Format>,
    },
    Create {
        display_name: String,
        parent_id: Option<String>,
        support_contact: Option<String>,
        vertical: Option<String>,
        format: Option<Format>,
    },
    Update {
        tsg_id: String,
        display_name: Option<String>,
        support_contact: Option<String>,
        vertical: Option<String>,
        format: Option<Format>,
    },
    Delete {
        tsg_id: String,
        force: bool,
        format: Option<Format>,
    },
    Ancestors {
        tsg_id: String,
        sort: Option<TsgSortOrder>,
        include_self: bool,
        fields: Option<String>,
        format: Option<Format>,
    },
    Children {
        tsg_id: String,
        hierarchy: bool,
        include_self: bool,
        format: Option<Format>,
    },
}

impl TenancyPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::List { .. }
            | Self::Get { .. }
            | Self::Ancestors { .. }
            | Self::Children { .. } => InterruptContext::NoDataWritten,
            Self::Create { .. } | Self::Update { .. } | Self::Delete { .. } => {
                InterruptContext::NothingChanged
            }
        }
    }

    pub fn debug_policy(&self) -> DebugPolicy {
        DebugPolicy::Log
    }
}

fn validate_tsg_id(label: &str, value: &str) -> Result<String, CliError> {
    if value.is_empty() || value.len() > 32 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CliError::usage(format!(
            "Invalid {label}: TSG ID must be 1–32 ASCII digits"
        )));
    }
    Ok(value.to_owned())
}

fn validate_nonblank(label: &str, value: &str) -> Result<String, CliError> {
    if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {label}: must be non-empty without leading/trailing whitespace or control characters"
        )));
    }
    Ok(value.to_owned())
}

fn parse_sort(raw: &str) -> Result<TsgSortOrder, CliError> {
    match raw {
        "asc" => Ok(TsgSortOrder::Asc),
        "desc" => Ok(TsgSortOrder::Desc),
        _ => Err(CliError::usage(format!(
            "Invalid --sort '{}': expected asc or desc",
            terminal_safe(raw)
        ))),
    }
}

/// Plan top-level `airs tenancy ...`.
pub fn plan(group: &TenancyGroup, explicit: Option<&str>) -> Result<Plan, CliError> {
    let format = output::validate_explicit(explicit)?;
    let Some(command) = &group.command else {
        return Ok(Plan::GroupHelp(&["tenancy"]));
    };
    let planned = match command {
        TenancyCommand::List(TsgListArgs { hierarchy }) => TenancyPlan::List {
            hierarchy: *hierarchy,
            format,
        },
        TenancyCommand::Get(TsgIdArgs { tsg_id }) => TenancyPlan::Get {
            tsg_id: validate_tsg_id("<tsg-id>", tsg_id)?,
            format,
        },
        TenancyCommand::Create(TsgCreateArgs {
            display_name,
            parent_id,
            support_contact,
            vertical,
        }) => TenancyPlan::Create {
            display_name: validate_nonblank("--display-name", display_name)?,
            parent_id: parent_id
                .as_deref()
                .map(|v| validate_tsg_id("--parent-id", v))
                .transpose()?,
            support_contact: support_contact
                .as_deref()
                .map(|v| validate_nonblank("--support-contact", v))
                .transpose()?,
            vertical: vertical
                .as_deref()
                .map(|v| validate_nonblank("--vertical", v))
                .transpose()?,
            format,
        },
        TenancyCommand::Update(TsgUpdateArgs {
            tsg_id,
            display_name,
            support_contact,
            vertical,
        }) => {
            let tsg_id = validate_tsg_id("<tsg-id>", tsg_id)?;
            let display_name = display_name
                .as_deref()
                .map(|v| validate_nonblank("--display-name", v))
                .transpose()?;
            let support_contact = support_contact
                .as_deref()
                .map(|v| validate_nonblank("--support-contact", v))
                .transpose()?;
            let vertical = vertical
                .as_deref()
                .map(|v| validate_nonblank("--vertical", v))
                .transpose()?;
            if display_name.is_none() && support_contact.is_none() && vertical.is_none() {
                return Err(CliError::usage(
                    "Provide at least one update flag (--display-name, --support-contact, or --vertical)",
                ));
            }
            TenancyPlan::Update {
                tsg_id,
                display_name,
                support_contact,
                vertical,
                format,
            }
        }
        TenancyCommand::Delete(TsgDeleteArgs { tsg_id, force }) => {
            let tsg_id = validate_tsg_id("<tsg-id>", tsg_id)?;
            wc::gate_on_terminals(*force, &format!("delete tenant service group {tsg_id}"))?;
            TenancyPlan::Delete {
                tsg_id,
                force: *force,
                format,
            }
        }
        TenancyCommand::Ancestors(TsgAncestorsArgs {
            tsg_id,
            sort,
            include_self,
            fields,
        }) => TenancyPlan::Ancestors {
            tsg_id: validate_tsg_id("<tsg-id>", tsg_id)?,
            sort: sort.as_deref().map(parse_sort).transpose()?,
            include_self: *include_self,
            fields: fields
                .as_deref()
                .map(|v| validate_nonblank("--fields", v))
                .transpose()?,
            format,
        },
        TenancyCommand::Children(TsgChildrenArgs {
            tsg_id,
            hierarchy,
            include_self,
        }) => TenancyPlan::Children {
            tsg_id: validate_tsg_id("<tsg-id>", tsg_id)?,
            hierarchy: *hierarchy,
            include_self: *include_self,
            format,
        },
    };
    Ok(Plan::Tenancy(Box::new(planned)))
}

struct PlatformConnection {
    default_output: Option<String>,
    clients: PlatformClients,
}

fn prepare_platform(invocation: &mut Invocation) -> Result<PlatformConnection, CliError> {
    let loaded = invocation.load_tenant()?;
    let tenant_name = loaded.name().to_owned();
    require_strata(&loaded.config, Some(&tenant_name))?;
    let default_output = loaded.config.default_output().map(str::to_owned);
    let clients = PlatformClients::build(
        &loaded.config,
        &invocation.session,
        &invocation.secrets,
        invocation.debug.as_ref(),
    )?;
    Ok(PlatformConnection {
        default_output,
        clients,
    })
}

async fn connect_platform(
    invocation: &mut Invocation,
    explicit: Option<Format>,
) -> Result<(PlatformClients, Format), CliError> {
    let conn = prepare_platform(invocation)?;
    let format = output::resolve_tenant_default(explicit, conn.default_output.as_deref());
    let token_opts = request_options(TOKEN_BUDGET)?;
    conn.clients
        .authenticate(Some(&token_opts), TOKEN_BUDGET)
        .await?;
    Ok((conn.clients, format))
}

fn write_options() -> Result<scm::RequestOptions, CliError> {
    read_options()?
        .with_retries(0)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Invalid request options"))
}

const TSG_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Display Name", "display_name"),
    Column::new("Parent ID", "parent_id"),
    Column::new("Support Contact", "support_contact"),
    Column::new("Vertical", "vertical"),
];

/// Execute a validated `airs tenancy` plan.
pub async fn dispatch(invocation: &mut Invocation, plan: TenancyPlan) -> Result<(), CliError> {
    match plan {
        TenancyPlan::List { hierarchy, format } => {
            let (clients, format) = connect_platform(invocation, format).await?;
            let opts = read_options()?;
            let resp = clients
                .tenancy
                .list(hierarchy.then_some(true), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "SCM Tenancy — Tenant Service Groups",
                "Accessible TSGs (/tenancy/v1/tenant_service_groups)",
                resp.items(),
                TSG_COLUMNS,
            )
        }
        TenancyPlan::Get { tsg_id, format } => {
            let (clients, format) = connect_platform(invocation, format).await?;
            let opts = read_options()?;
            let tsg = clients
                .tenancy
                .get(&tsg_id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "SCM Tenancy — Tenant Service Group",
                &format!("TSG {tsg_id}"),
                &tsg,
            )
        }
        TenancyPlan::Create {
            display_name,
            parent_id,
            support_contact,
            vertical,
            format,
        } => {
            let (clients, format) = connect_platform(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let mut req = TenantServiceGroupCreateRequest::new(display_name);
            if let Some(pid) = parent_id {
                req = req.with_parent_id(pid);
            }
            if let Some(contact) = support_contact {
                req = req.with_support_contact(contact);
            }
            if let Some(v) = vertical {
                req = req.with_vertical(v);
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = clients
                .tenancy
                .create(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "SCM Tenancy — Tenant Service Group",
                "Created Tenant Service Group",
                &created,
            )
        }
        TenancyPlan::Update {
            tsg_id,
            display_name,
            support_contact,
            vertical,
            format,
        } => {
            let (clients, format) = connect_platform(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let mut req = TenantServiceGroupUpdateRequest::new();
            if let Some(name) = display_name {
                req = req.with_display_name(name);
            }
            if let Some(contact) = support_contact {
                req = req.with_support_contact(contact);
            }
            if let Some(v) = vertical {
                req = req.with_vertical(v);
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let updated = clients
                .tenancy
                .update(&tsg_id, &req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "SCM Tenancy — Tenant Service Group",
                &format!("Updated TSG {tsg_id}"),
                &updated,
            )
        }
        TenancyPlan::Delete {
            tsg_id,
            force,
            format,
        } => {
            let conn = prepare_platform(invocation).map_err(super::nothing_changed)?;
            let format = output::resolve_tenant_default(format, conn.default_output.as_deref());
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete Tenant Service Group {tsg_id}?"),
                )?
            {
                return Ok(());
            }
            let token_opts = request_options(TOKEN_BUDGET)?;
            conn.clients
                .authenticate(Some(&token_opts), TOKEN_BUDGET)
                .await
                .map_err(super::nothing_changed)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let deleted = conn
                .clients
                .tenancy
                .delete(&tsg_id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            if format != Format::Json {
                invocation
                    .output
                    .success(&format!("Deleted Tenant Service Group {tsg_id}"));
            }
            render_item(
                &mut invocation.output,
                format,
                "SCM Tenancy — Tenant Service Group",
                &format!("Deleted TSG {tsg_id}"),
                &deleted,
            )
        }
        TenancyPlan::Ancestors {
            tsg_id,
            sort,
            include_self,
            fields,
            format,
        } => {
            let (clients, format) = connect_platform(invocation, format).await?;
            let mut query = TsgAncestorsOptions::new();
            if let Some(order) = sort {
                query = query.with_sort(order);
            }
            if include_self {
                query = query.with_include_self(true);
            }
            if let Some(f) = fields {
                query = query.with_fields(f);
            }
            let opts = read_options()?;
            let resp = clients
                .tenancy
                .list_ancestors(&tsg_id, &query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "SCM Tenancy — Ancestor TSGs",
                &format!("Ancestors of TSG {tsg_id}"),
                resp.items(),
                TSG_COLUMNS,
            )
        }
        TenancyPlan::Children {
            tsg_id,
            hierarchy,
            include_self,
            format,
        } => {
            let (clients, format) = connect_platform(invocation, format).await?;
            let mut query = TsgChildrenOptions::new();
            if hierarchy {
                query = query.with_hierarchy(true);
            }
            if include_self {
                query = query.with_include_self(true);
            }
            let opts = read_options()?;
            let resp = clients
                .tenancy
                .list_children(&tsg_id, &query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "SCM Tenancy — Child TSGs",
                &format!("Children of TSG {tsg_id}"),
                resp.items(),
                TSG_COLUMNS,
            )
        }
    }
}
