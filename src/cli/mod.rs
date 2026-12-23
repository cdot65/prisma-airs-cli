//! Command-line definitions for every command, split by domain.
//!
//! Values are kept as raw strings wherever the CLI owns the validation message
//! (output formats, paging numbers, tenant names), so usage errors match the
//! TypeScript wording instead of clap's.

mod browser;
mod dlp;
mod gateway;
mod iam;
mod mcp;
mod modelsec;
mod output_table;
mod redact;
mod redteam;
mod runtime;
mod scopes;
mod strata;
mod subscription;
mod supplychain;
mod tenancy;
mod tenant;
mod workflows;
mod workspaces;

#[cfg(test)]
mod tests;

pub use browser::*;
pub use dlp::*;
pub use gateway::*;
pub use iam::*;
pub use mcp::*;
pub use modelsec::*;
pub use output_table::{LEAF_OUTPUT, leaf_output_help};
pub use redact::redacted_parse_error;
pub use redteam::*;
pub use runtime::*;
pub use scopes::*;
pub use strata::*;
pub use subscription::*;
pub use supplychain::*;
pub use tenancy::*;
pub use tenant::*;
pub use workflows::*;
pub use workspaces::*;

use crate::output::Format;
use crate::store::PROGRAM;
use clap::{Args, CommandFactory, Parser, Subcommand};
use tenant::TENANT_EXAMPLES;

const ROOT_ABOUT: &str = "Native Prisma AIRS CLI: tenants, diagnostics, runtime profiles, topics, scans and DLP, AI Red Team, Model Security, AI Gateway, and AI Supply Chain";

const DOCTOR_EXAMPLES: &str = "Examples:
  $ airs doctor
  $ airs doctor --output json | jq '.[] | select(.status != \"pass\")'";

/// Root command line.
#[derive(Parser)]
#[command(
    name = PROGRAM,
    bin_name = PROGRAM,
    version,
    about = ROOT_ABOUT,
    args_override_self = true
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,
    #[command(subcommand)]
    pub command: Option<TopCommand>,
}

/// Flags accepted before or after any subcommand.
#[derive(Args, Clone, Default)]
pub struct GlobalArgs {
    /// Output format (`command()` writes each command's supported formats here)
    #[arg(long, global = true, value_name = "format", allow_hyphen_values = true)]
    pub output: Option<String>,
    /// Suppress status and decorative output (data and errors still print)
    #[arg(long, global = true)]
    pub quiet: bool,
    /// Write redacted API diagnostics to a private JSONL file
    #[arg(long, global = true)]
    pub debug: bool,
    /// Use this registered tenant for one invocation without changing the selection
    #[arg(long, global = true, value_name = "name", allow_hyphen_values = true)]
    pub tenant: Option<String>,
}

#[derive(Subcommand)]
pub enum TopCommand {
    /// Manage Prisma Access Browser users, devices, apps, assets, integrations, and config (/seb-api/v1)
    #[command(visible_aliases = ["prisma-browser", "seb"])]
    Browser(BrowserGroup),
    /// Manage tenants (the only configuration source)
    #[command(after_help = TENANT_EXAMPLES)]
    Tenant(TenantGroup),
    /// Check the selected tenant, its config file, credentials, and API connectivity (preflight)
    #[command(after_help = DOCTOR_EXAMPLES)]
    Doctor,
    /// Manage and observe Prisma AIRS AI Gateway resources
    Gateway(GatewayGroup),
    /// Manage SCM IAM identities, roles, permissions, scopes, access policies, and OAuth userinfo
    Iam(IamGroup),
    /// Optional runtime MCP service: connections and sign-in
    Mcp(McpGroup),
    /// AI Model Security operations — groups, rules, scans
    #[command(
        after_help = "Skill scans, supply chain groups and trust overrides moved to 'airs supplychain'."
    )]
    ModelSecurity(ModelSecGroup),
    /// Runtime prompt scanning against AIRS profiles
    Runtime(RuntimeGroup),
    /// AI Red Team scan operations
    Redteam(RedteamGroup),
    /// Manage SCM IAM scopes and access policies (/iam/v1)
    #[command(visible_alias = "scope")]
    Scopes(ScopesGroup),
    /// Manage Palo Alto Networks Strata Cloud Manager (NGFW & Prisma Access)
    Strata(StrataGroup),
    /// Manage SCM subscription application instances and claimed licenses (/subscription/v1)
    #[command(visible_alias = "subscriptions")]
    Subscription(SubscriptionGroup),
    /// AI Supply Chain Security: skill scans, security groups, overrides and scan telemetry
    Supplychain(SupplychainGroup),
    /// Manage SCM Tenant Service Groups and hierarchy (/tenancy/v1)
    #[command(visible_aliases = ["tsgs", "tsg"])]
    Tenancy(TenancyGroup),
    /// Run guided multi-step operational workflows across Prisma AIRS resources
    #[command(visible_alias = "workflow")]
    Workflows(WorkflowsGroup),
    /// Manage Prisma AIRS workspaces (Workspace Service primary, Gateway planes via --plane)
    #[command(visible_alias = "workspace")]
    Workspaces(WorkspacesGroup),
}

/// The clap command, built so nested help shows full program paths. Each leaf's
/// `--output` help names exactly the formats that command accepts.
pub fn command() -> clap::Command {
    let mut command = Cli::command();
    command.build();
    let root_help = format!("Output format: {}", Format::valid_names());
    // `mut_args` edits in place; `mut_arg` would re-append the argument and leave the
    // built command's key index stale.
    let with_help = |command: clap::Command, help: String| {
        command.mut_args(move |arg| {
            if arg.get_id() == "output" {
                arg.help(help.clone())
            } else {
                arg
            }
        })
    };
    fn everywhere(
        command: clap::Command,
        help: &str,
        with_help: &dyn Fn(clap::Command, String) -> clap::Command,
    ) -> clap::Command {
        with_help(command, help.to_owned()).mut_subcommands(|sub| everywhere(sub, help, with_help))
    }
    let mut command = everywhere(command, &root_help, &with_help);
    for &(path, policy) in LEAF_OUTPUT {
        let mut leaf = Some(&mut command);
        for name in path {
            leaf = leaf.and_then(|parent| parent.find_subcommand_mut(name));
        }
        if let Some(leaf) = leaf {
            let help = leaf_output_help(policy);
            *leaf = with_help(std::mem::take(leaf), help);
        }
    }
    // `--workspace` is global to `supplychain`, but its telemetry commands refuse it.
    fn hide_workspace(command: clap::Command) -> clap::Command {
        command
            .mut_args(|arg| {
                if arg.get_id() == "workspace" {
                    arg.hide(true)
                } else {
                    arg
                }
            })
            .mut_subcommands(hide_workspace)
    }
    if let Some(supplychain) = command.find_subcommand_mut("supplychain") {
        for name in TELEMETRY {
            if let Some(sub) = supplychain.find_subcommand_mut(name) {
                *sub = hide_workspace(std::mem::take(sub));
            }
        }
    }
    command
}

/// Help for the command group at `path` (empty for the root), as clap renders it.
pub fn group_help(path: &[&str]) -> String {
    fn render(command: &mut clap::Command, path: &[&str]) -> String {
        match path.split_first() {
            Some((name, rest)) if command.find_subcommand(name).is_some() => {
                match command.find_subcommand_mut(name) {
                    Some(next) => render(next, rest),
                    None => command.render_help().to_string(),
                }
            }
            _ => command.render_help().to_string(),
        }
    }
    render(&mut command(), path)
}

/// New evidence commands reject repeated local scalar flags, unlike the inherited
/// TypeScript last-value-wins setting. Consume option values so flag-shaped text
/// in a title, ID or path cannot be mistaken for another option occurrence.
pub fn evidence_repetitions(args: &[std::ffi::OsString], cli: &Cli) -> Option<String> {
    let (evidence, direct, named) = match &cli.command {
        Some(TopCommand::Runtime(group)) => (
            matches!(
                &group.command,
                Some(RuntimeCommand::ScanLogs(_) | RuntimeCommand::Report(_))
            ),
            matches!(
                &group.command,
                Some(
                    RuntimeCommand::Scan(_)
                        | RuntimeCommand::BulkScan(_)
                        | RuntimeCommand::ResumePoll(_)
                )
            ),
            false,
        ),
        Some(TopCommand::Tenant(group)) => (
            false,
            false,
            matches!(&group.command, Some(TenantCommand::Scanners(_))),
        ),
        _ => (false, false, false),
    };
    if !evidence && !direct && !named {
        return None;
    }
    let evidence_scalars = [
        "--scanner",
        "--file",
        "--expect-tsg",
        "--force",
        "--timeout",
        "--concurrency",
        "--max-requests",
        "--interval",
        "--unit",
        "--filter",
        "--limit",
        "--offset",
        "--max-pages",
        "--max-events",
        "--max-reports",
        "--output-file",
        "--from-evidence",
        "--review-file",
        "--bundle-dir",
        "--title",
        "--all",
        "--strict",
    ];
    let named_scalars = [
        "--file",
        "--stdin",
        "--replace",
        "--app-id",
        "--use",
        "--force",
        "--expect-tsg",
    ];
    let scalars: &[&str] = if named {
        &named_scalars
    } else if evidence {
        &evidence_scalars
    } else {
        &["--scanner"]
    };
    let bools = [
        "--stdin",
        "--replace",
        "--force",
        "--all",
        "--strict",
        "--quiet",
        "--debug",
        "--help",
        "--version",
        "-h",
        "-V",
    ];
    let mut seen = std::collections::BTreeSet::new();
    let mut i = 1;
    while i < args.len() {
        let text = args[i].to_string_lossy();
        if text == "--" {
            break;
        }
        if text.starts_with('-') {
            let flag = text.split('=').next().unwrap_or_default();
            if scalars.contains(&flag) && !seen.insert(flag.to_owned()) {
                return Some(format!("{flag} may be supplied only once"));
            }
            let takes_value = (scalars.contains(&flag) && !bools.contains(&flag))
                || [
                    "--profile",
                    "--response",
                    "--file",
                    "--input",
                    "--session-id",
                    "--batch-size",
                    "--output-file",
                    "--tenant",
                    "--output",
                    "--format",
                    "--app-id",
                    "--scan-id",
                    "--report-id",
                ]
                .contains(&flag);
            if takes_value && !text.contains('=') {
                i += 1;
            }
        }
        i += 1;
    }
    None
}
