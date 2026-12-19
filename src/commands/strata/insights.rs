//! Planning and execution for `airs strata insights` (Prisma Access Insights v3.0 alerts
//! and generic resource queries).

use crate::cli::{
    InsightsAlertsCommand, InsightsAlertsGetArgs, InsightsAlertsListArgs, InsightsAlertsQueryArgs,
    InsightsAlertsStatsArgs, InsightsAlertsTimelineArgs, InsightsCommand,
};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::commands::strata::helpers::{parse_i64_range, parse_u32_range, validate_overrides};
use crate::commands::strata::{StrataPlan, parse_bool_flag};
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::input::{apply_overrides, parse_kv_object, parse_list, read_object_file};
use crate::strata::render::{Column, render_item, render_list};
use crate::strata::{connect, map_error, read_options};
use scm::prisma_access::insights::{
    AlertListOptions, AlertStatisticsOptions, AlertTimelineOptions, InsightsQueryRequest,
};
use serde_json::{Map, Value, json};

const COLS_ALERTS: &[Column] = &[
    Column {
        header: "ALERT ID",
        field: "alert_id",
    },
    Column {
        header: "SEVERITY",
        field: "severity",
    },
    Column {
        header: "STATE",
        field: "state",
    },
    Column {
        header: "CATEGORY",
        field: "category",
    },
    Column {
        header: "UPDATED",
        field: "updated_time",
    },
];

const COLS_ALERT_STATS: &[Column] = &[
    Column {
        header: "SEVERITY",
        field: "severity",
    },
    Column {
        header: "CATEGORY",
        field: "category",
    },
    Column {
        header: "STATE",
        field: "state",
    },
    Column {
        header: "COUNT",
        field: "count",
    },
];

pub enum InsightsPlan {
    List {
        args: InsightsAlertsListArgs,
        start_time: Option<i64>,
        end_time: Option<i64>,
        max_results: Option<u32>,
        explicit_output: Option<Format>,
    },
    Get {
        alert_id: String,
        region: Option<String>,
        explicit_output: Option<Format>,
    },
    Stats {
        region: Option<String>,
        time_range: u32,
        group_by: String,
        exclude_notifications: bool,
        explicit_output: Option<Format>,
    },
    Timeline {
        region: Option<String>,
        time_range: u32,
        interval: String,
        status: Option<String>,
        exclude_notifications: bool,
        explicit_output: Option<Format>,
    },
    Query {
        args: InsightsAlertsQueryArgs,
        count: Option<u32>,
        explicit_output: Option<Format>,
    },
}

fn validate_region_opt(region: Option<&str>) -> Result<(), CliError> {
    if let Some(r) = region
        && (r.trim().is_empty() || r.chars().any(char::is_control))
    {
        return Err(CliError::usage(
            "Invalid --region: value must be non-empty without control characters",
        ));
    }
    Ok(())
}

fn validate_resource_path(path: &str) -> Result<(), CliError> {
    if path.is_empty()
        || path.starts_with('/')
        || path.ends_with('/')
        || path.contains('\\')
        || path.contains("..")
        || path.chars().any(char::is_control)
    {
        return Err(CliError::usage(
            "Invalid --resource: must be a relative slash-separated resource path without traversal or control characters",
        ));
    }
    let segments: Vec<&str> = path.split('/').collect();
    if segments.is_empty() || segments.len() > 8 || segments.iter().any(|s| s.trim().is_empty()) {
        return Err(CliError::usage(
            "Invalid --resource: path must contain 1–8 non-empty segments",
        ));
    }
    Ok(())
}

pub fn plan(
    command: &InsightsCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let InsightsCommand::Alerts(group) = command;
    let Some(cmd) = &group.command else {
        return Ok(StrataPlan::GroupHelp(&["strata", "insights", "alerts"]));
    };
    let planned = match cmd {
        InsightsAlertsCommand::List(args) => {
            validate_region_opt(args.region.as_deref())?;
            let start_time = match args.start_time.as_deref() {
                Some(raw) => Some(parse_i64_range("--start-time", raw, 0, i64::MAX)?),
                None => None,
            };
            let end_time = match args.end_time.as_deref() {
                Some(raw) => Some(parse_i64_range("--end-time", raw, 0, i64::MAX)?),
                None => None,
            };
            let max_results = match args.max_results.as_deref() {
                Some(raw) => Some(parse_u32_range("--max-results", raw, 1, 5_000)?),
                None => None,
            };
            InsightsPlan::List {
                args: args.clone(),
                start_time,
                end_time,
                max_results,
                explicit_output,
            }
        }
        InsightsAlertsCommand::Get(InsightsAlertsGetArgs { alert_id, region }) => {
            validate_region_opt(region.as_deref())?;
            if alert_id.trim().is_empty() || alert_id.chars().any(char::is_control) {
                return Err(CliError::usage(
                    "Invalid <alert-id>: value must be non-empty without control characters",
                ));
            }
            InsightsPlan::Get {
                alert_id: alert_id.clone(),
                region: region.clone(),
                explicit_output,
            }
        }
        InsightsAlertsCommand::Stats(InsightsAlertsStatsArgs {
            region,
            time_range,
            group_by,
            exclude_notifications,
        }) => {
            validate_region_opt(region.as_deref())?;
            let time_range = match time_range.as_deref() {
                Some(raw) => parse_u32_range("--time-range", raw, 1, 365)?,
                None => 30,
            };
            let group_by = group_by.clone().unwrap_or_else(|| "severity".to_owned());
            if group_by.trim().is_empty() || group_by.chars().any(char::is_control) {
                return Err(CliError::usage(
                    "Invalid --group-by: value must be non-empty without control characters",
                ));
            }
            let exclude_notifications = match exclude_notifications.as_deref() {
                Some(raw) => parse_bool_flag("--exclude-notifications", raw)?,
                None => true,
            };
            InsightsPlan::Stats {
                region: region.clone(),
                time_range,
                group_by,
                exclude_notifications,
                explicit_output,
            }
        }
        InsightsAlertsCommand::Timeline(InsightsAlertsTimelineArgs {
            region,
            time_range,
            interval,
            status,
            all_statuses,
            exclude_notifications,
        }) => {
            validate_region_opt(region.as_deref())?;
            if *all_statuses && status.is_some() {
                return Err(CliError::usage(
                    "--all-statuses cannot be combined with --status",
                ));
            }
            let time_range = match time_range.as_deref() {
                Some(raw) => parse_u32_range("--time-range", raw, 1, 365)?,
                None => 7,
            };
            let interval = interval.clone().unwrap_or_else(|| "hour".to_owned());
            if interval.trim().is_empty() || interval.chars().any(char::is_control) {
                return Err(CliError::usage(
                    "Invalid --interval: value must be non-empty without control characters",
                ));
            }
            let resolved_status = if *all_statuses {
                None
            } else {
                Some(status.clone().unwrap_or_else(|| "Raised".to_owned()))
            };
            let exclude_notifications = match exclude_notifications.as_deref() {
                Some(raw) => parse_bool_flag("--exclude-notifications", raw)?,
                None => true,
            };
            InsightsPlan::Timeline {
                region: region.clone(),
                time_range,
                interval,
                status: resolved_status,
                exclude_notifications,
                explicit_output,
            }
        }
        InsightsAlertsCommand::Query(args) => {
            validate_region_opt(args.region.as_deref())?;
            if let Some(ref res) = args.resource {
                validate_resource_path(res)?;
            }
            validate_overrides(&args.overrides)?;
            for prop in &args.property {
                parse_kv_object(prop, "--property")?;
            }
            if let Some(ref f) = args.filter {
                parse_kv_object(f, "--filter")?;
            }
            if let Some(ref h) = args.histogram {
                parse_kv_object(h, "--histogram")?;
            }
            let count = match args.count.as_deref() {
                Some(raw) => Some(parse_u32_range("--count", raw, 1, 5_000)?),
                None => None,
            };
            InsightsPlan::Query {
                args: args.clone(),
                count,
                explicit_output,
            }
        }
    };
    Ok(StrataPlan::Insights(planned))
}

pub async fn run(invocation: &mut Invocation, plan: InsightsPlan) -> Result<(), CliError> {
    match plan {
        InsightsPlan::List {
            args,
            start_time,
            end_time,
            max_results,
            explicit_output,
        } => {
            let conn = connect(invocation, args.region.as_deref()).await?;
            let format =
                output::resolve_tenant_default(explicit_output, conn.config.default_output());
            let mut filter = AlertListOptions::new();
            if let Some(ref folder) = args.folder {
                filter = filter.folder(folder.clone());
            }
            if !args.severity.is_empty() {
                filter = filter.severity(parse_list(&args.severity));
            }
            if !args.status.is_empty() {
                filter = filter.status(parse_list(&args.status));
            }
            if let Some(ref category) = args.category {
                filter = filter.category(category.clone());
            }
            if let Some(st) = start_time {
                filter = filter.start_time(st);
            }
            if let Some(et) = end_time {
                filter = filter.end_time(et);
            }
            if let Some(mr) = max_results {
                filter = filter.max_results(mr);
            }
            let opts = read_options()?;
            let alerts = conn
                .clients
                .prisma_access
                .alerts()
                .list(&filter, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Strata Insights — Alerts",
                &format!(
                    "{} alert(s) (region={})",
                    alerts.len(),
                    conn.clients.strata.region()
                ),
                &alerts,
                COLS_ALERTS,
            )
        }
        InsightsPlan::Get {
            alert_id,
            region,
            explicit_output,
        } => {
            let conn = connect(invocation, region.as_deref()).await?;
            let format =
                output::resolve_tenant_default(explicit_output, conn.config.default_output());
            let opts = read_options()?;
            let found = conn
                .clients
                .prisma_access
                .alerts()
                .get(&alert_id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!(
                        "Prisma Access Insights alert '{alert_id}' not found"
                    ))
                })?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Insights — Alert",
                &alert_id,
                &found,
            )
        }
        InsightsPlan::Stats {
            region,
            time_range,
            group_by,
            exclude_notifications,
            explicit_output,
        } => {
            let conn = connect(invocation, region.as_deref()).await?;
            let format =
                output::resolve_tenant_default(explicit_output, conn.config.default_output());
            let opts = read_options()?;
            let stats_opts = AlertStatisticsOptions::new()
                .time_range(time_range)
                .group_by(group_by.clone())
                .exclude_notifications(exclude_notifications);
            let rows = conn
                .clients
                .prisma_access
                .alerts()
                .get_statistics(&stats_opts, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Strata Insights — Alert Statistics",
                &format!(
                    "{} group(s) by {group_by} (last {time_range}d, region={})",
                    rows.len(),
                    conn.clients.strata.region()
                ),
                &rows,
                COLS_ALERT_STATS,
            )
        }
        InsightsPlan::Timeline {
            region,
            time_range,
            interval,
            status,
            exclude_notifications,
            explicit_output,
        } => {
            let conn = connect(invocation, region.as_deref()).await?;
            let format =
                output::resolve_tenant_default(explicit_output, conn.config.default_output());
            let opts = read_options()?;
            let tl_opts = AlertTimelineOptions::new()
                .time_range(time_range)
                .interval(interval.clone())
                .status(status)
                .exclude_notifications(exclude_notifications);
            let rows = conn
                .clients
                .prisma_access
                .alerts()
                .get_timeline(&tl_opts, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Insights — Alert Timeline",
                &format!(
                    "interval={interval}, last {time_range}d, region={}",
                    conn.clients.strata.region()
                ),
                &rows,
            )
        }
        InsightsPlan::Query {
            args,
            count,
            explicit_output,
        } => {
            let conn = connect(invocation, args.region.as_deref()).await?;
            let format =
                output::resolve_tenant_default(explicit_output, conn.config.default_output());
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            if !args.property.is_empty() {
                let mut props = Vec::with_capacity(args.property.len());
                for raw in &args.property {
                    props.push(Value::Object(parse_kv_object(raw, "--property")?));
                }
                obj.insert("properties".into(), Value::Array(props));
            }
            if let Some(ref f) = args.filter {
                obj.insert(
                    "filter".into(),
                    Value::Object(parse_kv_object(f, "--filter")?),
                );
            }
            if let Some(c) = count {
                obj.insert("count".into(), json!(c));
            }
            if let Some(ref h) = args.histogram {
                obj.insert(
                    "histogram".into(),
                    Value::Object(parse_kv_object(h, "--histogram")?),
                );
            }
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            let req: InsightsQueryRequest = serde_json::from_value(Value::Object(obj))
                .map_err(|err| CliError::usage(format!("Invalid Insights query payload: {err}")))?;
            let opts = read_options()?;
            let client = conn.clients.prisma_access.alerts();
            let resp = match args.resource.as_deref() {
                Some(path) => client.query_resource(path, &req, Some(&opts)).await,
                None => client.query(&req, Some(&opts)).await,
            }
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Insights — Query Result",
                args.resource
                    .as_deref()
                    .unwrap_or("prisma_sase_external_alerts_current"),
                &resp,
            )
        }
    }
}
