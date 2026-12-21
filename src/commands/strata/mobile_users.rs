//! Planning and execution for the Prisma Access Mobile Users services on the SASE host
//! (scm-sdk 0.10.0, `docs/STRATA_CLI_DESIGN.md` §6):
//!
//! - `airs strata mobile-agent locations`: `GET`/`PUT
//!   /sse/config/v1/mobile-agent/locations?folder=Mobile Users`, the selected locations by
//!   region (`{"region": [{"name": ..., "locations": [...]}]}`).
//! - `airs strata mobile-agent enablement`: `GET`/`POST /sse/config/v1/mobile-agent/enable`.
//!   There is no disable route, so `enable` reads the status first, sends no `POST` when
//!   Mobile Users is already enabled, and asks for confirmation unless `--force`.
//!
//! Both reuse the Strata client's admitted SASE endpoint (`StrataClients::build`), the
//! same host `deployment remote-networks` uses. Every write is non-replayable.

use super::mobile_agent::MobileAgentPlan;
use crate::cli::{
    MobileUsersEnablementCommand, MobileUsersEnablementGroup, MobileUsersLocationsCommand,
    MobileUsersLocationsGroup, MobileUsersLocationsUpdateArgs,
};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::strata::StrataPlan;
use crate::commands::strata::helpers::{
    apply_named_item_edits, validate_named_item_edit_flags, validate_overrides,
};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::{self, Format, Output};
use crate::strata::input::{apply_overrides, parse_kv_object, parse_list, read_object_file};
use crate::strata::render::{Column, render_json_item, render_list, scrub_strings};
use crate::strata::{connect, map_error, read_options};
use scm::prisma_access::mobile_agent::MOBILE_USERS_FOLDER;
use scm::prisma_access::mobile_agent::models::mobile_users_locations::MobileUsersLocationsModel;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub(super) const LOCATIONS_RESOURCE: &str = "mobile-users-locations";
pub(super) const LOCATIONS_TITLE: &str = "Strata Mobile Agent — Mobile Users Locations";
const ENABLEMENT_TITLE: &str = "Strata Mobile Agent — Mobile Users Enablement";
const ENABLE_PROMPT: &str =
    "Enable GlobalProtect Mobile Users on this tenant? This cannot be undone.";
pub(super) const CLEAR_PROMPT: &str =
    "Deselect every GlobalProtect Mobile Users location on this tenant?";
pub(super) const CLEAR_ACTION: &str = "deselect every GlobalProtect Mobile Users location";

const REGION_COLUMNS: &[Column] = &[
    Column::new("REGION", "name"),
    Column::new("LOCATIONS", "locations"),
];

/// Validated Mobile Users plan.
pub enum MobileUsersPlan {
    LocationsGet {
        explicit_output: Option<Format>,
    },
    LocationsUpdate {
        args: Box<MobileUsersLocationsUpdateArgs>,
        /// The `region` of `--file`, read and checked before the tenant.
        file_region: Option<Value>,
        /// The `--file` keys other than `region`, left out (sorted).
        ignored: Vec<String>,
        format: Format,
    },
    EnablementGet {
        explicit_output: Option<Format>,
    },
    Enable {
        force: bool,
        dry_run: bool,
        format: Format,
    },
    /// `locations backup` / `locations load` ([`super::mobile_users_bulk`]).
    LocationsBulk(super::mobile_users_bulk::LocationsBulkPlan),
}

fn wrap(plan: MobileUsersPlan) -> StrataPlan {
    StrataPlan::MobileAgent(Box::new(MobileAgentPlan::MobileUsers(plan)))
}

// ---------------------------------------------------------------------------
// Planning (exit 2 before the tenant)
// ---------------------------------------------------------------------------

/// Validate `strata mobile-agent locations` locally.
pub fn plan_locations(
    group: &MobileUsersLocationsGroup,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    match &group.command {
        None => Ok(StrataPlan::GroupHelp(&[
            "strata",
            "mobile-agent",
            "locations",
        ])),
        Some(MobileUsersLocationsCommand::Get) => {
            Ok(wrap(MobileUsersPlan::LocationsGet { explicit_output }))
        }
        Some(MobileUsersLocationsCommand::Update(args)) => {
            validate_locations_update(args)?;
            if args.clear_regions {
                write_common::gate_on_terminals(args.force || args.dry_run, CLEAR_ACTION)?;
            }
            let (file_region, ignored) = match args.overrides.file.as_deref() {
                Some(path) => split_locations_file(read_object_file(path)?)?,
                None => (None, Vec::new()),
            };
            Ok(wrap(MobileUsersPlan::LocationsUpdate {
                args: args.clone(),
                file_region,
                ignored,
                format: explicit_output.unwrap_or(Format::Pretty),
            }))
        }
        Some(MobileUsersLocationsCommand::Backup(args)) => {
            super::mobile_users_bulk::plan_backup(args)
        }
        Some(MobileUsersLocationsCommand::Load(args)) => {
            super::mobile_users_bulk::plan_load(args, explicit_output)
        }
    }
}

/// Validate `strata mobile-agent enablement` locally (the `enable` confirmation gate too).
pub fn plan_enablement(
    group: &MobileUsersEnablementGroup,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    match &group.command {
        None => Ok(StrataPlan::GroupHelp(&[
            "strata",
            "mobile-agent",
            "enablement",
        ])),
        Some(MobileUsersEnablementCommand::Get) => {
            Ok(wrap(MobileUsersPlan::EnablementGet { explicit_output }))
        }
        Some(MobileUsersEnablementCommand::Enable(args)) => {
            write_common::gate_on_terminals(
                args.force || args.dry_run,
                "enable GlobalProtect Mobile Users",
            )?;
            Ok(wrap(MobileUsersPlan::Enable {
                force: args.force,
                dry_run: args.dry_run,
                format: explicit_output.unwrap_or(Format::Pretty),
            }))
        }
    }
}

/// A region or location name: non-blank and free of control characters.
fn validate_name(flag: &str, what: &str, text: &str) -> Result<(), CliError> {
    if text.trim().is_empty() || text.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {flag}: the {what} must be non-empty without control characters"
        )));
    }
    Ok(())
}

/// Parse a `--region` / `--add-region` spec: a non-empty `name` and, when given, a list
/// of location names.
fn parse_region_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let region = parse_kv_object(spec, flag)?;
    check_region(&region, flag)?;
    Ok(region)
}

fn check_region(region: &Map<String, Value>, flag: &str) -> Result<(), CliError> {
    match region.get("name") {
        Some(Value::String(name)) => validate_name(flag, "region name", name)?,
        _ => {
            return Err(CliError::usage(format!(
                "Invalid {flag}: every region must specify a non-empty name=..."
            )));
        }
    }
    match region.get("locations") {
        None => {}
        Some(Value::Array(items)) => {
            for item in items {
                match item {
                    Value::String(location) => validate_name(flag, "location", location)?,
                    _ => {
                        return Err(CliError::usage(format!(
                            "Invalid {flag}: locations must be a list of location names"
                        )));
                    }
                }
            }
        }
        Some(_) => {
            return Err(CliError::usage(format!(
                "Invalid {flag}: locations must be a list of location names"
            )));
        }
    }
    Ok(())
}

/// Parse `<region>:<location>`.
fn parse_location_ref(raw: &str, flag: &str) -> Result<(String, String), CliError> {
    let Some((region, location)) = raw.split_once(':') else {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{}': expected <region>:<location>",
            crate::output::terminal_safe(raw)
        )));
    };
    validate_name(flag, "region", region)?;
    validate_name(flag, "location", location)?;
    Ok((region.trim().to_owned(), location.trim().to_owned()))
}

fn validate_locations_update(args: &MobileUsersLocationsUpdateArgs) -> Result<(), CliError> {
    if args.clear_regions {
        let others = [
            ("--region", !args.region.is_empty()),
            ("--add-region", !args.add_region.is_empty()),
            ("--remove-region", !args.remove_region.is_empty()),
            ("--add-location", !args.add_location.is_empty()),
            ("--remove-location", !args.remove_location.is_empty()),
            ("--file", args.overrides.file.is_some()),
            ("--set", !args.overrides.sets.is_empty()),
            ("--set-string", !args.overrides.set_strings.is_empty()),
            ("--clear", !args.overrides.clears.is_empty()),
        ];
        let given: Vec<&str> = others
            .iter()
            .filter(|(_, present)| *present)
            .map(|(flag, _)| *flag)
            .collect();
        if !given.is_empty() {
            return Err(CliError::usage(format!(
                "--clear-regions cannot be combined with {}",
                given.join(", ")
            )));
        }
    }
    validate_overrides(&args.overrides)?;
    for raw in args
        .overrides
        .sets
        .iter()
        .chain(&args.overrides.set_strings)
        .map(|entry| {
            entry
                .split_once('=')
                .map_or(entry.as_str(), |(path, _)| path)
        })
        .chain(args.overrides.clears.iter().map(String::as_str))
    {
        let top = raw.split('.').next().unwrap_or(raw).trim();
        if top != "region" {
            return Err(CliError::usage(format!(
                "Invalid override path '{top}': only `region` can be changed"
            )));
        }
    }
    validate_named_item_edit_flags(
        &args.region,
        &args.add_region,
        &args.remove_region,
        false,
        "region",
    )?;
    for spec in &args.region {
        parse_region_spec(spec, "--region")?;
    }
    for spec in &args.add_region {
        parse_region_spec(spec, "--add-region")?;
    }
    for name in parse_list(&args.remove_region) {
        validate_name("--remove-region", "region name", &name)?;
    }
    for raw in &args.add_location {
        parse_location_ref(raw, "--add-location")?;
    }
    for raw in &args.remove_location {
        parse_location_ref(raw, "--remove-location")?;
    }
    if !args.region.is_empty()
        && (!args.add_location.is_empty() || !args.remove_location.is_empty())
    {
        return Err(CliError::usage(
            "--region (replace) cannot be combined with --add-location or --remove-location",
        ));
    }
    let requested = args.clear_regions
        || !args.region.is_empty()
        || !args.add_region.is_empty()
        || !args.remove_region.is_empty()
        || !args.add_location.is_empty()
        || !args.remove_location.is_empty()
        || args.overrides.file.is_some()
        || !args.overrides.sets.is_empty()
        || !args.overrides.set_strings.is_empty()
        || !args.overrides.clears.is_empty();
    if !requested {
        return Err(CliError::usage(
            "Nothing to update: pass --region, --add-region, --remove-region, --add-location, --remove-location, --clear-regions, --file, --set, --set-string or --clear",
        ));
    }
    Ok(())
}

/// Keep the `region` of a `--file` document (checked like `--region`); name the other keys.
pub(super) fn split_locations_file(
    document: Map<String, Value>,
) -> Result<(Option<Value>, Vec<String>), CliError> {
    let mut region = None;
    let mut ignored = BTreeSet::new();
    for (key, value) in document {
        if key == "region" {
            let Value::Array(items) = &value else {
                return Err(CliError::usage("Invalid --file: region must be a list"));
            };
            for item in items {
                let Value::Object(map) = item else {
                    return Err(CliError::usage(
                        "Invalid --file: every region must be an object",
                    ));
                };
                check_region(map, "--file")?;
            }
            region = Some(value);
        } else {
            ignored.insert(key);
        }
    }
    Ok((region, ignored.into_iter().collect()))
}

// ---------------------------------------------------------------------------
// Location edits
// ---------------------------------------------------------------------------

fn region_items(body: &mut Map<String, Value>) -> &mut Vec<Value> {
    let slot = body
        .entry("region".to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !slot.is_array() {
        *slot = Value::Array(Vec::new());
    }
    match slot {
        Value::Array(items) => items,
        _ => unreachable!("set to an array above"),
    }
}

/// `--clear region` (no `region` key) and `--set region=null` mean "no regions": send `[]`.
pub(super) fn normalize_region(body: &mut Map<String, Value>) {
    if matches!(body.get("region"), None | Some(Value::Null)) {
        body.insert("region".to_owned(), Value::Array(Vec::new()));
    }
}

/// The `region` list of one live locations entry, by the [`normalize_region`] rule: a
/// missing or `null` region means no regions (`[]`), so it compares equal to a body that
/// clears them.
pub(super) fn live_region(entry: &Value) -> Value {
    let mut body = Map::new();
    if let Some(region) = entry.get("region") {
        body.insert("region".to_owned(), region.clone());
    }
    normalize_region(&mut body);
    body.remove("region").unwrap_or(Value::Array(Vec::new()))
}

/// True when the planned body selects no location at all (every region gone, or every
/// remaining region without locations): the write that needs the confirmation.
pub(super) fn leaves_no_location(body: &Map<String, Value>) -> bool {
    match body.get("region") {
        Some(Value::Array(regions)) => regions.iter().all(|region| {
            region
                .get("locations")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty)
        }),
        _ => false,
    }
}

fn region_name(region: &Value) -> Option<&str> {
    region.get("name").and_then(Value::as_str)
}

/// Add and remove single locations. A region an addition names is created when missing;
/// a region a removal leaves without locations is dropped.
fn apply_location_edits(
    body: &mut Map<String, Value>,
    add: &[String],
    remove: &[String],
) -> Result<(), CliError> {
    if add.is_empty() && remove.is_empty() {
        return Ok(());
    }
    let items = region_items(body);
    for raw in add {
        let (region, location) = parse_location_ref(raw, "--add-location")?;
        let index = match items.iter().position(|r| region_name(r) == Some(&region)) {
            Some(index) => index,
            None => {
                items.push(json!({"name": region, "locations": []}));
                items.len() - 1
            }
        };
        let Some(entry) = items[index].as_object_mut() else {
            continue;
        };
        let locations = entry
            .entry("locations".to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(list) = locations
            && !list.iter().any(|v| v.as_str() == Some(location.as_str()))
        {
            list.push(Value::String(location));
        }
    }
    let mut emptied = BTreeSet::new();
    for raw in remove {
        let (region, location) = parse_location_ref(raw, "--remove-location")?;
        for entry in items.iter_mut() {
            if region_name(entry) != Some(region.as_str()) {
                continue;
            }
            if let Some(Value::Array(list)) = entry.get_mut("locations") {
                let before = list.len();
                list.retain(|v| v.as_str() != Some(location.as_str()));
                if list.is_empty() && before > 0 {
                    emptied.insert(region.clone());
                }
            }
        }
    }
    items.retain(|entry| region_name(entry).is_none_or(|name| !emptied.contains(name)));
    Ok(())
}

/// The entries of a locations read as JSON objects, scrubbed against the `SecretSet`.
pub(super) fn entries_value(
    entries: &[MobileUsersLocationsModel],
    invocation: &Invocation,
) -> Result<Vec<Value>, CliError> {
    entries
        .iter()
        .map(|entry| {
            let mut value = serde_json::to_value(entry).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize Mobile Users locations")
            })?;
            scrub_strings(&mut value, &invocation.secrets);
            Ok(value)
        })
        .collect()
}

/// `json` prints the one locations object (an array when the service answered several);
/// `pretty` and `table` print one row per region.
fn render_locations(
    output: &mut Output,
    format: Format,
    title: &str,
    entries: &[Value],
) -> Result<(), CliError> {
    if format == Format::Json {
        return match entries {
            [single] => output.json(single),
            many => output.json(many),
        };
    }
    let rows: Vec<Value> = entries
        .iter()
        .filter_map(|entry| entry.get("region").and_then(Value::as_array))
        .flatten()
        .cloned()
        .collect();
    render_list(
        output,
        format,
        title,
        &format!("{} region(s) in folder '{MOBILE_USERS_FOLDER}'", rows.len()),
        &rows,
        REGION_COLUMNS,
    )
}

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

/// Execute a validated Mobile Users plan.
pub async fn run(invocation: &mut Invocation, plan: MobileUsersPlan) -> Result<(), CliError> {
    if let MobileUsersPlan::LocationsBulk(plan) = plan {
        return super::mobile_users_bulk::run(invocation, plan).await;
    }
    if let MobileUsersPlan::LocationsUpdate { ignored, .. } = &plan
        && !ignored.is_empty()
    {
        invocation.output.warning(&format!(
            "Ignoring fields other than region from --file: {}",
            ignored.join(", ")
        ));
    }
    let conn = connect(invocation, None).await?;
    let default_output = conn.config.default_output().map(str::to_owned);
    let pa = &conn.clients.prisma_access;
    match plan {
        MobileUsersPlan::LocationsGet { explicit_output } => {
            let format = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let client = pa
                .mobile_users_locations()
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let opts = read_options()?;
            let page = client
                .get(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let entries = entries_value(&page.data, invocation)?;
            render_locations(&mut invocation.output, format, LOCATIONS_TITLE, &entries)
        }
        MobileUsersPlan::LocationsUpdate {
            args,
            file_region,
            format,
            ..
        } => {
            let client = pa
                .mobile_users_locations()
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            let ropts = read_options()?;
            let page = client
                .get(Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let current = entries_value(&page.data, invocation)?;
            let incremental = !args.add_region.is_empty()
                || !args.remove_region.is_empty()
                || !args.add_location.is_empty()
                || !args.remove_location.is_empty()
                || !args.overrides.sets.is_empty()
                || !args.overrides.set_strings.is_empty()
                || !args.overrides.clears.is_empty();
            let before = match current.as_slice() {
                [] => Some(Value::Array(Vec::new())),
                [single] => Some(live_region(single)),
                _ => None,
            };
            let replaced = file_region.is_some() || !args.region.is_empty();
            if before.is_none() && (incremental || !replaced) {
                return Err(CliError::operational(format!(
                    "The service answered {} Mobile Users locations entries, so an incremental edit is ambiguous; replace them with --region or --file",
                    current.len()
                )));
            }
            let mut body = Map::new();
            body.insert(
                "region".to_owned(),
                before.clone().unwrap_or(Value::Array(Vec::new())),
            );
            if let Some(region) = file_region {
                body.insert("region".to_owned(), region);
            }
            apply_named_item_edits(
                &mut body,
                "region",
                &args.region,
                &args.add_region,
                &args.remove_region,
                false,
                "region",
                parse_region_spec,
            )?;
            apply_location_edits(&mut body, &args.add_location, &args.remove_location)?;
            apply_overrides(
                &mut body,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            if args.clear_regions {
                body.insert("region".to_owned(), Value::Array(Vec::new()));
            }
            normalize_region(&mut body);
            // Checked before `--dry-run` returns and before the confirmation, so neither a
            // dry run nor a prompt ever passes a payload the real run would refuse.
            let model: MobileUsersLocationsModel =
                serde_json::from_value(Value::Object(body.clone())).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid {LOCATIONS_RESOURCE} update payload: {err}"
                    ))
                })?;
            let changed: Vec<&str> = if before.as_ref() == body.get("region") {
                Vec::new()
            } else {
                vec!["region"]
            };
            if args.dry_run {
                return render_json_item(
                    &mut invocation.output,
                    format,
                    &format!("{LOCATIONS_TITLE} (dry run)"),
                    "nothing was sent",
                    &json!({
                        "dryRun": true,
                        "resource": LOCATIONS_RESOURCE,
                        "changed": changed,
                        "request": Value::Object(body),
                    }),
                );
            }
            if changed.is_empty() {
                invocation
                    .output
                    .info("Mobile Users locations already match; nothing was sent");
                return render_locations(&mut invocation.output, format, LOCATIONS_TITLE, &current);
            }
            if leaves_no_location(&body) && !args.force {
                write_common::gate_on_terminals(false, CLEAR_ACTION)?;
                if !write_common::confirm(invocation, CLEAR_PROMPT)? {
                    return Ok(());
                }
            }
            let fallback = Value::Object(body);
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            let shown = match updated {
                Some(answer) => entries_value(std::slice::from_ref(&answer), invocation)?,
                None => vec![fallback],
            };
            render_locations(
                &mut invocation.output,
                format,
                &format!("{LOCATIONS_TITLE} updated"),
                &shown,
            )
        }
        MobileUsersPlan::EnablementGet { explicit_output } => {
            let format = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let client = pa
                .mobile_users_enable()
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let opts = read_options()?;
            let status = client
                .get(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut value = serde_json::to_value(&status).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize Mobile Users status")
            })?;
            scrub_strings(&mut value, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                ENABLEMENT_TITLE,
                if status.enabled {
                    "enabled"
                } else {
                    "not enabled"
                },
                &value,
            )
        }
        MobileUsersPlan::Enable {
            force,
            dry_run,
            format,
        } => {
            let client = pa
                .mobile_users_enable()
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            let ropts = read_options()?;
            let status = client
                .get(Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            if dry_run {
                return render_json_item(
                    &mut invocation.output,
                    format,
                    &format!("{ENABLEMENT_TITLE} (dry run)"),
                    "nothing was sent",
                    &json!({
                        "dryRun": true,
                        "enabled": status.enabled,
                        "wouldEnable": !status.enabled,
                    }),
                );
            }
            if status.enabled {
                return render_json_item(
                    &mut invocation.output,
                    format,
                    ENABLEMENT_TITLE,
                    "already enabled; nothing was sent",
                    &json!({"enabled": true, "changed": false}),
                );
            }
            if !force && !write_common::confirm(invocation, ENABLE_PROMPT)? {
                return Ok(());
            }
            let wopts = read_options()?;
            let answer = client
                .enable(Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            // An empty answer: read the status back rather than assume it.
            let enabled = match answer {
                Some(status) => status.enabled,
                None => {
                    let opts = read_options()?;
                    client
                        .get(Some(&opts))
                        .await
                        .map_err(|e| {
                            map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                        })?
                        .enabled
                }
            };
            render_json_item(
                &mut invocation.output,
                format,
                &format!("{ENABLEMENT_TITLE} updated"),
                if enabled {
                    "enabled"
                } else {
                    "enable sent; not enabled yet"
                },
                &json!({"enabled": enabled, "changed": true}),
            )
        }
        MobileUsersPlan::LocationsBulk(_) => unreachable!("handled before connecting"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn location_edits_create_regions_dedupe_and_drop_emptied_regions() {
        let mut current = body(json!({
            "region": [
                {"name": "americas", "locations": ["us-east-1"]},
                {"name": "europe", "locations": ["eu-west-2"]}
            ]
        }));
        apply_location_edits(
            &mut current,
            &[
                "americas:us-east-1".to_owned(),
                "americas:us-west-2".to_owned(),
                "apac:ap-south-1".to_owned(),
            ],
            &["europe:eu-west-2".to_owned()],
        )
        .unwrap();
        assert_eq!(
            Value::Object(current),
            json!({
                "region": [
                    {"name": "americas", "locations": ["us-east-1", "us-west-2"]},
                    {"name": "apac", "locations": ["ap-south-1"]}
                ]
            })
        );
    }

    #[test]
    fn location_refs_and_region_specs_are_checked() {
        assert!(parse_location_ref("americas", "--add-location").is_err());
        assert!(parse_location_ref(" :x", "--add-location").is_err());
        assert_eq!(
            parse_location_ref("americas:us-east-1", "--add-location").unwrap(),
            ("americas".to_owned(), "us-east-1".to_owned())
        );
        assert!(parse_region_spec(r#"locations=["a"]"#, "--region").is_err());
        assert!(parse_region_spec(r#"name=apac,locations="a""#, "--region").is_err());
        assert!(parse_region_spec(r#"name=apac,locations=["a"]"#, "--region").is_ok());
    }

    #[test]
    fn a_locations_file_keeps_only_region() {
        let (region, ignored) = split_locations_file(body(json!({
            "region": [{"name": "apac", "locations": ["ap-south-1"]}],
            "folder": "Mobile Users"
        })))
        .unwrap();
        assert_eq!(
            region,
            Some(json!([{"name": "apac", "locations": ["ap-south-1"]}]))
        );
        assert_eq!(ignored, ["folder"]);
        assert!(split_locations_file(body(json!({"region": [{"locations": []}]}))).is_err());
    }

    #[test]
    fn a_missing_or_null_region_means_no_regions() {
        for start in [json!({}), json!({"region": null})] {
            let mut map = body(start);
            normalize_region(&mut map);
            assert_eq!(Value::Object(map), json!({"region": []}));
        }
        let mut kept = body(json!({"region": [{"name": "apac", "locations": ["ap-south-1"]}]}));
        normalize_region(&mut kept);
        assert_eq!(kept["region"][0]["name"], "apac");
    }

    #[test]
    fn a_missing_or_null_live_region_reads_as_no_regions() {
        assert_eq!(live_region(&json!({"region": null})), json!([]));
        assert_eq!(live_region(&json!({})), json!([]));
        let kept = json!([{"name": "apac", "locations": ["ap-south-1"]}]);
        assert_eq!(live_region(&json!({"region": kept.clone()})), kept);
    }

    #[test]
    fn only_a_body_without_any_location_needs_the_confirmation() {
        assert!(leaves_no_location(&body(json!({"region": []}))));
        assert!(leaves_no_location(&body(
            json!({"region": [{"name": "apac", "locations": []}, {"name": "europe"}]})
        )));
        assert!(!leaves_no_location(&body(
            json!({"region": [{"name": "apac", "locations": ["ap-south-1"]}]})
        )));
        assert!(!leaves_no_location(&body(json!({"region": "apac"}))));
    }
}
