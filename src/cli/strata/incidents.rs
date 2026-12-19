//! CLI definitions for `airs strata incidents` (`/incidents/v1`, `docs/STRATA_CLI_DESIGN.md` §6).

use clap::{Args, Subcommand};

const INCIDENTS_EXAMPLES: &str = "Examples:
  $ airs strata incidents search --severity Critical,High --status Raised --page-size 25
  $ airs strata incidents search --region europe --product PrismaAccess --output json
  $ airs strata incidents get inc-12345 --region americas";

#[derive(Args, Clone)]
#[command(after_help = INCIDENTS_EXAMPLES)]
pub struct IncidentsGroup {
    #[command(subcommand)]
    pub command: Option<IncidentsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum IncidentsCommand {
    /// Search unified Strata Cloud Manager incidents (`POST /incidents/v1/search`)
    Search(IncidentSearchArgs),
    /// Get detailed information for a single incident (`GET /incidents/v1/details/{id}`)
    Get(IncidentGetArgs),
}

#[derive(Args, Clone, Debug)]
pub struct IncidentSearchArgs {
    /// Override `X-PANW-Region` routing header (default from tenant `strataRegion` or `americas`)
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Filter by incident status (repeatable or comma-separated, e.g. `Raised,Cleared`)
    #[arg(long, value_name = "status")]
    pub status: Vec<String>,
    /// Filter by severity (repeatable or comma-separated, e.g. `Critical,High`)
    #[arg(long, value_name = "severity")]
    pub severity: Vec<String>,
    /// Filter by product (repeatable or comma-separated)
    #[arg(long, value_name = "product")]
    pub product: Vec<String>,
    /// Raw filter rule (`property=...,operator=...,values=[...]` or JSON, repeatable; overrides convenience filters)
    #[arg(long, value_name = "spec")]
    pub filter_rule: Vec<String>,
    /// Sort order entry (`property=updated_time,order=desc` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub order_by: Vec<String>,
    /// Number of incidents per page (1–1000, default 50)
    #[arg(long, value_name = "n")]
    pub page_size: Option<String>,
    /// 1-based page number (default 1)
    #[arg(long, value_name = "n")]
    pub page_number: Option<String>,
    /// Optional raw JSON or YAML `IncidentSearchRequestModel` file (`-` for stdin)
    #[arg(long, value_name = "path")]
    pub file: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct IncidentGetArgs {
    /// Incident identifier
    #[arg(value_name = "incident-id")]
    pub incident_id: String,
    /// Override `X-PANW-Region` routing header (default from tenant `strataRegion` or `americas`)
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
}
