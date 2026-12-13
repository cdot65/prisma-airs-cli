//! DLP 0.3.0 v2/public resource families:
//! - `runtime dlp document-types` (list, get, create, replace, patch, delete)
//! - `runtime dlp edm-datasets` (list, get, delete)
//! - `runtime dlp endpoint-policies` (list, get, create, replace, patch, delete)
//! - `runtime dlp ocr` (get, update)
//! - `runtime dlp peripherals` (list, get, create, replace, delete)
//! - `runtime dlp reports` (get)

use super::Invocation;
use super::dlp_write::{connect, send as send_write};
use super::redteam::{page_value, read, value};
use super::write_common::{self as wc, gate_on_terminals};
use crate::cli::{
    DlpDocumentTypeCreateArgs, DlpDocumentTypesCommand, DlpDocumentTypesGroup,
    DlpEdmDatasetsCommand, DlpEdmDatasetsGroup, DlpEndpointPoliciesCommand,
    DlpEndpointPoliciesGroup, DlpEndpointPolicyListArgs, DlpJsonBodyArgs, DlpListFlags,
    DlpOcrCommand, DlpOcrGetArgs, DlpOcrGroup, DlpOcrUpdateArgs, DlpPeripheralListArgs,
    DlpPeripheralsCommand, DlpPeripheralsGroup, DlpReportGetArgs, DlpReportsCommand,
    DlpReportsGroup, DlpV2ListArgs, DlpV2PatchArgs, DlpV2ReplaceArgs,
};
use crate::clients::WALK_BUDGET;
use crate::dlp::body::{self, Input, Texts};
use crate::dlp::views as dlp_views;
use crate::dlp::walk::{self, Walked};
use crate::dlp::{FALLBACK_PAGE_SIZE, ListParams};
use crate::error::{CliError, InterruptContext, SecretSet};
use crate::gateway::views as gw_views;
use crate::json::OValue;
use crate::output::{Format, terminal_safe};
use crate::pagination;
use crate::writes::Change;
use scm::dlp::models::BinaryFile;
use scm::dlp::models::api_v2::{
    DocumentTypePatchRequest, DocumentTypeRequest, EndpointPolicyPatchRequest,
    EndpointPolicyRequest, OcrEnablementRequest, PeripheralRequest,
};
use scm::dlp::{
    DlpClient, DocumentTypeListParams, DocumentTypeUpload, EdmDatasetListParams,
    EndpointPolicyListParams, PeripheralListParams,
};
use serde_json::{Map, Value};
use std::ffi::{OsStr, OsString};
use std::path::Path;

/// A validated plan for one of the 6 non-incident DLP 0.3.0 command families.
#[derive(Clone, Debug, PartialEq)]
pub enum DlpV2ExtraPlan {
    DocumentTypesList {
        params: ListParams,
        format: Option<Format>,
    },
    DocumentTypesGet {
        id: String,
        format: Option<Format>,
    },
    DocumentTypesCreate {
        metadata: Input,
        file: Option<OsString>,
        positive: Option<OsString>,
        negative: Option<OsString>,
        format: Option<Format>,
    },
    DocumentTypesReplace {
        id: String,
        input: Input,
        force: bool,
        format: Option<Format>,
    },
    DocumentTypesPatch {
        id: String,
        input: Input,
        format: Option<Format>,
    },
    DocumentTypesDelete {
        id: String,
        force: bool,
    },
    EdmDatasetsList {
        params: ListParams,
        format: Option<Format>,
    },
    EdmDatasetsGet {
        id: String,
        format: Option<Format>,
    },
    EdmDatasetsDelete {
        id: String,
        force: bool,
    },
    EndpointPoliciesList {
        params: ListParams,
        enabled: Option<bool>,
        format: Option<Format>,
    },
    EndpointPoliciesGet {
        id: String,
        format: Option<Format>,
    },
    EndpointPoliciesCreate {
        input: Input,
        format: Option<Format>,
    },
    EndpointPoliciesReplace {
        id: String,
        input: Input,
        force: bool,
        format: Option<Format>,
    },
    EndpointPoliciesPatch {
        id: String,
        input: Input,
        format: Option<Format>,
    },
    EndpointPoliciesDelete {
        id: String,
        force: bool,
    },
    OcrGet {
        target_service: Option<String>,
        format: Option<Format>,
    },
    OcrUpdate {
        input: Input,
    },
    PeripheralsList {
        params: ListParams,
        peripheral_type: Option<String>,
        with_groups: Option<bool>,
        format: Option<Format>,
    },
    PeripheralsGet {
        id: String,
        format: Option<Format>,
    },
    PeripheralsCreate {
        input: Input,
        format: Option<Format>,
    },
    PeripheralsReplace {
        id: String,
        input: Input,
        force: bool,
        format: Option<Format>,
    },
    PeripheralsDelete {
        id: String,
        force: bool,
    },
    ReportsGet {
        report_id: String,
        fetch_snippets: bool,
        format: Option<Format>,
    },
}

impl DlpV2ExtraPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::DocumentTypesList { .. }
            | Self::DocumentTypesGet { .. }
            | Self::EdmDatasetsList { .. }
            | Self::EdmDatasetsGet { .. }
            | Self::EndpointPoliciesList { .. }
            | Self::EndpointPoliciesGet { .. }
            | Self::OcrGet { .. }
            | Self::PeripheralsList { .. }
            | Self::PeripheralsGet { .. }
            | Self::ReportsGet { .. } => InterruptContext::NoDataWritten,
            _ => InterruptContext::NothingChanged,
        }
    }
}

/// Scrub registered secrets from every string in `doc`.
pub(super) fn scrub_secrets(doc: &mut OValue, secrets: &SecretSet) {
    match doc {
        OValue::String(text) => {
            if secrets.carried_by(text) {
                *text = crate::error::WITHHELD.to_owned();
            }
        }
        OValue::Array(items) => {
            for item in items {
                scrub_secrets(item, secrets);
            }
        }
        OValue::Object(entries) => {
            for (_, value) in entries {
                scrub_secrets(value, secrets);
            }
        }
        _ => {}
    }
}

pub(super) fn parse_bool_flag(flag: &str, raw: &str) -> Result<bool, CliError> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(CliError::usage(format!("{flag} must be true or false"))),
    }
}

fn check_id(resource: &str, id: &str) -> Result<String, CliError> {
    crate::segment::check_segment(&format!("{resource} id"), id)?;
    Ok(id.to_owned())
}

fn v2_list_params(flags: &DlpListFlags, sort: &[String]) -> Result<ListParams, CliError> {
    let mut params = crate::dlp::list_params(flags, sort, true, false)?;
    if sort.is_empty() {
        params.sort.clear();
    }
    Ok(params)
}

pub(super) fn require_body(args: &DlpJsonBodyArgs) -> Result<Input, CliError> {
    let stdin_tty = crate::input::Terminals::detect().stdin;
    body::hatch(
        args.body.as_deref(),
        args.body_file.as_deref(),
        None,
        Texts::Body,
        stdin_tty,
    )?
    .ok_or_else(|| CliError::usage("Provide --body <json|-> or --body-file <path>"))
}

fn plan_patch_input(args: &DlpV2PatchArgs) -> Result<Input, CliError> {
    let stdin_tty = crate::input::Terminals::detect().stdin;
    let flag = body::first_given(&[
        ("set", !args.set.is_empty()),
        ("clear", !args.clear.is_empty()),
    ]);
    if let Some(input) = body::hatch(
        args.body.body.as_deref(),
        args.body.body_file.as_deref(),
        flag,
        Texts::Body,
        stdin_tty,
    )? {
        return Ok(input);
    }
    let patch = crate::dlp::patch::merge_patch(&args.set, &args.clear)
        .map_err(|error| CliError::usage(error.message()))?;
    Ok(Input::Ready(Value::Object(patch)))
}

fn parse_peripheral_request(
    value: Value,
    mode: scm::validation::Mode,
) -> scm::Result<PeripheralRequest> {
    let checked =
        scm::validation::parse("vendor:dlp-v2:5c22b41:createPeripheral:body", value, mode)?;
    serde_json::from_value(checked).map_err(|_| scm::Error::new(scm::ErrorKind::Validation))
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

fn check_ready<M>(
    input: &Input,
    parse: impl FnOnce(Value, scm::validation::Mode) -> scm::Result<M>,
    label: &str,
) -> Result<(), CliError> {
    if let Input::Ready(value) = input {
        validate_schema(value, parse, label, true)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Planning
// ---------------------------------------------------------------------------

pub fn plan_document_types(
    group: &DlpDocumentTypesGroup,
    format: Option<Format>,
) -> Result<Option<DlpV2ExtraPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpDocumentTypesCommand::List(DlpV2ListArgs { paging, sort }) => {
            DlpV2ExtraPlan::DocumentTypesList {
                params: v2_list_params(paging, sort)?,
                format,
            }
        }
        DlpDocumentTypesCommand::Get(args) => DlpV2ExtraPlan::DocumentTypesGet {
            id: check_id("document type", &args.id)?,
            format,
        },
        DlpDocumentTypesCommand::Create(DlpDocumentTypeCreateArgs {
            body,
            file,
            positive,
            negative,
        }) => {
            let metadata = require_body(body)?;
            for (flag, path) in [
                ("--file", file),
                ("--positive", positive),
                ("--negative", negative),
            ] {
                if let Some(p) = path
                    && p.is_empty()
                {
                    return Err(CliError::usage(format!("{flag} needs a path")));
                }
            }
            if let Input::Ready(value) = &metadata {
                let parsed =
                    validate_schema(value, DocumentTypeRequest::parse, "document type", true)?;
                if file.is_some() && !body::file_name_ok(&parsed.original_file_name) {
                    return Err(CliError::usage(
                        "Invalid document type original_file_name for file upload",
                    ));
                }
            }
            DlpV2ExtraPlan::DocumentTypesCreate {
                metadata,
                file: file.clone(),
                positive: positive.clone(),
                negative: negative.clone(),
                format,
            }
        }
        DlpDocumentTypesCommand::Replace(DlpV2ReplaceArgs { id, body, force }) => {
            let id = check_id("document type", id)?;
            let input = require_body(body)?;
            check_ready(&input, DocumentTypeRequest::parse, "document type")?;
            gate_on_terminals(*force, &format!("replace document type {id}"))?;
            DlpV2ExtraPlan::DocumentTypesReplace {
                id,
                input,
                force: *force,
                format,
            }
        }
        DlpDocumentTypesCommand::Patch(args) => {
            let id = check_id("document type", &args.id)?;
            let input = plan_patch_input(args)?;
            check_ready(
                &input,
                DocumentTypePatchRequest::parse,
                "document type patch",
            )?;
            DlpV2ExtraPlan::DocumentTypesPatch { id, input, format }
        }
        DlpDocumentTypesCommand::Delete(args) => {
            let id = check_id("document type", &args.id)?;
            gate_on_terminals(args.force, &format!("delete document type {id}"))?;
            DlpV2ExtraPlan::DocumentTypesDelete {
                id,
                force: args.force,
            }
        }
    };
    Ok(Some(plan))
}

pub fn plan_edm_datasets(
    group: &DlpEdmDatasetsGroup,
    format: Option<Format>,
) -> Result<Option<DlpV2ExtraPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpEdmDatasetsCommand::List(DlpV2ListArgs { paging, sort }) => {
            DlpV2ExtraPlan::EdmDatasetsList {
                params: v2_list_params(paging, sort)?,
                format,
            }
        }
        DlpEdmDatasetsCommand::Get(args) => DlpV2ExtraPlan::EdmDatasetsGet {
            id: check_id("EDM dataset", &args.id)?,
            format,
        },
        DlpEdmDatasetsCommand::Delete(args) => {
            let id = check_id("EDM dataset", &args.id)?;
            gate_on_terminals(args.force, &format!("delete EDM dataset {id}"))?;
            DlpV2ExtraPlan::EdmDatasetsDelete {
                id,
                force: args.force,
            }
        }
    };
    Ok(Some(plan))
}

pub fn plan_endpoint_policies(
    group: &DlpEndpointPoliciesGroup,
    format: Option<Format>,
) -> Result<Option<DlpV2ExtraPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpEndpointPoliciesCommand::List(DlpEndpointPolicyListArgs {
            paging,
            sort,
            enabled,
        }) => {
            let params = v2_list_params(paging, sort)?;
            let enabled = enabled
                .as_deref()
                .map(|raw| parse_bool_flag("--enabled", raw))
                .transpose()?;
            DlpV2ExtraPlan::EndpointPoliciesList {
                params,
                enabled,
                format,
            }
        }
        DlpEndpointPoliciesCommand::Get(args) => DlpV2ExtraPlan::EndpointPoliciesGet {
            id: check_id("endpoint policy", &args.id)?,
            format,
        },
        DlpEndpointPoliciesCommand::Create(args) => {
            let input = require_body(&args.body)?;
            check_ready(&input, EndpointPolicyRequest::parse, "endpoint policy")?;
            DlpV2ExtraPlan::EndpointPoliciesCreate { input, format }
        }
        DlpEndpointPoliciesCommand::Replace(DlpV2ReplaceArgs { id, body, force }) => {
            let id = check_id("endpoint policy", id)?;
            let input = require_body(body)?;
            check_ready(&input, EndpointPolicyRequest::parse, "endpoint policy")?;
            gate_on_terminals(*force, &format!("replace endpoint policy {id}"))?;
            DlpV2ExtraPlan::EndpointPoliciesReplace {
                id,
                input,
                force: *force,
                format,
            }
        }
        DlpEndpointPoliciesCommand::Patch(args) => {
            let id = check_id("endpoint policy", &args.id)?;
            let input = plan_patch_input(args)?;
            check_ready(
                &input,
                EndpointPolicyPatchRequest::parse,
                "endpoint policy patch",
            )?;
            DlpV2ExtraPlan::EndpointPoliciesPatch { id, input, format }
        }
        DlpEndpointPoliciesCommand::Delete(args) => {
            let id = check_id("endpoint policy", &args.id)?;
            gate_on_terminals(args.force, &format!("delete endpoint policy {id}"))?;
            DlpV2ExtraPlan::EndpointPoliciesDelete {
                id,
                force: args.force,
            }
        }
    };
    Ok(Some(plan))
}

pub fn plan_ocr(
    group: &DlpOcrGroup,
    format: Option<Format>,
) -> Result<Option<DlpV2ExtraPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpOcrCommand::Get(DlpOcrGetArgs { target_service }) => {
            if let Some(svc) = target_service
                && (svc.is_empty() || svc.len() > 4096 || svc.chars().any(char::is_control))
            {
                return Err(CliError::usage("Invalid --target-service"));
            }
            DlpV2ExtraPlan::OcrGet {
                target_service: target_service.clone(),
                format,
            }
        }
        DlpOcrCommand::Update(DlpOcrUpdateArgs {
            body,
            target_service,
            enablement,
        }) => {
            let stdin_tty = crate::input::Terminals::detect().stdin;
            let first = body::first_given(&[
                ("target-service", target_service.is_some()),
                ("enablement", enablement.is_some()),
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
                    let Some(service) = target_service else {
                        return Err(CliError::usage(
                            "Provide --body/--body-file or both --target-service and --enablement",
                        ));
                    };
                    let Some(state) = enablement else {
                        return Err(CliError::usage(
                            "--enablement is required with --target-service",
                        ));
                    };
                    let mut map = Map::new();
                    map.insert(
                        "target_service_name".to_owned(),
                        Value::String(service.clone()),
                    );
                    map.insert("ocr_enablement".to_owned(), Value::String(state.clone()));
                    Input::Ready(Value::Object(map))
                }
            };
            check_ready(&input, OcrEnablementRequest::parse, "OCR enablement")?;
            DlpV2ExtraPlan::OcrUpdate { input }
        }
    };
    Ok(Some(plan))
}

pub fn plan_peripherals(
    group: &DlpPeripheralsGroup,
    format: Option<Format>,
) -> Result<Option<DlpV2ExtraPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpPeripheralsCommand::List(DlpPeripheralListArgs {
            paging,
            sort,
            peripheral_type,
            with_groups,
        }) => {
            let params = v2_list_params(paging, sort)?;
            if let Some(kind) = peripheral_type
                && (kind.is_empty() || kind.len() > 4096 || kind.chars().any(char::is_control))
            {
                return Err(CliError::usage("Invalid --peripheral-type"));
            }
            let with_groups = with_groups
                .as_deref()
                .map(|raw| parse_bool_flag("--with-groups", raw))
                .transpose()?;
            DlpV2ExtraPlan::PeripheralsList {
                params,
                peripheral_type: peripheral_type.clone(),
                with_groups,
                format,
            }
        }
        DlpPeripheralsCommand::Get(args) => DlpV2ExtraPlan::PeripheralsGet {
            id: check_id("peripheral", &args.id)?,
            format,
        },
        DlpPeripheralsCommand::Create(args) => {
            let input = require_body(&args.body)?;
            check_ready(&input, parse_peripheral_request, "peripheral")?;
            DlpV2ExtraPlan::PeripheralsCreate { input, format }
        }
        DlpPeripheralsCommand::Replace(DlpV2ReplaceArgs { id, body, force }) => {
            let id = check_id("peripheral", id)?;
            let input = require_body(body)?;
            check_ready(&input, parse_peripheral_request, "peripheral")?;
            gate_on_terminals(*force, &format!("replace peripheral {id}"))?;
            DlpV2ExtraPlan::PeripheralsReplace {
                id,
                input,
                force: *force,
                format,
            }
        }
        DlpPeripheralsCommand::Delete(args) => {
            let id = check_id("peripheral", &args.id)?;
            gate_on_terminals(args.force, &format!("delete peripheral {id}"))?;
            DlpV2ExtraPlan::PeripheralsDelete {
                id,
                force: args.force,
            }
        }
    };
    Ok(Some(plan))
}

pub fn plan_reports(
    group: &DlpReportsGroup,
    format: Option<Format>,
) -> Result<Option<DlpV2ExtraPlan>, CliError> {
    let Some(command) = &group.command else {
        return Ok(None);
    };
    let plan = match command {
        DlpReportsCommand::Get(DlpReportGetArgs {
            report_id,
            fetch_snippets,
        }) => DlpV2ExtraPlan::ReportsGet {
            report_id: check_id("report", report_id)?,
            fetch_snippets: *fetch_snippets,
            format,
        },
    };
    Ok(Some(plan))
}

// ---------------------------------------------------------------------------
// Dispatch helpers
// ---------------------------------------------------------------------------

async fn run_spring_list<F, Fut>(
    invocation: &mut Invocation,
    params: &ListParams,
    format: Option<Format>,
    label: &str,
    mut fetch: F,
) -> Result<(), CliError>
where
    F: FnMut(DlpClient, Option<u64>, Option<u32>, Option<scm::RequestOptions>) -> Fut,
    Fut: std::future::Future<Output = Result<OValue, scm::Error>>,
{
    let deadline = if params.all {
        Some(super::walk_options()?)
    } else {
        None
    };
    let connected = invocation.connect_dlp(deadline.as_ref()).await?;
    let format = connected.format(format);
    let dlp = connected.client;
    let (rows, status) = match &deadline {
        Some(deadline) => {
            let size = params.limit.unwrap_or(FALLBACK_PAGE_SIZE);
            let walked: Walked = walk::walk(size, params.max, |page, size| {
                fetch(dlp.clone(), Some(page), Some(size), Some(deadline.clone()))
            })
            .await
            .map_err(|error| invocation.management_error(&error, WALK_BUDGET))?;
            let status = if walked.stopped_at_max {
                pagination::showing_first(walked.rows.len(), params.max)
            } else {
                dlp_views::all_status(walked.rows.len())
            };
            (walked.rows, status)
        }
        None => {
            let (page, size) = params.server_page();
            let answer = read(invocation, fetch(dlp.clone(), page, size, None)).await?;
            let rows = walk::rows_of(&answer);
            let status = dlp_views::server_page_status(&answer, rows.len());
            (rows, status)
        }
    };
    let shape = rows.clone();
    let mut shown = rows;
    for row in &mut shown {
        scrub_secrets(row, &invocation.secrets);
    }
    gw_views::render_list(&mut invocation.output, &shown, &shape, format, label)?;
    invocation.output.status(&status);
    Ok(())
}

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

fn read_binary_upload(path: &OsStr, default_name: &str) -> Result<(BinaryFile, usize), CliError> {
    let bytes = crate::files::read_bytes(path, crate::files::UPLOAD_LIMIT)?;
    let len = bytes.len();
    let mut file = BinaryFile::new(bytes).map_err(|_| {
        CliError::operational(format!(
            "Failed to prepare upload file {}",
            crate::files::shown(path)
        ))
    })?;
    let name = Path::new(path)
        .file_name()
        .and_then(OsStr::to_str)
        .filter(|name| body::file_name_ok(name))
        .unwrap_or(default_name);
    file = file.with_filename(name).map_err(|_| {
        CliError::operational(format!(
            "Invalid upload filename for {}",
            crate::files::shown(path)
        ))
    })?;
    Ok((file, len))
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

pub async fn dispatch(invocation: &mut Invocation, plan: DlpV2ExtraPlan) -> Result<(), CliError> {
    match plan {
        DlpV2ExtraPlan::DocumentTypesList { params, format } => {
            let sort = params.sort.clone();
            run_spring_list(
                invocation,
                &params,
                format,
                "document types",
                move |dlp, page, size, opts| {
                    let sort = sort.clone();
                    async move {
                        let mut query = DocumentTypeListParams::new().sort(sort);
                        query.page = page;
                        query.size = size;
                        page_value(&dlp.document_types().list(&query, opts.as_ref()).await?)
                    }
                },
            )
            .await
        }
        DlpV2ExtraPlan::DocumentTypesGet { id, format } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let record =
                value(&read(invocation, connected.client.document_types().get(&id, None)).await?)?;
            render_detail_scrubbed(invocation, record, format)
        }
        DlpV2ExtraPlan::DocumentTypesCreate {
            metadata,
            file,
            positive,
            negative,
            format,
        } => {
            let raw = body::read_input(&metadata, Texts::Body, &invocation.output)?;
            let req = validate_schema(
                &raw,
                DocumentTypeRequest::parse,
                "document type",
                matches!(metadata, Input::Stdin),
            )?;
            if file.is_some() && !body::file_name_ok(&req.original_file_name) {
                return Err(CliError::usage(
                    "Invalid document type original_file_name for file upload",
                ));
            }
            let mut total_bytes = serde_json::to_vec(&raw).map_or(0, |v| v.len());
            let mut upload = DocumentTypeUpload::new(req);
            if let Some(path) = &file {
                let bytes = crate::files::read_bytes(path, crate::files::UPLOAD_LIMIT)?;
                total_bytes = total_bytes.saturating_add(bytes.len());
                let bin = BinaryFile::new(bytes)
                    .map_err(|_| CliError::operational("Invalid --file payload"))?;
                upload = upload.file(bin);
            }
            if let Some(path) = &positive {
                let (bin, len) = read_binary_upload(path, "positive.bin")?;
                total_bytes = total_bytes.saturating_add(len);
                upload = upload.positive(bin);
            }
            if let Some(path) = &negative {
                let (bin, len) = read_binary_upload(path, "negative.bin")?;
                total_bytes = total_bytes.saturating_add(len);
                upload = upload.negative(bin);
            }
            if total_bytes > body::UPLOAD_BUDGET {
                return Err(CliError::operational(
                    "Document type upload exceeds the 8 MiB upload limit",
                ));
            }
            let (dlp, format) = connect(invocation, format).await?;
            let client = dlp.document_types();
            let answer = send_write(
                invocation,
                Change::Words("document type", "created"),
                Some("Check 'airs runtime dlp document-types list' before creating it again."),
                false,
                async || client.create(&upload, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::DocumentTypesReplace {
            id,
            input,
            force,
            format,
        } => {
            let req = read_and_parse(
                invocation,
                &input,
                DocumentTypeRequest::parse,
                "document type",
            )?;
            let (dlp, format) = connect(invocation, format).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Replace document type {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.document_types();
            let answer = send_write(
                invocation,
                Change::Words("document type", "replaced"),
                None,
                false,
                async || client.replace(&id, &req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::DocumentTypesPatch { id, input, format } => {
            let req = read_and_parse(
                invocation,
                &input,
                DocumentTypePatchRequest::parse,
                "document type patch",
            )?;
            let (dlp, format) = connect(invocation, format).await?;
            let client = dlp.document_types();
            let answer = send_write(
                invocation,
                Change::Words("document type", "patched"),
                None,
                false,
                async || client.patch(&id, &req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::DocumentTypesDelete { id, force } => {
            let (dlp, _) = connect(invocation, None).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete document type {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.document_types();
            send_write(
                invocation,
                Change::Words("document type", "deleted"),
                None,
                false,
                async || client.delete(&id, None).await,
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("deleted {}", terminal_safe(&id)));
            Ok(())
        }
        DlpV2ExtraPlan::EdmDatasetsList { params, format } => {
            let sort = params.sort.clone();
            run_spring_list(
                invocation,
                &params,
                format,
                "EDM datasets",
                move |dlp, page, size, opts| {
                    let sort = sort.clone();
                    async move {
                        let mut query = EdmDatasetListParams::new().sort(sort);
                        query.page = page;
                        query.size = size;
                        page_value(&dlp.edm_datasets().list(&query, opts.as_ref()).await?)
                    }
                },
            )
            .await
        }
        DlpV2ExtraPlan::EdmDatasetsGet { id, format } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let record =
                value(&read(invocation, connected.client.edm_datasets().get(&id, None)).await?)?;
            render_detail_scrubbed(invocation, record, format)
        }
        DlpV2ExtraPlan::EdmDatasetsDelete { id, force } => {
            let (dlp, _) = connect(invocation, None).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete EDM dataset {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.edm_datasets();
            send_write(
                invocation,
                Change::Words("EDM dataset", "deleted"),
                None,
                false,
                async || client.delete(&id, None).await,
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("deleted {}", terminal_safe(&id)));
            Ok(())
        }
        DlpV2ExtraPlan::EndpointPoliciesList {
            params,
            enabled,
            format,
        } => {
            let sort = params.sort.clone();
            run_spring_list(
                invocation,
                &params,
                format,
                "endpoint policies",
                move |dlp, page, size, opts| {
                    let sort = sort.clone();
                    async move {
                        let mut query = EndpointPolicyListParams::default();
                        query.page = page;
                        query.size = size;
                        query.sort = sort;
                        query.enabled = enabled;
                        page_value(&dlp.endpoint_policies().list(&query, opts.as_ref()).await?)
                    }
                },
            )
            .await
        }
        DlpV2ExtraPlan::EndpointPoliciesGet { id, format } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let record = value(
                &read(
                    invocation,
                    connected.client.endpoint_policies().get(&id, None),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, record, format)
        }
        DlpV2ExtraPlan::EndpointPoliciesCreate { input, format } => {
            let req = read_and_parse(
                invocation,
                &input,
                EndpointPolicyRequest::parse,
                "endpoint policy",
            )?;
            let (dlp, format) = connect(invocation, format).await?;
            let client = dlp.endpoint_policies();
            let answer = send_write(
                invocation,
                Change::Words("endpoint policy", "created"),
                Some("Check 'airs runtime dlp endpoint-policies list' before creating it again."),
                false,
                async || client.create(&req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::EndpointPoliciesReplace {
            id,
            input,
            force,
            format,
        } => {
            let req = read_and_parse(
                invocation,
                &input,
                EndpointPolicyRequest::parse,
                "endpoint policy",
            )?;
            let (dlp, format) = connect(invocation, format).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Replace endpoint policy {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.endpoint_policies();
            let answer = send_write(
                invocation,
                Change::Words("endpoint policy", "replaced"),
                None,
                false,
                async || client.replace(&id, &req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::EndpointPoliciesPatch { id, input, format } => {
            let req = read_and_parse(
                invocation,
                &input,
                EndpointPolicyPatchRequest::parse,
                "endpoint policy patch",
            )?;
            let (dlp, format) = connect(invocation, format).await?;
            let client = dlp.endpoint_policies();
            let answer = send_write(
                invocation,
                Change::Words("endpoint policy", "patched"),
                None,
                false,
                async || client.patch(&id, &req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::EndpointPoliciesDelete { id, force } => {
            let (dlp, _) = connect(invocation, None).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete endpoint policy {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.endpoint_policies();
            send_write(
                invocation,
                Change::Words("endpoint policy", "deleted"),
                None,
                false,
                async || client.delete(&id, None).await,
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("deleted {}", terminal_safe(&id)));
            Ok(())
        }
        DlpV2ExtraPlan::OcrGet {
            target_service,
            format,
        } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let record = value(
                &read(
                    invocation,
                    connected.client.ocr().get(target_service.as_deref(), None),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, record, format)
        }
        DlpV2ExtraPlan::OcrUpdate { input } => {
            let req = read_and_parse(
                invocation,
                &input,
                OcrEnablementRequest::parse,
                "OCR enablement",
            )?;
            let (dlp, _) = connect(invocation, None).await?;
            let client = dlp.ocr();
            send_write(
                invocation,
                Change::Words("OCR enablement", "updated"),
                None,
                false,
                async || client.update(&req, None).await,
            )
            .await?;
            invocation.committed = true;
            invocation.output.success("updated OCR enablement");
            Ok(())
        }
        DlpV2ExtraPlan::PeripheralsList {
            params,
            peripheral_type,
            with_groups,
            format,
        } => {
            let sort = params.sort.clone();
            run_spring_list(
                invocation,
                &params,
                format,
                "peripherals",
                move |dlp, page, size, opts| {
                    let sort = sort.clone();
                    let peripheral_type = peripheral_type.clone();
                    async move {
                        let mut query = PeripheralListParams::default();
                        query.page = page;
                        query.size = size;
                        query.sort = sort;
                        query.peripheral_type = peripheral_type;
                        query.with_groups = with_groups;
                        page_value(&dlp.peripherals().list(&query, opts.as_ref()).await?)
                    }
                },
            )
            .await
        }
        DlpV2ExtraPlan::PeripheralsGet { id, format } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let record =
                value(&read(invocation, connected.client.peripherals().get(&id, None)).await?)?;
            render_detail_scrubbed(invocation, record, format)
        }
        DlpV2ExtraPlan::PeripheralsCreate { input, format } => {
            let req = read_and_parse(invocation, &input, parse_peripheral_request, "peripheral")?;
            let (dlp, format) = connect(invocation, format).await?;
            let client = dlp.peripherals();
            let answer = send_write(
                invocation,
                Change::Words("peripheral", "created"),
                Some("Check 'airs runtime dlp peripherals list' before creating it again."),
                false,
                async || client.create(&req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::PeripheralsReplace {
            id,
            input,
            force,
            format,
        } => {
            let req = read_and_parse(invocation, &input, parse_peripheral_request, "peripheral")?;
            let (dlp, format) = connect(invocation, format).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Replace peripheral {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.peripherals();
            let answer = send_write(
                invocation,
                Change::Words("peripheral", "replaced"),
                None,
                false,
                async || client.replace(&id, &req, None).await,
            )
            .await?;
            invocation.committed = true;
            render_detail_scrubbed(invocation, value(&answer)?, format)
        }
        DlpV2ExtraPlan::PeripheralsDelete { id, force } => {
            let (dlp, _) = connect(invocation, None).await?;
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete peripheral {}?", terminal_safe(&id)),
                )?
            {
                return Ok(());
            }
            let client = dlp.peripherals();
            send_write(
                invocation,
                Change::Words("peripheral", "deleted"),
                None,
                false,
                async || client.delete(&id, None).await,
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("deleted {}", terminal_safe(&id)));
            Ok(())
        }
        DlpV2ExtraPlan::ReportsGet {
            report_id,
            fetch_snippets,
            format,
        } => {
            let connected = invocation.connect_dlp(None).await?;
            let format = connected.format(format);
            let record = value(
                &read(
                    invocation,
                    connected.client.reports().get(
                        &report_id,
                        fetch_snippets.then_some(true),
                        None,
                    ),
                )
                .await?,
            )?;
            render_detail_scrubbed(invocation, record, format)
        }
    }
}
