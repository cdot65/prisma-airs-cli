//! Model Security supply chain command groups (`scm-sdk 0.3.0`):
//! - `model-security artifact-scans` (list, get, create, lookup, upload-url, evaluations, violations)
//! - `model-security artifacts` (list, get)
//! - `model-security supply-chain-groups` / `scsg` (list, get, create, update, delete, rule-instances)
//! - `model-security artifact-overrides` (list, get, create, delete)
//!
//! `airs supplychain skills|groups|overrides` (DESIGN §25) run the same plans with a
//! [`SupplyChainScope`]: its workspace goes on every request, and the hints name the
//! `supplychain` commands. The `model-security` paths above are hidden from help and go
//! away in 10.0.

use super::Invocation;
use super::modelsec::Connected;
use super::modelsec_write as mw;
use super::redteam::{page_value, read, value};
use super::strata::push;
use super::write_common::gate_on_terminals;
use crate::cli::{
    MsArtifactOverridesCommand, MsArtifactOverridesGroup, MsArtifactScansCommand,
    MsArtifactScansGroup, MsArtifactsCommand, MsArtifactsGroup, MsListFlags,
    MsScsgRuleInstancesCommand, MsSupplyChainGroupsCommand, MsSupplyChainGroupsGroup,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::error::{CliError, InterruptContext};
use crate::gateway::{views, withhold};
use crate::json::OValue;
use crate::modelsec;
use crate::output::Format;
use crate::walk::{self, ListParams, Page};
use crate::writes::Change;
use scm::airs::model_security::models::data_plane::{
    ArtifactScanCreateRequest, ArtifactScanLookupRequest,
};
use scm::airs::model_security::models::management::{
    ArtifactOverrideCreateRequest, ScsgRuleInstancesBulkPatchRequest,
    SupplyChainSecurityGroupCreateRequest, SupplyChainSecurityGroupPatchRequest,
};
use scm::airs::model_security::{
    ArtifactListOptions, ArtifactOverrideListOptions, ArtifactScanEvaluationListOptions,
    ArtifactScanListOptions, ArtifactScanViolationListOptions, ModelSecurityClient,
    SupplyChainGroupListOptions, SupplyChainRuleInstanceListOptions,
};
use serde_json::{Map, Value};
use std::ffi::OsString;

const DEFAULT_PAGE_SIZE: u32 = 20;
const WALK_PAGE_SIZE: u32 = 100;

/// A validated Model Security supply chain command plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SupplyChainPlan {
    ArtifactScansList {
        parent_uuid: Option<String>,
        statuses: Vec<String>,
        artifact_types: Vec<String>,
        fingerprint: Option<String>,
        search_query: Option<String>,
        start_time: Option<String>,
        end_time: Option<String>,
        sort_field: Option<String>,
        sort_order: Option<String>,
        params: ListParams,
        format: Option<Format>,
    },
    ArtifactScansGet {
        uuid: String,
        format: Option<Format>,
    },
    ArtifactScansCreate {
        config: OsString,
        format: Option<Format>,
    },
    ArtifactScansLookup {
        config: Option<OsString>,
        fingerprint: Option<String>,
        scsg_uuid: Option<String>,
        channel: Option<String>,
        format: Option<Format>,
    },
    ArtifactScansUploadUrl {
        format: Option<Format>,
    },
    ArtifactScansEvaluations {
        scan_uuid: String,
        result: Option<String>,
        rule_instance_uuid: Option<String>,
        sort_field: Option<String>,
        sort_order: Option<String>,
        params: ListParams,
        format: Option<Format>,
    },
    ArtifactScansViolations {
        scan_uuid: String,
        params: ListParams,
        format: Option<Format>,
    },
    ArtifactsList {
        artifact_type: String,
        search_query: Option<String>,
        fingerprint: Option<String>,
        outcomes: Vec<String>,
        source_types: Vec<String>,
        channels: Vec<String>,
        sort_field: Option<String>,
        sort_order: Option<String>,
        start_time: Option<String>,
        end_time: Option<String>,
        params: ListParams,
        format: Option<Format>,
    },
    ArtifactsGet {
        uuid: String,
        format: Option<Format>,
    },
    ScsgList {
        search_query: Option<String>,
        source_types: Vec<String>,
        sort_field: Option<String>,
        sort_dir: Option<String>,
        params: ListParams,
        format: Option<Format>,
    },
    ScsgGet {
        uuid: String,
        format: Option<Format>,
    },
    ScsgCreate {
        config: Option<OsString>,
        name: Option<String>,
        description: Option<String>,
        format: Option<Format>,
    },
    ScsgUpdate {
        uuid: String,
        config: Option<OsString>,
        name: Option<String>,
        description: Option<String>,
        format: Option<Format>,
    },
    ScsgDelete {
        uuid: String,
        force: bool,
    },
    ScsgRuleInstancesList {
        group_uuid: String,
        artifact_type: Option<String>,
        security_rule_uuid: Option<String>,
        state: Option<String>,
        is_custom: Option<bool>,
        params: ListParams,
        format: Option<Format>,
    },
    ScsgRuleInstancesGet {
        group_uuid: String,
        instance_uuid: String,
        format: Option<Format>,
    },
    ScsgRuleInstancesUpdate {
        group_uuid: String,
        config: OsString,
        format: Option<Format>,
    },
    OverridesList {
        artifact_type: Option<String>,
        artifact_name: Option<String>,
        fingerprint: Option<String>,
        trusted_by: Option<String>,
        query: Option<String>,
        sort_field: Option<String>,
        sort_dir: Option<String>,
        params: ListParams,
        format: Option<Format>,
    },
    OverridesGet {
        uuid: String,
        format: Option<Format>,
    },
    OverridesCreate {
        config: Option<OsString>,
        artifact_name: Option<String>,
        artifact_type: Option<String>,
        decision: Option<String>,
        fingerprint: Option<String>,
        trusted_by: Option<String>,
        original_scan_uuid: Option<String>,
        reason: Option<String>,
        format: Option<Format>,
    },
    OverridesDelete {
        uuid: String,
        force: bool,
    },
}

impl SupplyChainPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::ArtifactScansList { .. }
            | Self::ArtifactScansGet { .. }
            | Self::ArtifactScansEvaluations { .. }
            | Self::ArtifactScansViolations { .. }
            | Self::ArtifactsList { .. }
            | Self::ArtifactsGet { .. }
            | Self::ScsgList { .. }
            | Self::ScsgGet { .. }
            | Self::ScsgRuleInstancesList { .. }
            | Self::ScsgRuleInstancesGet { .. }
            | Self::OverridesList { .. }
            | Self::OverridesGet { .. } => InterruptContext::NoDataWritten,
            _ => InterruptContext::NothingChanged,
        }
    }
}

/// The `supplychain` view of these commands (DESIGN §25).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SupplyChainScope {
    /// The workspace scope name sent as `x-workspace-id` (none: no header).
    pub workspace: Option<String>,
    /// The tenant the run loaded, named by every printed command.
    pub tenant: Option<String>,
}

/// What a printed command is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noun {
    Scans,
    Groups,
    Overrides,
}

impl Invocation {
    /// The command that inspects `noun` where this run was typed: `airs model-security
    /// artifact-scans <args>`, or `airs --tenant <name> supplychain [--workspace <scope>]
    /// skills <args>`.
    pub fn supply_chain_command(&self, noun: Noun, args: &[&str]) -> String {
        let Some(scope) = &self.supply_chain else {
            let group = match noun {
                Noun::Scans => "artifact-scans",
                Noun::Groups => "supply-chain-groups",
                Noun::Overrides => "artifact-overrides",
            };
            return format!("airs model-security {group} {}", args.join(" "));
        };
        let mut words = push::program_words(scope.tenant.as_deref());
        words.push("supplychain".to_owned());
        if let Some(workspace) = &scope.workspace {
            push::push_option(&mut words, "--workspace", workspace);
        }
        words.push(
            match noun {
                Noun::Scans => "skills",
                Noun::Groups => "groups",
                Noun::Overrides => "overrides",
            }
            .to_owned(),
        );
        words.extend(args.iter().map(|&arg| arg.to_owned()));
        push::command_line(&words)
    }
}

fn uuid(field: &str, value: &str) -> Result<String, CliError> {
    modelsec::check_uuid(field, value)?;
    Ok(value.to_owned())
}

fn opt_uuid(field: &str, value: Option<&String>) -> Result<Option<String>, CliError> {
    value.map(|v| uuid(field, v)).transpose()
}

fn filter(flag: &str, value: Option<&String>) -> Result<Option<String>, CliError> {
    modelsec::filter(flag, value.map(String::as_str))
}

fn filter_vec(flag: &str, values: &[String]) -> Result<Vec<String>, CliError> {
    values
        .iter()
        .map(|v| {
            modelsec::filter(flag, Some(v.as_str())).and_then(|opt| {
                opt.ok_or_else(|| CliError::usage(format!("{flag} cannot be empty")))
            })
        })
        .collect()
}

fn paging(flags: &MsListFlags) -> Result<ListParams, CliError> {
    modelsec::list_params(
        flags.limit.as_deref(),
        flags.offset.as_deref(),
        flags.all,
        flags.max.as_deref(),
    )
}

fn opt_bool(flag: &str, value: Option<&str>) -> Result<Option<bool>, CliError> {
    match value {
        None => Ok(None),
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(_) => Err(CliError::usage(format!(
            "Invalid {flag}: expected true or false"
        ))),
    }
}

fn check_time_window(
    start: Option<&str>,
    end: Option<&str>,
) -> Result<(Option<String>, Option<String>), CliError> {
    let window = modelsec::window(start, end, None)?;
    Ok((window.start, window.end))
}

/// Plan `model-security artifact-scans ...`.
pub fn plan_artifact_scans(
    group: &MsArtifactScansGroup,
    format: Option<Format>,
) -> Result<Result<SupplyChainPlan, &'static [&'static str]>, CliError> {
    let Some(command) = &group.command else {
        return Ok(Err(&["model-security", "artifact-scans"]));
    };
    plan_artifact_scan(command, format).map(Ok)
}

/// Plan one artifact scan command (`model-security artifact-scans …`, `supplychain skills …`).
pub fn plan_artifact_scan(
    command: &MsArtifactScansCommand,
    format: Option<Format>,
) -> Result<SupplyChainPlan, CliError> {
    Ok(match command {
        MsArtifactScansCommand::List(args) => {
            let (start_time, end_time) =
                check_time_window(args.start.as_deref(), args.end.as_deref())?;
            SupplyChainPlan::ArtifactScansList {
                parent_uuid: opt_uuid("parent uuid", args.parent_uuid.as_ref())?,
                statuses: filter_vec("--status", &args.status)?,
                artifact_types: filter_vec("--artifact-type", &args.artifact_type)?,
                fingerprint: filter("--fingerprint", args.fingerprint.as_ref())?,
                search_query: filter("--search", args.search.as_ref())?,
                start_time,
                end_time,
                sort_field: filter("--sort-field", args.sort_field.as_ref())?,
                sort_order: filter("--sort-order", args.sort_order.as_ref())?,
                params: paging(&args.paging)?,
                format,
            }
        }
        MsArtifactScansCommand::Get(args) => SupplyChainPlan::ArtifactScansGet {
            uuid: uuid("artifact scan uuid", &args.uuid)?,
            format,
        },
        MsArtifactScansCommand::Create(args) => SupplyChainPlan::ArtifactScansCreate {
            config: args.config.clone(),
            format,
        },
        MsArtifactScansCommand::Lookup(args) => {
            if args.config.is_some()
                && (args.fingerprint.is_some()
                    || args.scsg_uuid.is_some()
                    || args.channel.is_some())
            {
                return Err(CliError::usage(
                    "Pass --config or lookup flags (--fingerprint/--scsg-uuid/--channel), not both",
                ));
            }
            if args.config.is_none() && args.fingerprint.is_none() {
                return Err(CliError::usage(
                    "Pass --config <file> or --fingerprint <sha256>",
                ));
            }
            SupplyChainPlan::ArtifactScansLookup {
                config: args.config.clone(),
                fingerprint: filter("--fingerprint", args.fingerprint.as_ref())?,
                scsg_uuid: opt_uuid("supply chain group uuid", args.scsg_uuid.as_ref())?,
                channel: filter("--channel", args.channel.as_ref())?,
                format,
            }
        }
        MsArtifactScansCommand::UploadUrl => SupplyChainPlan::ArtifactScansUploadUrl { format },
        MsArtifactScansCommand::Evaluations(args) => SupplyChainPlan::ArtifactScansEvaluations {
            scan_uuid: uuid("artifact scan uuid", &args.scan_uuid)?,
            result: filter("--result", args.result.as_ref())?,
            rule_instance_uuid: opt_uuid("rule instance uuid", args.rule_instance_uuid.as_ref())?,
            sort_field: filter("--sort-field", args.sort_field.as_ref())?,
            sort_order: filter("--sort-order", args.sort_order.as_ref())?,
            params: paging(&args.paging)?,
            format,
        },
        MsArtifactScansCommand::Violations(args) => SupplyChainPlan::ArtifactScansViolations {
            scan_uuid: uuid("artifact scan uuid", &args.scan_uuid)?,
            params: paging(&args.paging)?,
            format,
        },
    })
}

/// Plan `model-security artifacts ...`.
pub fn plan_artifacts(
    group: &MsArtifactsGroup,
    format: Option<Format>,
) -> Result<Result<SupplyChainPlan, &'static [&'static str]>, CliError> {
    let Some(command) = &group.command else {
        return Ok(Err(&["model-security", "artifacts"]));
    };
    plan_artifact(command, format).map(Ok)
}

/// Plan one artifact command (`model-security artifacts …`, `supplychain skills inventory …`).
pub fn plan_artifact(
    command: &MsArtifactsCommand,
    format: Option<Format>,
) -> Result<SupplyChainPlan, CliError> {
    Ok(match command {
        MsArtifactsCommand::List(args) => {
            let artifact_type = filter("--artifact-type", Some(&args.artifact_type))?
                .ok_or_else(|| CliError::usage("--artifact-type cannot be empty"))?;
            let (start_time, end_time) =
                check_time_window(args.start.as_deref(), args.end.as_deref())?;
            SupplyChainPlan::ArtifactsList {
                artifact_type,
                search_query: filter("--search", args.search.as_ref())?,
                fingerprint: filter("--fingerprint", args.fingerprint.as_ref())?,
                outcomes: filter_vec("--outcome", &args.outcome)?,
                source_types: filter_vec("--source-type", &args.source_type)?,
                channels: filter_vec("--channel", &args.channel)?,
                sort_field: filter("--sort-field", args.sort_field.as_ref())?,
                sort_order: filter("--sort-order", args.sort_order.as_ref())?,
                start_time,
                end_time,
                params: paging(&args.paging)?,
                format,
            }
        }
        MsArtifactsCommand::Get(args) => SupplyChainPlan::ArtifactsGet {
            uuid: uuid("artifact uuid", &args.uuid)?,
            format,
        },
    })
}

/// Plan `model-security supply-chain-groups ...`.
pub fn plan_supply_chain_groups(
    group: &MsSupplyChainGroupsGroup,
    format: Option<Format>,
) -> Result<Result<SupplyChainPlan, &'static [&'static str]>, CliError> {
    let Some(command) = &group.command else {
        return Ok(Err(&["model-security", "supply-chain-groups"]));
    };
    let plan = match command {
        MsSupplyChainGroupsCommand::List(args) => SupplyChainPlan::ScsgList {
            search_query: filter("--search", args.search.as_ref())?,
            source_types: filter_vec("--source-type", &args.source_type)?,
            sort_field: filter("--sort-field", args.sort_field.as_ref())?,
            sort_dir: filter("--sort-dir", args.sort_dir.as_ref())?,
            params: paging(&args.paging)?,
            format,
        },
        MsSupplyChainGroupsCommand::Get(args) => SupplyChainPlan::ScsgGet {
            uuid: uuid("supply chain group uuid", &args.uuid)?,
            format,
        },
        MsSupplyChainGroupsCommand::Create(args) => {
            if args.config.is_some() && (args.name.is_some() || args.description.is_some()) {
                return Err(CliError::usage(
                    "Pass --config or --name/--description, not both",
                ));
            }
            if args.config.is_none() && args.name.is_none() {
                return Err(CliError::usage("Pass --config <file> or --name <name>"));
            }
            SupplyChainPlan::ScsgCreate {
                config: args.config.clone(),
                name: filter("--name", args.name.as_ref())?,
                description: args.description.clone(),
                format,
            }
        }
        MsSupplyChainGroupsCommand::Update(args) => {
            if args.config.is_some() && (args.name.is_some() || args.description.is_some()) {
                return Err(CliError::usage(
                    "Pass --config or --name/--description, not both",
                ));
            }
            if args.config.is_none() && args.name.is_none() && args.description.is_none() {
                return Err(CliError::usage(
                    "Specify --config <file>, --name, or --description to update",
                ));
            }
            SupplyChainPlan::ScsgUpdate {
                uuid: uuid("supply chain group uuid", &args.uuid)?,
                config: args.config.clone(),
                name: filter("--name", args.name.as_ref())?,
                description: args.description.clone(),
                format,
            }
        }
        MsSupplyChainGroupsCommand::Delete(args) => {
            let id = uuid("supply chain group uuid", &args.uuid)?;
            gate_on_terminals(args.force, &format!("delete supply chain group {id}"))?;
            SupplyChainPlan::ScsgDelete {
                uuid: id,
                force: args.force,
            }
        }
        MsSupplyChainGroupsCommand::RuleInstances(sub) => match &sub.command {
            None => {
                return Ok(Err(&[
                    "model-security",
                    "supply-chain-groups",
                    "rule-instances",
                ]));
            }
            Some(MsScsgRuleInstancesCommand::List(args)) => {
                SupplyChainPlan::ScsgRuleInstancesList {
                    group_uuid: uuid("supply chain group uuid", &args.group_uuid)?,
                    artifact_type: filter("--artifact-type", args.artifact_type.as_ref())?,
                    security_rule_uuid: opt_uuid(
                        "security rule uuid",
                        args.security_rule_uuid.as_ref(),
                    )?,
                    state: filter("--state", args.state.as_ref())?,
                    is_custom: opt_bool("--is-custom", args.is_custom.as_deref())?,
                    params: paging(&args.paging)?,
                    format,
                }
            }
            Some(MsScsgRuleInstancesCommand::Get(args)) => SupplyChainPlan::ScsgRuleInstancesGet {
                group_uuid: uuid("supply chain group uuid", &args.group_uuid)?,
                instance_uuid: uuid("rule instance uuid", &args.instance_uuid)?,
                format,
            },
            Some(MsScsgRuleInstancesCommand::Update(args)) => {
                SupplyChainPlan::ScsgRuleInstancesUpdate {
                    group_uuid: uuid("supply chain group uuid", &args.group_uuid)?,
                    config: args.config.clone(),
                    format,
                }
            }
        },
    };
    Ok(Ok(plan))
}

/// Plan `model-security artifact-overrides ...`.
pub fn plan_artifact_overrides(
    group: &MsArtifactOverridesGroup,
    format: Option<Format>,
) -> Result<Result<SupplyChainPlan, &'static [&'static str]>, CliError> {
    let Some(command) = &group.command else {
        return Ok(Err(&["model-security", "artifact-overrides"]));
    };
    let plan = match command {
        MsArtifactOverridesCommand::List(args) => SupplyChainPlan::OverridesList {
            artifact_type: filter("--artifact-type", args.artifact_type.as_ref())?,
            artifact_name: filter("--artifact-name", args.artifact_name.as_ref())?,
            fingerprint: filter("--fingerprint", args.fingerprint.as_ref())?,
            trusted_by: filter("--trusted-by", args.trusted_by.as_ref())?,
            query: filter("--query", args.query.as_ref())?,
            sort_field: filter("--sort-field", args.sort_field.as_ref())?,
            sort_dir: filter("--sort-dir", args.sort_dir.as_ref())?,
            params: paging(&args.paging)?,
            format,
        },
        MsArtifactOverridesCommand::Get(args) => SupplyChainPlan::OverridesGet {
            uuid: uuid("artifact override uuid", &args.uuid)?,
            format,
        },
        MsArtifactOverridesCommand::Create(args) => {
            let has_flags = args.artifact_name.is_some()
                || args.artifact_type.is_some()
                || args.decision.is_some()
                || args.fingerprint.is_some()
                || args.trusted_by.is_some()
                || args.original_scan_uuid.is_some()
                || args.reason.is_some();
            if args.config.is_some() && has_flags {
                return Err(CliError::usage("Pass --config or override flags, not both"));
            }
            if args.config.is_none()
                && (args.artifact_name.is_none()
                    || args.artifact_type.is_none()
                    || args.decision.is_none()
                    || args.fingerprint.is_none()
                    || args.trusted_by.is_none())
            {
                return Err(CliError::usage(
                    "Pass --config <file> or all of --artifact-name, --artifact-type, --decision, --fingerprint, and --trusted-by",
                ));
            }
            SupplyChainPlan::OverridesCreate {
                config: args.config.clone(),
                artifact_name: filter("--artifact-name", args.artifact_name.as_ref())?,
                artifact_type: filter("--artifact-type", args.artifact_type.as_ref())?,
                decision: filter("--decision", args.decision.as_ref())?,
                fingerprint: filter("--fingerprint", args.fingerprint.as_ref())?,
                trusted_by: filter("--trusted-by", args.trusted_by.as_ref())?,
                original_scan_uuid: opt_uuid(
                    "original scan uuid",
                    args.original_scan_uuid.as_ref(),
                )?,
                reason: args.reason.clone(),
                format,
            }
        }
        MsArtifactOverridesCommand::Delete(args) => {
            let id = uuid("artifact override uuid", &args.uuid)?;
            gate_on_terminals(args.force, &format!("delete artifact override {id}"))?;
            SupplyChainPlan::OverridesDelete {
                uuid: id,
                force: args.force,
            }
        }
    };
    Ok(Ok(plan))
}

fn page_from(answer: &OValue, key: &str) -> Page<OValue> {
    let rows = answer
        .get(key)
        .and_then(OValue::as_array)
        .unwrap_or_default()
        .to_vec();
    let total = answer
        .get("pagination")
        .and_then(|pagination| crate::json::number(pagination, "total_items"));
    let mut page = Page::new(rows, walk::total_of(total));
    page.capped = matches!(answer.get("count_capped"), Some(OValue::Bool(true)));
    page
}

fn row_key(row: &OValue) -> Option<String> {
    row.get("uuid")
        .and_then(OValue::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

async fn run_list<F, Fut>(
    invocation: &mut Invocation,
    params: &ListParams,
    explicit: Option<Format>,
    label: &str,
    mut fetch_page: F,
) -> Result<(), CliError>
where
    F: FnMut(ModelSecurityClient, Option<u64>, Option<u32>, scm::RequestOptions) -> Fut,
    Fut: std::future::Future<Output = Result<Page<OValue>, scm::Error>>,
{
    let options = if params.all {
        super::walk_options()?
    } else {
        scm::RequestOptions::with_timeout(SINGLE_REQUEST_BUDGET)
            .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Failed to build request options"))?
    }
    .without_response_defaults();
    let connected: Connected = invocation
        .connect_model_security(params.all.then_some(&options))
        .await?;
    let format = connected.format(explicit, true);
    let ms = connected.client;

    let mut rows = if params.all {
        let walked = walk::walk(
            WALK_PAGE_SIZE,
            params.max,
            |skip, limit| fetch_page(ms.clone(), Some(skip), Some(limit), options.clone()),
            |row| crate::json::to_compact(row).map_or(0, |text| text.len()),
            row_key,
        )
        .await
        .map_err(|error| invocation.management_error(&error, WALK_BUDGET))?;
        if walked.stopped_at_max {
            invocation.output.status(&crate::pagination::showing_first(
                walked.rows.len(),
                params.max,
            ));
        }
        walked.rows
    } else {
        let skip = params.offset;
        let limit = Some(params.limit.unwrap_or(DEFAULT_PAGE_SIZE));
        let page = fetch_page(ms, skip, limit, options)
            .await
            .map_err(|error| invocation.management_error(&error, SINGLE_REQUEST_BUDGET))?;
        if let Some(total) = page.total
            && total > page.rows.len() as u64
        {
            invocation.output.status(&format!(
                "Showing {} of {total} {label} (use --all to fetch every page).",
                page.rows.len()
            ));
        }
        page.rows
    };

    for row in &mut rows {
        withhold::apply(row, &withhold::PLAIN, &invocation.secrets);
    }
    views::render_list(&mut invocation.output, &rows, &rows, format, label)
}

fn scrub_secrets_in_value(value: &mut OValue, secrets: &crate::error::SecretSet) {
    match value {
        OValue::String(text) => {
            if secrets.taints(text) {
                *text = crate::error::WITHHELD.to_owned();
            }
        }
        OValue::Array(items) => {
            for item in items {
                scrub_secrets_in_value(item, secrets);
            }
        }
        OValue::Object(entries) => {
            for (_, v) in entries {
                scrub_secrets_in_value(v, secrets);
            }
        }
        _ => {}
    }
}

fn render_withheld_detail(
    invocation: &mut Invocation,
    mut doc: OValue,
    format: Format,
) -> Result<(), CliError> {
    withhold::apply(&mut doc, &withhold::PLAIN, &invocation.secrets);
    views::render_detail(&mut invocation.output, &doc, format)
}

/// Dispatch a planned Model Security supply chain command.
pub async fn dispatch(invocation: &mut Invocation, plan: SupplyChainPlan) -> Result<(), CliError> {
    match plan {
        SupplyChainPlan::ArtifactScansList {
            parent_uuid,
            statuses,
            artifact_types,
            fingerprint,
            search_query,
            start_time,
            end_time,
            sort_field,
            sort_order,
            params,
            format,
        } => {
            run_list(
                invocation,
                &params,
                format,
                "artifact scans",
                |ms, skip, limit, opts| {
                    let mut query = ArtifactScanListOptions::default();
                    query.skip = skip;
                    query.limit = limit;
                    query.parent_uuid = parent_uuid.clone();
                    query.statuses = (!statuses.is_empty()).then(|| statuses.clone());
                    query.artifact_types =
                        (!artifact_types.is_empty()).then(|| artifact_types.clone());
                    query.fingerprint = fingerprint.clone();
                    query.search_query = search_query.clone();
                    query.start_time = start_time.clone();
                    query.end_time = end_time.clone();
                    query.sort_field = sort_field.clone();
                    query.sort_order = sort_order.clone();
                    async move {
                        let answer =
                            page_value(&ms.artifact_scans().list(&query, Some(&opts)).await?)?;
                        Ok(page_from(&answer, "scans"))
                    }
                },
            )
            .await
        }
        SupplyChainPlan::ArtifactScansGet { uuid, format } => {
            let connected = invocation.connect_model_security(None).await?;
            let format = connected.format(format, true);
            let opts = mw::options().map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Failed to build request options")
            })?;
            let answer = read(
                invocation,
                connected.client.artifact_scans().get(&uuid, Some(&opts)),
            )
            .await?;
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::ArtifactScansCreate { config, format } => {
            let (raw, _) = mw::config(&config)?;
            let body = super::write_common::body(
                Value::Object(raw),
                "POST",
                "/v1/artifact-scans",
                ArtifactScanCreateRequest::parse,
            )?;
            let (ms, format) = mw::connect(invocation, format).await?;
            let answer = mw::send(
                invocation,
                Change::Words("artifact scan", "created"),
                Some(&format!(
                    "Check '{}' before retrying.",
                    invocation.supply_chain_command(Noun::Scans, &["list"])
                )),
                || async {
                    let opts = mw::options()?;
                    ms.artifact_scans().create(&body, Some(&opts)).await
                },
            )
            .await?;
            invocation.committed = true;
            let doc = value(&answer)?;
            let id = doc.get("uuid").and_then(OValue::as_str).unwrap_or_default();
            invocation
                .output
                .success(&format!("Artifact scan created: {id}"));
            render_withheld_detail(invocation, doc, format)
        }
        SupplyChainPlan::ArtifactScansLookup {
            config,
            fingerprint,
            scsg_uuid,
            channel,
            format,
        } => {
            let raw = match config {
                Some(path) => mw::config(&path)?.0,
                None => {
                    let mut map = Map::new();
                    if let Some(fp) = fingerprint {
                        map.insert("fingerprint".into(), Value::String(fp));
                    }
                    if let Some(scsg) = scsg_uuid {
                        map.insert("scsg_uuid".into(), Value::String(scsg));
                    }
                    if let Some(ch) = channel {
                        map.insert("channel".into(), Value::String(ch));
                    }
                    map
                }
            };
            let body = super::write_common::body(
                Value::Object(raw),
                "POST",
                "/v1/artifact-scans/lookup",
                ArtifactScanLookupRequest::parse,
            )?;
            let (ms, format) = mw::connect(invocation, format).await?;
            let answer = mw::send(
                invocation,
                Change::Words("artifact scan lookup", "completed"),
                None,
                || async {
                    let opts = mw::options()?;
                    ms.artifact_scans().lookup(&body, Some(&opts)).await
                },
            )
            .await?;
            invocation.committed = true;
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::ArtifactScansUploadUrl { format } => {
            let (ms, format) = mw::connect(invocation, format).await?;
            let answer = mw::send(
                invocation,
                Change::Words("artifact scan upload URL", "created"),
                None,
                || async {
                    let opts = mw::options()?;
                    ms.artifact_scans().create_upload_url(Some(&opts)).await
                },
            )
            .await?;
            invocation.committed = true;
            // Signed upload URL is intentional caller data (not followed by the CLI); scrub registered secrets only.
            let mut doc = value(&answer)?;
            scrub_secrets_in_value(&mut doc, &invocation.secrets);
            views::render_detail(&mut invocation.output, &doc, format)
        }
        SupplyChainPlan::ArtifactScansEvaluations {
            scan_uuid,
            result,
            rule_instance_uuid,
            sort_field,
            sort_order,
            params,
            format,
        } => {
            run_list(
                invocation,
                &params,
                format,
                "artifact scan evaluations",
                |ms, skip, limit, opts| {
                    let scan_uuid = scan_uuid.clone();
                    let mut query = ArtifactScanEvaluationListOptions::default();
                    query.skip = skip;
                    query.limit = limit;
                    query.result = result.clone();
                    query.rule_instance_uuid = rule_instance_uuid.clone();
                    query.sort_field = sort_field.clone();
                    query.sort_order = sort_order.clone();
                    async move {
                        let answer = page_value(
                            &ms.artifact_scans()
                                .list_evaluations(&scan_uuid, &query, Some(&opts))
                                .await?,
                        )?;
                        Ok(page_from(&answer, "evaluations"))
                    }
                },
            )
            .await
        }
        SupplyChainPlan::ArtifactScansViolations {
            scan_uuid,
            params,
            format,
        } => {
            run_list(
                invocation,
                &params,
                format,
                "artifact scan violations",
                |ms, skip, limit, opts| {
                    let scan_uuid = scan_uuid.clone();
                    let mut query = ArtifactScanViolationListOptions::default();
                    query.skip = skip;
                    query.limit = limit;
                    async move {
                        let answer = page_value(
                            &ms.artifact_scans()
                                .list_violations(&scan_uuid, &query, Some(&opts))
                                .await?,
                        )?;
                        Ok(page_from(&answer, "violations"))
                    }
                },
            )
            .await
        }
        SupplyChainPlan::ArtifactsList {
            artifact_type,
            search_query,
            fingerprint,
            outcomes,
            source_types,
            channels,
            sort_field,
            sort_order,
            start_time,
            end_time,
            params,
            format,
        } => {
            run_list(
                invocation,
                &params,
                format,
                "artifacts",
                |ms, skip, limit, opts| {
                    let mut query = ArtifactListOptions::new(artifact_type.clone());
                    query.skip = skip;
                    query.limit = limit;
                    query.search_query = search_query.clone();
                    query.fingerprint = fingerprint.clone();
                    query.latest_version_outcomes =
                        (!outcomes.is_empty()).then(|| outcomes.clone());
                    query.latest_version_source_types =
                        (!source_types.is_empty()).then(|| source_types.clone());
                    query.latest_version_channels =
                        (!channels.is_empty()).then(|| channels.clone());
                    query.sort_field = sort_field.clone();
                    query.sort_order = sort_order.clone();
                    query.start_time = start_time.clone();
                    query.end_time = end_time.clone();
                    async move {
                        let answer = page_value(&ms.artifacts().list(&query, Some(&opts)).await?)?;
                        Ok(page_from(&answer, "artifacts"))
                    }
                },
            )
            .await
        }
        SupplyChainPlan::ArtifactsGet { uuid, format } => {
            let connected = invocation.connect_model_security(None).await?;
            let format = connected.format(format, true);
            let opts = mw::options().map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Failed to build request options")
            })?;
            let answer = read(
                invocation,
                connected.client.artifacts().get(&uuid, Some(&opts)),
            )
            .await?;
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::ScsgList {
            search_query,
            source_types,
            sort_field,
            sort_dir,
            params,
            format,
        } => {
            run_list(
                invocation,
                &params,
                format,
                "supply chain security groups",
                |ms, skip, limit, opts| {
                    let mut query = SupplyChainGroupListOptions::default();
                    query.skip = skip;
                    query.limit = limit;
                    query.search_query = search_query.clone();
                    query.source_types = (!source_types.is_empty()).then(|| source_types.clone());
                    query.sort_field = sort_field.clone();
                    query.sort_dir = sort_dir.clone();
                    async move {
                        let answer = page_value(
                            &ms.supply_chain_security_groups()
                                .list(&query, Some(&opts))
                                .await?,
                        )?;
                        Ok(page_from(&answer, "supply_chain_security_groups"))
                    }
                },
            )
            .await
        }
        SupplyChainPlan::ScsgGet { uuid, format } => {
            let connected = invocation.connect_model_security(None).await?;
            let format = connected.format(format, true);
            let opts = mw::options().map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Failed to build request options")
            })?;
            let answer = read(
                invocation,
                connected
                    .client
                    .supply_chain_security_groups()
                    .get(&uuid, Some(&opts)),
            )
            .await?;
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::ScsgCreate {
            config,
            name,
            description,
            format,
        } => {
            let raw = match config {
                Some(path) => mw::config(&path)?.0,
                None => {
                    let mut map = Map::new();
                    if let Some(name) = name {
                        map.insert("name".into(), Value::String(name));
                    }
                    if let Some(description) = description {
                        map.insert("description".into(), Value::String(description));
                    }
                    map
                }
            };
            let body = super::write_common::body(
                Value::Object(raw),
                "POST",
                "/v1/supply-chain-security-groups",
                SupplyChainSecurityGroupCreateRequest::parse,
            )?;
            let (ms, format) = mw::connect(invocation, format).await?;
            let answer = mw::send(
                invocation,
                Change::Words("supply chain security group", "created"),
                Some(&format!(
                    "Check '{}' before retrying.",
                    invocation.supply_chain_command(Noun::Groups, &["list"])
                )),
                || async {
                    let opts = mw::options()?;
                    ms.supply_chain_security_groups()
                        .create(&body, Some(&opts))
                        .await
                },
            )
            .await?;
            invocation.committed = true;
            let doc = value(&answer)?;
            let id = doc.get("uuid").and_then(OValue::as_str).unwrap_or_default();
            invocation
                .output
                .success(&format!("Supply chain security group created: {id}"));
            render_withheld_detail(invocation, doc, format)
        }
        SupplyChainPlan::ScsgUpdate {
            uuid,
            config,
            name,
            description,
            format,
        } => {
            let raw = match config {
                Some(path) => mw::config(&path)?.0,
                None => {
                    let mut map = Map::new();
                    if let Some(name) = name {
                        map.insert("name".into(), Value::String(name));
                    }
                    if let Some(description) = description {
                        map.insert("description".into(), Value::String(description));
                    }
                    map
                }
            };
            let body = super::write_common::body(
                Value::Object(raw),
                "PATCH",
                &format!("/v1/supply-chain-security-groups/{uuid}"),
                SupplyChainSecurityGroupPatchRequest::parse,
            )?;
            let (ms, format) = mw::connect(invocation, format).await?;
            let answer = mw::send(
                invocation,
                Change::Words("supply chain security group", "updated"),
                Some(&format!(
                    "Check '{}'.",
                    invocation.supply_chain_command(Noun::Groups, &["get", &uuid])
                )),
                || async {
                    let opts = mw::options()?;
                    ms.supply_chain_security_groups()
                        .update(&uuid, &body, Some(&opts))
                        .await
                },
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("Supply chain security group updated: {uuid}"));
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::ScsgDelete { uuid, force } => {
            if !force
                && !mw::confirm(
                    invocation,
                    &format!("Delete supply chain security group {uuid}?"),
                )?
            {
                return Ok(());
            }
            let (ms, _) = mw::connect(invocation, None).await?;
            mw::send(
                invocation,
                Change::Words("supply chain security group", "deleted"),
                Some(&format!(
                    "Check '{}'.",
                    invocation.supply_chain_command(Noun::Groups, &["get", &uuid])
                )),
                || async {
                    let opts = mw::options()?;
                    ms.supply_chain_security_groups()
                        .delete(&uuid, Some(&opts))
                        .await
                },
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("Supply chain security group deleted: {uuid}"));
            Ok(())
        }
        SupplyChainPlan::ScsgRuleInstancesList {
            group_uuid,
            artifact_type,
            security_rule_uuid,
            state,
            is_custom,
            params,
            format,
        } => {
            run_list(
                invocation,
                &params,
                format,
                "supply chain rule instances",
                |ms, skip, limit, opts| {
                    let group_uuid = group_uuid.clone();
                    let mut query = SupplyChainRuleInstanceListOptions::default();
                    query.skip = skip;
                    query.limit = limit;
                    query.artifact_type = artifact_type.clone();
                    query.security_rule_uuid = security_rule_uuid.clone();
                    query.state = state.clone();
                    query.is_custom = is_custom;
                    async move {
                        let answer = page_value(
                            &ms.supply_chain_security_groups()
                                .list_rule_instances(&group_uuid, &query, Some(&opts))
                                .await?,
                        )?;
                        Ok(page_from(&answer, "rule_instances"))
                    }
                },
            )
            .await
        }
        SupplyChainPlan::ScsgRuleInstancesGet {
            group_uuid,
            instance_uuid,
            format,
        } => {
            let connected = invocation.connect_model_security(None).await?;
            let format = connected.format(format, true);
            let opts = mw::options().map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Failed to build request options")
            })?;
            let answer = read(
                invocation,
                connected
                    .client
                    .supply_chain_security_groups()
                    .get_rule_instance(&group_uuid, &instance_uuid, Some(&opts)),
            )
            .await?;
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::ScsgRuleInstancesUpdate {
            group_uuid,
            config,
            format,
        } => {
            let (raw, _) = mw::config(&config)?;
            let body = super::write_common::body(
                Value::Object(raw),
                "PATCH",
                &format!("/v1/supply-chain-security-groups/{group_uuid}/rule-instances"),
                ScsgRuleInstancesBulkPatchRequest::parse,
            )?;
            let (ms, format) = mw::connect(invocation, format).await?;
            let answer = mw::send(
                invocation,
                Change::Words("supply chain rule instances", "updated"),
                Some(&format!(
                    "Check '{}'.",
                    invocation.supply_chain_command(
                        Noun::Groups,
                        &["rule-instances", "list", &group_uuid]
                    )
                )),
                || async {
                    let opts = mw::options()?;
                    ms.supply_chain_security_groups()
                        .update_rule_instances(&group_uuid, &body, Some(&opts))
                        .await
                },
            )
            .await?;
            invocation.committed = true;
            invocation.output.success(&format!(
                "Supply chain rule instances updated for group: {group_uuid}"
            ));
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::OverridesList {
            artifact_type,
            artifact_name,
            fingerprint,
            trusted_by,
            query: q,
            sort_field,
            sort_dir,
            params,
            format,
        } => {
            run_list(
                invocation,
                &params,
                format,
                "artifact overrides",
                |ms, skip, limit, opts| {
                    let mut query = ArtifactOverrideListOptions::default();
                    query.skip = skip;
                    query.limit = limit;
                    query.artifact_type = artifact_type.clone();
                    query.artifact_name = artifact_name.clone();
                    query.fingerprint = fingerprint.clone();
                    query.trusted_by = trusted_by.clone();
                    query.q = q.clone();
                    query.sort_field = sort_field.clone();
                    query.sort_dir = sort_dir.clone();
                    async move {
                        let answer =
                            page_value(&ms.artifact_overrides().list(&query, Some(&opts)).await?)?;
                        Ok(page_from(&answer, "artifact_overrides"))
                    }
                },
            )
            .await
        }
        SupplyChainPlan::OverridesGet { uuid, format } => {
            let connected = invocation.connect_model_security(None).await?;
            let format = connected.format(format, true);
            let opts = mw::options().map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Failed to build request options")
            })?;
            let answer = read(
                invocation,
                connected
                    .client
                    .artifact_overrides()
                    .get(&uuid, Some(&opts)),
            )
            .await?;
            render_withheld_detail(invocation, value(&answer)?, format)
        }
        SupplyChainPlan::OverridesCreate {
            config,
            artifact_name,
            artifact_type,
            decision,
            fingerprint,
            trusted_by,
            original_scan_uuid,
            reason,
            format,
        } => {
            let raw = match config {
                Some(path) => mw::config(&path)?.0,
                None => {
                    let mut map = Map::new();
                    if let Some(v) = artifact_name {
                        map.insert("artifact_name".into(), Value::String(v));
                    }
                    if let Some(v) = artifact_type {
                        map.insert("artifact_type".into(), Value::String(v));
                    }
                    if let Some(v) = decision {
                        map.insert("decision".into(), Value::String(v));
                    }
                    if let Some(v) = fingerprint {
                        map.insert("fingerprint".into(), Value::String(v));
                    }
                    if let Some(v) = trusted_by {
                        map.insert("trusted_by".into(), Value::String(v));
                    }
                    if let Some(v) = original_scan_uuid {
                        map.insert("original_scan_uuid".into(), Value::String(v));
                    }
                    if let Some(v) = reason {
                        map.insert("reason".into(), Value::String(v));
                    }
                    map
                }
            };
            let body = super::write_common::body(
                Value::Object(raw),
                "POST",
                "/v1/artifact-overrides",
                ArtifactOverrideCreateRequest::parse,
            )?;
            let (ms, format) = mw::connect(invocation, format).await?;
            let answer = mw::send(
                invocation,
                Change::Words("artifact override", "created"),
                Some(&format!(
                    "Check '{}' before retrying.",
                    invocation.supply_chain_command(Noun::Overrides, &["list"])
                )),
                || async {
                    let opts = mw::options()?;
                    ms.artifact_overrides().create(&body, Some(&opts)).await
                },
            )
            .await?;
            invocation.committed = true;
            let doc = value(&answer)?;
            let id = doc.get("uuid").and_then(OValue::as_str).unwrap_or_default();
            invocation
                .output
                .success(&format!("Artifact override created: {id}"));
            render_withheld_detail(invocation, doc, format)
        }
        SupplyChainPlan::OverridesDelete { uuid, force } => {
            if !force && !mw::confirm(invocation, &format!("Delete artifact override {uuid}?"))? {
                return Ok(());
            }
            let (ms, _) = mw::connect(invocation, None).await?;
            mw::send(
                invocation,
                Change::Words("artifact override", "deleted"),
                Some(&format!(
                    "Check '{}'.",
                    invocation.supply_chain_command(Noun::Overrides, &["get", &uuid])
                )),
                || async {
                    let opts = mw::options()?;
                    ms.artifact_overrides().delete(&uuid, Some(&opts)).await
                },
            )
            .await?;
            invocation.committed = true;
            invocation
                .output
                .success(&format!("Artifact override deleted: {uuid}"));
            Ok(())
        }
    }
}
