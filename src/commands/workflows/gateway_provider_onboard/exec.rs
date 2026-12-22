//! The run of `airs workflows gateway-provider-onboard`: the credential, the reads
//! (step 1), the dry-run plan or the confirmation, the writes (steps 2–5) and the
//! verification (step 6).

use super::global_access::{self, GlobalAccess};
use super::plan::{
    GatewayProviderOnboardPlan, IntegrationTarget, KeySource, NewIntegration, ProviderRef,
    bind_body, create_body, egress_body, models_body, usage,
};
use super::render::{
    Receipt, Stage, WorkspaceRow, program, quote, render, render_failure, resume_create,
    resume_existing, test_commands,
};
use crate::clients::{GatewayClients, SINGLE_REQUEST_BUDGET, TOKEN_BUDGET};
use crate::commands::gateway_writes::read_key_file;
use crate::commands::workflows::{StepStatus, WorkflowStatus, scrub_line};
use crate::commands::write_common as wc;
use crate::commands::{Invocation, nothing_changed};
use crate::error::{CliError, InterruptContext};
use crate::gateway::provider::{self, CatalogEntry};
use crate::gateway::resolve::{self, ListRead, ListStatus, Row};
use crate::gateway::writes::{Typed, Write};
use crate::gateway::{self, GwPlane};
use crate::json::{OValue, page_value};
use crate::output::{Format, terminal_safe};
use crate::store::PROGRAM;
use crate::tenant::config::js_trim;
use scm::airs::gateway::{
    AIGatewayWorkspaceScopedListOptions, EgressAllowlistListOptions, GatewayIntegrationsListOptions,
};

/// Rows per list read (integrations, egress allowlist).
const PAGE_SIZE: u32 = 100;
const KEY_STDIN: &str = "--key-stdin reads one credential from piped stdin, e.g. 'airs workflows gateway-provider-onboard ... --key-stdin < provider.key'; in a terminal, omit every key flag to be prompted";
const INFERENCE_KEY: &str = "gatewayInferenceEndpoint";
/// The dry run's note when no key flag was given: the prompt is never shown, so no
/// credential is read or sent.
const NO_CREDENTIAL_READ: &str = "; no credential was read: a live run needs --key-file <path> or --key-stdin (piped), or a terminal to prompt for it";

/// What the reads found before any write.
struct Found {
    workspaces: Vec<WorkspaceRow>,
    provider: Option<CatalogEntry>,
    /// The reused integration (`id`, `slug`, `name`).
    existing: Option<(String, String, String)>,
    egress: Egress,
    /// A reused integration's enabled models and `allow_all_models`.
    current: Option<CurrentModels>,
    /// A reused integration's global workspace access.
    access: Option<GlobalAccess>,
}

enum Egress {
    NoBaseUrl,
    Skipped,
    Present { host: String, id: String },
    Missing { host: String },
}

pub(super) struct CurrentModels {
    pub(super) enabled: Vec<String>,
    pub(super) allow_all: bool,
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

    pub(super) fn disable(&self, targets: &[String]) -> Vec<String> {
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
        global_access: plan
            .global_access
            .unwrap_or_else(|| found.access.as_ref().is_some_and(|access| access.enabled)),
        previous_access: found.access.clone(),
        steps: Vec::new(),
        test_commands: test_commands(invocation, &integration_slug, &plan.models),
        resume_commands: Vec::new(),
    };
    resolution_steps(&mut receipt, &plan, &found);

    if plan.dry_run {
        planned_steps(&mut receipt, &plan, &found, &program(invocation));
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

/// Step 1, the reads: workspaces, catalog, integration, egress allowlist, and a reused
/// integration's models and global workspace access.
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
                        "Integration '{shown}' was not found; nothing was sent (list them with '{} gateway integrations list')",
                        program(invocation)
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
                        "The egress allowlist answer is incomplete, so '{host}' could not be checked; nothing was sent (check '{} gateway egress-allowlist list --search {host}', then rerun with --skip-egress-allowlist)",
                        program(invocation)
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
    let access = match &existing {
        Some((id, slug, _)) => Some(global_access::read(invocation, clients, id, slug).await?),
        None => None,
    };

    Ok(Found {
        workspaces,
        provider,
        existing,
        egress,
        current,
        access,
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
/// `program` starts the hint commands (`airs`, with the run's explicit `--tenant`).
fn egress_without_write(egress: &Egress, program: &str) -> Option<(StepStatus, String, String)> {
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
                "Skipped (--skip-egress-allowlist); allowlist a custom host yourself with '{program} gateway egress-allowlist create --domain <host>'"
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
        "{} {} with default provider '{slug}'; other bindings preserved; {}",
        if done { "Bound to" } else { "Bind to" },
        names.join(", "),
        receipt.global_access_phrase(done)
    )
}

/// The dry run's write steps, all `planned` except what needs no write.
fn planned_steps(
    receipt: &mut Receipt,
    plan: &GatewayProviderOnboardPlan,
    found: &Found,
    program: &str,
) {
    match egress_without_write(&found.egress, program) {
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
                    "Create integration '{}' ({}) on provider {provider}{}{}",
                    new.name,
                    new.slug,
                    host.map(|host| format!(" with custom host {host}"))
                        .unwrap_or_default(),
                    if new.key == KeySource::Prompt {
                        NO_CREDENTIAL_READ
                    } else {
                        ""
                    }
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
        "bind it to workspace(s) {} with default provider '{slug}'; {}",
        names.join(", "),
        receipt.global_access_phrase(false)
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
    let egress_done = match (
        egress_without_write(&found.egress, &program(invocation)),
        &bodies.egress,
    ) {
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
                            "Integration '{}' was created, but the answer carried no id; find it with '{} gateway integrations list'",
                            gateway::shown(&new.slug),
                            program(invocation)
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
        &bind_body(
            &receipt.workspace_ids(),
            &found
                .access
                .clone()
                .unwrap_or_default()
                .body(receipt.global_access),
            &slug,
        ),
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
                let safe = terminal_safe(&shown);
                let id = &ws.id;
                // The step's status and detail, and the middle of the error message.
                let (status, detail, problem) = match listing(&answer, &slug, &integration_id) {
                    Listing::Listed => {
                        receipt.push(
                            "verify_provider",
                            StepStatus::Verified,
                            &ws.id,
                            format!("Provider '{slug}' is listed on workspace {shown}"),
                        );
                        continue;
                    }
                    Listing::Truncated { rows, total } => (
                        StepStatus::Unknown,
                        format!(
                            "could not be confirmed on workspace {shown}: the service returned {rows} of {total} providers (the API offers no continuation)"
                        ),
                        format!(
                            "could not be confirmed on workspace {safe} ({id}): the service returned {rows} of {total} providers and the API offers no continuation"
                        ),
                    ),
                    Listing::Unowned => (
                        StepStatus::Unknown,
                        format!(
                            "could not be confirmed on workspace {shown}: its row names no integration_id, so it cannot be matched to integration {integration_id}"
                        ),
                        format!(
                            "could not be confirmed on workspace {safe} ({id}): its row names no integration_id, so it cannot be matched to integration {integration_id}"
                        ),
                    ),
                    Listing::Archived => (
                        StepStatus::Failed,
                        format!("on workspace {shown} is archived"),
                        format!("on workspace {safe} ({id}) is archived"),
                    ),
                    Listing::OtherIntegration(other) => (
                        StepStatus::Failed,
                        format!(
                            "on workspace {shown} belongs to integration {other}, not {integration_id}"
                        ),
                        format!(
                            "on workspace {safe} ({id}) belongs to integration {}, not {integration_id}",
                            scrub_line(&other, &invocation.secrets)
                        ),
                    ),
                    Listing::Missing => (
                        StepStatus::Failed,
                        format!("is not listed on workspace {shown}"),
                        format!("is not listed on workspace {safe} ({id}) yet"),
                    ),
                };
                receipt.push(
                    "verify_provider",
                    status,
                    &ws.id,
                    format!("Provider '{slug}' {detail}"),
                );
                failure.get_or_insert_with(|| {
                    CliError::operational(format!(
                        "Provider '{}' {problem}; the integration and its bindings were saved. Check it with '{} gateway providers list --workspace {id}'",
                        gateway::shown(&slug),
                        program(invocation),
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

/// What a workspace's provider list says about the provider the binding created (step 6).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Listing {
    /// A row with the slug whose `integration_id` is this integration, not archived.
    Listed,
    /// No row matches and the answer is incomplete: `rows` returned of `total` (a number
    /// or `more than <rows>`), so the provider may sit beyond it.
    Truncated { rows: usize, total: String },
    /// This integration's row with the slug is archived.
    Archived,
    /// A live row with the slug names no `integration_id` (missing, `null` or not a
    /// string), so it cannot be matched to this integration: not verified.
    Unowned,
    /// The slug belongs to another integration (its `integration_id`).
    OtherIntegration(String),
    /// A complete answer without the slug.
    Missing,
}

/// Find the provider on one workspace's list: a row matches only when its `slug` is
/// `slug`, its `integration_id` is the string `integration` (compared without case) and
/// its `status` is not `archived`. A row that names no integration proves nothing
/// ([`Listing::Unowned`]). Without a match, an incomplete answer (`total` above the rows,
/// or `has_more`; the API offers no continuation) is never reported as missing.
pub(super) fn listing(answer: &OValue, slug: &str, integration: &str) -> Listing {
    /// The row's `integration_id`, when it is a string.
    fn owner(row: &OValue) -> Option<&str> {
        row.get("integration_id").and_then(OValue::as_str)
    }
    let rows = answer
        .get("data")
        .and_then(OValue::as_array)
        .unwrap_or_default();
    let same_slug: Vec<&OValue> = rows
        .iter()
        .filter(|row| row.get("slug").and_then(OValue::as_str) == Some(slug))
        .collect();
    let ours = |row: &OValue| owner(row).is_some_and(|id| id.eq_ignore_ascii_case(integration));
    let archived = |row: &OValue| {
        row.get("status")
            .and_then(OValue::as_str)
            .is_some_and(|status| status.eq_ignore_ascii_case("archived"))
    };
    if same_slug.iter().any(|row| ours(row) && !archived(row)) {
        return Listing::Listed;
    }
    let has_more = matches!(answer.get("has_more"), Some(OValue::Bool(true)));
    if let Some(incomplete) = gateway::incomplete_total(rows.len(), answer.get("total"), has_more) {
        let total = match incomplete {
            gateway::Incomplete::Of(total) => total.to_string(),
            gateway::Incomplete::MoreThanRows => format!("more than {}", rows.len()),
        };
        return Listing::Truncated {
            rows: rows.len(),
            total,
        };
    }
    if same_slug.iter().copied().any(ours) {
        return Listing::Archived;
    }
    // A live row without an owner may be this integration's: never "another's".
    if same_slug
        .iter()
        .any(|row| owner(row).is_none() && !archived(row))
    {
        return Listing::Unowned;
    }
    match same_slug.iter().copied().find_map(owner) {
        Some(other) => Listing::OtherIntegration(other.to_owned()),
        // Only archived rows that name no integration: not live either way.
        None if !same_slug.is_empty() => Listing::Archived,
        None => Listing::Missing,
    }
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
