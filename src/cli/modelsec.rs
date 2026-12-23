//! `airs model-security` CLI definitions.

use super::redteam::ConfigArgs;
use clap::{Args, Subcommand};
use std::ffi::OsString;

/// `model-security` (DESIGN §17.2). Subcommands are in TypeScript's sorted order.
#[derive(Args)]
pub struct ModelSecGroup {
    #[command(subcommand)]
    pub command: Option<ModelSecCommand>,
}

#[derive(Subcommand)]
pub enum ModelSecCommand {
    // The four supply chain groups moved to `airs supplychain` in 9.9.0 (DESIGN §25); they
    // work unchanged, hidden, until 10.0.
    /// Manage supply chain artifact trust overrides (deprecated: use 'airs supplychain overrides'; removed in 10.0)
    #[command(hide = true)]
    ArtifactOverrides(MsArtifactOverridesGroup),
    /// Manage supply chain artifact scans (deprecated: use 'airs supplychain skills'; removed in 10.0)
    #[command(hide = true)]
    ArtifactScans(MsArtifactScansGroup),
    /// Browse scanned supply chain artifacts (deprecated: use 'airs supplychain skills inventory'; removed in 10.0)
    #[command(hide = true)]
    Artifacts(MsArtifactsGroup),
    /// Manage security groups
    Groups(MsGroupsGroup),
    /// Install the model-security-client Python package from AIRS PyPI
    Install(MsInstallArgs),
    /// Manage scan labels
    Labels(MsLabelsGroup),
    /// Browse the scanned model catalog (read-only)
    Models(MsModelsGroup),
    /// Get PyPI authentication URL for Google Artifact Registry
    PypiAuth(MsPypiAuthArgs),
    /// Manage rule instances in groups
    RuleInstances(MsRuleInstancesGroup),
    /// Browse security rules
    Rules(MsRulesGroup),
    /// Model security scan operations
    Scans(MsScansGroup),
    /// Manage supply chain security groups and their rule instances (deprecated: use 'airs supplychain groups'; removed in 10.0)
    #[command(visible_alias = "scsg", hide = true)]
    SupplyChainGroups(MsSupplyChainGroupsGroup),
}

#[derive(Args)]
pub struct MsGroupsGroup {
    #[command(subcommand)]
    pub command: Option<MsGroupsCommand>,
}

#[derive(Subcommand)]
pub enum MsGroupsCommand {
    /// Create a security group
    Create(MsGroupCreateArgs),
    /// Delete a security group
    #[command(visible_alias = "rm")]
    Delete(MsForceUuidArgs),
    /// Get security group details
    Get(MsUuidArgs),
    /// List security groups
    #[command(visible_alias = "ls")]
    List(MsGroupListArgs),
    /// Update a security group
    Update(MsGroupUpdateArgs),
}

#[derive(Args)]
pub struct MsRulesGroup {
    #[command(subcommand)]
    pub command: Option<MsRulesCommand>,
}

#[derive(Subcommand)]
pub enum MsRulesCommand {
    /// Get security rule details
    Get(MsUuidArgs),
    /// List available security rules
    #[command(visible_alias = "ls")]
    List(MsRuleListArgs),
}

#[derive(Args)]
pub struct MsRuleInstancesGroup {
    #[command(subcommand)]
    pub command: Option<MsRuleInstancesCommand>,
}

#[derive(Subcommand)]
pub enum MsRuleInstancesCommand {
    /// Get rule instance details
    Get(MsRuleInstanceArgs),
    /// List rule instances in a security group
    #[command(visible_alias = "ls")]
    List(MsRuleInstanceListArgs),
    /// Update a rule instance
    Update(MsRuleInstanceUpdateArgs),
}

#[derive(Args)]
pub struct MsScansGroup {
    #[command(subcommand)]
    pub command: Option<MsScansCommand>,
}

#[derive(Subcommand)]
pub enum MsScansCommand {
    /// Create a model security scan
    Create(MsScanCreateArgs),
    /// Get evaluation details
    Evaluation(MsUuidArgs),
    /// List rule evaluations for a scan
    Evaluations(MsScanPagedArgs),
    /// List scanned files
    Files(MsScanFilesArgs),
    /// Get scan details
    Get(MsUuidArgs),
    /// List model security scans
    #[command(visible_alias = "ls", after_help = MS_SCANS_LIST_EXAMPLES)]
    List(MsScanListArgs),
    /// Get violation details
    Violation(MsUuidArgs),
    /// List violations for a scan
    Violations(MsScanPagedArgs),
}

#[derive(Args)]
pub struct MsModelsGroup {
    #[command(subcommand)]
    pub command: Option<MsModelsCommand>,
}

#[derive(Subcommand)]
pub enum MsModelsCommand {
    /// List files in a model version
    Files(MsModelFilesArgs),
    /// Get a model by UUID
    Get(MsUuidArgs),
    /// List models in the catalog
    #[command(visible_alias = "ls", after_help = MS_MODELS_LIST_EXAMPLES)]
    List(MsModelListArgs),
    /// Get a model version by UUID
    Version(MsUuidArgs),
    /// List versions of a model
    Versions(MsModelVersionsArgs),
}

#[derive(Args)]
pub struct MsLabelsGroup {
    #[command(subcommand)]
    pub command: Option<MsLabelsCommand>,
}

#[derive(Subcommand)]
pub enum MsLabelsCommand {
    /// Add labels to a scan
    Add(MsLabelsAddArgs),
    /// Delete labels from a scan by key
    #[command(visible_alias = "rm")]
    Delete(MsLabelsDeleteArgs),
    /// List available label keys
    Keys(MsLabelKeysArgs),
    /// Replace all labels on a scan
    Set(MsLabelsSetArgs),
    /// List values for a label key
    Values(MsLabelValuesArgs),
}

const MS_SCANS_LIST_EXAMPLES: &str = "Examples:
  $ airs model-security scans list
  $ airs model-security scans list --eval-outcome MALICIOUS --limit 10
  $ airs model-security scans list --output json";

const MS_MODELS_LIST_EXAMPLES: &str = "Examples:
  $ airs model-security models list";

/// A model-security command whose one argument is a UUID (checked during planning, §17.3).
#[derive(Args, Clone)]
pub struct MsUuidArgs {
    #[arg(value_name = "uuid")]
    pub uuid: String,
}

/// `groups create --config <path>` (§17.8); the file is read after the debug log and
/// before the tenant (D188).
#[derive(Args, Clone)]
pub struct MsGroupCreateArgs {
    /// JSON file with group configuration
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
}

/// `scans create --config <path>` (§17.10).
#[derive(Args, Clone)]
pub struct MsScanCreateArgs {
    /// JSON file with scan configuration
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
}

/// `groups delete|rm <uuid> [--force]` (§17.8).
#[derive(Args, Clone)]
pub struct MsForceUuidArgs {
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `groups update <uuid> [--name] [--description]` (§17.8).
#[derive(Args, Clone)]
pub struct MsGroupUpdateArgs {
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// New name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New description
    #[arg(long, value_name = "desc", allow_hyphen_values = true)]
    pub description: Option<String>,
}

/// `rule-instances update <groupUuid> <instanceUuid> --config <path>` (§17.9).
#[derive(Args, Clone)]
pub struct MsRuleInstanceUpdateArgs {
    #[arg(value_name = "groupUuid")]
    pub group_uuid: String,
    #[arg(value_name = "instanceUuid")]
    pub instance_uuid: String,
    /// JSON file with rule instance updates
    #[arg(long, value_name = "path", required = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
}

/// `labels add <scanUuid> --labels <json>` (§17.11).
#[derive(Args, Clone)]
pub struct MsLabelsAddArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    /// JSON array of {key, value} labels
    #[arg(long, value_name = "json", required = true, allow_hyphen_values = true)]
    pub labels: String,
}

/// `labels set <scanUuid> --labels <json> [--force]` (§17.11).
#[derive(Args, Clone)]
pub struct MsLabelsSetArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    /// JSON array of {key, value} labels
    #[arg(long, value_name = "json", required = true, allow_hyphen_values = true)]
    pub labels: String,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `pypi-auth [--url-file <path>]` (§17.12): the credential-bearing URL is printed only
/// in its withheld form; `--url-file` is the one channel for the full URL (D194).
#[derive(Args, Clone)]
pub struct MsPypiAuthArgs {
    /// New private file (mode 0600) that receives the full index URL, credential included; never overwritten
    #[arg(long, value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub url_file: Option<OsString>,
}

/// `install [--extras <type>] [--dir <path>] [--dry-run] [--fetch-uv]` (§17.13, uv only,
/// D195).
#[derive(Args, Clone)]
pub struct MsInstallArgs {
    /// Directory to create the project in (default: "model-security")
    #[arg(long, value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub dir: Option<OsString>,
    /// Print the commands without executing
    #[arg(long)]
    pub dry_run: bool,
    /// Source type extras to install (all, aws, gcp, azure, artifactory, gitlab) (default: "all")
    #[arg(long, value_name = "type", allow_hyphen_values = true)]
    pub extras: Option<String>,
    /// Download uv 0.12.17 (SHA-256 verified) into the airs-cli tools directory and use it
    #[arg(long)]
    pub fetch_uv: bool,
}

/// `labels delete|rm <scanUuid> --keys <keys> [--force]` (§17.11).
#[derive(Args, Clone)]
pub struct MsLabelsDeleteArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    /// Comma-separated label keys to delete
    #[arg(long, value_name = "keys", required = true, allow_hyphen_values = true)]
    pub keys: String,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// The read-contract flags TypeScript adds to `groups`, `rules`, `rule-instances` and
/// `scans list` (§17.2); values are validated during planning.
#[derive(Args, Clone, Default)]
pub struct MsListFlags {
    /// Max results (default: "20")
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

/// The flags of the scan sub-lists and the label lists: TypeScript's `--limit` plus the
/// Rust-only `--offset`, `--all` and `--max` (D183).
#[derive(Args, Clone, Default)]
pub struct MsSubListFlags {
    /// Max results (default: "20")
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Item offset
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Walk all pages
    #[arg(long)]
    pub all: bool,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub max: Option<String>,
}

/// The flags of the model lists (no defaults, TS); `--all` and `--max` are Rust-only on
/// `versions` and `files` (D183).
#[derive(Args, Clone, Default)]
pub struct MsModelListFlags {
    /// Max results
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Starting offset
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Walk all pages
    #[arg(long)]
    pub all: bool,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub max: Option<String>,
}

/// `model-security groups list|ls`.
#[derive(Args, Clone)]
pub struct MsGroupListArgs {
    /// Filter by source types (comma-separated)
    #[arg(
        long = "source-types",
        value_name = "types",
        allow_hyphen_values = true
    )]
    pub source_types: Option<String>,
    /// Search by name or UUID
    #[arg(long, value_name = "query", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Sort field (created_at, updated_at)
    #[arg(long = "sort-field", value_name = "field", allow_hyphen_values = true)]
    pub sort_field: Option<String>,
    /// Sort direction (asc, desc)
    #[arg(long = "sort-dir", value_name = "dir", allow_hyphen_values = true)]
    pub sort_dir: Option<String>,
    /// Filter by enabled rule UUIDs (comma-separated)
    #[arg(
        long = "enabled-rules",
        value_name = "uuids",
        allow_hyphen_values = true
    )]
    pub enabled_rules: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

/// `model-security rules list|ls`.
#[derive(Args, Clone)]
pub struct MsRuleListArgs {
    /// Filter by artifact type (e.g. MODEL, SKILL)
    #[arg(
        long = "artifact-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub artifact_type: Option<String>,
    /// Filter by source type
    #[arg(long = "source-type", value_name = "type", allow_hyphen_values = true)]
    pub source_type: Option<String>,
    /// Search by name or UUID
    #[arg(long, value_name = "query", allow_hyphen_values = true)]
    pub search: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

/// `model-security rule-instances get <groupUuid> <instanceUuid>`.
#[derive(Args, Clone)]
pub struct MsRuleInstanceArgs {
    #[arg(value_name = "groupUuid")]
    pub group_uuid: String,
    #[arg(value_name = "instanceUuid")]
    pub instance_uuid: String,
}

/// `model-security rule-instances list|ls <groupUuid>` (every paging flag honoured, D183).
#[derive(Args, Clone)]
pub struct MsRuleInstanceListArgs {
    #[arg(value_name = "groupUuid")]
    pub group_uuid: String,
    /// Filter by security rule UUID
    #[arg(
        long = "security-rule-uuid",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub security_rule_uuid: Option<String>,
    /// Filter by state (DISABLED, ALLOWING, BLOCKING)
    #[arg(long, value_name = "state", allow_hyphen_values = true)]
    pub state: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

/// `model-security scans list|ls`.
#[derive(Args, Clone)]
pub struct MsScanListArgs {
    /// Filter scans by model UUID
    #[arg(long = "model-uuid", value_name = "uuid", allow_hyphen_values = true)]
    pub model_uuid: Option<String>,
    /// Filter scans by model version UUID
    #[arg(
        long = "model-version",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub model_version: Option<String>,
    /// Filter scans by supply chain security group UUID
    #[arg(
        long = "supply-chain-group",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub supply_chain_group: Option<String>,
    /// Creation time start (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub start: Option<String>,
    /// Creation time end (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Filter by eval outcome
    #[arg(
        long = "eval-outcome",
        value_name = "outcome",
        allow_hyphen_values = true
    )]
    pub eval_outcome: Option<String>,
    /// Filter by source type
    #[arg(long = "source-type", value_name = "type", allow_hyphen_values = true)]
    pub source_type: Option<String>,
    /// Filter by scan origin
    #[arg(
        long = "scan-origin",
        value_name = "origin",
        allow_hyphen_values = true
    )]
    pub scan_origin: Option<String>,
    /// Search scans
    #[arg(long, value_name = "query", allow_hyphen_values = true)]
    pub search: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

/// `model-security scans evaluations|violations <scanUuid>`.
#[derive(Args, Clone)]
pub struct MsScanPagedArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    #[command(flatten)]
    pub paging: MsSubListFlags,
}

/// `model-security scans files <scanUuid>`.
#[derive(Args, Clone)]
pub struct MsScanFilesArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    /// Filter by file type
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub file_type: Option<String>,
    /// Filter by result
    #[arg(long, value_name = "result", allow_hyphen_values = true)]
    pub result: Option<String>,
    #[command(flatten)]
    pub paging: MsSubListFlags,
}

/// `model-security models list|ls`.
#[derive(Args, Clone)]
pub struct MsModelListArgs {
    /// Creation time start (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub start: Option<String>,
    /// Creation time end (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Filter by search text
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Filter by model UUID or name
    #[arg(long = "search-query", value_name = "text", allow_hyphen_values = true)]
    pub search_query: Option<String>,
    /// Sort field: created_at, updated_at
    #[arg(long = "sort-field", value_name = "field", allow_hyphen_values = true)]
    pub sort_field: Option<String>,
    /// Sort order: asc, desc
    #[arg(long = "sort-order", value_name = "order", allow_hyphen_values = true)]
    pub sort_order: Option<String>,
    #[command(flatten)]
    pub paging: MsModelListFlags,
}

/// `model-security models versions <modelUuid>`.
#[derive(Args, Clone)]
pub struct MsModelVersionsArgs {
    #[arg(value_name = "modelUuid")]
    pub model_uuid: String,
    /// Sort order: asc, desc
    #[arg(long = "sort-order", value_name = "order", allow_hyphen_values = true)]
    pub sort_order: Option<String>,
    #[command(flatten)]
    pub paging: MsModelListFlags,
}

/// `model-security models files <modelVersionUuid>`.
#[derive(Args, Clone)]
pub struct MsModelFilesArgs {
    #[arg(value_name = "modelVersionUuid")]
    pub model_version_uuid: String,
    #[command(flatten)]
    pub paging: MsModelListFlags,
}

/// `model-security labels keys`.
#[derive(Args, Clone)]
pub struct MsLabelKeysArgs {
    #[command(flatten)]
    pub paging: MsSubListFlags,
}

/// `model-security labels values <key>`.
#[derive(Args, Clone)]
pub struct MsLabelValuesArgs {
    #[arg(value_name = "key")]
    pub key: String,
    #[command(flatten)]
    pub paging: MsSubListFlags,
}

// ---------------------------------------------------------------------------
// Model Security supply chain groups (`scm-sdk 0.3.0`)
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct MsArtifactScansGroup {
    #[command(subcommand)]
    pub command: Option<MsArtifactScansCommand>,
}

#[derive(Subcommand)]
pub enum MsArtifactScansCommand {
    /// Start an artifact scan from a JSON config file
    Create(ConfigArgs),
    /// List rule evaluations for an artifact scan
    Evaluations(MsArtifactScanEvaluationsArgs),
    /// Get an artifact scan by UUID
    Get(MsUuidArgs),
    /// List artifact scans
    #[command(visible_alias = "ls")]
    List(MsArtifactScanListArgs),
    /// Look up or register an artifact scan by content fingerprint
    Lookup(MsArtifactScanLookupArgs),
    /// Request an artifact upload URL
    UploadUrl,
    /// List rule violations for an artifact scan
    Violations(MsArtifactScanViolationsArgs),
}

#[derive(Args, Clone)]
pub struct MsArtifactScanListArgs {
    /// Filter by artifact types (repeatable, e.g. SKILL)
    #[arg(
        long = "artifact-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub artifact_type: Vec<String>,
    /// Creation time end (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Filter by SHA-256 content fingerprint
    #[arg(long, value_name = "sha256", allow_hyphen_values = true)]
    pub fingerprint: Option<String>,
    /// Filter by parent scan UUID
    #[arg(long = "parent-uuid", value_name = "uuid", allow_hyphen_values = true)]
    pub parent_uuid: Option<String>,
    /// Search query
    #[arg(long, value_name = "query", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Sort field
    #[arg(long = "sort-field", value_name = "field", allow_hyphen_values = true)]
    pub sort_field: Option<String>,
    /// Sort order (asc, desc)
    #[arg(long = "sort-order", value_name = "order", allow_hyphen_values = true)]
    pub sort_order: Option<String>,
    /// Creation time start (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub start: Option<String>,
    /// Filter by scan statuses (repeatable)
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Vec<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

#[derive(Args, Clone)]
pub struct MsArtifactScanLookupArgs {
    /// How the scan was started: UI, SDK, CI_CD, API (a label; default: API)
    #[arg(long, value_name = "channel", allow_hyphen_values = true)]
    pub channel: Option<String>,
    /// JSON request file (mutually exclusive with lookup flags)
    #[arg(long, value_name = "file", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub config: Option<OsString>,
    /// SHA-256 artifact content fingerprint
    #[arg(long, value_name = "sha256", allow_hyphen_values = true)]
    pub fingerprint: Option<String>,
    /// Supply chain security group UUID
    #[arg(long = "scsg-uuid", value_name = "uuid", allow_hyphen_values = true)]
    pub scsg_uuid: Option<String>,
}

#[derive(Args, Clone)]
pub struct MsArtifactScanEvaluationsArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    /// Filter by evaluation result (e.g. PASSED, FAILED)
    #[arg(long, value_name = "result", allow_hyphen_values = true)]
    pub result: Option<String>,
    /// Filter by rule instance UUID
    #[arg(
        long = "rule-instance-uuid",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub rule_instance_uuid: Option<String>,
    /// Sort field
    #[arg(long = "sort-field", value_name = "field", allow_hyphen_values = true)]
    pub sort_field: Option<String>,
    /// Sort order (asc, desc)
    #[arg(long = "sort-order", value_name = "order", allow_hyphen_values = true)]
    pub sort_order: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

#[derive(Args, Clone)]
pub struct MsArtifactScanViolationsArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    #[command(flatten)]
    pub paging: MsListFlags,
}

#[derive(Args)]
pub struct MsArtifactsGroup {
    #[command(subcommand)]
    pub command: Option<MsArtifactsCommand>,
}

#[derive(Subcommand)]
pub enum MsArtifactsCommand {
    /// Get a scanned artifact by UUID
    Get(MsUuidArgs),
    /// List scanned artifacts of one artifact type
    #[command(visible_alias = "ls")]
    List(Box<MsArtifactListArgs>),
}

#[derive(Args, Clone)]
pub struct MsArtifactListArgs {
    /// Artifact type to list (required, e.g. SKILL)
    #[arg(
        long = "artifact-type",
        value_name = "type",
        required = true,
        allow_hyphen_values = true
    )]
    pub artifact_type: String,
    /// Filter by latest version channels (repeatable)
    #[arg(long, value_name = "channel", allow_hyphen_values = true)]
    pub channel: Vec<String>,
    /// Creation time end (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Filter by content fingerprint
    #[arg(long, value_name = "sha256", allow_hyphen_values = true)]
    pub fingerprint: Option<String>,
    /// Filter by latest version outcomes (repeatable)
    #[arg(long, value_name = "outcome", allow_hyphen_values = true)]
    pub outcome: Vec<String>,
    /// Search query
    #[arg(long, value_name = "query", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Sort field
    #[arg(long = "sort-field", value_name = "field", allow_hyphen_values = true)]
    pub sort_field: Option<String>,
    /// Sort order (asc, desc)
    #[arg(long = "sort-order", value_name = "order", allow_hyphen_values = true)]
    pub sort_order: Option<String>,
    /// Filter by latest version source types (repeatable)
    #[arg(long = "source-type", value_name = "type", allow_hyphen_values = true)]
    pub source_type: Vec<String>,
    /// Creation time start (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub start: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

#[derive(Args)]
pub struct MsSupplyChainGroupsGroup {
    #[command(subcommand)]
    pub command: Option<MsSupplyChainGroupsCommand>,
}

#[derive(Subcommand)]
pub enum MsSupplyChainGroupsCommand {
    /// Create a supply chain security group
    #[command(after_help = SCSG_CREATE_NOTE)]
    Create(MsScsgCreateArgs),
    /// Delete a supply chain security group
    #[command(visible_alias = "rm")]
    Delete(MsForceUuidArgs),
    /// Get a supply chain security group by UUID
    Get(MsUuidArgs),
    /// List supply chain security groups
    #[command(visible_alias = "ls")]
    List(MsScsgListArgs),
    /// Manage rule instances inside a supply chain security group
    RuleInstances(MsScsgRuleInstancesGroup),
    /// Update a supply chain security group
    Update(MsScsgUpdateArgs),
}

#[derive(Args, Clone)]
pub struct MsScsgListArgs {
    /// Search query
    #[arg(long, value_name = "query", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Sort direction (asc, desc)
    #[arg(long = "sort-dir", value_name = "dir", allow_hyphen_values = true)]
    pub sort_dir: Option<String>,
    /// Sort field (created_at, updated_at)
    #[arg(long = "sort-field", value_name = "field", allow_hyphen_values = true)]
    pub sort_field: Option<String>,
    /// Filter by source types (repeatable)
    #[arg(long = "source-type", value_name = "type", allow_hyphen_values = true)]
    pub source_type: Vec<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

#[derive(Args, Clone)]
pub struct MsScsgCreateArgs {
    /// JSON config file for the group (mutually exclusive with --name/--description)
    #[arg(long, value_name = "file", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub config: Option<OsString>,
    /// Group description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
}

const SCSG_CREATE_NOTE: &str =
    "The API requires a child group, which only --config can give. For skills:
  {\"name\": \"Agent skills\", \"skill_security_groups\": [{\"source_type\": \"LOCAL\"}]}";

#[derive(Args, Clone)]
pub struct MsScsgUpdateArgs {
    #[arg(value_name = "uuid")]
    pub uuid: String,
    /// JSON patch file for the group (mutually exclusive with --name/--description)
    #[arg(long, value_name = "file", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub config: Option<OsString>,
    /// New group description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// New group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
}

#[derive(Args)]
pub struct MsScsgRuleInstancesGroup {
    #[command(subcommand)]
    pub command: Option<MsScsgRuleInstancesCommand>,
}

#[derive(Subcommand)]
pub enum MsScsgRuleInstancesCommand {
    /// Get one rule instance in a supply chain security group
    Get(MsRuleInstanceArgs),
    /// List rule instances in a supply chain security group
    #[command(visible_alias = "ls")]
    List(MsScsgRuleInstanceListArgs),
    /// Bulk update rule instances in a supply chain security group from a JSON file
    Update(MsScsgRuleInstanceUpdateArgs),
}

#[derive(Args, Clone)]
pub struct MsScsgRuleInstanceListArgs {
    #[arg(value_name = "groupUuid")]
    pub group_uuid: String,
    /// Filter by artifact type (e.g. MODEL, SKILL)
    #[arg(
        long = "artifact-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub artifact_type: Option<String>,
    /// Filter by custom rule flag (true or false)
    #[arg(long = "is-custom", value_name = "bool", allow_hyphen_values = true)]
    pub is_custom: Option<String>,
    /// Filter by security rule UUID
    #[arg(
        long = "security-rule-uuid",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub security_rule_uuid: Option<String>,
    /// Filter by state (DISABLED, ALLOWING, BLOCKING)
    #[arg(long, value_name = "state", allow_hyphen_values = true)]
    pub state: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

#[derive(Args, Clone)]
pub struct MsScsgRuleInstanceUpdateArgs {
    #[arg(value_name = "groupUuid")]
    pub group_uuid: String,
    /// JSON file containing bulk rule instance updates (`{"rule_instances": {...}}`)
    #[arg(long, value_name = "file", required = true, allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub config: OsString,
}

#[derive(Args)]
pub struct MsArtifactOverridesGroup {
    #[command(subcommand)]
    pub command: Option<MsArtifactOverridesCommand>,
}

#[derive(Subcommand)]
pub enum MsArtifactOverridesCommand {
    /// Record an artifact trust override
    Create(MsArtifactOverrideCreateArgs),
    /// Delete an artifact trust override
    #[command(visible_alias = "rm")]
    Delete(MsForceUuidArgs),
    /// Get an artifact trust override by UUID
    Get(MsUuidArgs),
    /// List artifact trust overrides
    #[command(visible_alias = "ls")]
    List(MsArtifactOverrideListArgs),
}

#[derive(Args, Clone)]
pub struct MsArtifactOverrideListArgs {
    /// Filter by artifact name
    #[arg(
        long = "artifact-name",
        value_name = "name",
        allow_hyphen_values = true
    )]
    pub artifact_name: Option<String>,
    /// Filter by artifact type (e.g. MODEL, SKILL)
    #[arg(
        long = "artifact-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub artifact_type: Option<String>,
    /// Filter by content fingerprint
    #[arg(long, value_name = "sha256", allow_hyphen_values = true)]
    pub fingerprint: Option<String>,
    /// Free-text search query
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub query: Option<String>,
    /// Sort direction (asc, desc)
    #[arg(long = "sort-dir", value_name = "dir", allow_hyphen_values = true)]
    pub sort_dir: Option<String>,
    /// Sort field
    #[arg(long = "sort-field", value_name = "field", allow_hyphen_values = true)]
    pub sort_field: Option<String>,
    /// Filter by approver
    #[arg(long = "trusted-by", value_name = "user", allow_hyphen_values = true)]
    pub trusted_by: Option<String>,
    #[command(flatten)]
    pub paging: MsListFlags,
}

#[derive(Args, Clone)]
pub struct MsArtifactOverrideCreateArgs {
    /// Artifact name
    #[arg(
        long = "artifact-name",
        value_name = "name",
        allow_hyphen_values = true
    )]
    pub artifact_name: Option<String>,
    /// Artifact type: SKILL
    #[arg(
        long = "artifact-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub artifact_type: Option<String>,
    /// JSON request file (mutually exclusive with override flags)
    #[arg(long, value_name = "file", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub config: Option<OsString>,
    /// Override decision: ALLOW
    #[arg(long, value_name = "decision", allow_hyphen_values = true)]
    pub decision: Option<String>,
    /// SHA-256 artifact content fingerprint
    #[arg(long, value_name = "sha256", allow_hyphen_values = true)]
    pub fingerprint: Option<String>,
    /// Optional original scan UUID
    #[arg(
        long = "original-scan-uuid",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub original_scan_uuid: Option<String>,
    /// Optional override reason
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub reason: Option<String>,
    /// Approver identifier
    #[arg(long = "trusted-by", value_name = "user", allow_hyphen_values = true)]
    pub trusted_by: Option<String>,
}
