//! Planning and execution for `airs strata identity` (all 6 Strata Cloud Manager identity
//! and authentication server profile services, with 4-mode secret handling & redaction).

use crate::cli::{
    AuthProfileCreateArgs, AuthProfileUpdateArgs, AuthProfilesCommand, IdentityCommand,
    KerberosProfileCreateArgs, KerberosProfileUpdateArgs, KerberosProfilesCommand,
    LdapProfileCreateArgs, LdapProfileUpdateArgs, LdapProfilesCommand, RadiusProfileCreateArgs,
    RadiusProfileUpdateArgs, RadiusProfilesCommand, SamlProfileCreateArgs, SamlProfileUpdateArgs,
    SamlProfilesCommand, ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs,
    ScopedLoadArgs, TacacsProfileCreateArgs, TacacsProfileUpdateArgs, TacacsProfilesCommand,
};
use crate::commands::Invocation;
use crate::commands::strata::helpers::{
    ScopedGenericOp, apply_named_item_edits, apply_opt_bool_field, dispatch_scoped_generic,
    impl_scoped_client, parse_i64_range, plan_scoped_backup, plan_scoped_delete, plan_scoped_get,
    plan_scoped_list, plan_scoped_load, validate_list_edit_flags, validate_named_item_edit_flags,
    validate_opt_bool, validate_overrides,
};
use crate::commands::strata::{StrataPlan, parse_bool_flag, validate_ref};
use crate::error::CliError;
use crate::output::Format;
use crate::strata::connect;
use crate::strata::container::{ContainerScope, validate_explicit_container};
use crate::strata::crud::{json_string_array, run_create, run_update};
use crate::strata::input::{
    SecretInput, apply_json_list_edits, parse_kv_object, parse_list, resolve_secret,
    validate_secret_flags,
};
use crate::strata::render::Column;
use scm::strata::identity::{
    AuthenticationProfileClient, KerberosServerProfileClient, LdapServerProfileClient,
    RadiusServerProfileClient, SamlServerProfileClient, TacacsServerProfileClient, models,
};
use scm::strata::{Container, StrataClient};
use serde_json::{Map, Value, json};

// ---------------------------------------------------------------------------
// ScopedCrudClient implementations for all 6 identity profile clients
// ---------------------------------------------------------------------------

const COLS_AUTH_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "USER DOMAIN",
        field: "user_domain",
    },
    Column {
        header: "ALLOW LIST",
        field: "allow_list",
    },
];

const COLS_SERVER_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "SERVERS",
        field: "server",
    },
    Column {
        header: "FOLDER",
        field: "folder",
    },
];

const COLS_LDAP_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "TYPE",
        field: "ldap_type",
    },
    Column {
        header: "BASE DN",
        field: "base",
    },
];

const COLS_SAML_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "ENTITY ID",
        field: "entity_id",
    },
    Column {
        header: "SSO URL",
        field: "sso_url",
    },
];

impl_scoped_client!(
    AuthenticationProfileClient,
    create: models::authentication_profiles::AuthenticationProfileCreateModel,
    update: models::authentication_profiles::AuthenticationProfileUpdateModel,
    response: models::authentication_profiles::AuthenticationProfileResponseModel,
    singular: "auth-profile",
    plural: "auth-profiles",
    title: "Authentication Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_AUTH_PROFILE
);
impl_scoped_client!(
    KerberosServerProfileClient,
    create: models::kerberos_server_profiles::KerberosServerProfileCreateModel,
    update: models::kerberos_server_profiles::KerberosServerProfileUpdateModel,
    response: models::kerberos_server_profiles::KerberosServerProfileResponseModel,
    singular: "kerberos-profile",
    plural: "kerberos-profiles",
    title: "Kerberos Server Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SERVER_PROFILE
);
impl_scoped_client!(
    LdapServerProfileClient,
    create: models::ldap_server_profiles::LdapServerProfileCreateModel,
    update: models::ldap_server_profiles::LdapServerProfileUpdateModel,
    response: models::ldap_server_profiles::LdapServerProfileResponseModel,
    singular: "ldap-profile",
    plural: "ldap-profiles",
    title: "LDAP Server Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_LDAP_PROFILE
);
impl_scoped_client!(
    RadiusServerProfileClient,
    create: models::radius_server_profiles::RadiusServerProfileCreateModel,
    update: models::radius_server_profiles::RadiusServerProfileUpdateModel,
    response: models::radius_server_profiles::RadiusServerProfileResponseModel,
    singular: "radius-profile",
    plural: "radius-profiles",
    title: "RADIUS Server Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SERVER_PROFILE
);
impl_scoped_client!(
    SamlServerProfileClient,
    create: models::saml_server_profiles::SamlServerProfileCreateModel,
    update: models::saml_server_profiles::SamlServerProfileUpdateModel,
    response: models::saml_server_profiles::SamlServerProfileResponseModel,
    singular: "saml-profile",
    plural: "saml-profiles",
    title: "SAML Server Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SAML_PROFILE
);
impl_scoped_client!(
    TacacsServerProfileClient,
    create: models::tacacs_server_profiles::TacacsServerProfileCreateModel,
    update: models::tacacs_server_profiles::TacacsServerProfileUpdateModel,
    response: models::tacacs_server_profiles::TacacsServerProfileResponseModel,
    singular: "tacacs-profile",
    plural: "tacacs-profiles",
    title: "TACACS+ Server Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SERVER_PROFILE
);

// ---------------------------------------------------------------------------
// Validated execution plans
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum IdentityKind {
    Auth,
    Kerberos,
    Ldap,
    Radius,
    Saml,
    Tacacs,
}

pub enum IdentityPlan {
    Generic {
        kind: IdentityKind,
        op: ScopedGenericOp,
    },
    AuthCreate {
        container: Option<Container>,
        args: Box<AuthProfileCreateArgs>,
        format: Format,
    },
    AuthUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<AuthProfileUpdateArgs>,
        format: Format,
    },
    KerberosCreate {
        container: Option<Container>,
        args: Box<KerberosProfileCreateArgs>,
        format: Format,
    },
    KerberosUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<KerberosProfileUpdateArgs>,
        format: Format,
    },
    LdapCreate {
        container: Option<Container>,
        args: Box<LdapProfileCreateArgs>,
        format: Format,
    },
    LdapUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<LdapProfileUpdateArgs>,
        format: Format,
    },
    RadiusCreate {
        container: Option<Container>,
        args: Box<RadiusProfileCreateArgs>,
        format: Format,
    },
    RadiusUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<RadiusProfileUpdateArgs>,
        format: Format,
    },
    SamlCreate {
        container: Option<Container>,
        args: Box<SamlProfileCreateArgs>,
        format: Format,
    },
    SamlUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<SamlProfileUpdateArgs>,
        format: Format,
    },
    TacacsCreate {
        container: Option<Container>,
        args: Box<TacacsProfileCreateArgs>,
        format: Format,
    },
    TacacsUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<TacacsProfileUpdateArgs>,
        format: Format,
    },
}

// ---------------------------------------------------------------------------
// Local planning (exit code 2 before reading tenant)
// ---------------------------------------------------------------------------

pub fn plan(
    command: &IdentityCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let format = explicit_output.unwrap_or(Format::Pretty);
    let scope = ContainerScope::FolderSnippetDevice;
    let planned = match command {
        IdentityCommand::AuthProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "identity",
                    "auth-profiles",
                ]));
            }
            Some(AuthProfilesCommand::List(a)) => {
                plan_id_list(IdentityKind::Auth, a, explicit_output)?
            }
            Some(AuthProfilesCommand::Get(a)) => {
                plan_id_get(IdentityKind::Auth, a, explicit_output)?
            }
            Some(AuthProfilesCommand::Delete(a)) => plan_id_delete(IdentityKind::Auth, a, format)?,
            Some(AuthProfilesCommand::Backup(a)) => plan_id_backup(IdentityKind::Auth, a)?,
            Some(AuthProfilesCommand::Load(a)) => plan_id_load(IdentityKind::Auth, a, format)?,
            Some(AuthProfilesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_auth_create(a)?;
                IdentityPlan::AuthCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(AuthProfilesCommand::Update(a)) => {
                let reference = validate_ref("authentication profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_auth_update(a)?;
                IdentityPlan::AuthUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        IdentityCommand::KerberosProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "identity",
                    "kerberos-profiles",
                ]));
            }
            Some(KerberosProfilesCommand::List(a)) => {
                plan_id_list(IdentityKind::Kerberos, a, explicit_output)?
            }
            Some(KerberosProfilesCommand::Get(a)) => {
                plan_id_get(IdentityKind::Kerberos, a, explicit_output)?
            }
            Some(KerberosProfilesCommand::Delete(a)) => {
                plan_id_delete(IdentityKind::Kerberos, a, format)?
            }
            Some(KerberosProfilesCommand::Backup(a)) => plan_id_backup(IdentityKind::Kerberos, a)?,
            Some(KerberosProfilesCommand::Load(a)) => {
                plan_id_load(IdentityKind::Kerberos, a, format)?
            }
            Some(KerberosProfilesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_kerberos_create(a)?;
                IdentityPlan::KerberosCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(KerberosProfilesCommand::Update(a)) => {
                let reference = validate_ref("Kerberos server profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_kerberos_update(a)?;
                IdentityPlan::KerberosUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        IdentityCommand::LdapProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "identity",
                    "ldap-profiles",
                ]));
            }
            Some(LdapProfilesCommand::List(a)) => {
                plan_id_list(IdentityKind::Ldap, a, explicit_output)?
            }
            Some(LdapProfilesCommand::Get(a)) => {
                plan_id_get(IdentityKind::Ldap, a, explicit_output)?
            }
            Some(LdapProfilesCommand::Delete(a)) => plan_id_delete(IdentityKind::Ldap, a, format)?,
            Some(LdapProfilesCommand::Backup(a)) => plan_id_backup(IdentityKind::Ldap, a)?,
            Some(LdapProfilesCommand::Load(a)) => plan_id_load(IdentityKind::Ldap, a, format)?,
            Some(LdapProfilesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_ldap_create(a)?;
                IdentityPlan::LdapCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(LdapProfilesCommand::Update(a)) => {
                let reference = validate_ref("LDAP server profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_ldap_update(a)?;
                IdentityPlan::LdapUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        IdentityCommand::RadiusProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "identity",
                    "radius-profiles",
                ]));
            }
            Some(RadiusProfilesCommand::List(a)) => {
                plan_id_list(IdentityKind::Radius, a, explicit_output)?
            }
            Some(RadiusProfilesCommand::Get(a)) => {
                plan_id_get(IdentityKind::Radius, a, explicit_output)?
            }
            Some(RadiusProfilesCommand::Delete(a)) => {
                plan_id_delete(IdentityKind::Radius, a, format)?
            }
            Some(RadiusProfilesCommand::Backup(a)) => plan_id_backup(IdentityKind::Radius, a)?,
            Some(RadiusProfilesCommand::Load(a)) => plan_id_load(IdentityKind::Radius, a, format)?,
            Some(RadiusProfilesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_radius_create(a)?;
                IdentityPlan::RadiusCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(RadiusProfilesCommand::Update(a)) => {
                let reference = validate_ref("RADIUS server profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_radius_update(a)?;
                IdentityPlan::RadiusUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        IdentityCommand::SamlProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "identity",
                    "saml-profiles",
                ]));
            }
            Some(SamlProfilesCommand::List(a)) => {
                plan_id_list(IdentityKind::Saml, a, explicit_output)?
            }
            Some(SamlProfilesCommand::Get(a)) => {
                plan_id_get(IdentityKind::Saml, a, explicit_output)?
            }
            Some(SamlProfilesCommand::Delete(a)) => plan_id_delete(IdentityKind::Saml, a, format)?,
            Some(SamlProfilesCommand::Backup(a)) => plan_id_backup(IdentityKind::Saml, a)?,
            Some(SamlProfilesCommand::Load(a)) => plan_id_load(IdentityKind::Saml, a, format)?,
            Some(SamlProfilesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_saml_create(a)?;
                IdentityPlan::SamlCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(SamlProfilesCommand::Update(a)) => {
                let reference = validate_ref("SAML server profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_saml_update(a)?;
                IdentityPlan::SamlUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        IdentityCommand::TacacsProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "identity",
                    "tacacs-profiles",
                ]));
            }
            Some(TacacsProfilesCommand::List(a)) => {
                plan_id_list(IdentityKind::Tacacs, a, explicit_output)?
            }
            Some(TacacsProfilesCommand::Get(a)) => {
                plan_id_get(IdentityKind::Tacacs, a, explicit_output)?
            }
            Some(TacacsProfilesCommand::Delete(a)) => {
                plan_id_delete(IdentityKind::Tacacs, a, format)?
            }
            Some(TacacsProfilesCommand::Backup(a)) => plan_id_backup(IdentityKind::Tacacs, a)?,
            Some(TacacsProfilesCommand::Load(a)) => plan_id_load(IdentityKind::Tacacs, a, format)?,
            Some(TacacsProfilesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_tacacs_create(a)?;
                IdentityPlan::TacacsCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(TacacsProfilesCommand::Update(a)) => {
                let reference = validate_ref("TACACS+ server profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_tacacs_update(a)?;
                IdentityPlan::TacacsUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
    };
    Ok(StrataPlan::Identity(Box::new(planned)))
}

fn plan_id_list(
    kind: IdentityKind,
    args: &ScopedListArgs,
    explicit_output: Option<Format>,
) -> Result<IdentityPlan, CliError> {
    Ok(IdentityPlan::Generic {
        kind,
        op: plan_scoped_list(ContainerScope::FolderSnippetDevice, args, explicit_output)?,
    })
}

fn plan_id_get(
    kind: IdentityKind,
    args: &ScopedGetArgs,
    explicit_output: Option<Format>,
) -> Result<IdentityPlan, CliError> {
    Ok(IdentityPlan::Generic {
        kind,
        op: plan_scoped_get(ContainerScope::FolderSnippetDevice, args, explicit_output)?,
    })
}

fn plan_id_delete(
    kind: IdentityKind,
    args: &ScopedDeleteArgs,
    format: Format,
) -> Result<IdentityPlan, CliError> {
    Ok(IdentityPlan::Generic {
        kind,
        op: plan_scoped_delete(ContainerScope::FolderSnippetDevice, args, format)?,
    })
}

fn plan_id_backup(kind: IdentityKind, args: &ScopedBackupArgs) -> Result<IdentityPlan, CliError> {
    Ok(IdentityPlan::Generic {
        kind,
        op: plan_scoped_backup(ContainerScope::FolderSnippetDevice, args)?,
    })
}

fn plan_id_load(
    kind: IdentityKind,
    args: &ScopedLoadArgs,
    format: Format,
) -> Result<IdentityPlan, CliError> {
    Ok(IdentityPlan::Generic {
        kind,
        op: plan_scoped_load(ContainerScope::FolderSnippetDevice, args, format)?,
    })
}

// ---------------------------------------------------------------------------
// Execution (resolves & registers secrets BEFORE connect() for full redaction)
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: IdentityPlan) -> Result<(), CliError> {
    // Resolve any secret flags UP FRONT before `connect()` so `StrataClients::build`
    // captures them in its `SecretSet` snapshot for DebugTransport and error scrubbing.
    let resolved_secret = match &plan {
        IdentityPlan::LdapCreate { args, .. } => resolve_secret(
            &ldap_secret_spec(
                args.bind_password.as_deref(),
                args.bind_password_stdin,
                args.bind_password_file.as_deref(),
                args.bind_password_prompt,
            ),
            invocation,
        )?,
        IdentityPlan::LdapUpdate { args, .. } => resolve_secret(
            &ldap_secret_spec(
                args.bind_password.as_deref(),
                args.bind_password_stdin,
                args.bind_password_file.as_deref(),
                args.bind_password_prompt,
            ),
            invocation,
        )?,
        IdentityPlan::RadiusCreate { args, .. } => {
            register_inline_server_secrets(&args.server, invocation);
            resolve_secret(
                &server_secret_spec(
                    "RADIUS shared secret",
                    args.server_secret.as_deref(),
                    args.server_secret_stdin,
                    args.server_secret_file.as_deref(),
                    args.server_secret_prompt,
                ),
                invocation,
            )?
        }
        IdentityPlan::RadiusUpdate { args, .. } => {
            register_inline_server_secrets(&args.server, invocation);
            register_inline_server_secrets(&args.add_server, invocation);
            resolve_secret(
                &server_secret_spec(
                    "RADIUS shared secret",
                    args.server_secret.as_deref(),
                    args.server_secret_stdin,
                    args.server_secret_file.as_deref(),
                    args.server_secret_prompt,
                ),
                invocation,
            )?
        }
        IdentityPlan::TacacsCreate { args, .. } => {
            register_inline_server_secrets(&args.server, invocation);
            resolve_secret(
                &server_secret_spec(
                    "TACACS+ shared secret",
                    args.server_secret.as_deref(),
                    args.server_secret_stdin,
                    args.server_secret_file.as_deref(),
                    args.server_secret_prompt,
                ),
                invocation,
            )?
        }
        IdentityPlan::TacacsUpdate { args, .. } => {
            register_inline_server_secrets(&args.server, invocation);
            register_inline_server_secrets(&args.add_server, invocation);
            resolve_secret(
                &server_secret_spec(
                    "TACACS+ shared secret",
                    args.server_secret.as_deref(),
                    args.server_secret_stdin,
                    args.server_secret_file.as_deref(),
                    args.server_secret_prompt,
                ),
                invocation,
            )?
        }
        _ => None,
    };

    let conn = connect(invocation, None).await?;
    let default_folder = conn
        .config
        .effective_str("strataDefaultFolder")
        .map(str::to_owned);
    let default_output = conn.config.default_output().map(str::to_owned);
    let strata: &StrataClient = &conn.clients.strata;

    match plan {
        IdentityPlan::Generic { kind, op } => {
            run_identity_generic(
                strata,
                invocation,
                default_folder.as_deref(),
                default_output.as_deref(),
                kind,
                op,
            )
            .await
        }
        IdentityPlan::AuthCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.authentication_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| populate_auth_create(obj, &args),
            )
            .await
        }
        IdentityPlan::AuthUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.authentication_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| mutate_auth_update(obj, &args),
            )
            .await
        }
        IdentityPlan::KerberosCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.kerberos_server_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| populate_kerberos_create(obj, &args),
            )
            .await
        }
        IdentityPlan::KerberosUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.kerberos_server_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| mutate_kerberos_update(obj, &args),
            )
            .await
        }
        IdentityPlan::LdapCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.ldap_server_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| populate_ldap_create(obj, &args, resolved_secret.as_deref()),
            )
            .await
        }
        IdentityPlan::LdapUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.ldap_server_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| mutate_ldap_update(obj, &args, resolved_secret.as_deref()),
            )
            .await
        }
        IdentityPlan::RadiusCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.radius_server_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| populate_radius_create(obj, &args, resolved_secret.as_deref()),
            )
            .await
        }
        IdentityPlan::RadiusUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.radius_server_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| mutate_radius_update(obj, &args, resolved_secret.as_deref()),
            )
            .await
        }
        IdentityPlan::SamlCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.saml_server_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| populate_saml_create(obj, &args),
            )
            .await
        }
        IdentityPlan::SamlUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.saml_server_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| mutate_saml_update(obj, &args),
            )
            .await
        }
        IdentityPlan::TacacsCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.tacacs_server_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| populate_tacacs_create(obj, &args, resolved_secret.as_deref()),
            )
            .await
        }
        IdentityPlan::TacacsUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.tacacs_server_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| mutate_tacacs_update(obj, &args, resolved_secret.as_deref()),
            )
            .await
        }
    }
}

async fn run_identity_generic(
    strata: &StrataClient,
    invocation: &mut Invocation,
    default_folder: Option<&str>,
    default_output: Option<&str>,
    kind: IdentityKind,
    op: ScopedGenericOp,
) -> Result<(), CliError> {
    match kind {
        IdentityKind::Auth => {
            dispatch_scoped_generic(
                &strata.authentication_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        IdentityKind::Kerberos => {
            dispatch_scoped_generic(
                &strata.kerberos_server_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        IdentityKind::Ldap => {
            dispatch_scoped_generic(
                &strata.ldap_server_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        IdentityKind::Radius => {
            dispatch_scoped_generic(
                &strata.radius_server_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        IdentityKind::Saml => {
            dispatch_scoped_generic(
                &strata.saml_server_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        IdentityKind::Tacacs => {
            dispatch_scoped_generic(
                &strata.tacacs_server_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
    }
}

// ---------------------------------------------------------------------------
// Shared identity helpers
// ---------------------------------------------------------------------------

fn ldap_secret_spec<'a>(
    argv: Option<&'a str>,
    from_stdin: bool,
    from_file: Option<&'a str>,
    prompt: bool,
) -> SecretInput<'a> {
    SecretInput {
        label: "LDAP bind password",
        flag: "bind-password",
        argv,
        from_stdin,
        from_file,
        required: prompt,
    }
}

fn server_secret_spec<'a>(
    label: &'a str,
    argv: Option<&'a str>,
    from_stdin: bool,
    from_file: Option<&'a str>,
    prompt: bool,
) -> SecretInput<'a> {
    SecretInput {
        label,
        flag: "server-secret",
        argv,
        from_stdin,
        from_file,
        required: prompt,
    }
}

fn validate_secret_prompt_combo(
    flag: &str,
    argv: Option<&str>,
    from_stdin: bool,
    from_file: Option<&str>,
    prompt: bool,
) -> Result<(), CliError> {
    if prompt && (argv.is_some() || from_stdin || from_file.is_some()) {
        return Err(CliError::usage(format!(
            "--{flag}-prompt cannot be combined with --{flag}, --{flag}-stdin, or --{flag}-file"
        )));
    }
    Ok(())
}

fn register_inline_server_secrets(specs: &[String], invocation: &mut Invocation) {
    let mut warned = false;
    for raw in specs {
        if let Ok(map) = parse_kv_object(raw, "--server")
            && let Some(secret) = map.get("secret").and_then(Value::as_str)
            && !secret.is_empty()
        {
            invocation.secrets.add(secret);
            if !warned {
                invocation.output.warning(
                    "Passing secret=... inside --server exposes secrets in process lists; prefer --server-secret-stdin or --server-secret-file <path>",
                );
                warned = true;
            }
        }
    }
}

fn inject_secret_into_servers(
    obj: &mut Map<String, Value>,
    secret: &str,
    overwrite_existing: bool,
) {
    if let Some(Value::Array(servers)) = obj.get_mut("server") {
        for srv in servers {
            if let Some(map) = srv.as_object_mut()
                && (overwrite_existing || !map.contains_key("secret"))
            {
                map.insert("secret".into(), Value::String(secret.to_owned()));
            }
        }
    }
}

fn parse_named_server_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let map = parse_kv_object(spec, flag)?;
    if map
        .get("name")
        .and_then(Value::as_str)
        .is_none_or(|n| n.trim().is_empty())
    {
        return Err(CliError::usage(format!(
            "Invalid {flag}: every server must specify a non-empty name=..."
        )));
    }
    Ok(map)
}

fn validate_opt_clear(flag: &str, present: bool, clear: bool) -> Result<(), CliError> {
    if present && clear {
        return Err(CliError::usage(format!(
            "--{flag} cannot be combined with --clear-{flag}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 1. auth-profiles
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn build_auth_method(
    method: Option<&str>,
    server_profile: Option<&str>,
    realm: Option<&str>,
    login_attribute: Option<&str>,
    passwd_exp_days: Option<&str>,
    checkgroup: Option<&str>,
    certificate_profile: Option<&str>,
    enable_single_logout: Option<&str>,
    request_signing_certificate: Option<&str>,
    attribute_name_username: Option<&str>,
    attribute_name_usergroup: Option<&str>,
    method_spec: Option<&str>,
) -> Result<Option<Value>, CliError> {
    if let Some(spec) = method_spec {
        if method.is_some() {
            return Err(CliError::usage(
                "--method and --method-spec are mutually exclusive",
            ));
        }
        return Ok(Some(Value::Object(parse_kv_object(spec, "--method-spec")?)));
    }
    let Some(raw_method) = method else {
        return Ok(None);
    };
    let key = match raw_method.to_ascii_lowercase().as_str() {
        "cloud" => "cloud",
        "local-database" | "local_database" => "local_database",
        "kerberos" => "kerberos",
        "ldap" => "ldap",
        "radius" => "radius",
        "saml-idp" | "saml_idp" => "saml_idp",
        "tacplus" | "tacacs" => "tacplus",
        _ => {
            return Err(CliError::usage(format!(
                "Invalid --method '{raw_method}': expected cloud, local-database, kerberos, ldap, radius, saml-idp, or tacplus"
            )));
        }
    };
    let mut inner = Map::new();
    match key {
        "cloud" | "local_database" => {}
        "kerberos" => {
            if let Some(sp) = server_profile {
                inner.insert("server_profile".into(), Value::String(sp.to_owned()));
            }
            if let Some(r) = realm {
                inner.insert("realm".into(), Value::String(r.to_owned()));
            }
        }
        "ldap" => {
            if let Some(sp) = server_profile {
                inner.insert("server_profile".into(), Value::String(sp.to_owned()));
            }
            if let Some(attr) = login_attribute {
                inner.insert("login_attribute".into(), Value::String(attr.to_owned()));
            }
            if let Some(days) = passwd_exp_days {
                let n = parse_i64_range("--passwd-exp-days", days, 0, 999)?;
                inner.insert("passwd_exp_days".into(), json!(n));
            }
        }
        "radius" | "tacplus" => {
            if let Some(sp) = server_profile {
                inner.insert("server_profile".into(), Value::String(sp.to_owned()));
            }
            if let Some(cg) = checkgroup {
                inner.insert(
                    "checkgroup".into(),
                    Value::Bool(parse_bool_flag("--checkgroup", cg)?),
                );
            }
        }
        "saml_idp" => {
            if let Some(sp) = server_profile {
                inner.insert("server_profile".into(), Value::String(sp.to_owned()));
            }
            if let Some(cp) = certificate_profile {
                inner.insert("certificate_profile".into(), Value::String(cp.to_owned()));
            }
            if let Some(slo) = enable_single_logout {
                inner.insert(
                    "enable_single_logout".into(),
                    Value::Bool(parse_bool_flag("--enable-single-logout", slo)?),
                );
            }
            if let Some(cert) = request_signing_certificate {
                inner.insert(
                    "request_signing_certificate".into(),
                    Value::String(cert.to_owned()),
                );
            }
            if let Some(u) = attribute_name_username {
                inner.insert(
                    "attribute_name_username".into(),
                    Value::String(u.to_owned()),
                );
            }
            if let Some(g) = attribute_name_usergroup {
                inner.insert(
                    "attribute_name_usergroup".into(),
                    Value::String(g.to_owned()),
                );
            }
        }
        _ => unreachable!(),
    }
    let mut wrapper = Map::new();
    wrapper.insert(key.into(), Value::Object(inner));
    Ok(Some(Value::Object(wrapper)))
}

fn validate_auth_create(args: &AuthProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref fa) = args.failed_attempts {
        parse_i64_range("--failed-attempts", fa, 0, 10)?;
    }
    if let Some(ref lt) = args.lockout_time {
        parse_i64_range("--lockout-time", lt, 0, 60)?;
    }
    build_auth_method(
        args.method.as_deref(),
        args.server_profile.as_deref(),
        args.realm.as_deref(),
        args.login_attribute.as_deref(),
        args.passwd_exp_days.as_deref(),
        args.checkgroup.as_deref(),
        args.certificate_profile.as_deref(),
        args.enable_single_logout.as_deref(),
        args.request_signing_certificate.as_deref(),
        args.attribute_name_username.as_deref(),
        args.attribute_name_usergroup.as_deref(),
        args.method_spec.as_deref(),
    )?;
    if let Some(ref mfa) = args.multi_factor_auth {
        parse_kv_object(mfa, "--multi-factor-auth")?;
    }
    if let Some(ref sso) = args.single_sign_on {
        parse_kv_object(sso, "--single-sign-on")?;
    }
    Ok(())
}

fn populate_auth_create(
    obj: &mut Map<String, Value>,
    args: &AuthProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.allow_list.is_empty() {
        obj.insert(
            "allow_list".into(),
            json_string_array(&parse_list(&args.allow_list)),
        );
    }
    if let Some(ref ud) = args.user_domain {
        obj.insert("user_domain".into(), Value::String(ud.clone()));
    }
    if let Some(ref um) = args.username_modifier {
        obj.insert("username_modifier".into(), Value::String(um.clone()));
    }
    if args.failed_attempts.is_some() || args.lockout_time.is_some() {
        let mut lockout = Map::new();
        if let Some(ref fa) = args.failed_attempts {
            lockout.insert(
                "failed_attempts".into(),
                json!(parse_i64_range("--failed-attempts", fa, 0, 10)?),
            );
        }
        if let Some(ref lt) = args.lockout_time {
            lockout.insert(
                "lockout_time".into(),
                json!(parse_i64_range("--lockout-time", lt, 0, 60)?),
            );
        }
        obj.insert("lockout".into(), Value::Object(lockout));
    }
    if let Some(method) = build_auth_method(
        args.method.as_deref(),
        args.server_profile.as_deref(),
        args.realm.as_deref(),
        args.login_attribute.as_deref(),
        args.passwd_exp_days.as_deref(),
        args.checkgroup.as_deref(),
        args.certificate_profile.as_deref(),
        args.enable_single_logout.as_deref(),
        args.request_signing_certificate.as_deref(),
        args.attribute_name_username.as_deref(),
        args.attribute_name_usergroup.as_deref(),
        args.method_spec.as_deref(),
    )? {
        obj.insert("method".into(), method);
    }
    if let Some(ref mfa) = args.multi_factor_auth {
        obj.insert(
            "multi_factor_auth".into(),
            Value::Object(parse_kv_object(mfa, "--multi-factor-auth")?),
        );
    }
    if let Some(ref sso) = args.single_sign_on {
        obj.insert(
            "single_sign_on".into(),
            Value::Object(parse_kv_object(sso, "--single-sign-on")?),
        );
    }
    Ok(())
}

fn validate_auth_update(args: &AuthProfileUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.allow_list,
        &args.add_allow_list,
        &args.remove_allow_list,
        args.clear_allow_lists,
        "allow-list",
    )?;
    validate_opt_clear(
        "user-domain",
        args.user_domain.is_some(),
        args.clear_user_domain,
    )?;
    validate_opt_clear(
        "username-modifier",
        args.username_modifier.is_some(),
        args.clear_username_modifier,
    )?;
    validate_opt_clear(
        "lockout",
        args.failed_attempts.is_some() || args.lockout_time.is_some(),
        args.clear_lockout,
    )?;
    if let Some(ref fa) = args.failed_attempts {
        parse_i64_range("--failed-attempts", fa, 0, 10)?;
    }
    if let Some(ref lt) = args.lockout_time {
        parse_i64_range("--lockout-time", lt, 0, 60)?;
    }
    validate_opt_clear(
        "method",
        args.method.is_some() || args.method_spec.is_some(),
        args.clear_method,
    )?;
    build_auth_method(
        args.method.as_deref(),
        args.server_profile.as_deref(),
        args.realm.as_deref(),
        args.login_attribute.as_deref(),
        args.passwd_exp_days.as_deref(),
        args.checkgroup.as_deref(),
        args.certificate_profile.as_deref(),
        args.enable_single_logout.as_deref(),
        args.request_signing_certificate.as_deref(),
        args.attribute_name_username.as_deref(),
        args.attribute_name_usergroup.as_deref(),
        args.method_spec.as_deref(),
    )?;
    validate_opt_clear(
        "multi-factor-auth",
        args.multi_factor_auth.is_some(),
        args.clear_multi_factor_auth,
    )?;
    if let Some(ref mfa) = args.multi_factor_auth {
        parse_kv_object(mfa, "--multi-factor-auth")?;
    }
    validate_opt_clear(
        "single-sign-on",
        args.single_sign_on.is_some(),
        args.clear_single_sign_on,
    )?;
    if let Some(ref sso) = args.single_sign_on {
        parse_kv_object(sso, "--single-sign-on")?;
    }
    Ok(())
}

fn mutate_auth_update(
    obj: &mut Map<String, Value>,
    args: &AuthProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_json_list_edits(
        obj,
        "allow_list",
        &args.allow_list,
        &args.add_allow_list,
        &args.remove_allow_list,
        args.clear_allow_lists,
        "allow-list",
    )?;
    if args.clear_user_domain {
        obj.remove("user_domain");
    } else if let Some(ref ud) = args.user_domain {
        obj.insert("user_domain".into(), Value::String(ud.clone()));
    }
    if args.clear_username_modifier {
        obj.remove("username_modifier");
    } else if let Some(ref um) = args.username_modifier {
        obj.insert("username_modifier".into(), Value::String(um.clone()));
    }
    if args.clear_lockout {
        obj.remove("lockout");
    } else if args.failed_attempts.is_some() || args.lockout_time.is_some() {
        let mut lockout = obj
            .get("lockout")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(ref fa) = args.failed_attempts {
            lockout.insert(
                "failed_attempts".into(),
                json!(parse_i64_range("--failed-attempts", fa, 0, 10)?),
            );
        }
        if let Some(ref lt) = args.lockout_time {
            lockout.insert(
                "lockout_time".into(),
                json!(parse_i64_range("--lockout-time", lt, 0, 60)?),
            );
        }
        obj.insert("lockout".into(), Value::Object(lockout));
    }
    if args.clear_method {
        obj.remove("method");
    } else if let Some(method) = build_auth_method(
        args.method.as_deref(),
        args.server_profile.as_deref(),
        args.realm.as_deref(),
        args.login_attribute.as_deref(),
        args.passwd_exp_days.as_deref(),
        args.checkgroup.as_deref(),
        args.certificate_profile.as_deref(),
        args.enable_single_logout.as_deref(),
        args.request_signing_certificate.as_deref(),
        args.attribute_name_username.as_deref(),
        args.attribute_name_usergroup.as_deref(),
        args.method_spec.as_deref(),
    )? {
        obj.insert("method".into(), method);
    }
    if args.clear_multi_factor_auth {
        obj.remove("multi_factor_auth");
    } else if let Some(ref mfa) = args.multi_factor_auth {
        obj.insert(
            "multi_factor_auth".into(),
            Value::Object(parse_kv_object(mfa, "--multi-factor-auth")?),
        );
    }
    if args.clear_single_sign_on {
        obj.remove("single_sign_on");
    } else if let Some(ref sso) = args.single_sign_on {
        obj.insert(
            "single_sign_on".into(),
            Value::Object(parse_kv_object(sso, "--single-sign-on")?),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. kerberos-profiles
// ---------------------------------------------------------------------------

fn validate_kerberos_create(args: &KerberosProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    Ok(())
}

fn populate_kerberos_create(
    obj: &mut Map<String, Value>,
    args: &KerberosProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.server.is_empty() {
        let mut servers = Vec::with_capacity(args.server.len());
        for s in &args.server {
            servers.push(Value::Object(parse_named_server_spec(s, "--server")?));
        }
        obj.insert("server".into(), Value::Array(servers));
    }
    Ok(())
}

fn validate_kerberos_update(args: &KerberosProfileUpdateArgs) -> Result<(), CliError> {
    validate_named_item_edit_flags(
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
    )?;
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    for s in &args.add_server {
        parse_named_server_spec(s, "--add-server")?;
    }
    Ok(())
}

fn mutate_kerberos_update(
    obj: &mut Map<String, Value>,
    args: &KerberosProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_named_item_edits(
        obj,
        "server",
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
        parse_named_server_spec,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 3. ldap-profiles
// ---------------------------------------------------------------------------

const LDAP_TYPES: &[&str] = &["active-directory", "e-directory", "sun", "other"];

fn validate_ldap_create(args: &LdapProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    if let Some(ref lt) = args.ldap_type
        && !LDAP_TYPES.contains(&lt.as_str())
    {
        return Err(CliError::usage(format!(
            "Invalid --ldap-type '{lt}': expected one of {}",
            LDAP_TYPES.join(", ")
        )));
    }
    validate_secret_prompt_combo(
        "bind-password",
        args.bind_password.as_deref(),
        args.bind_password_stdin,
        args.bind_password_file.as_deref(),
        args.bind_password_prompt,
    )?;
    validate_secret_flags(&ldap_secret_spec(
        args.bind_password.as_deref(),
        args.bind_password_stdin,
        args.bind_password_file.as_deref(),
        args.bind_password_prompt,
    ))?;
    if let Some(ref ri) = args.retry_interval {
        parse_i64_range("--retry-interval", ri, 60, 86_400)?;
    }
    if let Some(ref tl) = args.timelimit {
        parse_i64_range("--timelimit", tl, 1, 120)?;
    }
    validate_opt_bool("--ssl", args.ssl.as_deref())?;
    validate_opt_bool(
        "--verify-server-certificate",
        args.verify_server_certificate.as_deref(),
    )?;
    Ok(())
}

fn populate_ldap_create(
    obj: &mut Map<String, Value>,
    args: &LdapProfileCreateArgs,
    bind_password: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.server.is_empty() {
        let mut servers = Vec::with_capacity(args.server.len());
        for s in &args.server {
            servers.push(Value::Object(parse_named_server_spec(s, "--server")?));
        }
        obj.insert("server".into(), Value::Array(servers));
    }
    if let Some(ref lt) = args.ldap_type {
        obj.insert("ldap_type".into(), Value::String(lt.clone()));
    }
    if let Some(ref base) = args.base {
        obj.insert("base".into(), Value::String(base.clone()));
    }
    if let Some(ref dn) = args.bind_dn {
        obj.insert("bind_dn".into(), Value::String(dn.clone()));
    }
    if let Some(pw) = bind_password {
        obj.insert("bind_password".into(), Value::String(pw.to_owned()));
    }
    if let Some(ref bt) = args.bind_timelimit {
        obj.insert("bind_timelimit".into(), Value::String(bt.clone()));
    }
    if let Some(ref ri) = args.retry_interval {
        obj.insert(
            "retry_interval".into(),
            json!(parse_i64_range("--retry-interval", ri, 60, 86_400)?),
        );
    }
    if let Some(ref tl) = args.timelimit {
        obj.insert(
            "timelimit".into(),
            json!(parse_i64_range("--timelimit", tl, 1, 120)?),
        );
    }
    apply_opt_bool_field(obj, "ssl", "--ssl", args.ssl.as_deref())?;
    apply_opt_bool_field(
        obj,
        "verify_server_certificate",
        "--verify-server-certificate",
        args.verify_server_certificate.as_deref(),
    )?;
    Ok(())
}

fn validate_ldap_update(args: &LdapProfileUpdateArgs) -> Result<(), CliError> {
    validate_named_item_edit_flags(
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
    )?;
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    for s in &args.add_server {
        parse_named_server_spec(s, "--add-server")?;
    }
    if let Some(ref lt) = args.ldap_type
        && !LDAP_TYPES.contains(&lt.as_str())
    {
        return Err(CliError::usage(format!(
            "Invalid --ldap-type '{lt}': expected one of {}",
            LDAP_TYPES.join(", ")
        )));
    }
    validate_opt_clear("base", args.base.is_some(), args.clear_base)?;
    validate_opt_clear("bind-dn", args.bind_dn.is_some(), args.clear_bind_dn)?;
    let has_pw = args.bind_password.is_some()
        || args.bind_password_stdin
        || args.bind_password_file.is_some()
        || args.bind_password_prompt;
    validate_opt_clear("bind-password", has_pw, args.clear_bind_password)?;
    validate_secret_prompt_combo(
        "bind-password",
        args.bind_password.as_deref(),
        args.bind_password_stdin,
        args.bind_password_file.as_deref(),
        args.bind_password_prompt,
    )?;
    validate_secret_flags(&ldap_secret_spec(
        args.bind_password.as_deref(),
        args.bind_password_stdin,
        args.bind_password_file.as_deref(),
        args.bind_password_prompt,
    ))?;
    if let Some(ref ri) = args.retry_interval {
        parse_i64_range("--retry-interval", ri, 60, 86_400)?;
    }
    if let Some(ref tl) = args.timelimit {
        parse_i64_range("--timelimit", tl, 1, 120)?;
    }
    validate_opt_bool("--ssl", args.ssl.as_deref())?;
    validate_opt_bool(
        "--verify-server-certificate",
        args.verify_server_certificate.as_deref(),
    )?;
    Ok(())
}

fn mutate_ldap_update(
    obj: &mut Map<String, Value>,
    args: &LdapProfileUpdateArgs,
    bind_password: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_named_item_edits(
        obj,
        "server",
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
        parse_named_server_spec,
    )?;
    if let Some(ref lt) = args.ldap_type {
        obj.insert("ldap_type".into(), Value::String(lt.clone()));
    }
    if args.clear_base {
        obj.remove("base");
    } else if let Some(ref base) = args.base {
        obj.insert("base".into(), Value::String(base.clone()));
    }
    if args.clear_bind_dn {
        obj.remove("bind_dn");
    } else if let Some(ref dn) = args.bind_dn {
        obj.insert("bind_dn".into(), Value::String(dn.clone()));
    }
    if args.clear_bind_password {
        obj.remove("bind_password");
    } else if let Some(pw) = bind_password {
        obj.insert("bind_password".into(), Value::String(pw.to_owned()));
    }
    if let Some(ref bt) = args.bind_timelimit {
        obj.insert("bind_timelimit".into(), Value::String(bt.clone()));
    }
    if let Some(ref ri) = args.retry_interval {
        obj.insert(
            "retry_interval".into(),
            json!(parse_i64_range("--retry-interval", ri, 60, 86_400)?),
        );
    }
    if let Some(ref tl) = args.timelimit {
        obj.insert(
            "timelimit".into(),
            json!(parse_i64_range("--timelimit", tl, 1, 120)?),
        );
    }
    apply_opt_bool_field(obj, "ssl", "--ssl", args.ssl.as_deref())?;
    apply_opt_bool_field(
        obj,
        "verify_server_certificate",
        "--verify-server-certificate",
        args.verify_server_certificate.as_deref(),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 4. radius-profiles
// ---------------------------------------------------------------------------

fn build_radius_protocol(
    protocol: Option<&str>,
    protocol_spec: Option<&str>,
) -> Result<Option<Value>, CliError> {
    if protocol.is_some() && protocol_spec.is_some() {
        return Err(CliError::usage(
            "--protocol and --protocol-spec are mutually exclusive",
        ));
    }
    if let Some(spec) = protocol_spec {
        return Ok(Some(Value::Object(parse_kv_object(
            spec,
            "--protocol-spec",
        )?)));
    }
    let Some(raw) = protocol else {
        return Ok(None);
    };
    let key = match raw.to_ascii_lowercase().replace('-', "_").as_str() {
        "chap" => "CHAP",
        "pap" => "PAP",
        "eap_ttls_with_pap" => "EAP_TTLS_with_PAP",
        "peap_mschapv2" => "PEAP_MSCHAPv2",
        "peap_with_gtc" => "PEAP_with_GTC",
        _ => {
            return Err(CliError::usage(format!(
                "Invalid --protocol '{raw}': expected CHAP, PAP, EAP_TTLS_with_PAP, PEAP_MSCHAPv2, or PEAP_with_GTC"
            )));
        }
    };
    let mut map = Map::new();
    map.insert(key.into(), json!({}));
    Ok(Some(Value::Object(map)))
}

fn validate_radius_create(args: &RadiusProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    validate_secret_prompt_combo(
        "server-secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    )?;
    validate_secret_flags(&server_secret_spec(
        "RADIUS shared secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    ))?;
    build_radius_protocol(args.protocol.as_deref(), args.protocol_spec.as_deref())?;
    if let Some(ref t) = args.timeout {
        parse_i64_range("--timeout", t, 1, 120)?;
    }
    if let Some(ref r) = args.retries {
        parse_i64_range("--retries", r, 1, 5)?;
    }
    Ok(())
}

fn populate_radius_create(
    obj: &mut Map<String, Value>,
    args: &RadiusProfileCreateArgs,
    shared_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.server.is_empty() {
        let mut servers = Vec::with_capacity(args.server.len());
        for s in &args.server {
            servers.push(Value::Object(parse_named_server_spec(s, "--server")?));
        }
        obj.insert("server".into(), Value::Array(servers));
    }
    if let Some(secret) = shared_secret {
        inject_secret_into_servers(obj, secret, false);
    }
    if let Some(proto) =
        build_radius_protocol(args.protocol.as_deref(), args.protocol_spec.as_deref())?
    {
        obj.insert("protocol".into(), proto);
    }
    if let Some(ref t) = args.timeout {
        obj.insert(
            "timeout".into(),
            json!(parse_i64_range("--timeout", t, 1, 120)?),
        );
    }
    if let Some(ref r) = args.retries {
        obj.insert(
            "retries".into(),
            json!(parse_i64_range("--retries", r, 1, 5)?),
        );
    }
    Ok(())
}

fn validate_radius_update(args: &RadiusProfileUpdateArgs) -> Result<(), CliError> {
    validate_named_item_edit_flags(
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
    )?;
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    for s in &args.add_server {
        parse_named_server_spec(s, "--add-server")?;
    }
    validate_secret_prompt_combo(
        "server-secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    )?;
    validate_secret_flags(&server_secret_spec(
        "RADIUS shared secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    ))?;
    validate_opt_clear(
        "protocol",
        args.protocol.is_some() || args.protocol_spec.is_some(),
        args.clear_protocol,
    )?;
    build_radius_protocol(args.protocol.as_deref(), args.protocol_spec.as_deref())?;
    if let Some(ref t) = args.timeout {
        parse_i64_range("--timeout", t, 1, 120)?;
    }
    if let Some(ref r) = args.retries {
        parse_i64_range("--retries", r, 1, 5)?;
    }
    Ok(())
}

fn mutate_radius_update(
    obj: &mut Map<String, Value>,
    args: &RadiusProfileUpdateArgs,
    shared_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_named_item_edits(
        obj,
        "server",
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
        parse_named_server_spec,
    )?;
    if let Some(secret) = shared_secret {
        let rotate_all = args.server.is_empty() && args.add_server.is_empty();
        inject_secret_into_servers(obj, secret, rotate_all);
    }
    if args.clear_protocol {
        obj.remove("protocol");
    } else if let Some(proto) =
        build_radius_protocol(args.protocol.as_deref(), args.protocol_spec.as_deref())?
    {
        obj.insert("protocol".into(), proto);
    }
    if let Some(ref t) = args.timeout {
        obj.insert(
            "timeout".into(),
            json!(parse_i64_range("--timeout", t, 1, 120)?),
        );
    }
    if let Some(ref r) = args.retries {
        obj.insert(
            "retries".into(),
            json!(parse_i64_range("--retries", r, 1, 5)?),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 5. saml-profiles
// ---------------------------------------------------------------------------

const SAML_BINDINGS: &[&str] = &["post", "redirect"];

fn validate_saml_binding(flag: &str, raw: Option<&str>) -> Result<(), CliError> {
    if let Some(b) = raw
        && !SAML_BINDINGS.contains(&b)
    {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{b}': expected post or redirect"
        )));
    }
    Ok(())
}

fn validate_saml_create(args: &SamlProfileCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.certificate.is_none() {
            return Err(CliError::usage(
                "--certificate is required unless --file is given",
            ));
        }
        if args.entity_id.is_none() {
            return Err(CliError::usage(
                "--entity-id is required unless --file is given",
            ));
        }
        if args.sso_url.is_none() {
            return Err(CliError::usage(
                "--sso-url is required unless --file is given",
            ));
        }
        if args.sso_bindings.is_none() {
            return Err(CliError::usage(
                "--sso-bindings is required unless --file is given",
            ));
        }
    }
    validate_saml_binding("--sso-bindings", args.sso_bindings.as_deref())?;
    validate_saml_binding("--slo-bindings", args.slo_bindings.as_deref())?;
    if let Some(ref skew) = args.max_clock_skew {
        parse_i64_range("--max-clock-skew", skew, 1, 900)?;
    }
    validate_opt_bool(
        "--validate-idp-certificate",
        args.validate_idp_certificate.as_deref(),
    )?;
    validate_opt_bool(
        "--want-auth-requests-signed",
        args.want_auth_requests_signed.as_deref(),
    )?;
    Ok(())
}

fn populate_saml_create(
    obj: &mut Map<String, Value>,
    args: &SamlProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref cert) = args.certificate {
        obj.insert("certificate".into(), Value::String(cert.clone()));
    }
    if let Some(ref eid) = args.entity_id {
        obj.insert("entity_id".into(), Value::String(eid.clone()));
    }
    if let Some(ref url) = args.sso_url {
        obj.insert("sso_url".into(), Value::String(url.clone()));
    }
    if let Some(ref b) = args.sso_bindings {
        obj.insert("sso_bindings".into(), Value::String(b.clone()));
    }
    if let Some(ref b) = args.slo_bindings {
        obj.insert("slo_bindings".into(), Value::String(b.clone()));
    }
    if let Some(ref skew) = args.max_clock_skew {
        obj.insert(
            "max_clock_skew".into(),
            json!(parse_i64_range("--max-clock-skew", skew, 1, 900)?),
        );
    }
    apply_opt_bool_field(
        obj,
        "validate_idp_certificate",
        "--validate-idp-certificate",
        args.validate_idp_certificate.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "want_auth_requests_signed",
        "--want-auth-requests-signed",
        args.want_auth_requests_signed.as_deref(),
    )?;
    Ok(())
}

fn validate_saml_update(args: &SamlProfileUpdateArgs) -> Result<(), CliError> {
    validate_saml_binding("--sso-bindings", args.sso_bindings.as_deref())?;
    validate_opt_clear(
        "slo-bindings",
        args.slo_bindings.is_some(),
        args.clear_slo_bindings,
    )?;
    validate_saml_binding("--slo-bindings", args.slo_bindings.as_deref())?;
    if let Some(ref skew) = args.max_clock_skew {
        parse_i64_range("--max-clock-skew", skew, 1, 900)?;
    }
    validate_opt_bool(
        "--validate-idp-certificate",
        args.validate_idp_certificate.as_deref(),
    )?;
    validate_opt_bool(
        "--want-auth-requests-signed",
        args.want_auth_requests_signed.as_deref(),
    )?;
    Ok(())
}

fn mutate_saml_update(
    obj: &mut Map<String, Value>,
    args: &SamlProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref cert) = args.certificate {
        obj.insert("certificate".into(), Value::String(cert.clone()));
    }
    if let Some(ref eid) = args.entity_id {
        obj.insert("entity_id".into(), Value::String(eid.clone()));
    }
    if let Some(ref url) = args.sso_url {
        obj.insert("sso_url".into(), Value::String(url.clone()));
    }
    if let Some(ref b) = args.sso_bindings {
        obj.insert("sso_bindings".into(), Value::String(b.clone()));
    }
    if args.clear_slo_bindings {
        obj.remove("slo_bindings");
    } else if let Some(ref b) = args.slo_bindings {
        obj.insert("slo_bindings".into(), Value::String(b.clone()));
    }
    if let Some(ref skew) = args.max_clock_skew {
        obj.insert(
            "max_clock_skew".into(),
            json!(parse_i64_range("--max-clock-skew", skew, 1, 900)?),
        );
    }
    apply_opt_bool_field(
        obj,
        "validate_idp_certificate",
        "--validate-idp-certificate",
        args.validate_idp_certificate.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "want_auth_requests_signed",
        "--want-auth-requests-signed",
        args.want_auth_requests_signed.as_deref(),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 6. tacacs-profiles
// ---------------------------------------------------------------------------

fn normalize_tacacs_protocol(raw: &str) -> Result<&'static str, CliError> {
    match raw.to_ascii_uppercase().as_str() {
        "CHAP" => Ok("CHAP"),
        "PAP" => Ok("PAP"),
        _ => Err(CliError::usage(format!(
            "Invalid --protocol '{raw}': expected CHAP or PAP"
        ))),
    }
}

fn validate_tacacs_create(args: &TacacsProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    validate_secret_prompt_combo(
        "server-secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    )?;
    validate_secret_flags(&server_secret_spec(
        "TACACS+ shared secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    ))?;
    if let Some(ref p) = args.protocol {
        normalize_tacacs_protocol(p)?;
    }
    if let Some(ref t) = args.timeout {
        parse_i64_range("--timeout", t, 1, 30)?;
    }
    validate_opt_bool(
        "--use-single-connection",
        args.use_single_connection.as_deref(),
    )?;
    Ok(())
}

fn populate_tacacs_create(
    obj: &mut Map<String, Value>,
    args: &TacacsProfileCreateArgs,
    shared_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.server.is_empty() {
        let mut servers = Vec::with_capacity(args.server.len());
        for s in &args.server {
            servers.push(Value::Object(parse_named_server_spec(s, "--server")?));
        }
        obj.insert("server".into(), Value::Array(servers));
    }
    if let Some(secret) = shared_secret {
        inject_secret_into_servers(obj, secret, false);
    }
    if let Some(ref p) = args.protocol {
        obj.insert(
            "protocol".into(),
            Value::String(normalize_tacacs_protocol(p)?.into()),
        );
    }
    if let Some(ref t) = args.timeout {
        obj.insert(
            "timeout".into(),
            json!(parse_i64_range("--timeout", t, 1, 30)?),
        );
    }
    apply_opt_bool_field(
        obj,
        "use_single_connection",
        "--use-single-connection",
        args.use_single_connection.as_deref(),
    )?;
    Ok(())
}

fn validate_tacacs_update(args: &TacacsProfileUpdateArgs) -> Result<(), CliError> {
    validate_named_item_edit_flags(
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
    )?;
    for s in &args.server {
        parse_named_server_spec(s, "--server")?;
    }
    for s in &args.add_server {
        parse_named_server_spec(s, "--add-server")?;
    }
    validate_secret_prompt_combo(
        "server-secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    )?;
    validate_secret_flags(&server_secret_spec(
        "TACACS+ shared secret",
        args.server_secret.as_deref(),
        args.server_secret_stdin,
        args.server_secret_file.as_deref(),
        args.server_secret_prompt,
    ))?;
    if let Some(ref p) = args.protocol {
        normalize_tacacs_protocol(p)?;
    }
    if let Some(ref t) = args.timeout {
        parse_i64_range("--timeout", t, 1, 30)?;
    }
    validate_opt_bool(
        "--use-single-connection",
        args.use_single_connection.as_deref(),
    )?;
    Ok(())
}

fn mutate_tacacs_update(
    obj: &mut Map<String, Value>,
    args: &TacacsProfileUpdateArgs,
    shared_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_named_item_edits(
        obj,
        "server",
        &args.server,
        &args.add_server,
        &args.remove_server,
        args.clear_servers,
        "server",
        parse_named_server_spec,
    )?;
    if let Some(secret) = shared_secret {
        let rotate_all = args.server.is_empty() && args.add_server.is_empty();
        inject_secret_into_servers(obj, secret, rotate_all);
    }
    if let Some(ref p) = args.protocol {
        obj.insert(
            "protocol".into(),
            Value::String(normalize_tacacs_protocol(p)?.into()),
        );
    }
    if let Some(ref t) = args.timeout {
        obj.insert(
            "timeout".into(),
            json!(parse_i64_range("--timeout", t, 1, 30)?),
        );
    }
    apply_opt_bool_field(
        obj,
        "use_single_connection",
        "--use-single-connection",
        args.use_single_connection.as_deref(),
    )?;
    Ok(())
}
