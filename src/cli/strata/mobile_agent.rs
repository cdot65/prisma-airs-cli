//! CLI definitions for `airs strata mobile-agent` (all 13 Prisma Access Mobile Agent /
//! GlobalProtect services, `docs/STRATA_CLI_DESIGN.md` §6).

use crate::cli::{
    StrataBackupArgs, StrataLoadArgs, StrataOverridesArgs, UnscopedDeleteArgs, UnscopedGetArgs,
    UnscopedListArgs,
};
use clap::{Args, Subcommand};

const MOBILE_AGENT_EXAMPLES: &str = "Examples:
  $ airs strata mobile-agent agent-versions list --output table
  $ airs strata mobile-agent auth-settings create --name corp-sso --authentication-profile okta-auth --os Any
  $ airs strata mobile-agent auth-settings move corp-sso --destination before --destination-rule fallback-auth
  $ airs strata mobile-agent global-settings update --agent-version 6.2.5
  $ airs strata mobile-agent locations update --add-location americas:us-east-1 --dry-run --output json
  $ airs strata mobile-agent enablement get --output json
  $ airs strata mobile-agent tunnel-profiles create --name corp-tunnel --os Windows,Mac --access-route 10.0.0.0/8";

#[derive(Args, Clone)]
#[command(after_help = MOBILE_AGENT_EXAMPLES)]
pub struct MobileAgentGroup {
    #[command(subcommand)]
    pub command: Option<MobileAgentCommand>,
}

#[derive(Subcommand, Clone)]
pub enum MobileAgentCommand {
    /// Manage GlobalProtect Agent Profiles (`folder="Mobile Users"`, name-addressed)
    #[command(visible_alias = "agent-profile")]
    AgentProfiles(AgentProfilesGroup),
    /// Inspect available GlobalProtect Agent Versions (read-only)
    #[command(visible_alias = "agent-version")]
    AgentVersions(AgentVersionsGroup),
    /// Manage GlobalProtect Authentication Settings (`folder="Mobile Users"`, name-addressed, supports `move`)
    #[command(visible_aliases = ["authentication-settings", "auth-setting", "authentication-setting"])]
    AuthSettings(AuthSettingsGroup),
    /// Show or turn on GlobalProtect Mobile Users for the tenant (SASE host; enabling cannot be undone)
    #[command(visible_alias = "mobile-users-enable")]
    Enablement(MobileUsersEnablementGroup),
    /// Manage GlobalProtect Forwarding Profiles (`folder="Mobile Users"`)
    #[command(visible_alias = "forwarding-profile")]
    ForwardingProfiles(ForwardingProfilesGroup),
    /// Manage Forwarding Profile Destinations (`folder="Mobile Users"`)
    #[command(visible_aliases = ["forwarding-profile-destinations", "forwarding-destination"])]
    ForwardingDestinations(ForwardingDestinationsGroup),
    /// Manage Forwarding Profile Regional and Custom Proxies (`folder="Mobile Users"`)
    #[command(visible_aliases = ["forwarding-profile-regional-and-custom-proxies", "forwarding-proxy"])]
    ForwardingProxies(ForwardingProxiesGroup),
    /// Manage Forwarding Profile Source Applications (`folder="Mobile Users"`)
    #[command(visible_aliases = ["forwarding-profile-source-applications", "forwarding-source-app"])]
    ForwardingSourceApps(ForwardingSourceAppsGroup),
    /// Manage Forwarding Profile User Locations (`folder="Mobile Users"`)
    #[command(visible_aliases = ["forwarding-profile-user-locations", "forwarding-user-location"])]
    ForwardingUserLocations(ForwardingUserLocationsGroup),
    /// Manage singleton GlobalProtect Global Settings (`get`, `update`)
    #[command(visible_alias = "global-setting")]
    GlobalSettings(GlobalSettingsGroup),
    /// Manage GlobalProtect Infrastructure Settings (`folder="Mobile Users"`, name-addressed)
    #[command(visible_alias = "infrastructure-setting")]
    InfrastructureSettings(InfrastructureSettingsGroup),
    /// Manage the selected Mobile Users Prisma Access locations (`folder="Mobile Users"`, SASE host)
    #[command(visible_aliases = ["mobile-users-locations", "location"])]
    Locations(MobileUsersLocationsGroup),
    /// Manage GlobalProtect Tunnel Profiles (`folder="Mobile Users"`, name-addressed)
    #[command(visible_alias = "tunnel-profile")]
    TunnelProfiles(TunnelProfilesGroup),
}

// ---------------------------------------------------------------------------
// 1. agent-profiles (folder="Mobile Users", name-addressed)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AgentProfilesGroup {
    #[command(subcommand)]
    pub command: Option<AgentProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AgentProfilesCommand {
    /// List GlobalProtect agent profiles
    List(UnscopedListArgs),
    /// Get a GlobalProtect agent profile by name
    Get(MobileNameGetArgs),
    /// Create a GlobalProtect agent profile
    Create(Box<AgentProfileCreateArgs>),
    /// Update a GlobalProtect agent profile by name (read-modify-write)
    Update(Box<AgentProfileUpdateArgs>),
    /// Delete a GlobalProtect agent profile by name
    Delete(MobileNameDeleteArgs),
    /// Export GlobalProtect agent profiles as YAML or JSON
    Backup(StrataBackupArgs),
    /// Load GlobalProtect agent profiles from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct MobileNameGetArgs {
    /// Resource name
    #[arg(value_name = "name")]
    pub name: String,
}

#[derive(Args, Clone, Debug)]
pub struct MobileNameDeleteArgs {
    /// Resource name
    #[arg(value_name = "name")]
    pub name: String,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct AgentProfileCreateArgs {
    /// Agent profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Target operating systems: Android, Chrome, IoT, Linux, Mac, Windows, WindowsUWP, iOS (repeatable or comma-separated)
    #[arg(long, value_name = "os")]
    pub os: Vec<String>,
    /// Source users or groups (repeatable or comma-separated)
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    /// Save user credentials setting: 0, 1, 2, or 3
    #[arg(long, value_name = "0|1|2|3")]
    pub save_user_credentials: Option<String>,
    /// Third-party VPN clients (repeatable or comma-separated)
    #[arg(long, value_name = "client")]
    pub third_party_vpn_client: Vec<String>,
    /// Agent UI config (`agent_user_override_timeout=...,max_agent_user_overrides=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub agent_ui: Option<String>,
    /// Agent UI passcode on argv (emits warning; prefer `--passcode-stdin` or `--passcode-file`)
    #[arg(long, value_name = "secret")]
    pub passcode: Option<String>,
    /// Read agent UI passcode from piped stdin
    #[arg(long)]
    pub passcode_stdin: bool,
    /// Read agent UI passcode from a file
    #[arg(long, value_name = "path")]
    pub passcode_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for agent UI passcode
    #[arg(long)]
    pub passcode_prompt: bool,
    /// Agent UI uninstall password on argv (emits warning; prefer `--uninstall-password-stdin` or `--uninstall-password-file`)
    #[arg(long, value_name = "secret")]
    pub uninstall_password: Option<String>,
    /// Read agent UI uninstall password from piped stdin
    #[arg(long)]
    pub uninstall_password_stdin: bool,
    /// Read agent UI uninstall password from a file
    #[arg(long, value_name = "path")]
    pub uninstall_password_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for agent UI uninstall password
    #[arg(long)]
    pub uninstall_password_prompt: bool,
    /// Authentication override settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub authentication_override: Option<String>,
    /// Certificate criteria settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub certificate: Option<String>,
    /// Client certificate settings (`local=...` or `scep=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub client_certificate: Option<String>,
    /// Custom checks settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub custom_checks: Option<String>,
    /// Gateways settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub gateways: Option<String>,
    /// GlobalProtect App configuration (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub gp_app_config: Option<String>,
    /// HIP collection settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub hip_collection: Option<String>,
    /// Internal host detection IPv4 (`hostname=...,ip_address=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub internal_host_detection: Option<String>,
    /// Internal host detection IPv6 (`hostname=...,ip_address=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub internal_host_detection_v6: Option<String>,
    /// Machine account exists with serial number: yes or no
    #[arg(long, value_name = "yes|no")]
    pub machine_account_exists_with_serialno: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AgentProfileUpdateArgs {
    /// Agent profile name
    #[arg(value_name = "name")]
    pub name: String,
    #[arg(long, value_name = "os")]
    pub os: Vec<String>,
    #[arg(long, value_name = "os")]
    pub add_os: Vec<String>,
    #[arg(long, value_name = "os")]
    pub remove_os: Vec<String>,
    #[arg(long)]
    pub clear_os: bool,
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub add_source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub remove_source_user: Vec<String>,
    #[arg(long)]
    pub clear_source_users: bool,
    #[arg(long, value_name = "0|1|2|3")]
    pub save_user_credentials: Option<String>,
    #[arg(long, value_name = "client")]
    pub third_party_vpn_client: Vec<String>,
    #[arg(long, value_name = "client")]
    pub add_third_party_vpn_client: Vec<String>,
    #[arg(long, value_name = "client")]
    pub remove_third_party_vpn_client: Vec<String>,
    #[arg(long)]
    pub clear_third_party_vpn_clients: bool,
    #[arg(long, value_name = "spec")]
    pub agent_ui: Option<String>,
    #[arg(long)]
    pub clear_agent_ui: bool,
    #[arg(long, value_name = "secret")]
    pub passcode: Option<String>,
    #[arg(long)]
    pub passcode_stdin: bool,
    #[arg(long, value_name = "path")]
    pub passcode_file: Option<String>,
    #[arg(long)]
    pub passcode_prompt: bool,
    #[arg(long, value_name = "secret")]
    pub uninstall_password: Option<String>,
    #[arg(long)]
    pub uninstall_password_stdin: bool,
    #[arg(long, value_name = "path")]
    pub uninstall_password_file: Option<String>,
    #[arg(long)]
    pub uninstall_password_prompt: bool,
    #[arg(long, value_name = "spec")]
    pub authentication_override: Option<String>,
    #[arg(long)]
    pub clear_authentication_override: bool,
    #[arg(long, value_name = "spec")]
    pub certificate: Option<String>,
    #[arg(long)]
    pub clear_certificate: bool,
    #[arg(long, value_name = "spec")]
    pub client_certificate: Option<String>,
    #[arg(long)]
    pub clear_client_certificate: bool,
    #[arg(long, value_name = "spec")]
    pub custom_checks: Option<String>,
    #[arg(long)]
    pub clear_custom_checks: bool,
    #[arg(long, value_name = "spec")]
    pub gateways: Option<String>,
    #[arg(long)]
    pub clear_gateways: bool,
    #[arg(long, value_name = "spec")]
    pub gp_app_config: Option<String>,
    #[arg(long)]
    pub clear_gp_app_config: bool,
    #[arg(long, value_name = "spec")]
    pub hip_collection: Option<String>,
    #[arg(long)]
    pub clear_hip_collection: bool,
    #[arg(long, value_name = "spec")]
    pub internal_host_detection: Option<String>,
    #[arg(long)]
    pub clear_internal_host_detection: bool,
    #[arg(long, value_name = "spec")]
    pub internal_host_detection_v6: Option<String>,
    #[arg(long)]
    pub clear_internal_host_detection_v6: bool,
    #[arg(long, value_name = "yes|no")]
    pub machine_account_exists_with_serialno: Option<String>,
    #[arg(long)]
    pub clear_machine_account_exists_with_serialno: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 2. agent-versions (read-only)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AgentVersionsGroup {
    #[command(subcommand)]
    pub command: Option<AgentVersionsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AgentVersionsCommand {
    /// List available GlobalProtect agent versions
    List,
    /// Check / fetch a specific GlobalProtect agent version string (case-insensitive)
    Get(AgentVersionGetArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AgentVersionGetArgs {
    /// Agent version string (e.g. `6.2.5`)
    #[arg(value_name = "agent-version")]
    pub agent_version: String,
}

// ---------------------------------------------------------------------------
// 3. auth-settings (`authentication-settings`, supports `move`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AuthSettingsGroup {
    #[command(subcommand)]
    pub command: Option<AuthSettingsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AuthSettingsCommand {
    /// List GlobalProtect authentication settings
    List(UnscopedListArgs),
    /// Get authentication settings by name
    Get(MobileNameGetArgs),
    /// Create GlobalProtect authentication settings
    Create(Box<AuthSettingsCreateArgs>),
    /// Update GlobalProtect authentication settings by name (read-modify-write)
    Update(Box<AuthSettingsUpdateArgs>),
    /// Reorder authentication settings (`top`, `bottom`, `before`, `after`)
    Move(AuthSettingsMoveArgs),
    /// Delete GlobalProtect authentication settings by name
    Delete(MobileNameDeleteArgs),
    /// Export authentication settings as YAML or JSON
    Backup(StrataBackupArgs),
    /// Load authentication settings from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AuthSettingsCreateArgs {
    /// Authentication settings name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Authentication profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "profile")]
    pub authentication_profile: Option<String>,
    /// Operating system: Any, Android, Browser, Chrome, IoT, Linux, Mac, Satellite, Windows, WindowsUWP, iOS
    #[arg(long, value_name = "os")]
    pub os: Option<String>,
    /// Require user credentials or client cert: true or false
    #[arg(long, value_name = "true|false")]
    pub user_credential_or_client_cert_required: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AuthSettingsUpdateArgs {
    /// Authentication settings name (the API addresses authentication settings by name, so they cannot be renamed)
    #[arg(value_name = "name")]
    pub name: String,
    #[arg(long, value_name = "profile")]
    pub authentication_profile: Option<String>,
    #[arg(long, value_name = "os")]
    pub os: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub user_credential_or_client_cert_required: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AuthSettingsMoveArgs {
    /// Authentication settings name to reorder
    #[arg(value_name = "name")]
    pub name: String,
    /// Target placement: top, bottom, before, or after
    #[arg(long, alias = "where", value_name = "top|bottom|before|after")]
    pub destination: String,
    /// Anchor authentication settings name (required for `--destination before|after`)
    #[arg(long, alias = "anchor", value_name = "name")]
    pub destination_rule: Option<String>,
}

// ---------------------------------------------------------------------------
// 4. forwarding-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ForwardingProfilesGroup {
    #[command(subcommand)]
    pub command: Option<ForwardingProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ForwardingProfilesCommand {
    List(UnscopedListArgs),
    Get(UnscopedGetArgs),
    Create(Box<ForwardingProfileCreateArgs>),
    Update(Box<ForwardingProfileUpdateArgs>),
    Delete(UnscopedDeleteArgs),
    Backup(StrataBackupArgs),
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingProfileCreateArgs {
    /// Forwarding profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Definition method: rules or pac-file
    #[arg(long, value_name = "rules|pac-file")]
    pub definition_method: Option<String>,
    /// Forwarding profile type: global-protect-proxy, pac-file, or ztna-agent
    #[arg(long = "type", value_name = "type")]
    pub profile_type: Option<String>,
    /// Forwarding rule spec (`name=...,connectivity=...,destinations=...,user_locations=...,enabled=true` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub forwarding_rule: Vec<String>,
    /// Block rule config (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub block_rule: Option<String>,
    /// Enable PAC upload: true or false
    #[arg(long, value_name = "true|false")]
    pub pac_upload: Option<String>,
    /// Full `type` config object override (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub type_config: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingProfileUpdateArgs {
    /// Forwarding profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "rules|pac-file")]
    pub definition_method: Option<String>,
    #[arg(long = "type", value_name = "type")]
    pub profile_type: Option<String>,
    #[arg(long, value_name = "spec")]
    pub forwarding_rule: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_forwarding_rule: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_forwarding_rule: Vec<String>,
    #[arg(long)]
    pub clear_forwarding_rules: bool,
    #[arg(long, value_name = "spec")]
    pub block_rule: Option<String>,
    #[arg(long)]
    pub clear_block_rule: bool,
    #[arg(long, value_name = "true|false")]
    pub pac_upload: Option<String>,
    #[arg(long, value_name = "spec")]
    pub type_config: Option<String>,
    #[arg(long)]
    pub clear_type: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 5. forwarding-destinations
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ForwardingDestinationsGroup {
    #[command(subcommand)]
    pub command: Option<ForwardingDestinationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ForwardingDestinationsCommand {
    List(UnscopedListArgs),
    Get(UnscopedGetArgs),
    Create(Box<ForwardingDestCreateArgs>),
    Update(Box<ForwardingDestUpdateArgs>),
    Delete(UnscopedDeleteArgs),
    Backup(StrataBackupArgs),
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingDestCreateArgs {
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// FQDN entry spec (`name=app.example.com[,port=443]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub fqdn: Vec<String>,
    /// IP entry spec (`name=10.1.0.0/16[,port=443]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub ip_address: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingDestUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "spec")]
    pub fqdn: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_fqdn: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_fqdn: Vec<String>,
    #[arg(long)]
    pub clear_fqdns: bool,
    #[arg(long, value_name = "spec")]
    pub ip_address: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_ip_address: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_ip_address: Vec<String>,
    #[arg(long)]
    pub clear_ip_addresses: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 6. forwarding-proxies
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ForwardingProxiesGroup {
    #[command(subcommand)]
    pub command: Option<ForwardingProxiesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ForwardingProxiesCommand {
    List(UnscopedListArgs),
    Get(UnscopedGetArgs),
    Create(Box<ForwardingProxyCreateArgs>),
    Update(Box<ForwardingProxyUpdateArgs>),
    Delete(UnscopedDeleteArgs),
    Backup(StrataBackupArgs),
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingProxyCreateArgs {
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Proxy type: gp-and-pac or ztna-agent
    #[arg(long = "type", value_name = "gp-and-pac|ztna-agent")]
    pub proxy_type: Option<String>,
    /// Fallback option: fail-open or fail-safe
    #[arg(long, value_name = "fail-open|fail-safe")]
    pub fallback_option: Option<String>,
    /// Location preference: best-available-pa-location or specific-pa-location
    #[arg(long, value_name = "pref")]
    pub location_preference: Option<String>,
    /// Connectivity preference spec (`name=tunnel|proxy|adns|masque,enabled=true|false` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub connectivity_preference: Vec<String>,
    /// Prisma Access locations spec (`name=...,locations=["us-east"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub prisma_access_location: Vec<String>,
    /// Primary proxy server spec (`fqdn=...,location=...,port=8080` or JSON)
    #[arg(long, value_name = "spec")]
    pub proxy_1: Option<String>,
    /// Secondary proxy server spec (`fqdn=...,location=...,port=8080` or JSON)
    #[arg(long, value_name = "spec")]
    pub proxy_2: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingProxyUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long = "type", value_name = "gp-and-pac|ztna-agent")]
    pub proxy_type: Option<String>,
    #[arg(long, value_name = "fail-open|fail-safe")]
    pub fallback_option: Option<String>,
    #[arg(long, value_name = "pref")]
    pub location_preference: Option<String>,
    #[arg(long, value_name = "spec")]
    pub connectivity_preference: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_connectivity_preference: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_connectivity_preference: Vec<String>,
    #[arg(long)]
    pub clear_connectivity_preferences: bool,
    #[arg(long, value_name = "spec")]
    pub prisma_access_location: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_prisma_access_location: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_prisma_access_location: Vec<String>,
    #[arg(long)]
    pub clear_prisma_access_locations: bool,
    #[arg(long, value_name = "spec")]
    pub proxy_1: Option<String>,
    #[arg(long)]
    pub clear_proxy_1: bool,
    #[arg(long, value_name = "spec")]
    pub proxy_2: Option<String>,
    #[arg(long)]
    pub clear_proxy_2: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 7. forwarding-source-apps
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ForwardingSourceAppsGroup {
    #[command(subcommand)]
    pub command: Option<ForwardingSourceAppsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ForwardingSourceAppsCommand {
    List(UnscopedListArgs),
    Get(UnscopedGetArgs),
    Create(Box<ForwardingSourceAppsCreateArgs>),
    Update(Box<ForwardingSourceAppsUpdateArgs>),
    Delete(UnscopedDeleteArgs),
    Backup(StrataBackupArgs),
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingSourceAppsCreateArgs {
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Application names (repeatable or comma-separated, required unless supplied via `--file`)
    #[arg(long, value_name = "app")]
    pub application: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingSourceAppsUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "app")]
    pub application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub add_application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub remove_application: Vec<String>,
    #[arg(long)]
    pub clear_applications: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 8. forwarding-user-locations
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ForwardingUserLocationsGroup {
    #[command(subcommand)]
    pub command: Option<ForwardingUserLocationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ForwardingUserLocationsCommand {
    List(UnscopedListArgs),
    Get(UnscopedGetArgs),
    Create(Box<ForwardingUserLocCreateArgs>),
    Update(Box<ForwardingUserLocUpdateArgs>),
    Delete(UnscopedDeleteArgs),
    Backup(StrataBackupArgs),
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingUserLocCreateArgs {
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Internal host detection spec (`fqdn=...,ip_address=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub internal_host_detection: Option<String>,
    /// User IP addresses or CIDRs (repeatable or comma-separated)
    #[arg(long, value_name = "ip")]
    pub ip_address: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ForwardingUserLocUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "spec")]
    pub internal_host_detection: Option<String>,
    #[arg(long)]
    pub clear_internal_host_detection: bool,
    #[arg(long, value_name = "ip")]
    pub ip_address: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub add_ip_address: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_ip_address: Vec<String>,
    #[arg(long)]
    pub clear_ip_addresses: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 9. global-settings (singleton)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct GlobalSettingsGroup {
    #[command(subcommand)]
    pub command: Option<GlobalSettingsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum GlobalSettingsCommand {
    /// Get singleton GlobalProtect global settings
    Get,
    /// Update singleton GlobalProtect global settings (read-modify-write)
    Update(Box<GlobalSettingsUpdateArgs>),
}

#[derive(Args, Clone, Debug)]
pub struct GlobalSettingsUpdateArgs {
    /// Target GlobalProtect agent version (e.g. `6.2.5`)
    #[arg(long, value_name = "ver")]
    pub agent_version: Option<String>,
    /// Clear `agent_version`
    #[arg(long)]
    pub clear_agent_version: bool,
    /// Replace manual gateway regions (`name=us-west,locations=["us-west-1"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub manual_gateway_region: Vec<String>,
    /// Add or replace a manual gateway region by `name`
    #[arg(long, value_name = "spec")]
    pub add_manual_gateway_region: Vec<String>,
    /// Remove manual gateway regions by name
    #[arg(long, value_name = "name")]
    pub remove_manual_gateway_region: Vec<String>,
    /// Clear `manual_gateway`
    #[arg(long)]
    pub clear_manual_gateway: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 10. infrastructure-settings (folder="Mobile Users", name-addressed)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct InfrastructureSettingsGroup {
    #[command(subcommand)]
    pub command: Option<InfrastructureSettingsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum InfrastructureSettingsCommand {
    /// List infrastructure settings matching `--name`
    List(InfraListArgs),
    /// Get infrastructure settings by name
    Get(MobileNameGetArgs),
    /// Create infrastructure settings
    Create(Box<InfraCreateArgs>),
    /// Update infrastructure settings by name (read-modify-write)
    Update(Box<InfraUpdateArgs>),
    /// Delete infrastructure settings by name
    Delete(MobileNameDeleteArgs),
    /// Export infrastructure settings matching `--name` as YAML or JSON
    Backup(InfraBackupArgs),
    /// Load infrastructure settings from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct InfraListArgs {
    /// Infrastructure settings name to query (required by SCM API)
    #[arg(long, value_name = "name")]
    pub name: String,
}

#[derive(Args, Clone, Debug)]
pub struct InfraBackupArgs {
    /// Infrastructure settings name to export (required by SCM API)
    #[arg(long, value_name = "name")]
    pub name: String,
    #[command(flatten)]
    pub backup: StrataBackupArgs,
}

#[derive(Args, Clone, Debug)]
pub struct InfraCreateArgs {
    /// Infrastructure settings name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Default GlobalProtect portal domain hostname (`portal_hostname.default_domain.hostname`)
    #[arg(long, value_name = "host")]
    pub portal_default_domain: Option<String>,
    /// Custom GlobalProtect portal domain (`hostname=...,cname=...,ssl_tls_service_profile=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub portal_custom_domain: Option<String>,
    /// IP pool spec (`name=pool1,ip_pool=["10.200.0.0/16"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub ip_pool: Vec<String>,
    /// Static IP pool spec (`name=...,ip_pool=[...],pool_type=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub static_ip_pool: Vec<String>,
    /// DNS server entry spec (`name=default,primary_public_dns.dns_server=8.8.8.8` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub dns_server: Vec<String>,
    /// Enable WINS: yes or no
    #[arg(long, value_name = "yes|no")]
    pub enable_wins: Option<String>,
    /// WINS server entry spec (`name=w1,primary=10.0.0.10,secondary=10.0.0.11` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub wins_server: Vec<String>,
    /// Enable IPv6: true or false
    #[arg(long, value_name = "true|false")]
    pub ipv6: Option<String>,
    /// UDP DNS query retry attempts
    #[arg(long, value_name = "n")]
    pub udp_attempts: Option<String>,
    /// UDP DNS query retry interval in seconds
    #[arg(long, value_name = "secs")]
    pub udp_interval: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct InfraUpdateArgs {
    /// Infrastructure settings name
    #[arg(value_name = "name")]
    pub name: String,
    #[arg(long, value_name = "host")]
    pub portal_default_domain: Option<String>,
    #[arg(long, value_name = "spec")]
    pub portal_custom_domain: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ip_pool: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_ip_pool: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_ip_pool: Vec<String>,
    #[arg(long)]
    pub clear_ip_pools: bool,
    #[arg(long, value_name = "spec")]
    pub static_ip_pool: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_static_ip_pool: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_static_ip_pool: Vec<String>,
    #[arg(long)]
    pub clear_static_ip_pools: bool,
    #[arg(long, value_name = "spec")]
    pub dns_server: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_dns_server: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_dns_server: Vec<String>,
    #[arg(long)]
    pub clear_dns_servers: bool,
    #[arg(long, value_name = "yes|no")]
    pub enable_wins: Option<String>,
    #[arg(long, value_name = "spec")]
    pub wins_server: Vec<String>,
    #[arg(long, value_name = "true|false")]
    pub ipv6: Option<String>,
    #[arg(long, value_name = "n")]
    pub udp_attempts: Option<String>,
    #[arg(long, value_name = "secs")]
    pub udp_interval: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 11. tunnel-profiles (folder="Mobile Users", name-addressed)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct TunnelProfilesGroup {
    #[command(subcommand)]
    pub command: Option<TunnelProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum TunnelProfilesCommand {
    /// List GlobalProtect tunnel profiles
    List(UnscopedListArgs),
    /// Get a GlobalProtect tunnel profile by name
    Get(MobileNameGetArgs),
    /// Create a GlobalProtect tunnel profile
    Create(Box<TunnelProfileCreateArgs>),
    /// Update a GlobalProtect tunnel profile by name (read-modify-write)
    Update(Box<TunnelProfileUpdateArgs>),
    /// Delete a GlobalProtect tunnel profile by name
    Delete(MobileNameDeleteArgs),
    /// Export GlobalProtect tunnel profiles as YAML or JSON
    Backup(StrataBackupArgs),
    /// Load GlobalProtect tunnel profiles from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct TunnelProfileCreateArgs {
    /// Tunnel profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Target operating systems: Android, Chrome, IoT, Linux, Mac, Windows, WindowsUWP, iOS (repeatable or comma-separated)
    #[arg(long, value_name = "os")]
    pub os: Vec<String>,
    /// Source users or groups (repeatable or comma-separated)
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    /// Source IP addresses (`source_address.ip_address`, repeatable or comma-separated)
    #[arg(long, value_name = "ip")]
    pub source_ip: Vec<String>,
    /// Source regions (`source_address.region`, repeatable or comma-separated)
    #[arg(long, value_name = "region")]
    pub source_region: Vec<String>,
    /// Block direct access to local network: true or false
    #[arg(long, value_name = "true|false")]
    pub no_direct_access_to_local_network: Option<String>,
    /// Retrieve framed IP address from RADIUS: true or false
    #[arg(long, value_name = "true|false")]
    pub retrieve_framed_ip_address: Option<String>,
    /// Authentication override settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub authentication_override: Option<String>,
    /// Split-tunneling include access routes (repeatable or comma-separated CIDRs)
    #[arg(long, value_name = "cidr")]
    pub access_route: Vec<String>,
    /// Split-tunneling exclude access routes (repeatable or comma-separated CIDRs)
    #[arg(long, value_name = "cidr")]
    pub exclude_access_route: Vec<String>,
    /// Split-tunneling include client applications (repeatable or comma-separated)
    #[arg(long, value_name = "app")]
    pub include_application: Vec<String>,
    /// Split-tunneling exclude client applications (repeatable or comma-separated)
    #[arg(long, value_name = "app")]
    pub exclude_application: Vec<String>,
    /// Split-tunneling include domain spec (`name=*.corp.local[,ports=[443]]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub include_domain: Vec<String>,
    /// Split-tunneling exclude domain spec (`name=*.zoom.us[,ports=[443]]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub exclude_domain: Vec<String>,
    /// Full `split_tunneling` JSON/k=v object override
    #[arg(long, value_name = "spec")]
    pub split_tunneling: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct TunnelProfileUpdateArgs {
    /// Tunnel profile name
    #[arg(value_name = "name")]
    pub name: String,
    #[arg(long, value_name = "os")]
    pub os: Vec<String>,
    #[arg(long, value_name = "os")]
    pub add_os: Vec<String>,
    #[arg(long, value_name = "os")]
    pub remove_os: Vec<String>,
    #[arg(long)]
    pub clear_os: bool,
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub add_source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub remove_source_user: Vec<String>,
    #[arg(long)]
    pub clear_source_users: bool,
    #[arg(long, value_name = "ip")]
    pub source_ip: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub add_source_ip: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_source_ip: Vec<String>,
    #[arg(long)]
    pub clear_source_ips: bool,
    #[arg(long, value_name = "region")]
    pub source_region: Vec<String>,
    #[arg(long, value_name = "region")]
    pub add_source_region: Vec<String>,
    #[arg(long, value_name = "region")]
    pub remove_source_region: Vec<String>,
    #[arg(long)]
    pub clear_source_regions: bool,
    #[arg(long, value_name = "true|false")]
    pub no_direct_access_to_local_network: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub retrieve_framed_ip_address: Option<String>,
    #[arg(long, value_name = "spec")]
    pub authentication_override: Option<String>,
    #[arg(long)]
    pub clear_authentication_override: bool,
    #[arg(long, value_name = "cidr")]
    pub access_route: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_access_route: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_access_route: Vec<String>,
    #[arg(long)]
    pub clear_access_routes: bool,
    #[arg(long, value_name = "cidr")]
    pub exclude_access_route: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_exclude_access_route: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_exclude_access_route: Vec<String>,
    #[arg(long)]
    pub clear_exclude_access_routes: bool,
    #[arg(long, value_name = "app")]
    pub include_application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub add_include_application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub remove_include_application: Vec<String>,
    #[arg(long)]
    pub clear_include_applications: bool,
    #[arg(long, value_name = "app")]
    pub exclude_application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub add_exclude_application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub remove_exclude_application: Vec<String>,
    #[arg(long)]
    pub clear_exclude_applications: bool,
    #[arg(long, value_name = "spec")]
    pub include_domain: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_include_domain: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_include_domain: Vec<String>,
    #[arg(long)]
    pub clear_include_domains: bool,
    #[arg(long, value_name = "spec")]
    pub exclude_domain: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_exclude_domain: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_exclude_domain: Vec<String>,
    #[arg(long)]
    pub clear_exclude_domains: bool,
    #[arg(long, value_name = "spec")]
    pub split_tunneling: Option<String>,
    #[arg(long)]
    pub clear_split_tunneling: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 12. locations (Mobile Users selected locations, SASE host)
// ---------------------------------------------------------------------------

const MOBILE_USERS_LOCATIONS_EXAMPLES: &str = "Examples:
  $ airs strata mobile-agent locations get --output table
  $ airs strata mobile-agent locations update --add-location americas:us-east-1 --remove-location europe:eu-west-2
  $ airs strata mobile-agent locations update --region 'name=americas,locations=[\"us-east-1\",\"us-west-2\"]' --dry-run --output json
  $ airs strata mobile-agent locations update --clear-regions --dry-run --output json
  $ airs strata mobile-agent locations backup --file locations.yaml
  $ airs strata mobile-agent locations load --file locations.yaml --dry-run --output json";

#[derive(Args, Clone)]
#[command(after_help = MOBILE_USERS_LOCATIONS_EXAMPLES)]
pub struct MobileUsersLocationsGroup {
    #[command(subcommand)]
    pub command: Option<MobileUsersLocationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum MobileUsersLocationsCommand {
    /// Get the selected Mobile Users locations by region
    #[command(visible_alias = "list")]
    Get,
    /// Update the selected Mobile Users locations (read-modify-write, non-replayable `PUT`)
    Update(Box<MobileUsersLocationsUpdateArgs>),
    /// Export the selected locations as one YAML or JSON `{"region": [...]}` object
    Backup(StrataBackupArgs),
    /// Replace the selected locations with a backup file's `region` list: one `PUT` when it differs, none otherwise
    Load(MobileUsersLocationsLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct MobileUsersLocationsLoadArgs {
    #[command(flatten)]
    pub load: crate::cli::StrataSingletonLoadArgs,
    /// Skip the confirmation when the file leaves no location selected (required when not on a terminal)
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct MobileUsersLocationsUpdateArgs {
    /// Replace every region (`name=americas,locations=["us-east-1"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub region: Vec<String>,
    /// Add or replace a region by `name` (`name=...,locations=[...]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub add_region: Vec<String>,
    /// Remove regions by name (repeatable or comma-separated)
    #[arg(long, value_name = "name")]
    pub remove_region: Vec<String>,
    /// Add a location to a region, creating the region when needed (`<region>:<location>`, repeatable)
    #[arg(long, value_name = "region:location")]
    pub add_location: Vec<String>,
    /// Remove a location from a region; a region left without locations is dropped (`<region>:<location>`, repeatable)
    #[arg(long, value_name = "region:location")]
    pub remove_location: Vec<String>,
    /// Deselect every region and location (sends `{"region": []}`; asks for confirmation unless `--force`)
    #[arg(long)]
    pub clear_regions: bool,
    /// Skip the confirmation when the update leaves no location selected (required when not on a terminal)
    #[arg(long)]
    pub force: bool,
    /// Read the current locations and print the planned `PUT` body without writing
    #[arg(long = "dry-run")]
    pub dry_run: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 13. enablement (Mobile Users enablement, SASE host)
// ---------------------------------------------------------------------------

const MOBILE_USERS_ENABLE_EXAMPLES: &str = "Examples:
  $ airs strata mobile-agent enablement get --output json
  $ airs strata mobile-agent enablement enable --dry-run --output json
  $ airs strata mobile-agent enablement enable --force --output json";

#[derive(Args, Clone)]
#[command(after_help = MOBILE_USERS_ENABLE_EXAMPLES)]
pub struct MobileUsersEnablementGroup {
    #[command(subcommand)]
    pub command: Option<MobileUsersEnablementCommand>,
}

#[derive(Subcommand, Clone)]
pub enum MobileUsersEnablementCommand {
    /// Show whether GlobalProtect Mobile Users is enabled
    #[command(visible_alias = "status")]
    Get,
    /// Enable GlobalProtect Mobile Users (no `POST` when already enabled; there is no disable)
    Enable(MobileUsersEnableArgs),
}

#[derive(Args, Clone, Debug)]
pub struct MobileUsersEnableArgs {
    /// Skip the interactive confirmation (required when not on a terminal)
    #[arg(long)]
    pub force: bool,
    /// Read the status and report whether `enable` would send the `POST`, without writing
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}
