//! The plan of `airs workflows gateway-provider-onboard`: every check that needs no
//! tenant and no network (exit 2 before any request), and the request bodies it
//! validates against their SDK schemas.

use crate::cli::WorkflowGatewayProviderOnboardArgs;
pub(super) use crate::commands::gateway_write_plan::PROVIDER_PLACEHOLDER;
use crate::commands::gateway_write_plan::check_base_url;
use crate::commands::write_common as wc;
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext};
use crate::gateway::writes::{Typed, Write};
use crate::gateway::{self, body};
use crate::output::Format;
use crate::tenant::config::js_trim;
use serde_json::{Value, json};
use std::ffi::OsString;

/// The non-interactive refusal's action (`refusing to <action> without --force ...`).
const ACTION: &str = "onboard an AI Gateway provider integration";
/// The organisation of the plan-time schema check (the tenant's TSG replaces it).
const ORG_PLACEHOLDER: &str = "0";
const CREDENTIAL_REQUIRED: &str = "A provider credential is required to create an integration: run in a terminal to be prompted, or pass --key-file <path> or --key-stdin (piped)";

/// The catalog entry of a new integration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderRef {
    /// `--ai-provider-id`, or an `--ai-provider` UUID: used as given (no catalog read).
    Id(String),
    /// An `--ai-provider` slug or display name, matched over the catalog.
    Reference(String),
}

/// Where the new integration's credential comes from (never argv).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeySource {
    File(OsString),
    Stdin,
    /// The hidden `? Provider API key:` prompt (interactive sessions only), or no key flag
    /// under `--dry-run`, which never prompts and so needs no terminal.
    Prompt,
}

/// A new integration (`--ai-provider[-id]`, `--name`, `--slug`, the credential).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewIntegration {
    pub provider: ProviderRef,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub key: KeySource,
}

/// The integration the models and workspaces are attached to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntegrationTarget {
    Create(Box<NewIntegration>),
    /// `--existing-integration <uuid|slug>` (a UUID lowercased).
    Existing(String),
}

/// Validated offline plan for `airs workflows gateway-provider-onboard`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayProviderOnboardPlan {
    /// Workspace references, trimmed and deduplicated in order.
    pub workspaces: Vec<String>,
    pub integration: IntegrationTarget,
    pub base_url: Option<String>,
    /// The bare `--base-url` hostname the egress step checks (`None` without `--base-url`
    /// or with `--skip-egress-allowlist`).
    pub egress_host: Option<String>,
    pub skip_egress: bool,
    /// Raw upstream model ids, deduplicated in order.
    pub models: Vec<String>,
    pub keep_catalog_models: bool,
    /// `--global-access` (`None`: `false` for a new integration, the stored setting for a
    /// reused one).
    pub global_access: Option<bool>,
    pub force: bool,
    pub dry_run: bool,
    pub format: Option<Format>,
}

impl GatewayProviderOnboardPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        InterruptContext::NothingChanged
    }

    /// The reads run even under `--dry-run`, so `--debug` always logs.
    pub fn debug_policy(&self) -> DebugPolicy {
        DebugPolicy::Log
    }

    pub(super) fn new_integration(&self) -> Option<&NewIntegration> {
        match &self.integration {
            IntegrationTarget::Create(new) => Some(new),
            IntegrationTarget::Existing(_) => None,
        }
    }
}

/// Plan the workflow: every check that needs no tenant, then the non-interactive
/// refusal (exit 2 before any request). Creating an integration off a terminal needs
/// `--key-file` or `--key-stdin`, except under `--dry-run`, which never prompts for the
/// credential.
pub fn plan(
    args: &WorkflowGatewayProviderOnboardArgs,
    format: Option<Format>,
) -> Result<GatewayProviderOnboardPlan, CliError> {
    let workspaces = workspace_refs(&args.workspace)?;
    let models = model_ids(&args.model)?;
    let integration = integration_target(args)?;
    let global_access = args
        .global_access
        .as_deref()
        .map(|value| body::boolean("--global-access", value))
        .transpose()?;
    let egress_host = match &args.base_url {
        Some(url) => {
            let parsed = check_base_url(url)?;
            if args.skip_egress_allowlist {
                None
            } else {
                Some(egress_host(&parsed)?)
            }
        }
        None => None,
    };
    let plan = GatewayProviderOnboardPlan {
        workspaces,
        integration,
        base_url: args.base_url.clone(),
        egress_host,
        skip_egress: args.skip_egress_allowlist,
        models,
        keep_catalog_models: args.keep_catalog_models,
        global_access,
        force: args.force,
        dry_run: args.dry_run,
        format,
    };
    check_bodies(&plan)?;
    if !plan.dry_run && !plan.force {
        wc::gate_on_terminals(false, ACTION)?;
    }
    Ok(plan)
}

pub(super) fn usage(message: impl Into<String>) -> CliError {
    CliError::usage(message)
}

/// `--workspace`, repeatable: at least one, none empty, duplicates dropped.
fn workspace_refs(values: &[String]) -> Result<Vec<String>, CliError> {
    if values.is_empty() {
        return Err(usage(
            "At least one --workspace <uuid|slug|name> is required",
        ));
    }
    let mut refs: Vec<String> = Vec::new();
    for value in values {
        let reference = js_trim(value);
        if reference.is_empty() {
            return Err(usage("--workspace cannot be empty"));
        }
        if !refs.iter().any(|known| known == reference) {
            refs.push(reference.to_owned());
        }
    }
    Ok(refs)
}

/// `--model`, repeatable: raw upstream ids only. `@<slug>/<model>` is the inference
/// reference the workflow prints at the end, never a model binding.
fn model_ids(values: &[String]) -> Result<Vec<String>, CliError> {
    if values.is_empty() {
        return Err(usage("At least one --model <raw-model-id> is required"));
    }
    let mut ids: Vec<String> = Vec::new();
    for value in values {
        let id = js_trim(value);
        if id.is_empty() {
            return Err(usage("--model cannot be empty"));
        }
        if id.starts_with('@') {
            return Err(usage(format!(
                "Invalid --model '{}': pass the raw upstream model id (e.g. qwen3-32b); @<provider-slug>/<model> is the inference model reference, which this workflow prints when it is done",
                gateway::shown(id)
            )));
        }
        if id.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(usage(format!(
                "Invalid --model '{}': a model id contains no whitespace",
                gateway::shown(id)
            )));
        }
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_owned());
        }
    }
    Ok(ids)
}

/// `--existing-integration`, or the creation flags of a new integration.
fn integration_target(
    args: &WorkflowGatewayProviderOnboardArgs,
) -> Result<IntegrationTarget, CliError> {
    if let Some(existing) = &args.existing_integration {
        let creation_only = [
            ("--ai-provider", args.ai_provider.is_some()),
            ("--ai-provider-id", args.ai_provider_id.is_some()),
            ("--name", args.name.is_some()),
            ("--slug", args.slug.is_some()),
            ("--description", args.description.is_some()),
            ("--key-file", args.key_file.is_some()),
            ("--key-stdin", args.key_stdin),
        ];
        if let Some((flag, _)) = creation_only.iter().find(|(_, given)| *given) {
            return Err(usage(format!(
                "{flag} applies only when creating an integration; drop it when reusing one with --existing-integration"
            )));
        }
        let reference = js_trim(existing);
        if reference.is_empty() {
            return Err(usage("--existing-integration cannot be empty"));
        }
        return Ok(IntegrationTarget::Existing(
            if crate::pagination::is_uuid(reference) {
                reference.to_ascii_lowercase()
            } else {
                reference.to_owned()
            },
        ));
    }
    let provider = match (&args.ai_provider, &args.ai_provider_id) {
        (Some(_), Some(_)) => {
            return Err(usage("Use --ai-provider or --ai-provider-id, not both"));
        }
        (Some(reference), None) => {
            let wanted = js_trim(reference);
            if wanted.is_empty() {
                return Err(usage("--ai-provider cannot be empty"));
            }
            if crate::pagination::is_uuid(wanted) {
                ProviderRef::Id(wanted.to_ascii_lowercase())
            } else {
                ProviderRef::Reference(wanted.to_owned())
            }
        }
        (None, Some(id)) => {
            gateway::check_uuid("aiProviderId", id)?;
            ProviderRef::Id(id.to_ascii_lowercase())
        }
        (None, None) => {
            return Err(usage(
                "Creating an integration needs --ai-provider <slug-or-name> or --ai-provider-id <uuid> (or reuse one with --existing-integration <id-or-slug>)",
            ));
        }
    };
    let required = |value: &Option<String>, flag: &str| -> Result<String, CliError> {
        match value.as_deref().map(js_trim) {
            Some(text) if !text.is_empty() => Ok(text.to_owned()),
            _ => Err(usage(format!(
                "{flag} is required to create an integration (or reuse one with --existing-integration <id-or-slug>)"
            ))),
        }
    };
    let name = required(&args.name, "--name")?;
    let slug = required(&args.slug, "--slug")?;
    let key = match (&args.key_file, args.key_stdin) {
        (Some(_), true) => return Err(usage("Use only one of --key-file or --key-stdin")),
        (Some(path), false) => KeySource::File(path.clone()),
        (None, true) => KeySource::Stdin,
        (None, false) => {
            // A dry run never prompts for the credential (`acquire_key`), so it needs no
            // terminal.
            if !args.dry_run && !crate::input::Terminals::detect().interactive() {
                return Err(usage(CREDENTIAL_REQUIRED));
            }
            KeySource::Prompt
        }
    };
    Ok(IntegrationTarget::Create(Box::new(NewIntegration {
        provider,
        name,
        slug,
        description: args.description.clone(),
        key,
    })))
}

/// The bare hostname of `--base-url` for the egress allowlist: a DNS name, never an IP
/// literal.
pub(super) fn egress_host(url: &url::Url) -> Result<String, CliError> {
    match url.host() {
        Some(url::Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            if dns_hostname(&domain) {
                Ok(domain)
            } else {
                Err(usage(format!(
                    "Invalid --base-url: '{}' is not a valid DNS hostname for the egress allowlist (or pass --skip-egress-allowlist to manage egress yourself)",
                    gateway::shown(&domain)
                )))
            }
        }
        Some(host) => Err(usage(format!(
            "Invalid --base-url: the host {host} is an IP address; the egress allowlist takes a DNS hostname (or pass --skip-egress-allowlist to manage egress yourself)"
        ))),
        None => Err(usage(
            "Invalid --base-url: AISEC_USER_REQUEST_PAYLOAD_ERROR:custom host must be an absolute http(s) URL including its API prefix",
        )),
    }
}

/// RFC 1123 hostname with at least two labels: `[a-z0-9-]` labels of 1–63 characters,
/// no leading or trailing hyphen, 253 characters in all.
pub(super) fn dns_hostname(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// The request bodies against their SDK schemas with placeholders for what only the
/// tenant knows (exit 2 before any request).
fn check_bodies(plan: &GatewayProviderOnboardPlan) -> Result<(), CliError> {
    if let Some(host) = &plan.egress_host {
        Typed::parse(
            &Write::EgressAllowlistCreate,
            &egress_body(host, plan.new_integration().map_or("x", |new| &new.slug)),
            None,
        )?;
    }
    let slug = match &plan.integration {
        IntegrationTarget::Create(new) => {
            let provider = match &new.provider {
                ProviderRef::Id(id) => id.as_str(),
                ProviderRef::Reference(_) => PROVIDER_PLACEHOLDER,
            };
            Typed::parse(
                &Write::IntegrationCreate,
                &create_body(
                    ORG_PLACEHOLDER,
                    provider,
                    new,
                    plan.base_url.as_deref(),
                    "x",
                ),
                None,
            )?;
            new.slug.clone()
        }
        IntegrationTarget::Existing(_) => "x".to_owned(),
    };
    Typed::parse(
        &Write::ModelsSet(PROVIDER_PLACEHOLDER.into()),
        &models_body(&plan.models, &[], plan.keep_catalog_models),
        None,
    )?;
    Typed::parse(
        &Write::IntegrationWorkspacesSet(PROVIDER_PLACEHOLDER.into()),
        &bind_body(
            &[PROVIDER_PLACEHOLDER.into()],
            &json!({"enabled": plan.global_access.unwrap_or(false)}),
            &slug,
        ),
        None,
    )?;
    Ok(())
}

pub(super) fn egress_body(host: &str, slug: &str) -> Value {
    json!({
        "domain": host,
        "description": format!("AI Gateway provider integration {slug}"),
    })
}

/// `POST /integrations`: the custom host as `integrations create --base-url` maps it.
pub(super) fn create_body(
    org: &str,
    provider: &str,
    new: &NewIntegration,
    base_url: Option<&str>,
    key: &str,
) -> Value {
    let mut body = json!({
        "organisation_id": org,
        "ai_provider_id": provider,
        "name": new.name,
        "slug": new.slug,
        "key": key,
    });
    if let Some(description) = &new.description {
        body["description"] = json!(description);
    }
    if let Some(url) = base_url {
        body["configurations"] = json!({"provider_auth_type": "apiKey", "custom_host": url});
    }
    body
}

/// `PUT /integrations/{id}/models`: the targets enabled; unless `keep`, the other enabled
/// models disabled and `allow_all_models: false` (the endpoint changes only the slugs it
/// lists, issue #8).
pub(super) fn models_body(targets: &[String], disable: &[String], keep: bool) -> Value {
    let mut models: Vec<Value> = targets
        .iter()
        .map(|slug| json!({"slug": slug, "enabled": true}))
        .collect();
    if keep {
        return json!({"models": models});
    }
    models.extend(
        disable
            .iter()
            .map(|slug| json!({"slug": slug, "enabled": false})),
    );
    json!({"models": models, "allow_all_models": false})
}

/// `PUT /integrations/{id}/workspaces`: `--workspace-binding <ws>=true
/// --preserve-existing --create-default-provider true --default-provider-slug <slug>
/// --global-access <bool>`, `global` being the whole `global_workspace_access` object.
pub(super) fn bind_body(workspaces: &[String], global: &Value, slug: &str) -> Value {
    json!({
        "workspaces": workspaces
            .iter()
            .map(|id| json!({"id": id, "enabled": true}))
            .collect::<Vec<_>>(),
        "global_workspace_access": global,
        "override_existing_workspace_access": false,
        "create_default_provider": true,
        "default_provider_slug": slug,
    })
}
