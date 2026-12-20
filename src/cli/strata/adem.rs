//! CLI definitions for `airs strata adem` / `scm strata adem`
//! (Prisma Access ADEM Telemetry v2 — all 13 read-only endpoints).

use clap::{Args, Subcommand};

const ADEM_EXAMPLES: &str = "Examples:
  $ airs strata adem agent-properties --timerange last_7_days --output json
  $ airs strata adem agent-score --endpoint-type muAgent --response-type summary --output json
  $ airs strata adem application-metric --timerange last_24_hours --sub-tenant 2000000001 --output json
  $ airs strata adem zoom-qos --start 2026-01-01T00:00:00Z --end 2026-01-02T00:00:00Z --output json";

#[derive(Args, Clone)]
#[command(after_help = ADEM_EXAMPLES)]
pub struct AdemGroup {
    #[command(subcommand)]
    pub command: Option<AdemCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AdemCommand {
    /// Query ADEM agent metric measurements (`GET /adem/telemetry/v2/measure/agent/metric`)
    AgentMetric(AdemQueryArgs),
    /// Query ADEM agent properties (`GET /adem/telemetry/v2/agent/properties`)
    AgentProperties(AdemQueryArgs),
    /// Query ADEM agent experience scores (`GET /adem/telemetry/v2/measure/agent/score`)
    AgentScore(AdemQueryArgs),
    /// Query ADEM application metric measurements (`GET /adem/telemetry/v2/measure/application/metric`)
    ApplicationMetric(AdemQueryArgs),
    /// Query ADEM application experience scores (`GET /adem/telemetry/v2/measure/application/score`)
    ApplicationScore(AdemQueryArgs),
    /// Query ADEM internet metric measurements (`GET /adem/telemetry/v2/measure/internet/metric`)
    InternetMetric(AdemQueryArgs),
    /// Query ADEM navigation traffic measurements (`GET /adem/telemetry/v2/measure/nav/traffic`)
    NavTraffic(AdemQueryArgs),
    /// Query ADEM route hop path measurements (`GET /adem/telemetry/v2/measure/route/hops`)
    RouteHops(AdemQueryArgs),
    /// Query ADEM Real User Monitoring (RUM) metrics (`GET /adem/telemetry/v2/measure/rum/metric`)
    RumMetric(AdemQueryArgs),
    /// Query ADEM Real User Monitoring (RUM) scores (`GET /adem/telemetry/v2/measure/rum/score`)
    RumScore(AdemQueryArgs),
    /// Query ADEM Zoom participant telemetry (`GET /adem/telemetry/v2/measure/zoom/participant`)
    ZoomParticipant(AdemQueryArgs),
    /// Query ADEM Zoom participant scores (`GET /adem/telemetry/v2/measure/zoom/participant-score`)
    ZoomParticipantScore(AdemQueryArgs),
    /// Query ADEM Zoom QoS telemetry (`GET /adem/telemetry/v2/measure/zoom/qos`)
    ZoomQos(AdemQueryArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct AdemQueryArgs {
    /// Override `Prisma-Tenant` numeric TSG ID (defaults to OAuth/tenant `mgmtTsgId`)
    #[arg(long = "tenant-id", value_name = "tsg-id", allow_hyphen_values = true)]
    pub tenant_id: Option<String>,
    /// Optional `Prisma-SubTenant` numeric sub-tenant TSG ID header
    #[arg(long = "sub-tenant", value_name = "tsg-id", allow_hyphen_values = true)]
    pub sub_tenant: Option<String>,
    /// Optional `Prisma-Client-RequestId` correlation header
    #[arg(long = "request-id", value_name = "id", allow_hyphen_values = true)]
    pub request_id: Option<String>,
    /// Range start timestamp (e.g. RFC 3339 or epoch)
    #[arg(long, value_name = "time", allow_hyphen_values = true)]
    pub start: Option<String>,
    /// Range end timestamp
    #[arg(long, value_name = "time", allow_hyphen_values = true)]
    pub end: Option<String>,
    /// Relative time range (e.g. `last_24_hours`, `last_7_days`)
    #[arg(long, value_name = "range", allow_hyphen_values = true)]
    pub timerange: Option<String>,
    /// Truncate time range (`true` or `false`)
    #[arg(
        long = "truncate-timerange",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub truncate_timerange: Option<String>,
    /// Filter expression (e.g. `all` or ADEM filter query)
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filter: Option<String>,
    /// Result filter expression
    #[arg(
        long = "result-filter",
        value_name = "expr",
        allow_hyphen_values = true
    )]
    pub result_filter: Option<String>,
    /// Fields/metrics to include
    #[arg(long, value_name = "fields", allow_hyphen_values = true)]
    pub include: Option<String>,
    /// Grouping fields
    #[arg(long, value_name = "fields", allow_hyphen_values = true)]
    pub group: Option<String>,
    /// Endpoint type (`muAgent`, `rnAgent`, `muProbe`, `rnProbe`, or custom)
    #[arg(
        long = "endpoint-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub endpoint_type: Option<String>,
    /// Response shape (`summary`, `timeseries`, `distribution`, `grouped-summary`, `grouped-timeseries`, `grouped-distribution`, or custom)
    #[arg(
        long = "response-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub response_type: Option<String>,
    /// Opaque pagination token
    #[arg(long, value_name = "token", allow_hyphen_values = true)]
    pub pagination: Option<String>,
    /// Distribution bucket dimension
    #[arg(
        long = "distribution-by",
        value_name = "field",
        allow_hyphen_values = true
    )]
    pub distribution_by: Option<String>,
    /// Distribution score filter
    #[arg(
        long = "distribution-score",
        value_name = "score",
        allow_hyphen_values = true
    )]
    pub distribution_score: Option<String>,
}
