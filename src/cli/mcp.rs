//! Optional runtime MCP client (`airs mcp` and `airs runtime history|jobs|receipts|schedules|sync`) CLI definitions.

use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// The optional runtime MCP client (RUNTIME_MCP_CONTRACT §7; DESIGN §22.8, D350–D354).

/// `mcp` (§7.2).
#[derive(Args)]
pub struct McpGroup {
    #[command(subcommand)]
    pub command: Option<McpCommand>,
}

#[derive(Subcommand)]
pub enum McpCommand {
    /// Manage named connections in the selected tenant (no secrets)
    Connections(McpConnectionsGroup),
    /// Sign in to a connection (PKCE, loopback callback; the only interactive command on an ordinary connection)
    Login(McpLoginArgs),
    /// Remove the private session of a connection
    Logout(McpConnectionArg),
    /// Connections, sessions and unresolved operation receipts (local, no network)
    Status(McpStatusArgs),
    /// Approve another actor's lifecycle preview (admin connection; a fresh sign-in)
    Confirm(McpConfirmArgs),
}

#[derive(Args, Clone)]
pub struct McpConfirmArgs {
    /// The preview to approve (p1_…)
    #[arg(value_name = "PREVIEW_ID")]
    pub preview_id: String,
    /// The admin-role connection that signs the approval
    #[arg(long, value_name = "CONNECTION")]
    pub connection: String,
    /// The preview's parameter digest (default: the local preview record)
    #[arg(long, value_name = "SHA256")]
    pub digest: Option<String>,
    /// The preview's proof nonce (default: the local preview record)
    #[arg(long = "proof-nonce", value_name = "HEX")]
    pub proof_nonce: Option<String>,
    /// Open the sign-in URL in a browser (otherwise it is only printed)
    #[arg(long)]
    pub open: bool,
    /// Loopback callback port (0 picks a free port)
    #[arg(long, value_name = "N", default_value_t = 0)]
    pub port: u16,
}

#[derive(Args)]
pub struct McpConnectionsGroup {
    #[command(subcommand)]
    pub command: Option<McpConnectionsCommand>,
}

#[derive(Subcommand)]
pub enum McpConnectionsCommand {
    /// List the selected tenant's connections
    List,
    /// Add or replace a connection; the first write saves a private rollback snapshot
    Set(McpSetArgs),
    /// Remove a connection
    Remove(McpRemoveArgs),
}

#[derive(Args, Clone)]
pub struct McpConnectionArg {
    /// Connection name
    #[arg(value_name = "CONNECTION")]
    pub connection: String,
}

#[derive(Args, Clone)]
pub struct McpStatusArgs {
    /// Connection name (all when omitted)
    #[arg(value_name = "CONNECTION")]
    pub connection: Option<String>,
}

#[derive(Args, Clone)]
pub struct McpLoginArgs {
    /// Connection name
    #[arg(value_name = "CONNECTION")]
    pub connection: String,
    /// Open the authorization URL in a browser (otherwise it is only printed)
    #[arg(long)]
    pub open: bool,
    /// Loopback callback port (0 picks a free port)
    #[arg(long, value_name = "N", default_value_t = 0)]
    pub port: u16,
}

#[derive(Args, Clone)]
pub struct McpSetArgs {
    /// Connection name
    #[arg(value_name = "CONNECTION")]
    pub connection: String,
    /// Gateway MCP route (HTTPS; loopback HTTP only for tests)
    #[arg(long, value_name = "URL")]
    pub url: String,
    /// Public OAuth client ID (no secret)
    #[arg(long, value_name = "ID")]
    pub client_id: String,
    /// Expected public service tenant
    #[arg(long, value_name = "ID")]
    pub service_tenant: String,
    /// Expected TSG of the service's archive
    #[arg(long, value_name = "TSG")]
    pub expected_tsg: String,
    /// An origin discovery and sign-in may use (repeatable; must include the URL's)
    #[arg(long = "approved-origin", value_name = "ORIGIN", required = true)]
    pub approved_origin: Vec<String>,
    /// ordinary or admin
    #[arg(long, value_name = "ROLE", default_value = "ordinary")]
    pub role: String,
    /// Replace an existing connection (a new revision invalidates its session)
    #[arg(long)]
    pub replace: bool,
}

#[derive(Args, Clone)]
pub struct McpRemoveArgs {
    /// Connection name
    #[arg(value_name = "CONNECTION")]
    pub connection: String,
    /// Required: removing a connection cannot be undone
    #[arg(long, required = true)]
    pub force: bool,
}

/// The connection selector every service command requires (no fallback, §7.1).
#[derive(Args, Clone, Default)]
pub struct McpSelect {
    /// The optional MCP service connection (required)
    #[arg(long = "mcp", value_name = "CONNECTION")]
    pub mcp: Option<String>,
}

#[derive(Args)]
pub struct McpHistoryGroup {
    #[command(subcommand)]
    pub command: Option<McpHistoryCommand>,
}

#[derive(Subcommand)]
pub enum McpHistoryCommand {
    /// Archive presence, schema, last collection and gaps
    Status(McpSelect),
    /// Per-source traversed-as-of coverage for a range (at most 90 days)
    Coverage(McpCoverageArgs),
    /// Bounded aggregate summaries of a range (never raw payloads)
    Query(McpQueryArgs),
    /// Report versions on the service
    Reports(McpReportsArgs),
    /// Download a report version's files into a new private directory (hash-verified)
    Download(McpDownloadArgs),
    /// Import a logical transfer file (admin connection; staged and validated first)
    Import(McpImportArgs),
    /// Export the whole archive to a new private file (admin connection)
    Export(McpExportArgs),
    /// Preview (or execute) an examples-only prune
    Prune(McpPruneArgs),
    /// Preview (or execute) archive compaction
    Compact(McpLifecycleArgs),
    /// Preview (or execute) a backup (offline maintenance on the service)
    Backup(McpLifecycleArgs),
    /// Preview (or execute) archive recovery
    Recover(McpLifecycleArgs),
    /// Preview (or execute) a restore (offline maintenance on the service)
    Restore(McpRestoreArgs),
}

#[derive(Args, Clone)]
pub struct McpQueryArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// Range start (UTC, RFC 3339)
    #[arg(long, value_name = "UTC")]
    pub since: String,
    /// Range end (UTC, RFC 3339)
    #[arg(long, value_name = "UTC")]
    pub until: String,
    /// Limit to an application (repeatable)
    #[arg(long = "app-id", value_name = "ID")]
    pub app_id: Vec<String>,
    /// day, application, detector, verdict, action or profile (repeatable, at most 3)
    #[arg(long = "group-by", value_name = "KEY")]
    pub group_by: Vec<String>,
    /// At most this many rows (1-100)
    #[arg(long, value_name = "N")]
    pub max: Option<u64>,
}

#[derive(Args, Clone)]
pub struct McpReportsArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// Range start (UTC, RFC 3339; with --until)
    #[arg(long, value_name = "UTC")]
    pub since: Option<String>,
    /// Range end (UTC, RFC 3339)
    #[arg(long, value_name = "UTC")]
    pub until: Option<String>,
    /// daily, revision, manual or catch_up
    #[arg(long, value_name = "KIND")]
    pub kind: Option<String>,
    /// At most this many versions (1-50)
    #[arg(long, value_name = "N")]
    pub max: Option<u64>,
}

#[derive(Args, Clone)]
pub struct McpDownloadArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// The report version (v1_…); not `--version`, which prints the CLI version anywhere
    #[arg(long = "version-id", value_name = "VERSION_ID")]
    pub version: String,
    /// report.html, evidence.json or review.md (repeatable; default: all three)
    #[arg(long = "file", value_name = "NAME")]
    pub file: Vec<String>,
    /// A new private directory for the files (never overwritten)
    #[arg(long = "output-dir", value_name = "NEW_DIR")]
    pub output_dir: std::path::PathBuf,
}

#[derive(Args, Clone)]
pub struct McpImportArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// The logical transfer file to import
    #[arg(long, value_name = "PATH")]
    pub file: std::path::PathBuf,
    /// The TSG the file must belong to
    #[arg(long = "expect-tsg", value_name = "TSG")]
    pub expect_tsg: String,
    /// The environment the file must belong to (env1:…)
    #[arg(long = "expect-environment", value_name = "ENV_ID")]
    pub expect_environment: String,
    #[command(flatten)]
    pub sign_in: McpSignInArgs,
}

#[derive(Args, Clone)]
pub struct McpExportArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// A new private file for the export (never overwritten)
    #[arg(long, value_name = "NEW_PATH")]
    pub file: std::path::PathBuf,
    #[command(flatten)]
    pub sign_in: McpSignInArgs,
}

/// The fresh administrative sign-in of an admin connection (no session is kept).
#[derive(Args, Clone, Default)]
pub struct McpSignInArgs {
    /// Open the sign-in URL in a browser (otherwise it is only printed)
    #[arg(long)]
    pub open: bool,
    /// Loopback callback port (0 picks a free port)
    #[arg(long, value_name = "N", default_value_t = 0)]
    pub port: u16,
}

#[derive(Args, Clone)]
pub struct McpLifecycleArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// Execute this preview (admin connection, or with --approval on the previewing connection)
    #[arg(long, value_name = "PREVIEW_ID")]
    pub execute: Option<String>,
    /// The one-use approval of the preview (from 'airs mcp confirm')
    #[arg(long, value_name = "APPROVAL_ID", requires = "execute")]
    pub approval: Option<String>,
    /// With --execute: print the accepted job and exit once admission is durable
    #[arg(long)]
    pub no_wait: bool,
    #[command(flatten)]
    pub sign_in: McpSignInArgs,
}

#[derive(Args, Clone)]
pub struct McpPruneArgs {
    #[command(flatten)]
    pub lifecycle: McpLifecycleArgs,
    /// Prune examples of events before this instant (UTC, RFC 3339)
    #[arg(long, value_name = "UTC")]
    pub before: Option<String>,
    /// Limit to an application (repeatable)
    #[arg(long = "app-id", value_name = "ID")]
    pub app_id: Vec<String>,
    /// Remove only example excerpts (required in this version)
    #[arg(long)]
    pub examples_only: bool,
    /// Report versions whose artifacts to delete (not offered online in this version)
    #[arg(long = "delete-artifacts", value_name = "VERSION_ID", num_args = 1..)]
    pub delete_artifacts: Vec<String>,
}

#[derive(Args, Clone)]
pub struct McpRestoreArgs {
    #[command(flatten)]
    pub lifecycle: McpLifecycleArgs,
    /// The backup to restore
    #[arg(long, value_name = "BACKUP_ID")]
    pub backup: Option<String>,
}

#[derive(Args)]
pub struct McpReceiptsGroup {
    #[command(subcommand)]
    pub command: Option<McpReceiptsCommand>,
}

#[derive(Subcommand)]
pub enum McpReceiptsCommand {
    /// Retain the received results of an existing bulk-scan checkpoint (no AIRS calls)
    Upload(McpReceiptsUploadArgs),
}

#[derive(Args, Clone)]
pub struct McpReceiptsUploadArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// The bulk-scan state file (<job>.bulk-scan.json)
    #[arg(long = "from-bulk-state", value_name = "PATH")]
    pub from_bulk_state: std::path::PathBuf,
}

#[derive(Args, Clone)]
pub struct McpCoverageArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// Range start (UTC, RFC 3339); default: 24 hours before --until
    #[arg(long, value_name = "UTC")]
    pub since: Option<String>,
    /// Range end (UTC, RFC 3339); default: now
    #[arg(long, value_name = "UTC")]
    pub until: Option<String>,
    /// Limit to an application (repeatable)
    #[arg(long = "app-id", value_name = "ID")]
    pub app_id: Vec<String>,
}

#[derive(Args)]
pub struct McpJobsGroup {
    #[command(subcommand)]
    pub command: Option<McpJobsCommand>,
}

#[derive(Subcommand)]
pub enum McpJobsCommand {
    /// Your jobs on the service
    List(McpJobsListArgs),
    /// One of your jobs
    Get(McpJobArgs),
    /// Request cancellation of one of your jobs
    Cancel(McpJobArgs),
}

#[derive(Args, Clone)]
pub struct McpJobsListArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// Only jobs in this state (repeatable)
    #[arg(long = "state", value_name = "STATE")]
    pub state: Vec<String>,
    /// At most this many jobs (1-50)
    #[arg(long, value_name = "N")]
    pub max: Option<u64>,
}

#[derive(Args, Clone)]
pub struct McpJobArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// The job ID
    #[arg(value_name = "JOB_ID")]
    pub job_id: String,
}

#[derive(Args)]
pub struct McpSchedulesGroup {
    #[command(subcommand)]
    pub command: Option<McpSchedulesCommand>,
}

#[derive(Subcommand)]
pub enum McpSchedulesCommand {
    /// Schedules, last completed slots and backlog
    List(McpSelect),
    /// Enable or re-time a schedule from an explicit effective time
    Set(McpScheduleSetArgs),
    /// Stop a schedule from an explicit effective time (history is kept)
    Disable(McpScheduleDisableArgs),
}

#[derive(Args, Clone)]
pub struct McpScheduleSetArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// collection, daily_report or daily_enrichment
    #[arg(long, value_name = "KIND")]
    pub kind: String,
    /// true or false
    #[arg(long, value_name = "BOOL")]
    pub enabled: String,
    /// When the change takes effect (UTC, RFC 3339)
    #[arg(long, value_name = "UTC")]
    pub effective_at: String,
    /// Collection interval (5-60, dividing an hour)
    #[arg(long, value_name = "N")]
    pub interval_minutes: Option<i64>,
}

#[derive(Args, Clone)]
pub struct McpScheduleDisableArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// The schedule ID
    #[arg(value_name = "SCHEDULE_ID")]
    pub schedule_id: String,
    /// When the disable takes effect (UTC, RFC 3339)
    #[arg(long, value_name = "UTC")]
    pub effective_at: String,
}

#[derive(Args, Clone)]
pub struct McpSyncArgs {
    #[command(flatten)]
    pub select: McpSelect,
    /// Backfill range start (UTC, RFC 3339; with --until and --backfill)
    #[arg(long, value_name = "UTC")]
    pub since: Option<String>,
    /// Backfill range end (UTC, RFC 3339)
    #[arg(long, value_name = "UTC")]
    pub until: Option<String>,
    /// An explicit historical backfill of --since..--until
    #[arg(long)]
    pub backfill: bool,
    /// Limit to an application (repeatable)
    #[arg(long = "app-id", value_name = "ID")]
    pub app_id: Vec<String>,
    /// Print the job and exit once admission is durable
    #[arg(long, conflicts_with = "wait")]
    pub no_wait: bool,
    /// Wait for the job to finish (the default)
    #[arg(long)]
    pub wait: bool,
    /// Wait at most this many seconds (1-3600)
    #[arg(long, value_name = "S", default_value_t = 600)]
    pub timeout: u64,
}
