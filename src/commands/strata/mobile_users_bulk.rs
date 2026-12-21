//! `airs strata mobile-agent locations backup|load` (Forgejo #11, `docs/STRATA_CLI_DESIGN.md`
//! §4.1, §6): the selected Mobile Users locations as one `{"region": [...]}` object.
//!
//! `backup` writes the one locations entry the SASE host answers. `load` replaces the
//! regions with a file's `region` list: it reads the live entry, compares, and sends one
//! non-replayable `PUT ?folder=Mobile Users` only when they differ. When the service
//! answers several entries a single object is ambiguous, so both exit `1` before any
//! write. A file that leaves no location selected gets the `update --clear-regions` gate
//! (Forgejo #10): exit `2` off a terminal without `--force`, before the tenant is read, and
//! a confirmation before the `PUT` otherwise; `--dry-run` is never gated.
//! `workflows strata-deploy` reuses [`read_load_file`], [`leaves_no_location_selected`]
//! and [`load_locations`].

use super::mobile_users::{
    CLEAR_ACTION, CLEAR_PROMPT, LOCATIONS_RESOURCE, LOCATIONS_TITLE, MobileUsersPlan,
    entries_value, leaves_no_location, normalize_region, split_locations_file,
};
use super::singleton::{SingletonLoad, render_load, write_singleton_backup};
use crate::cli::{MobileUsersLocationsLoadArgs, StrataBackupArgs};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::commands::strata::StrataPlan;
use crate::commands::strata::mobile_agent::MobileAgentPlan;
use crate::commands::write_common;
use crate::error::{CliError, Operation};
use crate::output::{Format, terminal_safe};
use crate::strata::bulk::BulkFormat;
use crate::strata::input::read_singleton_file;
use crate::strata::{connect, map_error, read_options};
use scm::prisma_access::mobile_agent::MobileUsersLocationsClient;
use scm::prisma_access::mobile_agent::models::mobile_users_locations::MobileUsersLocationsModel;
use serde_json::{Map, Value, json};

/// The key a `load` file may nest its one locations object under.
pub const WRAPPER: &str = "mobile_users_locations";

/// Validated `locations backup` / `locations load` plan.
pub enum LocationsBulkPlan {
    Backup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    Load {
        /// The file's `region` list, read and checked before the tenant.
        region: Value,
        /// The file keys other than `region`, left out (sorted).
        ignored: Vec<String>,
        dry_run: bool,
        /// `--force`: no confirmation when the file leaves no location selected.
        force: bool,
        format: Format,
    },
}

fn wrap(plan: LocationsBulkPlan) -> StrataPlan {
    StrataPlan::MobileAgent(Box::new(MobileAgentPlan::MobileUsers(
        MobileUsersPlan::LocationsBulk(plan),
    )))
}

/// Validate `locations backup` locally (exit 2 before the tenant).
pub fn plan_backup(args: &StrataBackupArgs) -> Result<StrataPlan, CliError> {
    Ok(wrap(LocationsBulkPlan::Backup {
        args: args.clone(),
        format: BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?,
    }))
}

/// Validate `locations load` locally, reading and checking the file (exit 2 before the
/// tenant). A file that leaves no location selected needs `--force` off a terminal.
pub fn plan_load(
    args: &MobileUsersLocationsLoadArgs,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let (region, ignored) = read_load_file(&args.load.file)?;
    if leaves_no_location_selected(&region) {
        write_common::gate_on_terminals(args.force || args.load.dry_run, CLEAR_ACTION)?;
    }
    Ok(wrap(LocationsBulkPlan::Load {
        region,
        ignored,
        dry_run: args.load.dry_run,
        force: args.force,
        format: explicit_output.unwrap_or(Format::Pretty),
    }))
}

/// True when a `region` list selects no location at all (no region, or no region with a
/// location): the load that needs the confirmation.
pub fn leaves_no_location_selected(region: &Value) -> bool {
    let mut body = Map::new();
    body.insert("region".to_owned(), region.clone());
    leaves_no_location(&body)
}

/// Read a `load` (or `workflows strata-deploy`) file: one object, bare or under
/// [`WRAPPER`], whose `region` list is checked like `update --file` and against the SDK
/// model. A file without `region` exits `2`; other keys are named (sorted) and left out.
pub fn read_load_file(path: &str) -> Result<(Value, Vec<String>), CliError> {
    let document = read_singleton_file(path, WRAPPER)?;
    let (region, ignored) = split_locations_file(document).map_err(|err| match err {
        CliError::Usage(message) => CliError::usage(format!("{path}: {message}")),
        other => other,
    })?;
    let Some(region) = region else {
        return Err(CliError::usage(format!(
            "{path}: a Mobile Users locations file needs a `region` list"
        )));
    };
    serde_json::from_value::<MobileUsersLocationsModel>(json!({"region": region.clone()}))
        .map_err(|err| CliError::usage(format!("{path}: invalid {LOCATIONS_RESOURCE}: {err}")))?;
    Ok((region, ignored))
}

/// The stderr warning for the keys of `source` (`--file`, or a `strata-deploy` path) other
/// than `region`.
pub fn ignored_warning(source: &str, ignored: &[String]) -> Option<String> {
    (!ignored.is_empty()).then(|| {
        terminal_safe(&format!(
            "Ignoring fields other than region from {source}: {}",
            ignored.join(", ")
        ))
        .into_owned()
    })
}

/// The live `region` list: the one entry's (`[]` when the service answers none). Several
/// entries make one locations object ambiguous, so `what` exits `1`.
async fn read_region(
    client: &MobileUsersLocationsClient,
    invocation: &Invocation,
    what: &str,
) -> Result<Value, CliError> {
    let opts = read_options()?;
    let page = client
        .get(Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    let entries = entries_value(&page.data, invocation)?;
    match entries.as_slice() {
        [] => Ok(Value::Array(Vec::new())),
        [single] => {
            // A missing or `null` live region means no regions, as in `update`.
            let mut body = Map::new();
            if let Some(region) = single.get("region") {
                body.insert("region".to_owned(), region.clone());
            }
            normalize_region(&mut body);
            Ok(body.remove("region").unwrap_or(Value::Array(Vec::new())))
        }
        many => Err(CliError::operational(format!(
            "The service answered {} Mobile Users locations entries, so {what} of one locations object is ambiguous; replace them with `locations update --file` or `--region`",
            many.len()
        ))),
    }
}

/// Read the live locations and, unless `dry_run` or the `region` lists match, send one
/// non-replayable `PUT` (never retried) replacing them with `region`. When that `PUT`
/// would leave no location selected and `force` is off, it needs a confirmation on a
/// terminal (exit `2` without one); `Ok(None)` means it was declined and nothing was sent.
pub async fn load_locations(
    client: &MobileUsersLocationsClient,
    invocation: &mut Invocation,
    region: Value,
    dry_run: bool,
    force: bool,
) -> Result<Option<SingletonLoad>, CliError> {
    let before = read_region(client, invocation, "a load").await?;
    let changed = if before == region {
        Vec::new()
    } else {
        vec!["region".to_owned()]
    };
    let mut body = Map::new();
    body.insert("region".to_owned(), region);
    if dry_run || changed.is_empty() {
        return Ok(Some(SingletonLoad {
            changed,
            request: body,
            answer: None,
        }));
    }
    if leaves_no_location(&body) && !force {
        write_common::gate_on_terminals(false, CLEAR_ACTION)?;
        if !write_common::confirm(invocation, CLEAR_PROMPT)? {
            return Ok(None);
        }
    }
    let model: MobileUsersLocationsModel = serde_json::from_value(Value::Object(body.clone()))
        .map_err(|err| {
            CliError::usage(format!("Invalid {LOCATIONS_RESOURCE} load payload: {err}"))
        })?;
    let wopts = read_options()?;
    let updated = client
        .update(&model, Some(&wopts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    // An empty `200` answer: show the body that was sent.
    let answer = match updated {
        Some(answer) => entries_value(std::slice::from_ref(&answer), invocation)?.pop(),
        None => None,
    }
    .unwrap_or_else(|| Value::Object(body.clone()));
    Ok(Some(SingletonLoad {
        changed,
        request: body,
        answer: Some(answer),
    }))
}

/// Execute a validated `locations backup` / `locations load` plan.
pub async fn run(invocation: &mut Invocation, plan: LocationsBulkPlan) -> Result<(), CliError> {
    if let LocationsBulkPlan::Load { ignored, .. } = &plan
        && let Some(warning) = ignored_warning("--file", ignored)
    {
        invocation.output.warning(&warning);
    }
    let conn = connect(invocation, None).await?;
    let operation = match plan {
        LocationsBulkPlan::Backup { .. } => Operation::Read,
        LocationsBulkPlan::Load { .. } => Operation::Write,
    };
    let client = conn
        .clients
        .prisma_access
        .mobile_users_locations()
        .map_err(|e| map_error(invocation, &e, operation, SINGLE_REQUEST_BUDGET))?;
    match plan {
        LocationsBulkPlan::Backup { args, format } => {
            let region = read_region(&client, invocation, "a backup").await?;
            let document = json!({ "region": region });
            write_singleton_backup(invocation, document, LOCATIONS_RESOURCE, &args, format)
        }
        LocationsBulkPlan::Load {
            region,
            dry_run,
            force,
            format,
            ..
        } => {
            let Some(outcome) = load_locations(&client, invocation, region, dry_run, force).await?
            else {
                return Ok(());
            };
            render_load(
                invocation,
                format,
                LOCATIONS_TITLE,
                LOCATIONS_RESOURCE,
                dry_run,
                outcome,
            )
        }
    }
}
