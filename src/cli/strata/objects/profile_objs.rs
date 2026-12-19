//! CLI definitions for profile, HIP, tagging, and quarantine Strata objects:
//! `hip-objects`, `hip-profiles`, `http-profiles`, `syslog-profiles`,
//! `log-forwarding-profiles`, `auto-tag-actions`, `quarantined-devices`.

use super::{ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs};
use crate::cli::{StrataBackupArgs, StrataOverridesArgs};
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// hip-objects
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct HipObjectsGroup {
    #[command(subcommand)]
    pub command: Option<HipObjectsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum HipObjectsCommand {
    /// List HIP objects
    List(ScopedListArgs),
    /// Get a HIP object by name or UUID
    Get(ScopedGetArgs),
    /// Create a HIP object
    Create(HipObjectCreateArgs),
    /// Update a HIP object (read-modify-write)
    Update(HipObjectUpdateArgs),
    /// Delete a HIP object
    Delete(ScopedDeleteArgs),
    /// Export HIP objects to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load HIP objects from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct HipObjectCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// HIP object name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Host info criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub host_info: Option<String>,
    /// Network info criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub network_info: Option<String>,
    /// Patch management criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub patch_management: Option<String>,
    /// Disk encryption criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub disk_encryption: Option<String>,
    /// Mobile device criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub mobile_device: Option<String>,
    /// Certificate criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub certificate: Option<String>,
    /// Custom checks criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub custom_checks: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct HipObjectUpdateArgs {
    /// HIP object name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename HIP object
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Host info criteria (`k=v,...` or inline JSON object)
    #[arg(long, value_name = "spec")]
    pub host_info: Option<String>,
    /// Network info criteria
    #[arg(long, value_name = "spec")]
    pub network_info: Option<String>,
    /// Patch management criteria
    #[arg(long, value_name = "spec")]
    pub patch_management: Option<String>,
    /// Disk encryption criteria
    #[arg(long, value_name = "spec")]
    pub disk_encryption: Option<String>,
    /// Mobile device criteria
    #[arg(long, value_name = "spec")]
    pub mobile_device: Option<String>,
    /// Certificate criteria
    #[arg(long, value_name = "spec")]
    pub certificate: Option<String>,
    /// Custom checks criteria
    #[arg(long, value_name = "spec")]
    pub custom_checks: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// hip-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct HipProfilesGroup {
    #[command(subcommand)]
    pub command: Option<HipProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum HipProfilesCommand {
    /// List HIP profiles
    List(ScopedListArgs),
    /// Get a HIP profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a HIP profile
    Create(HipProfileCreateArgs),
    /// Update a HIP profile (read-modify-write)
    Update(HipProfileUpdateArgs),
    /// Delete a HIP profile
    Delete(ScopedDeleteArgs),
    /// Export HIP profiles to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load HIP profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct HipProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// HIP profile name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// HIP match expression (e.g. '"corp-managed" and "disk-encrypted"')
    #[arg(long = "match", value_name = "expr", allow_hyphen_values = true)]
    pub match_expr: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct HipProfileUpdateArgs {
    /// HIP profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename HIP profile
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// HIP match expression
    #[arg(long = "match", value_name = "expr", allow_hyphen_values = true)]
    pub match_expr: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// http-profiles (HTTP server profiles, with secret server password channels)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct HttpProfilesGroup {
    #[command(subcommand)]
    pub command: Option<HttpProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum HttpProfilesCommand {
    /// List HTTP server profiles
    List(ScopedListArgs),
    /// Get an HTTP server profile by name or UUID
    Get(ScopedGetArgs),
    /// Create an HTTP server profile
    Create(HttpProfileCreateArgs),
    /// Update an HTTP server profile (read-modify-write)
    Update(HttpProfileUpdateArgs),
    /// Delete an HTTP server profile
    Delete(ScopedDeleteArgs),
    /// Export HTTP server profiles to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load HTTP server profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct HttpProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// HTTP server specification (`name=s1,address=10.1.5.10,protocol=HTTPS,port=443,http_method=POST,...` or inline JSON, repeatable)
    #[arg(long = "server", value_name = "spec")]
    pub servers: Vec<String>,
    /// Server password applied to configured server(s) (warns on stderr; prefer --server-password-stdin or --server-password-file)
    #[arg(long, value_name = "secret", allow_hyphen_values = true)]
    pub server_password: Option<String>,
    /// Read server password from piped stdin
    #[arg(long)]
    pub server_password_stdin: bool,
    /// Read server password from a file
    #[arg(long, value_name = "path")]
    pub server_password_file: Option<String>,
    /// Register tags on HTTP events (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub tag_registration: Option<String>,
    /// Payload format specification (`log_type=traffic,name=fmt1,url_format=/ingest,payload=...` or inline JSON, repeatable)
    #[arg(long = "format-spec", value_name = "spec")]
    pub format_specs: Vec<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct HttpProfileUpdateArgs {
    /// HTTP profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename profile
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Replace HTTP servers (repeatable `k=v,...` or JSON)
    #[arg(long = "server", value_name = "spec")]
    pub servers: Vec<String>,
    /// Add HTTP server(s) (repeatable `k=v,...` or JSON)
    #[arg(long = "add-server", value_name = "spec")]
    pub add_servers: Vec<String>,
    /// Remove HTTP server(s) by server name (repeatable or comma-separated)
    #[arg(long = "remove-server", value_name = "name")]
    pub remove_servers: Vec<String>,
    /// Server password applied to newly added/replaced server(s)
    #[arg(long, value_name = "secret", allow_hyphen_values = true)]
    pub server_password: Option<String>,
    /// Read server password from piped stdin
    #[arg(long)]
    pub server_password_stdin: bool,
    /// Read server password from a file
    #[arg(long, value_name = "path")]
    pub server_password_file: Option<String>,
    /// Register tags on HTTP events (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub tag_registration: Option<String>,
    /// Payload format specification (`log_type=...,...`, repeatable)
    #[arg(long = "format-spec", value_name = "spec")]
    pub format_specs: Vec<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// syslog-profiles (Syslog server profiles)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SyslogProfilesGroup {
    #[command(subcommand)]
    pub command: Option<SyslogProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SyslogProfilesCommand {
    /// List syslog server profiles
    List(ScopedListArgs),
    /// Get a syslog server profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a syslog server profile
    Create(SyslogProfileCreateArgs),
    /// Update a syslog server profile (read-modify-write)
    Update(SyslogProfileUpdateArgs),
    /// Delete a syslog server profile
    Delete(ScopedDeleteArgs),
    /// Export syslog server profiles to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load syslog server profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct SyslogFormatArgs {
    #[arg(long, value_name = "fmt")]
    pub format_traffic: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_threat: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_url: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_wildfire: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_data: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_system: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_config: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_auth: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_decryption: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_globalprotect: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_hip_match: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_userid: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_tunnel: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_correlation: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_gtp: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_iptag: Option<String>,
    #[arg(long, value_name = "fmt")]
    pub format_sctp: Option<String>,
    #[arg(long, value_name = "char")]
    pub escape_character: Option<String>,
    #[arg(long, value_name = "chars")]
    pub escaped_characters: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct SyslogProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Syslog server specification (`name=s1,server=10.1.5.10,transport=TCP,port=514,format=BSD,facility=LOG_USER` or JSON, repeatable)
    #[arg(long = "server", value_name = "spec")]
    pub servers: Vec<String>,
    #[command(flatten)]
    pub formats: SyslogFormatArgs,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct SyslogProfileUpdateArgs {
    /// Syslog profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename profile
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Replace syslog servers (repeatable `k=v,...` or JSON)
    #[arg(long = "server", value_name = "spec")]
    pub servers: Vec<String>,
    /// Add syslog server(s)
    #[arg(long = "add-server", value_name = "spec")]
    pub add_servers: Vec<String>,
    /// Remove syslog server(s) by server name
    #[arg(long = "remove-server", value_name = "name")]
    pub remove_servers: Vec<String>,
    #[command(flatten)]
    pub formats: SyslogFormatArgs,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// log-forwarding-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct LogForwardingProfilesGroup {
    #[command(subcommand)]
    pub command: Option<LogForwardingProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum LogForwardingProfilesCommand {
    /// List log forwarding profiles
    List(ScopedListArgs),
    /// Get a log forwarding profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a log forwarding profile
    Create(LogForwardingCreateArgs),
    /// Update a log forwarding profile (read-modify-write)
    Update(LogForwardingUpdateArgs),
    /// Delete a log forwarding profile
    Delete(ScopedDeleteArgs),
    /// Export log forwarding profiles to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load log forwarding profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct LogForwardingCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Enable enhanced application logging (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub enhanced_application_logging: Option<String>,
    /// Match-list rule specification (`name=m1,log_type=traffic,filter="All Logs",send_syslog=["siem"],send_to_panorama=true` or JSON, repeatable)
    #[arg(long = "match-list", value_name = "spec")]
    pub match_lists: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct LogForwardingUpdateArgs {
    /// Log forwarding profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename profile
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Enable enhanced application logging (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub enhanced_application_logging: Option<String>,
    /// Replace match-list items (repeatable `k=v,...` or JSON)
    #[arg(long = "match-list", value_name = "spec")]
    pub match_lists: Vec<String>,
    /// Add match-list item(s)
    #[arg(long = "add-match-list", value_name = "spec")]
    pub add_match_lists: Vec<String>,
    /// Remove match-list item(s) by name
    #[arg(long = "remove-match-list", value_name = "name")]
    pub remove_match_lists: Vec<String>,
    /// Clear all match-list items
    #[arg(long)]
    pub clear_match_lists: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// auto-tag-actions
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AutoTagActionsGroup {
    #[command(subcommand)]
    pub command: Option<AutoTagActionsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AutoTagActionsCommand {
    /// List auto-tag actions
    List(ScopedListArgs),
    /// Get an auto-tag action by name or UUID
    Get(ScopedGetArgs),
    /// Create an auto-tag action
    Create(AutoTagActionCreateArgs),
    /// Update an auto-tag action (read-modify-write)
    Update(AutoTagActionUpdateArgs),
    /// Delete an auto-tag action
    Delete(ScopedDeleteArgs),
    /// Export auto-tag actions to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load auto-tag actions from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AutoTagActionCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Action name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Log type (e.g. traffic, threat, wildfire, url, data, globalprotect, auth, system)
    #[arg(long, value_name = "log-type")]
    pub log_type: Option<String>,
    /// Log match filter expression
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Quarantine matching host (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub quarantine: Option<String>,
    /// Send to Panorama (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub send_to_panorama: Option<String>,
    /// Tagging action spec (`name=a1,action=add-tag,target=source-address,tags=["compromised"],timeout=3600` or inline JSON, repeatable)
    #[arg(long = "action", value_name = "spec")]
    pub actions: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AutoTagActionUpdateArgs {
    /// Auto-tag action name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename auto-tag action
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Log type
    #[arg(long, value_name = "log-type")]
    pub log_type: Option<String>,
    /// Log match filter expression
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Quarantine matching host (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub quarantine: Option<String>,
    /// Send to Panorama (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub send_to_panorama: Option<String>,
    /// Replace tagging actions (repeatable `k=v,...` or JSON)
    #[arg(long = "action", value_name = "spec")]
    pub actions: Vec<String>,
    /// Add tagging action(s)
    #[arg(long = "add-action", value_name = "spec")]
    pub add_actions: Vec<String>,
    /// Remove tagging action(s) by name
    #[arg(long = "remove-action", value_name = "name")]
    pub remove_actions: Vec<String>,
    /// Clear all tagging actions
    #[arg(long)]
    pub clear_actions: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// quarantined-devices (unscoped, query-addressed by `host_id`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct QuarantinedDevicesGroup {
    #[command(subcommand)]
    pub command: Option<QuarantinedDevicesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum QuarantinedDevicesCommand {
    /// List quarantined devices (optional `--host-id` and `--serial-number` filters)
    List(QuarantinedListArgs),
    /// Quarantine a device by `--host-id`
    Create(QuarantinedCreateArgs),
    /// Remove a device from quarantine by `<host-id>`
    Delete(QuarantinedDeleteArgs),
    /// Export quarantined devices to YAML or JSON
    Backup(StrataBackupArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct QuarantinedListArgs {
    /// Filter by host ID
    #[arg(long, value_name = "host-id")]
    pub host_id: Option<String>,
    /// Filter by serial number
    #[arg(long, value_name = "serial")]
    pub serial_number: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct QuarantinedCreateArgs {
    /// Host ID to quarantine
    #[arg(long, value_name = "host-id")]
    pub host_id: String,
    /// Optional device serial number
    #[arg(long, value_name = "serial")]
    pub serial_number: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct QuarantinedDeleteArgs {
    /// Host ID to remove from quarantine
    #[arg(value_name = "host-id")]
    pub host_id: String,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}
