//! `airs tenant` CLI definitions.

use clap::{Args, Subcommand};

pub(super) const TENANT_EXAMPLES: &str = "Examples:
  $ airs tenant create development
  $ printf '%s\\n' \"$SECRET\" | airs tenant create ci --tsg-id 1234567890 --client-id ci-client --client-secret-stdin
  $ airs tenant switch development
  $ airs tenant set development defaultOutput json
  $ airs tenant set development airsApiKey
  $ airs tenant unset development defaultOutput
  $ airs tenant delete development
  $ airs tenant list
  $ airs tenant read
  $ airs tenant get development mgmtTsgId
  $ airs tenant path
  $ airs --tenant development doctor

Tenants live in ~/.config/airs-cli/ (config.toml and tenants/<name>.toml);
AIRS_CLI_CONFIG_DIR or XDG_CONFIG_HOME moves them.";

#[derive(Args)]
pub struct TenantGroup {
    #[command(subcommand)]
    pub command: Option<TenantCommand>,
}

#[derive(Subcommand)]
pub enum TenantCommand {
    /// Manage application-bound scanner credentials locally
    Scanners(ScannersGroup),
    /// List registrations without reading credentials
    #[command(visible_alias = "ls")]
    List,
    /// Print the config file path of a tenant; defaults to the selected tenant
    Path {
        /// Registered tenant name
        #[arg(value_name = "name")]
        name: Option<String>,
    },
    /// Read a tenant config with all credential values redacted; defaults to the selected tenant
    Read {
        /// Registered tenant name
        #[arg(value_name = "name")]
        name: Option<String>,
    },
    /// Print one effective tenant setting; credential values are redacted
    Get {
        /// Registered tenant name
        #[arg(value_name = "name")]
        name: String,
        /// Configuration key
        #[arg(value_name = "key")]
        key: String,
    },
    /// Create a tenant with guided prompts; does not select it
    Create(CreateArgs),
    /// Update one tenant setting; prompt when omitted, hide secrets
    Set(SetArgs),
    /// Remove one tenant setting so the default applies; credentials cannot be cleared
    Unset {
        /// Registered tenant name
        #[arg(value_name = "name")]
        name: String,
        /// Configuration key
        #[arg(value_name = "key")]
        key: String,
    },
    /// Select the tenant for subsequent commands
    Switch {
        /// Registered tenant name
        #[arg(value_name = "name")]
        name: String,
    },
    /// Delete a tenant and its config file; clears the selection if it was selected
    #[command(visible_alias = "rm")]
    Delete {
        /// Registered tenant name
        #[arg(value_name = "name")]
        name: String,
        /// Skip interactive confirmation
        #[arg(long)]
        force: bool,
    },
}

#[derive(Args, Clone)]
pub struct CreateArgs {
    /// New tenant name (1-64 letters, digits, hyphens or underscores)
    #[arg(value_name = "name")]
    pub name: String,
    /// Tenant service group ID (mgmtTsgId); prompted when omitted
    #[arg(long = "tsg-id", value_name = "id", allow_hyphen_values = true)]
    pub tsg_id: Option<String>,
    /// OAuth client ID (mgmtClientId); prompted when omitted
    #[arg(long = "client-id", value_name = "id", allow_hyphen_values = true)]
    pub client_id: Option<String>,
    /// Read the OAuth client secret (mgmtClientSecret) from piped stdin
    #[arg(long = "client-secret-stdin")]
    pub client_secret_stdin: bool,
}

#[derive(Args, Clone)]
pub struct SetArgs {
    /// Registered tenant name
    #[arg(value_name = "name")]
    pub name: String,
    /// Configuration key
    #[arg(value_name = "key")]
    pub key: String,
    /// New value; omit it for a prompt (secrets must use the prompt or --stdin)
    #[arg(value_name = "value", allow_negative_numbers = true)]
    pub value: Option<String>,
    /// Read one value from piped stdin (recommended for automated secret updates)
    #[arg(long)]
    pub stdin: bool,
}

#[derive(Args)]
pub struct ScannersGroup {
    #[command(subcommand)]
    pub command: Option<ScannersCommand>,
}

#[derive(Subcommand)]
pub enum ScannersCommand {
    /// List public scanner metadata; credentials are never displayed
    List(ScannerTenantArgs),
    /// Save credentials from private TOML; first write snapshots old format (older binaries cannot read named tables)
    Set(ScannerSetArgs),
    /// Copy flat credentials into an explicit app binding; older binaries need the rollback snapshot
    BindDefault(ScannerBindArgs),
    /// Remove one named binding
    Remove(ScannerRemoveArgs),
    /// List private format rollback snapshot metadata
    Snapshots(ScannerTenantArgs),
    /// Restore a private snapshot for the same registered TSG
    Restore(ScannerRestoreArgs),
    /// Delete one explicitly selected rollback snapshot
    DeleteSnapshot(ScannerSnapshotArgs),
}

#[derive(Args, Clone)]
pub struct ScannerTenantArgs {
    #[arg(id = "scanner_tenant", value_name = "TENANT")]
    pub tenant: String,
}

#[derive(Args, Clone)]
#[command(group(clap::ArgGroup::new("credential_input").required(true).args(["file", "stdin"])))]
pub struct ScannerSetArgs {
    #[arg(id = "scanner_tenant", value_name = "TENANT")]
    pub tenant: String,
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Private TOML input with applicationId, endpoint and exactly apiKey or apiToken
    #[arg(long, value_name = "PATH")]
    pub file: Option<std::path::PathBuf>,
    /// Read bounded credential TOML from piped stdin
    #[arg(long)]
    pub stdin: bool,
    #[arg(long)]
    pub replace: bool,
}

#[derive(Args, Clone)]
pub struct ScannerBindArgs {
    #[arg(id = "scanner_tenant", value_name = "TENANT")]
    pub tenant: String,
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Exact dashboard application ID; this is an explicit operator association
    #[arg(long = "app-id", value_name = "ID")]
    pub application_id: String,
    /// Required when both flat key and token are set; legacy SDK sends both headers
    #[arg(long="use", value_parser=["key", "token"])]
    pub kind: Option<String>,
    #[arg(long)]
    pub replace: bool,
}

#[derive(Args, Clone)]
pub struct ScannerRemoveArgs {
    #[arg(id = "scanner_tenant", value_name = "TENANT")]
    pub tenant: String,
    #[arg(value_name = "NAME")]
    pub name: String,
    #[arg(long, required = true)]
    pub force: bool,
}

#[derive(Args, Clone)]
pub struct ScannerRestoreArgs {
    #[arg(id = "scanner_tenant", value_name = "TENANT")]
    pub tenant: String,
    #[arg(long, value_name = "PATH")]
    pub file: std::path::PathBuf,
    #[arg(long = "expect-tsg", value_name = "ID")]
    pub expect_tsg: String,
    #[arg(long, required = true)]
    pub force: bool,
}

#[derive(Args, Clone)]
pub struct ScannerSnapshotArgs {
    #[arg(id = "scanner_tenant", value_name = "TENANT")]
    pub tenant: String,
    #[arg(long, value_name = "PATH")]
    pub file: std::path::PathBuf,
    #[arg(long, required = true)]
    pub force: bool,
}
