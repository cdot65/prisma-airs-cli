//! Planning and execution for top-level `airs subscription` (alias `subscriptions`)
//! targeting `/subscription/v1/instances` and `/subscription/v1/licenses`.
//!
//! Secret hygiene: `instances list` registers and redacts sensitive fields such as
//! `auth_code` and `extra.wildfire_api_key` before printing in any output format.

use super::{Invocation, Plan};
use crate::cli::{
    SubscriptionCommand, SubscriptionCreateFreeArgs, SubscriptionGroup,
    SubscriptionInstancesCommand, SubscriptionInstancesListArgs, SubscriptionLicensesCommand,
    SubscriptionLicensesListArgs, SubscriptionOnboardArgs,
};
use crate::clients::{PlatformClients, SINGLE_REQUEST_BUDGET, TOKEN_BUDGET};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext, Operation, SecretSet};
use crate::output::{self, Format};
use crate::strata::input::read_document;
use crate::strata::render::{Column, render_item, render_json_list, render_list};
use crate::strata::{map_error, read_options, request_options};
use crate::tenant::config::require_strata;
use scm::shared::subscription::{
    AllocationType, CreateFreeInstanceRequest, LicenseAllocationItem, OnboardInstanceItem,
};
use serde_json::Value;
use std::path::PathBuf;

/// Validated plan for `airs subscription` commands.
pub enum SubscriptionPlan {
    InstancesList {
        with_children: bool,
        format: Option<Format>,
    },
    InstancesCreateFree {
        app_id: String,
        support_account_id: String,
        support_account_name: String,
        region: String,
        format: Option<Format>,
    },
    InstancesOnboard {
        input: OnboardInput,
        format: Option<Format>,
    },
    LicensesList {
        license_id: Option<String>,
        format: Option<Format>,
    },
}

pub enum OnboardInput {
    File(PathBuf),
    Inline(Box<OnboardInstanceItem>),
}

impl SubscriptionPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::InstancesList { .. } | Self::LicensesList { .. } => {
                InterruptContext::NoDataWritten
            }
            Self::InstancesCreateFree { .. } | Self::InstancesOnboard { .. } => {
                InterruptContext::NothingChanged
            }
        }
    }

    pub fn debug_policy(&self) -> DebugPolicy {
        DebugPolicy::Log
    }
}

fn validate_nonblank(label: &str, value: &str) -> Result<String, CliError> {
    if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {label}: must be non-empty without leading/trailing whitespace or control characters"
        )));
    }
    Ok(value.to_owned())
}

fn parse_allocation_item(raw: &str) -> Result<LicenseAllocationItem, CliError> {
    let mut parts = raw.splitn(3, ':');
    let app_id = parts.next().unwrap_or_default().trim();
    let license_type = parts.next().unwrap_or_default().trim();
    let allocation_size = parts.next().unwrap_or_default().trim();
    if app_id.is_empty() || license_type.is_empty() || allocation_size.is_empty() {
        return Err(CliError::usage(
            "Invalid --allocation: expected <app_id>:<license_type>:<allocation_size> (e.g. prisma_access:MU:500)",
        ));
    }
    Ok(LicenseAllocationItem::new(
        validate_nonblank("--allocation app_id", app_id)?,
        validate_nonblank("--allocation license_type", license_type)?,
        validate_nonblank("--allocation allocation_size", allocation_size)?,
    ))
}

fn parse_allocation_type(raw: &str) -> Result<AllocationType, CliError> {
    let clean = validate_nonblank("--allocation-type", raw)?;
    Ok(match clean.as_str() {
        "FULL" => AllocationType::Full,
        "SHARED" => AllocationType::Shared,
        _ => AllocationType::Custom(clean),
    })
}

/// Plan top-level `airs subscription ...`.
pub fn plan(group: &SubscriptionGroup, explicit: Option<&str>) -> Result<Plan, CliError> {
    let format = output::validate_explicit(explicit)?;
    let Some(command) = &group.command else {
        return Ok(Plan::GroupHelp(&["subscription"]));
    };
    match command {
        SubscriptionCommand::Instances(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["subscription", "instances"])),
            Some(cmd) => Ok(Plan::Subscription(Box::new(plan_instances(cmd, format)?))),
        },
        SubscriptionCommand::Licenses(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["subscription", "licenses"])),
            Some(SubscriptionLicensesCommand::List(SubscriptionLicensesListArgs {
                license_id,
            })) => Ok(Plan::Subscription(Box::new(
                SubscriptionPlan::LicensesList {
                    license_id: license_id
                        .as_deref()
                        .map(|v| validate_nonblank("--license-id", v))
                        .transpose()?,
                    format,
                },
            ))),
        },
    }
}

fn plan_instances(
    cmd: &SubscriptionInstancesCommand,
    format: Option<Format>,
) -> Result<SubscriptionPlan, CliError> {
    match cmd {
        SubscriptionInstancesCommand::List(SubscriptionInstancesListArgs { with_children }) => {
            Ok(SubscriptionPlan::InstancesList {
                with_children: *with_children,
                format,
            })
        }
        SubscriptionInstancesCommand::CreateFree(SubscriptionCreateFreeArgs {
            app_id,
            support_account_id,
            support_account_name,
            region,
            accept_eula,
        }) => {
            let app_id = validate_nonblank("--app-id", app_id)?;
            let support_account_id = validate_nonblank("--support-account-id", support_account_id)?;
            let support_account_name =
                validate_nonblank("--support-account-name", support_account_name)?;
            let region = validate_nonblank("--region", region)?;
            if !accept_eula {
                return Err(CliError::usage(
                    "Pass --accept-eula to confirm acceptance of the Palo Alto Networks EULA",
                ));
            }
            Ok(SubscriptionPlan::InstancesCreateFree {
                app_id,
                support_account_id,
                support_account_name,
                region,
                format,
            })
        }
        SubscriptionInstancesCommand::Onboard(args) => plan_onboard(args, format),
    }
}

fn plan_onboard(
    args: &SubscriptionOnboardArgs,
    format: Option<Format>,
) -> Result<SubscriptionPlan, CliError> {
    let has_inline = args.app_id.is_some()
        || args.allocation_type.is_some()
        || args.license_id.is_some()
        || args.platform_region.is_some()
        || args.tenant_id.is_some()
        || args.tsg_name.is_some()
        || !args.allocations.is_empty()
        || args.accept_eula;
    if let Some(file) = &args.file {
        if has_inline {
            return Err(CliError::usage(
                "--file cannot be combined with inline onboard flags (--app-id, --allocation-type, --license-id, --platform-region, --tenant-id, --tsg-name, --allocation, --accept-eula)",
            ));
        }
        return Ok(SubscriptionPlan::InstancesOnboard {
            input: OnboardInput::File(file.clone()),
            format,
        });
    }
    let app_id = args
        .app_id
        .as_deref()
        .ok_or_else(|| CliError::usage("--app-id is required (or supply --file)"))?;
    let mut item = OnboardInstanceItem::new(validate_nonblank("--app-id", app_id)?);
    if !args.allocations.is_empty() {
        let allocs = args
            .allocations
            .iter()
            .map(|a| parse_allocation_item(a))
            .collect::<Result<Vec<_>, _>>()?;
        item = item.with_allocation(allocs);
    }
    if let Some(t) = args.allocation_type.as_deref() {
        item = item.with_allocation_type(parse_allocation_type(t)?);
    }
    if args.accept_eula {
        item = item.with_eula_accepted(true);
    }
    if let Some(id) = args.license_id.as_deref() {
        item = item.with_license_id(validate_nonblank("--license-id", id)?);
    }
    if let Some(region) = args.platform_region.as_deref() {
        item = item.with_platform_region(validate_nonblank("--platform-region", region)?);
    }
    if let Some(tid) = args.tenant_id.as_deref() {
        item = item.with_tenant_id(validate_nonblank("--tenant-id", tid)?);
    }
    if let Some(name) = args.tsg_name.as_deref() {
        item = item.with_tsg_name(validate_nonblank("--tsg-name", name)?);
    }
    Ok(SubscriptionPlan::InstancesOnboard {
        input: OnboardInput::Inline(Box::new(item)),
        format,
    })
}

async fn connect_platform(
    invocation: &mut Invocation,
    explicit: Option<Format>,
) -> Result<(PlatformClients, Format), CliError> {
    let loaded = invocation.load_tenant()?;
    let tenant_name = loaded.name().to_owned();
    require_strata(&loaded.config, Some(&tenant_name))?;
    let format = output::resolve_tenant_default(explicit, loaded.config.default_output());
    let clients = PlatformClients::build(
        &loaded.config,
        &invocation.session,
        &invocation.secrets,
        invocation.debug.as_ref(),
    )?;
    let token_opts = request_options(TOKEN_BUDGET)?;
    clients
        .authenticate(Some(&token_opts), TOKEN_BUDGET)
        .await?;
    Ok((clients, format))
}

fn write_options() -> Result<scm::RequestOptions, CliError> {
    read_options()?
        .with_retries(0)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Invalid request options"))
}

const SENSITIVE_INSTANCE_KEYS: &[&str] = &[
    "auth_code",
    "wildfire_api_key",
    "api_key",
    "client_secret",
    "secret",
    "password",
    "token",
];

fn redact_sensitive_fields(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::Object(map) => {
            for (key, val) in map.iter_mut() {
                let lower = key.to_ascii_lowercase();
                let is_sensitive = SENSITIVE_INSTANCE_KEYS
                    .iter()
                    .any(|s| lower == *s || lower.ends_with(&format!("_{s}")));
                if is_sensitive {
                    if let Value::String(text) = val
                        && !text.is_empty()
                    {
                        secrets.add(text);
                        *text = "[REDACTED]".to_owned();
                    }
                } else {
                    redact_sensitive_fields(val, secrets);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                redact_sensitive_fields(item, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn scrub_registered_secrets(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::String(s) => {
            *s = secrets.scrub(s).to_owned();
        }
        Value::Array(items) => {
            for item in items {
                scrub_registered_secrets(item, secrets);
            }
        }
        Value::Object(map) => {
            for val in map.values_mut() {
                scrub_registered_secrets(val, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

const INSTANCE_COLUMNS: &[Column] = &[
    Column::new("App ID", "app_id"),
    Column::new("Instance ID", "instance_id"),
    Column::new("TSG ID", "tsg_id"),
    Column::new("Region", "region"),
    Column::new("Status", "status"),
    Column::new("License", "license_name"),
];

const LICENSE_COLUMNS: &[Column] = &[
    Column::new("App ID", "app_id"),
    Column::new("License ID", "license_id"),
    Column::new("Claimed By", "claim_by"),
    Column::new("Claimed At", "claim_at"),
];

/// Execute a validated `airs subscription` plan.
pub async fn dispatch(invocation: &mut Invocation, plan: SubscriptionPlan) -> Result<(), CliError> {
    match plan {
        SubscriptionPlan::InstancesList {
            with_children,
            format,
        } => {
            let (clients, format) = connect_platform(invocation, format).await?;
            let opts = read_options()?;
            let list = clients
                .instances
                .list(with_children.then_some(true), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut values: Vec<Value> = list
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational(
                        "AISEC_SDK_ERROR:Could not serialize subscription instances",
                    )
                })?;
            for value in &mut values {
                redact_sensitive_fields(value, &invocation.secrets);
            }
            for value in &mut values {
                scrub_registered_secrets(value, &invocation.secrets);
            }
            render_json_list(
                &mut invocation.output,
                format,
                "SCM Subscription — Instances",
                "Provisioned application instances (/subscription/v1/instances)",
                &values,
                INSTANCE_COLUMNS,
            )
        }
        SubscriptionPlan::InstancesCreateFree {
            app_id,
            support_account_id,
            support_account_name,
            region,
            format,
        } => {
            let (clients, format) = connect_platform(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let req = CreateFreeInstanceRequest::new(
                app_id,
                support_account_id,
                support_account_name,
                region,
                true,
            );
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = clients
                .instances
                .create_free_instance(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "SCM Subscription — Free Instance",
                "Provisioned free instance job",
                &created,
            )
        }
        SubscriptionPlan::InstancesOnboard { input, format } => {
            let items = match input {
                OnboardInput::Inline(item) => vec![*item],
                OnboardInput::File(path) => {
                    let doc = read_document(&path.to_string_lossy())?;
                    let shown = crate::files::shown(path.as_os_str());
                    let items: Vec<OnboardInstanceItem> = match doc {
                        Value::Array(_) => serde_json::from_value(doc).map_err(|_| {
                            CliError::usage(format!(
                                "{shown}: invalid onboard instances array (each item requires app_id)"
                            ))
                        })?,
                        Value::Object(_) => {
                            let one: OnboardInstanceItem = serde_json::from_value(doc).map_err(|_| {
                                CliError::usage(format!(
                                    "{shown}: invalid onboard instance object (requires app_id)"
                                ))
                            })?;
                            vec![one]
                        }
                        _ => {
                            return Err(CliError::usage(format!(
                                "{shown}: expected a JSON/YAML array of onboard items or a single onboard object"
                            )));
                        }
                    };
                    if items.is_empty() {
                        return Err(CliError::usage(format!(
                            "{shown}: onboard instances array must not be empty"
                        )));
                    }
                    items
                }
            };
            let (clients, format) = connect_platform(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let resp = clients
                .instances
                .onboard_instances(&items, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "SCM Subscription — Onboard Instances",
                "Onboard instances job submitted",
                &resp,
            )
        }
        SubscriptionPlan::LicensesList { license_id, format } => {
            let (clients, format) = connect_platform(invocation, format).await?;
            let opts = read_options()?;
            let list = clients
                .licenses
                .list(license_id.as_deref(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "SCM Subscription — Claimed Licenses",
                "Claimed licenses (/subscription/v1/licenses)",
                &list,
                LICENSE_COLUMNS,
            )
        }
    }
}
