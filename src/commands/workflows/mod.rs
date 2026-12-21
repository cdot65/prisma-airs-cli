//! Top-level `airs workflows` (alias `workflow`): guided multi-step operational workflows.
//!
//! Each workflow composes existing atomic Prisma AIRS operations into a declarative
//! easy-button command with offline `--dry-run` planning, structured `pretty|table|json`
//! receipts, safe rollback when nothing downstream depends on an earlier step, and
//! actionable resume commands when a multi-step run stops mid-flight.

pub mod gateway_provider_onboard;
pub mod strata_deploy;
pub mod workspace_bootstrap;

use super::{Invocation, Plan};
use crate::cli::{WorkflowsCommand, WorkflowsGroup};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext};
use crate::gateway::{views, withhold};
use crate::json::OValue;
use crate::output::{self, Format, terminal_safe};
use crate::render::{pretty, table};

/// Banner title for pretty workflow receipts.
pub const BANNER_TITLE: &str = "Prisma AIRS — Workflows";
/// Banner subtitle for pretty workflow receipts.
pub const BANNER_SUBTITLE: &str = "Guided multi-step operations";

/// A validated `airs workflows ...` plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkflowPlan {
    WorkspaceBootstrap(Box<workspace_bootstrap::WorkspaceBootstrapPlan>),
    StrataDeploy(Box<strata_deploy::StrataDeployPlan>),
    GatewayProviderOnboard(Box<gateway_provider_onboard::GatewayProviderOnboardPlan>),
}

impl WorkflowPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::WorkspaceBootstrap(plan) => plan.interrupt_context(),
            Self::StrataDeploy(plan) => plan.interrupt_context(),
            Self::GatewayProviderOnboard(plan) => plan.interrupt_context(),
        }
    }

    pub fn debug_policy(&self) -> DebugPolicy {
        match self {
            Self::WorkspaceBootstrap(plan) => plan.debug_policy(),
            Self::StrataDeploy(plan) => plan.debug_policy(),
            Self::GatewayProviderOnboard(plan) => plan.debug_policy(),
        }
    }
}

/// Plan `airs workflows ...` before reading any tenant or contacting the network.
pub fn plan(group: &WorkflowsGroup, explicit: Option<&str>) -> Result<Plan, CliError> {
    let format = output::validate_explicit(explicit)?;
    let Some(command) = &group.command else {
        return Ok(Plan::GroupHelp(&["workflows"]));
    };
    match command {
        WorkflowsCommand::WorkspaceBootstrap(args) => {
            let planned = workspace_bootstrap::plan(args, format)?;
            Ok(Plan::Workflow(Box::new(WorkflowPlan::WorkspaceBootstrap(
                Box::new(planned),
            ))))
        }
        WorkflowsCommand::StrataDeploy(args) => {
            let planned = strata_deploy::plan(args, format)?;
            Ok(Plan::Workflow(Box::new(WorkflowPlan::StrataDeploy(
                Box::new(planned),
            ))))
        }
        WorkflowsCommand::GatewayProviderOnboard(args) => {
            let planned = gateway_provider_onboard::plan(args, format)?;
            Ok(Plan::Workflow(Box::new(
                WorkflowPlan::GatewayProviderOnboard(Box::new(planned)),
            )))
        }
    }
}

/// Dispatch a validated `WorkflowPlan`.
pub async fn dispatch(invocation: &mut Invocation, plan: WorkflowPlan) -> Result<(), CliError> {
    match plan {
        WorkflowPlan::WorkspaceBootstrap(planned) => {
            workspace_bootstrap::run(invocation, *planned).await
        }
        WorkflowPlan::StrataDeploy(planned) => strata_deploy::run(invocation, *planned).await,
        WorkflowPlan::GatewayProviderOnboard(planned) => {
            gateway_provider_onboard::run(invocation, *planned).await
        }
    }
}

/// Outcome of one step inside a workflow receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Planned,
    Validated,
    Created,
    Loaded,
    Committed,
    Reused,
    Bound,
    Assigned,
    AlreadyPresent,
    Resolved,
    Enabled,
    Verified,
    Skipped,
    Failed,
    Unknown,
}

impl StepStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Validated => "validated",
            Self::Created => "created",
            Self::Loaded => "loaded",
            Self::Committed => "committed",
            Self::Reused => "reused",
            Self::Bound => "bound",
            Self::Assigned => "assigned",
            Self::AlreadyPresent => "already_present",
            Self::Resolved => "resolved",
            Self::Enabled => "enabled",
            Self::Verified => "verified",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }

    fn bullet(self) -> pretty::Bullet {
        match self {
            Self::Created
            | Self::Validated
            | Self::Loaded
            | Self::Committed
            | Self::Reused
            | Self::Bound
            | Self::Assigned
            | Self::AlreadyPresent
            | Self::Resolved
            | Self::Enabled
            | Self::Verified => pretty::Bullet::Pass,
            Self::Planned => pretty::Bullet::Neutral,
            Self::Skipped => pretty::Bullet::Skip,
            Self::Unknown => pretty::Bullet::Warn,
            Self::Failed => pretty::Bullet::Fail,
        }
    }
}

/// Overall workflow run status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkflowStatus {
    Planned,
    Succeeded,
    Failed,
}

impl WorkflowStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
        }
    }
}

/// One ordered step record in a workflow receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepReceipt {
    pub step: &'static str,
    pub status: StepStatus,
    pub target: String,
    pub detail: String,
}

/// Source of a principal/role assignment entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignmentSource {
    SelfAccount,
    Explicit,
}

impl AssignmentSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SelfAccount => "self",
            Self::Explicit => "explicit",
        }
    }
}

/// Per-principal role assignment record in a workflow receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssignmentReceipt {
    pub principal: String,
    pub role: String,
    pub source: AssignmentSource,
    pub status: StepStatus,
    pub policy_id: Option<String>,
}

/// Structured receipt emitted by a workflow across `json`, `table`, and `pretty`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowReceipt {
    pub workflow: &'static str,
    pub status: WorkflowStatus,
    pub dry_run: bool,
    pub tsg_id: String,
    pub scope_name: Option<String>,
    pub resource_prn: Option<String>,
    pub workspace_id: Option<String>,
    pub workspace_name: Option<String>,
    pub steps: Vec<StepReceipt>,
    pub assignments: Vec<AssignmentReceipt>,
    pub resume_commands: Vec<String>,
}

impl WorkflowReceipt {
    pub fn to_ovalue(&self) -> OValue {
        let mut entries = vec![
            ("workflow".to_owned(), OValue::String(self.workflow.into())),
            (
                "status".to_owned(),
                OValue::String(self.status.as_str().into()),
            ),
            ("dryRun".to_owned(), OValue::Bool(self.dry_run)),
            ("tsgId".to_owned(), OValue::String(self.tsg_id.clone())),
        ];
        if let Some(scope) = &self.scope_name {
            entries.push(("scopeName".to_owned(), OValue::String(scope.clone())));
        }
        if let Some(prn) = &self.resource_prn {
            entries.push(("resourcePrn".to_owned(), OValue::String(prn.clone())));
        }
        if let Some(id) = &self.workspace_id {
            entries.push(("workspaceId".to_owned(), OValue::String(id.clone())));
        }
        if let Some(name) = &self.workspace_name {
            entries.push(("workspaceName".to_owned(), OValue::String(name.clone())));
        }
        let steps = self
            .steps
            .iter()
            .map(|step| {
                OValue::Object(vec![
                    ("step".to_owned(), OValue::String(step.step.into())),
                    (
                        "status".to_owned(),
                        OValue::String(step.status.as_str().into()),
                    ),
                    ("target".to_owned(), OValue::String(step.target.clone())),
                    ("detail".to_owned(), OValue::String(step.detail.clone())),
                ])
            })
            .collect();
        entries.push(("steps".to_owned(), OValue::Array(steps)));

        let assignments = self
            .assignments
            .iter()
            .map(|item| {
                let mut fields = vec![
                    (
                        "principal".to_owned(),
                        OValue::String(item.principal.clone()),
                    ),
                    ("role".to_owned(), OValue::String(item.role.clone())),
                    (
                        "source".to_owned(),
                        OValue::String(item.source.as_str().into()),
                    ),
                    (
                        "status".to_owned(),
                        OValue::String(item.status.as_str().into()),
                    ),
                ];
                if let Some(policy_id) = &item.policy_id {
                    fields.push(("policyId".to_owned(), OValue::String(policy_id.clone())));
                }
                OValue::Object(fields)
            })
            .collect();
        entries.push(("assignments".to_owned(), OValue::Array(assignments)));

        let resume = self
            .resume_commands
            .iter()
            .map(|cmd| OValue::String(cmd.clone()))
            .collect();
        entries.push(("resumeCommands".to_owned(), OValue::Array(resume)));

        OValue::Object(entries)
    }
}

/// Render a [`WorkflowReceipt`] with secret scrubbing and terminal-safe escaping.
pub fn render_receipt(
    invocation: &mut Invocation,
    receipt: &WorkflowReceipt,
    format: Format,
) -> Result<(), CliError> {
    let mut raw = receipt.to_ovalue();
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);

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
            if !receipt.resume_commands.is_empty() {
                invocation.output.status("Resume commands:");
                for cmd in &receipt.resume_commands {
                    let safe = scrub_line(cmd, &invocation.secrets);
                    invocation.output.status(&format!("  {safe}"));
                }
            }
            Ok(())
        }
        Format::Pretty => {
            pretty::banner(&mut invocation.output, BANNER_TITLE, Some(BANNER_SUBTITLE));
            let mut summary = vec![
                ("Workflow", safe_field(&raw, "workflow")),
                ("Status", safe_field(&raw, "status")),
                ("TSG", safe_field(&raw, "tsgId")),
            ];
            if raw.get("scopeName").is_some() {
                summary.push(("Scope", safe_field(&raw, "scopeName")));
            }
            if raw.get("resourcePrn").is_some() {
                summary.push(("Resource", safe_field(&raw, "resourcePrn")));
            }
            if raw.get("workspaceName").is_some() {
                summary.push(("Workspace", safe_field(&raw, "workspaceName")));
            }
            if raw.get("workspaceId").is_some() {
                summary.push(("Workspace ID", safe_field(&raw, "workspaceId")));
            }
            if receipt.dry_run {
                summary.push(("Mode", "dry-run (no API calls sent)".to_owned()));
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

            if !receipt.resume_commands.is_empty() {
                pretty::section(&mut invocation.output, "Resume Commands");
                for cmd in &receipt.resume_commands {
                    let safe = scrub_line(cmd, &invocation.secrets);
                    pretty::bullet(&mut invocation.output, &safe, pretty::Bullet::Warn);
                }
            }
            invocation.output.data_line("");
            Ok(())
        }
    }
}

/// Render and commit a partial-failure receipt to stdout before returning the error,
/// so callers parsing `--output json` still receive created IDs and `resumeCommands`.
pub fn render_partial_failure(
    invocation: &mut Invocation,
    receipt: &WorkflowReceipt,
    format: Format,
) -> Result<(), CliError> {
    render_receipt(invocation, receipt, format)?;
    invocation.output.commit_data()
}

fn safe_field(object: &OValue, key: &str) -> String {
    match object.get(key) {
        Some(OValue::String(text)) => terminal_safe(text).into_owned(),
        Some(OValue::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn scrub_line(text: &str, secrets: &crate::error::SecretSet) -> String {
    if secrets.carried_by(text) {
        "[REDACTED]".to_owned()
    } else {
        terminal_safe(text).into_owned()
    }
}
