//! Planning and execution for top-level `airs iam` (`/iam/v1/*` and `/auth/v1/oauth2/userinfo`).
//!
//! `airs iam scopes` and `airs iam access-policies` delegate directly to the canonical
//! scopes and access-policy planners while preserving top-level `airs scopes` unchanged.
//! `service-accounts create` and `reset` write the one-time `client_secret` exclusively to
//! a new `0600` `--secret-file`, register it in `invocation.secrets`, and never print it.

use super::{Invocation, Plan, write_common as wc};
use crate::cli::{
    AccessPoliciesGroup, IamCommand, IamCustomRoleCreateArgs, IamCustomRoleUpdateArgs,
    IamCustomRolesCommand, IamGroup, IamPermissionListArgs, IamPermissionSetsCommand,
    IamPermissionsCommand, IamRolesCommand, IamServiceAccountCreateArgs,
    IamServiceAccountResetArgs, IamServiceAccountUpdateArgs, IamServiceAccountsCommand,
    IamUserCreateArgs, IamUsersCommand, ScopesCommand,
};
use crate::clients::{IamClients, SINGLE_REQUEST_BUDGET, TOKEN_BUDGET};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext, Operation};
use crate::files::{LinkError, Published, Reservation};
use crate::gateway;
use crate::output::{self, Format, terminal_safe};
use crate::strata::input::read_document;
use crate::strata::render::{
    Column, render_deleted, render_item, render_json_item, render_json_list, render_list,
};
use crate::strata::{map_error, read_options, request_options};
use crate::tenant::config::require_strata;
use scm::data::{Optional, Patch};
use scm::shared::iam::{
    IamCustomRoleCreateRequest, IamCustomRoleUpdateRequest, IamPermissionListOptions,
    IamPermissionSetAccess, IamServiceAccount, IamServiceAccountCreateRequest,
    IamServiceAccountUpdateRequest, IamSsoUserCreateRequest,
};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Validated plan for `airs iam` commands (excluding delegated `scopes`/`access-policies`).
pub enum IamPlan {
    ServiceAccountsList {
        format: Option<Format>,
    },
    ServiceAccountsGet {
        id: String,
        format: Option<Format>,
    },
    ServiceAccountsCreate {
        name: String,
        contact_email: Option<String>,
        description: Option<String>,
        secret_file: PathBuf,
        format: Option<Format>,
    },
    ServiceAccountsUpdate {
        id: String,
        contact_email: Patch<String>,
        description: Patch<String>,
        format: Option<Format>,
    },
    ServiceAccountsReset {
        id: String,
        secret_file: PathBuf,
        force: bool,
        format: Option<Format>,
    },
    ServiceAccountsDelete {
        id: String,
        force: bool,
        format: Option<Format>,
    },
    UsersVerify {
        email: String,
        format: Option<Format>,
    },
    UsersCreate {
        email: String,
        firstname: String,
        lastname: String,
        format: Option<Format>,
    },
    RolesList {
        format: Option<Format>,
    },
    RolesGet {
        name: String,
        format: Option<Format>,
    },
    CustomRolesList {
        format: Option<Format>,
    },
    CustomRolesGet {
        name: String,
        format: Option<Format>,
    },
    CustomRolesCreate {
        input: CustomRoleCreateInput,
        format: Option<Format>,
    },
    CustomRolesUpdate {
        name: String,
        input: CustomRoleUpdateInput,
        format: Option<Format>,
    },
    CustomRolesDelete {
        name: String,
        force: bool,
        format: Option<Format>,
    },
    PermissionsList {
        service: Option<String>,
        resource: Option<String>,
        action: Option<String>,
        format: Option<Format>,
    },
    PermissionsGet {
        name: String,
        format: Option<Format>,
    },
    PermissionSetsList {
        format: Option<Format>,
    },
    PermissionSetsGet {
        name: String,
        format: Option<Format>,
    },
    Userinfo {
        format: Option<Format>,
    },
}

pub enum CustomRoleCreateInput {
    Inline {
        name: String,
        description: String,
        label: Option<String>,
        permissions: Vec<String>,
        permission_sets: Vec<IamPermissionSetAccess>,
    },
    File(PathBuf),
}

pub enum CustomRoleUpdateInput {
    Inline {
        description: Option<String>,
        label: Option<Option<String>>,
        permissions: Option<Vec<String>>,
        permission_sets: Option<Vec<IamPermissionSetAccess>>,
    },
    File(PathBuf),
}

impl IamPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::ServiceAccountsList { .. }
            | Self::ServiceAccountsGet { .. }
            | Self::UsersVerify { .. }
            | Self::RolesList { .. }
            | Self::RolesGet { .. }
            | Self::CustomRolesList { .. }
            | Self::CustomRolesGet { .. }
            | Self::PermissionsList { .. }
            | Self::PermissionsGet { .. }
            | Self::PermissionSetsList { .. }
            | Self::PermissionSetsGet { .. }
            | Self::Userinfo { .. } => InterruptContext::NoDataWritten,
            Self::ServiceAccountsCreate { .. }
            | Self::ServiceAccountsUpdate { .. }
            | Self::ServiceAccountsReset { .. }
            | Self::ServiceAccountsDelete { .. }
            | Self::UsersCreate { .. }
            | Self::CustomRolesCreate { .. }
            | Self::CustomRolesUpdate { .. }
            | Self::CustomRolesDelete { .. } => InterruptContext::NothingChanged,
        }
    }

    pub fn debug_policy(&self) -> DebugPolicy {
        DebugPolicy::Log
    }
}

fn validate_nonblank(label: &str, value: &str) -> Result<String, CliError> {
    if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {label}: must be non-empty without leading/trailing whitespace or control characters"
        )));
    }
    Ok(value.to_owned())
}

fn validate_path_identifier(label: &str, value: &str) -> Result<String, CliError> {
    let mut bytes = value.bytes();
    let valid = bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b':'));
    if !valid {
        return Err(CliError::usage(format!(
            "Invalid {label}: must start with an ASCII letter, digit, or '_' and contain only letters, digits, '_', '.', '-', or ':'"
        )));
    }
    Ok(value.to_owned())
}

fn validate_secret_file_arg(path: &Path) -> Result<PathBuf, CliError> {
    if path.as_os_str().is_empty() || !crate::files::names_a_file(path) {
        return Err(CliError::usage(
            "Invalid --secret-file: path must name a file",
        ));
    }
    Ok(path.to_path_buf())
}

fn parse_permission_set_grant(raw: &str) -> Result<IamPermissionSetAccess, CliError> {
    let Some((id, access_raw)) = raw.split_once('=') else {
        return Err(CliError::usage(
            "Invalid --permission-set: expected <id>=<access1,access2> (e.g. iam_admin=read,write)",
        ));
    };
    let id = validate_nonblank("--permission-set id", id.trim())?;
    let access_types: Vec<String> = access_raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| validate_nonblank("--permission-set access type", s))
        .collect::<Result<_, _>>()?;
    if access_types.is_empty() {
        return Err(CliError::usage(
            "Invalid --permission-set: provide at least one access type after '='",
        ));
    }
    Ok(IamPermissionSetAccess::new(id, access_types))
}

/// Plan top-level `airs iam ...`.
pub fn plan(group: &IamGroup, explicit: Option<&str>) -> Result<Plan, CliError> {
    let format = output::validate_explicit(explicit)?;
    let Some(command) = &group.command else {
        return Ok(Plan::GroupHelp(&["iam"]));
    };
    match command {
        IamCommand::Scopes(scopes) => match &scopes.command {
            None => Ok(Plan::GroupHelp(&["iam", "scopes"])),
            Some(ScopesCommand::AccessPolicies(AccessPoliciesGroup { command: None })) => {
                Ok(Plan::GroupHelp(&["iam", "scopes", "access-policies"]))
            }
            Some(_) => super::workspaces::plan_scopes(scopes, explicit),
        },
        IamCommand::AccessPolicies(ap) => match &ap.command {
            None => Ok(Plan::GroupHelp(&["iam", "access-policies"])),
            Some(_) => super::gateway_access_policies::plan(ap, format),
        },
        IamCommand::ServiceAccounts(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["iam", "service-accounts"])),
            Some(cmd) => Ok(Plan::Iam(Box::new(plan_service_accounts(cmd, format)?))),
        },
        IamCommand::Users(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["iam", "users"])),
            Some(cmd) => Ok(Plan::Iam(Box::new(plan_users(cmd, format)?))),
        },
        IamCommand::Roles(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["iam", "roles"])),
            Some(cmd) => Ok(Plan::Iam(Box::new(plan_roles(cmd, format)?))),
        },
        IamCommand::CustomRoles(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["iam", "custom-roles"])),
            Some(cmd) => Ok(Plan::Iam(Box::new(plan_custom_roles(cmd, format)?))),
        },
        IamCommand::Permissions(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["iam", "permissions"])),
            Some(cmd) => Ok(Plan::Iam(Box::new(plan_permissions(cmd, format)?))),
        },
        IamCommand::PermissionSets(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["iam", "permission-sets"])),
            Some(cmd) => Ok(Plan::Iam(Box::new(plan_permission_sets(cmd, format)?))),
        },
        IamCommand::Userinfo => Ok(Plan::Iam(Box::new(IamPlan::Userinfo { format }))),
    }
}

fn plan_service_accounts(
    cmd: &IamServiceAccountsCommand,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    match cmd {
        IamServiceAccountsCommand::List => Ok(IamPlan::ServiceAccountsList { format }),
        IamServiceAccountsCommand::Get(args) => Ok(IamPlan::ServiceAccountsGet {
            id: validate_path_identifier("<id>", &args.id)?,
            format,
        }),
        IamServiceAccountsCommand::Create(args) => plan_sa_create(args, format),
        IamServiceAccountsCommand::Update(args) => plan_sa_update(args, format),
        IamServiceAccountsCommand::Reset(args) => plan_sa_reset(args, format),
        IamServiceAccountsCommand::Delete(args) => {
            let id = validate_path_identifier("<id>", &args.id)?;
            wc::gate_on_terminals(args.force, &format!("delete IAM service account {id}"))?;
            Ok(IamPlan::ServiceAccountsDelete {
                id,
                force: args.force,
                format,
            })
        }
    }
}

fn plan_sa_create(
    args: &IamServiceAccountCreateArgs,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    let name = validate_nonblank("--name", &args.name)?;
    let contact_email = args
        .contact_email
        .as_deref()
        .map(|v| validate_nonblank("--contact-email", v))
        .transpose()?;
    let description = args.description.clone();
    let secret_file = validate_secret_file_arg(&args.secret_file)?;
    Ok(IamPlan::ServiceAccountsCreate {
        name,
        contact_email,
        description,
        secret_file,
        format,
    })
}

fn plan_sa_update(
    args: &IamServiceAccountUpdateArgs,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    let id = validate_path_identifier("<id>", &args.id)?;
    if args.contact_email.is_some() && args.clear_contact_email {
        return Err(CliError::usage(
            "--contact-email cannot be combined with --clear-contact-email",
        ));
    }
    if args.description.is_some() && args.clear_description {
        return Err(CliError::usage(
            "--description cannot be combined with --clear-description",
        ));
    }
    let contact_email = if args.clear_contact_email {
        Patch::Null
    } else if let Some(email) = args.contact_email.as_deref() {
        Patch::Value(validate_nonblank("--contact-email", email)?)
    } else {
        Patch::Unset
    };
    let description = if args.clear_description {
        Patch::Null
    } else if let Some(desc) = &args.description {
        Patch::Value(desc.clone())
    } else {
        Patch::Unset
    };
    if contact_email.is_unset() && description.is_unset() {
        return Err(CliError::usage(
            "Provide at least one update flag (--contact-email, --clear-contact-email, --description, or --clear-description)",
        ));
    }
    Ok(IamPlan::ServiceAccountsUpdate {
        id,
        contact_email,
        description,
        format,
    })
}

fn plan_sa_reset(
    args: &IamServiceAccountResetArgs,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    let id = validate_path_identifier("<id>", &args.id)?;
    let secret_file = validate_secret_file_arg(&args.secret_file)?;
    wc::gate_on_terminals(
        args.force,
        &format!("reset client secret for IAM service account {id}"),
    )?;
    Ok(IamPlan::ServiceAccountsReset {
        id,
        secret_file,
        force: args.force,
        format,
    })
}

fn plan_users(cmd: &IamUsersCommand, format: Option<Format>) -> Result<IamPlan, CliError> {
    match cmd {
        IamUsersCommand::Verify(args) => Ok(IamPlan::UsersVerify {
            email: validate_nonblank("<email>", &args.email)?,
            format,
        }),
        IamUsersCommand::Create(IamUserCreateArgs {
            email,
            firstname,
            lastname,
        }) => Ok(IamPlan::UsersCreate {
            email: validate_nonblank("--email", email)?,
            firstname: validate_nonblank("--firstname", firstname)?,
            lastname: validate_nonblank("--lastname", lastname)?,
            format,
        }),
    }
}

fn plan_roles(cmd: &IamRolesCommand, format: Option<Format>) -> Result<IamPlan, CliError> {
    match cmd {
        IamRolesCommand::List => Ok(IamPlan::RolesList { format }),
        IamRolesCommand::Get(args) => Ok(IamPlan::RolesGet {
            name: validate_path_identifier("<name>", &args.name)?,
            format,
        }),
    }
}

fn plan_custom_roles(
    cmd: &IamCustomRolesCommand,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    match cmd {
        IamCustomRolesCommand::List => Ok(IamPlan::CustomRolesList { format }),
        IamCustomRolesCommand::Get(args) => Ok(IamPlan::CustomRolesGet {
            name: validate_path_identifier("<name>", &args.name)?,
            format,
        }),
        IamCustomRolesCommand::Create(args) => plan_custom_role_create(args, format),
        IamCustomRolesCommand::Update(args) => plan_custom_role_update(args, format),
        IamCustomRolesCommand::Delete(args) => {
            let name = validate_path_identifier("<name>", &args.name)?;
            wc::gate_on_terminals(args.force, &format!("delete IAM custom role {name}"))?;
            Ok(IamPlan::CustomRolesDelete {
                name,
                force: args.force,
                format,
            })
        }
    }
}

fn plan_custom_role_create(
    args: &IamCustomRoleCreateArgs,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    let has_inline = args.name.is_some()
        || args.description.is_some()
        || args.label.is_some()
        || !args.permissions.is_empty()
        || !args.permission_sets.is_empty();
    if let Some(file) = &args.file {
        if has_inline {
            return Err(CliError::usage(
                "--file cannot be combined with --name, --description, --label, --permission, or --permission-set",
            ));
        }
        return Ok(IamPlan::CustomRolesCreate {
            input: CustomRoleCreateInput::File(file.clone()),
            format,
        });
    }
    let name = args
        .name
        .as_deref()
        .ok_or_else(|| CliError::usage("--name is required (or supply --file)"))?;
    gateway::check_scope_name(name)?;
    let description = args
        .description
        .clone()
        .ok_or_else(|| CliError::usage("--description is required (or supply --file)"))?;
    let permissions = args
        .permissions
        .iter()
        .map(|p| validate_nonblank("--permission", p))
        .collect::<Result<Vec<_>, _>>()?;
    let permission_sets = args
        .permission_sets
        .iter()
        .map(|ps| parse_permission_set_grant(ps))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(IamPlan::CustomRolesCreate {
        input: CustomRoleCreateInput::Inline {
            name: name.to_owned(),
            description,
            label: args.label.clone(),
            permissions,
            permission_sets,
        },
        format,
    })
}

fn plan_custom_role_update(
    args: &IamCustomRoleUpdateArgs,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    let name = validate_path_identifier("<name>", &args.name)?;
    let has_inline = args.description.is_some()
        || args.label.is_some()
        || args.clear_label
        || !args.permissions.is_empty()
        || args.clear_permissions
        || !args.permission_sets.is_empty()
        || args.clear_permission_sets;
    if let Some(file) = &args.file {
        if has_inline {
            return Err(CliError::usage(
                "--file cannot be combined with inline update flags",
            ));
        }
        return Ok(IamPlan::CustomRolesUpdate {
            name,
            input: CustomRoleUpdateInput::File(file.clone()),
            format,
        });
    }
    if args.label.is_some() && args.clear_label {
        return Err(CliError::usage(
            "--label cannot be combined with --clear-label",
        ));
    }
    if !args.permissions.is_empty() && args.clear_permissions {
        return Err(CliError::usage(
            "--permission cannot be combined with --clear-permissions",
        ));
    }
    if !args.permission_sets.is_empty() && args.clear_permission_sets {
        return Err(CliError::usage(
            "--permission-set cannot be combined with --clear-permission-sets",
        ));
    }
    if !has_inline {
        return Err(CliError::usage(
            "Provide at least one update flag (--description, --label, --clear-label, --permission, --clear-permissions, --permission-set, --clear-permission-sets) or --file",
        ));
    }
    let label = if args.clear_label {
        Some(None)
    } else {
        args.label.clone().map(Some)
    };
    let permissions = if args.clear_permissions {
        Some(Vec::new())
    } else if !args.permissions.is_empty() {
        Some(
            args.permissions
                .iter()
                .map(|p| validate_nonblank("--permission", p))
                .collect::<Result<Vec<_>, _>>()?,
        )
    } else {
        None
    };
    let permission_sets = if args.clear_permission_sets {
        Some(Vec::new())
    } else if !args.permission_sets.is_empty() {
        Some(
            args.permission_sets
                .iter()
                .map(|ps| parse_permission_set_grant(ps))
                .collect::<Result<Vec<_>, _>>()?,
        )
    } else {
        None
    };
    Ok(IamPlan::CustomRolesUpdate {
        name,
        input: CustomRoleUpdateInput::Inline {
            description: args.description.clone(),
            label,
            permissions,
            permission_sets,
        },
        format,
    })
}

fn plan_permissions(
    cmd: &IamPermissionsCommand,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    match cmd {
        IamPermissionsCommand::List(IamPermissionListArgs {
            service,
            resource,
            action,
        }) => Ok(IamPlan::PermissionsList {
            service: service
                .as_deref()
                .map(|v| validate_nonblank("--service", v))
                .transpose()?,
            resource: resource
                .as_deref()
                .map(|v| validate_nonblank("--resource", v))
                .transpose()?,
            action: action
                .as_deref()
                .map(|v| validate_nonblank("--action", v))
                .transpose()?,
            format,
        }),
        IamPermissionsCommand::Get(args) => Ok(IamPlan::PermissionsGet {
            name: validate_path_identifier("<name>", &args.name)?,
            format,
        }),
    }
}

fn plan_permission_sets(
    cmd: &IamPermissionSetsCommand,
    format: Option<Format>,
) -> Result<IamPlan, CliError> {
    match cmd {
        IamPermissionSetsCommand::List => Ok(IamPlan::PermissionSetsList { format }),
        IamPermissionSetsCommand::Get(args) => Ok(IamPlan::PermissionSetsGet {
            name: validate_path_identifier("<name>", &args.name)?,
            format,
        }),
    }
}

// ---------------------------------------------------------------------------
// Connection & secret-file helpers
// ---------------------------------------------------------------------------

struct IamConnection {
    default_output: Option<String>,
    clients: IamClients,
}

fn prepare_iam(invocation: &mut Invocation) -> Result<IamConnection, CliError> {
    let loaded = invocation.load_tenant()?;
    let tenant_name = loaded.name().to_owned();
    require_strata(&loaded.config, Some(&tenant_name))?;
    let default_output = loaded.config.default_output().map(str::to_owned);
    let clients = IamClients::build(
        &loaded.config,
        &invocation.session,
        &invocation.secrets,
        invocation.debug.as_ref(),
    )?;
    Ok(IamConnection {
        default_output,
        clients,
    })
}

async fn connect_iam(
    invocation: &mut Invocation,
    explicit: Option<Format>,
) -> Result<(IamClients, Format), CliError> {
    let conn = prepare_iam(invocation)?;
    let format = output::resolve_tenant_default(explicit, conn.default_output.as_deref());
    let token_opts = request_options(TOKEN_BUDGET)?;
    conn.clients
        .authenticate(Some(&token_opts), TOKEN_BUDGET)
        .await?;
    Ok((conn.clients, format))
}

fn write_options() -> Result<scm::RequestOptions, CliError> {
    read_options()?
        .with_retries(0)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Invalid request options"))
}

fn scrub_value(value: &mut Value, secrets: &crate::error::SecretSet) {
    match value {
        Value::String(s) => {
            *s = secrets.scrub(s).to_owned();
        }
        Value::Array(items) => {
            for item in items {
                scrub_value(item, secrets);
            }
        }
        Value::Object(map) => {
            for val in map.values_mut() {
                scrub_value(val, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn publish_secret_file(
    invocation: &mut Invocation,
    reservation: Reservation,
    secret_file: &Path,
    secret_text: &str,
) -> Result<(), CliError> {
    let payload = format!("{secret_text}\n");
    let published = match reservation.write_and_link(secret_file, payload.as_bytes()) {
        Ok(published) => published,
        Err(LinkError::NotSynced(res)) => res
            .link_unsynced(secret_file)
            .map_err(|_| crate::files::cannot_write(secret_file))?,
        Err(LinkError::Exists(_)) => {
            return Err(crate::files::already_exists(secret_file, "--secret-file"));
        }
        Err(LinkError::Write | LinkError::Link(_)) => {
            return Err(crate::files::cannot_write(secret_file));
        }
    };
    let shown = crate::files::shown(secret_file.as_os_str());
    if matches!(
        published,
        Published::FileNotSynced | Published::DirectoryNotSynced
    ) {
        invocation.output.warning(&format!(
            "Wrote {shown}, but its filesystem sync did not complete."
        ));
    }
    invocation.output.success(&format!(
        "Wrote the client secret to {shown} (mode 0600); it is shown only once."
    ));
    Ok(())
}

fn finish_service_account_secret(
    invocation: &mut Invocation,
    mut sa: IamServiceAccount,
    reservation: Reservation,
    secret_file: &Path,
    action_past: &str,
    format: Format,
) -> Result<(), CliError> {
    let secret = sa
        .client_secret()
        .map(|s| s.expose().to_owned())
        .ok_or_else(|| {
            CliError::operational(
                "AISEC_SDK_ERROR:Service account response did not include a client_secret",
            )
        })?;
    invocation.secrets.add(&secret);
    publish_secret_file(invocation, reservation, secret_file, &secret)?;
    // Strip the secret from the model BEFORE serializing so plaintext never enters the output tree.
    sa.client_secret = Optional::Unset;
    let mut value = serde_json::to_value(&sa).map_err(|_| {
        CliError::operational("AISEC_SDK_ERROR:Could not serialize IAM service account")
    })?;
    if let Value::Object(ref mut map) = value {
        map.remove("client_secret");
        map.insert(
            "secretFile".into(),
            Value::String(crate::files::shown(secret_file.as_os_str())),
        );
    }
    scrub_value(&mut value, &invocation.secrets);
    let id = sa
        .id
        .as_ref()
        .into_option()
        .map(String::as_str)
        .unwrap_or("");
    invocation.output.success(&format!(
        "IAM service account {action_past}: {}",
        terminal_safe(id)
    ));
    render_json_item(
        &mut invocation.output,
        format,
        "SCM IAM — Service Account",
        &format!("Service account {action_past}"),
        &value,
    )
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

const SA_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Client ID", "client_id"),
    Column::new("Contact Email", "contact_email"),
    Column::new("Description", "description"),
];

const ROLE_COLUMNS: &[Column] = &[
    Column::new("Name", "name"),
    Column::new("Label", "label"),
    Column::new("App ID", "app_id"),
    Column::new("Description", "description"),
];

const CUSTOM_ROLE_COLUMNS: &[Column] = &[
    Column::new("Name", "name"),
    Column::new("ID", "id"),
    Column::new("Label", "label"),
    Column::new("Description", "description"),
];

const PERM_COLUMNS: &[Column] = &[
    Column::new("Name", "name"),
    Column::new("Access Types", "access_types"),
    Column::new("Description", "description"),
];

const PERM_SET_COLUMNS: &[Column] = &[
    Column::new("Name", "name"),
    Column::new("Display Name", "display_name"),
    Column::new("Parent", "parent"),
    Column::new("Custom Roles", "supports_custom_roles"),
];

/// Execute a validated `airs iam` plan.
pub async fn dispatch(invocation: &mut Invocation, plan: IamPlan) -> Result<(), CliError> {
    match plan {
        IamPlan::ServiceAccountsList { format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let resp = clients
                .iam
                .service_accounts()
                .list(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut items: Vec<Value> = resp
                .items()
                .iter()
                .map(|sa| {
                    let mut clone = sa.clone();
                    if let Some(sec) = clone.client_secret() {
                        invocation.secrets.add(sec.expose());
                    }
                    clone.client_secret = Optional::Unset;
                    serde_json::to_value(&clone)
                })
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational("AISEC_SDK_ERROR:Could not serialize service accounts")
                })?;
            for item in &mut items {
                if let Value::Object(map) = item {
                    map.remove("client_secret");
                }
                scrub_value(item, &invocation.secrets);
            }
            render_json_list(
                &mut invocation.output,
                format,
                "SCM IAM — Service Accounts",
                "Tenant service accounts (/iam/v1/service_accounts)",
                &items,
                SA_COLUMNS,
            )
        }
        IamPlan::ServiceAccountsGet { id, format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let mut sa = clients
                .iam
                .service_accounts()
                .get(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            if let Some(sec) = sa.client_secret() {
                invocation.secrets.add(sec.expose());
            }
            sa.client_secret = Optional::Unset;
            let mut value = serde_json::to_value(&sa).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize service account")
            })?;
            if let Value::Object(ref mut map) = value {
                map.remove("client_secret");
            }
            scrub_value(&mut value, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "SCM IAM — Service Account",
                &format!("Service account {id}"),
                &value,
            )
        }
        IamPlan::ServiceAccountsCreate {
            name,
            contact_email,
            description,
            secret_file,
            format,
        } => {
            crate::files::check_new(&secret_file, "--secret-file")?;
            let conn = prepare_iam(invocation).map_err(super::nothing_changed)?;
            let format = output::resolve_tenant_default(format, conn.default_output.as_deref());
            let reservation = Reservation::reserve_new(&secret_file)?;
            let token_opts = request_options(TOKEN_BUDGET)?;
            conn.clients
                .authenticate(Some(&token_opts), TOKEN_BUDGET)
                .await
                .map_err(super::nothing_changed)?;
            let mut req = IamServiceAccountCreateRequest::new(name);
            if let Some(email) = contact_email {
                req = req.with_contact_email(email);
            }
            if let Some(desc) = description {
                req = req.with_description(desc);
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = conn
                .clients
                .iam
                .service_accounts()
                .create(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            finish_service_account_secret(
                invocation,
                created,
                reservation,
                &secret_file,
                "created",
                format,
            )
        }
        IamPlan::ServiceAccountsUpdate {
            id,
            contact_email,
            description,
            format,
        } => {
            let (clients, format) = connect_iam(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let mut req = IamServiceAccountUpdateRequest::new();
            req.contact_email = contact_email;
            req.description = description;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let mut updated = clients
                .iam
                .service_accounts()
                .update(&id, &req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            updated.client_secret = Optional::Unset;
            let mut value = serde_json::to_value(&updated).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize service account")
            })?;
            scrub_value(&mut value, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "SCM IAM — Service Account",
                &format!("Updated service account {id}"),
                &value,
            )
        }
        IamPlan::ServiceAccountsReset {
            id,
            secret_file,
            force,
            format,
        } => {
            crate::files::check_new(&secret_file, "--secret-file")?;
            let conn = prepare_iam(invocation).map_err(super::nothing_changed)?;
            let format = output::resolve_tenant_default(format, conn.default_output.as_deref());
            if !force
                && !wc::confirm(
                    invocation,
                    &format!(
                        "Reset client secret for service account {id}? The current secret stops working; the new secret will be written to {}.",
                        crate::files::shown(secret_file.as_os_str())
                    ),
                )?
            {
                return Ok(());
            }
            let reservation = Reservation::reserve_new(&secret_file)?;
            let token_opts = request_options(TOKEN_BUDGET)?;
            conn.clients
                .authenticate(Some(&token_opts), TOKEN_BUDGET)
                .await
                .map_err(super::nothing_changed)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let rotated = conn
                .clients
                .iam
                .service_accounts()
                .reset(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            finish_service_account_secret(
                invocation,
                rotated,
                reservation,
                &secret_file,
                "secret reset",
                format,
            )
        }
        IamPlan::ServiceAccountsDelete { id, force, format } => {
            let conn = prepare_iam(invocation).map_err(super::nothing_changed)?;
            let format = output::resolve_tenant_default(format, conn.default_output.as_deref());
            if !force
                && !wc::confirm(
                    invocation,
                    &format!(
                        "Delete IAM service account {id}? Workloads using its credentials will fail."
                    ),
                )?
            {
                return Ok(());
            }
            let token_opts = request_options(TOKEN_BUDGET)?;
            conn.clients
                .authenticate(Some(&token_opts), TOKEN_BUDGET)
                .await
                .map_err(super::nothing_changed)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            conn.clients
                .iam
                .service_accounts()
                .delete(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "IAM service account",
                &id,
                None,
            );
            Ok(())
        }
        IamPlan::UsersVerify { email, format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let status = clients
                .iam
                .users()
                .verify(&email, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — SSO User Verification",
                &email,
                &status,
            )
        }
        IamPlan::UsersCreate {
            email,
            firstname,
            lastname,
            format,
        } => {
            let (clients, format) = connect_iam(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let req = IamSsoUserCreateRequest::new(email, firstname, lastname);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = clients
                .iam
                .users()
                .create(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — SSO User",
                "Registered SSO user account",
                &created,
            )
        }
        IamPlan::RolesList { format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let resp =
                clients.iam.roles().list(Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_list(
                &mut invocation.output,
                format,
                "SCM IAM — Built-in Roles",
                "Built-in IAM roles (/iam/v1/roles)",
                resp.items(),
                ROLE_COLUMNS,
            )
        }
        IamPlan::RolesGet { name, format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let role = clients
                .iam
                .roles()
                .get(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — Built-in Role",
                &name,
                &role,
            )
        }
        IamPlan::CustomRolesList { format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let resp = clients
                .iam
                .custom_roles()
                .list(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "SCM IAM — Custom Roles",
                "Custom IAM roles (/iam/v1/custom_roles)",
                resp.items(),
                CUSTOM_ROLE_COLUMNS,
            )
        }
        IamPlan::CustomRolesGet { name, format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let role = clients
                .iam
                .custom_roles()
                .get(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — Custom Role",
                &name,
                &role,
            )
        }
        IamPlan::CustomRolesCreate { input, format } => {
            let req = match input {
                CustomRoleCreateInput::File(path) => {
                    let doc = read_document(&path.to_string_lossy())?;
                    serde_json::from_value::<IamCustomRoleCreateRequest>(doc).map_err(|_| {
                        CliError::usage(format!(
                            "{}: invalid custom role create payload (requires name and description)",
                            crate::files::shown(path.as_os_str())
                        ))
                    })?
                }
                CustomRoleCreateInput::Inline {
                    name,
                    description,
                    label,
                    permissions,
                    permission_sets,
                } => {
                    let mut req = IamCustomRoleCreateRequest::new(name, description);
                    if let Some(label) = label {
                        req = req.with_label(label);
                    }
                    if !permissions.is_empty() {
                        req = req.with_permissions(permissions);
                    }
                    if !permission_sets.is_empty() {
                        req = req.with_permission_sets(permission_sets);
                    }
                    req
                }
            };
            let (clients, format) = connect_iam(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = clients
                .iam
                .custom_roles()
                .create(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — Custom Role",
                "Created custom role",
                &created,
            )
        }
        IamPlan::CustomRolesUpdate {
            name,
            input,
            format,
        } => {
            let file_req =
                match &input {
                    CustomRoleUpdateInput::File(path) => {
                        let doc = read_document(&path.to_string_lossy())?;
                        Some(
                        serde_json::from_value::<IamCustomRoleUpdateRequest>(doc).map_err(|_| {
                            CliError::usage(format!(
                                "{}: invalid custom role update payload (requires description)",
                                crate::files::shown(path.as_os_str())
                            ))
                        })?,
                    )
                    }
                    CustomRoleUpdateInput::Inline { .. } => None,
                };
            let (clients, format) = connect_iam(invocation, format)
                .await
                .map_err(super::nothing_changed)?;
            let req = if let Some(req) = file_req {
                req
            } else {
                let read_opts = read_options()?;
                let existing = clients
                    .iam
                    .custom_roles()
                    .get(&name, Some(&read_opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?;
                let CustomRoleUpdateInput::Inline {
                    description,
                    label,
                    permissions,
                    permission_sets,
                } = input
                else {
                    unreachable!()
                };
                let existing_desc = match existing.description {
                    Patch::Value(d) => d,
                    Patch::Unset | Patch::Null => String::new(),
                };
                let mut req = IamCustomRoleUpdateRequest::new(description.unwrap_or(existing_desc));
                req.label = match label {
                    Some(Some(val)) => Patch::Value(val),
                    Some(None) => Patch::Null,
                    None => existing.label,
                };
                req.permissions = match permissions {
                    Some(list) => Patch::Value(list),
                    None => existing.permissions,
                };
                req.permission_sets = match permission_sets {
                    Some(list) => Patch::Value(list),
                    None => existing.permission_sets,
                };
                req
            };
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let updated = clients
                .iam
                .custom_roles()
                .update(&name, &req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — Custom Role",
                &format!("Updated custom role {name}"),
                &updated,
            )
        }
        IamPlan::CustomRolesDelete {
            name,
            force,
            format,
        } => {
            let conn = prepare_iam(invocation).map_err(super::nothing_changed)?;
            let format = output::resolve_tenant_default(format, conn.default_output.as_deref());
            if !force && !wc::confirm(invocation, &format!("Delete IAM custom role {name}?"))? {
                return Ok(());
            }
            let token_opts = request_options(TOKEN_BUDGET)?;
            conn.clients
                .authenticate(Some(&token_opts), TOKEN_BUDGET)
                .await
                .map_err(super::nothing_changed)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            conn.clients
                .iam
                .custom_roles()
                .delete(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "IAM custom role",
                &name,
                Some(&name),
            );
            Ok(())
        }
        IamPlan::PermissionsList {
            service,
            resource,
            action,
            format,
        } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let mut query = IamPermissionListOptions::new();
            if let Some(s) = service {
                query = query.with_service(s);
            }
            if let Some(r) = resource {
                query = query.with_resource(r);
            }
            if let Some(a) = action {
                query = query.with_action(a);
            }
            let opts = read_options()?;
            let resp = clients
                .iam
                .permissions()
                .list(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "SCM IAM — Permissions",
                "IAM permissions catalog (/iam/v1/permissions)",
                resp.items(),
                PERM_COLUMNS,
            )
        }
        IamPlan::PermissionsGet { name, format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let perm = clients
                .iam
                .permissions()
                .get(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — Permission",
                &name,
                &perm,
            )
        }
        IamPlan::PermissionSetsList { format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let resp = clients
                .iam
                .permission_sets()
                .list(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "SCM IAM — Permission Sets",
                "UI permission sets catalog (/iam/v1/permission_sets)",
                resp.items(),
                PERM_SET_COLUMNS,
            )
        }
        IamPlan::PermissionSetsGet { name, format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let set = clients
                .iam
                .permission_sets()
                .get(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "SCM IAM — Permission Set",
                &name,
                &set,
            )
        }
        IamPlan::Userinfo { format } => {
            let (clients, format) = connect_iam(invocation, format).await?;
            let opts = read_options()?;
            let info =
                clients.userinfo.get(Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            let mut value = serde_json::to_value(&info).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize OAuth userinfo")
            })?;
            if let Value::Object(ref mut map) = value {
                let _ = map as &mut Map<String, Value>;
            }
            scrub_value(&mut value, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "SCM IAM — OAuth UserInfo",
                "Authenticated principal claims (/auth/v1/oauth2/userinfo)",
                &value,
            )
        }
    }
}
