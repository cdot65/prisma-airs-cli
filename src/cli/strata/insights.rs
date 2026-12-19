//! CLI definitions for `airs strata insights` (Prisma Access Insights v3.0 alerts and generic
//! resource queries, `docs/STRATA_CLI_DESIGN.md` §6).

use crate::cli::StrataOverridesArgs;
use clap::{Args, Subcommand};

const INSIGHTS_EXAMPLES: &str = "Examples:
  $ airs strata insights alerts list --severity Critical,High --start-time 7 --max-results 50
  $ airs strata insights alerts stats --time-range 30 --group-by severity
  $ airs strata insights alerts timeline --time-range 7 --interval day --region europe
  $ airs strata insights alerts query --resource prisma_sase_external_alerts_current --count 20 --property property=alert_id";

#[derive(Args, Clone)]
#[command(after_help = INSIGHTS_EXAMPLES)]
pub struct InsightsGroup {
    #[command(subcommand)]
    pub command: Option<InsightsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum InsightsCommand {
    /// Query Prisma Access Insights v3.0 alerts and resource endpoints
    #[command(visible_alias = "alert")]
    Alerts(InsightsAlertsGroup),
}

#[derive(Args, Clone)]
pub struct InsightsAlertsGroup {
    #[command(subcommand)]
    pub command: Option<InsightsAlertsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum InsightsAlertsCommand {
    /// List alerts with typed filters
    List(InsightsAlertsListArgs),
    /// Fetch a single alert by `alert_id`
    Get(InsightsAlertsGetArgs),
    /// Aggregate grouped alert counts (`distinct_count`)
    #[command(visible_alias = "statistics")]
    Stats(InsightsAlertsStatsArgs),
    /// Retrieve time-bucketed alert timeline histogram statistics
    Timeline(InsightsAlertsTimelineArgs),
    /// Execute a custom Insights v3.0 query against alerts or any `--resource` path
    Query(InsightsAlertsQueryArgs),
}

#[derive(Args, Clone, Debug)]
pub struct InsightsAlertsListArgs {
    /// Override `X-PANW-Region` routing header (default from tenant `strataRegion` or `americas`)
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Filter by folder name
    #[arg(long, value_name = "folder")]
    pub folder: Option<String>,
    /// Filter by severity (repeatable or comma-separated)
    #[arg(long, value_name = "severity")]
    pub severity: Vec<String>,
    /// Filter by state/status (repeatable or comma-separated, e.g. `Raised,Cleared`)
    #[arg(long, value_name = "status")]
    pub status: Vec<String>,
    /// Filter by alert category
    #[arg(long, value_name = "category")]
    pub category: Option<String>,
    /// Start time: relative days when `< 365`, otherwise Unix epoch seconds
    #[arg(long, value_name = "days-or-epoch")]
    pub start_time: Option<String>,
    /// End time (Unix epoch seconds)
    #[arg(long, value_name = "epoch")]
    pub end_time: Option<String>,
    /// Maximum alerts to return (1–5000, default 100)
    #[arg(long, value_name = "n")]
    pub max_results: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct InsightsAlertsGetArgs {
    /// Alert identifier (`alert_id`)
    #[arg(value_name = "alert-id")]
    pub alert_id: String,
    /// Override `X-PANW-Region` routing header
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct InsightsAlertsStatsArgs {
    /// Override `X-PANW-Region` routing header
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Lookback window in days (1–365, default 30)
    #[arg(long, value_name = "days")]
    pub time_range: Option<String>,
    /// Field to group by (default `severity`)
    #[arg(long, value_name = "field")]
    pub group_by: Option<String>,
    /// Exclude `Notification` severity alerts: true (default) or false
    #[arg(long, value_name = "true|false")]
    pub exclude_notifications: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct InsightsAlertsTimelineArgs {
    /// Override `X-PANW-Region` routing header
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Lookback window in days (1–365, default 7)
    #[arg(long, value_name = "days")]
    pub time_range: Option<String>,
    /// Histogram bucket interval (e.g. `hour`, `day`; default `hour`)
    #[arg(long, value_name = "interval")]
    pub interval: Option<String>,
    /// Alert state filter (default `Raised`)
    #[arg(long, value_name = "status")]
    pub status: Option<String>,
    /// Include all alert states instead of defaulting to `Raised`
    #[arg(long)]
    pub all_statuses: bool,
    /// Exclude `Notification` severity alerts: true (default) or false
    #[arg(long, value_name = "true|false")]
    pub exclude_notifications: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct InsightsAlertsQueryArgs {
    /// Override `X-PANW-Region` routing header
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Insights v3.0 resource path (default `prisma_sase_external_alerts_current`)
    #[arg(long, value_name = "path")]
    pub resource: Option<String>,
    /// Projection property spec (`property=alert_id[,alias=...,function=...]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub property: Vec<String>,
    /// Filter JSON or `k=v` object (e.g. `{"rules":[...]}`)
    #[arg(long, value_name = "spec")]
    pub filter: Option<String>,
    /// Result row count limit (1–5000)
    #[arg(long, value_name = "n")]
    pub count: Option<String>,
    /// Histogram JSON or `k=v` object
    #[arg(long, value_name = "spec")]
    pub histogram: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
