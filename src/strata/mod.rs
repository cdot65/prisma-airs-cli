//! Shared Strata Cloud Manager CLI foundation (`docs/STRATA_CLI_DESIGN.md`):
//! container scoping, ad-hoc input & secret helpers, bulk YAML/JSON backup/load,
//! pagination queries, client connection, and output rendering.

pub mod bulk;
pub mod container;
pub mod crud;
pub mod input;
pub mod list_query;
pub mod render;
pub mod rulebase;

use crate::clients::{SINGLE_REQUEST_BUDGET, StrataClients, TOKEN_BUDGET, WALK_BUDGET};
use crate::commands::Invocation;
use crate::error::{self, CliError, Operation, Phase, Plane, SdkContext};
use crate::tenant::config::{TenantConfig, require_strata};
use scm::RequestOptions;
use std::time::Duration;

/// Connected Strata Cloud Manager client along with the loaded tenant configuration.
pub struct StrataConnection {
    pub config: TenantConfig,
    pub clients: StrataClients,
    /// The name of the tenant the connection was made for (the explicit `--tenant`, else
    /// the active tenant), so recovery commands can name it.
    pub tenant: String,
}

/// Load the selected tenant, verify Strata credentials (`strataBearerToken` or `mgmt*`),
/// construct [`StrataClients`], and authenticate OAuth up front so token errors are
/// classified accurately before any API call.
pub async fn connect(
    invocation: &mut Invocation,
    region_override: Option<&str>,
) -> Result<StrataConnection, CliError> {
    let loaded = invocation.load_tenant()?;
    let tenant_name = loaded.name().to_owned();
    require_strata(&loaded.config, Some(&tenant_name))?;
    let clients = StrataClients::build(
        &loaded.config,
        region_override,
        &invocation.session,
        &invocation.secrets,
        invocation.debug.as_ref(),
    )?;
    let token_opts = request_options(TOKEN_BUDGET)?;
    clients
        .authenticate(Some(&token_opts), TOKEN_BUDGET)
        .await?;
    Ok(StrataConnection {
        config: loaded.config,
        clients,
        tenant: tenant_name,
    })
}

/// Build bounded `RequestOptions` for a single read or write call.
pub fn request_options(budget: Duration) -> Result<RequestOptions, CliError> {
    RequestOptions::with_timeout(budget)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Invalid request timeout"))
}

/// Default single-request options (60 s).
pub fn read_options() -> Result<RequestOptions, CliError> {
    request_options(SINGLE_REQUEST_BUDGET)
}

/// Full-walk options (300 s) for `--all`, `<name-or-id>` resolution, and `backup`.
pub fn walk_options() -> Result<RequestOptions, CliError> {
    request_options(WALK_BUDGET)
}

/// Map an `scm::Error` from a Strata API call into a secret-scrubbed [`CliError`].
pub fn map_error(
    invocation: &Invocation,
    err: &scm::Error,
    operation: Operation,
    budget: Duration,
) -> CliError {
    error::from_sdk(
        err,
        &SdkContext {
            plane: Plane::Management,
            phase: Phase::Api,
            operation,
            timeout: budget,
            secrets: &invocation.secrets,
        },
    )
}

/// Whether `text` is a canonical UUID (`8-4-4-4-12` hex digits), used by `<name-or-id>`
/// lookups to dispatch directly to `GET /{id}` vs `fetch(name)`.
pub fn is_uuid(text: &str) -> bool {
    uuid::Uuid::parse_str(text).is_ok()
}

/// Strip server-managed `id` (and optional container fields) from a JSON object before
/// sending a create or update body.
pub fn strip_id(map: &mut serde_json::Map<String, serde_json::Value>) {
    map.remove("id");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_detection_distinguishes_uuids_from_names() {
        assert!(is_uuid("35fb1b16-e94a-48ce-861e-55eb136b6069"));
        assert!(!is_uuid("web-server-01"));
        assert!(!is_uuid("12345678901234"));
    }
}
