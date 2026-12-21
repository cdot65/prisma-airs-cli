//! Planning and execution for `airs strata deployment shared-infrastructure-settings`
//! (singleton `GET`/`PUT /config/deployment/v1/shared-infrastructure-settings`, scm-sdk
//! 0.10.0, `docs/STRATA_CLI_DESIGN.md` §6).
//!
//! Secret hygiene: the response's `api_key` (the egress IP notification API key) is
//! registered in the invocation's `SecretSet` and rendered as `"[REDACTED]"` in every
//! format; every other printed string is scrubbed against the `SecretSet`.
//!
//! `update` is a read-modify-write over the six writable fields only. The read-only
//! fields (`folder`, `ipv6`, `tunnel_monitor_ip_address`,
//! `captive_portal_redirect_ip_address`, `loopback_ips`), `api_key` and unknown wire
//! fields are never sent back, so the non-replayable `PUT` is correct whether the
//! service treats it as a full replacement or a partial update. The merged body is
//! checked against the SDK update model before `--dry-run` returns (exit `2`), and an
//! update that changes nothing sends no `PUT` and shows the current settings.
//!
//! `backup` writes the six writable fields as one object (never `api_key` or a read-only
//! field), and `load` applies a file's writable fields with the same read-modify-write
//! (see [`super::singleton`]); `workflows strata-deploy` reuses [`read_load_file`] and
//! [`load_settings`].

use super::singleton::{SingletonLoad, changed_fields, render_load, write_singleton_backup};
use crate::cli::{SharedInfraCommand, SharedInfraGroup, SharedInfraUpdateArgs, StrataBackupArgs};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::commands::strata::helpers::{validate_list_edit_flags, validate_overrides};
use crate::commands::strata::{StrataPlan, deployment::DeploymentPlan};
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::bulk::BulkFormat;
use crate::strata::input::{
    apply_json_list_edits, apply_overrides, parse_list, read_object_file, read_singleton_file,
};
use crate::strata::render::{redact_secret_fields, render_json_item, scrub_strings};
use crate::strata::{connect, map_error, read_options};
use scm::prisma_access::deployment::SharedInfrastructureSettingsClient;
use scm::prisma_access::deployment::models::shared_infrastructure_settings::SharedInfrastructureSettingsUpdateModel;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The resource name printed in `--dry-run` plans.
pub const RESOURCE: &str = "shared-infrastructure-settings";
/// The key a `load` file may nest its one settings object under.
pub const WRAPPER: &str = "shared_infrastructure_settings";
const TITLE: &str = "Strata Deployment — Shared Infrastructure Settings";

/// The six fields `PUT` accepts (`SharedInfrastructureSettingsUpdateModel`).
pub const WRITABLE_FIELDS: [&str; 6] = [
    "infrastructure_subnet",
    "infrastructure_subnet_ipv6",
    "infra_bgp_as",
    "egress_ip_notification_url",
    CONNECTOR_BLOCKS,
    APPLICATION_BLOCKS,
];
const CONNECTOR_BLOCKS: &str = "connector-connector-blocks";
const APPLICATION_BLOCKS: &str = "connector-application-blocks";

/// The SDK refuses more connector CIDR blocks than this in either list.
const MAX_BLOCKS: usize = 100;

/// Validated shared infrastructure settings plan.
pub enum SharedInfraPlan {
    Get {
        explicit_output: Option<Format>,
    },
    Update {
        args: Box<SharedInfraUpdateArgs>,
        /// The writable fields of `--file`, read and checked before the tenant.
        file_fields: Map<String, Value>,
        /// The `--file` keys that are not writable and are left out (sorted).
        ignored: Vec<String>,
        format: Format,
    },
    Backup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    Load {
        /// The writable fields of the file, read and checked before the tenant.
        file_fields: Map<String, Value>,
        /// The file keys that are not writable and are left out (sorted).
        ignored: Vec<String>,
        dry_run: bool,
        format: Format,
    },
}

/// Validate `strata deployment shared-infrastructure-settings` locally (exit 2 before the tenant).
pub fn plan(
    group: &SharedInfraGroup,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let planned = match &group.command {
        None => {
            return Ok(StrataPlan::GroupHelp(&[
                "strata",
                "deployment",
                "shared-infrastructure-settings",
            ]));
        }
        Some(SharedInfraCommand::Get) => SharedInfraPlan::Get { explicit_output },
        Some(SharedInfraCommand::Update(args)) => {
            validate_update(args)?;
            let (file_fields, ignored) = match args.overrides.file.as_deref() {
                Some(path) => split_file_fields(read_object_file(path)?),
                None => (Map::new(), Vec::new()),
            };
            SharedInfraPlan::Update {
                args: args.clone(),
                file_fields,
                ignored,
                format: explicit_output.unwrap_or(Format::Pretty),
            }
        }
        Some(SharedInfraCommand::Backup(args)) => SharedInfraPlan::Backup {
            args: args.clone(),
            format: BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?,
        },
        Some(SharedInfraCommand::Load(args)) => {
            let (file_fields, ignored) = read_load_file(&args.file)?;
            SharedInfraPlan::Load {
                file_fields,
                ignored,
                dry_run: args.dry_run,
                format: explicit_output.unwrap_or(Format::Pretty),
            }
        }
    };
    Ok(StrataPlan::Deployment(Box::new(
        DeploymentPlan::SharedInfra(planned),
    )))
}

/// Read a `load` (or `workflows strata-deploy`) file: one object, bare or under
/// [`WRAPPER`]. Keep its writable fields, name the others (sorted), and check the kept
/// fields against the SDK update model and the block limit, all with exit `2`.
pub fn read_load_file(path: &str) -> Result<(Map<String, Value>, Vec<String>), CliError> {
    let (kept, ignored) = split_file_fields(read_singleton_file(path, WRAPPER)?);
    for field in [CONNECTOR_BLOCKS, APPLICATION_BLOCKS] {
        let count = kept
            .get(field)
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if count > MAX_BLOCKS {
            return Err(CliError::usage(format!(
                "{path}: at most {MAX_BLOCKS} {field} are allowed ({count} given)"
            )));
        }
    }
    serde_json::from_value::<SharedInfrastructureSettingsUpdateModel>(Value::Object(kept.clone()))
        .map_err(|err| CliError::usage(format!("{path}: invalid {RESOURCE}: {err}")))?;
    Ok((kept, ignored))
}

/// The stderr warning for the keys of `source` (`--file`, or a `strata-deploy` path) that
/// are not writable.
pub fn ignored_warning(source: &str, ignored: &[String]) -> Option<String> {
    (!ignored.is_empty()).then(|| {
        output::terminal_safe(&format!(
            "Ignoring read-only fields from {source}: {}",
            ignored.join(", ")
        ))
        .into_owned()
    })
}

fn validate_update(args: &SharedInfraUpdateArgs) -> Result<(), CliError> {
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
        if !WRITABLE_FIELDS.contains(&top) {
            return Err(CliError::usage(format!(
                "Invalid override path '{top}': only the writable shared infrastructure settings can be changed ({})",
                WRITABLE_FIELDS.join(", ")
            )));
        }
    }
    for (flag, value, clear, clear_flag) in [
        (
            "--infrastructure-subnet",
            args.infrastructure_subnet.as_deref(),
            false,
            "",
        ),
        (
            "--infrastructure-subnet-ipv6",
            args.infrastructure_subnet_ipv6.as_deref(),
            args.clear_infrastructure_subnet_ipv6,
            "--clear-infrastructure-subnet-ipv6",
        ),
        ("--infra-bgp-as", args.infra_bgp_as.as_deref(), false, ""),
        (
            "--egress-ip-notification-url",
            args.egress_ip_notification_url.as_deref(),
            args.clear_egress_ip_notification_url,
            "--clear-egress-ip-notification-url",
        ),
    ] {
        if let Some(text) = value {
            if clear {
                return Err(CliError::usage(format!(
                    "{flag} cannot be combined with {clear_flag}"
                )));
            }
            validate_text(flag, text)?;
        }
    }
    validate_blocks(
        "connector-block",
        &args.connector_block,
        &args.add_connector_block,
        &args.remove_connector_block,
        args.clear_connector_blocks,
    )?;
    validate_blocks(
        "application-block",
        &args.application_block,
        &args.add_application_block,
        &args.remove_application_block,
        args.clear_application_blocks,
    )?;
    let requested = args.infrastructure_subnet.is_some()
        || args.infrastructure_subnet_ipv6.is_some()
        || args.clear_infrastructure_subnet_ipv6
        || args.infra_bgp_as.is_some()
        || args.egress_ip_notification_url.is_some()
        || args.clear_egress_ip_notification_url
        || !args.connector_block.is_empty()
        || !args.add_connector_block.is_empty()
        || !args.remove_connector_block.is_empty()
        || args.clear_connector_blocks
        || !args.application_block.is_empty()
        || !args.add_application_block.is_empty()
        || !args.remove_application_block.is_empty()
        || args.clear_application_blocks
        || args.overrides.file.is_some()
        || !args.overrides.sets.is_empty()
        || !args.overrides.set_strings.is_empty()
        || !args.overrides.clears.is_empty();
    if !requested {
        return Err(CliError::usage(
            "Nothing to update: pass a setting flag, --file, --set, --set-string or --clear",
        ));
    }
    Ok(())
}

/// A flag value must be non-blank and free of control characters.
fn validate_text(flag: &str, text: &str) -> Result<(), CliError> {
    if text.trim().is_empty() || text.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {flag}: value must be non-empty without control characters"
        )));
    }
    Ok(())
}

fn validate_blocks(
    flag_name: &str,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
) -> Result<(), CliError> {
    validate_list_edit_flags(replace, add, remove, clear, flag_name)?;
    for (prefix, values) in [("", replace), ("add-", add), ("remove-", remove)] {
        let flag = format!("--{prefix}{flag_name}");
        for raw in values {
            for cidr in raw.split(',') {
                validate_text(&flag, cidr)?;
            }
        }
        let count = parse_list(values).len();
        if count > MAX_BLOCKS {
            return Err(CliError::usage(format!(
                "Invalid {flag}: at most {MAX_BLOCKS} CIDR blocks are allowed ({count} given)"
            )));
        }
    }
    Ok(())
}

/// Keep the writable fields of a `--file` document; name the others, which are left out.
fn split_file_fields(document: Map<String, Value>) -> (Map<String, Value>, Vec<String>) {
    let mut kept = Map::new();
    let mut ignored = BTreeSet::new();
    for (key, value) in document {
        if WRITABLE_FIELDS.contains(&key.as_str()) {
            kept.insert(key, value);
        } else {
            ignored.insert(key);
        }
    }
    (kept, ignored.into_iter().collect())
}

/// The writable subset of a settings document.
fn writable_subset(current: &Value) -> Map<String, Value> {
    let mut body = Map::new();
    if let Some(map) = current.as_object() {
        for field in WRITABLE_FIELDS {
            if let Some(value) = map.get(field) {
                body.insert(field.to_owned(), value.clone());
            }
        }
    }
    body
}

/// Apply the typed flags to the writable body.
fn apply_flags(
    body: &mut Map<String, Value>,
    args: &SharedInfraUpdateArgs,
) -> Result<(), CliError> {
    for (field, value) in [
        ("infrastructure_subnet", &args.infrastructure_subnet),
        (
            "infrastructure_subnet_ipv6",
            &args.infrastructure_subnet_ipv6,
        ),
        ("infra_bgp_as", &args.infra_bgp_as),
        (
            "egress_ip_notification_url",
            &args.egress_ip_notification_url,
        ),
    ] {
        if let Some(text) = value {
            body.insert(field.to_owned(), Value::String(text.clone()));
        }
    }
    // Clearing a scalar sends an explicit `null`, so a partial `PUT` clears it too.
    if args.clear_infrastructure_subnet_ipv6 {
        body.insert("infrastructure_subnet_ipv6".to_owned(), Value::Null);
    }
    if args.clear_egress_ip_notification_url {
        body.insert("egress_ip_notification_url".to_owned(), Value::Null);
    }
    apply_block_edits(
        body,
        CONNECTOR_BLOCKS,
        &args.connector_block,
        &args.add_connector_block,
        &args.remove_connector_block,
        args.clear_connector_blocks,
        "connector-block",
    )?;
    apply_block_edits(
        body,
        APPLICATION_BLOCKS,
        &args.application_block,
        &args.add_application_block,
        &args.remove_application_block,
        args.clear_application_blocks,
        "application-block",
    )
}

/// Replace, add, remove or clear one CIDR block list. Clearing sends `[]`.
fn apply_block_edits(
    body: &mut Map<String, Value>,
    field: &str,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_name: &str,
) -> Result<(), CliError> {
    if clear {
        body.insert(field.to_owned(), Value::Array(Vec::new()));
        return Ok(());
    }
    if !replace.is_empty() || !add.is_empty() || !remove.is_empty() {
        apply_json_list_edits(body, field, replace, add, remove, false, flag_name)?;
        // A list emptied by removals is sent as `[]`, not left out.
        body.entry(field.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
    }
    Ok(())
}

/// Refuse a merged list the SDK would refuse (the current list plus additions).
fn check_block_counts(body: &Map<String, Value>) -> Result<(), CliError> {
    for field in [CONNECTOR_BLOCKS, APPLICATION_BLOCKS] {
        let count = body
            .get(field)
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if count > MAX_BLOCKS {
            return Err(CliError::operational(format!(
                "The update would leave {count} {field}; at most {MAX_BLOCKS} are allowed"
            )));
        }
    }
    Ok(())
}

/// Serialize, redact and scrub a settings answer for printing.
fn printable<T: serde::Serialize>(item: &T, invocation: &Invocation) -> Result<Value, CliError> {
    let mut value = serde_json::to_value(item).map_err(|_| {
        CliError::operational("AISEC_SDK_ERROR:Could not serialize shared infrastructure settings")
    })?;
    redact_secret_fields(&mut value, &invocation.secrets);
    scrub_strings(&mut value, &invocation.secrets);
    Ok(value)
}

/// One `GET`: the settings as read (for the writable subset) and their printable form.
/// Rendering the printable form registers the `api_key` in the `SecretSet`.
async fn read_settings(
    client: &SharedInfrastructureSettingsClient,
    invocation: &Invocation,
) -> Result<(Value, Value), CliError> {
    let ropts = read_options()?;
    let current = client
        .get(Some(&ropts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    let shown = printable(&current, invocation)?;
    let raw = serde_json::to_value(&current).map_err(|_| {
        CliError::operational("AISEC_SDK_ERROR:Could not serialize shared infrastructure settings")
    })?;
    Ok((raw, shown))
}

/// The `folder` the live settings report (read-only), when it is a usable name. The
/// `strata-deploy` commit derives a folder from it and never guesses one.
pub async fn reported_folder(
    client: &SharedInfrastructureSettingsClient,
    invocation: &Invocation,
) -> Result<Option<String>, CliError> {
    let (_, shown) = read_settings(client, invocation).await?;
    Ok(shown
        .get("folder")
        .and_then(Value::as_str)
        .filter(|folder| !folder.trim().is_empty() && !folder.chars().any(char::is_control))
        .map(str::to_owned))
}

/// Read the live settings, apply `fields` over their writable subset and, unless
/// `dry_run` or nothing differs, send one non-replayable `PUT` (never retried). The body
/// carries the six writable fields, so only the differing ones change whether the service
/// treats the `PUT` as a full replacement or a partial update.
pub async fn load_settings(
    client: &SharedInfrastructureSettingsClient,
    invocation: &Invocation,
    fields: Map<String, Value>,
    dry_run: bool,
) -> Result<SingletonLoad, CliError> {
    let (raw, _) = read_settings(client, invocation).await?;
    let before = writable_subset(&raw);
    let mut body = before.clone();
    body.extend(fields);
    check_block_counts(&body)?;
    let changed = changed_fields(&before, &body);
    if dry_run || changed.is_empty() {
        return Ok(SingletonLoad {
            changed,
            request: body,
            answer: None,
        });
    }
    let model: SharedInfrastructureSettingsUpdateModel =
        serde_json::from_value(Value::Object(body.clone()))
            .map_err(|err| CliError::usage(format!("Invalid {RESOURCE} load payload: {err}")))?;
    let wopts = read_options()?;
    let updated = client
        .update(&model, Some(&wopts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    Ok(SingletonLoad {
        changed,
        request: body,
        answer: Some(printable(&updated, invocation)?),
    })
}

/// Execute a validated shared infrastructure settings plan.
pub async fn run(invocation: &mut Invocation, plan: SharedInfraPlan) -> Result<(), CliError> {
    if let SharedInfraPlan::Update { ignored, .. } | SharedInfraPlan::Load { ignored, .. } = &plan
        && let Some(warning) = ignored_warning("--file", ignored)
    {
        invocation.output.warning(&warning);
    }
    let conn = connect(invocation, None).await?;
    let default_output = conn.config.default_output().map(str::to_owned);
    let client = conn.clients.prisma_access.shared_infrastructure_settings();
    match plan {
        SharedInfraPlan::Get { explicit_output } => {
            let format = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let (_, shown) = read_settings(&client, invocation).await?;
            render_json_item(&mut invocation.output, format, TITLE, "singleton", &shown)
        }
        SharedInfraPlan::Backup { args, format } => {
            let (raw, _) = read_settings(&client, invocation).await?;
            let document = Value::Object(writable_subset(&raw));
            write_singleton_backup(invocation, document, RESOURCE, &args, format)
        }
        SharedInfraPlan::Load {
            file_fields,
            dry_run,
            format,
            ..
        } => {
            let outcome = load_settings(&client, invocation, file_fields, dry_run).await?;
            render_load(invocation, format, TITLE, RESOURCE, dry_run, outcome)
        }
        SharedInfraPlan::Update {
            args,
            file_fields,
            format,
            ..
        } => {
            let (raw, shown) = read_settings(&client, invocation).await?;
            let before = writable_subset(&raw);
            let mut body = before.clone();
            body.extend(file_fields);
            apply_flags(&mut body, &args)?;
            apply_overrides(
                &mut body,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            check_block_counts(&body)?;
            // Checked before `--dry-run` returns, so a dry run never passes a payload the
            // real run would refuse.
            let model: SharedInfrastructureSettingsUpdateModel =
                serde_json::from_value(Value::Object(body.clone())).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid shared-infrastructure-settings update payload: {err}"
                    ))
                })?;
            let changed = changed_fields(&before, &body);
            if args.dry_run {
                let mut planned = json!({
                    "dryRun": true,
                    "resource": RESOURCE,
                    "changed": changed,
                    "request": Value::Object(body),
                });
                scrub_strings(&mut planned, &invocation.secrets);
                return render_json_item(
                    &mut invocation.output,
                    format,
                    &format!("{TITLE} (dry run)"),
                    "nothing was sent",
                    &planned,
                );
            }
            if changed.is_empty() {
                invocation
                    .output
                    .info("Shared infrastructure settings already match; nothing was sent");
                return render_json_item(
                    &mut invocation.output,
                    format,
                    TITLE,
                    "singleton",
                    &shown,
                );
            }
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            let shown = printable(&updated, invocation)?;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("{TITLE} updated"),
                "singleton",
                &shown,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_fields_keep_only_the_writable_settings() {
        let document = json!({
            "api_key": "[REDACTED]",
            "folder": "Shared",
            "infra_bgp_as": "65000",
            "connector-application-blocks": ["10.1.0.0/24"]
        });
        let (kept, ignored) = split_file_fields(document.as_object().unwrap().clone());
        assert_eq!(
            Value::Object(kept),
            json!({"infra_bgp_as": "65000", "connector-application-blocks": ["10.1.0.0/24"]})
        );
        assert_eq!(ignored, ["api_key", "folder"]);
    }

    #[test]
    fn writable_subset_drops_read_only_secret_and_unknown_fields() {
        let current = json!({
            "folder": "Shared",
            "api_key": "k",
            "loopback_ips": ["10.1.1.1"],
            "future": 1,
            "infra_bgp_as": "65534",
            "connector-connector-blocks": ["10.200.0.0/24"]
        });
        assert_eq!(
            Value::Object(writable_subset(&current)),
            json!({"infra_bgp_as": "65534", "connector-connector-blocks": ["10.200.0.0/24"]})
        );
    }

    #[test]
    fn removing_every_block_sends_an_empty_list_and_changes_are_sorted() {
        let mut body = writable_subset(&json!({"connector-connector-blocks": ["10.200.0.0/24"]}));
        let before = body.clone();
        apply_block_edits(
            &mut body,
            CONNECTOR_BLOCKS,
            &[],
            &[],
            &["10.200.0.0/24".to_owned()],
            false,
            "connector-block",
        )
        .unwrap();
        body.insert("infra_bgp_as".into(), json!("65000"));
        assert_eq!(body[CONNECTOR_BLOCKS], json!([]));
        assert_eq!(
            changed_fields(&before, &body),
            ["connector-connector-blocks", "infra_bgp_as"]
        );
    }

    #[test]
    fn merged_lists_over_the_limit_are_refused() {
        let blocks: Vec<Value> = (0..101).map(|i| json!(format!("10.0.{i}.0/24"))).collect();
        let mut body = Map::new();
        body.insert(APPLICATION_BLOCKS.into(), Value::Array(blocks));
        assert!(check_block_counts(&body).is_err());
    }
}
