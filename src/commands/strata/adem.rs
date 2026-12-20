//! Planning and execution for `airs strata adem` / `scm strata adem`
//! (Prisma Access ADEM Telemetry v2 — all 13 read-only endpoints).

use super::StrataPlan;
use super::parse_bool_flag;
use crate::cli::{AdemCommand, AdemQueryArgs};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::render::render_json_item;
use crate::strata::{connect, map_error, read_options};
use scm::prisma_access::adem::{AdemEndpointType, AdemQueryOptions, AdemResponseType};

#[derive(Clone, Copy)]
pub enum AdemEndpointKind {
    AgentMetric,
    AgentProperties,
    AgentScore,
    ApplicationMetric,
    ApplicationScore,
    InternetMetric,
    NavTraffic,
    RouteHops,
    RumMetric,
    RumScore,
    ZoomParticipant,
    ZoomParticipantScore,
    ZoomQos,
}

impl AdemEndpointKind {
    fn subtitle(self) -> &'static str {
        match self {
            Self::AgentMetric => {
                "Agent metric measurements (/adem/telemetry/v2/measure/agent/metric)"
            }
            Self::AgentProperties => "Agent properties (/adem/telemetry/v2/agent/properties)",
            Self::AgentScore => "Agent scores (/adem/telemetry/v2/measure/agent/score)",
            Self::ApplicationMetric => {
                "Application metric measurements (/adem/telemetry/v2/measure/application/metric)"
            }
            Self::ApplicationScore => {
                "Application scores (/adem/telemetry/v2/measure/application/score)"
            }
            Self::InternetMetric => {
                "Internet metric measurements (/adem/telemetry/v2/measure/internet/metric)"
            }
            Self::NavTraffic => {
                "Navigation traffic measurements (/adem/telemetry/v2/measure/nav/traffic)"
            }
            Self::RouteHops => "Route hops (/adem/telemetry/v2/measure/route/hops)",
            Self::RumMetric => "RUM metric measurements (/adem/telemetry/v2/measure/rum/metric)",
            Self::RumScore => "RUM scores (/adem/telemetry/v2/measure/rum/score)",
            Self::ZoomParticipant => {
                "Zoom participant telemetry (/adem/telemetry/v2/measure/zoom/participant)"
            }
            Self::ZoomParticipantScore => {
                "Zoom participant scores (/adem/telemetry/v2/measure/zoom/participant-score)"
            }
            Self::ZoomQos => "Zoom QoS telemetry (/adem/telemetry/v2/measure/zoom/qos)",
        }
    }
}

pub struct AdemPlan {
    pub endpoint: AdemEndpointKind,
    pub tenant_id: Option<String>,
    pub sub_tenant: Option<String>,
    pub query: AdemQueryOptions,
    pub explicit_output: Option<Format>,
}

fn validate_tsg_id(flag: &str, raw: &str) -> Result<String, CliError> {
    if raw.is_empty() || raw.len() > 32 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CliError::usage(format!(
            "Invalid {flag}: must be 1–32 ASCII digits"
        )));
    }
    Ok(raw.to_owned())
}

fn validate_nonblank(flag: &str, raw: &str) -> Result<String, CliError> {
    if raw.is_empty() || raw.trim() != raw || raw.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {flag}: must be non-empty without leading/trailing whitespace or control characters"
        )));
    }
    Ok(raw.to_owned())
}

fn parse_endpoint_type(raw: &str) -> Result<AdemEndpointType, CliError> {
    let val = validate_nonblank("--endpoint-type", raw)?;
    Ok(match val.as_str() {
        "muAgent" => AdemEndpointType::MuAgent,
        "rnAgent" => AdemEndpointType::RnAgent,
        "muProbe" => AdemEndpointType::MuProbe,
        "rnProbe" => AdemEndpointType::RnProbe,
        _ => AdemEndpointType::Custom(val),
    })
}

fn parse_response_type(raw: &str) -> Result<AdemResponseType, CliError> {
    let val = validate_nonblank("--response-type", raw)?;
    Ok(match val.as_str() {
        "summary" => AdemResponseType::Summary,
        "timeseries" => AdemResponseType::Timeseries,
        "distribution" => AdemResponseType::Distribution,
        "grouped-summary" => AdemResponseType::GroupedSummary,
        "grouped-timeseries" => AdemResponseType::GroupedTimeseries,
        "grouped-distribution" => AdemResponseType::GroupedDistribution,
        _ => AdemResponseType::Custom(val),
    })
}

fn build_query(args: &AdemQueryArgs) -> Result<AdemQueryOptions, CliError> {
    let mut q = AdemQueryOptions::new();
    if let Some(v) = args.start.as_deref() {
        q = q.with_start(validate_nonblank("--start", v)?);
    }
    if let Some(v) = args.end.as_deref() {
        q = q.with_end(validate_nonblank("--end", v)?);
    }
    if let Some(v) = args.timerange.as_deref() {
        q = q.with_timerange(validate_nonblank("--timerange", v)?);
    }
    if let Some(v) = args.truncate_timerange.as_deref() {
        q = q.with_truncate_timerange(parse_bool_flag("--truncate-timerange", v)?);
    }
    if let Some(v) = args.filter.as_deref() {
        q = q.with_filter(validate_nonblank("--filter", v)?);
    }
    if let Some(v) = args.result_filter.as_deref() {
        q = q.with_result_filter(validate_nonblank("--result-filter", v)?);
    }
    if let Some(v) = args.include.as_deref() {
        q = q.with_include(validate_nonblank("--include", v)?);
    }
    if let Some(v) = args.group.as_deref() {
        q = q.with_group(validate_nonblank("--group", v)?);
    }
    if let Some(v) = args.endpoint_type.as_deref() {
        q = q.with_endpoint_type(parse_endpoint_type(v)?);
    }
    if let Some(v) = args.response_type.as_deref() {
        q = q.with_response_type(parse_response_type(v)?);
    }
    if let Some(v) = args.pagination.as_deref() {
        q = q.with_pagination(validate_nonblank("--pagination", v)?);
    }
    if let Some(v) = args.distribution_by.as_deref() {
        q = q.with_distribution_by(validate_nonblank("--distribution-by", v)?);
    }
    if let Some(v) = args.distribution_score.as_deref() {
        q = q.with_distribution_score(validate_nonblank("--distribution-score", v)?);
    }
    if let Some(v) = args.request_id.as_deref() {
        q = q.with_client_request_id(validate_nonblank("--request-id", v)?);
    }
    Ok(q)
}

pub fn plan(
    command: &AdemCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let (endpoint, args) = match command {
        AdemCommand::AgentMetric(a) => (AdemEndpointKind::AgentMetric, a),
        AdemCommand::AgentProperties(a) => (AdemEndpointKind::AgentProperties, a),
        AdemCommand::AgentScore(a) => (AdemEndpointKind::AgentScore, a),
        AdemCommand::ApplicationMetric(a) => (AdemEndpointKind::ApplicationMetric, a),
        AdemCommand::ApplicationScore(a) => (AdemEndpointKind::ApplicationScore, a),
        AdemCommand::InternetMetric(a) => (AdemEndpointKind::InternetMetric, a),
        AdemCommand::NavTraffic(a) => (AdemEndpointKind::NavTraffic, a),
        AdemCommand::RouteHops(a) => (AdemEndpointKind::RouteHops, a),
        AdemCommand::RumMetric(a) => (AdemEndpointKind::RumMetric, a),
        AdemCommand::RumScore(a) => (AdemEndpointKind::RumScore, a),
        AdemCommand::ZoomParticipant(a) => (AdemEndpointKind::ZoomParticipant, a),
        AdemCommand::ZoomParticipantScore(a) => (AdemEndpointKind::ZoomParticipantScore, a),
        AdemCommand::ZoomQos(a) => (AdemEndpointKind::ZoomQos, a),
    };
    let tenant_id = args
        .tenant_id
        .as_deref()
        .map(|v| validate_tsg_id("--tenant-id", v))
        .transpose()?;
    let sub_tenant = args
        .sub_tenant
        .as_deref()
        .map(|v| validate_tsg_id("--sub-tenant", v))
        .transpose()?;
    let query = build_query(args)?;
    Ok(StrataPlan::Adem(Box::new(AdemPlan {
        endpoint,
        tenant_id,
        sub_tenant,
        query,
        explicit_output,
    })))
}

pub async fn run(invocation: &mut Invocation, plan: AdemPlan) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let format = output::resolve_tenant_default(plan.explicit_output, conn.config.default_output());
    let mut adem = conn
        .clients
        .prisma_access
        .adem()
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    if let Some(tid) = plan.tenant_id {
        adem = adem
            .with_tenant_id(tid)
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    }
    if let Some(sub) = plan.sub_tenant {
        adem = adem
            .with_sub_tenant_id(sub)
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    }
    let opts = read_options()?;
    let resp = match plan.endpoint {
        AdemEndpointKind::AgentMetric => adem.agent_metric(&plan.query, Some(&opts)).await,
        AdemEndpointKind::AgentProperties => adem.agent_properties(&plan.query, Some(&opts)).await,
        AdemEndpointKind::AgentScore => adem.agent_score(&plan.query, Some(&opts)).await,
        AdemEndpointKind::ApplicationMetric => {
            adem.application_metric(&plan.query, Some(&opts)).await
        }
        AdemEndpointKind::ApplicationScore => {
            adem.application_score(&plan.query, Some(&opts)).await
        }
        AdemEndpointKind::InternetMetric => adem.internet_metric(&plan.query, Some(&opts)).await,
        AdemEndpointKind::NavTraffic => adem.nav_traffic(&plan.query, Some(&opts)).await,
        AdemEndpointKind::RouteHops => adem.route_hops(&plan.query, Some(&opts)).await,
        AdemEndpointKind::RumMetric => adem.rum_metric(&plan.query, Some(&opts)).await,
        AdemEndpointKind::RumScore => adem.rum_score(&plan.query, Some(&opts)).await,
        AdemEndpointKind::ZoomParticipant => adem.zoom_participant(&plan.query, Some(&opts)).await,
        AdemEndpointKind::ZoomParticipantScore => {
            adem.zoom_participant_score(&plan.query, Some(&opts)).await
        }
        AdemEndpointKind::ZoomQos => adem.zoom_qos(&plan.query, Some(&opts)).await,
    }
    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    render_json_item(
        &mut invocation.output,
        format,
        "Prisma Access — ADEM Telemetry",
        plan.endpoint.subtitle(),
        resp.as_value(),
    )
}
