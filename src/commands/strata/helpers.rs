//! Shared validation, client trait macros, generic CRUD/rulebase dispatch, and JSON mutation
//! helpers for Strata CLI command handlers (`objects`, `security`, `identity`, and future Waves).

use crate::cli::{
    RulebaseBackupArgs, RulebaseDeleteArgs, RulebaseGetArgs, RulebaseListArgs, RulebaseLoadArgs,
    RulebaseMoveArgs, ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs,
    ScopedLoadArgs, StrataBackupArgs, StrataLoadArgs, StrataOverridesArgs,
};
use crate::commands::Invocation;
use crate::commands::strata::{parse_bool_flag, validate_ref};
use crate::error::CliError;
use crate::output::{self, Format};
use crate::strata::bulk::{BulkFormat, OnConflict};
use crate::strata::container::{ContainerScope, validate_explicit_container};
use crate::strata::crud::{ScopedCrudClient, run_backup, run_delete, run_get, run_list, run_load};
use crate::strata::input::{apply_overrides, parse_list};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::rulebase::{
    RulebaseCrudClient, parse_rulebase, run_rule_backup, run_rule_delete, run_rule_get,
    run_rule_list, run_rule_load, run_rule_move, validate_move_args,
};
use scm::strata::{Container, MoveDestination, Rulebase};
use serde_json::{Map, Value};

// ---------------------------------------------------------------------------
// Client trait implementation macros
// ---------------------------------------------------------------------------

macro_rules! impl_scoped_client {
    (
        $client:ty,
        create: $create:ty,
        update: $update:ty,
        response: $response:ty,
        singular: $singular:expr,
        plural: $plural:expr,
        title: $title:expr,
        scope: $scope:expr,
        columns: $columns:expr
    ) => {
        impl crate::strata::crud::ScopedCrudClient for $client {
            type Create = $create;
            type Update = $update;
            type Response = $response;

            fn resource_singular(&self) -> &'static str {
                $singular
            }
            fn resource_plural(&self) -> &'static str {
                $plural
            }
            fn title_plural(&self) -> &'static str {
                $title
            }
            fn scope(&self) -> crate::strata::container::ContainerScope {
                $scope
            }
            fn columns(&self) -> &'static [crate::strata::render::Column] {
                $columns
            }

            async fn list_page(
                &self,
                query: &scm::strata::ListOptions,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<scm::strata::ListPage<Self::Response>> {
                <$client>::list(self, query, opts).await
            }
            async fn list_all(
                &self,
                query: &scm::strata::ListOptions,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Vec<Self::Response>> {
                <$client>::list_all(self, query, opts).await
            }
            async fn get(
                &self,
                id: &str,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Self::Response> {
                <$client>::get(self, id, opts).await
            }
            async fn fetch(
                &self,
                name: &str,
                container: &scm::strata::Container,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Option<Self::Response>> {
                <$client>::fetch(self, name, container, opts).await
            }
            async fn create(
                &self,
                req: &Self::Create,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Self::Response> {
                <$client>::create(self, req, opts).await
            }
            async fn update(
                &self,
                id: &str,
                req: &Self::Update,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Self::Response> {
                <$client>::update(self, id, req, opts).await
            }
            async fn delete(
                &self,
                id: &str,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<()> {
                <$client>::delete(self, id, opts).await
            }
        }
    };
}
pub(crate) use impl_scoped_client;

macro_rules! impl_rulebase_client {
    (
        $client:ty,
        create: $create:ty,
        update: $update:ty,
        response: $response:ty,
        singular: $singular:expr,
        plural: $plural:expr,
        title: $title:expr,
        scope: $scope:expr,
        columns: $columns:expr
    ) => {
        impl crate::strata::rulebase::RulebaseCrudClient for $client {
            type Create = $create;
            type Update = $update;
            type Response = $response;

            fn resource_singular(&self) -> &'static str {
                $singular
            }
            fn resource_plural(&self) -> &'static str {
                $plural
            }
            fn title_plural(&self) -> &'static str {
                $title
            }
            fn scope(&self) -> crate::strata::container::ContainerScope {
                $scope
            }
            fn columns(&self) -> &'static [crate::strata::render::Column] {
                $columns
            }

            async fn list_page(
                &self,
                query: &scm::strata::ListOptions,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<scm::strata::ListPage<Self::Response>> {
                <$client>::list(self, query, opts).await
            }
            async fn list_all(
                &self,
                query: &scm::strata::ListOptions,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Vec<Self::Response>> {
                <$client>::list_all(self, query, opts).await
            }
            async fn get(
                &self,
                id: &str,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Self::Response> {
                <$client>::get(self, id, opts).await
            }
            async fn fetch(
                &self,
                name: &str,
                container: &scm::strata::Container,
                rulebase: scm::strata::Rulebase,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Option<Self::Response>> {
                <$client>::fetch(self, name, container, rulebase, opts).await
            }
            async fn create(
                &self,
                req: &Self::Create,
                rulebase: scm::strata::Rulebase,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Self::Response> {
                <$client>::create(self, req, rulebase, opts).await
            }
            async fn update(
                &self,
                id: &str,
                req: &Self::Update,
                rulebase: scm::strata::Rulebase,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Self::Response> {
                <$client>::update(self, id, req, rulebase, opts).await
            }
            async fn delete(
                &self,
                id: &str,
                rulebase: scm::strata::Rulebase,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<()> {
                <$client>::delete(self, id, rulebase, opts).await
            }
            async fn move_rule(
                &self,
                id: &str,
                req: &scm::strata::RuleMoveRequest,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<()> {
                <$client>::move_rule(self, id, req, opts).await
            }
        }
    };
}
pub(crate) use impl_rulebase_client;

// ---------------------------------------------------------------------------
// Shared generic operations for scoped CRUD & ordered rulebases
// ---------------------------------------------------------------------------

pub enum ScopedGenericOp {
    List {
        container: Option<Container>,
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    Get {
        reference: String,
        container: Option<Container>,
        explicit_output: Option<Format>,
    },
    Delete {
        reference: String,
        container: Option<Container>,
        force: bool,
        format: Format,
    },
    Backup {
        container: Option<Container>,
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    Load {
        container: Option<Container>,
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
}

pub fn plan_scoped_list(
    scope: ContainerScope,
    args: &ScopedListArgs,
    explicit_output: Option<Format>,
) -> Result<ScopedGenericOp, CliError> {
    let container = validate_explicit_container(&args.container, scope)?;
    let query = ValidatedListQuery::parse(&args.list)?;
    Ok(ScopedGenericOp::List {
        container,
        query,
        explicit_output,
    })
}

pub fn plan_scoped_get(
    scope: ContainerScope,
    args: &ScopedGetArgs,
    explicit_output: Option<Format>,
) -> Result<ScopedGenericOp, CliError> {
    let reference = validate_ref("resource", &args.reference)?;
    let container = validate_explicit_container(&args.container, scope)?;
    Ok(ScopedGenericOp::Get {
        reference,
        container,
        explicit_output,
    })
}

pub fn plan_scoped_delete(
    scope: ContainerScope,
    args: &ScopedDeleteArgs,
    format: Format,
) -> Result<ScopedGenericOp, CliError> {
    let reference = validate_ref("resource", &args.reference)?;
    let container = validate_explicit_container(&args.container, scope)?;
    Ok(ScopedGenericOp::Delete {
        reference,
        container,
        force: args.force,
        format,
    })
}

pub fn plan_scoped_backup(
    scope: ContainerScope,
    args: &ScopedBackupArgs,
) -> Result<ScopedGenericOp, CliError> {
    let container = validate_explicit_container(&args.container, scope)?;
    let format = BulkFormat::resolve(args.backup.format.as_deref(), args.backup.file.as_deref())?;
    Ok(ScopedGenericOp::Backup {
        container,
        args: args.backup.clone(),
        format,
    })
}

pub fn plan_scoped_load(
    scope: ContainerScope,
    args: &ScopedLoadArgs,
    format: Format,
) -> Result<ScopedGenericOp, CliError> {
    let container = validate_explicit_container(&args.container, scope)?;
    let on_conflict = OnConflict::parse(args.load.on_conflict.as_deref())?;
    Ok(ScopedGenericOp::Load {
        container,
        args: args.load.clone(),
        on_conflict,
        format,
    })
}

pub async fn dispatch_scoped_generic<C: ScopedCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    default_folder: Option<&str>,
    default_output: Option<&str>,
    op: ScopedGenericOp,
) -> Result<(), CliError> {
    match op {
        ScopedGenericOp::List {
            container,
            query,
            explicit_output,
        } => {
            let format = output::resolve_tenant_default(explicit_output, default_output);
            run_list(
                client,
                invocation,
                container,
                default_folder,
                &query,
                format,
            )
            .await
        }
        ScopedGenericOp::Get {
            reference,
            container,
            explicit_output,
        } => {
            let format = output::resolve_tenant_default(explicit_output, default_output);
            run_get(
                client,
                invocation,
                &reference,
                container,
                default_folder,
                format,
            )
            .await
        }
        ScopedGenericOp::Delete {
            reference,
            container,
            force,
            format,
        } => {
            run_delete(
                client,
                invocation,
                &reference,
                container,
                default_folder,
                force,
                format,
            )
            .await
        }
        ScopedGenericOp::Backup {
            container,
            args,
            format,
        } => run_backup(client, invocation, container, default_folder, &args, format).await,
        ScopedGenericOp::Load {
            container,
            args,
            on_conflict,
            format,
        } => {
            run_load(
                client,
                invocation,
                container,
                default_folder,
                &args,
                on_conflict,
                format,
            )
            .await
        }
    }
}

pub enum RulebaseGenericOp {
    List {
        container: Option<Container>,
        rulebase: Rulebase,
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    Get {
        reference: String,
        container: Option<Container>,
        rulebase: Rulebase,
        explicit_output: Option<Format>,
    },
    Delete {
        reference: String,
        container: Option<Container>,
        rulebase: Rulebase,
        force: bool,
        format: Format,
    },
    Move {
        reference: String,
        container: Option<Container>,
        rulebase: Rulebase,
        destination: MoveDestination,
        destination_rule: Option<String>,
        format: Format,
    },
    Backup {
        container: Option<Container>,
        rulebase: Rulebase,
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    Load {
        container: Option<Container>,
        rulebase: Rulebase,
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
}

pub fn plan_rulebase_list(
    scope: ContainerScope,
    args: &RulebaseListArgs,
    explicit_output: Option<Format>,
) -> Result<RulebaseGenericOp, CliError> {
    let container = validate_explicit_container(&args.container, scope)?;
    let rulebase = parse_rulebase(args.position.as_deref())?;
    let query = ValidatedListQuery::parse(&args.list)?;
    Ok(RulebaseGenericOp::List {
        container,
        rulebase,
        query,
        explicit_output,
    })
}

pub fn plan_rulebase_get(
    scope: ContainerScope,
    args: &RulebaseGetArgs,
    explicit_output: Option<Format>,
) -> Result<RulebaseGenericOp, CliError> {
    let reference = validate_ref("rule", &args.reference)?;
    let container = validate_explicit_container(&args.container, scope)?;
    let rulebase = parse_rulebase(args.position.as_deref())?;
    Ok(RulebaseGenericOp::Get {
        reference,
        container,
        rulebase,
        explicit_output,
    })
}

pub fn plan_rulebase_delete(
    scope: ContainerScope,
    args: &RulebaseDeleteArgs,
    format: Format,
) -> Result<RulebaseGenericOp, CliError> {
    let reference = validate_ref("rule", &args.reference)?;
    let container = validate_explicit_container(&args.container, scope)?;
    let rulebase = parse_rulebase(args.position.as_deref())?;
    Ok(RulebaseGenericOp::Delete {
        reference,
        container,
        rulebase,
        force: args.force,
        format,
    })
}

pub fn plan_rulebase_move(
    scope: ContainerScope,
    args: &RulebaseMoveArgs,
    format: Format,
) -> Result<RulebaseGenericOp, CliError> {
    let reference = validate_ref("rule", &args.reference)?;
    let container = validate_explicit_container(&args.container, scope)?;
    let rulebase = parse_rulebase(args.position.as_deref())?;
    let (destination, destination_rule) =
        validate_move_args(&args.destination, args.destination_rule.as_deref())?;
    Ok(RulebaseGenericOp::Move {
        reference,
        container,
        rulebase,
        destination,
        destination_rule,
        format,
    })
}

pub fn plan_rulebase_backup(
    scope: ContainerScope,
    args: &RulebaseBackupArgs,
) -> Result<RulebaseGenericOp, CliError> {
    let container = validate_explicit_container(&args.container, scope)?;
    let rulebase = parse_rulebase(args.position.as_deref())?;
    let format = BulkFormat::resolve(args.backup.format.as_deref(), args.backup.file.as_deref())?;
    Ok(RulebaseGenericOp::Backup {
        container,
        rulebase,
        args: args.backup.clone(),
        format,
    })
}

pub fn plan_rulebase_load(
    scope: ContainerScope,
    args: &RulebaseLoadArgs,
    format: Format,
) -> Result<RulebaseGenericOp, CliError> {
    let container = validate_explicit_container(&args.container, scope)?;
    let rulebase = parse_rulebase(args.position.as_deref())?;
    let on_conflict = OnConflict::parse(args.load.on_conflict.as_deref())?;
    Ok(RulebaseGenericOp::Load {
        container,
        rulebase,
        args: args.load.clone(),
        on_conflict,
        format,
    })
}

pub async fn dispatch_rulebase_generic<C: RulebaseCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    default_folder: Option<&str>,
    default_output: Option<&str>,
    op: RulebaseGenericOp,
) -> Result<(), CliError> {
    match op {
        RulebaseGenericOp::List {
            container,
            rulebase,
            query,
            explicit_output,
        } => {
            let format = output::resolve_tenant_default(explicit_output, default_output);
            run_rule_list(
                client,
                invocation,
                container,
                default_folder,
                rulebase,
                &query,
                format,
            )
            .await
        }
        RulebaseGenericOp::Get {
            reference,
            container,
            rulebase,
            explicit_output,
        } => {
            let format = output::resolve_tenant_default(explicit_output, default_output);
            run_rule_get(
                client,
                invocation,
                &reference,
                container,
                default_folder,
                rulebase,
                format,
            )
            .await
        }
        RulebaseGenericOp::Delete {
            reference,
            container,
            rulebase,
            force,
            format,
        } => {
            run_rule_delete(
                client,
                invocation,
                &reference,
                container,
                default_folder,
                rulebase,
                force,
                format,
            )
            .await
        }
        RulebaseGenericOp::Move {
            reference,
            container,
            rulebase,
            destination,
            destination_rule,
            format,
        } => {
            run_rule_move(
                client,
                invocation,
                &reference,
                container,
                default_folder,
                rulebase,
                destination,
                destination_rule.as_deref(),
                format,
            )
            .await
        }
        RulebaseGenericOp::Backup {
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_backup(
                client,
                invocation,
                container,
                default_folder,
                rulebase,
                &args,
                format,
            )
            .await
        }
        RulebaseGenericOp::Load {
            container,
            rulebase,
            args,
            on_conflict,
            format,
        } => {
            run_rule_load(
                client,
                invocation,
                container,
                default_folder,
                rulebase,
                &args,
                on_conflict,
                format,
            )
            .await
        }
    }
}

// ---------------------------------------------------------------------------
// Shared validation & JSON mutation helpers
// ---------------------------------------------------------------------------

pub fn validate_overrides(overrides: &StrataOverridesArgs) -> Result<(), CliError> {
    let mut probe = Map::new();
    apply_overrides(
        &mut probe,
        &overrides.sets,
        &overrides.set_strings,
        &overrides.clears,
    )
}

pub fn validate_list_edit_flags(
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_name: &str,
) -> Result<(), CliError> {
    let has_replace = !replace.is_empty();
    let has_inc = !add.is_empty() || !remove.is_empty();
    if clear && (has_replace || has_inc) {
        return Err(CliError::usage(format!(
            "--clear-{flag_name}s cannot be combined with --{flag_name}, --add-{flag_name}, or --remove-{flag_name}"
        )));
    }
    if has_replace && has_inc {
        return Err(CliError::usage(format!(
            "--{flag_name} (replace) cannot be combined with --add-{flag_name} or --remove-{flag_name}"
        )));
    }
    Ok(())
}

pub fn validate_named_item_edit_flags(
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_name: &str,
) -> Result<(), CliError> {
    validate_list_edit_flags(replace, add, remove, clear, flag_name)
}

#[allow(clippy::too_many_arguments)]
pub fn apply_named_item_edits<F>(
    obj: &mut Map<String, Value>,
    field: &str,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_name: &str,
    parse_spec: F,
) -> Result<(), CliError>
where
    F: Fn(&str, &str) -> Result<Map<String, Value>, CliError>,
{
    validate_named_item_edit_flags(replace, add, remove, clear, flag_name)?;
    if clear {
        obj.remove(field);
        return Ok(());
    }
    if !replace.is_empty() {
        let mut items = Vec::with_capacity(replace.len());
        let flag = format!("--{flag_name}");
        for raw in replace {
            items.push(Value::Object(parse_spec(raw, &flag)?));
        }
        obj.insert(field.into(), Value::Array(items));
        return Ok(());
    }
    if add.is_empty() && remove.is_empty() {
        return Ok(());
    }
    let mut items = obj
        .get(field)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let add_flag = format!("--add-{flag_name}");
    for raw in add {
        let new_item = parse_spec(raw, &add_flag)?;
        if let Some(new_name) = new_item.get("name").and_then(Value::as_str)
            && let Some(existing) = items.iter_mut().find(|v| {
                v.as_object()
                    .and_then(|m| m.get("name"))
                    .and_then(Value::as_str)
                    == Some(new_name)
            })
        {
            *existing = Value::Object(new_item);
            continue;
        }
        items.push(Value::Object(new_item));
    }
    let removals = parse_list(remove);
    if !removals.is_empty() {
        items.retain(|v| {
            v.as_object()
                .and_then(|m| m.get("name"))
                .and_then(Value::as_str)
                .is_none_or(|n| !removals.iter().any(|r| r == n))
        });
    }
    obj.insert(field.into(), Value::Array(items));
    Ok(())
}

pub fn apply_opt_description_update(
    obj: &mut Map<String, Value>,
    description: Option<&str>,
    clear: bool,
) {
    if clear {
        obj.remove("description");
    } else if let Some(desc) = description {
        obj.insert("description".into(), Value::String(desc.to_owned()));
    }
}

pub fn validate_opt_bool(flag: &str, raw: Option<&str>) -> Result<(), CliError> {
    if let Some(text) = raw {
        parse_bool_flag(flag, text)?;
    }
    Ok(())
}

pub fn apply_opt_bool_field(
    obj: &mut Map<String, Value>,
    field: &str,
    flag: &str,
    raw: Option<&str>,
) -> Result<(), CliError> {
    if let Some(text) = raw {
        obj.insert(field.into(), Value::Bool(parse_bool_flag(flag, text)?));
    }
    Ok(())
}

pub fn parse_i64_range(flag: &str, raw: &str, min: i64, max: i64) -> Result<i64, CliError> {
    let val: i64 = raw
        .parse()
        .map_err(|_| CliError::usage(format!("Invalid {flag} '{raw}': expected an integer")))?;
    if val < min || val > max {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{raw}': expected an integer between {min} and {max}"
        )));
    }
    Ok(val)
}

pub fn parse_f64_range(flag: &str, raw: &str, min: f64, max: f64) -> Result<f64, CliError> {
    let val: f64 = raw
        .parse()
        .map_err(|_| CliError::usage(format!("Invalid {flag} '{raw}': expected a number")))?;
    if !val.is_finite() || val < min || val > max {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{raw}': expected a finite number between {min} and {max}"
        )));
    }
    Ok(val)
}

pub fn parse_u32_range(flag: &str, raw: &str, min: u32, max: u32) -> Result<u32, CliError> {
    let val: u32 = raw.parse().map_err(|_| {
        CliError::usage(format!(
            "Invalid {flag} '{raw}': expected a positive integer"
        ))
    })?;
    if val < min || val > max {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{raw}': expected an integer between {min} and {max}"
        )));
    }
    Ok(val)
}
