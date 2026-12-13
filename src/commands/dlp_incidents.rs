//! DLP 0.3.0 incident command families:
//! - `runtime dlp incidents` (`/v4/api/incidents`: query, results, get, export, update)
//! - `runtime dlp legacy-incidents` (deprecated `/v2/api/incidents` & `/v1/api/incidents`:
//!   list, get, set-assignee, set-notes, delete-notes, set-resolution-status,
//!   list-assignees, save-assignee, get-assignee)

use super::Invocation;
use super::dlp_v2_extras::{parse_bool_flag, require_body, scrub_secrets};
use super::dlp_write::{connect, send as send_write};
use super::redteam::{read, value};
use super::write_common::{self as wc, gate_on_terminals};
use crate::cli::{
    DlpIncidentExportArgs, DlpIncidentGetArgs, DlpIncidentQueryArgs, DlpIncidentResultsArgs,
    DlpIncidentUpdateArgs, DlpIncidentsCommand, DlpIncidentsGroup, DlpLegacyAssigneeGetArgs,
    DlpLegacyIncidentDeleteNotesArgs, DlpLegacyIncidentGetArgs, DlpLegacyIncidentListArgs,
    DlpLegacyIncidentSetAssigneeArgs, DlpLegacyIncidentSetNotesArgs,
    DlpLegacyIncidentSetResolutionStatusArgs, DlpLegacyIncidentsCommand, DlpLegacyIncidentsGroup,
};
use crate::dlp::body::{self, Input, Texts};
use crate::error::{CliError, InterruptContext};
use crate::gateway::views as gw_views;
use crate::json::OValue;
use crate::output::{Format, terminal_safe};
use crate::writes::Change;
use scm::dlp::models::api_v1::{
    IncidentInventoryRequest, IncidentUpdateRequest, ResultsDownloadRequest,
};
use scm::dlp::models::api_v2::IncidentAssigneeDTO;
use scm::dlp::{IncidentResultsParams, LegacyIncidentListParams};
use serde_json::{Map, Value};

/// Deprecation notice printed before validation whenever a `legacy-incidents` subcommand runs.
pub const LEGACY_INCIDENTS_DEPRECATED: &str = "⚠ 'airs runtime dlp legacy-incidents' uses deprecated DLP incident endpoints — prefer 'airs runtime dlp incidents'";

/// A validated plan for `runtime dlp incidents` or `runtime dlp legacy-incidents`.
#[derive(Clone, Debug, PartialEq)]
pub enum DlpIncidentsPlan {
    Query {
        input: Input,
        include_data_profiles: bool,
        format: Option<Format>,
    },
    Results {
        token: String,
        offset: u64,
        page_size: u32,
        include_data_profiles: bool,
        format: Option<Format>,
    },
    Get {
        id: String,
        include_snippets: bool,
        format: Option<Format>,
    },
    Export {
        input: Input,
        format: Option<Format>,
    },
    Update {
        input: Input,
        force: bool,
        format: Option<Format>,
    },
    LegacyList {
        ascending: Option<bool>,
        channel: Option<String>,
        start_time: Option<String>,
        end_time: Option<String>,
        file_shas: Option<String>,
        page_number: Option<u32>,
        page_size: Option<u32>,
        region: Option<String>,
        report_ids: Vec<String>,
        sort_by: Option<String>,
        user_ids: Vec<String>,
        format: Option<Format>,
    },
    LegacyGet {
        id: String,
        region: Option<String>,
        format: Option<Format>,
    },
    LegacySetAssignee {
        id: String,
        assignee: String,
        region: Option<String>,
    },
    LegacySetNotes {
        id: String,
        notes: String,
        region: Option<String>,
    },
    LegacyDeleteNotes {
        id: String,
        region: Option<String>,
        force: bool,
    },
    LegacySetResolutionStatus {
        id: String,
        status: String,
        region: Option<String>,
    },
    LegacyListAssignees {
        format: Option<Format>,
    },
    LegacySaveAssignee {
        input: Input,
    },
    LegacyGetAssignee {
        assignee_id: String,
        format: Option<Format>,
    },
}

impl DlpIncidentsPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::Query { .. }
            | Self::Results { .. }
            | Self::Get { .. }
            | Self::Export { .. }
            | Self::LegacyList { .. }
            | Self::LegacyGet { .. }
            | Self::LegacyListAssignees { .. }
            | Self::LegacyGetAssignee { .. } => InterruptContext::NoDataWritten,
            Self::Update { .. }
            | Self::LegacySetAssignee { .. }
            | Self::LegacySetNotes { .. }
            | Self::LegacyDeleteNotes { .. }
            | Self::LegacySetResolutionStatus { .. }
            | Self::LegacySaveAssignee { .. } => InterruptContext::NothingChanged,
        }
    }
}

fn validate_schema<M>(
    body: &Value,
    parse: impl FnOnce(Value, scm::validation::Mode) -> scm::Result<M>,
    label: &str,
    usage: bool,
) -> Result<M, CliError> {
    parse(body.clone(), scm::validation::Mode::Request).map_err(|_| {
        let message =
            format!("Invalid {label} request body: verify required fields and value types");
        if usage {
            CliError::usage(message)
        } else {
            CliError::operational(message)
        }
    })
}

fn parse_non_negative_u64(flag: &str, raw: &str) -> Result<u64, CliError> {
    raw.parse::<u64>()
        .map_err(|_| CliError::usage(format!("{flag} must be a non-negative integer")))
}

fn parse_non_negative_u32(flag: &str, raw: &str) -> Result<u32, CliError> {
    raw.parse::<u32>()
        .map_err(|_| CliError::usage(format!("{flag} must be a non-negative integer")))
}

fn parse_positive_u32(flag: &str, raw: &str) -> Result<u32, CliError> {
    let n = raw
        .parse::<u32>()
        .map_err(|_| CliError::usage(format!("{flag} must be a positive integer")))?;
    if n == 0 {
        return Err(CliError::usage(format!(
            "{flag} must be a positive integer"
        )));
    }
    Ok(n)
}

fn check_legacy_incident_id(id: &str, forbid_assignee: bool) -> Result<String, CliError> {
    crate::segment::check_segment("legacy incident id", id)?;
    if forbid_assignee && id == "assignee" {
        return Err(CliError::usage("Invalid legacy incident id: assignee"));
    }
    Ok(id.to_owned())
}

// ---------------------------------------------------------------------------
// Planning
// ---------------------------------------------------------------------------

pub fn plan_incidents(
    group: &DlpIncidentsGroup,
    format: Option<Format>,
) -> Result<Option<DlpIncidentsPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpIncidentsCommand::Query(DlpIncidentQueryArgs {
            body,
            time_range,
            filter,
            sort_by,
            sort_order,
            page_size,
            max_rows,
            include_data_profiles,
        }) => {
            let stdin_tty = crate::input::Terminals::detect().stdin;
            let first = body::first_given(&[
                ("time-range", time_range.is_some()),
                ("filter", filter.is_some()),
                ("sort-by", sort_by.is_some()),
                ("sort-order", sort_order.is_some()),
                ("page-size", page_size.is_some()),
                ("max-rows", max_rows.is_some()),
            ]);
            let input = match body::hatch(
                body.body.as_deref(),
                body.body_file.as_deref(),
                first,
                Texts::Body,
                stdin_tty,
            )? {
                Some(input) => input,
                None => {
                    let Some(range) = time_range else {
                        return Err(CliError::usage(
                            "Provide --body/--body-file or --time-range <range>",
                        ));
                    };
                    let mut map = Map::new();
                    map.insert("time_range".to_owned(), Value::String(range.clone()));
                    if let Some(f) = filter {
                        map.insert("filter".to_owned(), Value::String(f.clone()));
                    }
                    if let Some(s) = sort_by {
                        map.insert("sort_by".to_owned(), Value::String(s.clone()));
                    }
                    if let Some(s) = sort_order {
                        map.insert("sort_order".to_owned(), Value::String(s.clone()));
                    }
                    if let Some(raw) = page_size {
                        let n = parse_positive_u32("--page-size", raw)?;
                        map.insert("page_size".to_owned(), Value::Number(n.into()));
                    }
                    if let Some(raw) = max_rows {
                        let n = parse_non_negative_u64("--max-rows", raw)?;
                        map.insert("max_rows".to_owned(), Value::Number(n.into()));
                    }
                    Input::Ready(Value::Object(map))
                }
            };
            if let Input::Ready(value) = &input {
                validate_schema(
                    value,
                    IncidentInventoryRequest::parse,
                    "incident query",
                    true,
                )?;
            }
            DlpIncidentsPlan::Query {
                input,
                include_data_profiles: *include_data_profiles,
                format,
            }
        }
        DlpIncidentsCommand::Results(DlpIncidentResultsArgs {
            token,
            offset,
            page_size,
            include_data_profiles,
        }) => {
            if token.is_empty() || token.chars().any(char::is_control) {
                return Err(CliError::usage("--token must be a non-empty query token"));
            }
            let offset = offset
                .as_deref()
                .map(|raw| parse_non_negative_u64("--offset", raw))
                .transpose()?
                .unwrap_or(0);
            let page_size = page_size
                .as_deref()
                .map(|raw| parse_positive_u32("--page-size", raw))
                .transpose()?
                .unwrap_or(50);
            DlpIncidentsPlan::Results {
                token: token.clone(),
                offset,
                page_size,
                include_data_profiles: *include_data_profiles,
                format,
            }
        }
        DlpIncidentsCommand::Get(DlpIncidentGetArgs {
            id,
            include_snippets,
        }) => {
            crate::segment::check_segment("incident id", id)?;
            if matches!(id.as_str(), "download" | "management") {
                return Err(CliError::usage(format!("Invalid incident id: {id}")));
            }
            DlpIncidentsPlan::Get {
                id: id.clone(),
                include_snippets: *include_snippets,
                format,
            }
        }
        DlpIncidentsCommand::Export(DlpIncidentExportArgs {
            body,
            time_range,
            token,
            filter,
            max_rows,
        }) => {
            let stdin_tty = crate::input::Terminals::detect().stdin;
            let first = body::first_given(&[
                ("time-range", time_range.is_some()),
                ("token", token.is_some()),
                ("filter", filter.is_some()),
                ("max-rows", max_rows.is_some()),
            ]);
            let input = match body::hatch(
                body.body.as_deref(),
                body.body_file.as_deref(),
                first,
                Texts::Body,
                stdin_tty,
            )? {
                Some(input) => input,
                None => {
                    let Some(range) = time_range else {
                        return Err(CliError::usage(
                            "Provide --body/--body-file or --time-range <range>",
                        ));
                    };
                    let mut map = Map::new();
                    map.insert("time_range".to_owned(), Value::String(range.clone()));
                    if let Some(t) = token {
                        map.insert("token".to_owned(), Value::String(t.clone()));
                    }
                    if let Some(f) = filter {
                        map.insert("filter".to_owned(), Value::String(f.clone()));
                    }
                    if let Some(raw) = max_rows {
                        let n = parse_non_negative_u64("--max-rows", raw)?;
                        map.insert("max_rows".to_owned(), Value::Number(n.into()));
                    }
                    Input::Ready(Value::Object(map))
                }
            };
            if let Input::Ready(value) = &input {
                validate_schema(
                    value,
                    ResultsDownloadRequest::parse,
                    "incident export",
                    true,
                )?;
            }
            DlpIncidentsPlan::Export { input, format }
        }
        DlpIncidentsCommand::Update(DlpIncidentUpdateArgs { body, force }) => {
            let input = require_body(body)?;
            if let Input::Ready(value) = &input {
                validate_schema(value, IncidentUpdateRequest::parse, "incident update", true)?;
            }
            gate_on_terminals(*force, "update DLP incidents")?;
            DlpIncidentsPlan::Update {
                input,
                force: *force,
                format,
            }
        }
    };
    Ok(Some(plan))
}

pub fn plan_legacy_incidents(
    group: &DlpLegacyIncidentsGroup,
    format: Option<Format>,
) -> Result<Option<DlpIncidentsPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpLegacyIncidentsCommand::List(DlpLegacyIncidentListArgs {
            ascending,
            channel,
            start_time,
            end_time,
            file_shas,
            page_number,
            page_size,
            region,
            report_id,
            sort_by,
            user_id,
        }) => {
            let ascending = ascending
                .as_deref()
                .map(|raw| parse_bool_flag("--ascending", raw))
                .transpose()?;
            let page_number = page_number
                .as_deref()
                .map(|raw| parse_non_negative_u32("--page-number", raw))
                .transpose()?;
            let page_size = page_size
                .as_deref()
                .map(|raw| parse_non_negative_u32("--page-size", raw))
                .transpose()?;
            DlpIncidentsPlan::LegacyList {
                ascending,
                channel: channel.clone(),
                start_time: start_time.clone(),
                end_time: end_time.clone(),
                file_shas: file_shas.clone(),
                page_number,
                page_size,
                region: region.clone(),
                report_ids: report_id.clone(),
                sort_by: sort_by.clone(),
                user_ids: user_id.clone(),
                format,
            }
        }
        DlpLegacyIncidentsCommand::Get(DlpLegacyIncidentGetArgs { id, region }) => {
            DlpIncidentsPlan::LegacyGet {
                id: check_legacy_incident_id(id, false)?,
                region: region.clone(),
                format,
            }
        }
        DlpLegacyIncidentsCommand::SetAssignee(DlpLegacyIncidentSetAssigneeArgs {
            id,
            assignee,
            region,
        }) => {
            let id = check_legacy_incident_id(id, true)?;
            if assignee.is_empty() {
                return Err(CliError::usage("--assignee must not be empty"));
            }
            DlpIncidentsPlan::LegacySetAssignee {
                id,
                assignee: assignee.clone(),
                region: region.clone(),
            }
        }
        DlpLegacyIncidentsCommand::SetNotes(DlpLegacyIncidentSetNotesArgs {
            id,
            notes,
            region,
        }) => DlpIncidentsPlan::LegacySetNotes {
            id: check_legacy_incident_id(id, true)?,
            notes: notes.clone(),
            region: region.clone(),
        },
        DlpLegacyIncidentsCommand::DeleteNotes(DlpLegacyIncidentDeleteNotesArgs {
            id,
            region,
            force,
        }) => {
            let id = check_legacy_incident_id(id, true)?;
            gate_on_terminals(*force, &format!("delete notes for incident {id}"))?;
            DlpIncidentsPlan::LegacyDeleteNotes {
                id,
                region: region.clone(),
                force: *force,
            }
        }
        DlpLegacyIncidentsCommand::SetResolutionStatus(
            DlpLegacyIncidentSetResolutionStatusArgs { id, status, region },
        ) => {
            let id = check_legacy_incident_id(id, true)?;
            if status.is_empty() {
                return Err(CliError::usage("--status must not be empty"));
            }
            DlpIncidentsPlan::LegacySetResolutionStatus {
                id,
                status: status.clone(),
                region: region.clone(),
            }
        }
        DlpLegacyIncidentsCommand::ListAssignees => {
            DlpIncidentsPlan::LegacyListAssignees { format }
        }
        DlpLegacyIncidentsCommand::SaveAssignee(args) => {
            let input = require_body(&args.body)?;
            if let Input::Ready(value) = &input {
                validate_schema(value, IncidentAssigneeDTO::parse, "incident assignee", true)?;
            }
            DlpIncidentsPlan::LegacySaveAssignee { input }
        }
        DlpLegacyIncidentsCommand::GetAssignee(DlpLegacyAssigneeGetArgs { assignee_id }) => {
            crate::segment::check_segment("assignee id", assignee_id)?;
            DlpIncidentsPlan::LegacyGetAssignee {
                assignee_id: assignee_id.clone(),
                format,
            }
        }
    };
    Ok(Some(plan))
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

fn render_detail_scrubbed(
    invocation: &mut Invocation,
    mut record: OValue,
    format: Format,
) -> Result<(), CliError> {
    scrub_secrets(&mut record, &invocation.secrets);
    gw_views::render_detail(&mut invocation.output, &record, format)
}

fn read_and_parse<M>(
    invocation: &Invocation,
    input: &Input,
    parse: impl FnOnce(Value, scm::validation::Mode) -> scm::Result<M>,
    label: &str,
) -> Result<M, CliError> {
    let raw = body::read_input(input, Texts::Body, &invocation.output)?;
    validate_schema(&raw, parse, label, matches!(input, Input::Stdin))
}

pub async fn dispatch(invocation: &mut Invocation, plan: DlpIncidentsPlan) -> Result<(), CliError> {
    match plan {
        DlpIncidentsPlan::Query {
            input,
            include_data_profiles,
            format,
        } => {
            let req = read_and_parse(
                invocation,
                &input,
                IncidentInventoryRequest::parse,
                "incident query",
            )?;
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let answer = value(
                &read(
                    invocation,
                    connected.client.incidents().query(
                        &req,
                        include_data_profiles.then_some(true),
                        None,
                    ),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, answer, format)
        }
        DlpIncidentsPlan::Results {
            token,
            offset,
            page_size,
            include_data_profiles,
            format,
        } => {
            let mut params = IncidentResultsParams::new(token, offset, page_size);
            if include_data_profiles {
                params = params.include_data_profiles(true);
            }
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let answer = value(
                &read(
                    invocation,
                    connected.client.incidents().results(&params, None),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, answer, format)
        }
        DlpIncidentsPlan::Get {
            id,
            include_snippets,
            format,
        } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let answer = value(
                &read(
                    invocation,
                    connected
                        .client
                        .incidents()
                        .get(&id, include_snippets.then_some(true), None),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, answer, format)
        }
        DlpIncidentsPlan::Export { input, format } => {
            let req = read_and_parse(
                invocation,
                &input,
                ResultsDownloadRequest::parse,
                "incident export",
            )?;
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let answer =
                value(&read(invocation, connected.client.incidents().export(&req, None)).await?)?;
            render_detail_scrubbed(invocation, answer, format)
        }
        DlpIncidentsPlan::Update {
            input,
            force,
            format,
        } => {
            let req = read_and_parse(
                invocation,
                &input,
                IncidentUpdateRequest::parse,
                "incident update",
            )?;
            let (dlp, format) = connect(invocation, format).await?;
            if !force && !wc::confirm(invocation, "Bulk-update the selected DLP incidents?")? {
                return Ok(());
            }
            let client = dlp.incidents();
            let answer = send_write(
                invocation,
                Change::Words("incidents", "updated"),
                None,
                false,
                async || client.update(&req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpIncidentsPlan::LegacyList {
            ascending,
            channel,
            start_time,
            end_time,
            file_shas,
            page_number,
            page_size,
            region,
            report_ids,
            sort_by,
            user_ids,
            format,
        } => {
            let mut params = LegacyIncidentListParams::default();
            params.ascending = ascending;
            params.channel = channel;
            params.start_time = start_time;
            params.end_time = end_time;
            params.file_shas = file_shas;
            params.page_number = page_number;
            params.page_size = page_size;
            params.region = region;
            params.report_ids = (!report_ids.is_empty()).then_some(report_ids);
            params.sort_by = sort_by;
            params.user_ids = (!user_ids.is_empty()).then_some(user_ids);
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let answer = value(
                &read(
                    invocation,
                    connected.client.legacy_incidents().list(&params, None),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, answer, format)
        }
        DlpIncidentsPlan::LegacyGet { id, region, format } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let answer = value(
                &read(
                    invocation,
                    connected
                        .client
                        .legacy_incidents()
                        .get(&id, region.as_deref(), None),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, answer, format)
        }
        DlpIncidentsPlan::LegacySetAssignee {
            id,
            assignee,
            region,
        } => {
            let (dlp, _) = connect(invocation, None).await?;
            let client = dlp.legacy_incidents();
            send_write(
                invocation,
                Change::Words("incident assignee", "updated"),
                None,
                false,
                async || {
                    client
                        .set_assignee(&id, &assignee, region.as_deref(), None)
                        .await
                },
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("updated assignee for {}", terminal_safe(&id)));
            Ok(())
        }
        DlpIncidentsPlan::LegacySetNotes { id, notes, region } => {
            let (dlp, _) = connect(invocation, None).await?;
            let client = dlp.legacy_incidents();
            send_write(
                invocation,
                Change::Words("incident notes", "updated"),
                None,
                false,
                async || client.set_notes(&id, &notes, region.as_deref(), None).await,
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("updated notes for {}", terminal_safe(&id)));
            Ok(())
        }
        DlpIncidentsPlan::LegacyDeleteNotes { id, region, force } => {
            let (dlp, _) = connect(invocation, None).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete notes for incident {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.legacy_incidents();
            send_write(
                invocation,
                Change::Words("incident notes", "deleted"),
                None,
                false,
                async || client.delete_notes(&id, region.as_deref(), None).await,
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("deleted notes for {}", terminal_safe(&id)));
            Ok(())
        }
        DlpIncidentsPlan::LegacySetResolutionStatus { id, status, region } => {
            let (dlp, _) = connect(invocation, None).await?;
            let client = dlp.legacy_incidents();
            send_write(
                invocation,
                Change::Words("incident resolution status", "updated"),
                None,
                false,
                async || {
                    client
                        .set_resolution_status(&id, &status, region.as_deref(), None)
                        .await
                },
            )
            .await?;
            invocation.committed = true;
            invocation.output.success(&format!(
                "updated resolution status for {}",
                terminal_safe(&id)
            ));
            Ok(())
        }
        DlpIncidentsPlan::LegacyListAssignees { format } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let raw = read(
                invocation,
                connected.client.legacy_incidents().list_assignees(None),
            )
            .await?;
            let mut rows = Vec::with_capacity(raw.len());
            for item in &raw {
                rows.push(value(item)?);
            }
            let shape = rows.clone();
            for row in &mut rows {
                scrub_secrets(row, &invocation.secrets);
            }
            gw_views::render_list(
                &mut invocation.output,
                &rows,
                &shape,
                format,
                "incident assignees",
            )
        }
        DlpIncidentsPlan::LegacySaveAssignee { input } => {
            let req = read_and_parse(
                invocation,
                &input,
                IncidentAssigneeDTO::parse,
                "incident assignee",
            )?;
            let (dlp, _) = connect(invocation, None).await?;
            let client = dlp.legacy_incidents();
            send_write(
                invocation,
                Change::Words("incident assignee", "saved"),
                None,
                false,
                async || client.save_assignee(&req, None).await,
            )
            .await?;
            invocation.committed = true;
            invocation.output.success("saved incident assignee");
            Ok(())
        }
        DlpIncidentsPlan::LegacyGetAssignee {
            assignee_id,
            format,
        } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let answer = value(
                &read(
                    invocation,
                    connected
                        .client
                        .legacy_incidents()
                        .get_assignee(&assignee_id, None),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, answer, format)
        }
    }
}
