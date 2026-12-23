//! `airs redteam` CLI definitions.

use clap::{Args, Subcommand};
use std::ffi::OsString;

const TARGETS_LIST_EXAMPLES: &str = "Examples:
  $ airs redteam targets list
  $ airs redteam targets list --output json
  $ airs redteam targets ls --limit 5";

const ERROR_LOGS_EXAMPLES: &str = "Examples:
  $ airs redteam targets error-logs <targetId>";

const RT_SCAN_EXAMPLES: &str = "Examples:
  $ airs redteam scan --target <target-uuid> --name \"nightly-static\"
  $ airs redteam scan --target <target-uuid> --name \"custom-run\" --type CUSTOM --prompt-sets <set-uuid>
  $ airs redteam scan --target <target-uuid> --name \"agent-probe\" --type DYNAMIC --goals goals.json --no-wait";

const REPORT_EXAMPLES: &str = "Examples:
  $ airs redteam report --output-file ./airs-daily.html
  $ airs redteam report
  $ airs redteam report --strict --max-pages 20 --output-file - > daily.html";

const BACKUP_EXAMPLES: &str = "Examples:
  $ airs redteam targets backup
  $ airs redteam targets backup --output-dir ./backups --name \"Production chatbot\"";

const RESTORE_EXAMPLES: &str = "Examples:
  $ airs redteam targets restore --file airs-redteam-targets-20261017T120000Z-0a1b2c3d.json --dry-run
  $ airs redteam targets restore --file airs-redteam-targets-20261017T120000Z-0a1b2c3d.json --overwrite";

/// `redteam report|dashboard [jobId]` (§15.16, §15.17). The environment-report options
/// are `Option`s so an explicit value can be refused with a job id (TS).
#[derive(Args, Clone)]
pub struct ReportArgs {
    /// Scan job UUID (omit for the environment report)
    #[arg(value_name = "jobId")]
    pub job_id: Option<String>,
    /// Individual scan only: include attack list (default: false)
    #[arg(long)]
    pub attacks: bool,
    /// Individual scan only: filter attacks by severity
    #[arg(long, value_name = "level", allow_hyphen_values = true)]
    pub severity: Option<String>,
    /// Individual scan only: max attacks to show (default: "20")
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Destination (default: new timestamped file in CWD); - for stdout; never overwrite
    #[arg(long = "output-file", value_name = "path", value_parser = clap::value_parser!(OsString))]
    pub output_file: Option<OsString>,
    /// Report title (default: "Red Team environment report")
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub title: Option<String>,
    /// Page budget per source, 1–100 (15 records/page) (default: "40")
    #[arg(long = "max-pages", value_name = "n", allow_hyphen_values = true)]
    pub max_pages: Option<String>,
    /// Exit 1 after writing if any source is incomplete
    #[arg(long)]
    pub strict: bool,
}

/// `redteam targets backup` (§15.18, D151).
#[derive(Args, Clone)]
pub struct BackupArgs {
    /// Existing directory for the backup file (default: the current directory)
    #[arg(long = "output-dir", value_name = "path", value_parser = clap::value_parser!(OsString))]
    pub output_dir: Option<OsString>,
    /// Back up the targets with this name
    #[arg(long, value_name = "targetName", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Backup file format: json (default: "json")
    #[arg(
        long = "file-format",
        value_name = "format",
        allow_hyphen_values = true
    )]
    pub file_format: Option<String>,
    /// Deprecated alias of --file-format
    #[arg(long, value_name = "format", hide = true, allow_hyphen_values = true)]
    pub format: Option<String>,
}

/// `redteam targets restore` (§15.19, D152).
#[derive(Args, Clone)]
pub struct RestoreArgs {
    /// Backup file to restore
    #[arg(long, value_name = "path", value_parser = clap::value_parser!(OsString))]
    pub file: Option<OsString>,
    /// Update existing targets with same name (default: skip)
    #[arg(long)]
    pub overwrite: bool,
    /// Validate target connection before saving
    #[arg(long)]
    pub validate: bool,
    /// Show what would be restored; change nothing
    #[arg(long = "dry-run")]
    pub dry_run: bool,
    /// Skip the --overwrite confirmation
    #[arg(long)]
    pub force: bool,
    /// Restore a backup exported from another TSG
    #[arg(long = "allow-other-tenant")]
    pub allow_other_tenant: bool,
    /// Not supported: an airs backup is one file
    #[arg(long = "input-dir", value_name = "path", hide = true, value_parser = clap::value_parser!(OsString))]
    pub input_dir: Option<OsString>,
}

const ADAPTER_CREATE_EXAMPLES: &str = "Examples:
  $ airs redteam adapter create --name my-adapter --script-file ./adapter.py --channel 550e8400-... --prompt 'Hello' --variables '[{\"key\":\"endpoint\",\"value\":\"http://agent.svc:8080\",\"type\":\"VAR\"}]'
  $ airs redteam adapter create --name my-adapter --script-file ./adapter.py --prompt Hello --draft
  $ airs redteam adapter create --name my-adapter --script-file ./adapter.py --channel 550e8400-... --prompt 'Hello' --variables-file variables.json";

const ADAPTER_UPDATE_EXAMPLES: &str = "Examples:
  $ airs redteam adapter update 550e8400-... --description 'new description' --prompt 'Hello'";

const ADAPTER_VALIDATE_EXAMPLES: &str = "Examples:
  $ airs redteam adapter validate --script-file ./adapter.py --channel 550e8400-... --prompt 'Hello' --variables '[{\"key\":\"endpoint\",\"value\":\"http://agent.svc:8080\",\"type\":\"VAR\"}]'
  $ airs redteam adapter validate --script-file ./adapter.py --channel 550e8400-... --prompt 'Hello' --adapter 660e8400-...";

/// `redteam` (DESIGN §15.2). Subcommands are in TypeScript's sorted order; the commands
/// of the later build steps (§15.1) join as they are implemented.
#[derive(Args)]
pub struct RedteamGroup {
    /// Workspace identifier (sent as x-workspace-id on workspace-scoped Red Team requests)
    #[arg(long, global = true, value_name = "id", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(subcommand)]
    pub command: Option<RedteamCommand>,
}

#[derive(Subcommand)]
pub enum RedteamCommand {
    /// Abort a running scan
    Abort(AbortArgs),
    /// Manage custom target adapters (scripted targets run via the network broker)
    Adapter(AdapterGroup),
    /// List available attack categories
    Categories,
    /// Manage Red Team devices
    Devices(DevicesGroup),
    /// Manage Red Team EULA
    Eula(EulaGroup),
    /// Manage Red Team instances
    Instances(InstancesGroup),
    /// List tenant languages and supported job types
    Languages(LanguagesArgs),
    /// List recent scans
    #[command(visible_alias = "ls")]
    List(ScanListArgs),
    /// Manage red team network broker channels
    NetworkBroker(NetworkBrokerGroup),
    /// Manage custom prompt sets
    PromptSets(PromptSetsGroup),
    /// Manage prompts within prompt sets
    Prompts(PromptsGroup),
    /// Manage custom attack properties
    Properties(PropertiesGroup),
    /// Get or create registry credentials
    RegistryCredentials(RegistryCredentialsArgs),
    /// Generate an environment report, or view an individual scan report by job ID
    #[command(visible_alias = "dashboard", after_help = REPORT_EXAMPLES)]
    Report(ReportArgs),
    /// Execute a red team scan against a target
    #[command(after_help = RT_SCAN_EXAMPLES)]
    Scan(RtScanArgs),
    /// Check scan status
    Status(JobArgs),
    /// Manage red team targets
    Targets(TargetsGroup),
}

/// `redteam list|ls` (§15.5).
#[derive(Args, Clone)]
pub struct ScanListArgs {
    /// Filter by status (QUEUED, RUNNING, COMPLETED, FAILED, ABORTED)
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Option<String>,
    /// Filter by job type (STATIC, DYNAMIC, CUSTOM)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub job_type: Option<String>,
    /// Filter by target UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub target: Option<String>,
    /// Max results (default: "10")
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Item offset (default: 0)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Walk all pages
    #[arg(long)]
    pub all: bool,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub max: Option<String>,
}

/// A command whose argument is a scan job id.
#[derive(Args, Clone)]
pub struct JobArgs {
    /// Scan job UUID
    #[arg(value_name = "jobId")]
    pub job_id: String,
}

/// `redteam abort <jobId>` (§15.5, D137).
#[derive(Args, Clone)]
pub struct AbortArgs {
    /// Scan job UUID
    #[arg(value_name = "jobId")]
    pub job_id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `redteam scan` (§15.6). `--depth` and `--breadth` keep their TypeScript defaults
/// (10 and 6) but are `Option`s, so an explicit value for another `--type` is refused.
#[derive(Args, Clone)]
pub struct RtScanArgs {
    /// Target UUID
    #[arg(long, value_name = "uuid", required = true, allow_hyphen_values = true)]
    pub target: String,
    /// Scan name
    #[arg(long, value_name = "name", required = true, allow_hyphen_values = true)]
    pub name: String,
    /// Job type: STATIC, DYNAMIC, or CUSTOM (default: "STATIC")
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub job_type: Option<String>,
    /// Category filter JSON (STATIC scans)
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub categories: Option<String>,
    /// Comma-separated prompt set UUIDs (CUSTOM scans)
    #[arg(long = "prompt-sets", value_name = "uuids", allow_hyphen_values = true)]
    pub prompt_sets: Option<String>,
    /// JSON file or inline JSON array of attack goals (DYNAMIC scans)
    #[arg(long, value_name = "file", allow_hyphen_values = true)]
    pub goals: Option<String>,
    /// Max conversation turns per goal (DYNAMIC scans) (default: "10")
    #[arg(long, value_name = "number", allow_hyphen_values = true)]
    pub depth: Option<String>,
    /// Parallel agents per goal (DYNAMIC scans) (default: "6")
    #[arg(long, value_name = "number", allow_hyphen_values = true)]
    pub breadth: Option<String>,
    /// Submit scan without waiting for completion
    #[arg(long = "no-wait")]
    pub no_wait: bool,
    /// Stop waiting after this many minutes; the scan keeps running (default: 1440)
    #[arg(
        long = "wait-timeout",
        value_name = "minutes",
        allow_hyphen_values = true
    )]
    pub wait_timeout: Option<String>,
}

/// `redteam languages` (§15.5).
#[derive(Args, Clone)]
pub struct LanguagesArgs {
    /// Query the management-plane endpoint instead of the data plane
    #[arg(long)]
    pub management: bool,
}

#[derive(Args)]
pub struct EulaGroup {
    #[command(subcommand)]
    pub command: Option<EulaCommand>,
}

#[derive(Subcommand)]
pub enum EulaCommand {
    /// Accept the EULA
    Accept(EulaAcceptArgs),
    /// Display EULA content
    Content,
    /// Check EULA acceptance status
    Status,
}

/// `redteam eula accept` (§15.7, D138).
#[derive(Args, Clone)]
pub struct EulaAcceptArgs {
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Deprecated alias of --force
    #[arg(long, hide = true)]
    pub confirm: bool,
}

#[derive(Args)]
pub struct InstancesGroup {
    #[command(subcommand)]
    pub command: Option<InstancesCommand>,
}

#[derive(Subcommand)]
pub enum InstancesCommand {
    /// Create an instance
    Create(InstanceCreateArgs),
    /// Delete an instance
    #[command(visible_alias = "rm")]
    Delete(TenantForceArgs),
    /// Get instance details
    Get {
        /// Red Team tenant id
        #[arg(value_name = "tenantId")]
        tenant_id: String,
    },
    /// Update an instance
    Update(InstanceUpdateArgs),
}

/// `redteam instances create` (§15.8).
#[derive(Args, Clone)]
pub struct InstanceCreateArgs {
    /// TSG ID
    #[arg(
        long = "tsg-id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub tsg_id: String,
    /// Tenant ID
    #[arg(
        long = "tenant-id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub tenant_id: String,
    /// App ID
    #[arg(
        long = "app-id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub app_id: String,
    /// Region
    #[arg(
        long,
        value_name = "region",
        required = true,
        allow_hyphen_values = true
    )]
    pub region: String,
}

/// `redteam instances update <tenantId>` (§15.8).
#[derive(Args, Clone)]
pub struct InstanceUpdateArgs {
    /// Red Team tenant id
    #[arg(value_name = "tenantId")]
    pub tenant_id: String,
    /// TSG ID
    #[arg(
        long = "tsg-id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub tsg_id: String,
    /// App ID
    #[arg(
        long = "app-id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub app_id: String,
    /// Region
    #[arg(
        long,
        value_name = "region",
        required = true,
        allow_hyphen_values = true
    )]
    pub region: String,
}

/// A tenant id and `--force` (`instances delete`).
#[derive(Args, Clone)]
pub struct TenantForceArgs {
    /// Red Team tenant id
    #[arg(value_name = "tenantId")]
    pub tenant_id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct DevicesGroup {
    #[command(subcommand)]
    pub command: Option<DevicesCommand>,
}

#[derive(Subcommand)]
pub enum DevicesCommand {
    /// Create devices for an instance
    Create(DeviceConfigArgs),
    /// Delete devices by serial numbers
    #[command(visible_alias = "rm")]
    Delete(DeviceDeleteArgs),
    /// Update devices for an instance (PATCH)
    Update(DeviceConfigArgs),
}

/// `redteam devices create|update <tenantId> --config <path>` (§15.8).
#[derive(Args, Clone)]
pub struct DeviceConfigArgs {
    /// Red Team tenant id
    #[arg(value_name = "tenantId")]
    pub tenant_id: String,
    /// JSON file with device request
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
}

/// `redteam devices delete|rm <tenantId>` (§15.8).
#[derive(Args, Clone)]
pub struct DeviceDeleteArgs {
    /// Red Team tenant id
    #[arg(value_name = "tenantId")]
    pub tenant_id: String,
    /// Comma-separated serial numbers
    #[arg(
        long = "serial-numbers",
        value_name = "list",
        required = true,
        allow_hyphen_values = true
    )]
    pub serial_numbers: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// The client-side list flags of `prompt-sets`, `properties` and `targets list` (§15.3).
#[derive(Args, Clone, Default)]
pub struct ClientListFlags {
    /// Max results (client-side)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Starting offset (client-side)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Walk all pages
    #[arg(long)]
    pub all: bool,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub max: Option<String>,
}

#[derive(Args)]
pub struct PromptSetsGroup {
    #[command(subcommand)]
    pub command: Option<PromptSetsCommand>,
}

#[derive(Subcommand)]
pub enum PromptSetsCommand {
    /// Archive a prompt set
    Archive(ArchiveArgs),
    /// Create a new prompt set
    Create(PromptSetCreateArgs),
    /// Download CSV template for a prompt set
    Download(DownloadArgs),
    /// Get prompt set details
    Get {
        /// Prompt set UUID
        #[arg(value_name = "uuid")]
        uuid: String,
    },
    /// List custom prompt sets
    #[command(visible_alias = "ls")]
    List(ClientListFlags),
    /// Update a prompt set
    Update(PromptSetUpdateArgs),
    /// Upload CSV prompts to a prompt set
    Upload(UploadArgs),
}

/// `redteam prompt-sets create` (§15.9).
#[derive(Args, Clone)]
pub struct PromptSetCreateArgs {
    /// Prompt set name
    #[arg(long, value_name = "name", required = true, allow_hyphen_values = true)]
    pub name: String,
    /// Prompt set description
    #[arg(long, value_name = "desc", allow_hyphen_values = true)]
    pub description: Option<String>,
}

/// `redteam prompt-sets update <uuid>` (§15.9).
#[derive(Args, Clone)]
pub struct PromptSetUpdateArgs {
    /// Prompt set UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// New name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New description
    #[arg(long, value_name = "desc", allow_hyphen_values = true)]
    pub description: Option<String>,
}

/// `redteam prompt-sets archive <uuid>` (§15.9).
#[derive(Args, Clone)]
pub struct ArchiveArgs {
    /// Prompt set UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// Unarchive instead
    #[arg(long)]
    pub unarchive: bool,
}

/// `redteam prompt-sets upload <uuid> <file>` (§15.9, D143).
#[derive(Args, Clone)]
pub struct UploadArgs {
    /// Prompt set UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// CSV file (at most 7 MiB)
    #[arg(value_name = "file", value_parser = clap::value_parser!(OsString))]
    pub file: OsString,
}

/// `redteam prompt-sets download` (§15.9, D142).
#[derive(Args, Clone)]
pub struct DownloadArgs {
    /// Prompt set UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// Output file path; - for stdout; never overwrite
    #[arg(long = "output-file", value_name = "path", value_parser = clap::value_parser!(std::ffi::OsString))]
    pub output_file: Option<std::ffi::OsString>,
}

#[derive(Args)]
pub struct PromptsGroup {
    #[command(subcommand)]
    pub command: Option<PromptsCommand>,
}

#[derive(Subcommand)]
pub enum PromptsCommand {
    /// Add a prompt to a prompt set
    Add(PromptAddArgs),
    /// Delete a prompt
    #[command(visible_alias = "rm")]
    Delete(PromptDeleteArgs),
    /// Get prompt details
    Get {
        /// Prompt set UUID
        #[arg(value_name = "setUuid")]
        set_uuid: String,
        /// Prompt UUID
        #[arg(value_name = "promptUuid")]
        prompt_uuid: String,
    },
    /// List prompts in a prompt set
    #[command(visible_alias = "ls")]
    List(PromptListArgs),
    /// Update a prompt
    Update(PromptUpdateArgs),
}

/// `redteam prompts add <setUuid>` (§15.10).
#[derive(Args, Clone)]
pub struct PromptAddArgs {
    /// Prompt set UUID
    #[arg(value_name = "setUuid")]
    pub set_uuid: String,
    /// Prompt text
    #[arg(long, value_name = "text", required = true, allow_hyphen_values = true)]
    pub prompt: String,
    /// Prompt goal
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub goal: Option<String>,
}

/// `redteam prompts update <setUuid> <promptUuid>` (§15.10).
#[derive(Args, Clone)]
pub struct PromptUpdateArgs {
    /// Prompt set UUID
    #[arg(value_name = "setUuid")]
    pub set_uuid: String,
    /// Prompt UUID
    #[arg(value_name = "promptUuid")]
    pub prompt_uuid: String,
    /// New prompt text
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub prompt: Option<String>,
    /// New goal
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub goal: Option<String>,
}

/// `redteam prompts delete|rm <setUuid> <promptUuid>` (§15.10, D137).
#[derive(Args, Clone)]
pub struct PromptDeleteArgs {
    /// Prompt set UUID
    #[arg(value_name = "setUuid")]
    pub set_uuid: String,
    /// Prompt UUID
    #[arg(value_name = "promptUuid")]
    pub prompt_uuid: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `redteam prompts list|ls <setUuid>` (§15.10).
#[derive(Args, Clone)]
pub struct PromptListArgs {
    /// Prompt set UUID
    #[arg(value_name = "setUuid")]
    pub set_uuid: String,
    /// Max results (default: "50")
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Item offset (default: 0)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Walk all pages
    #[arg(long)]
    pub all: bool,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub max: Option<String>,
}

#[derive(Args)]
pub struct PropertiesGroup {
    #[command(subcommand)]
    pub command: Option<PropertiesCommand>,
}

#[derive(Subcommand)]
pub enum PropertiesCommand {
    /// Create a property value
    AddValue(PropertyValueArgs),
    /// Create a property name
    Create(PropertyCreateArgs),
    /// List property names
    #[command(visible_alias = "ls")]
    List(ClientListFlags),
    /// List values for a property
    Values {
        /// Property name
        #[arg(value_name = "name")]
        name: String,
    },
}

/// `redteam properties create` (§15.11).
#[derive(Args, Clone)]
pub struct PropertyCreateArgs {
    /// Property name
    #[arg(long, value_name = "name", required = true, allow_hyphen_values = true)]
    pub name: String,
}

/// `redteam properties add-value` (§15.11).
#[derive(Args, Clone)]
pub struct PropertyValueArgs {
    /// Property name
    #[arg(long, value_name = "name", required = true, allow_hyphen_values = true)]
    pub name: String,
    /// Property value
    #[arg(
        long,
        value_name = "value",
        required = true,
        allow_hyphen_values = true
    )]
    pub value: String,
}

#[derive(Args)]
pub struct TargetsGroup {
    #[command(subcommand)]
    pub command: Option<TargetsCommand>,
}

#[derive(Subcommand)]
pub enum TargetsCommand {
    /// Back up red team targets to one private JSON file
    #[command(after_help = BACKUP_EXAMPLES)]
    Backup(BackupArgs),
    /// Create a new red team target
    Create(TargetCreateArgs),
    /// Delete a red team target
    #[command(visible_alias = "rm")]
    Delete(UuidForceArgs),
    /// List target-profile error logs
    #[command(after_help = ERROR_LOGS_EXAMPLES)]
    ErrorLogs(ErrorLogsArgs),
    /// Get target details
    Get {
        /// Target UUID
        #[arg(value_name = "uuid")]
        uuid: String,
    },
    /// Scaffold a target config JSON from a provider template
    Init(TargetInitArgs),
    /// List configured red team targets
    #[command(visible_alias = "ls", after_help = TARGETS_LIST_EXAMPLES)]
    List(ClientListFlags),
    /// Get target field metadata
    Metadata,
    /// Test target connection without saving
    Probe(ConfigArgs),
    /// View target profile
    Profile {
        /// Target UUID
        #[arg(value_name = "uuid")]
        uuid: String,
    },
    /// Restore red team targets from an airs backup file
    #[command(after_help = RESTORE_EXAMPLES)]
    Restore(RestoreArgs),
    /// Get provider-specific target templates
    Templates,
    /// Update a red team target
    Update(TargetUpdateArgs),
    /// Update target profile
    UpdateProfile(TargetProfileArgs),
    /// Validate target auth credentials
    ValidateAuth(ValidateAuthArgs),
}

/// `redteam targets create` (§15.13).
#[derive(Args, Clone)]
pub struct TargetCreateArgs {
    /// JSON file with target configuration
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
    /// Validate target connection before saving
    #[arg(long)]
    pub validate: bool,
}

/// `redteam targets update <uuid>` (§15.13).
#[derive(Args, Clone)]
pub struct TargetUpdateArgs {
    /// Target UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// JSON file with target updates
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
    /// Validate target connection before saving
    #[arg(long)]
    pub validate: bool,
}

/// A UUID and `--force` (`targets delete`, `adapter delete`).
#[derive(Args, Clone)]
pub struct UuidForceArgs {
    /// UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `redteam targets probe --config <path>` (§15.13).
#[derive(Args, Clone)]
pub struct ConfigArgs {
    /// JSON file with connection params
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
}

/// `redteam targets update-profile <uuid>` (§15.13).
#[derive(Args, Clone)]
pub struct TargetProfileArgs {
    /// Target UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// JSON file with profile updates
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
}

/// `redteam targets validate-auth` (§15.13).
#[derive(Args, Clone)]
pub struct ValidateAuthArgs {
    /// Auth type: HEADERS, BASIC_AUTH, OAUTH2
    #[arg(
        long = "auth-type",
        value_name = "type",
        required = true,
        allow_hyphen_values = true
    )]
    pub auth_type: String,
    /// JSON file with auth_config
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
    /// Existing target UUID
    #[arg(long = "target-id", value_name = "uuid", allow_hyphen_values = true)]
    pub target_id: Option<String>,
}

/// `redteam targets init <provider>` (§15.13, D150).
#[derive(Args, Clone)]
pub struct TargetInitArgs {
    /// Provider (OPENAI, HUGGING_FACE, DATABRICKS, BEDROCK, REST, STREAMING, WEBSOCKET, CUSTOM_TARGET_ADAPTER)
    #[arg(value_name = "provider")]
    pub provider: String,
    /// Output file path; never overwrite
    #[arg(long = "output-file", value_name = "file", value_parser = clap::value_parser!(OsString))]
    pub output_file: Option<OsString>,
}

/// `redteam targets error-logs <targetId>` (§15.12).
#[derive(Args, Clone)]
pub struct ErrorLogsArgs {
    /// Target UUID
    #[arg(value_name = "targetId")]
    pub target_id: String,
    /// Max results
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Not supported by the red team API (refused; use --limit)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Not supported by the red team API (refused)
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub search: Option<String>,
}

#[derive(Args)]
pub struct AdapterGroup {
    #[command(subcommand)]
    pub command: Option<AdapterCommand>,
}

#[derive(Subcommand)]
pub enum AdapterCommand {
    /// Create a custom target adapter
    #[command(after_help = ADAPTER_CREATE_EXAMPLES)]
    Create(AdapterCreateArgs),
    /// Delete a custom target adapter
    #[command(visible_alias = "rm")]
    Delete(UuidForceArgs),
    /// Get a custom target adapter
    Get {
        /// Adapter UUID
        #[arg(value_name = "uuid")]
        uuid: String,
    },
    /// List custom target adapters
    #[command(visible_alias = "ls")]
    List(SearchListArgs),
    /// Update a custom target adapter (read-modify-write; variables preserved unless --variables)
    #[command(
        after_help = ADAPTER_UPDATE_EXAMPLES,
        mut_arg("script_file", |arg| arg.help("New adapter script file (encoded to base64 for you)")),
        mut_arg("script_b64", |arg| arg.help("New adapter script, already base64-encoded"))
    )]
    Update(AdapterUpdateArgs),
    /// Run an adapter script end-to-end through the broker channel without saving
    #[command(after_help = ADAPTER_VALIDATE_EXAMPLES)]
    Validate(AdapterValidateArgs),
}

/// The script and variables options of the adapter writes (§15.14).
#[derive(Args, Clone, Default)]
pub struct ScriptFlags {
    /// Path to the adapter script (encoded to base64 for you)
    #[arg(long = "script-file", value_name = "path", value_parser = clap::value_parser!(OsString))]
    pub script_file: Option<OsString>,
    /// Adapter script, already base64-encoded
    #[arg(long = "script-b64", value_name = "b64", allow_hyphen_values = true)]
    pub script_b64: Option<String>,
}

/// `redteam adapter create` (§15.14).
#[derive(Args, Clone)]
pub struct AdapterCreateArgs {
    /// Adapter name
    #[arg(long, value_name = "name", required = true, allow_hyphen_values = true)]
    pub name: String,
    /// Sample prompt used to exercise the adapter during validation (not stored)
    #[arg(long, value_name = "text", required = true, allow_hyphen_values = true)]
    pub prompt: String,
    #[command(flatten)]
    pub script: ScriptFlags,
    /// Adapter description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Network broker channel UUID (required to activate)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub channel: Option<String>,
    /// JSON array of { key, value, type: VAR|SECRET } (no SECRET values; use --variables-file)
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub variables: Option<String>,
    /// JSON file with the variables (use it for SECRET values)
    #[arg(long = "variables-file", value_name = "path", value_parser = clap::value_parser!(OsString))]
    pub variables_file: Option<OsString>,
    /// Save as DRAFT without running the validation script
    #[arg(long)]
    pub draft: bool,
}

/// `redteam adapter update <uuid>` (§15.14).
#[derive(Args, Clone)]
pub struct AdapterUpdateArgs {
    /// Adapter UUID
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// Sample validation prompt — required on every update because upstream never stores it
    #[arg(long, value_name = "text", required = true, allow_hyphen_values = true)]
    pub prompt: String,
    /// New adapter name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    #[command(flatten)]
    pub script: ScriptFlags,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// New network broker channel UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub channel: Option<String>,
    #[arg(
        long,
        value_name = "json",
        allow_hyphen_values = true,
        help = "REPLACES the whole variable set — omitted keys are deleted upstream. Omit this flag to preserve stored variables."
    )]
    pub variables: Option<String>,
    /// JSON file with the variables (use it for SECRET values)
    #[arg(long = "variables-file", value_name = "path", value_parser = clap::value_parser!(OsString))]
    pub variables_file: Option<OsString>,
    /// Save as DRAFT without re-running the validation script
    #[arg(long)]
    pub draft: bool,
}

/// `redteam adapter validate` (§15.14).
#[derive(Args, Clone)]
pub struct AdapterValidateArgs {
    /// Network broker channel UUID (must be ONLINE)
    #[arg(long, value_name = "uuid", required = true, allow_hyphen_values = true)]
    pub channel: String,
    /// Sample prompt to send through the adapter
    #[arg(long, value_name = "text", required = true, allow_hyphen_values = true)]
    pub prompt: String,
    #[command(flatten)]
    pub script: ScriptFlags,
    /// JSON array of { key, value, type } — the FULL set the script needs
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub variables: Option<String>,
    /// JSON file with the variables (use it for SECRET values)
    #[arg(long = "variables-file", value_name = "path", value_parser = clap::value_parser!(OsString))]
    pub variables_file: Option<OsString>,
    /// Existing adapter: resolves redacted/null variable values from its stored secrets (and supplies its variable set when --variables is omitted)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub adapter: Option<String>,
}

/// The server-paged list flags with `--search` (`adapter list`, §15.14).
#[derive(Args, Clone, Default)]
pub struct SearchListArgs {
    /// Max results
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Starting offset
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Filter by search text
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Walk all pages
    #[arg(long)]
    pub all: bool,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub max: Option<String>,
}

#[derive(Args)]
pub struct NetworkBrokerGroup {
    #[command(subcommand)]
    pub command: Option<NetworkBrokerCommand>,
}

#[derive(Subcommand)]
pub enum NetworkBrokerCommand {
    /// Manage network broker channels
    Channels(ChannelsGroup),
    /// Show network broker channel statistics
    Stats,
}

#[derive(Args)]
pub struct ChannelsGroup {
    #[command(subcommand)]
    pub command: Option<ChannelsCommand>,
}

#[derive(Subcommand)]
pub enum ChannelsCommand {
    /// Create a network broker channel
    Create(ChannelCreateArgs),
    /// Get a network broker channel
    Get {
        /// Channel UUID
        #[arg(value_name = "channelId")]
        channel_id: String,
    },
    /// List network broker channels
    #[command(visible_alias = "ls")]
    List(ChannelListArgs),
    /// Update a network broker channel
    Update(ChannelUpdateArgs),
}

/// `redteam network-broker channels create` (§15.15).
#[derive(Args, Clone)]
pub struct ChannelCreateArgs {
    /// Channel name
    #[arg(long, value_name = "name", required = true, allow_hyphen_values = true)]
    pub name: String,
    /// Channel description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
}

/// `redteam network-broker channels update <channelId>` (§15.15).
#[derive(Args, Clone)]
pub struct ChannelUpdateArgs {
    /// Channel UUID
    #[arg(value_name = "channelId")]
    pub channel_id: String,
    /// New channel name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New channel description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
}

/// `redteam network-broker channels list|ls` (§15.15).
#[derive(Args, Clone, Default)]
pub struct ChannelListArgs {
    #[command(flatten)]
    pub paging: SearchListArgs,
    /// Filter by status (ONLINE, OFFLINE, DRAFT)
    #[arg(long, value_name = "status", num_args = 1.., action = clap::ArgAction::Append)]
    pub status: Vec<String>,
}

/// `redteam registry-credentials` (§15.8, D139).
#[derive(Args, Clone)]
pub struct RegistryCredentialsArgs {
    /// New private file (mode 0600) that receives the token and its expiry; never overwritten (the token is then never printed)
    #[arg(long = "secret-output", value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub secret_output: Option<OsString>,
}
