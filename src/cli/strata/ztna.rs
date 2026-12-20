//! CLI definitions for `airs strata ztna` / `scm strata ztna`
//! (Prisma Access ZTNA Connector v2.0 — 8 subclients, 37 paths / 61 operations).

use super::StrataOverridesArgs;
use clap::{Args, Subcommand};
use std::path::PathBuf;

const ZTNA_EXAMPLES: &str = "Examples:
  $ airs strata ztna tenant status --output json
  $ airs strata ztna connector-groups list --output table
  $ airs strata ztna connectors list --output table
  $ airs strata ztna connectors pcaps download <oid> <id> --output-file capture.pcap
  $ airs strata ztna applications list --output json
  $ airs strata ztna discovered-applications list --output table";

#[derive(Args, Clone)]
#[command(after_help = ZTNA_EXAMPLES)]
pub struct ZtnaGroup {
    /// Override Strata/SASE region header (`x-panw-region`, default from tenant `strataRegion` or `americas`)
    #[arg(long, value_name = "region", global = true, allow_hyphen_values = true)]
    pub region: Option<String>,
    #[command(subcommand)]
    pub command: Option<ZtnaCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaCommand {
    /// Manage ZTNA private applications (/sse/connector/v2.0/api/applications)
    #[command(visible_alias = "apps")]
    Applications(ZtnaApplicationsGroup),
    /// Manage ZTNA connector groups (/sse/connector/v2.0/api/connector-groups)
    #[command(visible_alias = "groups")]
    ConnectorGroups(ZtnaConnectorGroupsGroup),
    /// List available ZTNA connector images (/sse/connector/v2.0/api/connector-images)
    #[command(visible_alias = "images")]
    ConnectorImages(ZtnaConnectorImagesGroup),
    /// Manage ZTNA connectors, quiesce mode, upgrades, pcaps, and tech-support bundles
    #[command(visible_alias = "connector")]
    Connectors(ZtnaConnectorsGroup),
    /// Inspect discovered ZTNA applications (/sse/connector/v2.0/api/discovered-applications)
    #[command(visible_alias = "discovered-apps")]
    DiscoveredApplications(ZtnaDiscoveredAppsGroup),
    /// Manage ZTNA IP subnets (/sse/connector/v2.0/api/subnets)
    #[command(visible_alias = "subnet")]
    Subnets(ZtnaSubnetsGroup),
    /// Inspect ZTNA tenant license, status, onboarding, and offboarding
    Tenant(ZtnaTenantGroup),
    /// Manage ZTNA wildcard applications (/sse/connector/v2.0/api/wildcards)
    #[command(visible_alias = "wildcard")]
    Wildcards(ZtnaWildcardsGroup),
}

// ---------------------------------------------------------------------------
// Shared ZTNA query & reference args
// ---------------------------------------------------------------------------

#[derive(Args, Clone, Debug, Default)]
pub struct ZtnaListArgs {
    /// Pagination offset
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Maximum items per page
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Sort specification
    #[arg(long, value_name = "sort", allow_hyphen_values = true)]
    pub sort: Option<String>,
    /// Search string
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Filter expression string
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filters: Option<String>,
}

#[derive(Args, Clone, Debug, Default)]
pub struct ZtnaFilterArgs {
    /// Filter field name
    #[arg(long, value_name = "field", allow_hyphen_values = true)]
    pub field: Option<String>,
    /// Search substring
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub search: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaOidArgs {
    /// ZTNA resource object ID (`oid`)
    #[arg(value_name = "oid")]
    pub oid: String,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaOidListArgs {
    /// ZTNA connector group object ID (`oid`)
    #[arg(value_name = "oid")]
    pub oid: String,
    #[command(flatten)]
    pub list: ZtnaListArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaOidForceArgs {
    /// ZTNA resource object ID (`oid`)
    #[arg(value_name = "oid")]
    pub oid: String,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaForceOnlyArgs {
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

// ---------------------------------------------------------------------------
// Tenant
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaTenantGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaTenantCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaTenantCommand {
    /// Get ZTNA tenant license entitlements and usage counts
    License,
    /// Start ZTNA tenant offboarding (destructive; requires confirmation or --force)
    StartOffboarding(ZtnaForceOnlyArgs),
    /// Start ZTNA tenant onboarding
    StartOnboarding,
    /// Get ZTNA tenant onboarding status
    Status,
}

// ---------------------------------------------------------------------------
// Connector Groups
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaConnectorGroupsGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaConnectorGroupsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaConnectorGroupsCommand {
    /// List applications bound to a connector group
    Applications(ZtnaOidListArgs),
    /// List connectors belonging to a connector group (redacts token_secret/token_active)
    Connectors(ZtnaOidListArgs),
    /// Create a ZTNA connector group
    Create(ZtnaConnectorGroupCreateArgs),
    /// Delete a ZTNA connector group
    #[command(visible_alias = "rm")]
    Delete(ZtnaOidForceArgs),
    /// List available filter values for connector groups
    Filters(ZtnaFilterArgs),
    /// Fetch a ZTNA connector group by OID (redacts token_secret/token_active)
    Get(ZtnaOidArgs),
    /// List ZTNA connector groups (redacts token_secret/token_active)
    #[command(visible_alias = "ls")]
    List(ZtnaListArgs),
    /// Manage scheduled upgrades on a connector group
    ScheduledUpgrade(ZtnaGroupUpgradeGroup),
    /// List subnets bound to a connector group
    Subnets(ZtnaOidListArgs),
    /// Update a ZTNA connector group (read-modify-write unless --file is provided)
    Update(ZtnaConnectorGroupUpdateArgs),
    /// List wildcards bound to a connector group
    Wildcards(ZtnaOidListArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaConnectorGroupCreateArgs {
    /// Connector group name (required unless provided in --file)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable autoscaling (`true` or `false`)
    #[arg(
        long = "autoscale",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub is_autoscale: Option<String>,
    /// Preserve user ID (`true` or `false`)
    #[arg(
        long = "preserve-user-id",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub preserve_user_id: Option<String>,
    /// NGFW connector group flag (`true` or `false`)
    #[arg(long = "ngfw", value_name = "true|false", allow_hyphen_values = true)]
    pub is_ngfw: Option<String>,
    /// PBA project name
    #[arg(
        long = "pba-project-name",
        value_name = "name",
        allow_hyphen_values = true
    )]
    pub pba_project_name: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaConnectorGroupUpdateArgs {
    /// Connector group OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// New name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable autoscaling (`true` or `false`)
    #[arg(
        long = "autoscale",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub is_autoscale: Option<String>,
    /// Preserve user ID (`true` or `false`)
    #[arg(
        long = "preserve-user-id",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub preserve_user_id: Option<String>,
    /// NGFW connector group flag (`true` or `false`)
    #[arg(long = "ngfw", value_name = "true|false", allow_hyphen_values = true)]
    pub is_ngfw: Option<String>,
    /// PBA project name
    #[arg(
        long = "pba-project-name",
        value_name = "name",
        allow_hyphen_values = true
    )]
    pub pba_project_name: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone)]
pub struct ZtnaGroupUpgradeGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaGroupUpgradeCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaGroupUpgradeCommand {
    /// Create a scheduled upgrade for a connector group
    Create(ZtnaGroupUpgradeWriteArgs),
    /// Delete a scheduled upgrade for a connector group
    #[command(visible_alias = "rm")]
    Delete(ZtnaOidForceArgs),
    /// Get scheduled upgrade configuration for a connector group
    Get(ZtnaOidArgs),
    /// Get scheduled upgrade execution status for a connector group
    Status(ZtnaOidArgs),
    /// Update a scheduled upgrade for a connector group
    Update(ZtnaGroupUpgradeWriteArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaGroupUpgradeWriteArgs {
    /// Connector group OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// Target connector image ID (required unless supplied in --file)
    #[arg(long = "image-id", value_name = "id", allow_hyphen_values = true)]
    pub image_id: Option<String>,
    /// Scheduled download timestamp
    #[arg(
        long = "scheduled-download",
        value_name = "time",
        allow_hyphen_values = true
    )]
    pub scheduled_download: Option<String>,
    /// Scheduled upgrade timestamp
    #[arg(
        long = "scheduled-upgrade",
        value_name = "time",
        allow_hyphen_values = true
    )]
    pub scheduled_upgrade: Option<String>,
    /// Rolling upgrade flag (`true` or `false`)
    #[arg(
        long = "rolling-upgrade",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub rolling_upgrade: Option<String>,
    /// Drain timeout in seconds
    #[arg(
        long = "drain-timeout",
        value_name = "secs",
        allow_hyphen_values = true
    )]
    pub drain_timeout: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// Connectors
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaConnectorsGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaConnectorsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaConnectorsCommand {
    /// Create a ZTNA connector
    Create(ZtnaConnectorCreateArgs),
    /// Delete a ZTNA connector
    #[command(visible_alias = "rm")]
    Delete(ZtnaOidForceArgs),
    /// List available filter values for connectors
    Filters(ZtnaFilterArgs),
    /// Fetch a ZTNA connector by OID (redacts token_secret/token_active)
    Get(ZtnaOidArgs),
    /// List ZTNA connectors (redacts token_secret/token_active)
    #[command(visible_alias = "ls")]
    List(ZtnaListArgs),
    /// Manage packet captures (pcaps) on a connector
    #[command(visible_alias = "pcap")]
    Pcaps(ZtnaPcapsGroup),
    /// Inspect or set connector quiesce mode
    Quiesce(ZtnaQuiesceGroup),
    /// Manage scheduled upgrades on a connector
    ScheduledUpgrade(ZtnaConnectorUpgradeGroup),
    /// Manage tech-support diagnostic bundles on a connector
    #[command(visible_alias = "tech-support-files")]
    TechSupport(ZtnaTechSupportGroup),
    /// Update a ZTNA connector (read-modify-write unless --file is provided)
    Update(ZtnaConnectorUpdateArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaConnectorCreateArgs {
    /// Connector name (required unless supplied in --file)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Parent connector group OID (required unless supplied in --file)
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaConnectorUpdateArgs {
    /// Connector OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// New name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New parent connector group OID
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone)]
pub struct ZtnaQuiesceGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaQuiesceCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaQuiesceCommand {
    /// Get current quiesce mode for a connector
    Get(ZtnaOidArgs),
    /// Set quiesce mode for a connector (e.g. ACTIVE or QUIESCE)
    Set(ZtnaQuiesceSetArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaQuiesceSetArgs {
    /// Connector OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// Quiesce mode (e.g. ACTIVE, QUIESCE)
    #[arg(long, value_name = "mode", allow_hyphen_values = true)]
    pub mode: String,
}

#[derive(Args, Clone)]
pub struct ZtnaConnectorUpgradeGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaConnectorUpgradeCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaConnectorUpgradeCommand {
    /// Create a scheduled upgrade for a connector
    Create(ZtnaConnectorUpgradeWriteArgs),
    /// Delete a scheduled upgrade for a connector
    #[command(visible_alias = "rm")]
    Delete(ZtnaOidForceArgs),
    /// Get scheduled upgrade configuration for a connector
    Get(ZtnaOidArgs),
    /// Get scheduled upgrade execution status for a connector
    Status(ZtnaOidArgs),
    /// Update a scheduled upgrade for a connector
    Update(ZtnaConnectorUpgradeWriteArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaConnectorUpgradeWriteArgs {
    /// Connector OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// Target connector image ID (required unless supplied in --file)
    #[arg(long = "image-id", value_name = "id", allow_hyphen_values = true)]
    pub image_id: Option<String>,
    /// Scheduled download timestamp
    #[arg(
        long = "scheduled-download",
        value_name = "time",
        allow_hyphen_values = true
    )]
    pub scheduled_download: Option<String>,
    /// Scheduled upgrade timestamp
    #[arg(
        long = "scheduled-upgrade",
        value_name = "time",
        allow_hyphen_values = true
    )]
    pub scheduled_upgrade: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone)]
pub struct ZtnaPcapsGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaPcapsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaPcapsCommand {
    /// Start a packet capture on a connector
    Create(ZtnaPcapCreateArgs),
    /// Download a completed packet capture to a new file
    Download(ZtnaDiagnosticDownloadArgs),
    /// List packet captures on a connector
    #[command(visible_alias = "ls")]
    List(ZtnaOidArgs),
    /// Stop a running packet capture on a connector
    Stop(ZtnaDiagnosticIdArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaPcapCreateArgs {
    /// Connector OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// Interface to capture on (`internal`, `external`, or `tunnel`)
    #[arg(long, value_name = "iface", allow_hyphen_values = true)]
    pub interface: String,
    /// Optional host IP/FQDN filter
    #[arg(long, value_name = "host", allow_hyphen_values = true)]
    pub host: Option<String>,
    /// Optional TCP/UDP port filter (1–65535)
    #[arg(long, value_name = "port", allow_hyphen_values = true)]
    pub port: Option<String>,
    /// Optional protocol filter (`TCP`, `UDP`, `ICMP`, `ARP`)
    #[arg(long, value_name = "proto", allow_hyphen_values = true)]
    pub protocol: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaDiagnosticIdArgs {
    /// Connector OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// Diagnostic file/capture ID
    #[arg(value_name = "id")]
    pub id: String,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaDiagnosticDownloadArgs {
    /// Connector OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// Diagnostic file/capture ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Path to a new file where the downloaded bytes will be written (never overwrites)
    #[arg(long = "output-file", value_name = "path")]
    pub output_file: PathBuf,
}

#[derive(Args, Clone)]
pub struct ZtnaTechSupportGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaTechSupportCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaTechSupportCommand {
    /// Trigger generation of a tech-support bundle on a connector
    Create(ZtnaOidArgs),
    /// Download a completed tech-support bundle to a new file
    Download(ZtnaDiagnosticDownloadArgs),
    /// List tech-support bundles on a connector
    #[command(visible_alias = "ls")]
    List(ZtnaOidArgs),
    /// Stop an in-progress tech-support bundle generation
    Stop(ZtnaDiagnosticIdArgs),
}

// ---------------------------------------------------------------------------
// Connector Images
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaConnectorImagesGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaConnectorImagesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaConnectorImagesCommand {
    /// List available ZTNA connector images
    #[command(visible_alias = "ls")]
    List,
}

// ---------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaApplicationsGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaApplicationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaApplicationsCommand {
    /// Create a ZTNA application
    Create(ZtnaApplicationCreateArgs),
    /// Delete a ZTNA application
    #[command(visible_alias = "rm")]
    Delete(ZtnaOidForceArgs),
    /// List available filter values for applications
    Filters(ZtnaFilterArgs),
    /// Fetch a ZTNA application by OID
    Get(ZtnaOidArgs),
    /// List ZTNA applications
    #[command(visible_alias = "ls")]
    List(ZtnaListArgs),
    /// Update a ZTNA application (read-modify-write unless --file is provided)
    Update(ZtnaApplicationUpdateArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaApplicationCreateArgs {
    /// Application name (required unless supplied in --file)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Connector group OID (required unless supplied in --file)
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// JSON spec array (e.g. '[{"fqdn":"app.internal","tcp_port":"443"}]')
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub spec: Option<String>,
    /// Shortcut FQDN for a single-entry spec (mutually exclusive with --spec)
    #[arg(long, value_name = "fqdn", allow_hyphen_values = true)]
    pub fqdn: Option<String>,
    /// Optional TCP port/range for the shortcut --fqdn spec entry
    #[arg(long = "tcp-port", value_name = "port", allow_hyphen_values = true)]
    pub tcp_port: Option<String>,
    /// Optional UDP port/range for the shortcut --fqdn spec entry
    #[arg(long = "udp-port", value_name = "port", allow_hyphen_values = true)]
    pub udp_port: Option<String>,
    /// Optional probe type (`tcp_ping` or `icmp_ping`) for the shortcut --fqdn spec entry
    #[arg(long = "probe-type", value_name = "type", allow_hyphen_values = true)]
    pub probe_type: Option<String>,
    /// Optional probe port for the shortcut --fqdn spec entry
    #[arg(long = "probe-port", value_name = "port", allow_hyphen_values = true)]
    pub probe_port: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable application (`true` or `false`)
    #[arg(
        long = "app-enabled",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub app_enabled: Option<String>,
    /// Allow ICMP (`true` or `false`)
    #[arg(
        long = "icmp-allowed",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub icmp_allowed: Option<String>,
    /// Use DC IP (`true` or `false`)
    #[arg(
        long = "use-dc-ip",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub use_dc_ip: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaApplicationUpdateArgs {
    /// Application OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// New name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New connector group OID
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// Replacement JSON spec array
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub spec: Option<String>,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable application (`true` or `false`)
    #[arg(
        long = "app-enabled",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub app_enabled: Option<String>,
    /// Allow ICMP (`true` or `false`)
    #[arg(
        long = "icmp-allowed",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub icmp_allowed: Option<String>,
    /// Use DC IP (`true` or `false`)
    #[arg(
        long = "use-dc-ip",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub use_dc_ip: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// Subnets
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaSubnetsGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaSubnetsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaSubnetsCommand {
    /// Create a ZTNA IP subnet
    Create(ZtnaSubnetCreateArgs),
    /// Delete a ZTNA IP subnet
    #[command(visible_alias = "rm")]
    Delete(ZtnaOidForceArgs),
    /// List available filter values for subnets
    Filters(ZtnaFilterArgs),
    /// Fetch a ZTNA IP subnet by OID
    Get(ZtnaOidArgs),
    /// List ZTNA IP subnets
    #[command(visible_alias = "ls")]
    List(ZtnaListArgs),
    /// Update a ZTNA IP subnet (read-modify-write unless --file is provided)
    Update(ZtnaSubnetUpdateArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaSubnetCreateArgs {
    /// Subnet resource name (required unless supplied in --file)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Connector group OID (required unless supplied in --file)
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// IP subnet CIDR entry (repeatable or comma-separated, required unless supplied in --file)
    #[arg(long = "ip-subnet", value_name = "cidr", allow_hyphen_values = true)]
    pub ip_subnets: Vec<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable subnet (`true` or `false`)
    #[arg(
        long = "app-enabled",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub app_enabled: Option<String>,
    /// Allow ICMP (`true` or `false`)
    #[arg(
        long = "icmp-allowed",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub icmp_allowed: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaSubnetUpdateArgs {
    /// Subnet OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// New name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New connector group OID
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// Replacement IP subnet CIDR entries (repeatable or comma-separated)
    #[arg(long = "ip-subnet", value_name = "cidr", allow_hyphen_values = true)]
    pub ip_subnets: Vec<String>,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable subnet (`true` or `false`)
    #[arg(
        long = "app-enabled",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub app_enabled: Option<String>,
    /// Allow ICMP (`true` or `false`)
    #[arg(
        long = "icmp-allowed",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub icmp_allowed: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// Wildcards
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaWildcardsGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaWildcardsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaWildcardsCommand {
    /// Create a ZTNA wildcard application
    Create(ZtnaWildcardCreateArgs),
    /// Delete a ZTNA wildcard application
    #[command(visible_alias = "rm")]
    Delete(ZtnaOidForceArgs),
    /// List available filter values for wildcards
    Filters(ZtnaFilterArgs),
    /// Fetch a ZTNA wildcard application by OID
    Get(ZtnaOidArgs),
    /// List ZTNA wildcard applications
    #[command(visible_alias = "ls")]
    List(ZtnaListArgs),
    /// Update a ZTNA wildcard application (read-modify-write unless --file is provided)
    Update(ZtnaWildcardUpdateArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaWildcardCreateArgs {
    /// Wildcard name (required unless supplied in --file)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Connector group OID (required unless supplied in --file)
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// Wildcard FQDN pattern (e.g. '*.internal.example.com', required unless supplied in --file)
    #[arg(long, value_name = "fqdn", allow_hyphen_values = true)]
    pub fqdn: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable wildcard (`true` or `false`)
    #[arg(
        long = "app-enabled",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub app_enabled: Option<String>,
    /// Allow ICMP (`true` or `false`)
    #[arg(
        long = "icmp-allowed",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub icmp_allowed: Option<String>,
    /// Enable policy (`true` or `false`)
    #[arg(
        long = "enable-policy",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub enable_policy: Option<String>,
    /// Use DC IP (`true` or `false`)
    #[arg(
        long = "use-dc-ip",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub use_dc_ip: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZtnaWildcardUpdateArgs {
    /// Wildcard OID
    #[arg(value_name = "oid")]
    pub oid: String,
    /// New name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New connector group OID
    #[arg(long, value_name = "oid", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// New wildcard FQDN
    #[arg(long, value_name = "fqdn", allow_hyphen_values = true)]
    pub fqdn: Option<String>,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable wildcard (`true` or `false`)
    #[arg(
        long = "app-enabled",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub app_enabled: Option<String>,
    /// Allow ICMP (`true` or `false`)
    #[arg(
        long = "icmp-allowed",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub icmp_allowed: Option<String>,
    /// Enable policy (`true` or `false`)
    #[arg(
        long = "enable-policy",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub enable_policy: Option<String>,
    /// Use DC IP (`true` or `false`)
    #[arg(
        long = "use-dc-ip",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub use_dc_ip: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// Discovered Applications
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZtnaDiscoveredAppsGroup {
    #[command(subcommand)]
    pub command: Option<ZtnaDiscoveredAppsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZtnaDiscoveredAppsCommand {
    /// List available filter values for discovered applications
    Filters(ZtnaFilterArgs),
    /// List discovered ZTNA applications
    #[command(visible_alias = "ls")]
    List(ZtnaListArgs),
}
