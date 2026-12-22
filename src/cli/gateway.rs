//! `airs gateway` CLI definitions.

use clap::{Args, Subcommand};
use std::ffi::OsString;

// ---------------------------------------------------------------------------
// gateway (DESIGN §19.2): TypeScript's `aigateway`, renamed (D227). Groups and leaves are
// in TypeScript's sorted order; chunk 1 (§19.1) registers workspaces, scopes and the
// telemetry reads.
// ---------------------------------------------------------------------------

pub(super) const GW_WORKSPACES_LIST_EXAMPLES: &str = "Examples:
  $ airs gateway workspaces list
  $ airs gateway workspaces list --plane admin
  $ airs gateway workspaces list --plane admin --status archived
  $ airs gateway workspaces list --all --output json";

pub(super) const GW_WORKSPACES_GET_EXAMPLES: &str = "Examples:
  $ airs gateway workspaces get ws-main-a-349e0e
  $ airs gateway workspaces get 16f7e90d-382a-4e78-b577-1b01eb5f8297 --plane admin --output json";

pub(super) const GW_WORKSPACES_CREATE_EXAMPLES: &str = "Examples:
  $ airs gateway workspaces create --name truffles --description \"Online recipe generation application\"
  $ airs gateway workspaces create --name Production --scope-name ws_production_bx7qw0
  $ airs gateway workspaces create --name Staging --scope-name ws_staging_q1x8mz --existing-scope
  $ airs gateway workspaces create --name Production --metadata '{\"env\":\"production\"}' --rate-limits '[{\"type\":\"requests\",\"unit\":\"rpm\",\"value\":100}]'";

pub(super) const GW_WORKSPACES_UPDATE_EXAMPLES: &str = "Examples:
  $ airs gateway workspaces update ws-produc-985697 --description 'Production workloads, us-east'";

pub(super) const GW_WORKSPACES_ARCHIVE_EXAMPLES: &str = "Examples:
  $ airs gateway workspaces archive ws-produc-985697 --force";

const GW_SCOPES_CREATE_EXAMPLES: &str = "Examples:
  $ airs gateway scopes create --name ws_production_bx7qw0 --description 'All production applications'";

const GW_SCOPES_BIND_EXAMPLES: &str = "Examples:
  $ airs gateway scopes bind ws_production_bx7qw0 --workspace ws-produc-985697";

const GW_SCOPES_DELETE_EXAMPLES: &str = "Examples:
  $ airs gateway scopes delete ws_truffles_ggolfu --force";

const GW_SCOPES_LIST_EXAMPLES: &str = "Examples:
  $ airs gateway scopes list
  $ airs gateway scopes list --output json";

const GW_SCOPES_GET_EXAMPLES: &str = "Examples:
  $ airs gateway scopes get ws_production_bx7qw0";

const GW_COST_EXAMPLES: &str = "Examples:
  $ airs gateway telemetry cost --workspace ws-main-a-349e0e
  $ airs gateway telemetry cost --workspace ws-main-a-349e0e --days 30 --output json";

const GW_REPORT_EXAMPLES: &str = "Examples:
  $ airs gateway report --workspace ws-develo-71f8d8 --output-file ./airs-daily.html
  $ airs gateway report --workspace ws-develo-71f8d8
  $ airs gateway report --workspace ws-develo-71f8d8 --strict --max-pages 20 --output-file - > daily.html";

/// `gateway report|dashboard` (DESIGN §19.15); the leaf `--output` is refused (D155).
#[derive(Args, Clone)]
pub struct GwReportArgs {
    /// Rolling window in days (default: 1)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub days: Option<String>,
    /// Explicit ISO-8601 end; requires --start
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Page budget per source, 1–100 (50 transactions/page) (default: "40")
    #[arg(long = "max-pages", value_name = "n", allow_hyphen_values = true)]
    pub max_pages: Option<String>,
    /// Destination (default: new timestamped file in CWD); - for stdout; never overwrite
    #[arg(long = "output-file", value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub output_file: Option<OsString>,
    /// Explicit ISO-8601 start; requires --end
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub start: Option<String>,
    /// Exit 1 after writing if any source is incomplete
    #[arg(long)]
    pub strict: bool,
    /// Report title (default: "AI Gateway environment report")
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub title: Option<String>,
    /// Workspace slug, UUID, or unique display name
    #[arg(long, value_name = "ref", allow_hyphen_values = true)]
    pub workspace: String,
}

/// `gateway inference` (DESIGN §19.14).
#[derive(Args)]
pub struct GwInferenceGroup {
    #[command(subcommand)]
    pub command: Option<GwInferenceCommand>,
}

#[derive(Subcommand)]
pub enum GwInferenceCommand {
    /// Generate a model response through your runtime gateway
    Chat(GwGenerateArgs),
    /// Count input tokens for an Anthropic-format message
    CountTokens(GwMessageTokensArgs),
    /// Ask the model typed decision questions about a state
    Decisions(GwDecisionsArgs),
    /// Create embeddings through your runtime gateway
    Embeddings(GwEmbeddingArgs),
    /// Create a non-streaming Anthropic-format message through your runtime gateway
    Messages(GwMessagesArgs),
    /// Generate a model response through your runtime gateway
    Responses(GwGenerateArgs),
}

/// The options of every inference leaf (TS `inference.ts`).
#[derive(Args, Clone)]
pub struct GwInferenceCommon {
    #[arg(value_name = "prompt")]
    pub prompt: Option<String>,
    /// Runtime base URL including /v1; overrides config
    #[arg(long, value_name = "url", allow_hyphen_values = true)]
    pub endpoint: Option<String>,
    /// JSON request file (mutually exclusive with prompt)
    #[arg(long, value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub file: Option<OsString>,
    /// Provider-prefixed model ID; overrides request file and config
    #[arg(long, value_name = "id", allow_hyphen_values = true)]
    pub model: Option<String>,
    /// Total deadline including streaming, in milliseconds (default: "60000")
    #[arg(long, value_name = "ms", allow_hyphen_values = true)]
    pub timeout: Option<String>,
}

/// `inference chat|responses` (§19.14).
#[derive(Args, Clone)]
pub struct GwGenerateArgs {
    #[command(flatten)]
    pub common: GwInferenceCommon,
    /// Maximum completion/output tokens
    #[arg(long = "max-tokens", value_name = "n", allow_hyphen_values = true)]
    pub max_tokens: Option<String>,
    /// Stream text (pretty) or validated events (json/JSONL)
    #[arg(long)]
    pub stream: bool,
}

/// `inference embeddings` (§19.14).
#[derive(Args, Clone)]
pub struct GwEmbeddingArgs {
    #[command(flatten)]
    pub common: GwInferenceCommon,
    /// Embedding dimensions
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub dimensions: Option<String>,
    /// float or base64
    #[arg(long, value_name = "format", allow_hyphen_values = true)]
    pub encoding: Option<String>,
}

/// `inference messages` (Anthropic Messages API, non-streaming JSON).
#[derive(Args, Clone)]
pub struct GwMessagesArgs {
    #[command(flatten)]
    pub common: GwInferenceCommon,
    /// Maximum output tokens (default: 1024 when passing a positional prompt)
    #[arg(long = "max-tokens", value_name = "n", allow_hyphen_values = true)]
    pub max_tokens: Option<String>,
    /// Optional system prompt
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub system: Option<String>,
}

/// `inference count-tokens` (Anthropic message token counting).
#[derive(Args, Clone)]
pub struct GwMessageTokensArgs {
    #[command(flatten)]
    pub common: GwInferenceCommon,
    /// Optional system prompt
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub system: Option<String>,
}

/// `inference decisions` (Gateway runtime structured decisions).
#[derive(Args, Clone)]
pub struct GwDecisionsArgs {
    /// Runtime base URL including /v1; overrides config
    #[arg(long, value_name = "url", allow_hyphen_values = true)]
    pub endpoint: Option<String>,
    /// JSON request file containing state, questions, and optional model
    #[arg(long, value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub file: Option<OsString>,
    /// Provider-prefixed model ID; overrides request file and config
    #[arg(long, value_name = "id", allow_hyphen_values = true)]
    pub model: Option<String>,
    /// JSON object of typed decision questions (required with --state)
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub questions: Option<String>,
    /// State text to evaluate (mutually exclusive with --file)
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub state: Option<String>,
    /// Total deadline in milliseconds (default: "60000")
    #[arg(long, value_name = "ms", allow_hyphen_values = true)]
    pub timeout: Option<String>,
}

/// `gateway` (DESIGN §19.2).
#[derive(Args)]
pub struct GatewayGroup {
    #[command(subcommand)]
    pub command: Option<GatewayCommand>,
}

#[derive(Subcommand)]
pub enum GatewayCommand {
    /// Manage organisation guardrails on the admin plane (mutations specification-tested)
    AdminGuardrails(GwAdminGuardrailsGroup),
    /// Manage service and user gateway credentials
    ApiKeys(GwApiKeysGroup),
    /// Inspect organisation audit activity
    AuditLogs(GwAuditLogsGroup),
    /// Manage routing configurations
    Configs(GwConfigsGroup),
    /// Manage self-hosted gateway registrations
    Deployments(GwDeploymentsGroup),
    /// Manage organisation egress allowlist domains (admin plane)
    EgressAllowlist(GwEgressAllowlistGroup),
    /// Manage workspace guardrails
    Guardrails(GwGuardrailsGroup),
    /// Call the gateway runtime (separate API key; no SCM OAuth required)
    Inference(GwInferenceGroup),
    /// Manage organisation provider integrations
    Integrations(GwIntegrationsGroup),
    /// Manage MCP integrations and servers
    Mcp(GwMcpGroup),
    /// Manage organisation and authentication settings
    Organisations(GwOrganisationsGroup),
    /// Manage gateway plugins
    Plugins(GwPluginsGroup),
    /// Manage workspace provider bindings
    Providers(GwProvidersGroup),
    /// Generate an AI Gateway environment report (read-only)
    #[command(visible_alias = "dashboard", after_help = GW_REPORT_EXAMPLES)]
    Report(GwReportArgs),
    /// Manage SCM IAM scopes (deprecated — use 'airs scopes')
    Scopes(GwScopesGroup),
    /// AI Gateway runtime telemetry (data plane)
    Telemetry(GwTelemetryGroup),
    /// Manage gateway workspaces (deprecated — use 'airs workspaces')
    #[command(visible_alias = "workspace")]
    Workspaces(GwWorkspacesGroup),
}

#[derive(Args)]
pub struct GwWorkspacesGroup {
    #[command(subcommand)]
    pub command: Option<GwWorkspacesCommand>,
}

#[derive(Subcommand)]
pub enum GwWorkspacesCommand {
    /// Archive a workspace (soft delete — there is no hard delete)
    #[command(after_help = GW_WORKSPACES_ARCHIVE_EXAMPLES)]
    Archive(GwRefForceArgs),
    /// Create a workspace: IAM scope → workspace → bind scope (admin plane)
    #[command(after_help = GW_WORKSPACES_CREATE_EXAMPLES)]
    Create(Box<GwWorkspaceCreateArgs>),
    /// Deprecated compatibility command for archive
    #[command(hide = true)]
    Delete(GwRefForceArgs),
    /// Get one workspace by UUID or slug (includes settings blocks)
    #[command(after_help = GW_WORKSPACES_GET_EXAMPLES)]
    Get(GwWorkspaceGetArgs),
    /// List workspaces (default: active workspaces you are scoped to)
    #[command(visible_alias = "ls", after_help = GW_WORKSPACES_LIST_EXAMPLES)]
    List(GwWorkspaceListArgs),
    /// Update a workspace (admin plane, partial patch)
    #[command(after_help = GW_WORKSPACES_UPDATE_EXAMPLES)]
    Update(Box<GwWorkspaceUpdateArgs>),
}

/// `workspaces archive <ref>`, hidden `workspaces delete <ref>` (§19.6).
#[derive(Args, Clone)]
pub struct GwRefForceArgs {
    #[arg(value_name = "ref")]
    pub reference: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// The workspace fields of `workspaces create|update` (§19.6).
#[derive(Args, Clone)]
pub struct GwWorkspaceFieldArgs {
    /// Workspace defaults object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub defaults: Option<String>,
    /// Sugar for defaults.metadata (flat string map)
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub metadata: Option<String>,
    /// Rate-limit policies — a JSON ARRAY of policy objects
    #[arg(long = "rate-limits", value_name = "json", allow_hyphen_values = true)]
    pub rate_limits: Option<String>,
    /// Usage-limit policies — a JSON ARRAY of policy objects
    #[arg(long = "usage-limits", value_name = "json", allow_hyphen_values = true)]
    pub usage_limits: Option<String>,
}

/// `workspaces create` (§19.6).
#[derive(Args, Clone)]
pub struct GwWorkspaceCreateArgs {
    /// Workspace description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Bind an IAM scope that already exists instead of creating one (requires --scope-name)
    #[arg(long = "existing-scope")]
    pub existing_scope: bool,
    /// Workspace icon
    #[arg(long, value_name = "icon", allow_hyphen_values = true)]
    pub icon: Option<String>,
    /// Display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: String,
    /// IAM scope to create and bind (e.g. ws_production_bx7qw0). Default: ws_<name>_<suffix>
    #[arg(long = "scope-name", value_name = "scope", allow_hyphen_values = true)]
    pub scope_name: Option<String>,
    /// Comma-separated user ids to seed the workspace with
    #[arg(long, value_name = "ids", allow_hyphen_values = true)]
    pub users: Option<String>,
    #[command(flatten)]
    pub fields: GwWorkspaceFieldArgs,
}

/// `workspaces update <ref>` (§19.6).
#[derive(Args, Clone)]
pub struct GwWorkspaceUpdateArgs {
    #[arg(value_name = "ref")]
    pub reference: String,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// New icon
    #[arg(long, value_name = "icon", allow_hyphen_values = true)]
    pub icon: Option<String>,
    /// New display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    #[command(flatten)]
    pub fields: GwWorkspaceFieldArgs,
}

#[derive(Args)]
pub struct GwWorkspaceListArgs {
    /// Merge active + archived admin-plane reads (whole tenant, both states)
    #[arg(long)]
    pub all: bool,
    /// Plane to read from: data (scoped) or admin (whole tenant)
    #[arg(long, value_name = "plane", allow_hyphen_values = true)]
    pub plane: Option<String>,
    /// Filter by lifecycle state: active or archived
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Option<String>,
}

#[derive(Args)]
pub struct GwWorkspaceGetArgs {
    #[arg(value_name = "ref")]
    pub reference: String,
    /// Plane to read from: data (scoped) or admin (whole tenant)
    #[arg(long, value_name = "plane", allow_hyphen_values = true)]
    pub plane: Option<String>,
}

/// Top-level `airs scopes` (alias `scope`): IAM scopes and access policies (`/iam/v1`).
#[derive(Args)]
pub struct GwScopesGroup {
    #[command(subcommand)]
    pub command: Option<GwScopesCommand>,
}

#[derive(Subcommand)]
pub enum GwScopesCommand {
    /// Bind a workspace to an existing IAM scope (step 3 of provisioning, on its own)
    #[command(after_help = GW_SCOPES_BIND_EXAMPLES)]
    Bind(GwScopeBindArgs),
    /// Create an unbound IAM scope (step 1 of provisioning, on its own)
    #[command(after_help = GW_SCOPES_CREATE_EXAMPLES)]
    Create(GwScopeCreateArgs),
    /// Delete an IAM scope by name (not live-verified upstream; the API may decline)
    #[command(visible_alias = "rm", after_help = GW_SCOPES_DELETE_EXAMPLES)]
    Delete(GwScopeDeleteArgs),
    /// Get one IAM scope by name
    #[command(after_help = GW_SCOPES_GET_EXAMPLES)]
    Get(GwScopeNameArgs),
    /// List every IAM scope in the tenant (unbound scopes have no resources)
    #[command(visible_alias = "ls", after_help = GW_SCOPES_LIST_EXAMPLES)]
    List,
}

#[derive(Args)]
pub struct GwScopeNameArgs {
    #[arg(value_name = "name")]
    pub name: String,
}

/// `scopes create` (§19.7).
#[derive(Args)]
pub struct GwScopeCreateArgs {
    /// Scope description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Scope name, e.g. ws_production_bx7qw0
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: String,
}

/// `scopes bind <name>` (§19.7).
#[derive(Args)]
pub struct GwScopeBindArgs {
    #[arg(value_name = "name")]
    pub name: String,
    /// Workspace slug, UUID, or unique display name
    #[arg(long, value_name = "ref", allow_hyphen_values = true)]
    pub workspace: String,
}

/// `scopes delete|rm <name>` (§19.7).
#[derive(Args)]
pub struct GwScopeDeleteArgs {
    #[arg(value_name = "name")]
    pub name: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct GwTelemetryGroup {
    #[command(subcommand)]
    pub command: Option<GwTelemetryCommand>,
}

#[derive(Subcommand)]
pub enum GwTelemetryCommand {
    /// Inspect cache telemetry
    Cache(GwCacheGroup),
    /// Total and per-day spend for a workspace (API reports cents; pretty output shows dollars)
    #[command(after_help = GW_COST_EXAMPLES)]
    Cost(Box<GwCostArgs>),
    /// Get errors by HTTP status
    ErrorCategoryTrends(GwWindowArgs),
    /// Get error trends
    ErrorTrends(GwWindowArgs),
    /// Get error count
    Errors(GwWindowArgs),
    /// Inspect model feedback telemetry
    Feedback(GwFeedbackGroup),
    /// Get available analytics filters and bounds
    FilterBoundaries(GwWindowArgs),
    /// Aggregate telemetry by ai_service, model, api_key, provider, status_code, users
    GroupBy(Box<GwGroupByArgs>),
    /// Get HTTP error counts by time bucket
    GroupedErrors(GwWindowArgs),
    /// Get latency telemetry
    Latency(Box<GwFilteredArgs>),
    /// Inspect request logs
    Logs(GwLogsGroup),
    /// Get request count
    Requests(Box<GwFilteredArgs>),
    /// Get rescued retry telemetry
    RescuedRetries(GwWindowArgs),
    /// Get token usage
    Tokens(Box<GwFilteredArgs>),
    /// Get user trends
    UserTrends(GwWindowArgs),
    /// Get unique-user count
    Users(GwWindowArgs),
}

#[derive(Args)]
pub struct GwCacheGroup {
    #[command(subcommand)]
    pub command: Option<GwCacheCommand>,
}

#[derive(Subcommand)]
pub enum GwCacheCommand {
    /// Get cache totals
    Summary(GwWindowArgs),
    /// Get cache-hit trend
    Trend(GwWindowArgs),
}

#[derive(Args)]
pub struct GwFeedbackGroup {
    #[command(subcommand)]
    pub command: Option<GwFeedbackCommand>,
}

#[derive(Subcommand)]
pub enum GwFeedbackCommand {
    /// Get feedback distribution
    Distribution(GwWindowArgs),
    /// Get feedback models
    Models(GwWindowArgs),
    /// Get feedback trend
    Trend(GwWindowArgs),
    /// Get feedback weighted
    Weighted(GwWindowArgs),
}

#[derive(Args)]
pub struct GwLogsGroup {
    #[command(subcommand)]
    pub command: Option<GwLogsCommand>,
}

#[derive(Subcommand)]
pub enum GwLogsCommand {
    /// List request logs
    #[command(visible_alias = "ls")]
    List(GwLogsListArgs),
}

/// The window of every telemetry leaf except `cost` (§19.8); `--workspace` is resolved
/// (D235).
#[derive(Args, Clone)]
pub struct GwWindowArgs {
    /// Rolling window in days (default: "7")
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub days: Option<String>,
    /// Window end as ISO-8601
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Window start as ISO-8601
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub start: Option<String>,
    /// Workspace slug, UUID, or unique display name
    #[arg(long, value_name = "ref", allow_hyphen_values = true)]
    pub workspace: String,
}

/// The chart filters of `cost`, `latency`, `requests`, `tokens` and `group-by` (§19.8).
#[derive(Args, Clone)]
pub struct GwChartFilterArgs {
    /// Comma-separated provider__model pairs, e.g. openai__gpt-5.6-terra
    #[arg(
        long = "ai-org-models",
        value_name = "pairs",
        allow_hyphen_values = true
    )]
    pub ai_org_models: Option<String>,
    /// Comma-separated service key UUIDs (not secret key values)
    #[arg(long = "api-key-ids", value_name = "ids", allow_hyphen_values = true)]
    pub api_key_ids: Option<String>,
    /// Inclusive maximum cost in cents (fractional cents allowed)
    #[arg(long = "cost-max", value_name = "cents", allow_hyphen_values = true)]
    pub cost_max: Option<String>,
    /// Inclusive minimum cost in cents (fractional cents allowed)
    #[arg(long = "cost-min", value_name = "cents", allow_hyphen_values = true)]
    pub cost_min: Option<String>,
    /// Filter by string-valued metadata (JSON object)
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub metadata: Option<String>,
    /// Comma-separated HTTP statuses (OR within the list)
    #[arg(
        long = "status-codes",
        value_name = "codes",
        allow_hyphen_values = true
    )]
    pub status_codes: Option<String>,
    /// Inclusive maximum total tokens (nonnegative integer)
    #[arg(long = "total-units-max", value_name = "n", allow_hyphen_values = true)]
    pub total_units_max: Option<String>,
    /// Inclusive minimum total tokens (nonnegative integer)
    #[arg(long = "total-units-min", value_name = "n", allow_hyphen_values = true)]
    pub total_units_min: Option<String>,
    /// Filter by one trace ID
    #[arg(long = "trace-id", value_name = "id", allow_hyphen_values = true)]
    pub trace_id: Option<String>,
}

/// `telemetry latency|requests|tokens` (§19.8).
#[derive(Args, Clone)]
pub struct GwFilteredArgs {
    #[command(flatten)]
    pub filters: GwChartFilterArgs,
    #[command(flatten)]
    pub window: GwWindowArgs,
}

/// `telemetry cost` (§19.8): `--days` and the filters, no `--start`/`--end` (TS).
#[derive(Args, Clone)]
pub struct GwCostArgs {
    #[command(flatten)]
    pub filters: GwChartFilterArgs,
    /// Rolling window in days, counted back from now (default: "7")
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub days: Option<String>,
    /// Workspace slug, UUID, or unique display name
    #[arg(long, value_name = "ref", allow_hyphen_values = true)]
    pub workspace: String,
}

/// `telemetry group-by <dimension>` (§19.8).
#[derive(Args, Clone)]
pub struct GwGroupByArgs {
    #[arg(value_name = "dimension")]
    pub dimension: String,
    /// Comma-separated aggregate columns (not supported for users)
    #[arg(long, value_name = "names", allow_hyphen_values = true)]
    pub columns: Option<String>,
    #[command(flatten)]
    pub filters: GwChartFilterArgs,
    #[command(flatten)]
    pub window: GwWindowArgs,
}

/// `telemetry logs list|ls` (§19.8).
#[derive(Args, Clone)]
pub struct GwLogsListArgs {
    /// Zero-based transaction page (default: "0")
    #[arg(long = "current-page", value_name = "n", allow_hyphen_values = true)]
    pub current_page: Option<String>,
    /// Rows per response (default: "50")
    #[arg(long = "page-size", value_name = "n", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Filter by HTTP status
    #[arg(long = "status-code", value_name = "code", allow_hyphen_values = true)]
    pub status_code: Option<String>,
    /// Return one trace id
    #[arg(long = "trace-id", value_name = "id", allow_hyphen_values = true)]
    pub trace_id: Option<String>,
    #[command(flatten)]
    pub window: GwWindowArgs,
}

// ---------------------------------------------------------------------------
// gateway inventory and admin-guardrail reads (DESIGN §19.9, §19.13; chunk 2)
// ---------------------------------------------------------------------------

/// The structured input options of a write (TS `addStructuredInputOptions`; JSON only, D246).
#[derive(Args, Clone)]
pub struct GwStructuredArgs {
    /// Advanced JSON request base; named flags override it
    #[arg(long, value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub file: Option<OsString>,
    /// Set a typed JSON value at a request path (repeatable)
    #[arg(long, value_name = "path=value", allow_hyphen_values = true)]
    pub set: Vec<String>,
    /// Set a literal string at a request path (repeatable)
    #[arg(
        long = "set-string",
        value_name = "path=value",
        allow_hyphen_values = true
    )]
    pub set_string: Vec<String>,
}

/// `<id> [--force]`: a confirmed delete (§19.3).
#[derive(Args, Clone)]
pub struct GwIdForceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// `<id> [--workspace <uuid>] [--force]`: a confirmed control-plane delete with optional workspace scoping.
#[derive(Args, Clone)]
pub struct GwIdForceWorkspaceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Workspace UUID for control-plane scoping (?workspace_id=<uuid>)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}

/// The one-time credential destination (§19.11, D237); `--show-secret` is refused.
#[derive(Args, Clone)]
pub struct GwSecretArgs {
    /// New private file (mode 0600) that receives the one-time credential; never overwritten (the credential is never printed)
    #[arg(long = "secret-output", value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub secret_output: Option<OsString>,
    #[arg(long = "show-secret", hide = true)]
    pub show_secret: bool,
}

/// An optional `--organisation-id` defaulting to the tenant's `mgmtTsgId` (D245).
#[derive(Args, Clone)]
pub struct GwOrganisationArgs {
    /// Numeric TSG id (default: the selected tenant's mgmtTsgId; another value is refused)
    #[arg(
        long = "organisation-id",
        value_name = "tsg",
        allow_hyphen_values = true
    )]
    pub organisation_id: Option<String>,
}

/// `configs create` (§19.10).
#[derive(Args, Clone)]
pub struct GwConfigCreateArgs {
    /// Config name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Workspace UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `configs update <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwConfigUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// New config name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// New config status
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Option<String>,
    /// New workspace UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `guardrails create` (§19.10).
#[derive(Args, Clone)]
pub struct GwGuardrailCreateArgs {
    /// Guardrail actions object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub actions: Option<String>,
    /// Guardrail checks array
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub checks: Option<String>,
    /// Guardrail name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Workspace UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `guardrails update <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwGuardrailUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Guardrail actions object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub actions: Option<String>,
    /// Guardrail checks array
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub checks: Option<String>,
    /// Guardrail name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Workspace UUID for control-plane scoping (?workspace_id=<uuid>)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `providers create` (§19.10; no `--reset-usage`, D245).
#[derive(Args, Clone)]
pub struct GwProviderCreateArgs {
    /// Provider catalog UUID
    #[arg(
        long = "ai-provider-id",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub ai_provider_id: Option<String>,
    /// Expiration as ISO-8601
    #[arg(long = "expires-at", value_name = "iso", allow_hyphen_values = true)]
    pub expires_at: Option<String>,
    /// Organisation integration UUID
    #[arg(
        long = "integration-id",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub integration_id: Option<String>,
    /// Provider binding name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Operator note
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub note: Option<String>,
    /// Rate-limit object
    #[arg(long = "rate-limit", value_name = "json", allow_hyphen_values = true)]
    pub rate_limit: Option<String>,
    /// Provider binding slug
    #[arg(long, value_name = "slug", allow_hyphen_values = true)]
    pub slug: Option<String>,
    /// Usage-limit object
    #[arg(long = "usage-limit", value_name = "json", allow_hyphen_values = true)]
    pub usage_limit: Option<String>,
    /// Workspace UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `providers update <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwProviderUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Expiration as ISO-8601
    #[arg(long = "expires-at", value_name = "iso", allow_hyphen_values = true)]
    pub expires_at: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Provider binding name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Operator note
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub note: Option<String>,
    /// Rate-limit object
    #[arg(long = "rate-limit", value_name = "json", allow_hyphen_values = true)]
    pub rate_limit: Option<String>,
    /// Reset accumulated usage: true or false
    #[arg(
        long = "reset-usage",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub reset_usage: Option<String>,
    /// Usage-limit object
    #[arg(long = "usage-limit", value_name = "json", allow_hyphen_values = true)]
    pub usage_limit: Option<String>,
    /// Workspace UUID for control-plane scoping (?workspace_id=<uuid>)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// The fields of `api-keys service|user create` (§19.11).
#[derive(Args, Clone)]
pub struct GwKeyCreateArgs {
    /// Comma-separated alert email addresses
    #[arg(
        long = "alert-emails",
        value_name = "emails",
        allow_hyphen_values = true
    )]
    pub alert_emails: Option<String>,
    /// Credential description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Expiration as ISO-8601
    #[arg(long = "expires-at", value_name = "iso", allow_hyphen_values = true)]
    pub expires_at: Option<String>,
    /// Credential name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    #[command(flatten)]
    pub organisation: GwOrganisationArgs,
    /// Comma-separated scopes (known: agents.invoke, completions.write, logs.write, mcp.invoke, prompts.render)
    #[arg(long, value_name = "scopes", allow_hyphen_values = true)]
    pub scopes: Option<String>,
    #[command(flatten)]
    pub secret: GwSecretArgs,
    /// Required credential type (may also be supplied through --file or --set)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub kind: Option<String>,
    /// Workspace UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `api-keys service create` (§19.11).
#[derive(Args, Clone)]
pub struct GwServiceKeyCreateArgs {
    /// Validate and preview locally without creating a key or contacting the service
    #[arg(long)]
    pub dry_run: bool,
    #[command(flatten)]
    pub key: GwKeyCreateArgs,
}

/// `api-keys user create` (§19.11).
#[derive(Args, Clone)]
pub struct GwUserKeyCreateArgs {
    #[command(flatten)]
    pub key: GwKeyCreateArgs,
    /// User UUID
    #[arg(long = "user-id", value_name = "uuid", allow_hyphen_values = true)]
    pub user_id: Option<String>,
}

/// `api-keys service|user update <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwKeyUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Comma-separated alert email addresses
    #[arg(
        long = "alert-emails",
        value_name = "emails",
        allow_hyphen_values = true
    )]
    pub alert_emails: Option<String>,
    /// Credential description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Expiration as ISO-8601
    #[arg(long = "expires-at", value_name = "iso", allow_hyphen_values = true)]
    pub expires_at: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Credential name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Reset accumulated usage: true or false
    #[arg(
        long = "reset-usage",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub reset_usage: Option<String>,
    /// Comma-separated scopes (known: agents.invoke, completions.write, logs.write, mcp.invoke, prompts.render)
    #[arg(long, value_name = "scopes", allow_hyphen_values = true)]
    pub scopes: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `api-keys service|user rotate <id>` (§19.11).
#[derive(Args, Clone)]
pub struct GwKeyRotateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub secret: GwSecretArgs,
    /// Credential overlap in milliseconds
    #[arg(long = "transition-ms", value_name = "ms", allow_hyphen_values = true)]
    pub transition_ms: Option<String>,
}

/// `deployments archive <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwDeploymentArchiveArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub organisation: GwOrganisationArgs,
}

/// `deployments create` (§19.11).
#[derive(Args, Clone)]
pub struct GwDeploymentCreateArgs {
    /// Deployment authentication settings object
    #[arg(
        long = "auth-settings",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub auth_settings: Option<String>,
    /// Deployment configuration object
    #[arg(
        long = "deployment-config",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub deployment_config: Option<String>,
    /// Make this the default deployment
    #[arg(
        long = "is-default",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub is_default: Option<String>,
    /// Deployment name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    #[command(flatten)]
    pub organisation: GwOrganisationArgs,
    #[command(flatten)]
    pub secret: GwSecretArgs,
    /// Stable deployment slug
    #[arg(long, value_name = "slug", allow_hyphen_values = true)]
    pub slug: Option<String>,
    /// Deployment type: non_production, production
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub kind: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `deployments update <id>` (§19.10, §19.11).
#[derive(Args, Clone)]
pub struct GwDeploymentUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Validate and preview locally without changing the deployment or contacting the service
    #[arg(long, conflicts_with = "force")]
    pub dry_run: bool,
    /// Deployment authentication settings object
    #[arg(
        long = "auth-settings",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub auth_settings: Option<String>,
    /// Deployment configuration object
    #[arg(
        long = "deployment-config",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub deployment_config: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Make this the default deployment
    #[arg(
        long = "is-default",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub is_default: Option<String>,
    /// Deployment name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Override an existing registration
    #[arg(
        long = "override-existing",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub override_existing: Option<String>,
    /// Rotate deployment authentication
    #[arg(
        long = "rotate-auth",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub rotate_auth: Option<String>,
    #[command(flatten)]
    pub secret: GwSecretArgs,
    /// Deployment status: active, archived
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Option<String>,
    /// Deployment type: non_production, production
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub kind: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// The shared fields of `integrations create|update` (§19.12).
#[derive(Args, Clone)]
pub struct GwIntegrationSharedArgs {
    /// Self-hosted or OpenAI-compatible endpoint (configurations.custom_host)
    #[arg(long = "base-url", value_name = "url", allow_hyphen_values = true)]
    pub base_url: Option<String>,
    /// Provider configuration object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub configurations: Option<String>,
    /// Integration description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Extra header sent to the custom host (repeatable)
    #[arg(long, value_name = "name=value", allow_hyphen_values = true)]
    pub header: Vec<String>,
    /// Inline provider credential (visible in shell history)
    #[arg(long, value_name = "credential", allow_hyphen_values = true)]
    pub key: Option<String>,
    /// Read the provider credential from a file
    #[arg(long = "key-file", value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub key_file: Option<OsString>,
    /// Read the provider credential from piped stdin
    #[arg(long = "key-stdin")]
    pub key_stdin: bool,
    /// Integration name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Secret reference mapping array
    #[arg(
        long = "secret-mappings",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub secret_mappings: Option<String>,
    /// Tag pair key=value (repeatable; keys match [a-zA-Z0-9_-]+)
    #[arg(long, value_name = "key=value", allow_hyphen_values = true)]
    pub tag: Vec<String>,
}

/// `integrations create` (§19.12).
#[derive(Args, Clone)]
pub struct GwIntegrationCreateArgs {
    /// Provider catalog slug (see 'integrations providers') or UUID
    #[arg(
        long = "ai-provider",
        value_name = "slug-or-uuid",
        allow_hyphen_values = true
    )]
    pub ai_provider: Option<String>,
    /// Provider catalog UUID
    #[arg(
        long = "ai-provider-id",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub ai_provider_id: Option<String>,
    #[command(flatten)]
    pub shared: GwIntegrationSharedArgs,
    #[command(flatten)]
    pub organisation: GwOrganisationArgs,
    /// Stable integration slug
    #[arg(long, value_name = "slug", allow_hyphen_values = true)]
    pub slug: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `integrations update <id>` (§19.12).
#[derive(Args, Clone)]
pub struct GwIntegrationUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Clear all integration tags (sets tags to null)
    #[arg(long = "clear-tags")]
    pub clear_tags: bool,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub shared: GwIntegrationSharedArgs,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `integrations delete|rm <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwIntegrationDeleteArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub organisation: GwOrganisationArgs,
}

/// `integrations models set <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwModelsSetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Allow every model: true or false
    #[arg(
        long = "allow-all-models",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub allow_all_models: Option<String>,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Model binding (repeatable)
    #[arg(long, value_name = "slug=enabled", allow_hyphen_values = true)]
    pub model: Vec<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `integrations workspaces set <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwIntegrationWorkspacesSetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Create defaults for new bindings
    #[arg(
        long = "create-default-provider",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub create_default_provider: Option<String>,
    /// Default provider slug
    #[arg(
        long = "default-provider-slug",
        value_name = "slug",
        allow_hyphen_values = true
    )]
    pub default_provider_slug: Option<String>,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Enable or disable the integration for every workspace created in the future: true or false (not sent when omitted)
    #[arg(
        long = "global-access",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub global_access: Option<String>,
    /// Preserve bindings not named by this command
    #[arg(long = "preserve-existing")]
    pub preserve_existing: bool,
    /// Workspace binding (repeatable)
    #[arg(
        long = "workspace-binding",
        value_name = "id=enabled",
        allow_hyphen_values = true
    )]
    pub workspace_binding: Vec<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `mcp integrations create` (§19.10).
#[derive(Args, Clone)]
pub struct GwMcpCreateArgs {
    /// Authentication type (known: headers, none, oauth_auto, oauth_client_credentials)
    #[arg(long = "auth-type", value_name = "type", allow_hyphen_values = true)]
    pub auth_type: Option<String>,
    /// MCP authentication/configuration object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub configurations: Option<String>,
    /// Integration description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Integration name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    #[command(flatten)]
    pub organisation: GwOrganisationArgs,
    /// Secret reference mapping array
    #[arg(
        long = "secret-mappings",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub secret_mappings: Option<String>,
    /// Stable integration slug
    #[arg(long, value_name = "slug", allow_hyphen_values = true)]
    pub slug: Option<String>,
    /// Tag pair key=value (repeatable; keys match [a-zA-Z0-9_-]+)
    #[arg(long, value_name = "key=value", allow_hyphen_values = true)]
    pub tag: Vec<String>,
    /// Transport (known: http, interactive, sse)
    #[arg(long, value_name = "transport", allow_hyphen_values = true)]
    pub transport: Option<String>,
    /// MCP server URL
    #[arg(long, value_name = "url", allow_hyphen_values = true)]
    pub url: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `mcp integrations update <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwMcpUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Authentication type (known: headers, none, oauth_auto, oauth_client_credentials)
    #[arg(long = "auth-type", value_name = "type", allow_hyphen_values = true)]
    pub auth_type: Option<String>,
    /// Clear all MCP integration tags (sets tags to null)
    #[arg(long = "clear-tags")]
    pub clear_tags: bool,
    /// MCP authentication/configuration object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub configurations: Option<String>,
    /// Integration description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Integration name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Secret reference mapping array
    #[arg(
        long = "secret-mappings",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub secret_mappings: Option<String>,
    /// Tag pair key=value (repeatable; keys match [a-zA-Z0-9_-]+)
    #[arg(long, value_name = "key=value", allow_hyphen_values = true)]
    pub tag: Vec<String>,
    /// Transport (known: http, interactive, sse)
    #[arg(long, value_name = "transport", allow_hyphen_values = true)]
    pub transport: Option<String>,
    /// MCP server URL
    #[arg(long, value_name = "url", allow_hyphen_values = true)]
    pub url: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `mcp integrations capabilities set <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwCapabilitiesSetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Capability binding (repeatable; type: prompt, resource, tool)
    #[arg(long, value_name = "type:name=enabled", allow_hyphen_values = true)]
    pub capability: Vec<String>,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `mcp integrations workspaces set <id>` (§19.10).
#[derive(Args, Clone)]
pub struct GwMcpWorkspacesSetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Enable or disable the integration for every workspace created in the future: true or false (not sent when omitted)
    #[arg(
        long = "global-access",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub global_access: Option<String>,
    /// Preserve bindings not named by this command
    #[arg(long = "preserve-existing")]
    pub preserve_existing: bool,
    /// Workspace binding (repeatable)
    #[arg(
        long = "workspace-binding",
        value_name = "id=enabled",
        allow_hyphen_values = true
    )]
    pub workspace_binding: Vec<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `organisations self update` (§19.10).
#[derive(Args, Clone)]
pub struct GwOrganisationUpdateArgs {
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Organisation name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `organisations auth-settings update` (§19.10).
#[derive(Args, Clone)]
pub struct GwAuthSettingsUpdateArgs {
    /// Authentication settings object
    #[arg(
        long = "auth-settings",
        value_name = "json",
        allow_hyphen_values = true
    )]
    pub auth_settings: Option<String>,
    /// Comma-separated allowed domains
    #[arg(long, value_name = "domains", allow_hyphen_values = true)]
    pub domains: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// SCIM token
    #[arg(long = "scim-token", value_name = "token", allow_hyphen_values = true)]
    pub scim_token: Option<String>,
    #[command(flatten)]
    pub tsg: GwTsgArgs,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `plugins create` (§19.10).
#[derive(Args, Clone)]
pub struct GwPluginCreateArgs {
    /// Plugin credential (repeatable; treated as sensitive)
    #[arg(long, value_name = "key=value", allow_hyphen_values = true)]
    pub credential: Vec<String>,
    /// Integration UUID
    #[arg(
        long = "integration-id",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub integration_id: Option<String>,
    #[command(flatten)]
    pub organisation: GwOrganisationArgs,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `admin-guardrails create` (§19.13).
#[derive(Args, Clone)]
pub struct GwAdminGuardrailCreateArgs {
    /// Actions object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub actions: Option<String>,
    /// Checks array
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub checks: Option<String>,
    /// Guardrail name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Optional organisation UUID, not the numeric TSG
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub organisation: Option<String>,
    /// llm or mcp_tools
    #[arg(long, value_name = "target", allow_hyphen_values = true)]
    pub target: Option<String>,
    /// Optional workspace UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `admin-guardrails update <id>` (§19.13).
#[derive(Args, Clone)]
pub struct GwAdminGuardrailUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Actions object
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub actions: Option<String>,
    /// Checks array
    #[arg(long, value_name = "json", allow_hyphen_values = true)]
    pub checks: Option<String>,
    /// Guardrail name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Workspace UUID for control-plane scoping (?workspace_id=<uuid>)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `admin-guardrails mcp-servers sync <guardrail-id>` (§19.13).
#[derive(Args, Clone)]
pub struct GwMcpSyncArgs {
    #[arg(value_name = "guardrail-id")]
    pub id: String,
    /// Skip replacement confirmation
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// `admin-guardrails mcp-servers upsert <guardrail-id> <server-id>` (§19.13).
#[derive(Args, Clone)]
pub struct GwMcpUpsertArgs {
    #[arg(value_name = "guardrail-id")]
    pub id: String,
    #[arg(value_name = "server-id")]
    pub server: String,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

/// One positional `<id>` (UUID-checked during planning, §19.3).
#[derive(Args, Clone)]
pub struct GwIdArgs {
    #[arg(value_name = "id")]
    pub id: String,
}

/// One positional `<id>` with an optional control-plane `--workspace <uuid>` scope.
#[derive(Args, Clone)]
pub struct GwIdWorkspaceArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Workspace UUID for control-plane scoping (?workspace_id=<uuid>)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
}

/// A required `--workspace <uuid>` (the workspace-scoped lists).
#[derive(Args, Clone)]
pub struct GwWorkspaceUuidArgs {
    /// Workspace UUID
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: String,
}

/// The hidden `--reveal-sensitive` of the reads where airs refuses it (D238).
#[derive(Args, Clone)]
pub struct GwRefusedRevealArgs {
    #[arg(long = "reveal-sensitive", hide = true)]
    pub reveal_sensitive: bool,
}

/// An optional `--tsg-id` defaulting to the tenant's `mgmtTsgId` (D245).
#[derive(Args, Clone)]
pub struct GwTsgArgs {
    /// Numeric TSG id (default: the selected tenant's mgmtTsgId; another value is refused)
    #[arg(long = "tsg-id", value_name = "tsg", allow_hyphen_values = true)]
    pub tsg_id: Option<String>,
}

#[derive(Args)]
pub struct GwApiKeysGroup {
    #[command(subcommand)]
    pub command: Option<GwApiKeysCommand>,
}

#[derive(Subcommand)]
pub enum GwApiKeysCommand {
    /// Manage service API keys
    Service(GwServiceKeysGroup),
    /// Manage user API keys
    User(GwUserKeysGroup),
}

#[derive(Args)]
pub struct GwServiceKeysGroup {
    #[command(subcommand)]
    pub command: Option<GwServiceKeysCommand>,
}

#[derive(Subcommand)]
pub enum GwServiceKeysCommand {
    /// Create a service API key from structured flags
    Create(Box<GwServiceKeyCreateArgs>),
    /// Revoke a service API key
    #[command(visible_alias = "rm")]
    Delete(GwIdForceArgs),
    /// Get one service API key
    Get(GwApiKeyGetArgs),
    /// List service API keys in a workspace (data plane)
    #[command(visible_alias = "ls")]
    List(GwApiKeyListArgs),
    /// Rotate a service API key
    Rotate(GwKeyRotateArgs),
    /// Update a service API key with structured flags
    Update(Box<GwKeyUpdateArgs>),
}

#[derive(Args)]
pub struct GwUserKeysGroup {
    #[command(subcommand)]
    pub command: Option<GwUserKeysCommand>,
}

#[derive(Subcommand)]
pub enum GwUserKeysCommand {
    /// Create a user API key from structured flags
    Create(Box<GwUserKeyCreateArgs>),
    /// Revoke a user API key
    #[command(visible_alias = "rm")]
    Delete(GwIdForceArgs),
    /// Get one user API key
    Get(GwApiKeyGetArgs),
    /// List user API keys in a workspace (data plane)
    #[command(visible_alias = "ls")]
    List(GwApiKeyListArgs),
    /// Rotate a user API key
    Rotate(GwKeyRotateArgs),
    /// Update a user API key with structured flags
    Update(Box<GwKeyUpdateArgs>),
}

#[derive(Args, Clone)]
pub struct GwApiKeyGetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub reveal: GwRefusedRevealArgs,
}

#[derive(Args, Clone)]
pub struct GwApiKeyListArgs {
    #[command(flatten)]
    pub reveal: GwRefusedRevealArgs,
    #[command(flatten)]
    pub workspace: GwWorkspaceUuidArgs,
}

#[derive(Args)]
pub struct GwAuditLogsGroup {
    #[command(subcommand)]
    pub command: Option<GwAuditLogsCommand>,
}

#[derive(Subcommand)]
pub enum GwAuditLogsCommand {
    /// List audit activity for a UTC time window (admin plane)
    #[command(visible_alias = "ls")]
    List(GwAuditLogsListArgs),
}

#[derive(Args, Clone)]
pub struct GwAuditLogsListArgs {
    /// Rolling window in days (default: "7")
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub days: Option<String>,
    /// Window end as ISO-8601
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Show request fields; credentials inside them stay withheld
    #[arg(long = "reveal-sensitive")]
    pub reveal_sensitive: bool,
    /// Window start as ISO-8601
    #[arg(long, value_name = "iso", allow_hyphen_values = true)]
    pub start: Option<String>,
}

#[derive(Args)]
pub struct GwConfigsGroup {
    #[command(subcommand)]
    pub command: Option<GwConfigsCommand>,
}

#[derive(Subcommand)]
pub enum GwConfigsCommand {
    /// Create a config from structured flags
    Create(Box<GwConfigCreateArgs>),
    /// Permanently delete this resource
    #[command(visible_alias = "rm")]
    Delete(GwIdForceWorkspaceArgs),
    /// Get one config by UUID (data plane)
    Get(GwIdWorkspaceArgs),
    /// List configs in a workspace (data plane)
    #[command(visible_alias = "ls")]
    List(GwWorkspaceUuidArgs),
    /// Update a config with structured flags
    Update(Box<GwConfigUpdateArgs>),
    /// List immutable config versions
    Versions(GwIdWorkspaceArgs),
}

#[derive(Args)]
pub struct GwDeploymentsGroup {
    #[command(subcommand)]
    pub command: Option<GwDeploymentsCommand>,
}

#[derive(Subcommand)]
pub enum GwDeploymentsCommand {
    /// Archive a deployment registration
    Archive(GwDeploymentArchiveArgs),
    /// Register a self-hosted deployment from structured flags
    Create(Box<GwDeploymentCreateArgs>),
    /// Get a deployment by UUID (admin plane)
    Get(GwIdArgs),
    /// List deployments (admin plane)
    #[command(visible_alias = "ls")]
    List,
    /// Run the optional control-plane ingress diagnostic
    Ping(GwIdArgs),
    /// Update a deployment registration with structured flags
    Update(Box<GwDeploymentUpdateArgs>),
}

#[derive(Args)]
pub struct GwEgressAllowlistGroup {
    #[command(subcommand)]
    pub command: Option<GwEgressAllowlistCommand>,
}

#[derive(Subcommand)]
pub enum GwEgressAllowlistCommand {
    /// Add a domain to the organisation egress allowlist
    Create(Box<GwEgressAllowlistCreateArgs>),
    /// Permanently delete an egress allowlist entry
    #[command(visible_alias = "rm")]
    Delete(GwIdForceArgs),
    /// Read one egress allowlist entry by UUID
    Get(GwIdArgs),
    /// List organisation egress allowlist entries (admin plane)
    #[command(visible_alias = "ls")]
    List(GwEgressAllowlistListArgs),
    /// Update an egress allowlist entry's domain or description
    Update(Box<GwEgressAllowlistUpdateArgs>),
}

#[derive(Args, Clone)]
pub struct GwEgressAllowlistListArgs {
    /// Zero-based page number
    #[arg(
        long = "current-page",
        value_name = "number",
        allow_hyphen_values = true
    )]
    pub current_page: Option<String>,
    /// Page size, 1–1000
    #[arg(long = "page-size", value_name = "number", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Search query substring
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub search: Option<String>,
}

#[derive(Args, Clone)]
pub struct GwEgressAllowlistCreateArgs {
    /// Entry description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Domain to allow
    #[arg(long, value_name = "domain", allow_hyphen_values = true)]
    pub domain: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

#[derive(Args, Clone)]
pub struct GwEgressAllowlistUpdateArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Clear the description to null
    #[arg(long = "clear-description")]
    pub clear_description: bool,
    /// New entry description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// New domain
    #[arg(long, value_name = "domain", allow_hyphen_values = true)]
    pub domain: Option<String>,
    #[command(flatten)]
    pub input: GwStructuredArgs,
}

#[derive(Args)]
pub struct GwGuardrailsGroup {
    #[command(subcommand)]
    pub command: Option<GwGuardrailsCommand>,
}

#[derive(Subcommand)]
pub enum GwGuardrailsCommand {
    /// Get available guardrail evaluator schemas (not enabled policies)
    Catalog,
    /// Create a guardrail from structured flags
    Create(Box<GwGuardrailCreateArgs>),
    /// Permanently delete this resource
    #[command(visible_alias = "rm")]
    Delete(GwIdForceWorkspaceArgs),
    /// Get one guardrail by UUID (data plane)
    Get(GwIdWorkspaceArgs),
    /// List guardrails in a workspace (data plane)
    #[command(visible_alias = "ls")]
    List(GwWorkspaceUuidArgs),
    /// Update a guardrail with structured flags
    Update(Box<GwGuardrailUpdateArgs>),
}

#[derive(Args)]
pub struct GwIntegrationsGroup {
    #[command(subcommand)]
    pub command: Option<GwIntegrationsCommand>,
}

#[derive(Subcommand)]
pub enum GwIntegrationsCommand {
    /// Create an integration from structured flags
    Create(Box<GwIntegrationCreateArgs>),
    /// Permanently delete this integration
    #[command(visible_alias = "rm")]
    Delete(GwIntegrationDeleteArgs),
    /// Get a provider integration by UUID
    Get(GwIdArgs),
    /// List provider integrations (admin plane)
    #[command(visible_alias = "ls")]
    List(GwIntegrationsListArgs),
    /// Inspect or replace model bindings
    Models(GwIntegrationModelsGroup),
    /// List the provider catalog: the slug or UUID that --ai-provider accepts
    Providers,
    /// Update an integration with structured flags
    Update(Box<GwIntegrationUpdateArgs>),
    /// Inspect or replace workspace bindings
    Workspaces(GwIntegrationWorkspacesGroup),
}

#[derive(Args, Clone)]
pub struct GwIntegrationsListArgs {
    /// Zero-based page number
    #[arg(
        long = "current-page",
        value_name = "number",
        allow_hyphen_values = true
    )]
    pub current_page: Option<String>,
    /// Page size, 1–1000
    #[arg(long = "page-size", value_name = "number", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Tag filter pair key=value (repeatable; matches integrations carrying every pair)
    #[arg(long, value_name = "key=value", allow_hyphen_values = true)]
    pub tag: Vec<String>,
    /// Integration scope type: workspace, organisation, or all
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub scope_type: Option<String>,
    /// Workspace UUID filter
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
}

#[derive(Args)]
pub struct GwIntegrationModelsGroup {
    #[command(subcommand)]
    pub command: Option<GwIntegrationModelsCommand>,
}

#[derive(Subcommand)]
pub enum GwIntegrationModelsCommand {
    /// List models for an integration
    #[command(visible_alias = "ls")]
    List(GwIdArgs),
    /// Replace model bindings
    Set(Box<GwModelsSetArgs>),
}

#[derive(Args)]
pub struct GwIntegrationWorkspacesGroup {
    #[command(subcommand)]
    pub command: Option<GwIntegrationWorkspacesCommand>,
}

#[derive(Subcommand)]
pub enum GwIntegrationWorkspacesCommand {
    /// List workspace bindings
    #[command(visible_alias = "ls")]
    List(GwIdArgs),
    /// Replace workspace bindings
    Set(Box<GwIntegrationWorkspacesSetArgs>),
}

#[derive(Args)]
pub struct GwMcpGroup {
    #[command(subcommand)]
    pub command: Option<GwMcpCommand>,
}

#[derive(Subcommand)]
pub enum GwMcpCommand {
    /// Manage MCP server integrations
    Integrations(GwMcpIntegrationsGroup),
}

#[derive(Args)]
pub struct GwMcpIntegrationsGroup {
    #[command(subcommand)]
    pub command: Option<GwMcpIntegrationsCommand>,
}

#[derive(Subcommand)]
pub enum GwMcpIntegrationsCommand {
    /// Inspect or replace MCP capabilities
    Capabilities(GwMcpCapabilitiesGroup),
    /// Create a MCP integration from structured flags
    Create(Box<GwMcpCreateArgs>),
    /// Permanently delete this resource
    #[command(visible_alias = "rm")]
    Delete(GwIdForceArgs),
    /// Get an MCP integration by UUID
    Get(GwIdArgs),
    /// List MCP integrations (admin plane)
    #[command(visible_alias = "ls")]
    List(GwMcpIntegrationsListArgs),
    /// Get discovered MCP metadata
    Metadata(GwIdArgs),
    /// Update a MCP integration with structured flags
    Update(Box<GwMcpUpdateArgs>),
    /// Inspect or replace MCP workspace access
    Workspaces(GwMcpWorkspacesGroup),
}

#[derive(Args, Clone)]
pub struct GwMcpIntegrationsListArgs {
    /// Zero-based page number
    #[arg(
        long = "current-page",
        value_name = "number",
        allow_hyphen_values = true
    )]
    pub current_page: Option<String>,
    /// Organisation UUID filter
    #[arg(
        long = "organisation-id",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub organisation_id: Option<String>,
    /// Page size, 1–1000
    #[arg(long = "page-size", value_name = "number", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Search query substring
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub search: Option<String>,
    /// Tag filter pair key=value (repeatable; matches integrations carrying every pair)
    #[arg(long, value_name = "key=value", allow_hyphen_values = true)]
    pub tag: Vec<String>,
    /// Integration scope type: workspace, organisation, or all
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub scope_type: Option<String>,
    /// Workspace UUID filter
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
}

#[derive(Args)]
pub struct GwMcpCapabilitiesGroup {
    #[command(subcommand)]
    pub command: Option<GwMcpCapabilitiesCommand>,
}

#[derive(Subcommand)]
pub enum GwMcpCapabilitiesCommand {
    /// List discovered MCP capabilities
    #[command(visible_alias = "ls")]
    List(GwIdArgs),
    /// Replace enabled MCP capabilities
    Set(Box<GwCapabilitiesSetArgs>),
}

#[derive(Args)]
pub struct GwMcpWorkspacesGroup {
    #[command(subcommand)]
    pub command: Option<GwMcpWorkspacesCommand>,
}

#[derive(Subcommand)]
pub enum GwMcpWorkspacesCommand {
    /// Read workspace access from integration detail
    #[command(visible_alias = "ls")]
    List(GwIdArgs),
    /// Replace MCP workspace access
    Set(Box<GwMcpWorkspacesSetArgs>),
}

#[derive(Args)]
pub struct GwOrganisationsGroup {
    #[command(subcommand)]
    pub command: Option<GwOrganisationsCommand>,
}

#[derive(Subcommand)]
pub enum GwOrganisationsCommand {
    /// Manage organisation authentication settings
    AuthSettings(GwAuthSettingsGroup),
    /// Get organisation dashboard info (settings redacted)
    Info(GwTsgArgs),
    /// Manage the current organisation
    #[command(name = "self")]
    SelfOrg(GwOrganisationSelfGroup),
}

#[derive(Args)]
pub struct GwAuthSettingsGroup {
    #[command(subcommand)]
    pub command: Option<GwAuthSettingsCommand>,
}

#[derive(Subcommand)]
pub enum GwAuthSettingsCommand {
    /// Get authentication settings
    Get(GwAuthSettingsGetArgs),
    /// Update authentication settings with structured flags
    Update(Box<GwAuthSettingsUpdateArgs>),
}

#[derive(Args, Clone)]
pub struct GwAuthSettingsGetArgs {
    #[command(flatten)]
    pub reveal: GwRefusedRevealArgs,
    #[command(flatten)]
    pub tsg: GwTsgArgs,
}

#[derive(Args)]
pub struct GwOrganisationSelfGroup {
    #[command(subcommand)]
    pub command: Option<GwOrganisationSelfCommand>,
}

#[derive(Subcommand)]
pub enum GwOrganisationSelfCommand {
    /// Get the current organisation
    Get,
    /// Update the current organisation with structured flags
    Update(Box<GwOrganisationUpdateArgs>),
}

#[derive(Args)]
pub struct GwPluginsGroup {
    #[command(subcommand)]
    pub command: Option<GwPluginsCommand>,
}

#[derive(Subcommand)]
pub enum GwPluginsCommand {
    /// Install a gateway plugin from structured flags
    Create(Box<GwPluginCreateArgs>),
    /// List installed gateway plugins
    #[command(visible_alias = "ls")]
    List,
}

#[derive(Args)]
pub struct GwProvidersGroup {
    #[command(subcommand)]
    pub command: Option<GwProvidersCommand>,
}

#[derive(Subcommand)]
pub enum GwProvidersCommand {
    /// Create a provider from structured flags
    Create(Box<GwProviderCreateArgs>),
    /// Permanently delete this resource
    #[command(visible_alias = "rm")]
    Delete(GwIdForceWorkspaceArgs),
    /// Get one provider by UUID (data plane)
    Get(GwProviderGetArgs),
    /// List providers in a workspace (data plane)
    #[command(visible_alias = "ls")]
    List(GwWorkspaceUuidArgs),
    /// Update a provider with structured flags
    Update(Box<GwProviderUpdateArgs>),
}

#[derive(Args, Clone)]
pub struct GwProviderGetArgs {
    #[arg(value_name = "id")]
    pub id: String,
    /// Workspace UUID for control-plane scoping (?workspace_id=<uuid>)
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    #[command(flatten)]
    pub reveal: GwRefusedRevealArgs,
}

#[derive(Args)]
pub struct GwAdminGuardrailsGroup {
    #[command(subcommand)]
    pub command: Option<GwAdminGuardrailsCommand>,
}

#[derive(Subcommand)]
pub enum GwAdminGuardrailsCommand {
    /// Create an admin guardrail (specification-tested; no workspace fallback)
    Create(Box<GwAdminGuardrailCreateArgs>),
    /// Permanently delete an admin guardrail
    #[command(visible_alias = "rm")]
    Delete(GwIdForceArgs),
    /// Read an admin guardrail by UUID
    Get(GwIdArgs),
    /// List organisation guardrails; optional workspace filtering may be denied by policy
    #[command(visible_alias = "ls")]
    List(GwAdminGuardrailListArgs),
    /// Manage admin guardrail MCP mappings; does not sign in to MCP
    McpServers(GwAdminMcpServersGroup),
    /// Update an admin guardrail (specification-tested)
    Update(Box<GwAdminGuardrailUpdateArgs>),
}

#[derive(Args, Clone)]
pub struct GwAdminGuardrailListArgs {
    /// Zero-based page number
    #[arg(
        long = "current-page",
        value_name = "number",
        allow_hyphen_values = true
    )]
    pub current_page: Option<String>,
    /// Page size, 1–1000
    #[arg(long = "page-size", value_name = "number", allow_hyphen_values = true)]
    pub page_size: Option<String>,
    /// Optional workspace UUID filter
    #[arg(long, value_name = "uuid", allow_hyphen_values = true)]
    pub workspace: Option<String>,
}

#[derive(Args)]
pub struct GwAdminMcpServersGroup {
    #[command(subcommand)]
    pub command: Option<GwAdminMcpServersCommand>,
}

#[derive(Subcommand)]
pub enum GwAdminMcpServersCommand {
    /// List MCP mappings
    #[command(visible_alias = "ls")]
    List(GwGuardrailIdArgs),
    /// Replace all mappings (specification-tested)
    Sync(GwMcpSyncArgs),
    /// Set one mapping (specification-tested)
    Upsert(GwMcpUpsertArgs),
}

#[derive(Args, Clone)]
pub struct GwGuardrailIdArgs {
    #[arg(value_name = "guardrail-id")]
    pub id: String,
}
