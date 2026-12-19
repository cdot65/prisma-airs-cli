//! `airs runtime dlp` CLI definitions.

use clap::{Args, Subcommand};
use std::ffi::OsString;

/// `runtime dlp` (DESIGN §16.2). Subcommands are in TypeScript's sorted order; the
/// commands of the later build steps (§16.1) join as they are implemented, and
/// `generate` is dropped (MILESTONES).
#[derive(Args)]
pub struct DlpGroup {
    #[command(subcommand)]
    pub command: Option<DlpCommand>,
}

#[derive(Subcommand)]
pub enum DlpCommand {
    /// Back up custom DLP dictionaries (with keywords), data patterns and data profiles with their referenced dependencies
    #[command(after_help = DLP_BACKUP_EXAMPLES)]
    Backup(DlpBackupArgs),
    /// DLP dictionaries (multipart upload)
    Dictionaries(DlpDictionariesGroup),
    /// DLP document types (fingerprint and trainable-classifier definitions)
    DocumentTypes(DlpDocumentTypesGroup),
    /// Exact data matching (EDM) datasets
    EdmDatasets(DlpEdmDatasetsGroup),
    /// Endpoint DLP policies
    EndpointPolicies(DlpEndpointPoliciesGroup),
    #[command(
        about = "DLP data filtering profiles. Read + full-replace only. Create, patch, and delete are not exposed by the DLP API."
    )]
    FilteringProfiles(DlpFilteringGroup),
    /// DLP incidents (/v4/api/incidents: query, results, get, export, update)
    Incidents(DlpIncidentsGroup),
    /// [Deprecated] Legacy DLP incident routes; prefer 'airs runtime dlp incidents'
    LegacyIncidents(DlpLegacyIncidentsGroup),
    /// Optical character recognition (OCR) enablement per target service
    Ocr(DlpOcrGroup),
    /// DLP data patterns (full CRUD)
    Patterns(DlpPatternsGroup),
    /// Peripheral devices referenced by endpoint policies
    Peripherals(DlpPeripheralsGroup),
    #[command(
        about = "DLP data profiles. No supported DELETE; status-based retirement is not live-verified."
    )]
    Profiles(DlpProfilesGroup),
    /// DLP scan reports
    Reports(DlpReportsGroup),
    /// Restore DLP resources into the selected tenant, staged dictionaries → patterns → profiles; validate all dependencies before changes
    #[command(after_help = DLP_RESTORE_EXAMPLES)]
    Restore(DlpRestoreArgs),
}

const DLP_BACKUP_EXAMPLES: &str = "Examples:
  $ airs runtime dlp backup --output-file ./dlp-backup.json";

const DLP_RESTORE_EXAMPLES: &str = "Examples:
  $ airs runtime dlp restore ./dlp-backup.json --dry-run --output json
  $ airs runtime dlp restore ./dlp-backup.json --pattern-map \"EDM SSN=Dest SSN\" --dry-run
  $ airs runtime dlp restore ./dlp-backup.json --name-prefix migrated- --expect-tsg <destination-tsg> --force";

/// `runtime dlp backup` (DESIGN §16.10, D175). Options in TypeScript's help order;
/// values are validated during planning (`dlp::backup`).
#[derive(Args, Clone)]
pub struct DlpBackupArgs {
    /// Backup file format: json (default: "json")
    #[arg(
        long = "file-format",
        value_name = "format",
        allow_hyphen_values = true
    )]
    pub file_format: Option<String>,
    /// Maximum pages per inventory; incomplete exports fail (default: 100)
    #[arg(long = "max-pages", value_name = "n", allow_hyphen_values = true)]
    pub max_pages: Option<String>,
    /// New private backup file; defaults to the current directory; never overwrite
    #[arg(long = "output-file", value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub output_file: Option<OsString>,
    /// Comma-separated primary resources: dictionaries, patterns, profiles (default: all)
    #[arg(long, value_name = "list", allow_hyphen_values = true)]
    pub resources: Option<String>,
    /// Exclude profiles with non-transferable rules (multi-profile, direct EDM) instead of failing
    #[arg(long = "skip-unsupported")]
    pub skip_unsupported: bool,
}

/// `runtime dlp restore <file>` (DESIGN §16.11, D176, D177). Options in TypeScript's
/// help order (`--allow-other-tenant` is Rust-only).
#[derive(Args, Clone)]
pub struct DlpRestoreArgs {
    #[arg(value_name = "file", value_parser = clap::value_parser!(OsString))]
    pub file: OsString,
    /// Restore a backup exported from another TSG
    #[arg(long = "allow-other-tenant")]
    pub allow_other_tenant: bool,
    /// Read and validate a restore plan without changing destination resources
    #[arg(long = "dry-run")]
    pub dry_run: bool,
    /// Assert destination tenant ID; required with --force
    #[arg(long = "expect-tsg", value_name = "id", allow_hyphen_values = true)]
    pub expect_tsg: Option<String>,
    /// Execute without a prompt; requires --expect-tsg and does not override conflicts
    #[arg(long)]
    pub force: bool,
    /// Maximum pages per inventory; incomplete inventories fail (default: 100)
    #[arg(long = "max-pages", value_name = "n", allow_hyphen_values = true)]
    pub max_pages: Option<String>,
    /// Prefix restored custom resource names to avoid collisions
    #[arg(
        long = "name-prefix",
        value_name = "prefix",
        allow_hyphen_values = true
    )]
    pub name_prefix: Option<String>,
    /// Existing data profile names: error, verify (resume without writes), skip, or reconcile (verify active duplicates, and give archived-name collisions a unique suffix). Profile update is a live server error, so a divergent active profile still fails. (default: "error")
    #[arg(
        long = "on-conflict",
        value_name = "policy",
        allow_hyphen_values = true
    )]
    pub on_conflict: Option<String>,
    /// Bind a tenant-bound or predefined source pattern to an existing destination pattern (repeatable) (default: [])
    #[arg(long = "pattern-map", value_name = "source=destination", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub pattern_map: Vec<String>,
    /// Skip references with no destination match, and every profile depending on them; whole profiles only, each reported
    #[arg(long = "skip-unresolved")]
    pub skip_unresolved: bool,
}

#[derive(Args)]
pub struct DlpFilteringGroup {
    #[command(subcommand)]
    pub command: Option<DlpFilteringCommand>,
}

#[derive(Subcommand)]
pub enum DlpFilteringCommand {
    /// Get a filtering profile by id
    Get(DlpGetArgs),
    /// List filtering profiles
    #[command(visible_alias = "ls")]
    List(DlpFilteringListArgs),
    /// Full-replace a filtering profile (PUT)
    Replace(DlpFilteringReplaceArgs),
}

#[derive(Args)]
pub struct DlpPatternsGroup {
    #[command(subcommand)]
    pub command: Option<DlpPatternsCommand>,
}

#[derive(Subcommand)]
pub enum DlpPatternsCommand {
    /// Create a data pattern
    Create(DlpPatternCreateArgs),
    /// Soft-delete (archive) a data pattern
    #[command(visible_alias = "rm")]
    Delete(DlpDeleteArgs),
    /// Get a data pattern by id
    Get(DlpGetArgs),
    /// List data patterns (tenant-created by default)
    #[command(visible_alias = "ls")]
    List(DlpListArgs),
    #[command(
        about = "JSON Merge Patch. Use --body-file for nested fields. --set/--clear coerce values: numbers/booleans/JSON literals. To force a string, quote: --set count='\"5\"'."
    )]
    Patch(DlpPatchArgs),
    /// Full-replace a data pattern (PUT)
    Replace(DlpPatternReplaceArgs),
}

#[derive(Args)]
pub struct DlpProfilesGroup {
    #[command(subcommand)]
    pub command: Option<DlpProfilesCommand>,
}

#[derive(Subcommand)]
pub enum DlpProfilesCommand {
    /// Create a data profile
    Create(DlpProfileCreateArgs),
    /// Not supported — explains the cleanup limitation and exits 2
    #[command(visible_alias = "rm")]
    Delete(DlpGetArgs),
    /// Get a data profile by id
    Get(DlpGetArgs),
    /// List data profiles (tenant-created by default)
    #[command(visible_alias = "ls")]
    List(DlpListArgs),
    #[command(
        about = "JSON Merge Patch. body must include name + profile_type. Use --body-file for nested fields. --set/--clear coerce values: numbers/booleans/JSON literals. To force a string, quote: --set count='\"5\"'."
    )]
    Patch(DlpPatchArgs),
    /// Full-replace a data profile (PUT)
    Replace(DlpProfileReplaceArgs),
}

#[derive(Args)]
pub struct DlpDictionariesGroup {
    #[command(subcommand)]
    pub command: Option<DlpDictionariesCommand>,
}

// `dictionaries get` and `patch` have no description in TypeScript (DESIGN §16.2,
// choice 25), so these items carry plain comments, not doc comments.
#[derive(Subcommand)]
pub enum DlpDictionariesCommand {
    /// Create dictionary via multipart upload
    Create(DlpDictionaryCreateArgs),
    /// Delete a dictionary
    #[command(visible_alias = "rm")]
    Delete(DlpDeleteArgs),
    Get(DlpDictionaryGetArgs),
    /// List dictionaries
    #[command(visible_alias = "ls")]
    List(DlpDictionaryListArgs),
    Patch(DlpDictionaryPatchArgs),
    #[command(
        about = "Full-replace via multipart upload. --file required. May return 200 (body) or 204 (re-get; when the re-get fails, warns and prints the id)."
    )]
    Replace(DlpDictionaryReplaceArgs),
}

/// The paging flags of every DLP list (DESIGN §16.2, §16.3); values are validated by
/// `dlp::list_params`. `--sort` is declared by each list (its help differs).
#[derive(Args, Clone, Default)]
pub struct DlpListFlags {
    /// Max results per page (API page size)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Starting offset — rounds down to a page boundary
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Walk all pages
    #[arg(long)]
    pub all: bool,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub max: Option<String>,
    /// Deprecated alias of --limit (hidden; DESIGN §16.3)
    #[arg(long, value_name = "n", hide = true, allow_hyphen_values = true)]
    pub size: Option<String>,
    /// Deprecated alias of --offset, as a page number (hidden; DESIGN §16.3)
    #[arg(long, value_name = "n", hide = true, allow_hyphen_values = true)]
    pub page: Option<String>,
}

/// `runtime dlp filtering-profiles list|ls` (no `--include-predefined`, TS).
#[derive(Args, Clone)]
pub struct DlpFilteringListArgs {
    #[command(flatten)]
    pub paging: DlpListFlags,
    /// Sort criteria (repeatable)
    #[arg(long, value_name = "field,dir", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub sort: Vec<String>,
}

/// `runtime dlp patterns|profiles list|ls`.
#[derive(Args, Clone)]
pub struct DlpListArgs {
    #[command(flatten)]
    pub paging: DlpListFlags,
    /// Sort criteria (repeatable)
    #[arg(long, value_name = "field,dir", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub sort: Vec<String>,
    /// Include predefined (PANW-shipped) records; listings show only tenant-created records by default
    #[arg(long = "include-predefined")]
    pub include_predefined: bool,
}

/// `runtime dlp dictionaries list|ls`.
#[derive(Args, Clone)]
pub struct DlpDictionaryListArgs {
    #[command(flatten)]
    pub paging: DlpListFlags,
    /// (repeatable)
    #[arg(long, value_name = "field,dir", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub sort: Vec<String>,
    /// Include predefined (PANW-shipped) records; listings show only tenant-created records by default
    #[arg(long = "include-predefined")]
    pub include_predefined: bool,
    /// Include keyword list in response
    #[arg(long)]
    pub keywords: bool,
    /// Alias for --keywords
    #[arg(long = "include-keywords")]
    pub include_keywords: bool,
}

/// `runtime dlp filtering-profiles|patterns|profiles get <id>`.
#[derive(Args, Clone)]
pub struct DlpGetArgs {
    #[arg(value_name = "id")]
    pub id: String,
}

// `runtime dlp dictionaries get <id>`; `--keywords` has an empty help string (TS).
#[derive(Args, Clone)]
pub struct DlpDictionaryGetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[arg(long)]
    pub keywords: bool,
    /// Alias for --keywords
    #[arg(long = "include-keywords")]
    pub include_keywords: bool,
}

/// The body escape hatches of a DLP create or replace (DESIGN §16.3, D165).
#[derive(Args, Clone, Default)]
pub struct DlpBodyFlags {
    /// Raw JSON body (escape hatch; or "-" for stdin)
    #[arg(long, value_name = "json|-", allow_hyphen_values = true)]
    pub body: Option<String>,
}

/// `runtime dlp filtering-profiles replace <id>` (DESIGN §16.5). Options in
/// TypeScript's help order.
#[derive(Args, Clone)]
pub struct DlpFilteringReplaceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub body: DlpBodyFlags,
    /// Raw JSON body file (escape hatch)
    #[arg(long = "body-file", value_name = "path", allow_hyphen_values = true)]
    pub body_file: Option<std::ffi::OsString>,
    /// Data profile ID
    #[arg(long = "data-profile-id", value_name = "n", allow_hyphen_values = true)]
    pub data_profile_id: Option<String>,
    /// Description
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Direction: BOTH|UPLOAD|DOWNLOAD
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub direction: Option<String>,
    /// Enable end-user coaching
    #[arg(long = "end-user-coaching")]
    pub end_user_coaching: bool,
    /// EUC template ID
    #[arg(long = "euc-template-id", value_name = "s", allow_hyphen_values = true)]
    pub euc_template_id: Option<String>,
    /// Apply to file-based scans (boolean)
    #[arg(long = "file-based")]
    pub file_based: bool,
    /// File type (repeatable)
    #[arg(long = "file-type", value_name = "s", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub file_type: Vec<String>,
    /// Granular profile
    #[arg(long)]
    pub granular: bool,
    /// Severity: CRITICAL|HIGH|MEDIUM|LOW|INFORMATIONAL
    #[arg(long = "log-severity", value_name = "s", allow_hyphen_values = true)]
    pub log_severity: Option<String>,
    /// Apply to non-file-based scans (boolean)
    #[arg(long = "non-file-based")]
    pub non_file_based: bool,
    /// Scan type: include|exclude
    #[arg(long = "scan-type", value_name = "s", allow_hyphen_values = true)]
    pub scan_type: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// The pattern builder flags shared by `patterns create` and `replace`, except `--type`
/// and `--technique`, whose help differs (DESIGN §16.2, D169).
#[derive(Args, Clone, Default)]
pub struct DlpPatternFlags {
    #[command(flatten)]
    pub body: DlpBodyFlags,
    /// Raw JSON body file (escape hatch)
    #[arg(long = "body-file", value_name = "path", allow_hyphen_values = true)]
    pub body_file: Option<std::ffi::OsString>,
    /// Confidence levels CSV: e.g. high,low
    #[arg(
        long = "confidence-levels",
        value_name = "csv",
        allow_hyphen_values = true
    )]
    pub confidence_levels: Option<String>,
    /// Delimiter for proximity matching
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub delimiter: Option<String>,
    /// Pattern description
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Pattern name (required unless --body-file)
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Proximity window (2..1000)
    #[arg(
        long = "proximity-distance",
        value_name = "n",
        allow_hyphen_values = true
    )]
    pub proximity_distance: Option<String>,
    /// Proximity keyword (repeatable)
    #[arg(long = "proximity-keyword", value_name = "s", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub proximity_keyword: Vec<String>,
    /// Regex with weight=1 (repeatable)
    #[arg(long, value_name = "pattern", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub regex: Vec<String>,
    /// Tag (repeatable, value can be CSV)
    #[arg(long, value_name = "k=v", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub tag: Vec<String>,
    /// Regex with explicit weight (repeatable)
    #[arg(long = "weighted-regex", value_name = "PATTERN|N", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub weighted_regex: Vec<String>,
}

/// `runtime dlp patterns create` (DESIGN §16.6).
#[derive(Args, Clone)]
pub struct DlpPatternCreateArgs {
    #[command(flatten)]
    pub flags: DlpPatternFlags,
    /// Detection technique (default: regex)
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub technique: Option<String>,
    /// Pattern type: predefined|custom|file_property (default: custom)
    #[arg(long = "type", value_name = "s", allow_hyphen_values = true)]
    pub r#type: Option<String>,
}

/// `runtime dlp patterns replace <id>` (DESIGN §16.6, D169).
#[derive(Args, Clone)]
pub struct DlpPatternReplaceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub flags: DlpPatternFlags,
    /// Detection technique (default: the current technique)
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub technique: Option<String>,
    /// Pattern type: predefined|custom|file_property (default: the current type)
    #[arg(long = "type", value_name = "s", allow_hyphen_values = true)]
    pub r#type: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `runtime dlp patterns|profiles patch <id>` (DESIGN §16.3 "Merge patch"). `--set` and
/// `--clear` take every following value up to the next option (TS variadic options).
#[derive(Args, Clone)]
pub struct DlpPatchArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// JSON merge-patch body file
    #[arg(long = "body-file", value_name = "path", allow_hyphen_values = true)]
    pub body_file: Option<std::ffi::OsString>,
    /// Clear field via merge-patch null (repeatable)
    #[arg(long, value_name = "key", num_args = 1.., action = clap::ArgAction::Append)]
    pub clear: Vec<String>,
    /// Set scalar field (repeatable)
    #[arg(long, value_name = "k=v", num_args = 1.., action = clap::ArgAction::Append)]
    pub set: Vec<String>,
}

// `runtime dlp dictionaries patch <id>`: TypeScript's help strings are empty or
// `(repeatable)` (choice 25).
#[derive(Args, Clone)]
pub struct DlpDictionaryPatchArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[arg(long = "body-file", value_name = "path", allow_hyphen_values = true)]
    pub body_file: Option<std::ffi::OsString>,
    /// (repeatable)
    #[arg(long, value_name = "key", num_args = 1.., action = clap::ArgAction::Append)]
    pub clear: Vec<String>,
    /// (repeatable)
    #[arg(long, value_name = "k=v", num_args = 1.., action = clap::ArgAction::Append)]
    pub set: Vec<String>,
}

/// `runtime dlp patterns|dictionaries delete|rm <id>` (DESIGN §16.6, §16.8, D167).
#[derive(Args, Clone)]
pub struct DlpDeleteArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// The profile builder flags of `profiles create` and `replace` (DESIGN §16.7).
#[derive(Args, Clone, Default)]
pub struct DlpProfileFlags {
    #[command(flatten)]
    pub body: DlpBodyFlags,
    /// Raw JSON body file (escape hatch; required for complex rule trees)
    #[arg(long = "body-file", value_name = "path", allow_hyphen_values = true)]
    pub body_file: Option<std::ffi::OsString>,
    /// Combinator for --pattern-id: or|and|not|and_not|or_not (default: or)
    #[arg(long, value_name = "op", allow_hyphen_values = true)]
    pub combinator: Option<String>,
    /// Confidence level for --pattern-id leaves (default: high)
    #[arg(long, value_name = "level", allow_hyphen_values = true)]
    pub confidence: Option<String>,
    /// Description
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Granular data profile
    #[arg(long)]
    pub granular: bool,
    /// Profile name (required unless --body-file)
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub name: Option<String>,
    // TS's text keeps its final period (a doc comment's would be stripped).
    #[arg(
        long = "pattern-id",
        value_name = "id",
        action = clap::ArgAction::Append,
        allow_hyphen_values = true,
        help = "Data pattern ID to include (repeatable). Builds a simple expression_tree."
    )]
    pub pattern_id: Vec<String>,
    /// Profile type: advanced (basic writes are unsupported)
    #[arg(long = "profile-type", value_name = "s", allow_hyphen_values = true)]
    pub profile_type: Option<String>,
}

/// `runtime dlp profiles create`.
#[derive(Args, Clone)]
pub struct DlpProfileCreateArgs {
    #[command(flatten)]
    pub flags: DlpProfileFlags,
}

/// `runtime dlp profiles replace <id>`.
#[derive(Args, Clone)]
pub struct DlpProfileReplaceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub flags: DlpProfileFlags,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

// The dictionary metadata flags of `dictionaries create` and `replace` (DESIGN §16.8);
// `--name`, `--category` and `--description` have empty TypeScript help strings.
#[derive(Args, Clone, Default)]
pub struct DlpDictionaryFlags {
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub category: Option<String>,
    /// Legacy top-level metadata field (server support unverified)
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub classification: Option<String>,
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// SCM region display name, e.g. "United States"
    #[arg(long, value_name = "s", allow_hyphen_values = true)]
    pub region: Option<String>,
}

/// `runtime dlp dictionaries create`.
#[derive(Args, Clone)]
pub struct DlpDictionaryCreateArgs {
    #[command(flatten)]
    pub flags: DlpDictionaryFlags,
    /// Keyword file: TXT (one keyword per line), or CSV (header required)
    #[arg(long, value_name = "path", allow_hyphen_values = true)]
    pub file: Option<std::ffi::OsString>,
    /// Include keywords in response
    #[arg(long = "include-keywords")]
    pub include_keywords: bool,
    /// JSON metadata file (cannot be combined with --name/--category/...)
    #[arg(
        long = "metadata-file",
        value_name = "path",
        allow_hyphen_values = true
    )]
    pub metadata_file: Option<std::ffi::OsString>,
}

/// `runtime dlp dictionaries replace <id>`; `--include-keywords` has an empty help
/// string (TS).
#[derive(Args, Clone)]
pub struct DlpDictionaryReplaceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub flags: DlpDictionaryFlags,
    /// Required: TXT (one keyword per line), or CSV (header required)
    #[arg(long, value_name = "path", allow_hyphen_values = true)]
    pub file: Option<std::ffi::OsString>,
    #[arg(long = "include-keywords")]
    pub include_keywords: bool,
    /// JSON metadata file
    #[arg(
        long = "metadata-file",
        value_name = "path",
        allow_hyphen_values = true
    )]
    pub metadata_file: Option<std::ffi::OsString>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// Shared JSON request body flags (`--body` or `--body-file`) for DLP 0.3.0 commands.
#[derive(Args, Clone, Default)]
pub struct DlpJsonBodyArgs {
    /// Raw JSON request body (or "-" for stdin)
    #[arg(long, value_name = "json|-", allow_hyphen_values = true)]
    pub body: Option<String>,
    /// JSON request body file
    #[arg(
        long = "body-file",
        alias = "config",
        value_name = "path",
        allow_hyphen_values = true
    )]
    pub body_file: Option<std::ffi::OsString>,
}

/// `runtime dlp document-types` (`scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpDocumentTypesGroup {
    #[command(subcommand)]
    pub command: Option<DlpDocumentTypesCommand>,
}

#[derive(Subcommand)]
pub enum DlpDocumentTypesCommand {
    /// Create a document type via multipart upload
    Create(DlpDocumentTypeCreateArgs),
    /// Delete a document type
    #[command(visible_alias = "rm")]
    Delete(DlpDeleteArgs),
    /// Get a document type by id
    Get(DlpGetArgs),
    /// List document types
    #[command(visible_alias = "ls")]
    List(DlpV2ListArgs),
    /// JSON Merge Patch a document type
    Patch(DlpV2PatchArgs),
    /// Full-replace a document type (PUT)
    Replace(DlpV2ReplaceArgs),
}

/// `runtime dlp document-types create`.
#[derive(Args, Clone)]
pub struct DlpDocumentTypeCreateArgs {
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
    /// Optional primary document file (filename taken from metadata original_file_name)
    #[arg(long, value_name = "path", allow_hyphen_values = true)]
    pub file: Option<std::ffi::OsString>,
    /// Optional positive training sample file
    #[arg(long, value_name = "path", allow_hyphen_values = true)]
    pub positive: Option<std::ffi::OsString>,
    /// Optional negative training sample file
    #[arg(long, value_name = "path", allow_hyphen_values = true)]
    pub negative: Option<std::ffi::OsString>,
}

/// `runtime dlp edm-datasets` (`scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpEdmDatasetsGroup {
    #[command(subcommand)]
    pub command: Option<DlpEdmDatasetsCommand>,
}

#[derive(Subcommand)]
pub enum DlpEdmDatasetsCommand {
    /// Delete an EDM dataset
    #[command(visible_alias = "rm")]
    Delete(DlpDeleteArgs),
    /// Get an EDM dataset by id
    Get(DlpGetArgs),
    /// List EDM datasets
    #[command(visible_alias = "ls")]
    List(DlpV2ListArgs),
}

/// `runtime dlp endpoint-policies` (`scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpEndpointPoliciesGroup {
    #[command(subcommand)]
    pub command: Option<DlpEndpointPoliciesCommand>,
}

#[derive(Subcommand)]
pub enum DlpEndpointPoliciesCommand {
    /// Create an endpoint DLP policy
    Create(DlpV2CreateArgs),
    /// Delete an endpoint DLP policy
    #[command(visible_alias = "rm")]
    Delete(DlpDeleteArgs),
    /// Get an endpoint DLP policy by id
    Get(DlpGetArgs),
    /// List endpoint DLP policies
    #[command(visible_alias = "ls")]
    List(DlpEndpointPolicyListArgs),
    /// JSON Merge Patch an endpoint DLP policy
    Patch(DlpV2PatchArgs),
    /// Full-replace an endpoint DLP policy (PUT)
    Replace(DlpV2ReplaceArgs),
}

/// `runtime dlp endpoint-policies list|ls`.
#[derive(Args, Clone)]
pub struct DlpEndpointPolicyListArgs {
    #[command(flatten)]
    pub paging: DlpListFlags,
    /// Sort criteria (repeatable)
    #[arg(long, value_name = "field,dir", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub sort: Vec<String>,
    /// Filter by enabled state: true|false
    #[arg(long, value_name = "bool", allow_hyphen_values = true)]
    pub enabled: Option<String>,
}

/// `runtime dlp ocr` (`scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpOcrGroup {
    #[command(subcommand)]
    pub command: Option<DlpOcrCommand>,
}

#[derive(Subcommand)]
pub enum DlpOcrCommand {
    /// Read OCR enablement status
    Get(DlpOcrGetArgs),
    /// Update OCR enablement for a target service
    Update(DlpOcrUpdateArgs),
}

/// `runtime dlp ocr get`.
#[derive(Args, Clone)]
pub struct DlpOcrGetArgs {
    /// Target service name (for example: gpcs, prisma-access)
    #[arg(
        long = "target-service",
        value_name = "name",
        allow_hyphen_values = true
    )]
    pub target_service: Option<String>,
}

/// `runtime dlp ocr update`.
#[derive(Args, Clone)]
pub struct DlpOcrUpdateArgs {
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
    /// Target service name (for example: gpcs, prisma-access)
    #[arg(
        long = "target-service",
        value_name = "name",
        allow_hyphen_values = true
    )]
    pub target_service: Option<String>,
    /// OCR enablement state: REQUESTED|ENABLED|DISABLED
    #[arg(long, value_name = "state", allow_hyphen_values = true)]
    pub enablement: Option<String>,
}

/// `runtime dlp peripherals` (`scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpPeripheralsGroup {
    #[command(subcommand)]
    pub command: Option<DlpPeripheralsCommand>,
}

#[derive(Subcommand)]
pub enum DlpPeripheralsCommand {
    /// Create a peripheral device
    Create(DlpV2CreateArgs),
    /// Delete a peripheral device
    #[command(visible_alias = "rm")]
    Delete(DlpDeleteArgs),
    /// Get a peripheral device by id
    Get(DlpGetArgs),
    /// List peripheral devices
    #[command(visible_alias = "ls")]
    List(DlpPeripheralListArgs),
    /// Full-replace a peripheral device (PUT)
    Replace(DlpV2ReplaceArgs),
}

/// `runtime dlp peripherals list|ls`.
#[derive(Args, Clone)]
pub struct DlpPeripheralListArgs {
    #[command(flatten)]
    pub paging: DlpListFlags,
    /// Sort criteria (repeatable)
    #[arg(long, value_name = "field,dir", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub sort: Vec<String>,
    /// Comma-separated peripheral types: usb, printer, network_share
    #[arg(
        long = "peripheral-type",
        value_name = "types",
        allow_hyphen_values = true
    )]
    pub peripheral_type: Option<String>,
    /// Include peripheral groups: true|false
    #[arg(long = "with-groups", value_name = "bool", allow_hyphen_values = true)]
    pub with_groups: Option<String>,
}

/// `runtime dlp reports` (`scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpReportsGroup {
    #[command(subcommand)]
    pub command: Option<DlpReportsCommand>,
}

#[derive(Subcommand)]
pub enum DlpReportsCommand {
    /// Get a DLP scan report by report id
    Get(DlpReportGetArgs),
}

/// `runtime dlp reports get <report-id>`.
#[derive(Args, Clone)]
pub struct DlpReportGetArgs {
    /// Scan report identifier
    #[arg(value_name = "report-id")]
    pub report_id: String,
    /// Include matched content snippets (sensitive data)
    #[arg(long = "fetch-snippets")]
    pub fetch_snippets: bool,
}

/// Spring-paged list flags shared by `document-types` and `edm-datasets`.
#[derive(Args, Clone)]
pub struct DlpV2ListArgs {
    #[command(flatten)]
    pub paging: DlpListFlags,
    /// Sort criteria (repeatable)
    #[arg(long, value_name = "field,dir", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub sort: Vec<String>,
}

/// JSON-body create args for `peripherals` and `endpoint-policies`.
#[derive(Args, Clone)]
pub struct DlpV2CreateArgs {
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
}

/// JSON-body full replace args for `document-types`, `endpoint-policies`, and `peripherals`.
#[derive(Args, Clone)]
pub struct DlpV2ReplaceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// JSON Merge Patch args for `document-types` and `endpoint-policies`.
#[derive(Args, Clone)]
pub struct DlpV2PatchArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
    /// Clear field via merge-patch null (repeatable)
    #[arg(long, value_name = "key", num_args = 1.., action = clap::ArgAction::Append)]
    pub clear: Vec<String>,
    /// Set scalar field (repeatable)
    #[arg(long, value_name = "k=v", num_args = 1.., action = clap::ArgAction::Append)]
    pub set: Vec<String>,
}

/// `runtime dlp incidents` (`/v4/api/incidents`, `scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpIncidentsGroup {
    #[command(subcommand)]
    pub command: Option<DlpIncidentsCommand>,
}

#[derive(Subcommand)]
pub enum DlpIncidentsCommand {
    /// Request an incident export download URL (POST /v4/api/incidents/download)
    Export(DlpIncidentExportArgs),
    /// Get detailed information for one incident (GET /v4/api/incidents/{id})
    Get(DlpIncidentGetArgs),
    /// Submit an asynchronous incident inventory query (POST /v4/api/incidents)
    Query(DlpIncidentQueryArgs),
    /// Read one page of results for a submitted query token (GET /v4/api/incidents)
    Results(DlpIncidentResultsArgs),
    /// Bulk-update incidents (POST /v4/api/incidents/management)
    Update(DlpIncidentUpdateArgs),
}

/// `runtime dlp incidents query`.
#[derive(Args, Clone)]
pub struct DlpIncidentQueryArgs {
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
    /// Time range preset (for example: HOUR_1, HOUR_24, DAY_7, DAY_30)
    #[arg(long = "time-range", value_name = "range", allow_hyphen_values = true)]
    pub time_range: Option<String>,
    /// Query filter expression
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Sort column
    #[arg(long = "sort-by", value_name = "field", allow_hyphen_values = true)]
    pub sort_by: Option<String>,
    /// Sort direction
    #[arg(long = "sort-order", value_name = "dir", allow_hyphen_values = true)]
    pub sort_order: Option<String>,
    /// Page size
    #[arg(long = "page-size", value_name = "n", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Maximum rows
    #[arg(long = "max-rows", value_name = "n", allow_hyphen_values = true)]
    pub max_rows: Option<String>,
    /// Ask for matched data profiles of each incident
    #[arg(long = "include-data-profiles")]
    pub include_data_profiles: bool,
}

/// `runtime dlp incidents results`.
#[derive(Args, Clone)]
pub struct DlpIncidentResultsArgs {
    /// Query token returned by 'airs runtime dlp incidents query'
    #[arg(
        long,
        value_name = "token",
        required = true,
        allow_hyphen_values = true
    )]
    pub token: String,
    /// Starting row offset (default: 0)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Number of rows per page (default: 50)
    #[arg(long = "page-size", value_name = "n", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Ask for matched data profiles of each incident
    #[arg(long = "include-data-profiles")]
    pub include_data_profiles: bool,
}

/// `runtime dlp incidents get <id>`.
#[derive(Args, Clone)]
pub struct DlpIncidentGetArgs {
    /// Incident identifier
    #[arg(value_name = "id")]
    pub id: String,
    /// Include matched content snippets (sensitive data)
    #[arg(long = "include-snippets")]
    pub include_snippets: bool,
}

/// `runtime dlp incidents export`.
#[derive(Args, Clone)]
pub struct DlpIncidentExportArgs {
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
    /// Time range preset (for example: HOUR_1, DAY_7)
    #[arg(long = "time-range", value_name = "range", allow_hyphen_values = true)]
    pub time_range: Option<String>,
    /// Existing query token to export
    #[arg(long, value_name = "token", allow_hyphen_values = true)]
    pub token: Option<String>,
    /// Filter expression
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Maximum rows to export
    #[arg(long = "max-rows", value_name = "n", allow_hyphen_values = true)]
    pub max_rows: Option<String>,
}

/// `runtime dlp incidents update`.
#[derive(Args, Clone)]
pub struct DlpIncidentUpdateArgs {
    #[command(flatten)]
    pub body: DlpJsonBodyArgs,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `runtime dlp legacy-incidents` (deprecated routes, `scm-sdk 0.3.0`).
#[derive(Args)]
pub struct DlpLegacyIncidentsGroup {
    #[command(subcommand)]
    pub command: Option<DlpLegacyIncidentsCommand>,
}

#[derive(Subcommand)]
pub enum DlpLegacyIncidentsCommand {
    /// [Deprecated] Delete an incident's notes (DELETE /v1/api/incidents/{id}/notes)
    DeleteNotes(DlpLegacyIncidentDeleteNotesArgs),
    /// [Deprecated] Get one legacy incident (GET /v2/api/incidents/{id})
    Get(DlpLegacyIncidentGetArgs),
    /// [Deprecated] Get one incident assignee (GET /v1/api/incidents/assignee/{assigneeId})
    GetAssignee(DlpLegacyAssigneeGetArgs),
    /// [Deprecated] List legacy incidents (GET /v2/api/incidents)
    #[command(visible_alias = "ls")]
    List(DlpLegacyIncidentListArgs),
    /// [Deprecated] List incident assignees (GET /v1/api/incidents/assignee)
    ListAssignees,
    /// [Deprecated] Create or update an incident assignee (PUT /v1/api/incidents/assignee)
    SaveAssignee(DlpV2CreateArgs),
    /// [Deprecated] Assign an incident (PUT /v1/api/incidents/{id}/assignee)
    SetAssignee(DlpLegacyIncidentSetAssigneeArgs),
    /// [Deprecated] Replace an incident's notes (PUT /v1/api/incidents/{id}/notes)
    SetNotes(DlpLegacyIncidentSetNotesArgs),
    /// [Deprecated] Set an incident's resolution status (PUT /v1/api/incidents/{id}/resolution-status)
    SetResolutionStatus(DlpLegacyIncidentSetResolutionStatusArgs),
}

/// `runtime dlp legacy-incidents list|ls`.
#[derive(Args, Clone, Default)]
pub struct DlpLegacyIncidentListArgs {
    /// Sort ascending: true|false
    #[arg(long, value_name = "bool", allow_hyphen_values = true)]
    pub ascending: Option<String>,
    /// Channel: ngfw or prisma-access
    #[arg(long, value_name = "channel", allow_hyphen_values = true)]
    pub channel: Option<String>,
    /// Start timestamp (RFC 3339)
    #[arg(long = "start-time", value_name = "iso", allow_hyphen_values = true)]
    pub start_time: Option<String>,
    /// End timestamp (RFC 3339)
    #[arg(long = "end-time", value_name = "iso", allow_hyphen_values = true)]
    pub end_time: Option<String>,
    /// File SHA filter
    #[arg(long = "file-shas", value_name = "sha", allow_hyphen_values = true)]
    pub file_shas: Option<String>,
    /// Zero-based page number
    #[arg(long = "page-number", value_name = "n", allow_hyphen_values = true)]
    pub page_number: Option<String>,
    /// Page size
    #[arg(long = "page-size", value_name = "n", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Region code (for example: us)
    #[arg(long, value_name = "region", allow_hyphen_values = true)]
    pub region: Option<String>,
    /// Report ID filter (repeatable)
    #[arg(long = "report-id", value_name = "id", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub report_id: Vec<String>,
    /// Sort field
    #[arg(long = "sort-by", value_name = "field", allow_hyphen_values = true)]
    pub sort_by: Option<String>,
    /// User ID filter (repeatable)
    #[arg(long = "user-id", value_name = "id", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub user_id: Vec<String>,
}

/// `runtime dlp legacy-incidents get <id>`.
#[derive(Args, Clone)]
pub struct DlpLegacyIncidentGetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Region code (for example: us)
    #[arg(long, value_name = "region", allow_hyphen_values = true)]
    pub region: Option<String>,
}

/// `runtime dlp legacy-incidents set-assignee <id>`.
#[derive(Args, Clone)]
pub struct DlpLegacyIncidentSetAssigneeArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Assignee identifier
    #[arg(long, value_name = "id", required = true, allow_hyphen_values = true)]
    pub assignee: String,
    /// Region code (for example: us)
    #[arg(long, value_name = "region", allow_hyphen_values = true)]
    pub region: Option<String>,
}

/// `runtime dlp legacy-incidents set-notes <id>`.
#[derive(Args, Clone)]
pub struct DlpLegacyIncidentSetNotesArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Incident notes text
    #[arg(long, value_name = "text", required = true, allow_hyphen_values = true)]
    pub notes: String,
    /// Region code (for example: us)
    #[arg(long, value_name = "region", allow_hyphen_values = true)]
    pub region: Option<String>,
}

/// `runtime dlp legacy-incidents delete-notes <id>`.
#[derive(Args, Clone)]
pub struct DlpLegacyIncidentDeleteNotesArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Region code (for example: us)
    #[arg(long, value_name = "region", allow_hyphen_values = true)]
    pub region: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `runtime dlp legacy-incidents set-resolution-status <id>`.
#[derive(Args, Clone)]
pub struct DlpLegacyIncidentSetResolutionStatusArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Resolution status
    #[arg(
        long,
        value_name = "status",
        required = true,
        allow_hyphen_values = true
    )]
    pub status: String,
    /// Region code (for example: us)
    #[arg(long, value_name = "region", allow_hyphen_values = true)]
    pub region: Option<String>,
}

/// `runtime dlp legacy-incidents get-assignee <assignee-id>`.
#[derive(Args, Clone)]
pub struct DlpLegacyAssigneeGetArgs {
    #[arg(value_name = "assignee-id")]
    pub assignee_id: String,
}
