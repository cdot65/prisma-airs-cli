//! CLI definitions for `airs strata identity` (all 6 identity & authentication server
//! profile services with 4-mode secret input handling, `docs/STRATA_CLI_DESIGN.md` §4.4, §6).

use crate::cli::{
    ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs,
    StrataOverridesArgs,
};
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

const IDENTITY_EXAMPLES: &str = "Examples:
  $ airs strata identity ldap-profiles create --folder Texas --name corp-ldap --ldap-type active-directory --base \"dc=corp,dc=local\" --bind-dn \"cn=svc,dc=corp,dc=local\" --bind-password-stdin --server name=dc1,address=10.0.1.10,port=389 < ldap.pass
  $ airs strata identity radius-profiles create --folder Texas --name corp-radius --protocol CHAP --server name=rad1,ip_address=10.0.1.20,port=1812 --server-secret-file ./radius.secret
  $ airs strata identity auth-profiles create --folder Texas --name corp-auth --method ldap --server-profile corp-ldap --allow-list all";

#[derive(Args, Clone)]
#[command(after_help = IDENTITY_EXAMPLES)]
pub struct IdentityGroup {
    #[command(subcommand)]
    pub command: Option<IdentityCommand>,
}

#[derive(Subcommand, Clone)]
#[allow(clippy::enum_variant_names)]
pub enum IdentityCommand {
    /// Manage authentication profiles
    #[command(visible_aliases = ["authentication-profiles", "auth-profile", "authentication-profile"])]
    AuthProfiles(AuthProfilesGroup),
    /// Manage Kerberos server profiles
    #[command(visible_aliases = ["kerberos-server-profiles", "kerberos-profile", "kerberos-server-profile"])]
    KerberosProfiles(KerberosProfilesGroup),
    /// Manage LDAP server profiles (4-mode secret handling for `bind_password`)
    #[command(visible_aliases = ["ldap-server-profiles", "ldap-profile", "ldap-server-profile"])]
    LdapProfiles(LdapProfilesGroup),
    /// Manage RADIUS server profiles (4-mode secret handling for server `secret`)
    #[command(visible_aliases = ["radius-server-profiles", "radius-profile", "radius-server-profile"])]
    RadiusProfiles(RadiusProfilesGroup),
    /// Manage SAML identity provider server profiles
    #[command(visible_aliases = ["saml-server-profiles", "saml-profile", "saml-server-profile"])]
    SamlProfiles(SamlProfilesGroup),
    /// Manage TACACS+ server profiles (4-mode secret handling for server `secret`)
    #[command(visible_aliases = ["tacacs-server-profiles", "tacacs-profile", "tacacs-server-profile"])]
    TacacsProfiles(TacacsProfilesGroup),
}

// ---------------------------------------------------------------------------
// 1. auth-profiles (`authentication-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AuthProfilesGroup {
    #[command(subcommand)]
    pub command: Option<AuthProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AuthProfilesCommand {
    /// List authentication profiles
    List(ScopedListArgs),
    /// Get an authentication profile by name or UUID
    Get(ScopedGetArgs),
    /// Create an authentication profile
    Create(Box<AuthProfileCreateArgs>),
    /// Update an authentication profile (read-modify-write)
    Update(Box<AuthProfileUpdateArgs>),
    /// Delete an authentication profile
    Delete(ScopedDeleteArgs),
    /// Export authentication profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load authentication profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AuthProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Allowed users or groups (repeatable or comma-separated)
    #[arg(long, value_name = "user")]
    pub allow_list: Vec<String>,
    /// User domain
    #[arg(long, value_name = "domain")]
    pub user_domain: Option<String>,
    /// Username modifier pattern (e.g. `%USERINPUT%`)
    #[arg(long, value_name = "pattern")]
    pub username_modifier: Option<String>,
    /// Lockout failed attempts threshold (0–10)
    #[arg(long, value_name = "count")]
    pub failed_attempts: Option<String>,
    /// Lockout duration in minutes (0–60)
    #[arg(long, value_name = "minutes")]
    pub lockout_time: Option<String>,
    /// Authentication method: cloud, local-database, kerberos, ldap, radius, saml-idp, tacplus
    #[arg(long, value_name = "method")]
    pub method: Option<String>,
    /// Server profile name for kerberos/ldap/radius/saml-idp/tacplus method
    #[arg(long, value_name = "name")]
    pub server_profile: Option<String>,
    /// Kerberos realm (for `--method kerberos`)
    #[arg(long, value_name = "realm")]
    pub realm: Option<String>,
    /// LDAP login attribute (for `--method ldap`)
    #[arg(long, value_name = "attr")]
    pub login_attribute: Option<String>,
    /// LDAP password expiration warning days (for `--method ldap`)
    #[arg(long, value_name = "days")]
    pub passwd_exp_days: Option<String>,
    /// Retrieve user groups: true or false (for `--method radius|tacplus`)
    #[arg(long, value_name = "true|false")]
    pub checkgroup: Option<String>,
    /// SAML certificate profile (for `--method saml-idp`)
    #[arg(long, value_name = "name")]
    pub certificate_profile: Option<String>,
    /// SAML enable single logout: true or false (for `--method saml-idp`)
    #[arg(long, value_name = "true|false")]
    pub enable_single_logout: Option<String>,
    /// SAML request signing certificate (for `--method saml-idp`)
    #[arg(long, value_name = "cert")]
    pub request_signing_certificate: Option<String>,
    /// SAML username attribute (for `--method saml-idp`)
    #[arg(long, value_name = "attr")]
    pub attribute_name_username: Option<String>,
    /// SAML usergroup attribute (for `--method saml-idp`)
    #[arg(long, value_name = "attr")]
    pub attribute_name_usergroup: Option<String>,
    /// Full `method` JSON/k=v object override
    #[arg(long, value_name = "spec")]
    pub method_spec: Option<String>,
    /// Multi-factor authentication settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub multi_factor_auth: Option<String>,
    /// Single sign-on settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub single_sign_on: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AuthProfileUpdateArgs {
    /// Authentication profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "user")]
    pub allow_list: Vec<String>,
    #[arg(long, value_name = "user")]
    pub add_allow_list: Vec<String>,
    #[arg(long, value_name = "user")]
    pub remove_allow_list: Vec<String>,
    #[arg(long)]
    pub clear_allow_lists: bool,
    #[arg(long, value_name = "domain")]
    pub user_domain: Option<String>,
    #[arg(long)]
    pub clear_user_domain: bool,
    #[arg(long, value_name = "pattern")]
    pub username_modifier: Option<String>,
    #[arg(long)]
    pub clear_username_modifier: bool,
    #[arg(long, value_name = "count")]
    pub failed_attempts: Option<String>,
    #[arg(long, value_name = "minutes")]
    pub lockout_time: Option<String>,
    #[arg(long)]
    pub clear_lockout: bool,
    #[arg(long, value_name = "method")]
    pub method: Option<String>,
    #[arg(long, value_name = "name")]
    pub server_profile: Option<String>,
    #[arg(long, value_name = "realm")]
    pub realm: Option<String>,
    #[arg(long, value_name = "attr")]
    pub login_attribute: Option<String>,
    #[arg(long, value_name = "days")]
    pub passwd_exp_days: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub checkgroup: Option<String>,
    #[arg(long, value_name = "name")]
    pub certificate_profile: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub enable_single_logout: Option<String>,
    #[arg(long, value_name = "cert")]
    pub request_signing_certificate: Option<String>,
    #[arg(long, value_name = "attr")]
    pub attribute_name_username: Option<String>,
    #[arg(long, value_name = "attr")]
    pub attribute_name_usergroup: Option<String>,
    #[arg(long, value_name = "spec")]
    pub method_spec: Option<String>,
    #[arg(long)]
    pub clear_method: bool,
    #[arg(long, value_name = "spec")]
    pub multi_factor_auth: Option<String>,
    #[arg(long)]
    pub clear_multi_factor_auth: bool,
    #[arg(long, value_name = "spec")]
    pub single_sign_on: Option<String>,
    #[arg(long)]
    pub clear_single_sign_on: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 2. kerberos-profiles (`kerberos-server-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct KerberosProfilesGroup {
    #[command(subcommand)]
    pub command: Option<KerberosProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum KerberosProfilesCommand {
    /// List Kerberos server profiles
    List(ScopedListArgs),
    /// Get a Kerberos server profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a Kerberos server profile
    Create(Box<KerberosProfileCreateArgs>),
    /// Update a Kerberos server profile (read-modify-write)
    Update(Box<KerberosProfileUpdateArgs>),
    /// Delete a Kerberos server profile
    Delete(ScopedDeleteArgs),
    /// Export Kerberos server profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load Kerberos server profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct KerberosProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Kerberos KDC server spec (`name=kdc1,host=10.0.1.5,port=88` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct KerberosProfileUpdateArgs {
    /// Kerberos server profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Replace all Kerberos servers
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    /// Add or replace a Kerberos server by `name`
    #[arg(long, value_name = "spec")]
    pub add_server: Vec<String>,
    /// Remove Kerberos servers by name
    #[arg(long, value_name = "name")]
    pub remove_server: Vec<String>,
    /// Clear all Kerberos servers
    #[arg(long)]
    pub clear_servers: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 3. ldap-profiles (`ldap-server-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct LdapProfilesGroup {
    #[command(subcommand)]
    pub command: Option<LdapProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum LdapProfilesCommand {
    /// List LDAP server profiles
    List(ScopedListArgs),
    /// Get an LDAP server profile by name or UUID
    Get(ScopedGetArgs),
    /// Create an LDAP server profile
    Create(Box<LdapProfileCreateArgs>),
    /// Update an LDAP server profile (read-modify-write)
    Update(Box<LdapProfileUpdateArgs>),
    /// Delete an LDAP server profile
    Delete(ScopedDeleteArgs),
    /// Export LDAP server profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load LDAP server profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct LdapProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// LDAP server spec (`name=dc1,address=10.0.1.10,port=389` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    /// Directory type: active-directory, e-directory, sun, or other
    #[arg(long, value_name = "type")]
    pub ldap_type: Option<String>,
    /// Base DN (e.g. `dc=corp,dc=local`)
    #[arg(long, value_name = "dn")]
    pub base: Option<String>,
    /// Bind DN (e.g. `cn=svc,dc=corp,dc=local`)
    #[arg(long, value_name = "dn")]
    pub bind_dn: Option<String>,
    /// Bind password on argv (emits security warning; prefer `--bind-password-stdin` or `--bind-password-file`)
    #[arg(long, value_name = "secret")]
    pub bind_password: Option<String>,
    /// Read `bind_password` from piped stdin
    #[arg(long)]
    pub bind_password_stdin: bool,
    /// Read `bind_password` from a file (first line)
    #[arg(long, value_name = "path")]
    pub bind_password_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for `bind_password`
    #[arg(long)]
    pub bind_password_prompt: bool,
    /// Bind timeout in seconds (string)
    #[arg(long, value_name = "secs")]
    pub bind_timelimit: Option<String>,
    /// Retry interval in seconds (60–86400)
    #[arg(long, value_name = "secs")]
    pub retry_interval: Option<String>,
    /// Search time limit in seconds (1–120)
    #[arg(long, value_name = "secs")]
    pub timelimit: Option<String>,
    /// Require SSL/TLS connection: true or false
    #[arg(long, value_name = "true|false")]
    pub ssl: Option<String>,
    /// Verify server certificate: true or false
    #[arg(long, value_name = "true|false")]
    pub verify_server_certificate: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct LdapProfileUpdateArgs {
    /// LDAP server profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_server: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_server: Vec<String>,
    #[arg(long)]
    pub clear_servers: bool,
    #[arg(long, value_name = "type")]
    pub ldap_type: Option<String>,
    #[arg(long, value_name = "dn")]
    pub base: Option<String>,
    #[arg(long)]
    pub clear_base: bool,
    #[arg(long, value_name = "dn")]
    pub bind_dn: Option<String>,
    #[arg(long)]
    pub clear_bind_dn: bool,
    /// Bind password on argv (emits warning; prefer `--bind-password-stdin` or `--bind-password-file`)
    #[arg(long, value_name = "secret")]
    pub bind_password: Option<String>,
    /// Read `bind_password` from piped stdin
    #[arg(long)]
    pub bind_password_stdin: bool,
    /// Read `bind_password` from a file
    #[arg(long, value_name = "path")]
    pub bind_password_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for `bind_password`
    #[arg(long)]
    pub bind_password_prompt: bool,
    /// Clear `bind_password`
    #[arg(long)]
    pub clear_bind_password: bool,
    #[arg(long, value_name = "secs")]
    pub bind_timelimit: Option<String>,
    #[arg(long, value_name = "secs")]
    pub retry_interval: Option<String>,
    #[arg(long, value_name = "secs")]
    pub timelimit: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ssl: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub verify_server_certificate: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 4. radius-profiles (`radius-server-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct RadiusProfilesGroup {
    #[command(subcommand)]
    pub command: Option<RadiusProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum RadiusProfilesCommand {
    /// List RADIUS server profiles
    List(ScopedListArgs),
    /// Get a RADIUS server profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a RADIUS server profile
    Create(Box<RadiusProfileCreateArgs>),
    /// Update a RADIUS server profile (read-modify-write)
    Update(Box<RadiusProfileUpdateArgs>),
    /// Delete a RADIUS server profile
    Delete(ScopedDeleteArgs),
    /// Export RADIUS server profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load RADIUS server profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct RadiusProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// RADIUS server spec (`name=rad1,ip_address=10.0.1.20,port=1812` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    /// Shared RADIUS secret on argv (emits warning; prefer `--server-secret-stdin` or `--server-secret-file`)
    #[arg(long, value_name = "secret")]
    pub server_secret: Option<String>,
    /// Read shared RADIUS server secret from piped stdin
    #[arg(long)]
    pub server_secret_stdin: bool,
    /// Read shared RADIUS server secret from a file
    #[arg(long, value_name = "path")]
    pub server_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for shared RADIUS server secret
    #[arg(long)]
    pub server_secret_prompt: bool,
    /// Authentication protocol: CHAP, PAP, EAP_TTLS_with_PAP, PEAP_MSCHAPv2, PEAP_with_GTC
    #[arg(long, value_name = "proto")]
    pub protocol: Option<String>,
    /// Full `protocol` JSON/k=v object override (e.g. for inner EAP options)
    #[arg(long, value_name = "spec")]
    pub protocol_spec: Option<String>,
    /// Request timeout in seconds (1–120)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Retry attempts (1–5)
    #[arg(long, value_name = "count")]
    pub retries: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct RadiusProfileUpdateArgs {
    /// RADIUS server profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_server: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_server: Vec<String>,
    #[arg(long)]
    pub clear_servers: bool,
    /// Shared RADIUS secret on argv (emits warning; prefer `--server-secret-stdin` or `--server-secret-file`)
    #[arg(long, value_name = "secret")]
    pub server_secret: Option<String>,
    /// Read shared RADIUS server secret from piped stdin
    #[arg(long)]
    pub server_secret_stdin: bool,
    /// Read shared RADIUS server secret from a file
    #[arg(long, value_name = "path")]
    pub server_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for shared RADIUS server secret
    #[arg(long)]
    pub server_secret_prompt: bool,
    #[arg(long, value_name = "proto")]
    pub protocol: Option<String>,
    #[arg(long, value_name = "spec")]
    pub protocol_spec: Option<String>,
    #[arg(long)]
    pub clear_protocol: bool,
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    #[arg(long, value_name = "count")]
    pub retries: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 5. saml-profiles (`saml-server-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SamlProfilesGroup {
    #[command(subcommand)]
    pub command: Option<SamlProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SamlProfilesCommand {
    /// List SAML server profiles
    List(ScopedListArgs),
    /// Get a SAML server profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a SAML server profile
    Create(Box<SamlProfileCreateArgs>),
    /// Update a SAML server profile (read-modify-write)
    Update(Box<SamlProfileUpdateArgs>),
    /// Delete a SAML server profile
    Delete(ScopedDeleteArgs),
    /// Export SAML server profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load SAML server profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct SamlProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// IdP certificate name (required unless supplied via `--file`)
    #[arg(long, value_name = "cert")]
    pub certificate: Option<String>,
    /// IdP Entity ID URI (required unless supplied via `--file`)
    #[arg(long, value_name = "uri")]
    pub entity_id: Option<String>,
    /// IdP SSO URL (required unless supplied via `--file`)
    #[arg(long, value_name = "url")]
    pub sso_url: Option<String>,
    /// SSO HTTP binding: post or redirect (required unless supplied via `--file`)
    #[arg(long, value_name = "post|redirect")]
    pub sso_bindings: Option<String>,
    /// SLO HTTP binding: post or redirect
    #[arg(long, value_name = "post|redirect")]
    pub slo_bindings: Option<String>,
    /// Maximum clock skew in seconds (1–900)
    #[arg(long, value_name = "secs")]
    pub max_clock_skew: Option<String>,
    /// Validate IdP certificate: true or false
    #[arg(long, value_name = "true|false")]
    pub validate_idp_certificate: Option<String>,
    /// Require signed authentication requests: true or false
    #[arg(long, value_name = "true|false")]
    pub want_auth_requests_signed: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct SamlProfileUpdateArgs {
    /// SAML server profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "cert")]
    pub certificate: Option<String>,
    #[arg(long, value_name = "uri")]
    pub entity_id: Option<String>,
    #[arg(long, value_name = "url")]
    pub sso_url: Option<String>,
    #[arg(long, value_name = "post|redirect")]
    pub sso_bindings: Option<String>,
    #[arg(long, value_name = "post|redirect")]
    pub slo_bindings: Option<String>,
    #[arg(long)]
    pub clear_slo_bindings: bool,
    #[arg(long, value_name = "secs")]
    pub max_clock_skew: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub validate_idp_certificate: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub want_auth_requests_signed: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 6. tacacs-profiles (`tacacs-server-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct TacacsProfilesGroup {
    #[command(subcommand)]
    pub command: Option<TacacsProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum TacacsProfilesCommand {
    /// List TACACS+ server profiles
    List(ScopedListArgs),
    /// Get a TACACS+ server profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a TACACS+ server profile
    Create(Box<TacacsProfileCreateArgs>),
    /// Update a TACACS+ server profile (read-modify-write)
    Update(Box<TacacsProfileUpdateArgs>),
    /// Delete a TACACS+ server profile
    Delete(ScopedDeleteArgs),
    /// Export TACACS+ server profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load TACACS+ server profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct TacacsProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// TACACS+ server spec (`name=tac1,address=10.0.1.30,port=49` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    /// Shared TACACS+ secret on argv (emits warning; prefer `--server-secret-stdin` or `--server-secret-file`)
    #[arg(long, value_name = "secret")]
    pub server_secret: Option<String>,
    /// Read shared TACACS+ server secret from piped stdin
    #[arg(long)]
    pub server_secret_stdin: bool,
    /// Read shared TACACS+ server secret from a file
    #[arg(long, value_name = "path")]
    pub server_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for shared TACACS+ server secret
    #[arg(long)]
    pub server_secret_prompt: bool,
    /// Authentication protocol: CHAP or PAP
    #[arg(long, value_name = "CHAP|PAP")]
    pub protocol: Option<String>,
    /// Request timeout in seconds (1–30)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Use single TCP connection: true or false
    #[arg(long, value_name = "true|false")]
    pub use_single_connection: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct TacacsProfileUpdateArgs {
    /// TACACS+ server profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub server: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_server: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_server: Vec<String>,
    #[arg(long)]
    pub clear_servers: bool,
    /// Shared TACACS+ secret on argv (emits warning; prefer `--server-secret-stdin` or `--server-secret-file`)
    #[arg(long, value_name = "secret")]
    pub server_secret: Option<String>,
    /// Read shared TACACS+ server secret from piped stdin
    #[arg(long)]
    pub server_secret_stdin: bool,
    /// Read shared TACACS+ server secret from a file
    #[arg(long, value_name = "path")]
    pub server_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for shared TACACS+ server secret
    #[arg(long)]
    pub server_secret_prompt: bool,
    #[arg(long, value_name = "CHAP|PAP")]
    pub protocol: Option<String>,
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub use_single_connection: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
