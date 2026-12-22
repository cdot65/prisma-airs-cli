//! The receipt of `airs workflows gateway-provider-onboard` (`pretty`, `table`, `json`)
//! and the shell commands it prints (test and resume).

use super::global_access::GlobalAccess;
use super::plan::{GatewayProviderOnboardPlan, KeySource, NewIntegration};
use crate::commands::Invocation;
use crate::commands::workflows::{
    BANNER_SUBTITLE, BANNER_TITLE, StepReceipt, StepStatus, WorkflowStatus, safe_field, scrub_line,
};
use crate::error::CliError;
use crate::gateway::{views, withhold};
use crate::json::OValue;
use crate::output::{Format, terminal_safe};
use crate::render::{pretty, table};
use crate::store::PROGRAM;

const WORKFLOW: &str = "gateway-provider-onboard";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WorkspaceRow {
    pub(super) id: String,
    pub(super) slug: String,
    pub(super) name: String,
}

impl WorkspaceRow {
    pub(super) fn shown(&self) -> String {
        if self.name.is_empty() {
            self.id.clone()
        } else {
            format!("'{}'", self.name)
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Receipt {
    pub(super) status: WorkflowStatus,
    pub(super) dry_run: bool,
    pub(super) tsg_id: String,
    pub(super) workspaces: Vec<WorkspaceRow>,
    pub(super) provider_id: Option<String>,
    pub(super) provider_slug: Option<String>,
    pub(super) integration_id: Option<String>,
    pub(super) integration_slug: String,
    pub(super) egress_domain: Option<String>,
    pub(super) models: Vec<String>,
    /// The other enabled models the run disables (`None` until a new integration's
    /// models are read).
    pub(super) disabled_models: Option<Vec<String>>,
    pub(super) keep_catalog_models: bool,
    /// The setting after the run.
    pub(super) global_access: bool,
    /// A reused integration's stored setting.
    pub(super) previous_access: Option<GlobalAccess>,
    pub(super) steps: Vec<StepReceipt>,
    pub(super) test_commands: Vec<String>,
    pub(super) resume_commands: Vec<String>,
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
        if let Some(previous) = &self.previous_access {
            entries.push((
                "previousGlobalAccess".to_owned(),
                OValue::Bool(previous.enabled),
            ));
        }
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

    pub(super) fn push(
        &mut self,
        step: &'static str,
        status: StepStatus,
        target: &str,
        detail: String,
    ) {
        self.steps.push(StepReceipt {
            step,
            status,
            target: target.to_owned(),
            detail,
        });
    }

    /// The steps after a stop, each `skipped`.
    pub(super) fn skip_from(&mut self, stage: Stage) {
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

    /// The binding's effect on global access: a reused integration's setting is named as
    /// kept or as a change.
    pub(super) fn global_access_phrase(&self, done: bool) -> String {
        let word = |on: bool| if on { "on" } else { "off" };
        let to = word(self.global_access);
        let Some(previous) = &self.previous_access else {
            return format!("global access {to}");
        };
        if previous.enabled == self.global_access {
            let limits = if previous.limited() {
                " with its limits"
            } else {
                ""
            };
            return format!("global access kept {to}{limits}");
        }
        let from = word(previous.enabled);
        let limits = if previous.limited() {
            ", its limits kept"
        } else {
            ""
        };
        if done {
            format!("global access changed from {from} to {to}{limits}")
        } else {
            format!("change global access from {from} to {to}{limits}")
        }
    }

    pub(super) fn workspace_ids(&self) -> Vec<String> {
        self.workspaces.iter().map(|ws| ws.id.clone()).collect()
    }
}

/// The write stages, in order (a stop skips the later ones).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stage {
    Egress,
    Integration,
    Models,
    Bind,
    Verify,
}

pub(super) fn render(
    invocation: &mut Invocation,
    receipt: &Receipt,
    format: Format,
) -> Result<(), CliError> {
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
            let mut access = safe_field(&raw, "globalAccess");
            if let Some(previous) = &receipt.previous_access
                && previous.enabled != receipt.global_access
            {
                access.push_str(&format!(" (was {})", previous.enabled));
            }
            summary.push(("Global access", access));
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
pub(super) fn render_failure(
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
pub(super) fn quote(arg: &str) -> String {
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

pub(super) fn program(invocation: &Invocation) -> String {
    match &invocation.tenant_flag {
        Some(tenant) => format!("{PROGRAM} --tenant {}", quote(tenant)),
        None => PROGRAM.to_owned(),
    }
}

pub(super) fn test_commands(invocation: &Invocation, slug: &str, models: &[String]) -> Vec<String> {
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
    if let Some(value) = plan.global_access {
        flags.push_str(&format!(" --global-access {value}"));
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
/// `egress_pending` (then `--base-url` is repeated so the step runs again). A run that
/// creates the integration names the `false` it promised, which a reuse would not assume.
pub(super) fn resume_existing(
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
    let access = if plan.new_integration().is_some() && plan.global_access.is_none() {
        " --global-access false"
    } else {
        ""
    };
    format!(
        "{} workflows {WORKFLOW} --existing-integration {}{egress}{}{access}",
        program(invocation),
        quote(integration),
        common_flags(plan, workspaces)
    )
}

/// Rerun the creation (nothing of it exists), past the egress step when it is done.
pub(super) fn resume_create(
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
