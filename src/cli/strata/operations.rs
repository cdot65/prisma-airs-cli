//! CLI definitions for `airs strata operations` (plus top-level shortcuts
//! `airs strata commit` and `airs strata jobs`).

use clap::{Args, Subcommand};

const OPS_EXAMPLES: &str = "Examples:
  $ airs strata commit --folder Texas --admin ops@example.com --description \"Deploy web rules\" --wait
  $ airs strata jobs list --limit 20 --output table
  $ airs strata operations local-config list --device 001234567890123
  $ airs strata operations device route-table --device 001234567890123 --wait";

#[derive(Args, Clone)]
#[command(after_help = OPS_EXAMPLES)]
pub struct OperationsGroup {
    #[command(subcommand)]
    pub command: Option<OperationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum OperationsCommand {
    /// Push candidate configuration changes to Strata Cloud Manager
    Commit(CommitArgs),
    /// List, inspect, and wait on Strata Cloud Manager jobs
    Jobs(JobsGroup),
    /// List and download local firewall configuration XML snapshots
    LocalConfig(LocalConfigGroup),
    /// Run live operational queries against 1-5 devices and inspect device job status
    Device(DeviceOpsGroup),
}

// ---------------------------------------------------------------------------
// commit
// ---------------------------------------------------------------------------

#[derive(Args, Clone, Debug)]
pub struct CommitArgs {
    /// Target folder(s) to push (repeatable or comma-separated; write `\,` for a comma inside a name and `\\` for a backslash)
    #[arg(long = "folder", value_name = "folder")]
    pub folders: Vec<String>,
    /// Commit description (1-255 characters)
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: String,
    /// Admin principal(s) whose candidate changes to include (repeatable or comma-separated; write `\,` for a comma inside a name and `\\` for a backslash; defaults to tenant mgmtClientId or "all")
    #[arg(long = "admin", value_name = "admin")]
    pub admins: Vec<String>,
    /// Wait for the commit job to finish (`status_str == "FIN"`)
    #[arg(long)]
    pub wait: bool,
    /// Maximum seconds to wait when `--wait` is set (default: 300)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Polling interval in seconds when `--wait` is set (default: 5)
    #[arg(long, value_name = "secs")]
    pub poll_interval: Option<String>,
}

// ---------------------------------------------------------------------------
// jobs
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct JobsGroup {
    #[command(subcommand)]
    pub command: Option<JobsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum JobsCommand {
    /// List configuration jobs
    List(JobsListArgs),
    /// Fetch status for a single job ID
    Get(JobIdArgs),
    /// Poll a job ID until it finishes (`status_str == "FIN"`); exits 1 when its result is not `OK`
    Wait(JobWaitArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct JobsListArgs {
    /// Maximum number of jobs to return (1-5000, default: 100)
    #[arg(long, value_name = "n")]
    pub limit: Option<String>,
    /// Number of jobs to skip (default: 0)
    #[arg(long, value_name = "n")]
    pub offset: Option<String>,
    /// Filter jobs by parent job ID
    #[arg(long, value_name = "id")]
    pub parent_id: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct JobIdArgs {
    /// Job ID
    #[arg(value_name = "job-id")]
    pub job_id: String,
}

#[derive(Args, Clone, Debug)]
pub struct JobWaitArgs {
    /// Job ID to wait for
    #[arg(value_name = "job-id")]
    pub job_id: String,
    /// Maximum seconds to wait (default: 300)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Polling interval in seconds (default: 5)
    #[arg(long, value_name = "secs")]
    pub poll_interval: Option<String>,
}

// ---------------------------------------------------------------------------
// local-config
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct LocalConfigGroup {
    #[command(subcommand)]
    pub command: Option<LocalConfigCommand>,
}

#[derive(Subcommand, Clone)]
pub enum LocalConfigCommand {
    /// List available local config XML versions for a device serial
    List(LocalConfigListArgs),
    /// Download a local config XML snapshot for a device serial and version
    Download(LocalConfigDownloadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct LocalConfigListArgs {
    /// Device serial number (14-15 ASCII digits)
    #[arg(long, value_name = "serial")]
    pub device: String,
}

#[derive(Args, Clone, Debug)]
pub struct LocalConfigDownloadArgs {
    /// Device serial number (14-15 ASCII digits)
    #[arg(long, value_name = "serial")]
    pub device: String,
    /// Local config version number/identifier
    #[arg(
        long = "config-version",
        visible_alias = "local-version",
        value_name = "version"
    )]
    pub config_version: String,
    /// Write XML output to a file instead of stdout
    #[arg(long, value_name = "path")]
    pub output_file: Option<String>,
    /// Overwrite an existing `--output-file`
    #[arg(long)]
    pub force: bool,
}

// ---------------------------------------------------------------------------
// device operations (7 live queries + job-status)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct DeviceOpsGroup {
    #[command(subcommand)]
    pub command: Option<DeviceOpsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DeviceOpsCommand {
    /// Query live routing table on 1-5 devices
    RouteTable(DeviceDispatchArgs),
    /// Query live FIB table on 1-5 devices
    FibTable(DeviceDispatchArgs),
    /// Query live DNS proxy status on 1-5 devices
    DnsProxy(DeviceDispatchArgs),
    /// Query live interface state on 1-5 devices
    #[command(visible_alias = "device-interfaces")]
    Interfaces(DeviceDispatchArgs),
    /// Query live security rules on 1-5 devices
    #[command(visible_alias = "device-rules")]
    Rules(DeviceDispatchArgs),
    /// Query live BGP policy export on 1-5 devices
    BgpPolicyExport(DeviceDispatchArgs),
    /// Query logging service forwarding status on 1-5 devices
    #[command(visible_alias = "logging-service-forwarding-status")]
    LoggingServiceStatus(DeviceDispatchArgs),
    /// Fetch or wait on a device operations job status
    JobStatus(DeviceJobStatusArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DeviceDispatchArgs {
    /// Target device serial number(s), 1-5 serials of 14-15 digits (repeatable or comma-separated)
    #[arg(long = "device", value_name = "serial")]
    pub devices: Vec<String>,
    /// Wait for the device operations job to reach `complete` or `failed`
    #[arg(long)]
    pub wait: bool,
    /// Maximum seconds to wait when `--wait` is set (default: 120)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Polling interval in seconds when `--wait` is set (default: 3)
    #[arg(long, value_name = "secs")]
    pub poll_interval: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct DeviceJobStatusArgs {
    /// Device operations job ID
    #[arg(value_name = "job-id")]
    pub job_id: String,
    /// Poll until the device job reaches `complete` or `failed`
    #[arg(long)]
    pub wait: bool,
    /// Maximum seconds to wait when `--wait` is set (default: 120)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Polling interval in seconds when `--wait` is set (default: 3)
    #[arg(long, value_name = "secs")]
    pub poll_interval: Option<String>,
}
