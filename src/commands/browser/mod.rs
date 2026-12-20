//! Planning and dispatch for top-level `airs browser` (aliases `prisma-browser`, `seb`)
//! targeting Prisma Access Browser (`/seb-api/v1/*`).

pub mod core;
pub mod policy;

use super::{Invocation, Plan};
use crate::cli::{BrowserCommand, BrowserGroup};
use crate::clients::{PlatformClients, TOKEN_BUDGET};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext};
use crate::output::{self, Format};
use crate::strata::request_options;
use crate::tenant::config::require_strata;
use scm::prisma_browser::{ApplicationType, ConfigurationVersion, SortOrder};

/// Validated `airs browser` command plan.
pub enum BrowserPlan {
    Core(Box<core::BrowserCorePlan>),
    Policy(Box<policy::BrowserPolicyPlan>),
}

impl BrowserPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::Core(p) => p.interrupt_context(),
            Self::Policy(p) => p.interrupt_context(),
        }
    }

    pub fn debug_policy(&self) -> DebugPolicy {
        DebugPolicy::Log
    }
}

/// Plan top-level `airs browser ...`.
pub fn plan(group: &BrowserGroup, explicit: Option<&str>) -> Result<Plan, CliError> {
    let format = output::validate_explicit(explicit)?;
    if let Some(BrowserCommand::Policy(policy_group)) = &group.command {
        return policy::plan(policy_group, format);
    }
    core::plan(group, format)
}

/// Execute a validated `airs browser` plan.
pub async fn dispatch(invocation: &mut Invocation, plan: BrowserPlan) -> Result<(), CliError> {
    match plan {
        BrowserPlan::Core(p) => core::run(invocation, *p).await,
        BrowserPlan::Policy(p) => policy::run(invocation, *p).await,
    }
}

/// Shared connection helper for Prisma Access Browser (`PlatformClients::browser`).
pub(crate) async fn connect_browser(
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

/// Validate a non-blank string without leading/trailing whitespace or control characters.
pub(crate) fn validate_nonblank(label: &str, raw: &str) -> Result<String, CliError> {
    if raw.is_empty() || raw.trim() != raw || raw.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {label}: must be non-empty without leading/trailing whitespace or control characters"
        )));
    }
    Ok(raw.to_owned())
}

/// Validate a single URL path segment ID (matching `scm-sdk`'s `validate_segment`).
pub(crate) fn validate_segment(label: &str, raw: &str) -> Result<String, CliError> {
    let s = validate_nonblank(label, raw)?;
    let lower = s.to_ascii_lowercase();
    if s == "."
        || s == ".."
        || s.contains(['/', '\\', '?', '#'])
        || lower.contains("%2f")
        || lower.contains("%2e")
    {
        return Err(CliError::usage(format!(
            "Invalid {label}: path segment cannot be '.', '..', or contain '/', '\\', '?', '#', or encoded traversal"
        )));
    }
    Ok(s)
}

pub(crate) fn parse_sort_order(raw: &str) -> Result<SortOrder, CliError> {
    match raw {
        "asc" => Ok(SortOrder::Asc),
        "desc" => Ok(SortOrder::Desc),
        _ => Err(CliError::usage(format!(
            "Invalid --order '{}': expected asc or desc",
            output::terminal_safe(raw)
        ))),
    }
}

pub(crate) fn parse_config_version(raw: &str) -> Result<ConfigurationVersion, CliError> {
    let clean = validate_nonblank("--config-version", raw)?;
    Ok(match clean.as_str() {
        "draft" => ConfigurationVersion::Draft,
        "active" => ConfigurationVersion::Active,
        _ => ConfigurationVersion::Custom(clean),
    })
}

pub(crate) fn parse_app_type(flag: &str, raw: &str) -> Result<ApplicationType, CliError> {
    let clean = validate_nonblank(flag, raw)?;
    Ok(match clean.as_str() {
        "custom" => ApplicationType::Custom,
        "private" => ApplicationType::Private,
        "non-web" => ApplicationType::NonWeb,
        "localdesktopcustom" => ApplicationType::LocalDesktopCustom,
        "saas" => ApplicationType::Saas,
        "remote" => ApplicationType::Remote,
        _ => ApplicationType::Other(clean),
    })
}

pub(crate) fn parse_u32(flag: &str, raw: &str) -> Result<u32, CliError> {
    raw.parse::<u32>().map_err(|_| {
        CliError::usage(format!(
            "Invalid {flag} '{}': expected a non-negative integer",
            output::terminal_safe(raw)
        ))
    })
}

pub(crate) fn parse_kv_param(raw: &str) -> Result<(String, String), CliError> {
    let Some((k, v)) = raw.split_once('=') else {
        return Err(CliError::usage("Invalid --param: expected key=value"));
    };
    Ok((
        validate_nonblank("--param key", k)?,
        validate_nonblank("--param value", v)?,
    ))
}

pub(crate) fn write_options() -> Result<scm::RequestOptions, CliError> {
    crate::strata::read_options()?
        .with_retries(0)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Invalid request options"))
}
