//! Planning and execution for `airs strata incidents` (`/incidents/v1`).

use crate::cli::{IncidentGetArgs, IncidentSearchArgs, IncidentsCommand};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::commands::strata::StrataPlan;
use crate::commands::strata::helpers::parse_u32_range;
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::input::{parse_kv_object, parse_list, read_object_file};
use crate::strata::render::{Column, render_item, render_list};
use crate::strata::{connect, map_error, read_options};
use scm::data::JsonValue;
use scm::strata::incidents::IncidentSearchOptions;
use scm::strata::incidents::models::incidents::IncidentSearchRequestModel;
use serde_json::Value;

const COLS_INCIDENTS: &[Column] = &[
    Column {
        header: "INCIDENT ID",
        field: "incident_id",
    },
    Column {
        header: "SEVERITY",
        field: "severity",
    },
    Column {
        header: "STATUS",
        field: "status",
    },
    Column {
        header: "PRODUCT",
        field: "product",
    },
    Column {
        header: "TITLE",
        field: "title",
    },
];

pub enum IncidentsPlan {
    Search {
        args: IncidentSearchArgs,
        page_size: u32,
        page_number: u32,
        explicit_output: Option<Format>,
    },
    Get {
        incident_id: String,
        region: Option<String>,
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

pub fn plan(
    command: &IncidentsCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let planned = match command {
        IncidentsCommand::Search(args) => {
            validate_region_opt(args.region.as_deref())?;
            let has_inline_filters = !args.status.is_empty()
                || !args.severity.is_empty()
                || !args.product.is_empty()
                || !args.filter_rule.is_empty()
                || !args.order_by.is_empty()
                || args.page_size.is_some()
                || args.page_number.is_some();
            if args.file.is_some() && has_inline_filters {
                return Err(CliError::usage(
                    "--file cannot be combined with inline search filter or pagination flags",
                ));
            }
            if !args.filter_rule.is_empty()
                && (!args.status.is_empty()
                    || !args.severity.is_empty()
                    || !args.product.is_empty())
            {
                return Err(CliError::usage(
                    "--filter-rule cannot be combined with --status, --severity, or --product",
                ));
            }
            for rule in &args.filter_rule {
                parse_kv_object(rule, "--filter-rule")?;
            }
            for ob in &args.order_by {
                parse_kv_object(ob, "--order-by")?;
            }
            let page_size = match args.page_size.as_deref() {
                Some(raw) => parse_u32_range("--page-size", raw, 1, 1_000)?,
                None => 50,
            };
            let page_number = match args.page_number.as_deref() {
                Some(raw) => parse_u32_range("--page-number", raw, 1, 100_000)?,
                None => 1,
            };
            IncidentsPlan::Search {
                args: args.clone(),
                page_size,
                page_number,
                explicit_output,
            }
        }
        IncidentsCommand::Get(IncidentGetArgs {
            incident_id,
            region,
        }) => {
            validate_region_opt(region.as_deref())?;
            if incident_id.trim().is_empty()
                || incident_id.contains('/')
                || incident_id.contains('\\')
                || incident_id.contains("..")
                || incident_id.chars().any(char::is_control)
            {
                return Err(CliError::usage(
                    "Invalid <incident-id>: must be a non-empty single path segment without control characters",
                ));
            }
            IncidentsPlan::Get {
                incident_id: incident_id.clone(),
                region: region.clone(),
                explicit_output,
            }
        }
    };
    Ok(StrataPlan::Incidents(planned))
}

pub async fn run(invocation: &mut Invocation, plan: IncidentsPlan) -> Result<(), CliError> {
    match plan {
        IncidentsPlan::Search {
            args,
            page_size,
            page_number,
            explicit_output,
        } => {
            let conn = connect(invocation, args.region.as_deref()).await?;
            let format =
                output::resolve_tenant_default(explicit_output, conn.config.default_output());
            let client = conn.clients.strata.incidents();
            let opts = read_options()?;
            let response = if let Some(ref path) = args.file {
                let raw_map = read_object_file(path)?;
                let model: IncidentSearchRequestModel =
                    serde_json::from_value(Value::Object(raw_map)).map_err(|err| {
                        CliError::usage(format!("Invalid incident search payload in {path}: {err}"))
                    })?;
                client.search_raw(&model, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?
            } else {
                let mut query = IncidentSearchOptions::new()
                    .page_size(page_size)
                    .page_number(page_number);
                if !args.status.is_empty() {
                    query = query.status(parse_list(&args.status));
                }
                if !args.severity.is_empty() {
                    query = query.severity(parse_list(&args.severity));
                }
                if !args.product.is_empty() {
                    query = query.product(parse_list(&args.product));
                }
                if !args.filter_rule.is_empty() {
                    let mut rules = Vec::with_capacity(args.filter_rule.len());
                    for raw in &args.filter_rule {
                        rules.push(JsonValue::new(Value::Object(parse_kv_object(
                            raw,
                            "--filter-rule",
                        )?)));
                    }
                    query = query.filter_rules(rules);
                }
                if !args.order_by.is_empty() {
                    let mut order = Vec::with_capacity(args.order_by.len());
                    for raw in &args.order_by {
                        order.push(JsonValue::new(Value::Object(parse_kv_object(
                            raw,
                            "--order-by",
                        )?)));
                    }
                    query = query.order_by(order);
                }
                client.search(&query, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?
            };

            if format == Format::Json {
                return render_item(
                    &mut invocation.output,
                    format,
                    "Strata Incidents — Search",
                    "",
                    &response,
                );
            }
            let items = response.data.into_option().unwrap_or_default();
            render_list(
                &mut invocation.output,
                format,
                "Strata Incidents",
                &format!(
                    "{} incident(s) (region={})",
                    items.len(),
                    conn.clients.strata.region()
                ),
                &items,
                COLS_INCIDENTS,
            )
        }
        IncidentsPlan::Get {
            incident_id,
            region,
            explicit_output,
        } => {
            let conn = connect(invocation, region.as_deref()).await?;
            let format =
                output::resolve_tenant_default(explicit_output, conn.config.default_output());
            let opts = read_options()?;
            let detail = conn
                .clients
                .strata
                .incidents()
                .get_details(&incident_id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Incidents — Detail",
                &incident_id,
                &detail,
            )
        }
    }
}
