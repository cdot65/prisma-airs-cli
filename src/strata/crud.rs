//! Generic CRUD, read-modify-write update, backup, and fail-closed bulk `load` helpers
//! shared across Strata Cloud Manager configuration resources (`docs/STRATA_CLI_DESIGN.md`).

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
use crate::strata::input::{apply_overrides, parse_list, read_object_file};
use crate::strata::render::{Column, render_deleted, render_item, render_list};
use crate::strata::{is_uuid, map_error, read_options, strip_id, walk_options};
use scm::strata::{Container, ListOptions, ListPage};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::future::Future;

/// Uniform CRUD contract for container-scoped Strata Cloud Manager object clients.
pub trait ScopedCrudClient {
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
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Option<Self::Response>>>;
    fn create(
        &self,
        req: &Self::Create,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Self::Response>>;
    fn update(
        &self,
        id: &str,
        req: &Self::Update,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<Self::Response>>;
    fn delete(
        &self,
        id: &str,
        opts: Option<&scm::RequestOptions>,
    ) -> impl Future<Output = scm::Result<()>>;
}

/// Resolve an existing resource by UUID (`get`) or exact name within `container` (`fetch`).
pub async fn resolve_scoped<C: ScopedCrudClient>(
    client: &C,
    invocation: &Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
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
        .fetch(reference, &container, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| {
            CliError::operational(format!(
                "Strata {} '{}' not found in {}",
                client.resource_singular(),
                reference,
                container_label(&container)
            ))
        })?;
    Ok((found, Some(container)))
}

pub async fn run_list<C: ScopedCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    query: &crate::strata::list_query::ValidatedListQuery,
    format: Format,
) -> Result<(), CliError> {
    let container = resolve_container(explicit_container, client.scope(), default_folder)?
        .expect("scoped policy always yields Some");
    let sdk_query = query.to_sdk_options(Some(container.clone()), None);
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
        &format!("Strata Objects — {}", client.title_plural()),
        &format!(
            "{} {} in {}",
            items.len(),
            client.resource_plural(),
            container_label(&container)
        ),
        &items,
        client.columns(),
    )
}

pub async fn run_get<C: ScopedCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    format: Format,
) -> Result<(), CliError> {
    let (found, _) = resolve_scoped(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
    )
    .await?;
    render_item(
        &mut invocation.output,
        format,
        &format!("Strata Objects — {}", client.resource_singular()),
        reference,
        &found,
    )
}

pub async fn run_create<C, F>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    overrides: &StrataOverridesArgs,
    format: Format,
    populate: F,
) -> Result<(), CliError>
where
    C: ScopedCrudClient,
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
        .create(&model, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        &format!("Strata Objects — {} created", client.resource_singular()),
        &container_label(&container),
        &created,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_update<C, F>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    overrides: &StrataOverridesArgs,
    format: Format,
    mutate: F,
) -> Result<(), CliError>
where
    C: ScopedCrudClient,
    F: FnOnce(&mut Map<String, Value>) -> Result<(), CliError>,
{
    let (existing, container) = resolve_scoped(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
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
        .update(&id, &model, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        &format!("Strata Objects — {} updated", client.resource_singular()),
        &id,
        &updated,
    )
}

pub async fn run_delete<C: ScopedCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    force: bool,
    format: Format,
) -> Result<(), CliError> {
    let (existing, _) = resolve_scoped(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
    )
    .await?;
    let obj = to_object(&existing)?;
    let id = require_id(&obj)?;
    let name = obj.get("name").and_then(Value::as_str).map(str::to_owned);
    if !force {
        let prompt = match &name {
            Some(n) => format!(
                "Delete Strata {} '{}' ({id})?",
                client.resource_singular(),
                n
            ),
            None => format!("Delete Strata {} ({id})?", client.resource_singular()),
        };
        if !write_common::confirm(invocation, &prompt)? {
            return Ok(());
        }
    }
    let opts = read_options()?;
    client
        .delete(&id, Some(&opts))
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

pub async fn run_backup<C: ScopedCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    let container = resolve_container(explicit_container, client.scope(), default_folder)?
        .expect("scoped policy always yields Some");
    let opts = walk_options()?;
    let query = ListOptions::new().container(container);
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
            "Backed up {} {} item(s) to {path}",
            values.len(),
            client.resource_plural()
        ));
    }
    Ok(())
}

pub async fn execute_load<C: ScopedCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    file: &str,
    dry_run: bool,
    on_conflict: OnConflict,
) -> Result<LoadReport, CliError> {
    let container = resolve_container(explicit_container, client.scope(), default_folder)?
        .expect("scoped policy always yields Some");
    let wrapper = client.resource_plural().replace('-', "_");
    let desired = parse_load_items(file, &wrapper)?;
    let opts = walk_options()?;
    let query = ListOptions::new().container(container.clone());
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
                "Refusing to load: {} already exists: {} (re-run with --on-conflict skip or --on-conflict update)",
                client.resource_singular(),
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
                        let updated =
                            client
                                .update(&id, &model, Some(&wopts))
                                .await
                                .map_err(|e| {
                                    map_error(
                                        invocation,
                                        &e,
                                        Operation::Write,
                                        SINGLE_REQUEST_BUDGET,
                                    )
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
                let created = client.create(&model, Some(&wopts)).await.map_err(|e| {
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

pub async fn run_load<C: ScopedCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    args: &StrataLoadArgs,
    on_conflict: OnConflict,
    format: Format,
) -> Result<(), CliError> {
    let report = execute_load(
        client,
        invocation,
        explicit_container,
        default_folder,
        &args.file,
        args.dry_run,
        on_conflict,
    )
    .await?;
    report.render(&mut invocation.output, format)
}

pub fn to_object<T: Serialize>(value: &T) -> Result<Map<String, Value>, CliError> {
    match serde_json::to_value(value)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize resource"))?
    {
        Value::Object(map) => Ok(map),
        _ => Err(CliError::operational(
            "AISEC_SDK_ERROR:Expected JSON object resource",
        )),
    }
}

pub fn require_id(item: &Map<String, Value>) -> Result<String, CliError> {
    item.get("id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| CliError::operational("Existing resource is missing an 'id' field"))
}

pub fn json_string_array(raw: &[String]) -> Value {
    Value::Array(parse_list(raw).into_iter().map(Value::String).collect())
}
