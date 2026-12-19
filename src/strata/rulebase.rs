//! Generic ordered rulebase CRUD, `:move` reordering, backup, and fail-closed bulk `load`
//! helpers shared across Strata Cloud Manager policy rulebases (`security rules`,
//! `decryption-rules`, `app-override-rules`, `auth-rules`, and Wave 4 `qos-rules`).

use crate::cli::{StrataBackupArgs, StrataLoadArgs, StrataOverridesArgs};
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::Format;
use crate::strata::bulk::{
    BulkFormat, LoadAction, LoadReport, OnConflict, parse_load_items, serialize_backup,
    write_backup,
};
use crate::strata::container::{
    ContainerScope, apply_container_to_object, container_label, resolve_container,
};
use crate::strata::crud::{require_id, to_object};
use crate::strata::input::{apply_overrides, read_object_file};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::render::{Column, render_deleted, render_item, render_list};
use crate::strata::{is_uuid, map_error, read_options, strip_id, walk_options};
use scm::strata::{Container, ListOptions, ListPage, MoveDestination, RuleMoveRequest, Rulebase};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::future::Future;

/// Parse `--position <pre|post>` (defaulting to `Rulebase::Pre` per `docs/STRATA_CLI_DESIGN.md`).
pub fn parse_rulebase(raw: Option<&str>) -> Result<Rulebase, CliError> {
    match raw.map(str::to_ascii_lowercase).as_deref() {
        None | Some("pre") => Ok(Rulebase::Pre),
        Some("post") => Ok(Rulebase::Post),
        Some(other) => Err(CliError::usage(format!(
            "Invalid --position '{other}': expected pre or post"
        ))),
    }
}

/// Validate `--destination <top|bottom|before|after>` and `--destination-rule <ref>` locally
/// (exit code `2` before reading the tenant).
pub fn validate_move_args(
    destination: &str,
    destination_rule: Option<&str>,
) -> Result<(MoveDestination, Option<String>), CliError> {
    let dest = match destination.to_ascii_lowercase().as_str() {
        "top" => MoveDestination::Top,
        "bottom" => MoveDestination::Bottom,
        "before" => MoveDestination::Before,
        "after" => MoveDestination::After,
        other => {
            return Err(CliError::usage(format!(
                "Invalid --destination '{other}': expected top, bottom, before, or after"
            )));
        }
    };
    match (dest, destination_rule) {
        (MoveDestination::Top | MoveDestination::Bottom, Some(_)) => Err(CliError::usage(
            "--destination-rule is only allowed with --destination before or --destination after",
        )),
        (MoveDestination::Before | MoveDestination::After, None) => Err(CliError::usage(
            "--destination-rule <name-or-id> is required with --destination before or --destination after",
        )),
        (MoveDestination::Before | MoveDestination::After, Some(rule)) => {
            if rule.trim().is_empty() || rule.chars().any(char::is_control) {
                return Err(CliError::usage(
                    "Invalid --destination-rule: value must be non-empty without control characters",
                ));
            }
            Ok((dest, Some(rule.to_owned())))
        }
        (MoveDestination::Top | MoveDestination::Bottom, None) => Ok((dest, None)),
        _ => unreachable!(),
    }
}

/// Uniform CRUD + `:move` contract for rulebase-aware Strata policy clients.
pub trait RulebaseCrudClient {
    type Create: DeserializeOwned;
    type Update: DeserializeOwned;
    type Response: Serialize;

    fn resource_singular(&self) -> &'static str;
    fn resource_plural(&self) -> &'static str;
    fn title_plural(&self) -> &'static str;
    fn scope(&self) -> ContainerScope;
    fn columns(&self) -> &'static [Column];

    fn list_page(
        &self,
        query: &ListOptions,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<ListPage<Self::Response>>>;
    fn list_all(
        &self,
        query: &ListOptions,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Vec<Self::Response>>>;
    fn get(
        &self,
        id: &str,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Self::Response>>;
    fn fetch(
        &self,
        name: &str,
        container: &Container,
        rulebase: Rulebase,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Option<Self::Response>>>;
    fn create(
        &self,
        req: &Self::Create,
        rulebase: Rulebase,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Self::Response>>;
    fn update(
        &self,
        id: &str,
        req: &Self::Update,
        rulebase: Rulebase,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Self::Response>>;
    fn delete(
        &self,
        id: &str,
        rulebase: Rulebase,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<()>>;
    fn move_rule(
        &self,
        id: &str,
        req: &RuleMoveRequest,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<()>>;
}

/// Resolve an existing rule by UUID (`get`) or exact name within `(container, rulebase)`.
pub async fn resolve_rule<C: RulebaseCrudClient>(
    client: &C,
    invocation: &Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
) -> Result<(C::Response, Option<Container>), CliError> {
    let container = if is_uuid(reference) && explicit_container.is_none() {
        None
    } else {
        resolve_container(explicit_container, client.scope(), default_folder)?
    };
    if is_uuid(reference) {
        let opts = read_options()?;
        let found = client
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
        return Ok((found, container));
    }
    let container = container.ok_or_else(|| {
        CliError::usage(format!(
            "A container is required when addressing a {} by name",
            client.resource_singular()
        ))
    })?;
    let opts = walk_options()?;
    let found = client
        .fetch(reference, &container, rulebase, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| {
            CliError::operational(format!(
                "Strata {} '{}' not found in {} (position={})",
                client.resource_singular(),
                reference,
                container_label(&container),
                rulebase.as_str()
            ))
        })?;
    Ok((found, Some(container)))
}

pub async fn run_rule_list<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    query: &ValidatedListQuery,
    format: Format,
) -> Result<(), CliError> {
    let container = resolve_container(explicit_container, client.scope(), default_folder)?
        .expect("scoped policy always yields Some");
    let sdk_query = query.to_sdk_options(Some(container.clone()), Some(rulebase));
    let items = if query.all {
        let opts = walk_options()?;
        client
            .list_all(&sdk_query, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
    } else {
        let opts = read_options()?;
        client
            .list_page(&sdk_query, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
            .data
    };
    render_list(
        &mut invocation.output,
        format,
        &format!("Strata Security — {}", client.title_plural()),
        &format!(
            "{} {} in {} (position={})",
            items.len(),
            client.resource_plural(),
            container_label(&container),
            rulebase.as_str()
        ),
        &items,
        client.columns(),
    )
}

pub async fn run_rule_get<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    format: Format,
) -> Result<(), CliError> {
    let (found, _) = resolve_rule(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
        rulebase,
    )
    .await?;
    render_item(
        &mut invocation.output,
        format,
        &format!("Strata Security — {}", client.resource_singular()),
        reference,
        &found,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_rule_create<C, F>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    overrides: &StrataOverridesArgs,
    format: Format,
    populate: F,
) -> Result<(), CliError>
where
    C: RulebaseCrudClient,
    F: FnOnce(&mut Map<String, Value>) -> Result<(), CliError>,
{
    let container = resolve_container(explicit_container, client.scope(), default_folder)?
        .expect("scoped policy always yields Some");
    let mut obj = match overrides.file.as_deref() {
        Some(path) => read_object_file(path)?,
        None => Map::new(),
    };
    apply_container_to_object(&mut obj, &container);
    populate(&mut obj)?;
    apply_overrides(
        &mut obj,
        &overrides.sets,
        &overrides.set_strings,
        &overrides.clears,
    )?;
    strip_id(&mut obj);
    let model: C::Create = serde_json::from_value(Value::Object(obj)).map_err(|err| {
        CliError::usage(format!(
            "Invalid {} create payload: {err}",
            client.resource_singular()
        ))
    })?;
    let opts = read_options()?;
    let created = client
        .create(&model, rulebase, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        &format!("Strata Security — {} created", client.resource_singular()),
        &format!("{} ({})", container_label(&container), rulebase.as_str()),
        &created,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_rule_update<C, F>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    overrides: &StrataOverridesArgs,
    format: Format,
    mutate: F,
) -> Result<(), CliError>
where
    C: RulebaseCrudClient,
    F: FnOnce(&mut Map<String, Value>) -> Result<(), CliError>,
{
    let (existing, container) = resolve_rule(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
        rulebase,
    )
    .await?;
    let mut obj = to_object(&existing)?;
    let id = require_id(&obj)?;
    if let Some(path) = overrides.file.as_deref() {
        let overlay = read_object_file(path)?;
        for (k, v) in overlay {
            obj.insert(k, v);
        }
    }
    if let Some(ref c) = container {
        apply_container_to_object(&mut obj, c);
    }
    mutate(&mut obj)?;
    apply_overrides(
        &mut obj,
        &overrides.sets,
        &overrides.set_strings,
        &overrides.clears,
    )?;
    obj.insert("id".into(), Value::String(id.clone()));
    let model: C::Update = serde_json::from_value(Value::Object(obj)).map_err(|err| {
        CliError::usage(format!(
            "Invalid {} update payload: {err}",
            client.resource_singular()
        ))
    })?;
    let opts = read_options()?;
    let updated = client
        .update(&id, &model, rulebase, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        &format!("Strata Security — {} updated", client.resource_singular()),
        &id,
        &updated,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_rule_delete<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    force: bool,
    format: Format,
) -> Result<(), CliError> {
    let (existing, _) = resolve_rule(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
        rulebase,
    )
    .await?;
    let obj = to_object(&existing)?;
    let id = require_id(&obj)?;
    let name = obj.get("name").and_then(Value::as_str).map(str::to_owned);
    if !force {
        let prompt = match &name {
            Some(n) => format!(
                "Delete Strata {} '{}' ({id}, position={})?",
                client.resource_singular(),
                n,
                rulebase.as_str()
            ),
            None => format!(
                "Delete Strata {} ({id}, position={})?",
                client.resource_singular(),
                rulebase.as_str()
            ),
        };
        if !write_common::confirm(invocation, &prompt)? {
            return Ok(());
        }
    }
    let opts = read_options()?;
    client
        .delete(&id, rulebase, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_deleted(
        &mut invocation.output,
        format,
        client.resource_singular(),
        &id,
        name.as_deref(),
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn run_rule_move<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    destination: MoveDestination,
    destination_rule: Option<&str>,
    format: Format,
) -> Result<(), CliError> {
    let (existing, resolved_container) = resolve_rule(
        client,
        invocation,
        reference,
        explicit_container.clone(),
        default_folder,
        rulebase,
    )
    .await?;
    let obj = to_object(&existing)?;
    let id = require_id(&obj)?;
    let name = obj.get("name").and_then(Value::as_str).map(str::to_owned);

    let dest_rule_id = match destination_rule {
        None => None,
        Some(target_ref) if is_uuid(target_ref) => Some(target_ref.to_owned()),
        Some(target_ref) => {
            let (target, _) = resolve_rule(
                client,
                invocation,
                target_ref,
                explicit_container.or(resolved_container),
                default_folder,
                rulebase,
            )
            .await?;
            let target_obj = to_object(&target)?;
            Some(require_id(&target_obj)?)
        }
    };

    let req = match (destination, dest_rule_id.as_deref()) {
        (MoveDestination::Top, None) => RuleMoveRequest::top(),
        (MoveDestination::Bottom, None) => RuleMoveRequest::bottom(),
        (MoveDestination::Before, Some(dest_id)) => RuleMoveRequest::before(dest_id)
            .map_err(|_| CliError::usage("Invalid --destination-rule identifier"))?,
        (MoveDestination::After, Some(dest_id)) => RuleMoveRequest::after(dest_id)
            .map_err(|_| CliError::usage("Invalid --destination-rule identifier"))?,
        _ => {
            return Err(CliError::usage(
                "Invalid combination of --destination and --destination-rule",
            ));
        }
    }
    .with_rulebase(rulebase);

    let opts = read_options()?;
    client
        .move_rule(&id, &req, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;

    let summary = json!({
        "moved": true,
        "resource": client.resource_singular(),
        "id": id,
        "name": name,
        "rulebase": rulebase.as_str(),
        "destination": destination.as_str(),
        "destination_rule": dest_rule_id,
    });
    render_item(
        &mut invocation.output,
        format,
        &format!("Strata Security — {} moved", client.resource_singular()),
        &id,
        &summary,
    )
}

pub async fn run_rule_backup<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    let container = resolve_container(explicit_container, client.scope(), default_folder)?
        .expect("scoped policy always yields Some");
    let opts = walk_options()?;
    let query = ListOptions::new().container(container).position(rulebase);
    let items = client
        .list_all(&query, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let values: Vec<Value> = items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize backup items"))?;
    let wrapper = client.resource_plural().replace('-', "_");
    let serialized = serialize_backup(&values, &wrapper, format)?;
    write_backup(
        &serialized,
        args.file.as_deref(),
        args.force,
        &mut invocation.output,
    )?;
    if let Some(ref path) = args.file {
        invocation.output.success(&format!(
            "Backed up {} {} item(s) ({}) to {path}",
            values.len(),
            client.resource_plural(),
            rulebase.as_str()
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn execute_rule_load<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    file: &str,
    dry_run: bool,
    on_conflict: OnConflict,
) -> Result<LoadReport, CliError> {
    let container = resolve_container(explicit_container, client.scope(), default_folder)?
        .expect("scoped policy always yields Some");
    let wrapper = client.resource_plural().replace('-', "_");
    let desired = parse_load_items(file, &wrapper)?;
    let opts = walk_options()?;
    let query = ListOptions::new()
        .container(container.clone())
        .position(rulebase);
    let existing = client
        .list_all(&query, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let mut existing_map: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for item in &existing {
        let obj = to_object(item)?;
        if let Some(name) = obj.get("name").and_then(Value::as_str) {
            existing_map.insert(name.to_owned(), obj);
        }
    }
    if on_conflict == OnConflict::Error {
        let conflicts: Vec<String> = desired
            .iter()
            .filter_map(|item| item.get("name").and_then(Value::as_str))
            .filter(|name| existing_map.contains_key(*name))
            .map(str::to_owned)
            .collect();
        if !conflicts.is_empty() {
            return Err(CliError::operational(format!(
                "Refusing to load: {} already exists in position={}: {} (re-run with --on-conflict skip or --on-conflict update)",
                client.resource_singular(),
                rulebase.as_str(),
                conflicts.join(", ")
            )));
        }
    }
    let mut report = LoadReport::new(client.resource_plural(), dry_run);
    for mut item in desired {
        apply_container_to_object(&mut item, &container);
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                CliError::usage(format!(
                    "Every {} item in --file must include a non-empty 'name'",
                    client.resource_singular()
                ))
            })?;
        if let Some(current) = existing_map.get(&name) {
            match on_conflict {
                OnConflict::Error => unreachable!("checked upfront"),
                OnConflict::Skip => {
                    let action = if dry_run {
                        LoadAction::WouldSkip
                    } else {
                        LoadAction::Skipped
                    };
                    report.record(
                        name,
                        action,
                        current.get("id").and_then(Value::as_str).map(str::to_owned),
                    );
                }
                OnConflict::Update => {
                    let id = require_id(current)?;
                    let mut merged = current.clone();
                    for (k, v) in item {
                        merged.insert(k, v);
                    }
                    apply_container_to_object(&mut merged, &container);
                    merged.insert("id".into(), Value::String(id.clone()));
                    let model: C::Update =
                        serde_json::from_value(Value::Object(merged)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid {} load update payload for '{name}': {err}",
                                client.resource_singular()
                            ))
                        })?;
                    if dry_run {
                        report.record(name, LoadAction::WouldUpdate, Some(id));
                    } else {
                        let wopts = read_options()?;
                        let updated = client
                            .update(&id, &model, rulebase, Some(&wopts))
                            .await
                            .map_err(|e| {
                                map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                            })?;
                        let updated_obj = to_object(&updated)?;
                        report.record(
                            name,
                            LoadAction::Updated,
                            updated_obj
                                .get("id")
                                .and_then(Value::as_str)
                                .map(str::to_owned),
                        );
                    }
                }
            }
        } else {
            strip_id(&mut item);
            let model: C::Create = serde_json::from_value(Value::Object(item)).map_err(|err| {
                CliError::usage(format!(
                    "Invalid {} load create payload for '{name}': {err}",
                    client.resource_singular()
                ))
            })?;
            if dry_run {
                report.record(name, LoadAction::WouldCreate, None);
            } else {
                let wopts = read_options()?;
                let created = client
                    .create(&model, rulebase, Some(&wopts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                    })?;
                let created_obj = to_object(&created)?;
                report.record(
                    name,
                    LoadAction::Created,
                    created_obj
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                );
            }
        }
    }
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_rule_load<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    rulebase: Rulebase,
    args: &StrataLoadArgs,
    on_conflict: OnConflict,
    format: Format,
) -> Result<(), CliError> {
    let report = execute_rule_load(
        client,
        invocation,
        explicit_container,
        default_folder,
        rulebase,
        &args.file,
        args.dry_run,
        on_conflict,
    )
    .await?;
    report.render(&mut invocation.output, format)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rulebase_defaults_to_pre_and_validates() {
        assert_eq!(parse_rulebase(None).unwrap(), Rulebase::Pre);
        assert_eq!(parse_rulebase(Some("pre")).unwrap(), Rulebase::Pre);
        assert_eq!(parse_rulebase(Some("POST")).unwrap(), Rulebase::Post);
        assert!(parse_rulebase(Some("middle")).is_err());
    }

    #[test]
    fn move_validation_enforces_destination_rule_rules() {
        assert!(validate_move_args("top", None).is_ok());
        assert!(validate_move_args("bottom", None).is_ok());
        assert!(validate_move_args("top", Some("r1")).is_err());
        assert!(validate_move_args("before", None).is_err());
        assert!(validate_move_args("after", Some("allow-web")).is_ok());
        assert!(validate_move_args("sideways", None).is_err());
    }
}
