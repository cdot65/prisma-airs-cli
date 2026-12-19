//! Execution of `airs strata setup` (all 5 services: `devices`, `folders`, `labels`,
//! `snippets` including folder `associate`/`disassociate`, and `variables`).

use super::{StrataPlan, parse_bool_flag, validate_ref};
use crate::cli::{
    DeviceUpdateArgs, FolderCreateArgs, FolderUpdateArgs, LabelCreateArgs, LabelUpdateArgs,
    SetupCommand, SetupDevicesCommand, SetupFoldersCommand, SetupLabelsCommand,
    SetupSnippetsCommand, SetupVariablesCommand, SnippetCreateArgs, SnippetFolderArgs,
    SnippetUpdateArgs, StrataBackupArgs, StrataLoadArgs, StrataOverridesArgs, VariableCreateArgs,
    VariableUpdateArgs,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::bulk::{
    BulkFormat, LoadAction, LoadReport, OnConflict, parse_load_items, serialize_backup,
    write_backup,
};
use crate::strata::container::{
    ContainerScope, apply_container_to_object, container_label, resolve_container,
    validate_explicit_container,
};
use crate::strata::input::{apply_json_list_edits, apply_overrides, parse_list, read_object_file};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::render::{Column, render_deleted, render_item, render_list};
use crate::strata::{connect, is_uuid, map_error, read_options, strip_id, walk_options};
use scm::strata::Container;
use scm::strata::setup::models::{
    device::DeviceUpdateModel,
    folder::{FolderCreateModel, FolderResponseModel, FolderUpdateModel},
    label::{LabelCreateModel, LabelUpdateModel},
    snippet::{SnippetCreateModel, SnippetUpdateModel},
    variable::{VariableCreateModel, VariableUpdateModel},
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

pub enum SetupPlan {
    DevicesList(ValidatedListQuery, Option<Format>),
    DevicesGet(String, Option<Format>),
    DevicesUpdate(DeviceUpdateArgs, Option<bool>, Option<Format>),
    DevicesBackup(StrataBackupArgs, BulkFormat),

    FoldersList(ValidatedListQuery, Option<Format>),
    FoldersGet(String, Option<Format>),
    FoldersCreate(FolderCreateArgs, Option<bool>, Option<Format>),
    FoldersUpdate(FolderUpdateArgs, Option<bool>, Option<Format>),
    FoldersDelete(String, bool, Option<Format>),
    FoldersBackup(StrataBackupArgs, BulkFormat),
    FoldersLoad(StrataLoadArgs, OnConflict, Option<Format>),

    LabelsList(ValidatedListQuery, Option<Format>),
    LabelsGet(String, Option<Format>),
    LabelsCreate(LabelCreateArgs, Option<Format>),
    LabelsUpdate(LabelUpdateArgs, Option<Format>),
    LabelsDelete(String, bool, Option<Format>),
    LabelsBackup(StrataBackupArgs, BulkFormat),
    LabelsLoad(StrataLoadArgs, OnConflict, Option<Format>),

    SnippetsList(ValidatedListQuery, Option<Format>),
    SnippetsGet(String, Option<Format>),
    SnippetsCreate(SnippetCreateArgs, Option<bool>, Option<Format>),
    SnippetsUpdate(SnippetUpdateArgs, Option<bool>, Option<Format>),
    SnippetsDelete(String, bool, Option<Format>),
    SnippetsAssociate(SnippetFolderArgs, bool, Option<Format>),
    SnippetsBackup(StrataBackupArgs, BulkFormat),
    SnippetsLoad(StrataLoadArgs, OnConflict, Option<Format>),

    VariablesList(Option<Container>, ValidatedListQuery, Option<Format>),
    VariablesGet(String, Option<Container>, Option<Format>),
    VariablesCreate(Option<Container>, VariableCreateArgs, Option<Format>),
    VariablesUpdate(Option<Container>, VariableUpdateArgs, Option<Format>),
    VariablesDelete(String, Option<Container>, bool, Option<Format>),
    VariablesBackup(Option<Container>, StrataBackupArgs, BulkFormat),
    VariablesLoad(
        Option<Container>,
        StrataLoadArgs,
        OnConflict,
        Option<Format>,
    ),
}

pub fn plan(cmd: &SetupCommand, output: Option<Format>) -> Result<StrataPlan, CliError> {
    let inner = match cmd {
        SetupCommand::Devices(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "setup", "devices"])),
            Some(SetupDevicesCommand::List(args)) => {
                SetupPlan::DevicesList(ValidatedListQuery::parse(args)?, output)
            }
            Some(SetupDevicesCommand::Get(args)) => {
                SetupPlan::DevicesGet(validate_ref("device", &args.reference)?, output)
            }
            Some(SetupDevicesCommand::Update(args)) => {
                validate_ref("device", &args.reference)?;
                validate_clear_desc(args.description.is_some(), args.clear_description)?;
                let device_only = args
                    .device_only
                    .as_deref()
                    .map(|v| parse_bool_flag("--device-only", v))
                    .transpose()?;
                SetupPlan::DevicesUpdate((**args).clone(), device_only, output)
            }
            Some(SetupDevicesCommand::Backup(args)) => {
                let fmt = BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?;
                SetupPlan::DevicesBackup(args.clone(), fmt)
            }
        },
        SetupCommand::Folders(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "setup", "folders"])),
            Some(SetupFoldersCommand::List(args)) => {
                SetupPlan::FoldersList(ValidatedListQuery::parse(args)?, output)
            }
            Some(SetupFoldersCommand::Get(args)) => {
                SetupPlan::FoldersGet(validate_ref("folder", &args.reference)?, output)
            }
            Some(SetupFoldersCommand::Create(args)) => {
                let device_only = args
                    .device_only
                    .as_deref()
                    .map(|v| parse_bool_flag("--device-only", v))
                    .transpose()?;
                SetupPlan::FoldersCreate(args.clone(), device_only, output)
            }
            Some(SetupFoldersCommand::Update(args)) => {
                validate_ref("folder", &args.reference)?;
                validate_clear_desc(args.description.is_some(), args.clear_description)?;
                let device_only = args
                    .device_only
                    .as_deref()
                    .map(|v| parse_bool_flag("--device-only", v))
                    .transpose()?;
                SetupPlan::FoldersUpdate(args.clone(), device_only, output)
            }
            Some(SetupFoldersCommand::Delete(args)) => {
                let reference = validate_ref("folder", &args.reference)?;
                write_common::gate_on_terminals(args.force, "delete Strata folder")?;
                SetupPlan::FoldersDelete(reference, args.force, output)
            }
            Some(SetupFoldersCommand::Backup(args)) => {
                let fmt = BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?;
                SetupPlan::FoldersBackup(args.clone(), fmt)
            }
            Some(SetupFoldersCommand::Load(args)) => {
                let conflict = OnConflict::parse(args.on_conflict.as_deref())?;
                SetupPlan::FoldersLoad(args.clone(), conflict, output)
            }
        },
        SetupCommand::Labels(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "setup", "labels"])),
            Some(SetupLabelsCommand::List(args)) => {
                SetupPlan::LabelsList(ValidatedListQuery::parse(args)?, output)
            }
            Some(SetupLabelsCommand::Get(args)) => {
                SetupPlan::LabelsGet(validate_ref("label", &args.reference)?, output)
            }
            Some(SetupLabelsCommand::Create(args)) => SetupPlan::LabelsCreate(args.clone(), output),
            Some(SetupLabelsCommand::Update(args)) => {
                validate_ref("label", &args.reference)?;
                validate_clear_desc(args.description.is_some(), args.clear_description)?;
                SetupPlan::LabelsUpdate(args.clone(), output)
            }
            Some(SetupLabelsCommand::Delete(args)) => {
                let reference = validate_ref("label", &args.reference)?;
                write_common::gate_on_terminals(args.force, "delete Strata label")?;
                SetupPlan::LabelsDelete(reference, args.force, output)
            }
            Some(SetupLabelsCommand::Backup(args)) => {
                let fmt = BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?;
                SetupPlan::LabelsBackup(args.clone(), fmt)
            }
            Some(SetupLabelsCommand::Load(args)) => {
                let conflict = OnConflict::parse(args.on_conflict.as_deref())?;
                SetupPlan::LabelsLoad(args.clone(), conflict, output)
            }
        },
        SetupCommand::Snippets(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "setup", "snippets"])),
            Some(SetupSnippetsCommand::List(args)) => {
                SetupPlan::SnippetsList(ValidatedListQuery::parse(args)?, output)
            }
            Some(SetupSnippetsCommand::Get(args)) => {
                SetupPlan::SnippetsGet(validate_ref("snippet", &args.reference)?, output)
            }
            Some(SetupSnippetsCommand::Create(args)) => {
                let enable_prefix = args
                    .enable_prefix
                    .as_deref()
                    .map(|v| parse_bool_flag("--enable-prefix", v))
                    .transpose()?;
                SetupPlan::SnippetsCreate(args.clone(), enable_prefix, output)
            }
            Some(SetupSnippetsCommand::Update(args)) => {
                validate_ref("snippet", &args.reference)?;
                validate_clear_desc(args.description.is_some(), args.clear_description)?;
                let enable_prefix = args
                    .enable_prefix
                    .as_deref()
                    .map(|v| parse_bool_flag("--enable-prefix", v))
                    .transpose()?;
                SetupPlan::SnippetsUpdate(args.clone(), enable_prefix, output)
            }
            Some(SetupSnippetsCommand::Delete(args)) => {
                let reference = validate_ref("snippet", &args.reference)?;
                write_common::gate_on_terminals(args.force, "delete Strata snippet")?;
                SetupPlan::SnippetsDelete(reference, args.force, output)
            }
            Some(SetupSnippetsCommand::Associate(args)) => {
                validate_ref("snippet", &args.snippet)?;
                validate_ref("folder", &args.folder)?;
                SetupPlan::SnippetsAssociate(args.clone(), true, output)
            }
            Some(SetupSnippetsCommand::Disassociate(args)) => {
                validate_ref("snippet", &args.snippet)?;
                validate_ref("folder", &args.folder)?;
                SetupPlan::SnippetsAssociate(args.clone(), false, output)
            }
            Some(SetupSnippetsCommand::Backup(args)) => {
                let fmt = BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?;
                SetupPlan::SnippetsBackup(args.clone(), fmt)
            }
            Some(SetupSnippetsCommand::Load(args)) => {
                let conflict = OnConflict::parse(args.on_conflict.as_deref())?;
                SetupPlan::SnippetsLoad(args.clone(), conflict, output)
            }
        },
        SetupCommand::Variables(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "setup", "variables"])),
            Some(SetupVariablesCommand::List(args)) => {
                let container = validate_explicit_container(
                    &args.container,
                    ContainerScope::FolderSnippetDevice,
                )?;
                SetupPlan::VariablesList(container, ValidatedListQuery::parse(&args.list)?, output)
            }
            Some(SetupVariablesCommand::Get(args)) => {
                let reference = validate_ref("variable", &args.reference)?;
                let container = validate_explicit_container(
                    &args.container,
                    ContainerScope::FolderSnippetDevice,
                )?;
                SetupPlan::VariablesGet(reference, container, output)
            }
            Some(SetupVariablesCommand::Create(args)) => {
                let container = validate_explicit_container(
                    &args.container,
                    ContainerScope::FolderSnippetDevice,
                )?;
                SetupPlan::VariablesCreate(container, args.clone(), output)
            }
            Some(SetupVariablesCommand::Update(args)) => {
                validate_ref("variable", &args.reference)?;
                validate_clear_desc(args.description.is_some(), args.clear_description)?;
                let container = validate_explicit_container(
                    &args.container,
                    ContainerScope::FolderSnippetDevice,
                )?;
                SetupPlan::VariablesUpdate(container, args.clone(), output)
            }
            Some(SetupVariablesCommand::Delete(args)) => {
                let reference = validate_ref("variable", &args.reference)?;
                let container = validate_explicit_container(
                    &args.container,
                    ContainerScope::FolderSnippetDevice,
                )?;
                write_common::gate_on_terminals(args.force, "delete Strata variable")?;
                SetupPlan::VariablesDelete(reference, container, args.force, output)
            }
            Some(SetupVariablesCommand::Backup(args)) => {
                let container = validate_explicit_container(
                    &args.container,
                    ContainerScope::FolderSnippetDevice,
                )?;
                let fmt = BulkFormat::resolve(
                    args.backup.format.as_deref(),
                    args.backup.file.as_deref(),
                )?;
                SetupPlan::VariablesBackup(container, args.backup.clone(), fmt)
            }
            Some(SetupVariablesCommand::Load(args)) => {
                let container = validate_explicit_container(
                    &args.container,
                    ContainerScope::FolderSnippetDevice,
                )?;
                let conflict = OnConflict::parse(args.load.on_conflict.as_deref())?;
                SetupPlan::VariablesLoad(container, args.load.clone(), conflict, output)
            }
        },
    };
    Ok(StrataPlan::Setup(Box::new(inner)))
}

fn validate_clear_desc(has_desc: bool, clear_desc: bool) -> Result<(), CliError> {
    if has_desc && clear_desc {
        return Err(CliError::usage(
            "--description and --clear-description are mutually exclusive",
        ));
    }
    Ok(())
}

pub async fn run(invocation: &mut Invocation, plan: SetupPlan) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let default_folder = conn.config.effective_str("strataDefaultFolder");
    let default_output = conn.config.default_output();

    match plan {
        // --- DEVICES ---
        SetupPlan::DevicesList(query, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                conn.clients
                    .strata
                    .devices()
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                conn.clients
                    .strata
                    .devices()
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                format,
                "Strata Setup — Devices",
                &format!("{} device(s)", items.len()),
                &items,
                &[
                    Column::new("ID", "id"),
                    Column::new("Name", "name"),
                    Column::new("Serial", "serialNumber"),
                    Column::new("Folder", "folder"),
                    Column::new("Model", "model"),
                    Column::new("Connected", "isConnected"),
                ],
            )
        }
        SetupPlan::DevicesGet(reference, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let item = resolve_device(invocation, &conn.clients.strata, &reference).await?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Device",
                &reference,
                &item,
            )
        }
        SetupPlan::DevicesUpdate(args, device_only, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let existing =
                resolve_device(invocation, &conn.clients.strata, &args.reference).await?;
            let mut obj = to_object(&existing)?;
            let id = existing.id.clone();
            merge_file(&mut obj, &args.overrides)?;
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            } else if args.clear_description {
                obj.remove("description");
            }
            if let Some(ref v) = args.display_name {
                obj.insert("displayName".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.folder {
                obj.insert("folder".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.hostname {
                obj.insert("hostname".into(), Value::String(v.clone()));
            }
            if let Some(v) = device_only {
                obj.insert("device_only".into(), Value::Bool(v));
            }
            apply_json_list_edits(
                &mut obj,
                "labels",
                &args.labels,
                &args.add_labels,
                &args.remove_labels,
                args.clear_labels,
                "label",
            )?;
            apply_json_list_edits(
                &mut obj,
                "snippets",
                &args.snippets,
                &args.add_snippets,
                &args.remove_snippets,
                args.clear_snippets,
                "snippet",
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("id".into(), Value::String(id.clone()));
            let model: DeviceUpdateModel = from_object(obj, "device update")?;
            let opts = read_options()?;
            let updated = conn
                .clients
                .strata
                .devices()
                .update(&id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Device updated",
                &id,
                &updated,
            )
        }
        SetupPlan::DevicesBackup(args, format) => {
            let opts = walk_options()?;
            let items = conn
                .clients
                .strata
                .devices()
                .list_all(&Default::default(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            backup_items(invocation, &items, "devices", &args, format)
        }

        // --- FOLDERS ---
        SetupPlan::FoldersList(query, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                conn.clients
                    .strata
                    .folders()
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                conn.clients
                    .strata
                    .folders()
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                format,
                "Strata Setup — Folders",
                &format!("{} folder(s)", items.len()),
                &items,
                &[
                    Column::new("ID", "id"),
                    Column::new("Name", "name"),
                    Column::new("Parent", "parent"),
                    Column::new("Type", "type"),
                    Column::new("Snippets", "snippets"),
                    Column::new("Description", "description"),
                ],
            )
        }
        SetupPlan::FoldersGet(reference, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let item = resolve_folder(invocation, &conn.clients.strata, &reference).await?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Folder",
                &item.name,
                &item,
            )
        }
        SetupPlan::FoldersCreate(args, device_only, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let mut obj = base_object(&args.overrides)?;
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.parent {
                obj.insert("parent".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.display_name {
                obj.insert("display_name".into(), Value::String(v.clone()));
            }
            if !args.labels.is_empty() {
                obj.insert("labels".into(), json_string_array(&args.labels));
            }
            if !args.snippets.is_empty() {
                obj.insert("snippets".into(), json_string_array(&args.snippets));
            }
            if let Some(ref v) = args.folder_type {
                obj.insert("type".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.model {
                obj.insert("model".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.serial_number {
                obj.insert("serial_number".into(), Value::String(v.clone()));
            }
            if let Some(v) = device_only {
                obj.insert("device_only".into(), Value::Bool(v));
            }
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            strip_id(&mut obj);
            let model: FolderCreateModel =
                from_object(obj, "folder create (--name and --parent are required)")?;
            let opts = read_options()?;
            let created = conn
                .clients
                .strata
                .folders()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Folder created",
                &created.name,
                &created,
            )
        }
        SetupPlan::FoldersUpdate(args, device_only, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let existing =
                resolve_folder(invocation, &conn.clients.strata, &args.reference).await?;
            let mut obj = to_object(&existing)?;
            let id = existing.id.clone();
            merge_file(&mut obj, &args.overrides)?;
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.parent {
                obj.insert("parent".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            } else if args.clear_description {
                obj.remove("description");
            }
            if let Some(ref v) = args.display_name {
                obj.insert("display_name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.folder_type {
                obj.insert("type".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.model {
                obj.insert("model".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.serial_number {
                obj.insert("serial_number".into(), Value::String(v.clone()));
            }
            if let Some(v) = device_only {
                obj.insert("device_only".into(), Value::Bool(v));
            }
            apply_json_list_edits(
                &mut obj,
                "labels",
                &args.labels,
                &args.add_labels,
                &args.remove_labels,
                args.clear_labels,
                "label",
            )?;
            apply_json_list_edits(
                &mut obj,
                "snippets",
                &args.snippets,
                &args.add_snippets,
                &args.remove_snippets,
                args.clear_snippets,
                "snippet",
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("id".into(), Value::String(id.clone()));
            let model: FolderUpdateModel = from_object(obj, "folder update")?;
            let opts = read_options()?;
            let updated = conn
                .clients
                .strata
                .folders()
                .update(&id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Folder updated",
                &updated.name,
                &updated,
            )
        }
        SetupPlan::FoldersDelete(reference, force, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let existing = resolve_folder(invocation, &conn.clients.strata, &reference).await?;
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!(
                        "Delete Strata folder '{}' ({})?",
                        existing.name, existing.id
                    ),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            conn.clients
                .strata
                .folders()
                .delete(&existing.id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "folder",
                &existing.id,
                Some(&existing.name),
            );
            Ok(())
        }
        SetupPlan::FoldersBackup(args, format) => {
            let opts = walk_options()?;
            let items = conn
                .clients
                .strata
                .folders()
                .list_all(&Default::default(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            backup_items(invocation, &items, "folders", &args, format)
        }
        SetupPlan::FoldersLoad(args, on_conflict, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let desired = parse_load_items(&args.file, "folders")?;
            let opts = walk_options()?;
            let existing = conn
                .clients
                .strata
                .folders()
                .list_all(&Default::default(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let existing_map = index_by_name(&existing)?;
            check_load_conflicts(&desired, &existing_map, on_conflict, "folder")?;
            let mut report = LoadReport::new("folders", args.dry_run);
            for mut item in desired {
                let name = require_item_name(&item, "folder")?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!("checked upfront"),
                        OnConflict::Skip => {
                            let action = if args.dry_run {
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
                            merged.insert("id".into(), Value::String(id.clone()));
                            let model: FolderUpdateModel =
                                from_object(merged, "folder load update")?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, Some(id));
                            } else {
                                let wopts = read_options()?;
                                let updated = conn
                                    .clients
                                    .strata
                                    .folders()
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
                                report.record(updated.name, LoadAction::Updated, Some(updated.id));
                            }
                        }
                    }
                } else {
                    strip_id(&mut item);
                    let model: FolderCreateModel = from_object(item, "folder load create")?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        let created = conn
                            .clients
                            .strata
                            .folders()
                            .create(&model, Some(&wopts))
                            .await
                            .map_err(|e| {
                                map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                            })?;
                        report.record(created.name, LoadAction::Created, Some(created.id));
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }

        // --- LABELS ---
        SetupPlan::LabelsList(query, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                conn.clients
                    .strata
                    .labels()
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                conn.clients
                    .strata
                    .labels()
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                format,
                "Strata Setup — Labels",
                &format!("{} label(s)", items.len()),
                &items,
                &[
                    Column::new("ID", "id"),
                    Column::new("Name", "name"),
                    Column::new("Description", "description"),
                ],
            )
        }
        SetupPlan::LabelsGet(reference, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let item = resolve_label(invocation, &conn.clients.strata, &reference).await?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Label",
                &item.name,
                &item,
            )
        }
        SetupPlan::LabelsCreate(args, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let mut obj = base_object(&args.overrides)?;
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            }
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            strip_id(&mut obj);
            let model: LabelCreateModel = from_object(obj, "label create (--name is required)")?;
            let opts = read_options()?;
            let created = conn
                .clients
                .strata
                .labels()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Label created",
                &created.name,
                &created,
            )
        }
        SetupPlan::LabelsUpdate(args, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let existing = resolve_label(invocation, &conn.clients.strata, &args.reference).await?;
            let mut obj = to_object(&existing)?;
            let id = existing.id.clone();
            merge_file(&mut obj, &args.overrides)?;
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            } else if args.clear_description {
                obj.remove("description");
            }
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("id".into(), Value::String(id.clone()));
            let model: LabelUpdateModel = from_object(obj, "label update")?;
            let opts = read_options()?;
            let updated = conn
                .clients
                .strata
                .labels()
                .update(&id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Label updated",
                &updated.name,
                &updated,
            )
        }
        SetupPlan::LabelsDelete(reference, force, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let existing = resolve_label(invocation, &conn.clients.strata, &reference).await?;
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!("Delete Strata label '{}' ({})?", existing.name, existing.id),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            conn.clients
                .strata
                .labels()
                .delete(&existing.id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "label",
                &existing.id,
                Some(&existing.name),
            );
            Ok(())
        }
        SetupPlan::LabelsBackup(args, format) => {
            let opts = walk_options()?;
            let items = conn
                .clients
                .strata
                .labels()
                .list_all(&Default::default(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            backup_items(invocation, &items, "labels", &args, format)
        }
        SetupPlan::LabelsLoad(args, on_conflict, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let desired = parse_load_items(&args.file, "labels")?;
            let opts = walk_options()?;
            let existing = conn
                .clients
                .strata
                .labels()
                .list_all(&Default::default(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let existing_map = index_by_name(&existing)?;
            check_load_conflicts(&desired, &existing_map, on_conflict, "label")?;
            let mut report = LoadReport::new("labels", args.dry_run);
            for mut item in desired {
                let name = require_item_name(&item, "label")?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!("checked upfront"),
                        OnConflict::Skip => {
                            let action = if args.dry_run {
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
                            merged.insert("id".into(), Value::String(id.clone()));
                            let model: LabelUpdateModel = from_object(merged, "label load update")?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, Some(id));
                            } else {
                                let wopts = read_options()?;
                                let updated = conn
                                    .clients
                                    .strata
                                    .labels()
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
                                report.record(updated.name, LoadAction::Updated, Some(updated.id));
                            }
                        }
                    }
                } else {
                    strip_id(&mut item);
                    let model: LabelCreateModel = from_object(item, "label load create")?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        let created = conn
                            .clients
                            .strata
                            .labels()
                            .create(&model, Some(&wopts))
                            .await
                            .map_err(|e| {
                                map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                            })?;
                        report.record(created.name, LoadAction::Created, Some(created.id));
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }

        // --- SNIPPETS ---
        SetupPlan::SnippetsList(query, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                conn.clients
                    .strata
                    .snippets()
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                conn.clients
                    .strata
                    .snippets()
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                format,
                "Strata Setup — Snippets",
                &format!("{} snippet(s)", items.len()),
                &items,
                &[
                    Column::new("ID", "id"),
                    Column::new("Name", "name"),
                    Column::new("Type", "type"),
                    Column::new("Labels", "labels"),
                    Column::new("Description", "description"),
                ],
            )
        }
        SetupPlan::SnippetsGet(reference, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let item = resolve_snippet(invocation, &conn.clients.strata, &reference).await?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Snippet",
                &item.name,
                &item,
            )
        }
        SetupPlan::SnippetsCreate(args, enable_prefix, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let mut obj = base_object(&args.overrides)?;
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            }
            if !args.labels.is_empty() {
                obj.insert("labels".into(), json_string_array(&args.labels));
            }
            if let Some(v) = enable_prefix {
                obj.insert("enable_prefix".into(), Value::Bool(v));
            }
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            strip_id(&mut obj);
            let model: SnippetCreateModel =
                from_object(obj, "snippet create (--name is required)")?;
            let opts = read_options()?;
            let created = conn
                .clients
                .strata
                .snippets()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Snippet created",
                &created.name,
                &created,
            )
        }
        SetupPlan::SnippetsUpdate(args, enable_prefix, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let existing =
                resolve_snippet(invocation, &conn.clients.strata, &args.reference).await?;
            let mut obj = to_object(&existing)?;
            let id = existing.id.clone();
            merge_file(&mut obj, &args.overrides)?;
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            } else if args.clear_description {
                obj.remove("description");
            }
            if let Some(v) = enable_prefix {
                obj.insert("enable_prefix".into(), Value::Bool(v));
            }
            apply_json_list_edits(
                &mut obj,
                "labels",
                &args.labels,
                &args.add_labels,
                &args.remove_labels,
                args.clear_labels,
                "label",
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("id".into(), Value::String(id.clone()));
            let model: SnippetUpdateModel = from_object(obj, "snippet update")?;
            let opts = read_options()?;
            let updated = conn
                .clients
                .strata
                .snippets()
                .update(&id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Snippet updated",
                &updated.name,
                &updated,
            )
        }
        SetupPlan::SnippetsDelete(reference, force, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let existing = resolve_snippet(invocation, &conn.clients.strata, &reference).await?;
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!(
                        "Delete Strata snippet '{}' ({})?",
                        existing.name, existing.id
                    ),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            conn.clients
                .strata
                .snippets()
                .delete(&existing.id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "snippet",
                &existing.id,
                Some(&existing.name),
            );
            Ok(())
        }
        SetupPlan::SnippetsAssociate(args, associate, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let snippet = resolve_snippet(invocation, &conn.clients.strata, &args.snippet).await?;
            let folder = resolve_folder(invocation, &conn.clients.strata, &args.folder).await?;
            let mut obj = to_object(&folder)?;
            if associate {
                apply_json_list_edits(
                    &mut obj,
                    "snippets",
                    &[],
                    std::slice::from_ref(&snippet.name),
                    &[],
                    false,
                    "snippet",
                )?;
            } else {
                apply_json_list_edits(
                    &mut obj,
                    "snippets",
                    &[],
                    &[],
                    std::slice::from_ref(&snippet.name),
                    false,
                    "snippet",
                )?;
            }
            obj.insert("id".into(), Value::String(folder.id.clone()));
            let model: FolderUpdateModel = from_object(obj, "folder snippet association")?;
            let opts = read_options()?;
            let updated = conn
                .clients
                .strata
                .folders()
                .update(&folder.id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            let title = if associate {
                "Strata Setup — Snippet associated"
            } else {
                "Strata Setup — Snippet disassociated"
            };
            render_item(
                &mut invocation.output,
                format,
                title,
                &format!("snippet '{}' ↔ folder '{}'", snippet.name, updated.name),
                &updated,
            )
        }
        SetupPlan::SnippetsBackup(args, format) => {
            let opts = walk_options()?;
            let items = conn
                .clients
                .strata
                .snippets()
                .list_all(&Default::default(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            backup_items(invocation, &items, "snippets", &args, format)
        }
        SetupPlan::SnippetsLoad(args, on_conflict, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let desired = parse_load_items(&args.file, "snippets")?;
            let opts = walk_options()?;
            let existing = conn
                .clients
                .strata
                .snippets()
                .list_all(&Default::default(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let existing_map = index_by_name(&existing)?;
            check_load_conflicts(&desired, &existing_map, on_conflict, "snippet")?;
            let mut report = LoadReport::new("snippets", args.dry_run);
            for mut item in desired {
                let name = require_item_name(&item, "snippet")?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!("checked upfront"),
                        OnConflict::Skip => {
                            let action = if args.dry_run {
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
                            merged.insert("id".into(), Value::String(id.clone()));
                            let model: SnippetUpdateModel =
                                from_object(merged, "snippet load update")?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, Some(id));
                            } else {
                                let wopts = read_options()?;
                                let updated = conn
                                    .clients
                                    .strata
                                    .snippets()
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
                                report.record(updated.name, LoadAction::Updated, Some(updated.id));
                            }
                        }
                    }
                } else {
                    strip_id(&mut item);
                    let model: SnippetCreateModel = from_object(item, "snippet load create")?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        let created = conn
                            .clients
                            .strata
                            .snippets()
                            .create(&model, Some(&wopts))
                            .await
                            .map_err(|e| {
                                map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                            })?;
                        report.record(created.name, LoadAction::Created, Some(created.id));
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }

        // --- VARIABLES (container-scoped) ---
        SetupPlan::VariablesList(explicit_container, query, explicit) => {
            let container = resolve_container(
                explicit_container,
                ContainerScope::FolderSnippetDevice,
                default_folder,
            )?
            .expect("scoped policy always yields Some");
            let format = output::resolve_tenant_default(explicit, default_output);
            let sdk_query = query.to_sdk_options(Some(container.clone()), None);
            let items = if query.all {
                let opts = walk_options()?;
                conn.clients
                    .strata
                    .variables()
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                conn.clients
                    .strata
                    .variables()
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                format,
                "Strata Setup — Variables",
                &format!(
                    "{} variable(s) in {}",
                    items.len(),
                    container_label(&container)
                ),
                &items,
                &[
                    Column::new("ID", "id"),
                    Column::new("Name", "name"),
                    Column::new("Type", "type"),
                    Column::new("Value", "value"),
                    Column::new("Description", "description"),
                ],
            )
        }
        SetupPlan::VariablesGet(reference, explicit_container, explicit) => {
            let format = output::resolve_tenant_default(explicit, default_output);
            let container = if is_uuid(&reference) && explicit_container.is_none() {
                None
            } else {
                resolve_container(
                    explicit_container,
                    ContainerScope::FolderSnippetDevice,
                    default_folder,
                )?
            };
            let item = resolve_variable(
                invocation,
                &conn.clients.strata,
                &reference,
                container.as_ref(),
            )
            .await?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Variable",
                &item.name,
                &item,
            )
        }
        SetupPlan::VariablesCreate(explicit_container, args, explicit) => {
            let container = resolve_container(
                explicit_container,
                ContainerScope::FolderSnippetDevice,
                default_folder,
            )?
            .expect("scoped policy always yields Some");
            let format = explicit.unwrap_or(Format::Pretty);
            let mut obj = base_object(&args.overrides)?;
            apply_container_to_object(&mut obj, &container);
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.var_type {
                obj.insert("type".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.value {
                obj.insert("value".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            }
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            strip_id(&mut obj);
            let model: VariableCreateModel = from_object(
                obj,
                "variable create (--name, --type, and --value are required)",
            )?;
            let opts = read_options()?;
            let created = conn
                .clients
                .strata
                .variables()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Variable created",
                &created.name,
                &created,
            )
        }
        SetupPlan::VariablesUpdate(explicit_container, args, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let container = if is_uuid(&args.reference) && explicit_container.is_none() {
                None
            } else {
                resolve_container(
                    explicit_container,
                    ContainerScope::FolderSnippetDevice,
                    default_folder,
                )?
            };
            let existing = resolve_variable(
                invocation,
                &conn.clients.strata,
                &args.reference,
                container.as_ref(),
            )
            .await?;
            let mut obj = to_object(&existing)?;
            let id = existing.id.clone();
            merge_file(&mut obj, &args.overrides)?;
            if let Some(ref container) = container {
                apply_container_to_object(&mut obj, container);
            }
            if let Some(ref v) = args.name {
                obj.insert("name".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.var_type {
                obj.insert("type".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.value {
                obj.insert("value".into(), Value::String(v.clone()));
            }
            if let Some(ref v) = args.description {
                obj.insert("description".into(), Value::String(v.clone()));
            } else if args.clear_description {
                obj.remove("description");
            }
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("id".into(), Value::String(id.clone()));
            let model: VariableUpdateModel = from_object(obj, "variable update")?;
            let opts = read_options()?;
            let updated = conn
                .clients
                .strata
                .variables()
                .update(&id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Setup — Variable updated",
                &updated.name,
                &updated,
            )
        }
        SetupPlan::VariablesDelete(reference, explicit_container, force, explicit) => {
            let format = explicit.unwrap_or(Format::Pretty);
            let container = if is_uuid(&reference) && explicit_container.is_none() {
                None
            } else {
                resolve_container(
                    explicit_container,
                    ContainerScope::FolderSnippetDevice,
                    default_folder,
                )?
            };
            let existing = resolve_variable(
                invocation,
                &conn.clients.strata,
                &reference,
                container.as_ref(),
            )
            .await?;
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!(
                        "Delete Strata variable '{}' ({})?",
                        existing.name, existing.id
                    ),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            conn.clients
                .strata
                .variables()
                .delete(&existing.id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "variable",
                &existing.id,
                Some(&existing.name),
            );
            Ok(())
        }
        SetupPlan::VariablesBackup(explicit_container, args, format) => {
            let container = resolve_container(
                explicit_container,
                ContainerScope::FolderSnippetDevice,
                default_folder,
            )?
            .expect("scoped policy always yields Some");
            let opts = walk_options()?;
            let query = scm::strata::ListOptions::new().container(container);
            let items = conn
                .clients
                .strata
                .variables()
                .list_all(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            backup_items(invocation, &items, "variables", &args, format)
        }
        SetupPlan::VariablesLoad(explicit_container, args, on_conflict, explicit) => {
            let container = resolve_container(
                explicit_container,
                ContainerScope::FolderSnippetDevice,
                default_folder,
            )?
            .expect("scoped policy always yields Some");
            let format = explicit.unwrap_or(Format::Pretty);
            let desired = parse_load_items(&args.file, "variables")?;
            let opts = walk_options()?;
            let query = scm::strata::ListOptions::new().container(container.clone());
            let existing = conn
                .clients
                .strata
                .variables()
                .list_all(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let existing_map = index_by_name(&existing)?;
            check_load_conflicts(&desired, &existing_map, on_conflict, "variable")?;
            let mut report = LoadReport::new("variables", args.dry_run);
            for mut item in desired {
                apply_container_to_object(&mut item, &container);
                let name = require_item_name(&item, "variable")?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!("checked upfront"),
                        OnConflict::Skip => {
                            let action = if args.dry_run {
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
                            let model: VariableUpdateModel =
                                from_object(merged, "variable load update")?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, Some(id));
                            } else {
                                let wopts = read_options()?;
                                let updated = conn
                                    .clients
                                    .strata
                                    .variables()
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
                                report.record(updated.name, LoadAction::Updated, Some(updated.id));
                            }
                        }
                    }
                } else {
                    strip_id(&mut item);
                    let model: VariableCreateModel = from_object(item, "variable load create")?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        let created = conn
                            .clients
                            .strata
                            .variables()
                            .create(&model, Some(&wopts))
                            .await
                            .map_err(|e| {
                                map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                            })?;
                        report.record(created.name, LoadAction::Created, Some(created.id));
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }
    }
}

// ---------------------------------------------------------------------------
// Resolution & JSON helpers
// ---------------------------------------------------------------------------

async fn resolve_device(
    invocation: &Invocation,
    strata: &scm::strata::StrataClient,
    reference: &str,
) -> Result<scm::strata::setup::models::device::DeviceResponseModel, CliError> {
    if is_uuid(reference) || reference.bytes().all(|b| b.is_ascii_digit()) {
        let opts = read_options()?;
        if let Ok(found) = strata.devices().get(reference, Some(&opts)).await {
            return Ok(found);
        }
    }
    let opts = walk_options()?;
    strata
        .devices()
        .fetch(reference, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| CliError::operational(format!("Strata device '{reference}' not found")))
}

async fn resolve_folder(
    invocation: &Invocation,
    strata: &scm::strata::StrataClient,
    reference: &str,
) -> Result<FolderResponseModel, CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        return strata
            .folders()
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET));
    }
    let opts = walk_options()?;
    strata
        .folders()
        .fetch(reference, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| CliError::operational(format!("Strata folder '{reference}' not found")))
}

async fn resolve_label(
    invocation: &Invocation,
    strata: &scm::strata::StrataClient,
    reference: &str,
) -> Result<scm::strata::setup::models::label::LabelResponseModel, CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        return strata
            .labels()
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET));
    }
    let opts = walk_options()?;
    strata
        .labels()
        .fetch(reference, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| CliError::operational(format!("Strata label '{reference}' not found")))
}

async fn resolve_snippet(
    invocation: &Invocation,
    strata: &scm::strata::StrataClient,
    reference: &str,
) -> Result<scm::strata::setup::models::snippet::SnippetResponseModel, CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        return strata
            .snippets()
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET));
    }
    let opts = walk_options()?;
    strata
        .snippets()
        .fetch(reference, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| CliError::operational(format!("Strata snippet '{reference}' not found")))
}

async fn resolve_variable(
    invocation: &Invocation,
    strata: &scm::strata::StrataClient,
    reference: &str,
    container: Option<&Container>,
) -> Result<scm::strata::setup::models::variable::VariableResponseModel, CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        return strata
            .variables()
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET));
    }
    let container = container.ok_or_else(|| {
        CliError::usage(
            "A container (--folder, --snippet, or --device) is required when addressing a variable by name",
        )
    })?;
    let opts = walk_options()?;
    strata
        .variables()
        .fetch(reference, container, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| {
            CliError::operational(format!(
                "Strata variable '{reference}' not found in {}",
                container_label(container)
            ))
        })
}

fn base_object(overrides: &StrataOverridesArgs) -> Result<Map<String, Value>, CliError> {
    match overrides.file.as_deref() {
        Some(path) => read_object_file(path),
        None => Ok(Map::new()),
    }
}

fn merge_file(
    target: &mut Map<String, Value>,
    overrides: &StrataOverridesArgs,
) -> Result<(), CliError> {
    if let Some(path) = overrides.file.as_deref() {
        let overlay = read_object_file(path)?;
        for (k, v) in overlay {
            target.insert(k, v);
        }
    }
    Ok(())
}

fn to_object<T: Serialize>(value: &T) -> Result<Map<String, Value>, CliError> {
    match serde_json::to_value(value)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize resource"))?
    {
        Value::Object(map) => Ok(map),
        _ => Err(CliError::operational(
            "AISEC_SDK_ERROR:Expected JSON object resource",
        )),
    }
}

fn from_object<T: DeserializeOwned>(map: Map<String, Value>, context: &str) -> Result<T, CliError> {
    serde_json::from_value(Value::Object(map))
        .map_err(|err| CliError::usage(format!("Invalid {context}: {err}")))
}

fn json_string_array(raw: &[String]) -> Value {
    Value::Array(parse_list(raw).into_iter().map(Value::String).collect())
}

fn backup_items<T: Serialize>(
    invocation: &mut Invocation,
    items: &[T],
    wrapper_key: &str,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    let values: Vec<Value> = items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize backup items"))?;
    let serialized = serialize_backup(&values, wrapper_key, format)?;
    write_backup(
        &serialized,
        args.file.as_deref(),
        args.force,
        &mut invocation.output,
    )?;
    if let Some(ref path) = args.file {
        invocation.output.success(&format!(
            "Backed up {} {wrapper_key} item(s) to {path}",
            values.len()
        ));
    }
    Ok(())
}

fn index_by_name<T: Serialize>(
    items: &[T],
) -> Result<std::collections::BTreeMap<String, Map<String, Value>>, CliError> {
    let mut map = std::collections::BTreeMap::new();
    for item in items {
        let obj = to_object(item)?;
        if let Some(name) = obj.get("name").and_then(Value::as_str) {
            map.insert(name.to_owned(), obj);
        }
    }
    Ok(map)
}

fn require_item_name(item: &Map<String, Value>, resource: &str) -> Result<String, CliError> {
    item.get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            CliError::usage(format!(
                "Every {resource} item in --file must include a non-empty 'name'"
            ))
        })
}

fn require_id(item: &Map<String, Value>) -> Result<String, CliError> {
    item.get("id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| CliError::operational("Existing resource is missing an 'id' field"))
}

fn check_load_conflicts(
    desired: &[Map<String, Value>],
    existing: &std::collections::BTreeMap<String, Map<String, Value>>,
    on_conflict: OnConflict,
    resource: &str,
) -> Result<(), CliError> {
    if on_conflict != OnConflict::Error {
        return Ok(());
    }
    let conflicts: Vec<String> = desired
        .iter()
        .filter_map(|item| item.get("name").and_then(Value::as_str))
        .filter(|name| existing.contains_key(*name))
        .map(str::to_owned)
        .collect();
    if !conflicts.is_empty() {
        return Err(CliError::operational(format!(
            "Refusing to load: {resource} already exists: {} (re-run with --on-conflict skip or --on-conflict update)",
            conflicts.join(", ")
        )));
    }
    Ok(())
}
