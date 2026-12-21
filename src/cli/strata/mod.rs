//! CLI definitions for `airs strata` / `scm strata` (`docs/STRATA_CLI_DESIGN.md`).

mod adem;
mod deployment;
mod identity;
mod incidents;
mod insights;
mod mobile_agent;
mod network;
mod objects;
mod operations;
mod security;
mod setup;
mod ztna;

pub use adem::*;
pub use deployment::*;
pub use identity::*;
pub use incidents::*;
pub use insights::*;
pub use mobile_agent::*;
pub use network::*;
pub use objects::*;
pub use operations::*;
pub use security::*;
pub use setup::*;
pub use ztna::*;

use crate::strata::container::ContainerArgs;
use crate::strata::list_query::StrataListArgs;
use clap::{Args, Subcommand};

/// Strata Cloud Manager configuration and operations umbrella (`airs strata` / `scm strata`).
#[derive(Args, Clone)]
pub struct StrataGroup {
    #[command(subcommand)]
    pub command: Option<StrataCommand>,
}

#[derive(Subcommand, Clone)]
pub enum StrataCommand {
    /// Push candidate configuration changes to Strata Cloud Manager (shortcut for `strata operations commit`)
    Commit(CommitArgs),
    /// Inspect and wait on Strata Cloud Manager jobs (shortcut for `strata operations jobs`)
    Jobs(JobsGroup),
    /// Strata Cloud Manager setup resources (devices, folders, labels, snippets, variables)
    Setup(Box<SetupGroup>),
    /// Strata Cloud Manager operations (commit, jobs, local-config, live device queries)
    #[command(visible_alias = "ops")]
    Operations(OperationsGroup),
    /// Strata Cloud Manager configuration objects (addresses, services, applications, EDLs, HIP, profiles, tags, schedules)
    #[command(visible_alias = "obj")]
    Objects(Box<ObjectsGroup>),
    /// Strata Cloud Manager security policies and profiles (rules, decryption, app-override, auth-rules, threat/URL/WildFire profiles)
    #[command(visible_alias = "sec")]
    Security(Box<SecurityGroup>),
    /// Strata Cloud Manager identity and authentication server profiles (auth, Kerberos, LDAP, RADIUS, SAML, TACACS+)
    #[command(visible_alias = "id")]
    Identity(Box<IdentityGroup>),
    /// Strata Cloud Manager unified incidents (`/incidents/v1`)
    #[command(visible_alias = "incident")]
    Incidents(IncidentsGroup),
    /// Prisma Access Insights v3.0 alerts and resource queries (`/insights/v3.0`)
    #[command(visible_alias = "insight")]
    Insights(InsightsGroup),
    /// Prisma Access Deployment services (remote-networks, service-connections, bandwidth-allocations, bgp-routing, internal-dns-servers, locations, shared-infrastructure-settings)
    #[command(visible_alias = "dep")]
    Deployment(Box<DeploymentGroup>),
    /// Prisma Access Mobile Agent / GlobalProtect services (agent-profiles, agent-versions, auth-settings, enablement, forwarding-*, global-settings, infrastructure-settings, locations, tunnel-profiles)
    #[command(visible_aliases = ["mobile", "gp"])]
    MobileAgent(Box<MobileAgentGroup>),
    /// Strata Cloud Manager Network services (30 services: tunnels, zones, QoS, DNS, NAT, PBF, 9 interfaces, 10 routing/BGP/OSPF)
    #[command(visible_alias = "net")]
    Network(Box<NetworkGroup>),
    /// Prisma Access ZTNA Connector v2.0 (tenant, connector-groups, connectors, images, applications, subnets, wildcards, discovered-applications)
    Ztna(Box<ZtnaGroup>),
    /// Prisma Access Autonomous Digital Experience Management (ADEM) Telemetry v2 (13 read-only endpoints)
    Adem(AdemGroup),
}

/// Shared additive override flags for Strata `create` and `update` commands.
#[derive(Args, Clone, Debug, Default)]
pub struct StrataOverridesArgs {
    /// Optional JSON or YAML base payload file (`-` for stdin); named flags override file fields
    #[arg(long, value_name = "path")]
    pub file: Option<String>,
    /// Set a field via dotted path with JSON-typed value (e.g. --set port=443, repeatable)
    #[arg(long = "set", value_name = "path=value", allow_hyphen_values = true)]
    pub sets: Vec<String>,
    /// Set a field via dotted path as a literal string (e.g. --set-string code=007, repeatable)
    #[arg(
        long = "set-string",
        value_name = "path=value",
        allow_hyphen_values = true
    )]
    pub set_strings: Vec<String>,
    /// Remove a field via dotted path (repeatable)
    #[arg(long = "clear", value_name = "path")]
    pub clears: Vec<String>,
}

/// Shared `backup` arguments for Strata configuration resources.
#[derive(Args, Clone, Debug, Default)]
pub struct StrataBackupArgs {
    /// Write backup to a file path instead of stdout
    #[arg(long, value_name = "path")]
    pub file: Option<String>,
    /// Serialization format: yaml (default) or json
    #[arg(long, value_name = "yaml|json")]
    pub format: Option<String>,
    /// Overwrite an existing `--file` destination
    #[arg(long)]
    pub force: bool,
}

/// Shared `load` arguments for declarative Strata YAML/JSON bulk import.
#[derive(Args, Clone, Debug)]
pub struct StrataLoadArgs {
    /// YAML or JSON input file (`-` for stdin)
    #[arg(long, value_name = "path")]
    pub file: String,
    /// Preview creates, updates, and skips without mutating Strata Cloud Manager
    #[arg(long)]
    pub dry_run: bool,
    /// Conflict behavior when a named resource already exists: error (default), skip, or update
    #[arg(long, value_name = "error|skip|update")]
    pub on_conflict: Option<String>,
}

/// `load` arguments for a tenant singleton (one settings object per file, no
/// `--on-conflict`).
#[derive(Args, Clone, Debug)]
pub struct StrataSingletonLoadArgs {
    /// YAML or JSON file holding one settings object, bare or under its wrapper key (`-` for stdin)
    #[arg(long, value_name = "path")]
    pub file: String,
    /// Read the live settings and report the drift (`changed`, `request`) without writing
    #[arg(long)]
    pub dry_run: bool,
}

/// Shared `delete` confirmation flag.
#[derive(Args, Clone, Debug)]
pub struct DeleteRefArgs {
    /// Resource name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// Shared positional `<name-or-id>` argument for `get`.
#[derive(Args, Clone, Debug)]
pub struct GetRefArgs {
    /// Resource name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
}

// ---------------------------------------------------------------------------
// Shared ordered rulebase verb argument structs
// ---------------------------------------------------------------------------

#[derive(Args, Clone, Debug)]
pub struct RulebaseListArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    #[command(flatten)]
    pub list: StrataListArgs,
}

#[derive(Args, Clone, Debug)]
pub struct RulebaseGetArgs {
    /// Rule name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct RulebaseDeleteArgs {
    /// Rule name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct RulebaseMoveArgs {
    /// Rule name or UUID to reorder
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Target placement: top, bottom, before, or after
    #[arg(long, value_name = "top|bottom|before|after")]
    pub destination: String,
    /// Anchor rule name or UUID (required for `--destination before|after`)
    #[arg(long, value_name = "name-or-id")]
    pub destination_rule: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct RulebaseBackupArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    #[command(flatten)]
    pub backup: StrataBackupArgs,
}

#[derive(Args, Clone, Debug)]
pub struct RulebaseLoadArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    #[command(flatten)]
    pub load: StrataLoadArgs,
}
