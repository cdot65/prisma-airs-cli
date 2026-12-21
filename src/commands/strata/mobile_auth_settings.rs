//! Planning and execution for `airs strata mobile-agent auth-settings` (GlobalProtect
//! Authentication Settings, `/config/mobile-agent/v1/authentication-settings`).
//!
//! From scm-sdk 0.10.0 authentication settings are addressed by `name` within
//! `folder="Mobile Users"`: the service returns no `id` and has no `/{id}` routes, so
//! `get`, `update`, `delete` and `move` take a name (a UUID-shaped reference is looked up
//! as a name like any other) and `update` cannot rename: a `name` in `--file`, `--set` or
//! `--set-string` that differs from the positional one exits `2` before the tenant is read
//! (the same name is allowed). `delete` without `--force` off a terminal exits `2` while
//! planning, before any token is minted; on a terminal it asks for confirmation.

use super::mobile_agent::{
    MobileAgentPlan, check_conflicts, require_name, validate_enum_opt, write_backup_items,
};
use crate::cli::{
    AuthSettingsCommand, AuthSettingsCreateArgs, AuthSettingsGroup, AuthSettingsMoveArgs,
    AuthSettingsUpdateArgs, MobileNameDeleteArgs, MobileNameGetArgs, StrataBackupArgs,
    StrataLoadArgs, StrataOverridesArgs, UnscopedListArgs,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::commands::strata::helpers::{
    apply_opt_bool_field, validate_opt_bool, validate_overrides,
};
use crate::commands::strata::{StrataPlan, validate_ref};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::{self, Format, terminal_safe};
use crate::strata::bulk::{BulkFormat, LoadAction, LoadReport, OnConflict, parse_load_items};
use crate::strata::crud::to_object;
use crate::strata::input::{apply_overrides, read_object_file};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::render::{Column, render_deleted, render_item, render_list};
use crate::strata::rulebase::validate_move_args;
use crate::strata::{connect, map_error, read_options, strip_id, walk_options};
use scm::prisma_access::mobile_agent::{AuthSettingsClient, MOBILE_USERS_FOLDER, models};
use scm::strata::{ListOptions, MoveDestination};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const SINGULAR: &str = "auth-setting";
const PLURAL: &str = "auth-settings";

const COLUMNS: &[Column] = &[
    Column::new("NAME", "name"),
    Column::new("AUTH PROFILE", "authentication_profile"),
    Column::new("OS", "os"),
];

const AUTH_SETTINGS_OS: &[&str] = &[
    "Any",
    "Android",
    "Browser",
    "Chrome",
    "IoT",
    "Linux",
    "Mac",
    "Satellite",
    "Windows",
    "WindowsUWP",
    "iOS",
];

/// Validated `auth-settings` plan.
pub enum AuthSettingsPlan {
    List {
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    Get {
        name: String,
        explicit_output: Option<Format>,
    },
    Create {
        args: Box<AuthSettingsCreateArgs>,
        format: Format,
    },
    Update {
        args: Box<AuthSettingsUpdateArgs>,
        /// The `--file` object, read and checked (no rename) before the tenant.
        file: Option<Map<String, Value>>,
        format: Format,
    },
    Move {
        name: String,
        destination: MoveDestination,
        destination_rule: Option<String>,
        format: Format,
    },
    Delete {
        name: String,
        force: bool,
        format: Format,
    },
    Backup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    Load {
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
}

/// Validate `strata mobile-agent auth-settings` locally (exit 2 before the tenant).
pub fn plan(
    group: &AuthSettingsGroup,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let format = explicit_output.unwrap_or(Format::Pretty);
    let planned = match &group.command {
        None => {
            return Ok(StrataPlan::GroupHelp(&[
                "strata",
                "mobile-agent",
                "auth-settings",
            ]));
        }
        Some(AuthSettingsCommand::List(UnscopedListArgs { list })) => AuthSettingsPlan::List {
            query: ValidatedListQuery::parse(list)?,
            explicit_output,
        },
        Some(AuthSettingsCommand::Get(MobileNameGetArgs { name })) => AuthSettingsPlan::Get {
            name: validate_ref("authentication settings name", name)?,
            explicit_output,
        },
        Some(AuthSettingsCommand::Create(args)) => {
            validate_overrides(&args.overrides)?;
            validate_create(args)?;
            AuthSettingsPlan::Create {
                args: args.clone(),
                format,
            }
        }
        Some(AuthSettingsCommand::Update(args)) => {
            validate_ref("authentication settings name", &args.name)?;
            validate_overrides(&args.overrides)?;
            validate_update(args)?;
            refuse_override_rename(&args.name, &args.overrides)?;
            let file = match args.overrides.file.as_deref() {
                Some(path) => {
                    let document = read_object_file(path)?;
                    if let Some(value) = document.get("name") {
                        refuse_rename(&args.name, value, "--file")?;
                    }
                    Some(document)
                }
                None => None,
            };
            AuthSettingsPlan::Update {
                args: args.clone(),
                file,
                format,
            }
        }
        Some(AuthSettingsCommand::Move(AuthSettingsMoveArgs {
            name,
            destination,
            destination_rule,
        })) => {
            let name = validate_ref("authentication settings name", name)?;
            let (destination, destination_rule) =
                validate_move_args(destination, destination_rule.as_deref())?;
            AuthSettingsPlan::Move {
                name,
                destination,
                destination_rule,
                format,
            }
        }
        Some(AuthSettingsCommand::Delete(MobileNameDeleteArgs { name, force })) => {
            let name = validate_ref("authentication settings name", name)?;
            write_common::gate_on_terminals(*force, &format!("delete Strata {SINGULAR}"))?;
            AuthSettingsPlan::Delete {
                name,
                force: *force,
                format,
            }
        }
        Some(AuthSettingsCommand::Backup(args)) => AuthSettingsPlan::Backup {
            args: args.clone(),
            format: BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?,
        },
        Some(AuthSettingsCommand::Load(args)) => AuthSettingsPlan::Load {
            args: args.clone(),
            on_conflict: OnConflict::parse(args.on_conflict.as_deref())?,
            format,
        },
    };
    Ok(StrataPlan::MobileAgent(Box::new(
        MobileAgentPlan::AuthSettings(Box::new(planned)),
    )))
}

fn validate_create(args: &AuthSettingsCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.authentication_profile.is_none() {
            return Err(CliError::usage(
                "--authentication-profile is required unless --file is given",
            ));
        }
    }
    validate_enum_opt("--os", args.os.as_deref(), AUTH_SETTINGS_OS)?;
    validate_opt_bool(
        "--user-credential-or-client-cert-required",
        args.user_credential_or_client_cert_required.as_deref(),
    )
}

fn validate_update(args: &AuthSettingsUpdateArgs) -> Result<(), CliError> {
    validate_enum_opt("--os", args.os.as_deref(), AUTH_SETTINGS_OS)?;
    validate_opt_bool(
        "--user-credential-or-client-cert-required",
        args.user_credential_or_client_cert_required.as_deref(),
    )
}

/// Authentication settings are addressed by name, so a `name` given in `source` must be the
/// positional one (the same name changes nothing). Anything else exits `2`.
fn refuse_rename(name: &str, value: &Value, source: &str) -> Result<(), CliError> {
    let requested = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let same = match value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) => requested == name,
        _ => false,
    };
    if same {
        return Ok(());
    }
    Err(CliError::usage(format!(
        "Invalid {source}: {SINGULAR} '{name}' cannot be renamed to '{requested}' (authentication settings are addressed by name); to use another name, create it with `strata mobile-agent auth-settings create` and delete '{name}'",
        name = terminal_safe(name),
        requested = terminal_safe(&requested),
    )))
}

/// [`refuse_rename`] for the `name` that `--set` and `--set-string` would each write (the
/// last one wins, as when they are applied), checked offline.
fn refuse_override_rename(name: &str, overrides: &StrataOverridesArgs) -> Result<(), CliError> {
    for (flag, sets, set_strings) in [
        ("--set", overrides.sets.as_slice(), &[][..]),
        ("--set-string", &[][..], overrides.set_strings.as_slice()),
    ] {
        let mut probe = Map::new();
        apply_overrides(&mut probe, sets, set_strings, &[])?;
        if let Some(value) = probe.get("name") {
            refuse_rename(name, value, flag)?;
        }
    }
    Ok(())
}

fn populate_create(
    obj: &mut Map<String, Value>,
    args: &AuthSettingsCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_common(
        obj,
        args.authentication_profile.as_deref(),
        args.os.as_deref(),
        args.user_credential_or_client_cert_required.as_deref(),
    )
}

fn apply_common(
    obj: &mut Map<String, Value>,
    authentication_profile: Option<&str>,
    os: Option<&str>,
    cert_required: Option<&str>,
) -> Result<(), CliError> {
    if let Some(profile) = authentication_profile {
        obj.insert(
            "authentication_profile".into(),
            Value::String(profile.to_owned()),
        );
    }
    if let Some(os) = os {
        obj.insert("os".into(), Value::String(os.to_owned()));
    }
    apply_opt_bool_field(
        obj,
        "user_credential_or_client_cert_required",
        "--user-credential-or-client-cert-required",
        cert_required,
    )
}

/// The miss of a name lookup: authentication settings have no `id` to fall back on.
fn not_found(name: &str) -> CliError {
    CliError::operational(format!(
        "Strata {SINGULAR} '{name}' not found in folder '{MOBILE_USERS_FOLDER}' (authentication settings are addressed by name)"
    ))
}

async fn fetch_named(
    client: &AuthSettingsClient,
    invocation: &Invocation,
    name: &str,
) -> Result<models::auth_settings::AuthSettingsResponseModel, CliError> {
    let opts = read_options()?;
    client
        .fetch(name, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
        .ok_or_else(|| not_found(name))
}

/// Execute a validated `auth-settings` plan.
pub async fn run(invocation: &mut Invocation, plan: AuthSettingsPlan) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let default_output = conn.config.default_output().map(str::to_owned);
    let client = conn.clients.prisma_access.auth_settings();
    match plan {
        AuthSettingsPlan::List {
            query,
            explicit_output,
        } => {
            let format = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                client
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                client
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                format,
                "Strata Mobile Agent — Authentication Settings",
                &format!("{} {PLURAL} in folder '{MOBILE_USERS_FOLDER}'", items.len()),
                &items,
                COLUMNS,
            )
        }
        AuthSettingsPlan::Get {
            name,
            explicit_output,
        } => {
            let format = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let found = fetch_named(&client, invocation, &name).await?;
            render_item(
                &mut invocation.output,
                format,
                &format!("Strata Mobile Agent — {SINGULAR}"),
                &name,
                &found,
            )
        }
        AuthSettingsPlan::Create { args, format } => {
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            populate_create(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            strip_id(&mut obj);
            let model: models::auth_settings::AuthSettingsCreateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid {SINGULAR} create payload: {err}"))
                })?;
            let opts = read_options()?;
            let created = client
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                &format!("Strata Mobile Agent — {SINGULAR} created"),
                MOBILE_USERS_FOLDER,
                &created,
            )
        }
        AuthSettingsPlan::Update { args, file, format } => {
            let existing = fetch_named(&client, invocation, &args.name).await?;
            let mut obj = to_object(&existing)?;
            obj.extend(file.unwrap_or_default());
            apply_common(
                &mut obj,
                args.authentication_profile.as_deref(),
                args.os.as_deref(),
                args.user_credential_or_client_cert_required.as_deref(),
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            // The name is the address: it is always the positional one (a different one
            // was refused while planning).
            obj.insert("name".into(), Value::String(args.name.clone()));
            strip_id(&mut obj);
            let fallback = Value::Object(obj.clone());
            let model: models::auth_settings::AuthSettingsUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid {SINGULAR} update payload: {err}"))
                })?;
            let opts = read_options()?;
            let updated = client
                .update(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            let title = format!("Strata Mobile Agent — {SINGULAR} updated");
            match updated {
                Some(answer) => {
                    render_item(&mut invocation.output, format, &title, &args.name, &answer)
                }
                None => render_item(
                    &mut invocation.output,
                    format,
                    &title,
                    &args.name,
                    &fallback,
                ),
            }
        }
        AuthSettingsPlan::Move {
            name,
            destination,
            destination_rule,
            format,
        } => {
            let mut move_obj = Map::new();
            move_obj.insert("name".into(), Value::String(name.clone()));
            move_obj.insert("folder".into(), Value::String(MOBILE_USERS_FOLDER.into()));
            move_obj.insert("where".into(), Value::String(destination.as_str().into()));
            if let Some(ref anchor) = destination_rule {
                move_obj.insert("destination".into(), Value::String(anchor.clone()));
            }
            let request: models::auth_settings::AuthSettingsMoveModel =
                serde_json::from_value(Value::Object(move_obj)).map_err(|err| {
                    CliError::usage(format!("Invalid {SINGULAR} move payload: {err}"))
                })?;
            let opts = read_options()?;
            client
                .move_rule(&request, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                &format!("Strata Mobile Agent — {PLURAL} moved"),
                &name,
                &json!({
                    "moved": true,
                    "resource": SINGULAR,
                    "name": name,
                    "where": destination.as_str(),
                    "destination": destination_rule,
                }),
            )
        }
        AuthSettingsPlan::Delete {
            name,
            force,
            format,
        } => {
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!("Delete Strata {SINGULAR} '{name}'?"),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            client
                .delete(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(&mut invocation.output, format, SINGULAR, &name, Some(&name));
            Ok(())
        }
        AuthSettingsPlan::Backup { args, format } => {
            let opts = walk_options()?;
            let items = client
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            write_backup_items(invocation, &items, PLURAL, WRAPPER, &args, format)
        }
        AuthSettingsPlan::Load {
            args,
            on_conflict,
            format,
        } => {
            let report =
                execute_load(&client, invocation, &args.file, args.dry_run, on_conflict).await?;
            report.render(&mut invocation.output, format)
        }
    }
}

/// The `load` wrapper key (`{"auth_settings": [...]}`), shared with `workflows strata-deploy`.
pub const WRAPPER: &str = "auth_settings";

/// Load authentication settings from `file`, matched by name within `folder="Mobile
/// Users"` (`--on-conflict` decides what an existing name does). Also the
/// `workflows strata-deploy` `auth-settings` step.
pub async fn execute_load(
    client: &AuthSettingsClient,
    invocation: &Invocation,
    file: &str,
    dry_run: bool,
    on_conflict: OnConflict,
) -> Result<LoadReport, CliError> {
    let desired = parse_load_items(file, WRAPPER)?;
    let opts = walk_options()?;
    let existing = client
        .list_all(&ListOptions::new(), Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let mut existing_map = BTreeMap::new();
    for item in &existing {
        let obj = to_object(item)?;
        if let Some(name) = obj.get("name").and_then(Value::as_str) {
            existing_map.insert(name.to_owned(), obj);
        }
    }
    check_conflicts(SINGULAR, &desired, &existing_map, on_conflict)?;
    let mut report = LoadReport::new(PLURAL, dry_run);
    for mut item in desired {
        let name = require_name(SINGULAR, &item)?;
        strip_id(&mut item);
        let Some(current) = existing_map.get(&name) else {
            let model: models::auth_settings::AuthSettingsCreateModel =
                serde_json::from_value(Value::Object(item)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid {SINGULAR} load create payload for '{name}': {err}"
                    ))
                })?;
            if dry_run {
                report.record(name, LoadAction::WouldCreate, None);
            } else {
                let wopts = read_options()?;
                client.create(&model, Some(&wopts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                })?;
                report.record(name, LoadAction::Created, None);
            }
            continue;
        };
        match on_conflict {
            OnConflict::Error => unreachable!("check_conflicts refuses existing names"),
            OnConflict::Skip => report.record(
                name,
                if dry_run {
                    LoadAction::WouldSkip
                } else {
                    LoadAction::Skipped
                },
                None,
            ),
            OnConflict::Update => {
                let mut merged = current.clone();
                merged.extend(item);
                merged.insert("name".into(), Value::String(name.clone()));
                strip_id(&mut merged);
                let model: models::auth_settings::AuthSettingsUpdateModel =
                    serde_json::from_value(Value::Object(merged)).map_err(|err| {
                        CliError::usage(format!(
                            "Invalid {SINGULAR} load update payload for '{name}': {err}"
                        ))
                    })?;
                if dry_run {
                    report.record(name, LoadAction::WouldUpdate, None);
                } else {
                    let wopts = read_options()?;
                    client.update(&model, Some(&wopts)).await.map_err(|e| {
                        map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                    })?;
                    report.record(name, LoadAction::Updated, None);
                }
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_miss_names_the_addressing_rule() {
        let text = not_found("35fb1b16-e94a-48ce-861e-55eb136b6069").message();
        assert!(text.contains("addressed by name"), "{text}");
        assert!(text.contains("Mobile Users"), "{text}");
    }

    #[test]
    fn only_the_positional_name_may_be_given_again() {
        assert!(refuse_rename("corp-sso", &json!("corp-sso"), "--file").is_ok());
        assert!(refuse_rename("123", &json!(123), "--set").is_ok());
        for value in [json!("other"), json!(null), json!({"first": "x"}), json!(1)] {
            let text = refuse_rename("corp-sso", &value, "--file")
                .unwrap_err()
                .message();
            assert!(text.contains("cannot be renamed"), "{text}");
            assert!(text.contains("Invalid --file:"), "{text}");
        }
        let overrides = |sets: &[&str], set_strings: &[&str]| StrataOverridesArgs {
            sets: sets.iter().map(|s| (*s).to_owned()).collect(),
            set_strings: set_strings.iter().map(|s| (*s).to_owned()).collect(),
            ..StrataOverridesArgs::default()
        };
        assert!(refuse_override_rename("a", &overrides(&["name=b", "name=a"], &[])).is_ok());
        assert!(refuse_override_rename("a", &overrides(&["os=Mac"], &["name=a"])).is_ok());
        assert!(refuse_override_rename("a", &overrides(&[], &["name=b"])).is_err());
        assert!(refuse_override_rename("a", &overrides(&["name.x=a"], &[])).is_err());
    }

    #[test]
    fn update_applies_only_the_given_fields() {
        let mut obj = Map::new();
        obj.insert("os".into(), json!("Any"));
        apply_common(&mut obj, Some("okta-v2"), None, Some("true")).unwrap();
        assert_eq!(
            Value::Object(obj),
            json!({"os": "Any", "authentication_profile": "okta-v2", "user_credential_or_client_cert_required": true})
        );
    }
}
