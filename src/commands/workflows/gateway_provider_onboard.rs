//! `airs workflows gateway-provider-onboard` (visible alias `gateway-model-onboard`,
//! issue #8): onboard an AI Gateway provider integration and expose raw upstream models in
//! one or more workspaces, the manual sequence of `docs-site/docs/commands/gateway.md`
//! ("Onboarding a provider integration and model") as one guided command.
//!
//! Steps, each a [`StepReceipt`]:
//! 1. resolve the workspaces (admin-plane list: UUID, slug or unique display name) and the
//!    provider catalog entry (`--ai-provider` slug or name, `openai` also matching
//!    `open-ai`; or `--ai-provider-id`);
//! 2. add the `--base-url` hostname to the egress allowlist when it is absent;
//! 3. create the integration (credential from `--key-file`, `--key-stdin` or the hidden
//!    prompt, never argv) or reuse `--existing-integration`;
//! 4. enable the `--model` ids; unless `--keep-catalog-models`, set `allow_all_models:
//!    false` and disable every other enabled model (`PUT /integrations/{id}/models` only
//!    changes the slugs it lists);
//! 5. bind the workspaces, preserving other bindings, with a default provider named after
//!    the integration and global access explicitly off unless `--global-access true`;
//! 6. verify the workspace provider is listed on each workspace's data plane.
//!
//! Everything that needs no tenant is checked during planning (exit 2, nothing sent).
//! The run reads first, asks one confirmation that summarises every planned change
//! (unless `--force`; `--dry-run` stops after the reads), then writes once each without
//! retries. A stop after the first write prints the receipt with `resumeCommands`.

use super::{
    BANNER_SUBTITLE, BANNER_TITLE, StepReceipt, StepStatus, WorkflowStatus, safe_field, scrub_line,
};
use crate::cli::WorkflowGatewayProviderOnboardArgs;
use crate::clients::{GatewayClients, SINGLE_REQUEST_BUDGET, TOKEN_BUDGET};
use crate::commands::gateway_write_plan::{PROVIDER_PLACEHOLDER, check_base_url};
use crate::commands::gateway_writes::read_key_file;
use crate::commands::write_common as wc;
use crate::commands::{Invocation, nothing_changed};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext};
use crate::gateway::provider::{self, CatalogEntry};
use crate::gateway::resolve::{self, ListRead, ListStatus, Row};
use crate::gateway::writes::{Typed, Write};
use crate::gateway::{self, GwPlane, body, views, withhold};
use crate::json::{OValue, page_value};
use crate::output::{Format, terminal_safe};
use crate::render::{pretty, table};
use crate::store::PROGRAM;
use crate::tenant::config::js_trim;
use scm::airs::gateway::{
    AIGatewayWorkspaceScopedListOptions, EgressAllowlistListOptions, GatewayIntegrationsListOptions,
};
use serde_json::{Value, json};
use std::ffi::OsString;

const WORKFLOW: &str = "gateway-provider-onboard";
/// The non-interactive refusal's action (`refusing to <action> without --force ...`).
const ACTION: &str = "onboard an AI Gateway provider integration";
/// Rows per list read (integrations, egress allowlist).
const PAGE_SIZE: u32 = 100;
/// The organisation of the plan-time schema check (the tenant's TSG replaces it).
const ORG_PLACEHOLDER: &str = "0";
const KEY_STDIN: &str = "--key-stdin reads one credential from piped stdin, e.g. 'airs workflows gateway-provider-onboard ... --key-stdin < provider.key'; in a terminal, omit every key flag to be prompted";
const CREDENTIAL_REQUIRED: &str = "A provider credential is required to create an integration: run in a terminal to be prompted, or pass --key-file <path> or --key-stdin (piped)";
const INFERENCE_KEY: &str = "gatewayInferenceEndpoint";

// ---------------------------------------------------------------------------
// The plan (no tenant, no network)
// ---------------------------------------------------------------------------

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
    /// The hidden `? Provider API key:` prompt (interactive sessions only).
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
    pub global_access: bool,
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

    fn new_integration(&self) -> Option<&NewIntegration> {
        match &self.integration {
            IntegrationTarget::Create(new) => Some(new),
            IntegrationTarget::Existing(_) => None,
        }
    }
}

/// Plan the workflow: every check that needs no tenant, then the non-interactive
/// refusal (exit 2 before any request).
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
        .transpose()?
        .unwrap_or(false);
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

fn usage(message: impl Into<String>) -> CliError {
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
            if !crate::input::Terminals::detect().interactive() {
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
fn egress_host(url: &url::Url) -> Result<String, CliError> {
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
fn dns_hostname(host: &str) -> bool {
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
        &bind_body(&[PROVIDER_PLACEHOLDER.into()], plan.global_access, &slug),
        None,
    )?;
    Ok(())
}

fn egress_body(host: &str, slug: &str) -> Value {
    json!({
        "domain": host,
        "description": format!("AI Gateway provider integration {slug}"),
    })
}

/// `POST /integrations`: the custom host as `integrations create --base-url` maps it.
fn create_body(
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
fn models_body(targets: &[String], disable: &[String], keep: bool) -> Value {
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
/// --global-access <bool>`.
fn bind_body(workspaces: &[String], global: bool, slug: &str) -> Value {
    json!({
        "workspaces": workspaces
            .iter()
            .map(|id| json!({"id": id, "enabled": true}))
            .collect::<Vec<_>>(),
        "global_workspace_access": {"enabled": global},
        "override_existing_workspace_access": false,
        "create_default_provider": true,
        "default_provider_slug": slug,
    })
}

// ---------------------------------------------------------------------------
// The receipt
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
struct WorkspaceRow {
    id: String,
    slug: String,
    name: String,
}

impl WorkspaceRow {
    fn shown(&self) -> String {
        if self.name.is_empty() {
            self.id.clone()
        } else {
            format!("'{}'", self.name)
        }
    }
}

#[derive(Clone, Debug)]
struct Receipt {
    status: WorkflowStatus,
    dry_run: bool,
    tsg_id: String,
    workspaces: Vec<WorkspaceRow>,
    provider_id: Option<String>,
    provider_slug: Option<String>,
    integration_id: Option<String>,
    integration_slug: String,
    egress_domain: Option<String>,
    models: Vec<String>,
    /// The other enabled models the run disables (`None` until a new integration's
    /// models are read).
    disabled_models: Option<Vec<String>>,
    keep_catalog_models: bool,
    global_access: bool,
    steps: Vec<StepReceipt>,
    test_commands: Vec<String>,
    resume_commands: Vec<String>,
}

impl Receipt {
    fn to_ovalue(&self) -> OValue {
        let text = |value: &str| OValue::String(value.to_owned());
        let texts = |values: &[String]| OValue::Array(values.iter().map(|v| text(v)).collect());
        let mut entries = vec![
            ("workflow".to_owned(), text(WORKFLOW)),
            ("status".to_owned(), text(self.status.as_str())),
            ("dryRun".to_owned(), OValue::Bool(self.dry_run)),
            ("tsgId".to_owned(), text(&self.tsg_id)),
            (
                "workspaces".to_owned(),
                OValue::Array(
                    self.workspaces
                        .iter()
                        .map(|ws| {
                            OValue::Object(vec![
                                ("id".to_owned(), text(&ws.id)),
                                ("slug".to_owned(), text(&ws.slug)),
                                ("name".to_owned(), text(&ws.name)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ];
        if let Some(id) = &self.provider_id {
            entries.push(("providerId".to_owned(), text(id)));
        }
        if let Some(slug) = &self.provider_slug {
            entries.push(("providerSlug".to_owned(), text(slug)));
        }
        if let Some(id) = &self.integration_id {
            entries.push(("integrationId".to_owned(), text(id)));
        }
        entries.push(("integrationSlug".to_owned(), text(&self.integration_slug)));
        if let Some(domain) = &self.egress_domain {
            entries.push(("egressDomain".to_owned(), text(domain)));
        }
        entries.push(("models".to_owned(), texts(&self.models)));
        if let Some(disabled) = &self.disabled_models {
            entries.push(("disabledModels".to_owned(), texts(disabled)));
        }
        entries.push((
            "keepCatalogModels".to_owned(),
            OValue::Bool(self.keep_catalog_models),
        ));
        entries.push(("globalAccess".to_owned(), OValue::Bool(self.global_access)));
        let steps = self
            .steps
            .iter()
            .map(|step| {
                OValue::Object(vec![
                    ("step".to_owned(), text(step.step)),
                    ("status".to_owned(), text(step.status.as_str())),
                    ("target".to_owned(), text(&step.target)),
                    ("detail".to_owned(), text(&step.detail)),
                ])
            })
            .collect();
        entries.push(("steps".to_owned(), OValue::Array(steps)));
        if self.status != WorkflowStatus::Failed {
            entries.push(("testCommands".to_owned(), texts(&self.test_commands)));
        }
        entries.push(("resumeCommands".to_owned(), texts(&self.resume_commands)));
        OValue::Object(entries)
    }

    fn push(&mut self, step: &'static str, status: StepStatus, target: &str, detail: String) {
        self.steps.push(StepReceipt {
            step,
            status,
            target: target.to_owned(),
            detail,
        });
    }

    /// The steps after a stop, each `skipped`.
    fn skip_from(&mut self, stage: Stage) {
        const NOT_RUN: &str = "Not run: an earlier step did not complete";
        let slug = self.integration_slug.clone();
        if stage <= Stage::Egress {
            let host = self.egress_domain.clone().unwrap_or_default();
            self.push(
                "egress_allowlist",
                StepStatus::Skipped,
                &host,
                NOT_RUN.into(),
            );
        }
        if stage <= Stage::Integration {
            self.push(
                "create_integration",
                StepStatus::Skipped,
                &slug,
                NOT_RUN.into(),
            );
        }
        if stage <= Stage::Models {
            self.push("set_models", StepStatus::Skipped, &slug, NOT_RUN.into());
        }
        if stage <= Stage::Bind {
            let target = self.workspace_ids().join(", ");
            self.push(
                "bind_workspaces",
                StepStatus::Skipped,
                &target,
                NOT_RUN.into(),
            );
        }
        for ws in self.workspaces.clone() {
            self.push(
                "verify_provider",
                StepStatus::Skipped,
                &ws.id,
                NOT_RUN.into(),
            );
        }
    }

    fn workspace_ids(&self) -> Vec<String> {
        self.workspaces.iter().map(|ws| ws.id.clone()).collect()
    }
}

/// The write stages, in order (a stop skips the later ones).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Egress,
    Integration,
    Models,
    Bind,
    Verify,
}

fn render(invocation: &mut Invocation, receipt: &Receipt, format: Format) -> Result<(), CliError> {
    let mut raw = receipt.to_ovalue();
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    let tests = if receipt.status == WorkflowStatus::Failed {
        &[][..]
    } else {
        &receipt.test_commands[..]
    };
    match format {
        Format::Json => views::json(&mut invocation.output, &raw),
        Format::Table => {
            let rows: Vec<Vec<String>> = raw
                .get("steps")
                .and_then(OValue::as_array)
                .unwrap_or_default()
                .iter()
                .map(|step| {
                    vec![
                        safe_field(step, "step"),
                        safe_field(step, "status"),
                        safe_field(step, "target"),
                        safe_field(step, "detail"),
                    ]
                })
                .collect();
            let rendered = table::table(&["Step", "Status", "Target", "Detail"], &rows);
            invocation.output.data_line(&rendered);
            for (title, commands) in [
                ("Test commands:", tests),
                ("Resume commands:", &receipt.resume_commands[..]),
            ] {
                if commands.is_empty() {
                    continue;
                }
                invocation.output.status(title);
                for command in commands {
                    let safe = scrub_line(command, &invocation.secrets);
                    invocation.output.status(&format!("  {safe}"));
                }
            }
            Ok(())
        }
        Format::Pretty => {
            pretty::banner(&mut invocation.output, BANNER_TITLE, Some(BANNER_SUBTITLE));
            let list = |key: &str| -> String {
                raw.get(key)
                    .and_then(OValue::as_array)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(OValue::as_str)
                    .map(|item| terminal_safe(item).into_owned())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let workspaces = raw
                .get("workspaces")
                .and_then(OValue::as_array)
                .unwrap_or_default()
                .iter()
                .map(|ws| format!("{} ({})", safe_field(ws, "name"), safe_field(ws, "id")))
                .collect::<Vec<_>>()
                .join(", ");
            let integration = match raw.get("integrationId") {
                Some(_) => format!(
                    "{} ({})",
                    safe_field(&raw, "integrationSlug"),
                    safe_field(&raw, "integrationId")
                ),
                None => format!("{} (new)", safe_field(&raw, "integrationSlug")),
            };
            let mut summary = vec![
                ("Workflow", safe_field(&raw, "workflow")),
                ("Status", safe_field(&raw, "status")),
                ("TSG", safe_field(&raw, "tsgId")),
                ("Integration", integration),
            ];
            match (raw.get("providerSlug"), raw.get("providerId")) {
                (Some(_), _) => summary.push(("Provider", safe_field(&raw, "providerSlug"))),
                (None, Some(_)) => summary.push(("Provider", safe_field(&raw, "providerId"))),
                (None, None) => {}
            }
            summary.push(("Workspaces", workspaces));
            summary.push(("Models", list("models")));
            if raw.get("disabledModels").is_some() {
                let disabled = list("disabledModels");
                summary.push((
                    "Disabled models",
                    if disabled.is_empty() {
                        "none".to_owned()
                    } else {
                        disabled
                    },
                ));
            }
            if raw.get("egressDomain").is_some() {
                summary.push(("Egress domain", safe_field(&raw, "egressDomain")));
            }
            summary.push(("Global access", safe_field(&raw, "globalAccess")));
            if receipt.dry_run {
                summary.push(("Mode", "dry-run (reads only, nothing changed)".to_owned()));
            }
            pretty::section(&mut invocation.output, "Summary");
            pretty::key_value(&mut invocation.output, &summary);

            pretty::section(&mut invocation.output, "Steps");
            let step_values = raw
                .get("steps")
                .and_then(OValue::as_array)
                .unwrap_or_default();
            for (step, raw_step) in receipt.steps.iter().zip(step_values.iter()) {
                let name = safe_field(raw_step, "step");
                let status = safe_field(raw_step, "status");
                let detail = safe_field(raw_step, "detail");
                pretty::bullet(
                    &mut invocation.output,
                    &format!("{name} [{status}]: {detail}"),
                    step.status.bullet(),
                );
            }
            if !tests.is_empty() {
                pretty::section(&mut invocation.output, "Test");
                for command in tests {
                    let safe = scrub_line(command, &invocation.secrets);
                    pretty::bullet(&mut invocation.output, &safe, pretty::Bullet::Neutral);
                }
            }
            if !receipt.resume_commands.is_empty() {
                pretty::section(&mut invocation.output, "Resume Commands");
                for command in &receipt.resume_commands {
                    let safe = scrub_line(command, &invocation.secrets);
                    pretty::bullet(&mut invocation.output, &safe, pretty::Bullet::Warn);
                }
            }
            invocation.output.data_line("");
            Ok(())
        }
    }
}

/// Render the failed receipt and commit it to stdout before the error, so a caller
/// parsing `--output json` still gets the ids and `resumeCommands`.
fn render_failure(
    invocation: &mut Invocation,
    receipt: &mut Receipt,
    format: Format,
    error: CliError,
) -> Result<(), CliError> {
    receipt.status = WorkflowStatus::Failed;
    render(invocation, receipt, format)?;
    invocation.output.commit_data()?;
    Err(error)
}

// ---------------------------------------------------------------------------
// Shell commands (test and resume)
// ---------------------------------------------------------------------------

/// POSIX single-quoting when the argument needs it.
fn quote(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "@%+=:,./_-".contains(c));
    if plain {
        arg.to_owned()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

fn program(invocation: &Invocation) -> String {
    match &invocation.tenant_flag {
        Some(tenant) => format!("{PROGRAM} --tenant {}", quote(tenant)),
        None => PROGRAM.to_owned(),
    }
}

fn test_commands(invocation: &Invocation, slug: &str, models: &[String]) -> Vec<String> {
    let program = program(invocation);
    models
        .iter()
        .map(|model| {
            format!(
                "{program} gateway inference chat --model {} -- \"Say hello\"",
                quote(&format!("@{slug}/{model}"))
            )
        })
        .collect()
}

/// The flags every rerun repeats: the workspaces (by UUID) and models, and the opt-ins.
fn common_flags(plan: &GatewayProviderOnboardPlan, workspaces: &[WorkspaceRow]) -> String {
    let mut flags = String::new();
    for ws in workspaces {
        flags.push_str(&format!(" --workspace {}", quote(&ws.id)));
    }
    for model in &plan.models {
        flags.push_str(&format!(" --model {}", quote(model)));
    }
    if plan.keep_catalog_models {
        flags.push_str(" --keep-catalog-models");
    }
    if plan.global_access {
        flags.push_str(" --global-access true");
    }
    flags
}

/// `--base-url` as a rerun repeats it: a URL with credentials, a query or a fragment is
/// never printed (`<url>` stands in).
fn shown_url(url: &str) -> String {
    let printable = url::Url::parse(url).is_ok_and(|parsed| {
        parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.query().is_none()
            && parsed.fragment().is_none()
    });
    if printable {
        quote(url)
    } else {
        "<url>".to_owned()
    }
}

/// Rerun against an integration that exists: past the egress step, unless
/// `egress_pending` (then `--base-url` is repeated so the step runs again).
fn resume_existing(
    invocation: &Invocation,
    plan: &GatewayProviderOnboardPlan,
    workspaces: &[WorkspaceRow],
    integration: &str,
    egress_pending: bool,
) -> String {
    let egress = match (&plan.base_url, egress_pending) {
        (Some(url), true) => format!(" --base-url {}", shown_url(url)),
        (Some(_), false) => " --skip-egress-allowlist".to_owned(),
        (None, _) if plan.skip_egress => " --skip-egress-allowlist".to_owned(),
        (None, _) => String::new(),
    };
    format!(
        "{} workflows {WORKFLOW} --existing-integration {}{egress}{}",
        program(invocation),
        quote(integration),
        common_flags(plan, workspaces)
    )
}

/// Rerun the creation (nothing of it exists), past the egress step when it is done.
fn resume_create(
    invocation: &Invocation,
    plan: &GatewayProviderOnboardPlan,
    workspaces: &[WorkspaceRow],
    new: &NewIntegration,
    provider_id: &str,
    egress_done: bool,
) -> String {
    let mut command = format!(
        "{} workflows {WORKFLOW} --ai-provider-id {} --name {} --slug {}",
        program(invocation),
        quote(provider_id),
        quote(&new.name),
        quote(&new.slug)
    );
    if let Some(description) = &new.description {
        command.push_str(&format!(" --description {}", quote(description)));
    }
    if let Some(url) = &plan.base_url {
        command.push_str(&format!(" --base-url {}", shown_url(url)));
    }
    match &new.key {
        KeySource::File(path) => command.push_str(&format!(
            " --key-file {}",
            quote(&crate::files::shown(path))
        )),
        KeySource::Stdin => command.push_str(" --key-stdin"),
        KeySource::Prompt => {}
    }
    if egress_done || plan.skip_egress {
        command.push_str(" --skip-egress-allowlist");
    }
    command.push_str(&common_flags(plan, workspaces));
    command
}

// ---------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------

/// What the reads found before any write.
struct Found {
    workspaces: Vec<WorkspaceRow>,
    provider: Option<CatalogEntry>,
    /// The reused integration (`id`, `slug`, `name`).
    existing: Option<(String, String, String)>,
    egress: Egress,
    /// A reused integration's enabled models and `allow_all_models`.
    current: Option<CurrentModels>,
}

enum Egress {
    NoBaseUrl,
    Skipped,
    Present { host: String, id: String },
    Missing { host: String },
}

struct CurrentModels {
    enabled: Vec<String>,
    allow_all: bool,
}

impl CurrentModels {
    fn read(answer: &OValue) -> Self {
        let enabled = answer
            .get("models")
            .and_then(OValue::as_array)
            .unwrap_or_default()
            .iter()
            .filter(|row| matches!(row.get("enabled"), Some(OValue::Bool(true))))
            .filter_map(|row| row.get("slug").and_then(OValue::as_str))
            .map(str::to_owned)
            .collect();
        let allow_all = matches!(answer.get("allow_all_models"), Some(OValue::Bool(true)));
        Self { enabled, allow_all }
    }

    fn disable(&self, targets: &[String]) -> Vec<String> {
        self.enabled
            .iter()
            .filter(|slug| !targets.contains(slug))
            .cloned()
            .collect()
    }
}

/// A write that did not complete: interrupted (propagated as is), or failed with an
/// unknown outcome or a definite one.
enum Stop {
    Interrupted(CliError),
    Failed { error: CliError, unknown: bool },
}

/// The interruption contexts of the next write, from the changes made so far.
fn contexts(done: &[String]) -> (InterruptContext, InterruptContext) {
    if done.is_empty() {
        return (
            InterruptContext::NothingChanged,
            InterruptContext::ChangeMayBeApplied,
        );
    }
    let done = done.join("; ");
    (
        InterruptContext::Context(format!("{done}; the next change was not sent")),
        InterruptContext::Context(format!(
            "{done}; the next change may already have been applied (outcome unknown)"
        )),
    )
}

/// One write (no retry beyond the shared single 401 replay), its failure described with
/// the write's outcome lines.
async fn write_once(
    invocation: &mut Invocation,
    clients: &GatewayClients,
    write: &Write,
    typed: &Typed,
    tsg: &str,
    done: &[String],
) -> Result<OValue, Stop> {
    let (not_sent, sent) = contexts(done);
    invocation.interrupt = Some(not_sent.clone());
    let result = crate::writes::attempt(async || {
        let options = gateway::sdk_options(SINGLE_REQUEST_BUDGET)?;
        typed.send(&clients.gateway, write, tsg, &options).await
    })
    .await;
    match result {
        Ok(answer) => Ok(answer),
        Err(error) => {
            if let Some(hint) = gateway::grant_hint(&error, GwPlane::Admin) {
                invocation.output.warning(&hint);
            }
            let unknown = matches!(
                crate::writes::classify(&error),
                crate::writes::Failure::Unknown | crate::writes::Failure::Unreadable
            );
            let failure = crate::writes::in_contexts(
                crate::writes::describe(&error, write.words(tsg, None), &invocation.secrets),
                &not_sent,
                &sent,
            );
            if matches!(failure, CliError::Interrupted(_)) {
                Err(Stop::Interrupted(failure))
            } else {
                Err(Stop::Failed {
                    error: failure,
                    unknown,
                })
            }
        }
    }
}

/// A read after a write: its interruption reports the changes made so far.
fn read_failure(
    invocation: &mut Invocation,
    error: &scm::Error,
    plane: GwPlane,
    done: &[String],
) -> CliError {
    match invocation.gateway_error(error, plane) {
        CliError::Interrupted(_) => CliError::Interrupted(contexts(done).0),
        other => other,
    }
}

/// The credential of a new integration, before the tenant: registered as a secret so no
/// output path prints it.
fn acquire_key(
    invocation: &mut Invocation,
    plan: &GatewayProviderOnboardPlan,
) -> Result<Option<String>, CliError> {
    let Some(new) = plan.new_integration() else {
        return Ok(None);
    };
    let key = match &new.key {
        KeySource::File(path) => read_key_file(path)?,
        KeySource::Stdin => {
            if invocation.terminals.stdin {
                return Err(usage(KEY_STDIN));
            }
            crate::input::read_piped_stdin(&invocation.output).map_err(|_| usage(KEY_STDIN))?
        }
        KeySource::Prompt if plan.dry_run => return Ok(None),
        KeySource::Prompt => crate::commands::prompt_hidden(invocation, "Provider API key:")?,
    };
    if js_trim(&key).is_empty() {
        return Err(usage("The provider credential cannot be empty"));
    }
    invocation.secrets.add(&key);
    Ok(Some(key))
}

/// Run the workflow: credential, tenant, reads, plan receipt or confirmation, writes,
/// verification.
pub async fn run(
    invocation: &mut Invocation,
    plan: GatewayProviderOnboardPlan,
) -> Result<(), CliError> {
    let key = acquire_key(invocation, &plan)?;
    let (context, format, tsg) = invocation
        .gateway_local_context(plan.format)
        .map_err(nothing_changed)?;
    crate::tenant::config::require_management(&context.config, Some(context.name()))
        .map_err(nothing_changed)?;
    let endpoint = InferenceEndpoint {
        tenant: context.name().to_owned(),
        url: context
            .config
            .effective_str(INFERENCE_KEY)
            .map(str::to_owned),
    };
    let clients = GatewayClients::build(
        &context.config,
        &invocation.session,
        &invocation.secrets,
        invocation.debug.as_ref(),
    )
    .map_err(|error| nothing_changed(error.into()))?;
    clients
        .authenticate(None, TOKEN_BUDGET)
        .await
        .map_err(nothing_changed)?;
    let found = read_everything(invocation, &clients, &plan).await?;

    let (integration_id, integration_slug) = match (&found.existing, plan.new_integration()) {
        (Some((id, slug, _)), _) => (Some(id.clone()), slug.clone()),
        (None, Some(new)) => (None, new.slug.clone()),
        (None, None) => unreachable!("an existing integration is read before this point"),
    };
    let mut receipt = Receipt {
        status: WorkflowStatus::Planned,
        dry_run: plan.dry_run,
        tsg_id: tsg.clone(),
        workspaces: found.workspaces.clone(),
        provider_id: found.provider.as_ref().map(|entry| entry.id.clone()),
        provider_slug: found
            .provider
            .as_ref()
            .map(|entry| entry.slug.clone())
            .filter(|slug| !slug.is_empty()),
        integration_id,
        integration_slug: integration_slug.clone(),
        egress_domain: match &found.egress {
            Egress::Present { host, .. } | Egress::Missing { host } => Some(host.clone()),
            Egress::NoBaseUrl | Egress::Skipped => None,
        },
        models: plan.models.clone(),
        disabled_models: if plan.keep_catalog_models {
            Some(Vec::new())
        } else {
            found
                .current
                .as_ref()
                .map(|current| current.disable(&plan.models))
        },
        keep_catalog_models: plan.keep_catalog_models,
        global_access: plan.global_access,
        steps: Vec::new(),
        test_commands: test_commands(invocation, &integration_slug, &plan.models),
        resume_commands: Vec::new(),
    };
    resolution_steps(&mut receipt, &plan, &found);

    if plan.dry_run {
        planned_steps(&mut receipt, &plan, &found);
        endpoint.hint(invocation);
        invocation.output.status("Dry run: nothing was changed.");
        return render(invocation, &receipt, format);
    }

    if !plan.force
        && !wc::confirm(
            invocation,
            &confirmation(&plan, &found, &receipt, &integration_slug),
        )?
    {
        return Ok(());
    }

    let bodies = Bodies::parse(&plan, &found, &receipt, key.as_deref(), &tsg)?;
    let context = Execution {
        clients: &clients,
        plan: &plan,
        tsg: &tsg,
        format,
        endpoint: &endpoint,
    };
    execute(invocation, &context, found, receipt, bodies).await
}

/// The tenant's inference endpoint, read once with the tenant.
struct InferenceEndpoint {
    tenant: String,
    url: Option<String>,
}

impl InferenceEndpoint {
    /// `gatewayInferenceEndpoint` must end in `/v1` for the test command; the URL itself
    /// is never printed.
    fn hint(&self, invocation: &mut Invocation) {
        let tenant = quote(&self.tenant);
        match &self.url {
            None => invocation.output.warning(&format!(
                "⚠ {INFERENCE_KEY} is not set: set it to the gateway inference URL ending in /v1 with '{PROGRAM} tenant set {tenant} {INFERENCE_KEY} <url>' before the test command"
            )),
            Some(url) => {
                let has_v1 = url::Url::parse(url)
                    .is_ok_and(|parsed| parsed.path().trim_end_matches('/').ends_with("/v1"));
                if !has_v1 {
                    invocation.output.warning(&format!(
                        "⚠ {INFERENCE_KEY} does not end in /v1, so inference calls may answer 404: set it to the gateway inference URL ending in /v1 with '{PROGRAM} tenant set {tenant} {INFERENCE_KEY} <url>'"
                    ));
                }
            }
        }
    }
}

/// What the writes share.
struct Execution<'a> {
    clients: &'a GatewayClients,
    plan: &'a GatewayProviderOnboardPlan,
    tsg: &'a str,
    format: Format,
    endpoint: &'a InferenceEndpoint,
}

/// The bodies known before the first write, validated before it (so a schema refusal
/// sends nothing).
struct Bodies {
    egress: Option<Typed>,
    create: Option<Typed>,
}

impl Bodies {
    fn parse(
        plan: &GatewayProviderOnboardPlan,
        found: &Found,
        receipt: &Receipt,
        key: Option<&str>,
        tsg: &str,
    ) -> Result<Self, CliError> {
        let egress = match &found.egress {
            Egress::Missing { host } => Some(Typed::parse(
                &Write::EgressAllowlistCreate,
                &egress_body(host, &receipt.integration_slug),
                Some(tsg),
            )?),
            _ => None,
        };
        let create = match (&found.existing, plan.new_integration()) {
            (None, Some(new)) => {
                let provider = found
                    .provider
                    .as_ref()
                    .map(|entry| entry.id.as_str())
                    .unwrap_or_default();
                Some(Typed::parse(
                    &Write::IntegrationCreate,
                    &create_body(
                        tsg,
                        provider,
                        new,
                        plan.base_url.as_deref(),
                        key.unwrap_or_default(),
                    ),
                    Some(tsg),
                )?)
            }
            _ => None,
        };
        Ok(Self { egress, create })
    }
}

/// Step 1, the reads: workspaces, catalog, integration, egress allowlist, models.
async fn read_everything(
    invocation: &mut Invocation,
    clients: &GatewayClients,
    plan: &GatewayProviderOnboardPlan,
) -> Result<Found, CliError> {
    let gateway_client = &clients.gateway;
    let read = ListRead {
        plane: GwPlane::Admin,
        status: Some(ListStatus::Active),
    };
    let answer = match resolve::read_list(gateway_client, read).await {
        Ok(answer) => answer,
        Err(failure) => {
            return Err(nothing_changed(
                invocation.gateway_error(&failure.error, failure.plane),
            ));
        }
    };
    let mut workspaces: Vec<WorkspaceRow> = Vec::new();
    for reference in &plan.workspaces {
        let row = match resolve::find_row(&answer, reference) {
            Row::Found(row) => row,
            Row::Ambiguous(slugs) => {
                return Err(CliError::operational(resolve::ambiguous_message(
                    reference, &slugs,
                )));
            }
            Row::Incomplete => {
                return Err(CliError::operational(resolve::incomplete_message(
                    reference, true,
                )));
            }
            Row::NotFound => {
                return Err(CliError::operational(resolve::not_found_message(
                    reference,
                    &[read],
                )));
            }
        };
        let text = |key: &str| {
            row.get(key)
                .and_then(OValue::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let id = text("id");
        if !crate::pagination::is_uuid(&id) {
            return Err(CliError::operational(format!(
                "Workspace '{}' cannot be resolved: the matching workspace carries no UUID in the list answer; nothing was sent",
                gateway::shown(reference)
            )));
        }
        if !workspaces.iter().any(|known| known.id == id) {
            workspaces.push(WorkspaceRow {
                id,
                slug: text("slug"),
                name: text("name"),
            });
        }
    }

    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    let provider = match plan.new_integration().map(|new| &new.provider) {
        Some(ProviderRef::Id(id)) => Some(CatalogEntry {
            id: id.clone(),
            slug: String::new(),
            name: String::new(),
        }),
        Some(ProviderRef::Reference(reference)) => {
            let catalog = match gateway_client.integrations().catalog(Some(&options)).await {
                Ok(catalog) => crate::json::model_value(&catalog)?,
                Err(error) => {
                    return Err(nothing_changed(
                        invocation.gateway_error(&error, GwPlane::Admin),
                    ));
                }
            };
            Some(provider::find(&catalog, reference)?)
        }
        None => None,
    };

    let existing = match &plan.integration {
        IntegrationTarget::Create(new) => {
            let (rows, incomplete) = list_integrations(invocation, clients).await?;
            if let Some(row) = rows.iter().find(|row| {
                row.get("slug")
                    .and_then(OValue::as_str)
                    .is_some_and(|slug| slug.eq_ignore_ascii_case(&new.slug))
            }) {
                let id = row.get("id").and_then(OValue::as_str).unwrap_or_default();
                let slug = gateway::shown(&new.slug);
                return Err(CliError::operational(format!(
                    "An integration with slug '{slug}' already exists ({}); nothing was sent. Rerun with --existing-integration {slug} to reuse it, or choose another --slug",
                    terminal_safe(id)
                )));
            }
            if incomplete {
                invocation.output.warning(&format!(
                    "⚠ The integration list is incomplete, so slug '{}' could not be checked for a clash; a clash fails the create",
                    gateway::shown(&new.slug)
                ));
            }
            None
        }
        IntegrationTarget::Existing(reference) if crate::pagination::is_uuid(reference) => {
            let detail = match gateway_client
                .integrations()
                .get(reference, Some(&options))
                .await
                .and_then(|answer| page_value(&answer))
            {
                Ok(detail) => detail,
                Err(error) => {
                    return Err(nothing_changed(
                        invocation.gateway_error(&error, GwPlane::Admin),
                    ));
                }
            };
            let text = |key: &str| {
                detail
                    .get(key)
                    .and_then(OValue::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            if text("slug").is_empty() {
                return Err(CliError::operational(format!(
                    "Integration {reference} carries no slug in its detail answer, so its workspace provider cannot be named; nothing was sent"
                )));
            }
            Some((reference.clone(), text("slug"), text("name")))
        }
        IntegrationTarget::Existing(reference) => {
            let (rows, incomplete) = list_integrations(invocation, clients).await?;
            let row = rows
                .iter()
                .find(|row| row.get("slug").and_then(OValue::as_str) == Some(reference))
                .or_else(|| {
                    rows.iter().find(|row| {
                        row.get("slug")
                            .and_then(OValue::as_str)
                            .is_some_and(|slug| slug.eq_ignore_ascii_case(reference))
                    })
                });
            let Some(row) = row else {
                let shown = gateway::shown(reference);
                return Err(CliError::operational(if incomplete {
                    format!(
                        "Integration '{shown}' cannot be resolved: the integration list is incomplete (the API offers no continuation); pass its UUID; nothing was sent"
                    )
                } else {
                    format!(
                        "Integration '{shown}' was not found; nothing was sent (list them with '{PROGRAM} gateway integrations list')"
                    )
                }));
            };
            let text = |key: &str| {
                row.get(key)
                    .and_then(OValue::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            if !crate::pagination::is_uuid(&text("id")) {
                return Err(CliError::operational(format!(
                    "Integration '{}' carries no UUID in the list answer; nothing was sent",
                    gateway::shown(reference)
                )));
            }
            Some((text("id"), text("slug"), text("name")))
        }
    };

    let egress = match (&plan.egress_host, &plan.base_url) {
        (Some(host), _) => {
            let mut query = EgressAllowlistListOptions::default();
            query.search = Some(host.clone());
            query.page_size = Some(PAGE_SIZE);
            let answer = match gateway_client
                .egress_allowlist()
                .list(&query, Some(&options))
                .await
                .and_then(|answer| page_value(&answer))
            {
                Ok(answer) => answer,
                Err(error) => {
                    return Err(nothing_changed(
                        invocation.gateway_error(&error, GwPlane::Admin),
                    ));
                }
            };
            let rows = answer
                .get("data")
                .and_then(OValue::as_array)
                .unwrap_or_default();
            match rows.iter().find(|row| {
                row.get("domain")
                    .and_then(OValue::as_str)
                    .is_some_and(|domain| domain.eq_ignore_ascii_case(host))
            }) {
                Some(row) => Egress::Present {
                    host: host.clone(),
                    id: row
                        .get("id")
                        .and_then(OValue::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                },
                None if resolve::incomplete(&answer) => {
                    return Err(CliError::operational(format!(
                        "The egress allowlist answer is incomplete, so '{host}' could not be checked; nothing was sent (check '{PROGRAM} gateway egress-allowlist list --search {host}', then rerun with --skip-egress-allowlist)"
                    )));
                }
                None => Egress::Missing { host: host.clone() },
            }
        }
        (None, Some(_)) => Egress::Skipped,
        (None, None) if plan.skip_egress => Egress::Skipped,
        (None, None) => Egress::NoBaseUrl,
    };

    let current = match &existing {
        Some((id, ..)) => Some(
            read_models(invocation, clients, id, &[])
                .await
                .map_err(nothing_changed)?,
        ),
        None => None,
    };

    Ok(Found {
        workspaces,
        provider,
        existing,
        egress,
        current,
    })
}

/// `GET /integrations?page_size=100`: the rows and whether the list is incomplete.
async fn list_integrations(
    invocation: &mut Invocation,
    clients: &GatewayClients,
) -> Result<(Vec<OValue>, bool), CliError> {
    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    let mut query = GatewayIntegrationsListOptions::default();
    query.page_size = Some(PAGE_SIZE);
    let answer = match clients
        .gateway
        .integrations()
        .list_with_options(&query, Some(&options))
        .await
        .and_then(|answer| page_value(&answer))
    {
        Ok(answer) => answer,
        Err(error) => {
            return Err(nothing_changed(
                invocation.gateway_error(&error, GwPlane::Admin),
            ));
        }
    };
    let rows = answer
        .get("data")
        .and_then(OValue::as_array)
        .unwrap_or_default()
        .to_vec();
    let incomplete = resolve::incomplete(&answer);
    Ok((rows, incomplete))
}

/// `GET /integrations/{id}/models`, with the G39 warning when the answer says it is
/// incomplete (models it leaves out stay as they are).
async fn read_models(
    invocation: &mut Invocation,
    clients: &GatewayClients,
    id: &str,
    done: &[String],
) -> Result<CurrentModels, CliError> {
    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    let answer = match clients
        .gateway
        .integrations()
        .get_models(id, Some(&options))
        .await
        .and_then(|answer| page_value(&answer))
    {
        Ok(answer) => answer,
        Err(error) => return Err(read_failure(invocation, &error, GwPlane::Admin, done)),
    };
    let rows = answer
        .get("models")
        .and_then(OValue::as_array)
        .map_or(0, <[OValue]>::len);
    if gateway::incomplete_total(rows, answer.get("total"), false).is_some() {
        invocation.output.warning(&format!(
            "⚠ The service returned {rows} models of integration {id} but reports more; models it left out keep their current state"
        ));
    }
    Ok(CurrentModels::read(&answer))
}

/// The resolution steps (one per workspace, then the provider).
fn resolution_steps(receipt: &mut Receipt, plan: &GatewayProviderOnboardPlan, found: &Found) {
    for ws in &found.workspaces {
        receipt.push(
            "resolve_workspace",
            StepStatus::Resolved,
            &ws.id,
            format!("Workspace '{}' ({})", ws.name, ws.slug),
        );
    }
    match (&found.provider, plan.new_integration()) {
        (Some(entry), Some(new)) => {
            let detail = match &new.provider {
                ProviderRef::Reference(reference) => format!(
                    "Provider catalog entry '{}' ({}) matched '{reference}'",
                    entry.name, entry.slug
                ),
                ProviderRef::Id(_) => {
                    "Provider catalog id used as given (no catalog lookup)".to_owned()
                }
            };
            receipt.push("resolve_provider", StepStatus::Resolved, &entry.id, detail);
        }
        _ => {
            let slug = receipt.integration_slug.clone();
            receipt.push(
                "resolve_provider",
                StepStatus::Skipped,
                "",
                format!("Reusing integration '{slug}'; no catalog lookup"),
            );
        }
    }
}

/// The egress step when it sends nothing (`None` when it creates the entry).
fn egress_without_write(egress: &Egress) -> Option<(StepStatus, String, String)> {
    match egress {
        Egress::NoBaseUrl => Some((
            StepStatus::Skipped,
            String::new(),
            "No --base-url: the provider's own host needs no allowlist entry".to_owned(),
        )),
        Egress::Skipped => Some((
            StepStatus::Skipped,
            String::new(),
            format!(
                "Skipped (--skip-egress-allowlist); allowlist a custom host yourself with '{PROGRAM} gateway egress-allowlist create --domain <host>'"
            ),
        )),
        Egress::Present { host, id } => Some((
            StepStatus::AlreadyPresent,
            host.clone(),
            format!("{host} is already on the egress allowlist ({id})"),
        )),
        Egress::Missing { .. } => None,
    }
}

fn models_detail(
    plan: &GatewayProviderOnboardPlan,
    disabled: Option<&[String]>,
    done: bool,
) -> String {
    let (enable, disable, set) = if done {
        ("Enabled", "disabled", "set")
    } else {
        ("Enable", "disable", "set")
    };
    let targets = plan.models.join(", ");
    if plan.keep_catalog_models {
        return format!(
            "{enable} {targets}; other models and allow_all_models left as they are (--keep-catalog-models)"
        );
    }
    match disabled {
        Some([]) => {
            format!("{enable} {targets}; no other model was enabled; {set} allow_all_models false")
        }
        Some(others) => format!(
            "{enable} {targets}; {disable} {}; {set} allow_all_models false",
            others.join(", ")
        ),
        None => format!(
            "{enable} {targets}; {disable} every other enabled model (read after creation); {set} allow_all_models false"
        ),
    }
}

fn bind_detail(receipt: &Receipt, slug: &str, done: bool) -> String {
    let names: Vec<String> = receipt.workspaces.iter().map(WorkspaceRow::shown).collect();
    format!(
        "{} {} with default provider '{slug}'; other bindings preserved; global access {}",
        if done { "Bound to" } else { "Bind to" },
        names.join(", "),
        if receipt.global_access { "on" } else { "off" }
    )
}

/// The dry run's write steps, all `planned` except what needs no write.
fn planned_steps(receipt: &mut Receipt, plan: &GatewayProviderOnboardPlan, found: &Found) {
    match egress_without_write(&found.egress) {
        Some((status, target, detail)) => receipt.push("egress_allowlist", status, &target, detail),
        None => {
            let host = receipt.egress_domain.clone().unwrap_or_default();
            receipt.push(
                "egress_allowlist",
                StepStatus::Planned,
                &host,
                format!("Add {host} to the egress allowlist"),
            );
        }
    }
    let slug = receipt.integration_slug.clone();
    match (&found.existing, plan.new_integration()) {
        (Some((id, slug, name)), _) => receipt.push(
            "create_integration",
            StepStatus::Reused,
            id,
            format!("Reuse integration '{name}' ({slug})"),
        ),
        (None, Some(new)) => {
            let host = plan
                .base_url
                .as_deref()
                .and_then(|url| url::Url::parse(url).ok())
                .and_then(|url| url.host_str().map(str::to_owned));
            let provider = receipt
                .provider_slug
                .clone()
                .or_else(|| receipt.provider_id.clone())
                .unwrap_or_default();
            receipt.push(
                "create_integration",
                StepStatus::Planned,
                &slug,
                format!(
                    "Create integration '{}' ({}) on provider {provider}{}",
                    new.name,
                    new.slug,
                    host.map(|host| format!(" with custom host {host}"))
                        .unwrap_or_default()
                ),
            );
        }
        (None, None) => {}
    }
    let detail = models_detail(plan, receipt.disabled_models.as_deref(), false);
    receipt.push("set_models", StepStatus::Planned, &slug, detail);
    let detail = bind_detail(receipt, &slug, false);
    let target = receipt.workspace_ids().join(", ");
    receipt.push("bind_workspaces", StepStatus::Planned, &target, detail);
    for ws in receipt.workspaces.clone() {
        receipt.push(
            "verify_provider",
            StepStatus::Planned,
            &ws.id,
            format!(
                "Check that provider '{slug}' is listed on workspace {}",
                ws.shown()
            ),
        );
    }
}

/// The one confirmation: every change the run makes.
fn confirmation(
    plan: &GatewayProviderOnboardPlan,
    found: &Found,
    receipt: &Receipt,
    slug: &str,
) -> String {
    let mut changes = Vec::new();
    if let Egress::Missing { host } = &found.egress {
        changes.push(format!("add {host} to the egress allowlist"));
    }
    if let Some(new) = plan.new_integration() {
        let provider = receipt
            .provider_slug
            .clone()
            .or_else(|| receipt.provider_id.clone())
            .unwrap_or_default();
        changes.push(format!(
            "create integration '{}' on provider {provider}",
            new.name
        ));
    }
    let targets = plan.models.join(", ");
    if plan.keep_catalog_models {
        changes.push(format!("enable {targets}"));
    } else {
        match &receipt.disabled_models {
            Some(disabled) if disabled.is_empty() => {
                changes.push(format!("enable {targets} and set allow_all_models false"));
            }
            Some(disabled) => changes.push(format!(
                "enable {targets}, disable {} other enabled model(s) and set allow_all_models false",
                disabled.len()
            )),
            None => changes.push(format!(
                "enable {targets}, disable every other enabled model and set allow_all_models false"
            )),
        }
    }
    let names: Vec<String> = receipt.workspaces.iter().map(WorkspaceRow::shown).collect();
    changes.push(format!(
        "bind it to workspace(s) {} with default provider '{slug}' and global access {}",
        names.join(", "),
        if plan.global_access { "on" } else { "off" }
    ));
    format!(
        "Onboard AI Gateway provider integration '{slug}'? This will {}.",
        changes.join("; ")
    )
}

/// The writes (steps 2–5) and the verification (step 6).
async fn execute(
    invocation: &mut Invocation,
    x: &Execution<'_>,
    found: Found,
    mut receipt: Receipt,
    bodies: Bodies,
) -> Result<(), CliError> {
    let (plan, tsg, format) = (x.plan, x.tsg, x.format);
    receipt.status = WorkflowStatus::Succeeded;
    let mut done: Vec<String> = Vec::new();
    let workspaces = found.workspaces.clone();

    // Step 2: the egress allowlist entry.
    let egress_done = match (egress_without_write(&found.egress), &bodies.egress) {
        (Some((status, target, detail)), _) => {
            receipt.push("egress_allowlist", status, &target, detail);
            true
        }
        (None, Some(typed)) => {
            let host = receipt.egress_domain.clone().unwrap_or_default();
            let write = Write::EgressAllowlistCreate;
            match write_once(invocation, x.clients, &write, typed, tsg, &done).await {
                Ok(answer) => {
                    let id = answer
                        .get("id")
                        .and_then(OValue::as_str)
                        .unwrap_or_default();
                    receipt.push(
                        "egress_allowlist",
                        StepStatus::Created,
                        &host,
                        format!("Added {host} to the egress allowlist ({id})"),
                    );
                    done.push(format!("{host} was added to the egress allowlist"));
                    true
                }
                Err(Stop::Interrupted(error)) => return Err(error),
                Err(Stop::Failed { error, unknown }) => {
                    receipt.push(
                        "egress_allowlist",
                        failed(unknown),
                        &host,
                        format!("Adding {host} to the egress allowlist did not complete"),
                    );
                    receipt.skip_from(Stage::Integration);
                    let command = rerun(invocation, plan, &workspaces, &found);
                    receipt.resume_commands.push(command);
                    return render_failure(invocation, &mut receipt, format, error);
                }
            }
        }
        (None, None) => unreachable!("a missing entry has its body"),
    };

    // Step 3: the integration.
    let (integration_id, slug) = match (&found.existing, plan.new_integration(), &bodies.create) {
        (Some((id, slug, name)), ..) => {
            receipt.push(
                "create_integration",
                StepStatus::Reused,
                id,
                format!("Reused integration '{name}' ({slug})"),
            );
            (id.clone(), slug.clone())
        }
        (None, Some(new), Some(typed)) => {
            let provider_id = receipt.provider_id.clone().unwrap_or_default();
            let failure = CreateFailure {
                new,
                egress_done,
                provider_id: &provider_id,
            };
            let write = Write::IntegrationCreate;
            match write_once(invocation, x.clients, &write, typed, tsg, &done).await {
                Ok(answer) => {
                    let id = answer
                        .get("id")
                        .and_then(OValue::as_str)
                        .filter(|id| crate::pagination::is_uuid(id))
                        .map(str::to_owned);
                    let Some(id) = id else {
                        let error = CliError::operational(format!(
                            "Integration '{}' was created, but the answer carried no id; find it with '{PROGRAM} gateway integrations list'",
                            gateway::shown(&new.slug)
                        ));
                        return failure.render(
                            invocation,
                            x,
                            &workspaces,
                            &mut receipt,
                            error,
                            true,
                        );
                    };
                    receipt.push(
                        "create_integration",
                        StepStatus::Created,
                        &id,
                        format!("Created integration '{}' ({}, {id})", new.name, new.slug),
                    );
                    receipt.integration_id = Some(id.clone());
                    done.push(format!("integration {} ({id}) was created", new.slug));
                    (id, new.slug.clone())
                }
                Err(Stop::Interrupted(error)) => return Err(error),
                Err(Stop::Failed { error, unknown }) => {
                    return failure.render(
                        invocation,
                        x,
                        &workspaces,
                        &mut receipt,
                        error,
                        unknown,
                    );
                }
            }
        }
        _ => unreachable!("an integration is reused or created"),
    };

    // Step 4: the models.
    let disabled = if plan.keep_catalog_models {
        Vec::new()
    } else {
        match &found.current {
            Some(current) => current.disable(&plan.models),
            None => match read_models(invocation, x.clients, &integration_id, &done).await {
                Ok(current) => current.disable(&plan.models),
                Err(error @ CliError::Interrupted(_)) => return Err(error),
                Err(error) => {
                    receipt.push(
                        "set_models",
                        StepStatus::Failed,
                        &slug,
                        "Reading the integration's models failed; no model was changed".to_owned(),
                    );
                    receipt.skip_from(Stage::Bind);
                    let command =
                        resume_existing(invocation, plan, &workspaces, &integration_id, false);
                    receipt.resume_commands.push(command);
                    return render_failure(invocation, &mut receipt, format, error);
                }
            },
        }
    };
    if plan.keep_catalog_models
        && found
            .current
            .as_ref()
            .is_some_and(|current| current.allow_all)
    {
        invocation.output.warning(&format!(
            "⚠ Integration '{}' allows all models (allow_all_models true); --keep-catalog-models leaves it so",
            gateway::shown(&slug)
        ));
    }
    receipt.disabled_models = Some(disabled.clone());
    let write = Write::ModelsSet(integration_id.clone());
    let typed = Typed::parse(
        &write,
        &models_body(&plan.models, &disabled, plan.keep_catalog_models),
        Some(tsg),
    )?;
    match write_once(invocation, x.clients, &write, &typed, tsg, &done).await {
        Ok(_) => {
            let detail = models_detail(plan, Some(&disabled), true);
            receipt.push("set_models", StepStatus::Enabled, &slug, detail);
            done.push(format!("the models of integration {slug} were set"));
        }
        Err(Stop::Interrupted(error)) => return Err(error),
        Err(Stop::Failed { error, unknown }) => {
            receipt.push(
                "set_models",
                failed(unknown),
                &slug,
                "Setting the integration's models did not complete".to_owned(),
            );
            receipt.skip_from(Stage::Bind);
            let command = resume_existing(invocation, plan, &workspaces, &integration_id, false);
            receipt.resume_commands.push(command);
            return render_failure(invocation, &mut receipt, format, error);
        }
    }

    // Step 5: the workspace bindings.
    let write = Write::IntegrationWorkspacesSet(integration_id.clone());
    let typed = Typed::parse(
        &write,
        &bind_body(&receipt.workspace_ids(), plan.global_access, &slug),
        Some(tsg),
    )?;
    let target = receipt.workspace_ids().join(", ");
    match write_once(invocation, x.clients, &write, &typed, tsg, &done).await {
        Ok(_) => {
            let detail = bind_detail(&receipt, &slug, true);
            receipt.push("bind_workspaces", StepStatus::Bound, &target, detail);
        }
        Err(Stop::Interrupted(error)) => return Err(error),
        Err(Stop::Failed { error, unknown }) => {
            receipt.push(
                "bind_workspaces",
                failed(unknown),
                &target,
                "Binding the workspaces did not complete".to_owned(),
            );
            receipt.skip_from(Stage::Verify);
            let command = resume_existing(invocation, plan, &workspaces, &integration_id, false);
            receipt.resume_commands.push(command);
            return render_failure(invocation, &mut receipt, format, error);
        }
    }
    invocation.committed = true;

    // Step 6: the workspace providers.
    let mut failure: Option<CliError> = None;
    for ws in &workspaces {
        let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
        let listed = x
            .clients
            .gateway
            .providers()
            .list(
                &AIGatewayWorkspaceScopedListOptions::new(ws.id.clone()),
                Some(&options),
            )
            .await
            .and_then(|answer| page_value(&answer));
        let shown = ws.shown();
        match listed {
            Ok(answer) => {
                let listed_here = answer
                    .get("data")
                    .and_then(OValue::as_array)
                    .unwrap_or_default()
                    .iter()
                    .any(|row| row.get("slug").and_then(OValue::as_str) == Some(slug.as_str()));
                if listed_here {
                    receipt.push(
                        "verify_provider",
                        StepStatus::Verified,
                        &ws.id,
                        format!("Provider '{slug}' is listed on workspace {shown}"),
                    );
                    continue;
                }
                receipt.push(
                    "verify_provider",
                    StepStatus::Failed,
                    &ws.id,
                    format!("Provider '{slug}' is not listed on workspace {shown}"),
                );
                failure.get_or_insert_with(|| {
                    CliError::operational(format!(
                        "Provider '{}' is not listed on workspace {} ({}) yet; the integration and its bindings were saved. Check it with '{PROGRAM} gateway providers list --workspace {}'",
                        gateway::shown(&slug),
                        terminal_safe(&shown),
                        ws.id,
                        ws.id
                    ))
                });
            }
            Err(error) => {
                let error = invocation.gateway_error(&error, GwPlane::Data);
                if matches!(error, CliError::Interrupted(_)) {
                    return Err(error);
                }
                receipt.push(
                    "verify_provider",
                    StepStatus::Unknown,
                    &ws.id,
                    format!("Listing the providers of workspace {shown} failed"),
                );
                failure.get_or_insert(error);
            }
        }
        let command = format!(
            "{} gateway providers list --workspace {}",
            program(invocation),
            ws.id
        );
        receipt.resume_commands.push(command);
    }
    if let Some(error) = failure {
        return render_failure(invocation, &mut receipt, format, error);
    }
    invocation.output.success(&format!(
        "Gateway provider onboarding complete: integration '{slug}' in {} workspace(s)",
        workspaces.len()
    ));
    x.endpoint.hint(invocation);
    render(invocation, &receipt, format)
}

fn failed(unknown: bool) -> StepStatus {
    if unknown {
        StepStatus::Unknown
    } else {
        StepStatus::Failed
    }
}

/// The rerun after the egress write did not complete (nothing else was sent).
fn rerun(
    invocation: &Invocation,
    plan: &GatewayProviderOnboardPlan,
    workspaces: &[WorkspaceRow],
    found: &Found,
) -> String {
    match (&found.existing, plan.new_integration()) {
        (Some((id, ..)), _) => resume_existing(invocation, plan, workspaces, id, true),
        (None, Some(new)) => {
            let provider = found
                .provider
                .as_ref()
                .map(|entry| entry.id.clone())
                .unwrap_or_default();
            resume_create(invocation, plan, workspaces, new, &provider, false)
        }
        (None, None) => String::new(),
    }
}

/// The create did not complete: a definite failure reruns the creation; an unknown one
/// checks the list first and then reuses the integration by slug.
struct CreateFailure<'a> {
    new: &'a NewIntegration,
    egress_done: bool,
    provider_id: &'a str,
}

impl CreateFailure<'_> {
    fn render(
        &self,
        invocation: &mut Invocation,
        x: &Execution<'_>,
        workspaces: &[WorkspaceRow],
        receipt: &mut Receipt,
        error: CliError,
        unknown: bool,
    ) -> Result<(), CliError> {
        let new = self.new;
        receipt.push(
            "create_integration",
            failed(unknown),
            &new.slug,
            format!("Creating integration '{}' did not complete", new.slug),
        );
        receipt.skip_from(Stage::Models);
        if unknown {
            let list = format!("{} gateway integrations list", program(invocation));
            receipt.resume_commands.push(list);
            let command = resume_existing(invocation, x.plan, workspaces, &new.slug, false);
            receipt.resume_commands.push(command);
        } else {
            let command = resume_create(
                invocation,
                x.plan,
                workspaces,
                new,
                self.provider_id,
                self.egress_done,
            );
            receipt.resume_commands.push(command);
        }
        render_failure(invocation, receipt, x.format, error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostnames_are_dns_names() {
        assert!(dns_hostname("llm.example.test"));
        assert!(dns_hostname("xn--bcher-kva.example"));
        assert!(!dns_hostname("localhost"), "one label");
        assert!(!dns_hostname("bad_host.example.test"));
        assert!(!dns_hostname("-a.example.test"));
        assert!(!dns_hostname("a..example"));
        assert!(!dns_hostname(&format!("{}.example", "a".repeat(64))));
    }

    #[test]
    fn hosts_come_from_the_url_without_port_or_path() {
        let host = |url: &str| egress_host(&url::Url::parse(url).unwrap());
        assert_eq!(
            host("https://LLM.Example.test:8443/v1?x=1").unwrap(),
            "llm.example.test"
        );
        assert!(host("http://10.1.2.3/v1").is_err());
        assert!(host("https://[::1]/v1").is_err());
    }

    #[test]
    fn model_bodies_disable_only_what_is_enabled() {
        let targets = vec!["a".to_owned()];
        assert_eq!(
            models_body(&targets, &["b".to_owned()], false),
            json!({"models": [{"slug": "a", "enabled": true}, {"slug": "b", "enabled": false}], "allow_all_models": false})
        );
        assert_eq!(
            models_body(&targets, &["b".to_owned()], true),
            json!({"models": [{"slug": "a", "enabled": true}]})
        );
        let current = CurrentModels {
            enabled: vec!["a".into(), "b".into()],
            allow_all: true,
        };
        assert_eq!(current.disable(&targets), ["b"]);
    }

    #[test]
    fn arguments_are_shell_quoted_when_needed() {
        assert_eq!(quote("qwen3-32b"), "qwen3-32b");
        assert_eq!(quote("@my-llm/qwen3-32b"), "@my-llm/qwen3-32b");
        assert_eq!(quote("My LLM"), "'My LLM'");
        assert_eq!(quote("it's"), r"'it'\''s'");
        assert_eq!(quote(""), "''");
    }
}
