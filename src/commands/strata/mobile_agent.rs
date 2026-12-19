//! Planning and execution for `airs strata mobile-agent` (all 11 Prisma Access Mobile Agent /
//! GlobalProtect services, `docs/STRATA_CLI_DESIGN.md` §6).

use crate::cli::{
    AgentProfileCreateArgs, AgentProfileUpdateArgs, AgentProfilesCommand, AgentVersionGetArgs,
    AgentVersionsCommand, AuthSettingsCommand, AuthSettingsCreateArgs, AuthSettingsMoveArgs,
    AuthSettingsUpdateArgs, ForwardingDestCreateArgs, ForwardingDestUpdateArgs,
    ForwardingDestinationsCommand, ForwardingProfileCreateArgs, ForwardingProfileUpdateArgs,
    ForwardingProfilesCommand, ForwardingProxiesCommand, ForwardingProxyCreateArgs,
    ForwardingProxyUpdateArgs, ForwardingSourceAppsCommand, ForwardingSourceAppsCreateArgs,
    ForwardingSourceAppsUpdateArgs, ForwardingUserLocCreateArgs, ForwardingUserLocUpdateArgs,
    ForwardingUserLocationsCommand, GlobalSettingsCommand, GlobalSettingsUpdateArgs,
    InfraBackupArgs, InfraCreateArgs, InfraListArgs, InfraUpdateArgs,
    InfrastructureSettingsCommand, MobileAgentCommand, MobileNameDeleteArgs, MobileNameGetArgs,
    StrataBackupArgs, StrataLoadArgs, StrataOverridesArgs, TunnelProfileCreateArgs,
    TunnelProfileUpdateArgs, TunnelProfilesCommand, UnscopedDeleteArgs, UnscopedGetArgs,
    UnscopedListArgs,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::commands::strata::helpers::{
    apply_named_item_edits, apply_opt_bool_field, apply_opt_description_update, parse_i64_range,
    validate_list_edit_flags, validate_named_item_edit_flags, validate_opt_bool,
    validate_overrides,
};
use crate::commands::strata::{StrataPlan, validate_ref};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::bulk::{
    BulkFormat, LoadAction, LoadReport, OnConflict, parse_load_items, serialize_backup,
    write_backup,
};
use crate::strata::crud::{json_string_array, require_id, to_object};
use crate::strata::input::{
    SecretInput, apply_json_list_edits, apply_overrides, parse_kv_object, parse_list,
    read_object_file, resolve_secret, validate_secret_flags,
};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::render::{Column, render_deleted, render_item, render_list};
use crate::strata::rulebase::validate_move_args;
use crate::strata::{connect, is_uuid, map_error, read_options, strip_id, walk_options};
use scm::prisma_access::mobile_agent::{
    AuthSettingsClient, ForwardingProfileDestinationsClient,
    ForwardingProfileRegionalAndCustomProxiesClient, ForwardingProfileSourceApplicationsClient,
    ForwardingProfileUserLocationsClient, ForwardingProfilesClient, MOBILE_USERS_FOLDER, models,
};
use scm::strata::{ListOptions, ListPage, MoveDestination};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::future::Future;

// ---------------------------------------------------------------------------
// Uniform trait for the 6 Mobile-Users ID+name CRUD clients
// ---------------------------------------------------------------------------

trait MobileIdCrudClient {
    type Create: DeserializeOwned;
    type Update: DeserializeOwned;
    type Response: Serialize;

    fn singular(&self) -> &'static str;
    fn plural(&self) -> &'static str;
    fn title(&self) -> &'static str;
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

macro_rules! impl_mobile_id_client {
    (
        $client:ty,
        create: $create:ty,
        update: $update:ty,
        response: $response:ty,
        singular: $singular:expr,
        plural: $plural:expr,
        title: $title:expr,
        columns: $columns:expr
    ) => {
        impl MobileIdCrudClient for $client {
            type Create = $create;
            type Update = $update;
            type Response = $response;

            fn singular(&self) -> &'static str {
                $singular
            }
            fn plural(&self) -> &'static str {
                $plural
            }
            fn title(&self) -> &'static str {
                $title
            }
            fn columns(&self) -> &'static [Column] {
                $columns
            }

            async fn list_page(
                &self,
                query: &ListOptions,
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<ListPage<Self::Response>> {
                <$client>::list(self, query, opts).await
            }
            async fn list_all(
                &self,
                query: &ListOptions,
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
                opts: Option<&scm::RequestOptions>,
            ) -> scm::Result<Option<Self::Response>> {
                <$client>::fetch(self, name, opts).await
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

const COLS_AUTH_SETTINGS: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "AUTH PROFILE",
        field: "authentication_profile",
    },
    Column {
        header: "OS",
        field: "os",
    },
];

const COLS_FWD_BASIC: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];

const COLS_FWD_PROXIES: &[Column] = &[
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
        field: "type",
    },
    Column {
        header: "FALLBACK",
        field: "fallback_option",
    },
];

const COLS_FWD_APPS: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "APPLICATIONS",
        field: "applications",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];

const COLS_AGENT_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "OS",
        field: "os",
    },
    Column {
        header: "SOURCE USER",
        field: "source_user",
    },
];

const COLS_INFRA: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "IPV6",
        field: "ipv6",
    },
    Column {
        header: "IP POOLS",
        field: "ip_pools",
    },
];

const COLS_TUNNEL: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "OS",
        field: "os",
    },
    Column {
        header: "SOURCE USER",
        field: "source_user",
    },
];

const COLS_VERSIONS: &[Column] = &[Column {
    header: "VERSION",
    field: "version",
}];

impl_mobile_id_client!(
    AuthSettingsClient,
    create: models::auth_settings::AuthSettingsCreateModel,
    update: models::auth_settings::AuthSettingsUpdateModel,
    response: models::auth_settings::AuthSettingsResponseModel,
    singular: "auth-setting",
    plural: "auth-settings",
    title: "Authentication Settings",
    columns: COLS_AUTH_SETTINGS
);
impl_mobile_id_client!(
    ForwardingProfilesClient,
    create: models::forwarding_profiles::ForwardingProfileCreateModel,
    update: models::forwarding_profiles::ForwardingProfileUpdateModel,
    response: models::forwarding_profiles::ForwardingProfileResponseModel,
    singular: "forwarding-profile",
    plural: "forwarding-profiles",
    title: "Forwarding Profiles",
    columns: COLS_FWD_BASIC
);
impl_mobile_id_client!(
    ForwardingProfileDestinationsClient,
    create: models::forwarding_profile_destinations::ForwardingProfileDestinationCreateModel,
    update: models::forwarding_profile_destinations::ForwardingProfileDestinationUpdateModel,
    response: models::forwarding_profile_destinations::ForwardingProfileDestinationResponseModel,
    singular: "forwarding-destination",
    plural: "forwarding-destinations",
    title: "Forwarding Profile Destinations",
    columns: COLS_FWD_BASIC
);
impl_mobile_id_client!(
    ForwardingProfileRegionalAndCustomProxiesClient,
    create: models::forwarding_profile_regional_and_custom_proxies::ForwardingProfileRegionalAndCustomProxyCreateModel,
    update: models::forwarding_profile_regional_and_custom_proxies::ForwardingProfileRegionalAndCustomProxyUpdateModel,
    response: models::forwarding_profile_regional_and_custom_proxies::ForwardingProfileRegionalAndCustomProxyResponseModel,
    singular: "forwarding-proxy",
    plural: "forwarding-proxies",
    title: "Forwarding Profile Proxies",
    columns: COLS_FWD_PROXIES
);
impl_mobile_id_client!(
    ForwardingProfileSourceApplicationsClient,
    create: models::forwarding_profile_source_applications::ForwardingProfileSourceApplicationCreateModel,
    update: models::forwarding_profile_source_applications::ForwardingProfileSourceApplicationUpdateModel,
    response: models::forwarding_profile_source_applications::ForwardingProfileSourceApplicationResponseModel,
    singular: "forwarding-source-app",
    plural: "forwarding-source-apps",
    title: "Forwarding Profile Source Applications",
    columns: COLS_FWD_APPS
);
impl_mobile_id_client!(
    ForwardingProfileUserLocationsClient,
    create: models::forwarding_profile_user_locations::ForwardingProfileUserLocationCreateModel,
    update: models::forwarding_profile_user_locations::ForwardingProfileUserLocationUpdateModel,
    response: models::forwarding_profile_user_locations::ForwardingProfileUserLocationResponseModel,
    singular: "forwarding-user-location",
    plural: "forwarding-user-locations",
    title: "Forwarding Profile User Locations",
    columns: COLS_FWD_BASIC
);

// ---------------------------------------------------------------------------
// Validated execution plans
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum MobileIdKind {
    AuthSettings,
    ForwardingProfiles,
    ForwardingDestinations,
    ForwardingProxies,
    ForwardingSourceApps,
    ForwardingUserLocations,
}

pub enum MobileIdGenericOp {
    List {
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    Get {
        reference: String,
        explicit_output: Option<Format>,
    },
    Delete {
        reference: String,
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

pub enum MobileAgentPlan {
    IdGeneric {
        kind: MobileIdKind,
        op: MobileIdGenericOp,
    },
    AuthSettingsCreate {
        args: Box<AuthSettingsCreateArgs>,
        format: Format,
    },
    AuthSettingsUpdate {
        reference: String,
        args: Box<AuthSettingsUpdateArgs>,
        format: Format,
    },
    AuthSettingsMove {
        reference: String,
        destination: MoveDestination,
        destination_rule: Option<String>,
        format: Format,
    },
    ForwardingProfileCreate {
        args: Box<ForwardingProfileCreateArgs>,
        format: Format,
    },
    ForwardingProfileUpdate {
        reference: String,
        args: Box<ForwardingProfileUpdateArgs>,
        format: Format,
    },
    ForwardingDestCreate {
        args: Box<ForwardingDestCreateArgs>,
        format: Format,
    },
    ForwardingDestUpdate {
        reference: String,
        args: Box<ForwardingDestUpdateArgs>,
        format: Format,
    },
    ForwardingProxyCreate {
        args: Box<ForwardingProxyCreateArgs>,
        format: Format,
    },
    ForwardingProxyUpdate {
        reference: String,
        args: Box<ForwardingProxyUpdateArgs>,
        format: Format,
    },
    ForwardingSourceAppsCreate {
        args: Box<ForwardingSourceAppsCreateArgs>,
        format: Format,
    },
    ForwardingSourceAppsUpdate {
        reference: String,
        args: Box<ForwardingSourceAppsUpdateArgs>,
        format: Format,
    },
    ForwardingUserLocCreate {
        args: Box<ForwardingUserLocCreateArgs>,
        format: Format,
    },
    ForwardingUserLocUpdate {
        reference: String,
        args: Box<ForwardingUserLocUpdateArgs>,
        format: Format,
    },
    AgentProfileList {
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    AgentProfileGet {
        name: String,
        explicit_output: Option<Format>,
    },
    AgentProfileCreate {
        args: Box<AgentProfileCreateArgs>,
        format: Format,
    },
    AgentProfileUpdate {
        args: Box<AgentProfileUpdateArgs>,
        format: Format,
    },
    AgentProfileDelete {
        name: String,
        force: bool,
        format: Format,
    },
    AgentProfileBackup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    AgentProfileLoad {
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
    AgentVersionsList {
        explicit_output: Option<Format>,
    },
    AgentVersionsGet {
        agent_version: String,
        explicit_output: Option<Format>,
    },
    GlobalSettingsGet {
        explicit_output: Option<Format>,
    },
    GlobalSettingsUpdate {
        args: Box<GlobalSettingsUpdateArgs>,
        format: Format,
    },
    InfraList {
        name: String,
        explicit_output: Option<Format>,
    },
    InfraGet {
        name: String,
        explicit_output: Option<Format>,
    },
    InfraCreate {
        args: Box<InfraCreateArgs>,
        format: Format,
    },
    InfraUpdate {
        args: Box<InfraUpdateArgs>,
        format: Format,
    },
    InfraDelete {
        name: String,
        force: bool,
        format: Format,
    },
    InfraBackup {
        name: String,
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    InfraLoad {
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
    TunnelProfileList {
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    TunnelProfileGet {
        name: String,
        explicit_output: Option<Format>,
    },
    TunnelProfileCreate {
        args: Box<TunnelProfileCreateArgs>,
        format: Format,
    },
    TunnelProfileUpdate {
        args: Box<TunnelProfileUpdateArgs>,
        format: Format,
    },
    TunnelProfileDelete {
        name: String,
        force: bool,
        format: Format,
    },
    TunnelProfileBackup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    TunnelProfileLoad {
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
}

// ---------------------------------------------------------------------------
// Local planning (exit code 2 before reading tenant)
// ---------------------------------------------------------------------------

pub fn plan(
    command: &MobileAgentCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let format = explicit_output.unwrap_or(Format::Pretty);
    let planned = match command {
        MobileAgentCommand::AgentProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "agent-profiles",
                ]));
            }
            Some(AgentProfilesCommand::List(UnscopedListArgs { list })) => {
                MobileAgentPlan::AgentProfileList {
                    query: ValidatedListQuery::parse(list)?,
                    explicit_output,
                }
            }
            Some(AgentProfilesCommand::Get(MobileNameGetArgs { name })) => {
                MobileAgentPlan::AgentProfileGet {
                    name: validate_ref("agent profile", name)?,
                    explicit_output,
                }
            }
            Some(AgentProfilesCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_agent_profile_create(a)?;
                MobileAgentPlan::AgentProfileCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(AgentProfilesCommand::Update(a)) => {
                validate_ref("agent profile", &a.name)?;
                validate_overrides(&a.overrides)?;
                validate_agent_profile_update(a)?;
                MobileAgentPlan::AgentProfileUpdate {
                    args: a.clone(),
                    format,
                }
            }
            Some(AgentProfilesCommand::Delete(MobileNameDeleteArgs { name, force })) => {
                MobileAgentPlan::AgentProfileDelete {
                    name: validate_ref("agent profile", name)?,
                    force: *force,
                    format,
                }
            }
            Some(AgentProfilesCommand::Backup(a)) => MobileAgentPlan::AgentProfileBackup {
                args: a.clone(),
                format: BulkFormat::resolve(a.format.as_deref(), a.file.as_deref())?,
            },
            Some(AgentProfilesCommand::Load(a)) => MobileAgentPlan::AgentProfileLoad {
                args: a.clone(),
                on_conflict: OnConflict::parse(a.on_conflict.as_deref())?,
                format,
            },
        },
        MobileAgentCommand::AgentVersions(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "agent-versions",
                ]));
            }
            Some(AgentVersionsCommand::List) => {
                MobileAgentPlan::AgentVersionsList { explicit_output }
            }
            Some(AgentVersionsCommand::Get(AgentVersionGetArgs { agent_version })) => {
                MobileAgentPlan::AgentVersionsGet {
                    agent_version: validate_ref("agent version", agent_version)?,
                    explicit_output,
                }
            }
        },
        MobileAgentCommand::AuthSettings(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "auth-settings",
                ]));
            }
            Some(AuthSettingsCommand::List(a)) => {
                plan_id_list(MobileIdKind::AuthSettings, a, explicit_output)?
            }
            Some(AuthSettingsCommand::Get(a)) => {
                plan_id_get(MobileIdKind::AuthSettings, a, explicit_output)?
            }
            Some(AuthSettingsCommand::Delete(a)) => {
                plan_id_delete(MobileIdKind::AuthSettings, a, format)?
            }
            Some(AuthSettingsCommand::Backup(a)) => plan_id_backup(MobileIdKind::AuthSettings, a)?,
            Some(AuthSettingsCommand::Load(a)) => {
                plan_id_load(MobileIdKind::AuthSettings, a, format)?
            }
            Some(AuthSettingsCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_auth_settings_create(a)?;
                MobileAgentPlan::AuthSettingsCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(AuthSettingsCommand::Update(a)) => {
                let reference = validate_ref("authentication settings", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_auth_settings_update(a)?;
                MobileAgentPlan::AuthSettingsUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
            Some(AuthSettingsCommand::Move(AuthSettingsMoveArgs {
                reference,
                destination,
                destination_rule,
            })) => {
                let reference = validate_ref("authentication settings", reference)?;
                let (dest, anchor) = validate_move_args(destination, destination_rule.as_deref())?;
                MobileAgentPlan::AuthSettingsMove {
                    reference,
                    destination: dest,
                    destination_rule: anchor,
                    format,
                }
            }
        },
        MobileAgentCommand::ForwardingProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "forwarding-profiles",
                ]));
            }
            Some(ForwardingProfilesCommand::List(a)) => {
                plan_id_list(MobileIdKind::ForwardingProfiles, a, explicit_output)?
            }
            Some(ForwardingProfilesCommand::Get(a)) => {
                plan_id_get(MobileIdKind::ForwardingProfiles, a, explicit_output)?
            }
            Some(ForwardingProfilesCommand::Delete(a)) => {
                plan_id_delete(MobileIdKind::ForwardingProfiles, a, format)?
            }
            Some(ForwardingProfilesCommand::Backup(a)) => {
                plan_id_backup(MobileIdKind::ForwardingProfiles, a)?
            }
            Some(ForwardingProfilesCommand::Load(a)) => {
                plan_id_load(MobileIdKind::ForwardingProfiles, a, format)?
            }
            Some(ForwardingProfilesCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_fwd_profile_create(a)?;
                MobileAgentPlan::ForwardingProfileCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(ForwardingProfilesCommand::Update(a)) => {
                let reference = validate_ref("forwarding profile", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_fwd_profile_update(a)?;
                MobileAgentPlan::ForwardingProfileUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
        },
        MobileAgentCommand::ForwardingDestinations(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "forwarding-destinations",
                ]));
            }
            Some(ForwardingDestinationsCommand::List(a)) => {
                plan_id_list(MobileIdKind::ForwardingDestinations, a, explicit_output)?
            }
            Some(ForwardingDestinationsCommand::Get(a)) => {
                plan_id_get(MobileIdKind::ForwardingDestinations, a, explicit_output)?
            }
            Some(ForwardingDestinationsCommand::Delete(a)) => {
                plan_id_delete(MobileIdKind::ForwardingDestinations, a, format)?
            }
            Some(ForwardingDestinationsCommand::Backup(a)) => {
                plan_id_backup(MobileIdKind::ForwardingDestinations, a)?
            }
            Some(ForwardingDestinationsCommand::Load(a)) => {
                plan_id_load(MobileIdKind::ForwardingDestinations, a, format)?
            }
            Some(ForwardingDestinationsCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_fwd_dest_create(a)?;
                MobileAgentPlan::ForwardingDestCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(ForwardingDestinationsCommand::Update(a)) => {
                let reference = validate_ref("forwarding destination", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_fwd_dest_update(a)?;
                MobileAgentPlan::ForwardingDestUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
        },
        MobileAgentCommand::ForwardingProxies(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "forwarding-proxies",
                ]));
            }
            Some(ForwardingProxiesCommand::List(a)) => {
                plan_id_list(MobileIdKind::ForwardingProxies, a, explicit_output)?
            }
            Some(ForwardingProxiesCommand::Get(a)) => {
                plan_id_get(MobileIdKind::ForwardingProxies, a, explicit_output)?
            }
            Some(ForwardingProxiesCommand::Delete(a)) => {
                plan_id_delete(MobileIdKind::ForwardingProxies, a, format)?
            }
            Some(ForwardingProxiesCommand::Backup(a)) => {
                plan_id_backup(MobileIdKind::ForwardingProxies, a)?
            }
            Some(ForwardingProxiesCommand::Load(a)) => {
                plan_id_load(MobileIdKind::ForwardingProxies, a, format)?
            }
            Some(ForwardingProxiesCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_fwd_proxy_create(a)?;
                MobileAgentPlan::ForwardingProxyCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(ForwardingProxiesCommand::Update(a)) => {
                let reference = validate_ref("forwarding proxy", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_fwd_proxy_update(a)?;
                MobileAgentPlan::ForwardingProxyUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
        },
        MobileAgentCommand::ForwardingSourceApps(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "forwarding-source-apps",
                ]));
            }
            Some(ForwardingSourceAppsCommand::List(a)) => {
                plan_id_list(MobileIdKind::ForwardingSourceApps, a, explicit_output)?
            }
            Some(ForwardingSourceAppsCommand::Get(a)) => {
                plan_id_get(MobileIdKind::ForwardingSourceApps, a, explicit_output)?
            }
            Some(ForwardingSourceAppsCommand::Delete(a)) => {
                plan_id_delete(MobileIdKind::ForwardingSourceApps, a, format)?
            }
            Some(ForwardingSourceAppsCommand::Backup(a)) => {
                plan_id_backup(MobileIdKind::ForwardingSourceApps, a)?
            }
            Some(ForwardingSourceAppsCommand::Load(a)) => {
                plan_id_load(MobileIdKind::ForwardingSourceApps, a, format)?
            }
            Some(ForwardingSourceAppsCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_fwd_source_apps_create(a)?;
                MobileAgentPlan::ForwardingSourceAppsCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(ForwardingSourceAppsCommand::Update(a)) => {
                let reference = validate_ref("forwarding source applications", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_fwd_source_apps_update(a)?;
                MobileAgentPlan::ForwardingSourceAppsUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
        },
        MobileAgentCommand::ForwardingUserLocations(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "forwarding-user-locations",
                ]));
            }
            Some(ForwardingUserLocationsCommand::List(a)) => {
                plan_id_list(MobileIdKind::ForwardingUserLocations, a, explicit_output)?
            }
            Some(ForwardingUserLocationsCommand::Get(a)) => {
                plan_id_get(MobileIdKind::ForwardingUserLocations, a, explicit_output)?
            }
            Some(ForwardingUserLocationsCommand::Delete(a)) => {
                plan_id_delete(MobileIdKind::ForwardingUserLocations, a, format)?
            }
            Some(ForwardingUserLocationsCommand::Backup(a)) => {
                plan_id_backup(MobileIdKind::ForwardingUserLocations, a)?
            }
            Some(ForwardingUserLocationsCommand::Load(a)) => {
                plan_id_load(MobileIdKind::ForwardingUserLocations, a, format)?
            }
            Some(ForwardingUserLocationsCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_fwd_user_loc_create(a)?;
                MobileAgentPlan::ForwardingUserLocCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(ForwardingUserLocationsCommand::Update(a)) => {
                let reference = validate_ref("forwarding user location", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_fwd_user_loc_update(a)?;
                MobileAgentPlan::ForwardingUserLocUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
        },
        MobileAgentCommand::GlobalSettings(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "global-settings",
                ]));
            }
            Some(GlobalSettingsCommand::Get) => {
                MobileAgentPlan::GlobalSettingsGet { explicit_output }
            }
            Some(GlobalSettingsCommand::Update(a)) => {
                validate_overrides(&a.overrides)?;
                validate_global_settings_update(a)?;
                MobileAgentPlan::GlobalSettingsUpdate {
                    args: a.clone(),
                    format,
                }
            }
        },
        MobileAgentCommand::InfrastructureSettings(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "infrastructure-settings",
                ]));
            }
            Some(InfrastructureSettingsCommand::List(InfraListArgs { name })) => {
                MobileAgentPlan::InfraList {
                    name: validate_ref("infrastructure settings", name)?,
                    explicit_output,
                }
            }
            Some(InfrastructureSettingsCommand::Get(MobileNameGetArgs { name })) => {
                MobileAgentPlan::InfraGet {
                    name: validate_ref("infrastructure settings", name)?,
                    explicit_output,
                }
            }
            Some(InfrastructureSettingsCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_infra_create(a)?;
                MobileAgentPlan::InfraCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(InfrastructureSettingsCommand::Update(a)) => {
                validate_ref("infrastructure settings", &a.name)?;
                validate_overrides(&a.overrides)?;
                validate_infra_update(a)?;
                MobileAgentPlan::InfraUpdate {
                    args: a.clone(),
                    format,
                }
            }
            Some(InfrastructureSettingsCommand::Delete(MobileNameDeleteArgs { name, force })) => {
                MobileAgentPlan::InfraDelete {
                    name: validate_ref("infrastructure settings", name)?,
                    force: *force,
                    format,
                }
            }
            Some(InfrastructureSettingsCommand::Backup(InfraBackupArgs { name, backup })) => {
                MobileAgentPlan::InfraBackup {
                    name: validate_ref("infrastructure settings", name)?,
                    args: backup.clone(),
                    format: BulkFormat::resolve(backup.format.as_deref(), backup.file.as_deref())?,
                }
            }
            Some(InfrastructureSettingsCommand::Load(a)) => MobileAgentPlan::InfraLoad {
                args: a.clone(),
                on_conflict: OnConflict::parse(a.on_conflict.as_deref())?,
                format,
            },
        },
        MobileAgentCommand::TunnelProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "mobile-agent",
                    "tunnel-profiles",
                ]));
            }
            Some(TunnelProfilesCommand::List(UnscopedListArgs { list })) => {
                MobileAgentPlan::TunnelProfileList {
                    query: ValidatedListQuery::parse(list)?,
                    explicit_output,
                }
            }
            Some(TunnelProfilesCommand::Get(MobileNameGetArgs { name })) => {
                MobileAgentPlan::TunnelProfileGet {
                    name: validate_ref("tunnel profile", name)?,
                    explicit_output,
                }
            }
            Some(TunnelProfilesCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_tunnel_create(a)?;
                MobileAgentPlan::TunnelProfileCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(TunnelProfilesCommand::Update(a)) => {
                validate_ref("tunnel profile", &a.name)?;
                validate_overrides(&a.overrides)?;
                validate_tunnel_update(a)?;
                MobileAgentPlan::TunnelProfileUpdate {
                    args: a.clone(),
                    format,
                }
            }
            Some(TunnelProfilesCommand::Delete(MobileNameDeleteArgs { name, force })) => {
                MobileAgentPlan::TunnelProfileDelete {
                    name: validate_ref("tunnel profile", name)?,
                    force: *force,
                    format,
                }
            }
            Some(TunnelProfilesCommand::Backup(a)) => MobileAgentPlan::TunnelProfileBackup {
                args: a.clone(),
                format: BulkFormat::resolve(a.format.as_deref(), a.file.as_deref())?,
            },
            Some(TunnelProfilesCommand::Load(a)) => MobileAgentPlan::TunnelProfileLoad {
                args: a.clone(),
                on_conflict: OnConflict::parse(a.on_conflict.as_deref())?,
                format,
            },
        },
    };
    Ok(StrataPlan::MobileAgent(Box::new(planned)))
}

fn plan_id_list(
    kind: MobileIdKind,
    args: &UnscopedListArgs,
    explicit_output: Option<Format>,
) -> Result<MobileAgentPlan, CliError> {
    Ok(MobileAgentPlan::IdGeneric {
        kind,
        op: MobileIdGenericOp::List {
            query: ValidatedListQuery::parse(&args.list)?,
            explicit_output,
        },
    })
}

fn plan_id_get(
    kind: MobileIdKind,
    args: &UnscopedGetArgs,
    explicit_output: Option<Format>,
) -> Result<MobileAgentPlan, CliError> {
    Ok(MobileAgentPlan::IdGeneric {
        kind,
        op: MobileIdGenericOp::Get {
            reference: validate_ref("resource", &args.reference)?,
            explicit_output,
        },
    })
}

fn plan_id_delete(
    kind: MobileIdKind,
    args: &UnscopedDeleteArgs,
    format: Format,
) -> Result<MobileAgentPlan, CliError> {
    Ok(MobileAgentPlan::IdGeneric {
        kind,
        op: MobileIdGenericOp::Delete {
            reference: validate_ref("resource", &args.reference)?,
            force: args.force,
            format,
        },
    })
}

fn plan_id_backup(
    kind: MobileIdKind,
    args: &StrataBackupArgs,
) -> Result<MobileAgentPlan, CliError> {
    Ok(MobileAgentPlan::IdGeneric {
        kind,
        op: MobileIdGenericOp::Backup {
            args: args.clone(),
            format: BulkFormat::resolve(args.format.as_deref(), args.file.as_deref())?,
        },
    })
}

fn plan_id_load(
    kind: MobileIdKind,
    args: &StrataLoadArgs,
    format: Format,
) -> Result<MobileAgentPlan, CliError> {
    Ok(MobileAgentPlan::IdGeneric {
        kind,
        op: MobileIdGenericOp::Load {
            args: args.clone(),
            on_conflict: OnConflict::parse(args.on_conflict.as_deref())?,
            format,
        },
    })
}

// ---------------------------------------------------------------------------
// Execution (resolves & registers Agent UI secrets BEFORE connect())
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: MobileAgentPlan) -> Result<(), CliError> {
    let (passcode, uninstall_password) = match &plan {
        MobileAgentPlan::AgentProfileCreate { args, .. } => {
            register_inline_agent_ui_secrets(args.agent_ui.as_deref(), invocation);
            let p = resolve_secret(
                &agent_secret_spec(
                    "Agent UI passcode",
                    "passcode",
                    args.passcode.as_deref(),
                    args.passcode_stdin,
                    args.passcode_file.as_deref(),
                    args.passcode_prompt,
                ),
                invocation,
            )?;
            let u = resolve_secret(
                &agent_secret_spec(
                    "Agent UI uninstall password",
                    "uninstall-password",
                    args.uninstall_password.as_deref(),
                    args.uninstall_password_stdin,
                    args.uninstall_password_file.as_deref(),
                    args.uninstall_password_prompt,
                ),
                invocation,
            )?;
            (p, u)
        }
        MobileAgentPlan::AgentProfileUpdate { args, .. } => {
            register_inline_agent_ui_secrets(args.agent_ui.as_deref(), invocation);
            let p = resolve_secret(
                &agent_secret_spec(
                    "Agent UI passcode",
                    "passcode",
                    args.passcode.as_deref(),
                    args.passcode_stdin,
                    args.passcode_file.as_deref(),
                    args.passcode_prompt,
                ),
                invocation,
            )?;
            let u = resolve_secret(
                &agent_secret_spec(
                    "Agent UI uninstall password",
                    "uninstall-password",
                    args.uninstall_password.as_deref(),
                    args.uninstall_password_stdin,
                    args.uninstall_password_file.as_deref(),
                    args.uninstall_password_prompt,
                ),
                invocation,
            )?;
            (p, u)
        }
        _ => (None, None),
    };

    let conn = connect(invocation, None).await?;
    let default_output = conn.config.default_output().map(str::to_owned);
    let pa = &conn.clients.prisma_access;

    match plan {
        MobileAgentPlan::IdGeneric { kind, op } => {
            dispatch_mobile_id_kind(pa, invocation, default_output.as_deref(), kind, op).await
        }
        MobileAgentPlan::AuthSettingsCreate { args, format } => {
            run_mobile_id_create(
                &pa.auth_settings(),
                invocation,
                &args.overrides,
                format,
                |obj| populate_auth_settings_create(obj, &args),
            )
            .await
        }
        MobileAgentPlan::AuthSettingsUpdate {
            reference,
            args,
            format,
        } => {
            run_mobile_id_update(
                &pa.auth_settings(),
                invocation,
                &reference,
                &args.overrides,
                format,
                |obj| mutate_auth_settings_update(obj, &args),
            )
            .await
        }
        MobileAgentPlan::AuthSettingsMove {
            reference,
            destination,
            destination_rule,
            format,
        } => {
            let client = pa.auth_settings();
            let target_name = if is_uuid(&reference) {
                let opts = read_options()?;
                let found = client.get(&reference, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
                found.name
            } else {
                reference.clone()
            };
            let anchor_name = match destination_rule {
                None => None,
                Some(ref r) if is_uuid(r) => {
                    let opts = read_options()?;
                    let found = client.get(r, Some(&opts)).await.map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?;
                    Some(found.name)
                }
                Some(r) => Some(r),
            };
            let mut move_obj = Map::new();
            move_obj.insert("name".into(), Value::String(target_name.clone()));
            move_obj.insert("folder".into(), Value::String(MOBILE_USERS_FOLDER.into()));
            move_obj.insert("where".into(), Value::String(destination.as_str().into()));
            if let Some(ref dest) = anchor_name {
                move_obj.insert("destination".into(), Value::String(dest.clone()));
            }
            let req: models::auth_settings::AuthSettingsMoveModel =
                serde_json::from_value(Value::Object(move_obj)).map_err(|err| {
                    CliError::usage(format!("Invalid auth-settings move payload: {err}"))
                })?;
            let opts = read_options()?;
            client
                .move_rule(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Mobile Agent — auth-settings moved",
                &target_name,
                &json!({
                    "moved": true,
                    "resource": "auth-setting",
                    "name": target_name,
                    "where": destination.as_str(),
                    "destination": anchor_name,
                }),
            )
        }
        MobileAgentPlan::ForwardingProfileCreate { args, format } => {
            run_mobile_id_create(
                &pa.forwarding_profiles(),
                invocation,
                &args.overrides,
                format,
                |obj| populate_fwd_profile_create(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingProfileUpdate {
            reference,
            args,
            format,
        } => {
            run_mobile_id_update(
                &pa.forwarding_profiles(),
                invocation,
                &reference,
                &args.overrides,
                format,
                |obj| mutate_fwd_profile_update(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingDestCreate { args, format } => {
            run_mobile_id_create(
                &pa.forwarding_profile_destinations(),
                invocation,
                &args.overrides,
                format,
                |obj| populate_fwd_dest_create(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingDestUpdate {
            reference,
            args,
            format,
        } => {
            run_mobile_id_update(
                &pa.forwarding_profile_destinations(),
                invocation,
                &reference,
                &args.overrides,
                format,
                |obj| mutate_fwd_dest_update(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingProxyCreate { args, format } => {
            run_mobile_id_create(
                &pa.forwarding_profile_regional_and_custom_proxies(),
                invocation,
                &args.overrides,
                format,
                |obj| populate_fwd_proxy_create(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingProxyUpdate {
            reference,
            args,
            format,
        } => {
            run_mobile_id_update(
                &pa.forwarding_profile_regional_and_custom_proxies(),
                invocation,
                &reference,
                &args.overrides,
                format,
                |obj| mutate_fwd_proxy_update(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingSourceAppsCreate { args, format } => {
            run_mobile_id_create(
                &pa.forwarding_profile_source_applications(),
                invocation,
                &args.overrides,
                format,
                |obj| {
                    populate_fwd_source_apps_create(obj, &args);
                    Ok(())
                },
            )
            .await
        }
        MobileAgentPlan::ForwardingSourceAppsUpdate {
            reference,
            args,
            format,
        } => {
            run_mobile_id_update(
                &pa.forwarding_profile_source_applications(),
                invocation,
                &reference,
                &args.overrides,
                format,
                |obj| mutate_fwd_source_apps_update(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingUserLocCreate { args, format } => {
            run_mobile_id_create(
                &pa.forwarding_profile_user_locations(),
                invocation,
                &args.overrides,
                format,
                |obj| populate_fwd_user_loc_create(obj, &args),
            )
            .await
        }
        MobileAgentPlan::ForwardingUserLocUpdate {
            reference,
            args,
            format,
        } => {
            run_mobile_id_update(
                &pa.forwarding_profile_user_locations(),
                invocation,
                &reference,
                &args.overrides,
                format,
                |obj| mutate_fwd_user_loc_update(obj, &args),
            )
            .await
        }
        // --- Agent Profiles (name-addressed) ---
        MobileAgentPlan::AgentProfileList {
            query,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let client = pa.agent_profiles();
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
                fmt,
                "Strata Mobile Agent — Agent Profiles",
                &format!(
                    "{} agent profile(s) in folder '{MOBILE_USERS_FOLDER}'",
                    items.len()
                ),
                &items,
                COLS_AGENT_PROFILE,
            )
        }
        MobileAgentPlan::AgentProfileGet {
            name,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let found = pa
                .agent_profiles()
                .fetch(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!("Strata agent-profile '{name}' not found"))
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Mobile Agent — agent-profile",
                &name,
                &found,
            )
        }
        MobileAgentPlan::AgentProfileCreate { args, format } => {
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            populate_agent_profile_create(
                &mut obj,
                &args,
                passcode.as_deref(),
                uninstall_password.as_deref(),
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("folder".into(), Value::String(MOBILE_USERS_FOLDER.into()));
            let model: models::agent_profiles::AgentProfilesCreateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid agent-profile create payload: {err}"))
                })?;
            let opts = read_options()?;
            let created = pa
                .agent_profiles()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Mobile Agent — agent-profile created",
                &created.name,
                &created,
            )
        }
        MobileAgentPlan::AgentProfileUpdate { args, format } => {
            let client = pa.agent_profiles();
            let ropts = read_options()?;
            let existing = client
                .fetch(&args.name, Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!("Strata agent-profile '{}' not found", args.name))
                })?;
            let mut obj = to_object(&existing)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_agent_profile_update(
                &mut obj,
                &args,
                passcode.as_deref(),
                uninstall_password.as_deref(),
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("name".into(), Value::String(args.name.clone()));
            obj.insert("folder".into(), Value::String(MOBILE_USERS_FOLDER.into()));
            let fallback = Value::Object(obj.clone());
            let model: models::agent_profiles::AgentProfilesUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid agent-profile update payload: {err}"))
                })?;
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            match updated {
                Some(resp) => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — agent-profile updated",
                    &args.name,
                    &resp,
                ),
                None => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — agent-profile updated",
                    &args.name,
                    &fallback,
                ),
            }
        }
        MobileAgentPlan::AgentProfileDelete {
            name,
            force,
            format,
        } => {
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!("Delete Strata agent-profile '{name}'?"),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            pa.agent_profiles()
                .delete(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "agent-profile",
                &name,
                Some(&name),
            );
            Ok(())
        }
        MobileAgentPlan::AgentProfileBackup { args, format } => {
            let opts = walk_options()?;
            let items = pa
                .agent_profiles()
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            write_backup_items(
                invocation,
                &items,
                "agent-profiles",
                "agent_profiles",
                &args,
                format,
            )
        }
        MobileAgentPlan::AgentProfileLoad {
            args,
            on_conflict,
            format,
        } => {
            let client = pa.agent_profiles();
            let desired = parse_load_items(&args.file, "agent_profiles")?;
            let opts = walk_options()?;
            let existing = client
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let mut existing_map = BTreeMap::new();
            for item in &existing {
                let obj = to_object(item)?;
                if let Some(n) = obj.get("name").and_then(Value::as_str) {
                    existing_map.insert(n.to_owned(), obj);
                }
            }
            check_conflicts("agent-profile", &desired, &existing_map, on_conflict)?;
            let mut report = LoadReport::new("agent-profiles", args.dry_run);
            for mut item in desired {
                item.insert("folder".into(), Value::String(MOBILE_USERS_FOLDER.into()));
                let name = require_name("agent-profile", &item)?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!(),
                        OnConflict::Skip => report.record(
                            name,
                            if args.dry_run {
                                LoadAction::WouldSkip
                            } else {
                                LoadAction::Skipped
                            },
                            None,
                        ),
                        OnConflict::Update => {
                            let mut merged = current.clone();
                            for (k, v) in item {
                                merged.insert(k, v);
                            }
                            let model: models::agent_profiles::AgentProfilesUpdateModel =
                                serde_json::from_value(Value::Object(merged)).map_err(|err| {
                                    CliError::usage(format!(
                                        "Invalid agent-profile load update payload for '{name}': {err}"
                                    ))
                                })?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, None);
                            } else {
                                let wopts = read_options()?;
                                client.update(&model, Some(&wopts)).await.map_err(|e| {
                                    map_error(
                                        invocation,
                                        &e,
                                        Operation::Write,
                                        SINGLE_REQUEST_BUDGET,
                                    )
                                })?;
                                report.record(name, LoadAction::Updated, None);
                            }
                        }
                    }
                } else {
                    let model: models::agent_profiles::AgentProfilesCreateModel =
                        serde_json::from_value(Value::Object(item)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid agent-profile load create payload for '{name}': {err}"
                            ))
                        })?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        client.create(&model, Some(&wopts)).await.map_err(|e| {
                            map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                        })?;
                        report.record(name, LoadAction::Created, None);
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }
        // --- Agent Versions (read-only) ---
        MobileAgentPlan::AgentVersionsList { explicit_output } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let versions =
                pa.agent_versions().list(Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            if fmt == Format::Json {
                return render_item(
                    &mut invocation.output,
                    fmt,
                    "Strata Mobile Agent — Agent Versions",
                    "",
                    &versions,
                );
            }
            let rows: Vec<Value> = versions
                .into_iter()
                .map(|v| json!({ "version": v }))
                .collect();
            render_list(
                &mut invocation.output,
                fmt,
                "Strata Mobile Agent — Agent Versions",
                &format!("{} version(s)", rows.len()),
                &rows,
                COLS_VERSIONS,
            )
        }
        MobileAgentPlan::AgentVersionsGet {
            agent_version,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let found = pa
                .agent_versions()
                .fetch(&agent_version, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!(
                        "GlobalProtect agent version '{agent_version}' not found"
                    ))
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Mobile Agent — Agent Version",
                &found,
                &json!({ "version": found }),
            )
        }
        // --- Global Settings (singleton) ---
        MobileAgentPlan::GlobalSettingsGet { explicit_output } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let current =
                pa.global_settings().get(Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Mobile Agent — Global Settings",
                "singleton",
                &current,
            )
        }
        MobileAgentPlan::GlobalSettingsUpdate { args, format } => {
            let client = pa.global_settings();
            let ropts = read_options()?;
            let current = client
                .get(Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut obj = to_object(&current)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_global_settings_update(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            let fallback = Value::Object(obj.clone());
            let model: models::global_settings::GlobalSettingsUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid global-settings update payload: {err}"))
                })?;
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            match updated {
                Some(resp) => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — Global Settings updated",
                    "singleton",
                    &resp,
                ),
                None => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — Global Settings updated",
                    "singleton",
                    &fallback,
                ),
            }
        }
        // --- Infrastructure Settings (name-addressed) ---
        MobileAgentPlan::InfraList {
            name,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let items = pa
                .infrastructure_settings()
                .list(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                fmt,
                "Strata Mobile Agent — Infrastructure Settings",
                &format!("{} item(s) for '{name}'", items.len()),
                &items,
                COLS_INFRA,
            )
        }
        MobileAgentPlan::InfraGet {
            name,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let found = pa
                .infrastructure_settings()
                .fetch(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!(
                        "Strata infrastructure-settings '{name}' not found"
                    ))
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Mobile Agent — infrastructure-settings",
                &name,
                &found,
            )
        }
        MobileAgentPlan::InfraCreate { args, format } => {
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            populate_infra_create(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            let fallback = Value::Object(obj.clone());
            let model: models::infrastructure_settings::InfrastructureSettingsCreateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid infrastructure-settings create payload: {err}"
                    ))
                })?;
            let opts = read_options()?;
            let created = pa
                .infrastructure_settings()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            match created {
                Some(resp) => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — infrastructure-settings created",
                    &resp.name,
                    &resp,
                ),
                None => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — infrastructure-settings created",
                    fallback["name"].as_str().unwrap_or(""),
                    &fallback,
                ),
            }
        }
        MobileAgentPlan::InfraUpdate { args, format } => {
            let client = pa.infrastructure_settings();
            let ropts = read_options()?;
            let existing = client
                .fetch(&args.name, Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!(
                        "Strata infrastructure-settings '{}' not found",
                        args.name
                    ))
                })?;
            let mut obj = to_object(&existing)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_infra_update(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("name".into(), Value::String(args.name.clone()));
            let fallback = Value::Object(obj.clone());
            let model: models::infrastructure_settings::InfrastructureSettingsUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid infrastructure-settings update payload: {err}"
                    ))
                })?;
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            match updated {
                Some(resp) => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — infrastructure-settings updated",
                    &args.name,
                    &resp,
                ),
                None => render_item(
                    &mut invocation.output,
                    format,
                    "Strata Mobile Agent — infrastructure-settings updated",
                    &args.name,
                    &fallback,
                ),
            }
        }
        MobileAgentPlan::InfraDelete {
            name,
            force,
            format,
        } => {
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!("Delete Strata infrastructure-settings '{name}'?"),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            pa.infrastructure_settings()
                .delete(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "infrastructure-settings",
                &name,
                Some(&name),
            );
            Ok(())
        }
        MobileAgentPlan::InfraBackup { name, args, format } => {
            let opts = read_options()?;
            let items = pa
                .infrastructure_settings()
                .list(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            write_backup_items(
                invocation,
                &items,
                "infrastructure-settings",
                "infrastructure_settings",
                &args,
                format,
            )
        }
        MobileAgentPlan::InfraLoad {
            args,
            on_conflict,
            format,
        } => {
            let client = pa.infrastructure_settings();
            let desired = parse_load_items(&args.file, "infrastructure_settings")?;
            let mut existing_map = BTreeMap::new();
            for item in &desired {
                if let Some(n) = item.get("name").and_then(Value::as_str)
                    && !existing_map.contains_key(n)
                {
                    let ropts = read_options()?;
                    if let Some(found) = client.fetch(n, Some(&ropts)).await.map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })? {
                        existing_map.insert(n.to_owned(), to_object(&found)?);
                    }
                }
            }
            check_conflicts(
                "infrastructure-settings",
                &desired,
                &existing_map,
                on_conflict,
            )?;
            let mut report = LoadReport::new("infrastructure-settings", args.dry_run);
            for item in desired {
                let name = require_name("infrastructure-settings", &item)?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!(),
                        OnConflict::Skip => report.record(
                            name,
                            if args.dry_run {
                                LoadAction::WouldSkip
                            } else {
                                LoadAction::Skipped
                            },
                            None,
                        ),
                        OnConflict::Update => {
                            let mut merged = current.clone();
                            for (k, v) in item {
                                merged.insert(k, v);
                            }
                            let model: models::infrastructure_settings::InfrastructureSettingsUpdateModel =
                                serde_json::from_value(Value::Object(merged)).map_err(|err| {
                                    CliError::usage(format!(
                                        "Invalid infrastructure-settings load update payload for '{name}': {err}"
                                    ))
                                })?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, None);
                            } else {
                                let wopts = read_options()?;
                                client.update(&model, Some(&wopts)).await.map_err(|e| {
                                    map_error(
                                        invocation,
                                        &e,
                                        Operation::Write,
                                        SINGLE_REQUEST_BUDGET,
                                    )
                                })?;
                                report.record(name, LoadAction::Updated, None);
                            }
                        }
                    }
                } else {
                    let model: models::infrastructure_settings::InfrastructureSettingsCreateModel =
                        serde_json::from_value(Value::Object(item)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid infrastructure-settings load create payload for '{name}': {err}"
                            ))
                        })?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        client.create(&model, Some(&wopts)).await.map_err(|e| {
                            map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                        })?;
                        report.record(name, LoadAction::Created, None);
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }
        // --- Tunnel Profiles (name-addressed) ---
        MobileAgentPlan::TunnelProfileList {
            query,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let client = pa.tunnel_profiles();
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
                fmt,
                "Strata Mobile Agent — Tunnel Profiles",
                &format!(
                    "{} tunnel profile(s) in folder '{MOBILE_USERS_FOLDER}'",
                    items.len()
                ),
                &items,
                COLS_TUNNEL,
            )
        }
        MobileAgentPlan::TunnelProfileGet {
            name,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let found = pa
                .tunnel_profiles()
                .fetch(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!("Strata tunnel-profile '{name}' not found"))
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Mobile Agent — tunnel-profile",
                &name,
                &found,
            )
        }
        MobileAgentPlan::TunnelProfileCreate { args, format } => {
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            populate_tunnel_create(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            let model: models::tunnel_profiles::TunnelProfileCreateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid tunnel-profile create payload: {err}"))
                })?;
            let opts = read_options()?;
            let created = pa
                .tunnel_profiles()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Mobile Agent — tunnel-profile created",
                &created.name,
                &created,
            )
        }
        MobileAgentPlan::TunnelProfileUpdate { args, format } => {
            let client = pa.tunnel_profiles();
            let ropts = read_options()?;
            let existing = client
                .fetch(&args.name, Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!(
                        "Strata tunnel-profile '{}' not found",
                        args.name
                    ))
                })?;
            let mut obj = to_object(&existing)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_tunnel_update(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("name".into(), Value::String(args.name.clone()));
            let model: models::tunnel_profiles::TunnelProfileUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid tunnel-profile update payload: {err}"))
                })?;
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Mobile Agent — tunnel-profile updated",
                &args.name,
                &updated,
            )
        }
        MobileAgentPlan::TunnelProfileDelete {
            name,
            force,
            format,
        } => {
            if !force
                && !write_common::confirm(
                    invocation,
                    &format!("Delete Strata tunnel-profile '{name}'?"),
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            pa.tunnel_profiles()
                .delete(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "tunnel-profile",
                &name,
                Some(&name),
            );
            Ok(())
        }
        MobileAgentPlan::TunnelProfileBackup { args, format } => {
            let opts = walk_options()?;
            let items = pa
                .tunnel_profiles()
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            write_backup_items(
                invocation,
                &items,
                "tunnel-profiles",
                "tunnel_profiles",
                &args,
                format,
            )
        }
        MobileAgentPlan::TunnelProfileLoad {
            args,
            on_conflict,
            format,
        } => {
            let client = pa.tunnel_profiles();
            let desired = parse_load_items(&args.file, "tunnel_profiles")?;
            let opts = walk_options()?;
            let existing = client
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let mut existing_map = BTreeMap::new();
            for item in &existing {
                let obj = to_object(item)?;
                if let Some(n) = obj.get("name").and_then(Value::as_str) {
                    existing_map.insert(n.to_owned(), obj);
                }
            }
            check_conflicts("tunnel-profile", &desired, &existing_map, on_conflict)?;
            let mut report = LoadReport::new("tunnel-profiles", args.dry_run);
            for item in desired {
                let name = require_name("tunnel-profile", &item)?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!(),
                        OnConflict::Skip => report.record(
                            name,
                            if args.dry_run {
                                LoadAction::WouldSkip
                            } else {
                                LoadAction::Skipped
                            },
                            None,
                        ),
                        OnConflict::Update => {
                            let mut merged = current.clone();
                            for (k, v) in item {
                                merged.insert(k, v);
                            }
                            let model: models::tunnel_profiles::TunnelProfileUpdateModel =
                                serde_json::from_value(Value::Object(merged)).map_err(|err| {
                                    CliError::usage(format!(
                                        "Invalid tunnel-profile load update payload for '{name}': {err}"
                                    ))
                                })?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, None);
                            } else {
                                let wopts = read_options()?;
                                client.update(&model, Some(&wopts)).await.map_err(|e| {
                                    map_error(
                                        invocation,
                                        &e,
                                        Operation::Write,
                                        SINGLE_REQUEST_BUDGET,
                                    )
                                })?;
                                report.record(name, LoadAction::Updated, None);
                            }
                        }
                    }
                } else {
                    let model: models::tunnel_profiles::TunnelProfileCreateModel =
                        serde_json::from_value(Value::Object(item)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid tunnel-profile load create payload for '{name}': {err}"
                            ))
                        })?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        client.create(&model, Some(&wopts)).await.map_err(|e| {
                            map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                        })?;
                        report.record(name, LoadAction::Created, None);
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }
    }
}

// ---------------------------------------------------------------------------
// Generic Mobile-Users ID+name CRUD engine
// ---------------------------------------------------------------------------

async fn dispatch_mobile_id_kind(
    pa: &scm::prisma_access::PrismaAccessClient,
    invocation: &mut Invocation,
    default_output: Option<&str>,
    kind: MobileIdKind,
    op: MobileIdGenericOp,
) -> Result<(), CliError> {
    match kind {
        MobileIdKind::AuthSettings => {
            dispatch_mobile_id(&pa.auth_settings(), invocation, default_output, op).await
        }
        MobileIdKind::ForwardingProfiles => {
            dispatch_mobile_id(&pa.forwarding_profiles(), invocation, default_output, op).await
        }
        MobileIdKind::ForwardingDestinations => {
            dispatch_mobile_id(
                &pa.forwarding_profile_destinations(),
                invocation,
                default_output,
                op,
            )
            .await
        }
        MobileIdKind::ForwardingProxies => {
            dispatch_mobile_id(
                &pa.forwarding_profile_regional_and_custom_proxies(),
                invocation,
                default_output,
                op,
            )
            .await
        }
        MobileIdKind::ForwardingSourceApps => {
            dispatch_mobile_id(
                &pa.forwarding_profile_source_applications(),
                invocation,
                default_output,
                op,
            )
            .await
        }
        MobileIdKind::ForwardingUserLocations => {
            dispatch_mobile_id(
                &pa.forwarding_profile_user_locations(),
                invocation,
                default_output,
                op,
            )
            .await
        }
    }
}

async fn resolve_mobile_id<C: MobileIdCrudClient>(
    client: &C,
    invocation: &Invocation,
    reference: &str,
) -> Result<C::Response, CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        return client
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET));
    }
    let opts = walk_options()?;
    client
        .fetch(reference, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| {
            CliError::operational(format!(
                "Strata {} '{reference}' not found in folder '{MOBILE_USERS_FOLDER}'",
                client.singular()
            ))
        })
}

async fn dispatch_mobile_id<C: MobileIdCrudClient>(
    client: &C,
    invocation: &mut Invocation,
    default_output: Option<&str>,
    op: MobileIdGenericOp,
) -> Result<(), CliError> {
    match op {
        MobileIdGenericOp::List {
            query,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output);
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
                    .list_page(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                fmt,
                &format!("Strata Mobile Agent — {}", client.title()),
                &format!(
                    "{} {} in folder '{MOBILE_USERS_FOLDER}'",
                    items.len(),
                    client.plural()
                ),
                &items,
                client.columns(),
            )
        }
        MobileIdGenericOp::Get {
            reference,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output);
            let found = resolve_mobile_id(client, invocation, &reference).await?;
            render_item(
                &mut invocation.output,
                fmt,
                &format!("Strata Mobile Agent — {}", client.singular()),
                &reference,
                &found,
            )
        }
        MobileIdGenericOp::Delete {
            reference,
            force,
            format,
        } => {
            let found = resolve_mobile_id(client, invocation, &reference).await?;
            let obj = to_object(&found)?;
            let id = require_id(&obj)?;
            let name = obj.get("name").and_then(Value::as_str).map(str::to_owned);
            if !force {
                let prompt = format!(
                    "Delete Strata {} '{}' ({id})?",
                    client.singular(),
                    name.as_deref().unwrap_or(&reference)
                );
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
                client.singular(),
                &id,
                name.as_deref(),
            );
            Ok(())
        }
        MobileIdGenericOp::Backup { args, format } => {
            let opts = walk_options()?;
            let items = client
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let wrapper = client.plural().replace('-', "_");
            write_backup_items(invocation, &items, client.plural(), &wrapper, &args, format)
        }
        MobileIdGenericOp::Load {
            args,
            on_conflict,
            format,
        } => {
            let wrapper = client.plural().replace('-', "_");
            let desired = parse_load_items(&args.file, &wrapper)?;
            let opts = walk_options()?;
            let existing = client
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            let mut existing_map = BTreeMap::new();
            for item in &existing {
                let obj = to_object(item)?;
                if let Some(n) = obj.get("name").and_then(Value::as_str) {
                    existing_map.insert(n.to_owned(), obj);
                }
            }
            check_conflicts(client.singular(), &desired, &existing_map, on_conflict)?;
            let mut report = LoadReport::new(client.plural(), args.dry_run);
            for mut item in desired {
                let name = require_name(client.singular(), &item)?;
                if let Some(current) = existing_map.get(&name) {
                    match on_conflict {
                        OnConflict::Error => unreachable!(),
                        OnConflict::Skip => report.record(
                            name,
                            if args.dry_run {
                                LoadAction::WouldSkip
                            } else {
                                LoadAction::Skipped
                            },
                            current.get("id").and_then(Value::as_str).map(str::to_owned),
                        ),
                        OnConflict::Update => {
                            let id = require_id(current)?;
                            let mut merged = current.clone();
                            for (k, v) in item {
                                merged.insert(k, v);
                            }
                            merged.insert("id".into(), Value::String(id.clone()));
                            let model: C::Update = serde_json::from_value(Value::Object(merged))
                                .map_err(|err| {
                                    CliError::usage(format!(
                                        "Invalid {} load update payload for '{name}': {err}",
                                        client.singular()
                                    ))
                                })?;
                            if args.dry_run {
                                report.record(name, LoadAction::WouldUpdate, Some(id));
                            } else {
                                let wopts = read_options()?;
                                let updated = client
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
                                let uobj = to_object(&updated)?;
                                report.record(
                                    name,
                                    LoadAction::Updated,
                                    uobj.get("id").and_then(Value::as_str).map(str::to_owned),
                                );
                            }
                        }
                    }
                } else {
                    strip_id(&mut item);
                    let model: C::Create =
                        serde_json::from_value(Value::Object(item)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid {} load create payload for '{name}': {err}",
                                client.singular()
                            ))
                        })?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldCreate, None);
                    } else {
                        let wopts = read_options()?;
                        let created = client.create(&model, Some(&wopts)).await.map_err(|e| {
                            map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                        })?;
                        let cobj = to_object(&created)?;
                        report.record(
                            name,
                            LoadAction::Created,
                            cobj.get("id").and_then(Value::as_str).map(str::to_owned),
                        );
                    }
                }
            }
            report.render(&mut invocation.output, format)
        }
    }
}

async fn run_mobile_id_create<C, F>(
    client: &C,
    invocation: &mut Invocation,
    overrides: &StrataOverridesArgs,
    format: Format,
    populate: F,
) -> Result<(), CliError>
where
    C: MobileIdCrudClient,
    F: FnOnce(&mut Map<String, Value>) -> Result<(), CliError>,
{
    let mut obj = match overrides.file.as_deref() {
        Some(path) => read_object_file(path)?,
        None => Map::new(),
    };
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
            client.singular()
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
        &format!("Strata Mobile Agent — {} created", client.singular()),
        MOBILE_USERS_FOLDER,
        &created,
    )
}

async fn run_mobile_id_update<C, F>(
    client: &C,
    invocation: &mut Invocation,
    reference: &str,
    overrides: &StrataOverridesArgs,
    format: Format,
    mutate: F,
) -> Result<(), CliError>
where
    C: MobileIdCrudClient,
    F: FnOnce(&mut Map<String, Value>) -> Result<(), CliError>,
{
    let existing = resolve_mobile_id(client, invocation, reference).await?;
    let mut obj = to_object(&existing)?;
    let id = require_id(&obj)?;
    if let Some(path) = overrides.file.as_deref() {
        for (k, v) in read_object_file(path)? {
            obj.insert(k, v);
        }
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
            client.singular()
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
        &format!("Strata Mobile Agent — {} updated", client.singular()),
        &id,
        &updated,
    )
}

fn write_backup_items<T: Serialize>(
    invocation: &mut Invocation,
    items: &[T],
    plural: &str,
    wrapper: &str,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    let values: Vec<Value> = items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize backup items"))?;
    let serialized = serialize_backup(&values, wrapper, format)?;
    write_backup(
        &serialized,
        args.file.as_deref(),
        args.force,
        &mut invocation.output,
    )?;
    if let Some(ref path) = args.file {
        invocation.output.success(&format!(
            "Backed up {} {plural} item(s) to {path}",
            values.len()
        ));
    }
    Ok(())
}

fn check_conflicts(
    singular: &str,
    desired: &[Map<String, Value>],
    existing: &BTreeMap<String, Map<String, Value>>,
    on_conflict: OnConflict,
) -> Result<(), CliError> {
    if on_conflict == OnConflict::Error {
        let conflicts: Vec<String> = desired
            .iter()
            .filter_map(|item| item.get("name").and_then(Value::as_str))
            .filter(|name| existing.contains_key(*name))
            .map(str::to_owned)
            .collect();
        if !conflicts.is_empty() {
            return Err(CliError::operational(format!(
                "Refusing to load: {singular} already exists: {} (re-run with --on-conflict skip or --on-conflict update)",
                conflicts.join(", ")
            )));
        }
    }
    Ok(())
}

fn require_name(singular: &str, item: &Map<String, Value>) -> Result<String, CliError> {
    item.get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            CliError::usage(format!(
                "Every {singular} item in --file must include a non-empty 'name'"
            ))
        })
}

// ---------------------------------------------------------------------------
// Validation & payload helpers
// ---------------------------------------------------------------------------

fn agent_secret_spec<'a>(
    label: &'a str,
    flag: &'a str,
    argv: Option<&'a str>,
    from_stdin: bool,
    from_file: Option<&'a str>,
    prompt: bool,
) -> SecretInput<'a> {
    SecretInput {
        label,
        flag,
        argv,
        from_stdin,
        from_file,
        required: prompt,
    }
}

fn validate_secret_combo(
    label: &str,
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
    validate_secret_flags(&agent_secret_spec(
        label, flag, argv, from_stdin, from_file, prompt,
    ))
}

fn register_inline_agent_ui_secrets(agent_ui: Option<&str>, invocation: &mut Invocation) {
    if let Some(raw) = agent_ui
        && let Ok(map) = parse_kv_object(raw, "--agent-ui")
    {
        let mut warned = false;
        for key in ["passcode", "uninstall_password"] {
            if let Some(secret) = map.get(key).and_then(Value::as_str)
                && !secret.is_empty()
            {
                invocation.secrets.add(secret);
                if !warned {
                    invocation.output.warning(
                        "Passing passcode/uninstall_password inside --agent-ui exposes secrets in process lists; prefer --passcode-stdin / --uninstall-password-stdin",
                    );
                    warned = true;
                }
            }
        }
    }
}

fn parse_named_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let map = parse_kv_object(spec, flag)?;
    if map
        .get("name")
        .and_then(Value::as_str)
        .is_none_or(|n| n.trim().is_empty())
    {
        return Err(CliError::usage(format!(
            "Invalid {flag}: every item must specify a non-empty name=..."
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

fn validate_yes_no(flag: &str, raw: Option<&str>) -> Result<(), CliError> {
    if let Some(v) = raw
        && !matches!(v.to_ascii_lowercase().as_str(), "yes" | "no")
    {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{v}': expected yes or no"
        )));
    }
    Ok(())
}

fn validate_enum_opt(flag: &str, raw: Option<&str>, allowed: &[&str]) -> Result<(), CliError> {
    if let Some(v) = raw
        && !allowed.contains(&v)
    {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{v}': expected one of {}",
            allowed.join(", ")
        )));
    }
    Ok(())
}

// --- 1. agent-profiles ---

const AGENT_OS: &[&str] = &[
    "Android",
    "Chrome",
    "IoT",
    "Linux",
    "Mac",
    "Windows",
    "WindowsUWP",
    "iOS",
];
const SAVE_CREDS: &[&str] = &["0", "1", "2", "3"];

fn validate_os_list(raw: &[String], allowed: &[&str]) -> Result<(), CliError> {
    for os in parse_list(raw) {
        if !allowed.contains(&os.as_str()) {
            return Err(CliError::usage(format!(
                "Invalid --os '{os}': expected one of {}",
                allowed.join(", ")
            )));
        }
    }
    Ok(())
}

fn validate_agent_profile_create(args: &AgentProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_os_list(&args.os, AGENT_OS)?;
    validate_enum_opt(
        "--save-user-credentials",
        args.save_user_credentials.as_deref(),
        SAVE_CREDS,
    )?;
    validate_yes_no(
        "--machine-account-exists-with-serialno",
        args.machine_account_exists_with_serialno.as_deref(),
    )?;
    for (flag, raw) in [
        ("--agent-ui", args.agent_ui.as_deref()),
        (
            "--authentication-override",
            args.authentication_override.as_deref(),
        ),
        ("--certificate", args.certificate.as_deref()),
        ("--client-certificate", args.client_certificate.as_deref()),
        ("--custom-checks", args.custom_checks.as_deref()),
        ("--gateways", args.gateways.as_deref()),
        ("--gp-app-config", args.gp_app_config.as_deref()),
        ("--hip-collection", args.hip_collection.as_deref()),
        (
            "--internal-host-detection",
            args.internal_host_detection.as_deref(),
        ),
        (
            "--internal-host-detection-v6",
            args.internal_host_detection_v6.as_deref(),
        ),
    ] {
        if let Some(s) = raw {
            parse_kv_object(s, flag)?;
        }
    }
    validate_secret_combo(
        "Agent UI passcode",
        "passcode",
        args.passcode.as_deref(),
        args.passcode_stdin,
        args.passcode_file.as_deref(),
        args.passcode_prompt,
    )?;
    validate_secret_combo(
        "Agent UI uninstall password",
        "uninstall-password",
        args.uninstall_password.as_deref(),
        args.uninstall_password_stdin,
        args.uninstall_password_file.as_deref(),
        args.uninstall_password_prompt,
    )?;
    Ok(())
}

fn populate_agent_profile_create(
    obj: &mut Map<String, Value>,
    args: &AgentProfileCreateArgs,
    passcode: Option<&str>,
    uninstall_password: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if !args.os.is_empty() {
        obj.insert("os".into(), json_string_array(&parse_list(&args.os)));
    }
    if !args.source_user.is_empty() {
        obj.insert(
            "source_user".into(),
            json_string_array(&parse_list(&args.source_user)),
        );
    }
    if let Some(ref v) = args.save_user_credentials {
        obj.insert("save_user_credentials".into(), Value::String(v.clone()));
    }
    if !args.third_party_vpn_client.is_empty() {
        obj.insert(
            "third_party_vpn_clients".into(),
            json_string_array(&parse_list(&args.third_party_vpn_client)),
        );
    }
    if args.agent_ui.is_some() || passcode.is_some() || uninstall_password.is_some() {
        let mut ui = match args.agent_ui.as_deref() {
            Some(s) => parse_kv_object(s, "--agent-ui")?,
            None => obj
                .get("agent_ui")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(p) = passcode {
            ui.insert("passcode".into(), Value::String(p.to_owned()));
        }
        if let Some(u) = uninstall_password {
            ui.insert("uninstall_password".into(), Value::String(u.to_owned()));
        }
        obj.insert("agent_ui".into(), Value::Object(ui));
    }
    for (field, flag, raw) in [
        (
            "authentication_override",
            "--authentication-override",
            args.authentication_override.as_deref(),
        ),
        ("certificate", "--certificate", args.certificate.as_deref()),
        (
            "client_certificate",
            "--client-certificate",
            args.client_certificate.as_deref(),
        ),
        (
            "custom_checks",
            "--custom-checks",
            args.custom_checks.as_deref(),
        ),
        ("gateways", "--gateways", args.gateways.as_deref()),
        (
            "gp_app_config",
            "--gp-app-config",
            args.gp_app_config.as_deref(),
        ),
        (
            "hip_collection",
            "--hip-collection",
            args.hip_collection.as_deref(),
        ),
        (
            "internal_host_detection",
            "--internal-host-detection",
            args.internal_host_detection.as_deref(),
        ),
        (
            "internal_host_detection_v6",
            "--internal-host-detection-v6",
            args.internal_host_detection_v6.as_deref(),
        ),
    ] {
        if let Some(s) = raw {
            obj.insert(field.into(), Value::Object(parse_kv_object(s, flag)?));
        }
    }
    if let Some(ref yn) = args.machine_account_exists_with_serialno {
        let key = yn.to_ascii_lowercase();
        obj.insert(
            "machine_account_exists_with_serialno".into(),
            json!({ key: {} }),
        );
    }
    Ok(())
}

fn validate_agent_profile_update(args: &AgentProfileUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(&args.os, &args.add_os, &args.remove_os, args.clear_os, "os")?;
    validate_os_list(&args.os, AGENT_OS)?;
    validate_os_list(&args.add_os, AGENT_OS)?;
    validate_list_edit_flags(
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_users,
        "source-user",
    )?;
    validate_list_edit_flags(
        &args.third_party_vpn_client,
        &args.add_third_party_vpn_client,
        &args.remove_third_party_vpn_client,
        args.clear_third_party_vpn_clients,
        "third-party-vpn-client",
    )?;
    validate_enum_opt(
        "--save-user-credentials",
        args.save_user_credentials.as_deref(),
        SAVE_CREDS,
    )?;
    validate_opt_clear("agent-ui", args.agent_ui.is_some(), args.clear_agent_ui)?;
    validate_opt_clear(
        "authentication-override",
        args.authentication_override.is_some(),
        args.clear_authentication_override,
    )?;
    validate_opt_clear(
        "certificate",
        args.certificate.is_some(),
        args.clear_certificate,
    )?;
    validate_opt_clear(
        "client-certificate",
        args.client_certificate.is_some(),
        args.clear_client_certificate,
    )?;
    validate_opt_clear(
        "custom-checks",
        args.custom_checks.is_some(),
        args.clear_custom_checks,
    )?;
    validate_opt_clear("gateways", args.gateways.is_some(), args.clear_gateways)?;
    validate_opt_clear(
        "gp-app-config",
        args.gp_app_config.is_some(),
        args.clear_gp_app_config,
    )?;
    validate_opt_clear(
        "hip-collection",
        args.hip_collection.is_some(),
        args.clear_hip_collection,
    )?;
    validate_opt_clear(
        "internal-host-detection",
        args.internal_host_detection.is_some(),
        args.clear_internal_host_detection,
    )?;
    validate_opt_clear(
        "internal-host-detection-v6",
        args.internal_host_detection_v6.is_some(),
        args.clear_internal_host_detection_v6,
    )?;
    validate_opt_clear(
        "machine-account-exists-with-serialno",
        args.machine_account_exists_with_serialno.is_some(),
        args.clear_machine_account_exists_with_serialno,
    )?;
    validate_yes_no(
        "--machine-account-exists-with-serialno",
        args.machine_account_exists_with_serialno.as_deref(),
    )?;
    for (flag, raw) in [
        ("--agent-ui", args.agent_ui.as_deref()),
        (
            "--authentication-override",
            args.authentication_override.as_deref(),
        ),
        ("--certificate", args.certificate.as_deref()),
        ("--client-certificate", args.client_certificate.as_deref()),
        ("--custom-checks", args.custom_checks.as_deref()),
        ("--gateways", args.gateways.as_deref()),
        ("--gp-app-config", args.gp_app_config.as_deref()),
        ("--hip-collection", args.hip_collection.as_deref()),
        (
            "--internal-host-detection",
            args.internal_host_detection.as_deref(),
        ),
        (
            "--internal-host-detection-v6",
            args.internal_host_detection_v6.as_deref(),
        ),
    ] {
        if let Some(s) = raw {
            parse_kv_object(s, flag)?;
        }
    }
    validate_secret_combo(
        "Agent UI passcode",
        "passcode",
        args.passcode.as_deref(),
        args.passcode_stdin,
        args.passcode_file.as_deref(),
        args.passcode_prompt,
    )?;
    validate_secret_combo(
        "Agent UI uninstall password",
        "uninstall-password",
        args.uninstall_password.as_deref(),
        args.uninstall_password_stdin,
        args.uninstall_password_file.as_deref(),
        args.uninstall_password_prompt,
    )?;
    Ok(())
}

fn mutate_agent_profile_update(
    obj: &mut Map<String, Value>,
    args: &AgentProfileUpdateArgs,
    passcode: Option<&str>,
    uninstall_password: Option<&str>,
) -> Result<(), CliError> {
    apply_json_list_edits(
        obj,
        "os",
        &args.os,
        &args.add_os,
        &args.remove_os,
        args.clear_os,
        "os",
    )?;
    apply_json_list_edits(
        obj,
        "source_user",
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_users,
        "source-user",
    )?;
    if let Some(ref v) = args.save_user_credentials {
        obj.insert("save_user_credentials".into(), Value::String(v.clone()));
    }
    apply_json_list_edits(
        obj,
        "third_party_vpn_clients",
        &args.third_party_vpn_client,
        &args.add_third_party_vpn_client,
        &args.remove_third_party_vpn_client,
        args.clear_third_party_vpn_clients,
        "third-party-vpn-client",
    )?;
    if args.clear_agent_ui {
        obj.remove("agent_ui");
    } else if args.agent_ui.is_some() || passcode.is_some() || uninstall_password.is_some() {
        let mut ui = match args.agent_ui.as_deref() {
            Some(s) => parse_kv_object(s, "--agent-ui")?,
            None => obj
                .get("agent_ui")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(p) = passcode {
            ui.insert("passcode".into(), Value::String(p.to_owned()));
        }
        if let Some(u) = uninstall_password {
            ui.insert("uninstall_password".into(), Value::String(u.to_owned()));
        }
        obj.insert("agent_ui".into(), Value::Object(ui));
    }
    for (field, flag, raw, clear) in [
        (
            "authentication_override",
            "--authentication-override",
            args.authentication_override.as_deref(),
            args.clear_authentication_override,
        ),
        (
            "certificate",
            "--certificate",
            args.certificate.as_deref(),
            args.clear_certificate,
        ),
        (
            "client_certificate",
            "--client-certificate",
            args.client_certificate.as_deref(),
            args.clear_client_certificate,
        ),
        (
            "custom_checks",
            "--custom-checks",
            args.custom_checks.as_deref(),
            args.clear_custom_checks,
        ),
        (
            "gateways",
            "--gateways",
            args.gateways.as_deref(),
            args.clear_gateways,
        ),
        (
            "gp_app_config",
            "--gp-app-config",
            args.gp_app_config.as_deref(),
            args.clear_gp_app_config,
        ),
        (
            "hip_collection",
            "--hip-collection",
            args.hip_collection.as_deref(),
            args.clear_hip_collection,
        ),
        (
            "internal_host_detection",
            "--internal-host-detection",
            args.internal_host_detection.as_deref(),
            args.clear_internal_host_detection,
        ),
        (
            "internal_host_detection_v6",
            "--internal-host-detection-v6",
            args.internal_host_detection_v6.as_deref(),
            args.clear_internal_host_detection_v6,
        ),
    ] {
        if clear {
            obj.remove(field);
        } else if let Some(s) = raw {
            obj.insert(field.into(), Value::Object(parse_kv_object(s, flag)?));
        }
    }
    if args.clear_machine_account_exists_with_serialno {
        obj.remove("machine_account_exists_with_serialno");
    } else if let Some(ref yn) = args.machine_account_exists_with_serialno {
        let key = yn.to_ascii_lowercase();
        obj.insert(
            "machine_account_exists_with_serialno".into(),
            json!({ key: {} }),
        );
    }
    Ok(())
}

// --- 3. auth-settings ---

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

fn validate_auth_settings_create(args: &AuthSettingsCreateArgs) -> Result<(), CliError> {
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
    )?;
    Ok(())
}

fn populate_auth_settings_create(
    obj: &mut Map<String, Value>,
    args: &AuthSettingsCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.authentication_profile {
        obj.insert("authentication_profile".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.os {
        obj.insert("os".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(
        obj,
        "user_credential_or_client_cert_required",
        "--user-credential-or-client-cert-required",
        args.user_credential_or_client_cert_required.as_deref(),
    )?;
    Ok(())
}

fn validate_auth_settings_update(args: &AuthSettingsUpdateArgs) -> Result<(), CliError> {
    validate_enum_opt("--os", args.os.as_deref(), AUTH_SETTINGS_OS)?;
    validate_opt_bool(
        "--user-credential-or-client-cert-required",
        args.user_credential_or_client_cert_required.as_deref(),
    )?;
    Ok(())
}

fn mutate_auth_settings_update(
    obj: &mut Map<String, Value>,
    args: &AuthSettingsUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.authentication_profile {
        obj.insert("authentication_profile".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.os {
        obj.insert("os".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(
        obj,
        "user_credential_or_client_cert_required",
        "--user-credential-or-client-cert-required",
        args.user_credential_or_client_cert_required.as_deref(),
    )?;
    Ok(())
}

// --- 4. forwarding-profiles ---

fn normalize_fwd_profile_type(raw: &str) -> Result<&'static str, CliError> {
    match raw.to_ascii_lowercase().replace('-', "_").as_str() {
        "global_protect_proxy" => Ok("global_protect_proxy"),
        "pac_file" => Ok("pac_file"),
        "ztna_agent" => Ok("ztna_agent"),
        _ => Err(CliError::usage(format!(
            "Invalid --type '{raw}': expected global-protect-proxy, pac-file, or ztna-agent"
        ))),
    }
}

fn validate_fwd_profile_create(args: &ForwardingProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_enum_opt(
        "--definition-method",
        args.definition_method.as_deref(),
        &["rules", "pac-file"],
    )?;
    if let Some(ref t) = args.profile_type {
        normalize_fwd_profile_type(t)?;
    }
    for r in &args.forwarding_rule {
        parse_named_spec(r, "--forwarding-rule")?;
    }
    if let Some(ref br) = args.block_rule {
        parse_kv_object(br, "--block-rule")?;
    }
    validate_opt_bool("--pac-upload", args.pac_upload.as_deref())?;
    if let Some(ref tc) = args.type_config {
        parse_kv_object(tc, "--type-config")?;
    }
    Ok(())
}

fn populate_fwd_profile_create(
    obj: &mut Map<String, Value>,
    args: &ForwardingProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.definition_method {
        obj.insert("definition_method".into(), Value::String(v.clone()));
    }
    if let Some(ref tc) = args.type_config {
        obj.insert(
            "type".into(),
            Value::Object(parse_kv_object(tc, "--type-config")?),
        );
    } else if let Some(ref raw_ty) = args.profile_type {
        let key = normalize_fwd_profile_type(raw_ty)?;
        let mut inner = Map::new();
        if !args.forwarding_rule.is_empty() {
            let mut rules = Vec::with_capacity(args.forwarding_rule.len());
            for r in &args.forwarding_rule {
                rules.push(Value::Object(parse_named_spec(r, "--forwarding-rule")?));
            }
            inner.insert("forwarding_rules".into(), Value::Array(rules));
        }
        if let Some(ref br) = args.block_rule {
            inner.insert(
                "block_rule".into(),
                Value::Object(parse_kv_object(br, "--block-rule")?),
            );
        }
        apply_opt_bool_field(
            &mut inner,
            "pac_upload",
            "--pac-upload",
            args.pac_upload.as_deref(),
        )?;
        obj.insert("type".into(), json!({ key: inner }));
    }
    Ok(())
}

fn validate_fwd_profile_update(args: &ForwardingProfileUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_enum_opt(
        "--definition-method",
        args.definition_method.as_deref(),
        &["rules", "pac-file"],
    )?;
    validate_opt_clear(
        "type",
        args.profile_type.is_some() || args.type_config.is_some(),
        args.clear_type,
    )?;
    if let Some(ref t) = args.profile_type {
        normalize_fwd_profile_type(t)?;
    }
    validate_named_item_edit_flags(
        &args.forwarding_rule,
        &args.add_forwarding_rule,
        &args.remove_forwarding_rule,
        args.clear_forwarding_rules,
        "forwarding-rule",
    )?;
    for r in &args.forwarding_rule {
        parse_named_spec(r, "--forwarding-rule")?;
    }
    for r in &args.add_forwarding_rule {
        parse_named_spec(r, "--add-forwarding-rule")?;
    }
    validate_opt_clear(
        "block-rule",
        args.block_rule.is_some(),
        args.clear_block_rule,
    )?;
    if let Some(ref br) = args.block_rule {
        parse_kv_object(br, "--block-rule")?;
    }
    validate_opt_bool("--pac-upload", args.pac_upload.as_deref())?;
    if let Some(ref tc) = args.type_config {
        parse_kv_object(tc, "--type-config")?;
    }
    Ok(())
}

fn mutate_fwd_profile_update(
    obj: &mut Map<String, Value>,
    args: &ForwardingProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if let Some(ref v) = args.definition_method {
        obj.insert("definition_method".into(), Value::String(v.clone()));
    }
    if args.clear_type {
        obj.remove("type");
        return Ok(());
    }
    if let Some(ref tc) = args.type_config {
        obj.insert(
            "type".into(),
            Value::Object(parse_kv_object(tc, "--type-config")?),
        );
        return Ok(());
    }
    let has_inner_edits = args.profile_type.is_some()
        || !args.forwarding_rule.is_empty()
        || !args.add_forwarding_rule.is_empty()
        || !args.remove_forwarding_rule.is_empty()
        || args.clear_forwarding_rules
        || args.block_rule.is_some()
        || args.clear_block_rule
        || args.pac_upload.is_some();
    if has_inner_edits {
        let key: String = match args.profile_type.as_deref() {
            Some(t) => normalize_fwd_profile_type(t)?.to_owned(),
            None => obj
                .get("type")
                .and_then(Value::as_object)
                .and_then(|m| m.keys().next())
                .cloned()
                .unwrap_or_else(|| "global_protect_proxy".to_owned()),
        };
        let mut inner = obj
            .get("type")
            .and_then(Value::as_object)
            .and_then(|m| m.get(&key))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_named_item_edits(
            &mut inner,
            "forwarding_rules",
            &args.forwarding_rule,
            &args.add_forwarding_rule,
            &args.remove_forwarding_rule,
            args.clear_forwarding_rules,
            "forwarding-rule",
            parse_named_spec,
        )?;
        if args.clear_block_rule {
            inner.remove("block_rule");
        } else if let Some(ref br) = args.block_rule {
            inner.insert(
                "block_rule".into(),
                Value::Object(parse_kv_object(br, "--block-rule")?),
            );
        }
        apply_opt_bool_field(
            &mut inner,
            "pac_upload",
            "--pac-upload",
            args.pac_upload.as_deref(),
        )?;
        obj.insert("type".into(), json!({ key: inner }));
    }
    Ok(())
}

// --- 5. forwarding-destinations ---

fn validate_fwd_dest_create(args: &ForwardingDestCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for f in &args.fqdn {
        parse_named_spec(f, "--fqdn")?;
    }
    for ip in &args.ip_address {
        parse_named_spec(ip, "--ip-address")?;
    }
    Ok(())
}

fn populate_fwd_dest_create(
    obj: &mut Map<String, Value>,
    args: &ForwardingDestCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if !args.fqdn.is_empty() {
        let mut items = Vec::with_capacity(args.fqdn.len());
        for f in &args.fqdn {
            items.push(Value::Object(parse_named_spec(f, "--fqdn")?));
        }
        obj.insert("fqdn".into(), Value::Array(items));
    }
    if !args.ip_address.is_empty() {
        let mut items = Vec::with_capacity(args.ip_address.len());
        for ip in &args.ip_address {
            items.push(Value::Object(parse_named_spec(ip, "--ip-address")?));
        }
        obj.insert("ip_addresses".into(), Value::Array(items));
    }
    Ok(())
}

fn validate_fwd_dest_update(args: &ForwardingDestUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_named_item_edit_flags(
        &args.fqdn,
        &args.add_fqdn,
        &args.remove_fqdn,
        args.clear_fqdns,
        "fqdn",
    )?;
    for f in &args.fqdn {
        parse_named_spec(f, "--fqdn")?;
    }
    for f in &args.add_fqdn {
        parse_named_spec(f, "--add-fqdn")?;
    }
    validate_named_item_edit_flags(
        &args.ip_address,
        &args.add_ip_address,
        &args.remove_ip_address,
        args.clear_ip_addresses,
        "ip-address",
    )?;
    for ip in &args.ip_address {
        parse_named_spec(ip, "--ip-address")?;
    }
    for ip in &args.add_ip_address {
        parse_named_spec(ip, "--add-ip-address")?;
    }
    Ok(())
}

fn mutate_fwd_dest_update(
    obj: &mut Map<String, Value>,
    args: &ForwardingDestUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_named_item_edits(
        obj,
        "fqdn",
        &args.fqdn,
        &args.add_fqdn,
        &args.remove_fqdn,
        args.clear_fqdns,
        "fqdn",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "ip_addresses",
        &args.ip_address,
        &args.add_ip_address,
        &args.remove_ip_address,
        args.clear_ip_addresses,
        "ip-address",
        parse_named_spec,
    )?;
    Ok(())
}

// --- 6. forwarding-proxies ---

fn validate_fwd_proxy_create(args: &ForwardingProxyCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_enum_opt(
        "--type",
        args.proxy_type.as_deref(),
        &["gp-and-pac", "ztna-agent"],
    )?;
    validate_enum_opt(
        "--fallback-option",
        args.fallback_option.as_deref(),
        &["fail-open", "fail-safe"],
    )?;
    validate_enum_opt(
        "--location-preference",
        args.location_preference.as_deref(),
        &["best-available-pa-location", "specific-pa-location"],
    )?;
    for c in &args.connectivity_preference {
        parse_named_spec(c, "--connectivity-preference")?;
    }
    for l in &args.prisma_access_location {
        parse_named_spec(l, "--prisma-access-location")?;
    }
    if let Some(ref p) = args.proxy_1 {
        parse_kv_object(p, "--proxy-1")?;
    }
    if let Some(ref p) = args.proxy_2 {
        parse_kv_object(p, "--proxy-2")?;
    }
    Ok(())
}

fn populate_fwd_proxy_create(
    obj: &mut Map<String, Value>,
    args: &ForwardingProxyCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.proxy_type {
        obj.insert("type".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.fallback_option {
        obj.insert("fallback_option".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.location_preference {
        obj.insert("location_preference".into(), Value::String(v.clone()));
    }
    if !args.connectivity_preference.is_empty() {
        let mut items = Vec::with_capacity(args.connectivity_preference.len());
        for c in &args.connectivity_preference {
            items.push(Value::Object(parse_named_spec(
                c,
                "--connectivity-preference",
            )?));
        }
        obj.insert("connectivity_preference".into(), Value::Array(items));
    }
    if !args.prisma_access_location.is_empty() {
        let mut items = Vec::with_capacity(args.prisma_access_location.len());
        for l in &args.prisma_access_location {
            items.push(Value::Object(parse_named_spec(
                l,
                "--prisma-access-location",
            )?));
        }
        obj.insert("prisma_access_locations".into(), Value::Array(items));
    }
    if let Some(ref p) = args.proxy_1 {
        obj.insert(
            "proxy_1".into(),
            Value::Object(parse_kv_object(p, "--proxy-1")?),
        );
    }
    if let Some(ref p) = args.proxy_2 {
        obj.insert(
            "proxy_2".into(),
            Value::Object(parse_kv_object(p, "--proxy-2")?),
        );
    }
    Ok(())
}

fn validate_fwd_proxy_update(args: &ForwardingProxyUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_enum_opt(
        "--type",
        args.proxy_type.as_deref(),
        &["gp-and-pac", "ztna-agent"],
    )?;
    validate_enum_opt(
        "--fallback-option",
        args.fallback_option.as_deref(),
        &["fail-open", "fail-safe"],
    )?;
    validate_enum_opt(
        "--location-preference",
        args.location_preference.as_deref(),
        &["best-available-pa-location", "specific-pa-location"],
    )?;
    validate_named_item_edit_flags(
        &args.connectivity_preference,
        &args.add_connectivity_preference,
        &args.remove_connectivity_preference,
        args.clear_connectivity_preferences,
        "connectivity-preference",
    )?;
    for c in &args.connectivity_preference {
        parse_named_spec(c, "--connectivity-preference")?;
    }
    for c in &args.add_connectivity_preference {
        parse_named_spec(c, "--add-connectivity-preference")?;
    }
    validate_named_item_edit_flags(
        &args.prisma_access_location,
        &args.add_prisma_access_location,
        &args.remove_prisma_access_location,
        args.clear_prisma_access_locations,
        "prisma-access-location",
    )?;
    for l in &args.prisma_access_location {
        parse_named_spec(l, "--prisma-access-location")?;
    }
    for l in &args.add_prisma_access_location {
        parse_named_spec(l, "--add-prisma-access-location")?;
    }
    validate_opt_clear("proxy-1", args.proxy_1.is_some(), args.clear_proxy_1)?;
    validate_opt_clear("proxy-2", args.proxy_2.is_some(), args.clear_proxy_2)?;
    if let Some(ref p) = args.proxy_1 {
        parse_kv_object(p, "--proxy-1")?;
    }
    if let Some(ref p) = args.proxy_2 {
        parse_kv_object(p, "--proxy-2")?;
    }
    Ok(())
}

fn mutate_fwd_proxy_update(
    obj: &mut Map<String, Value>,
    args: &ForwardingProxyUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if let Some(ref v) = args.proxy_type {
        obj.insert("type".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.fallback_option {
        obj.insert("fallback_option".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.location_preference {
        obj.insert("location_preference".into(), Value::String(v.clone()));
    }
    apply_named_item_edits(
        obj,
        "connectivity_preference",
        &args.connectivity_preference,
        &args.add_connectivity_preference,
        &args.remove_connectivity_preference,
        args.clear_connectivity_preferences,
        "connectivity-preference",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "prisma_access_locations",
        &args.prisma_access_location,
        &args.add_prisma_access_location,
        &args.remove_prisma_access_location,
        args.clear_prisma_access_locations,
        "prisma-access-location",
        parse_named_spec,
    )?;
    if args.clear_proxy_1 {
        obj.remove("proxy_1");
    } else if let Some(ref p) = args.proxy_1 {
        obj.insert(
            "proxy_1".into(),
            Value::Object(parse_kv_object(p, "--proxy-1")?),
        );
    }
    if args.clear_proxy_2 {
        obj.remove("proxy_2");
    } else if let Some(ref p) = args.proxy_2 {
        obj.insert(
            "proxy_2".into(),
            Value::Object(parse_kv_object(p, "--proxy-2")?),
        );
    }
    Ok(())
}

// --- 7. forwarding-source-apps ---

fn validate_fwd_source_apps_create(args: &ForwardingSourceAppsCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.application.is_empty() {
            return Err(CliError::usage(
                "At least one --application is required unless --file is given",
            ));
        }
    }
    Ok(())
}

fn populate_fwd_source_apps_create(
    obj: &mut Map<String, Value>,
    args: &ForwardingSourceAppsCreateArgs,
) {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if !args.application.is_empty() {
        obj.insert(
            "applications".into(),
            json_string_array(&parse_list(&args.application)),
        );
    }
}

fn validate_fwd_source_apps_update(args: &ForwardingSourceAppsUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_list_edit_flags(
        &args.application,
        &args.add_application,
        &args.remove_application,
        args.clear_applications,
        "application",
    )?;
    Ok(())
}

fn mutate_fwd_source_apps_update(
    obj: &mut Map<String, Value>,
    args: &ForwardingSourceAppsUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_json_list_edits(
        obj,
        "applications",
        &args.application,
        &args.add_application,
        &args.remove_application,
        args.clear_applications,
        "application",
    )?;
    Ok(())
}

// --- 8. forwarding-user-locations ---

fn validate_fwd_user_loc_create(args: &ForwardingUserLocCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.internal_host_detection.is_none() && args.ip_address.is_empty() {
            return Err(CliError::usage(
                "Specify --internal-host-detection or --ip-address unless --file is given",
            ));
        }
    }
    if let Some(ref ihd) = args.internal_host_detection {
        parse_kv_object(ihd, "--internal-host-detection")?;
    }
    Ok(())
}

fn populate_fwd_user_loc_create(
    obj: &mut Map<String, Value>,
    args: &ForwardingUserLocCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if args.internal_host_detection.is_some() || !args.ip_address.is_empty() {
        let mut choice = Map::new();
        if let Some(ref ihd) = args.internal_host_detection {
            choice.insert(
                "internal_host_detection".into(),
                Value::Object(parse_kv_object(ihd, "--internal-host-detection")?),
            );
        }
        if !args.ip_address.is_empty() {
            let entries: Vec<Value> = parse_list(&args.ip_address)
                .into_iter()
                .map(|ip| json!({ "name": ip }))
                .collect();
            choice.insert("ip_addresses".into(), Value::Array(entries));
        }
        obj.insert("choice".into(), Value::Object(choice));
    }
    Ok(())
}

fn validate_fwd_user_loc_update(args: &ForwardingUserLocUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear(
        "internal-host-detection",
        args.internal_host_detection.is_some(),
        args.clear_internal_host_detection,
    )?;
    if let Some(ref ihd) = args.internal_host_detection {
        parse_kv_object(ihd, "--internal-host-detection")?;
    }
    validate_list_edit_flags(
        &args.ip_address,
        &args.add_ip_address,
        &args.remove_ip_address,
        args.clear_ip_addresses,
        "ip-address",
    )?;
    Ok(())
}

fn mutate_fwd_user_loc_update(
    obj: &mut Map<String, Value>,
    args: &ForwardingUserLocUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    let has_choice = args.internal_host_detection.is_some()
        || args.clear_internal_host_detection
        || !args.ip_address.is_empty()
        || !args.add_ip_address.is_empty()
        || !args.remove_ip_address.is_empty()
        || args.clear_ip_addresses;
    if has_choice {
        let mut choice = obj
            .get("choice")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if args.clear_internal_host_detection {
            choice.remove("internal_host_detection");
        } else if let Some(ref ihd) = args.internal_host_detection {
            choice.insert(
                "internal_host_detection".into(),
                Value::Object(parse_kv_object(ihd, "--internal-host-detection")?),
            );
        }
        if args.clear_ip_addresses {
            choice.remove("ip_addresses");
        } else if !args.ip_address.is_empty() {
            let entries: Vec<Value> = parse_list(&args.ip_address)
                .into_iter()
                .map(|ip| json!({ "name": ip }))
                .collect();
            choice.insert("ip_addresses".into(), Value::Array(entries));
        } else if !args.add_ip_address.is_empty() || !args.remove_ip_address.is_empty() {
            let mut cur: Vec<String> = choice
                .get("ip_addresses")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.get("name").and_then(Value::as_str).map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            for item in parse_list(&args.add_ip_address) {
                if !cur.contains(&item) {
                    cur.push(item);
                }
            }
            let removals = parse_list(&args.remove_ip_address);
            cur.retain(|e| !removals.contains(e));
            let entries: Vec<Value> = cur.into_iter().map(|ip| json!({ "name": ip })).collect();
            choice.insert("ip_addresses".into(), Value::Array(entries));
        }
        obj.insert("choice".into(), Value::Object(choice));
    }
    Ok(())
}

// --- 9. global-settings ---

fn validate_global_settings_update(args: &GlobalSettingsUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "agent-version",
        args.agent_version.is_some(),
        args.clear_agent_version,
    )?;
    validate_named_item_edit_flags(
        &args.manual_gateway_region,
        &args.add_manual_gateway_region,
        &args.remove_manual_gateway_region,
        args.clear_manual_gateway,
        "manual-gateway-region",
    )?;
    for r in &args.manual_gateway_region {
        parse_named_spec(r, "--manual-gateway-region")?;
    }
    for r in &args.add_manual_gateway_region {
        parse_named_spec(r, "--add-manual-gateway-region")?;
    }
    Ok(())
}

fn mutate_global_settings_update(
    obj: &mut Map<String, Value>,
    args: &GlobalSettingsUpdateArgs,
) -> Result<(), CliError> {
    if args.clear_agent_version {
        obj.remove("agent_version");
    } else if let Some(ref v) = args.agent_version {
        obj.insert("agent_version".into(), Value::String(v.clone()));
    }
    if args.clear_manual_gateway {
        obj.remove("manual_gateway");
    } else if !args.manual_gateway_region.is_empty()
        || !args.add_manual_gateway_region.is_empty()
        || !args.remove_manual_gateway_region.is_empty()
    {
        let mut mg = obj
            .get("manual_gateway")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_named_item_edits(
            &mut mg,
            "region",
            &args.manual_gateway_region,
            &args.add_manual_gateway_region,
            &args.remove_manual_gateway_region,
            false,
            "manual-gateway-region",
            parse_named_spec,
        )?;
        obj.insert("manual_gateway".into(), Value::Object(mg));
    }
    Ok(())
}

// --- 10. infrastructure-settings ---

fn validate_infra_create(args: &InfraCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if args.portal_default_domain.is_some() && args.portal_custom_domain.is_some() {
        return Err(CliError::usage(
            "--portal-default-domain and --portal-custom-domain are mutually exclusive",
        ));
    }
    if let Some(ref c) = args.portal_custom_domain {
        parse_kv_object(c, "--portal-custom-domain")?;
    }
    for p in &args.ip_pool {
        parse_named_spec(p, "--ip-pool")?;
    }
    for p in &args.static_ip_pool {
        parse_named_spec(p, "--static-ip-pool")?;
    }
    for d in &args.dns_server {
        parse_named_spec(d, "--dns-server")?;
    }
    validate_yes_no("--enable-wins", args.enable_wins.as_deref())?;
    for w in &args.wins_server {
        parse_named_spec(w, "--wins-server")?;
    }
    validate_opt_bool("--ipv6", args.ipv6.as_deref())?;
    if let Some(ref a) = args.udp_attempts {
        parse_i64_range("--udp-attempts", a, 1, 100)?;
    }
    if let Some(ref i) = args.udp_interval {
        parse_i64_range("--udp-interval", i, 1, 300)?;
    }
    Ok(())
}

fn populate_infra_create(
    obj: &mut Map<String, Value>,
    args: &InfraCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref host) = args.portal_default_domain {
        obj.insert(
            "portal_hostname".into(),
            json!({ "default_domain": { "hostname": host } }),
        );
    } else if let Some(ref custom) = args.portal_custom_domain {
        let map = parse_kv_object(custom, "--portal-custom-domain")?;
        obj.insert("portal_hostname".into(), json!({ "custom_domain": map }));
    }
    if !args.ip_pool.is_empty() {
        let mut items = Vec::with_capacity(args.ip_pool.len());
        for p in &args.ip_pool {
            items.push(Value::Object(parse_named_spec(p, "--ip-pool")?));
        }
        obj.insert("ip_pools".into(), Value::Array(items));
    }
    if !args.static_ip_pool.is_empty() {
        let mut items = Vec::with_capacity(args.static_ip_pool.len());
        for p in &args.static_ip_pool {
            items.push(Value::Object(parse_named_spec(p, "--static-ip-pool")?));
        }
        obj.insert("static_ip_pools".into(), Value::Array(items));
    }
    if !args.dns_server.is_empty() {
        let mut items = Vec::with_capacity(args.dns_server.len());
        for d in &args.dns_server {
            items.push(Value::Object(parse_named_spec(d, "--dns-server")?));
        }
        obj.insert("dns_servers".into(), Value::Array(items));
    }
    apply_infra_wins(obj, args.enable_wins.as_deref(), &args.wins_server)?;
    apply_opt_bool_field(obj, "ipv6", "--ipv6", args.ipv6.as_deref())?;
    apply_infra_udp(
        obj,
        args.udp_attempts.as_deref(),
        args.udp_interval.as_deref(),
    )?;
    Ok(())
}

fn validate_infra_update(args: &InfraUpdateArgs) -> Result<(), CliError> {
    if args.portal_default_domain.is_some() && args.portal_custom_domain.is_some() {
        return Err(CliError::usage(
            "--portal-default-domain and --portal-custom-domain are mutually exclusive",
        ));
    }
    if let Some(ref c) = args.portal_custom_domain {
        parse_kv_object(c, "--portal-custom-domain")?;
    }
    validate_named_item_edit_flags(
        &args.ip_pool,
        &args.add_ip_pool,
        &args.remove_ip_pool,
        args.clear_ip_pools,
        "ip-pool",
    )?;
    for p in &args.ip_pool {
        parse_named_spec(p, "--ip-pool")?;
    }
    for p in &args.add_ip_pool {
        parse_named_spec(p, "--add-ip-pool")?;
    }
    validate_named_item_edit_flags(
        &args.static_ip_pool,
        &args.add_static_ip_pool,
        &args.remove_static_ip_pool,
        args.clear_static_ip_pools,
        "static-ip-pool",
    )?;
    for p in &args.static_ip_pool {
        parse_named_spec(p, "--static-ip-pool")?;
    }
    for p in &args.add_static_ip_pool {
        parse_named_spec(p, "--add-static-ip-pool")?;
    }
    validate_named_item_edit_flags(
        &args.dns_server,
        &args.add_dns_server,
        &args.remove_dns_server,
        args.clear_dns_servers,
        "dns-server",
    )?;
    for d in &args.dns_server {
        parse_named_spec(d, "--dns-server")?;
    }
    for d in &args.add_dns_server {
        parse_named_spec(d, "--add-dns-server")?;
    }
    validate_yes_no("--enable-wins", args.enable_wins.as_deref())?;
    for w in &args.wins_server {
        parse_named_spec(w, "--wins-server")?;
    }
    validate_opt_bool("--ipv6", args.ipv6.as_deref())?;
    if let Some(ref a) = args.udp_attempts {
        parse_i64_range("--udp-attempts", a, 1, 100)?;
    }
    if let Some(ref i) = args.udp_interval {
        parse_i64_range("--udp-interval", i, 1, 300)?;
    }
    Ok(())
}

fn mutate_infra_update(
    obj: &mut Map<String, Value>,
    args: &InfraUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref host) = args.portal_default_domain {
        obj.insert(
            "portal_hostname".into(),
            json!({ "default_domain": { "hostname": host } }),
        );
    } else if let Some(ref custom) = args.portal_custom_domain {
        let map = parse_kv_object(custom, "--portal-custom-domain")?;
        obj.insert("portal_hostname".into(), json!({ "custom_domain": map }));
    }
    apply_named_item_edits(
        obj,
        "ip_pools",
        &args.ip_pool,
        &args.add_ip_pool,
        &args.remove_ip_pool,
        args.clear_ip_pools,
        "ip-pool",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "static_ip_pools",
        &args.static_ip_pool,
        &args.add_static_ip_pool,
        &args.remove_static_ip_pool,
        args.clear_static_ip_pools,
        "static-ip-pool",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "dns_servers",
        &args.dns_server,
        &args.add_dns_server,
        &args.remove_dns_server,
        args.clear_dns_servers,
        "dns-server",
        parse_named_spec,
    )?;
    apply_infra_wins(obj, args.enable_wins.as_deref(), &args.wins_server)?;
    apply_opt_bool_field(obj, "ipv6", "--ipv6", args.ipv6.as_deref())?;
    apply_infra_udp(
        obj,
        args.udp_attempts.as_deref(),
        args.udp_interval.as_deref(),
    )?;
    Ok(())
}

fn apply_infra_wins(
    obj: &mut Map<String, Value>,
    enable_wins: Option<&str>,
    wins_servers: &[String],
) -> Result<(), CliError> {
    if enable_wins.is_none() && wins_servers.is_empty() {
        return Ok(());
    }
    if enable_wins.is_some_and(|v| v.eq_ignore_ascii_case("no")) {
        obj.insert("enable_wins".into(), json!({ "no": {} }));
        return Ok(());
    }
    let mut yes_map = Map::new();
    if !wins_servers.is_empty() {
        let mut items = Vec::with_capacity(wins_servers.len());
        for w in wins_servers {
            items.push(Value::Object(parse_named_spec(w, "--wins-server")?));
        }
        yes_map.insert("wins_servers".into(), Value::Array(items));
    }
    obj.insert("enable_wins".into(), json!({ "yes": yes_map }));
    Ok(())
}

fn apply_infra_udp(
    obj: &mut Map<String, Value>,
    attempts: Option<&str>,
    interval: Option<&str>,
) -> Result<(), CliError> {
    if attempts.is_none() && interval.is_none() {
        return Ok(());
    }
    let mut retries = obj
        .get("udp_queries")
        .and_then(|u| u.get("retries"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(a) = attempts {
        retries.insert(
            "attempts".into(),
            json!(parse_i64_range("--udp-attempts", a, 1, 100)?),
        );
    }
    if let Some(i) = interval {
        retries.insert(
            "interval".into(),
            json!(parse_i64_range("--udp-interval", i, 1, 300)?),
        );
    }
    obj.insert("udp_queries".into(), json!({ "retries": retries }));
    Ok(())
}

// --- 11. tunnel-profiles ---

fn validate_tunnel_create(args: &TunnelProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_os_list(&args.os, AGENT_OS)?;
    validate_opt_bool(
        "--no-direct-access-to-local-network",
        args.no_direct_access_to_local_network.as_deref(),
    )?;
    validate_opt_bool(
        "--retrieve-framed-ip-address",
        args.retrieve_framed_ip_address.as_deref(),
    )?;
    if let Some(ref ao) = args.authentication_override {
        parse_kv_object(ao, "--authentication-override")?;
    }
    if let Some(ref st) = args.split_tunneling {
        parse_kv_object(st, "--split-tunneling")?;
    }
    for d in &args.include_domain {
        parse_named_spec(d, "--include-domain")?;
    }
    for d in &args.exclude_domain {
        parse_named_spec(d, "--exclude-domain")?;
    }
    Ok(())
}

fn populate_tunnel_create(
    obj: &mut Map<String, Value>,
    args: &TunnelProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if !args.os.is_empty() {
        obj.insert("os".into(), json_string_array(&parse_list(&args.os)));
    }
    if !args.source_user.is_empty() {
        obj.insert(
            "source_user".into(),
            json_string_array(&parse_list(&args.source_user)),
        );
    }
    if !args.source_ip.is_empty() || !args.source_region.is_empty() {
        let mut sa = Map::new();
        if !args.source_ip.is_empty() {
            sa.insert(
                "ip_address".into(),
                json_string_array(&parse_list(&args.source_ip)),
            );
        }
        if !args.source_region.is_empty() {
            sa.insert(
                "region".into(),
                json_string_array(&parse_list(&args.source_region)),
            );
        }
        obj.insert("source_address".into(), Value::Object(sa));
    }
    apply_opt_bool_field(
        obj,
        "no_direct_access_to_local_network",
        "--no-direct-access-to-local-network",
        args.no_direct_access_to_local_network.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "retrieve_framed_ip_address",
        "--retrieve-framed-ip-address",
        args.retrieve_framed_ip_address.as_deref(),
    )?;
    if let Some(ref ao) = args.authentication_override {
        obj.insert(
            "authentication_override".into(),
            Value::Object(parse_kv_object(ao, "--authentication-override")?),
        );
    }
    let has_st = args.split_tunneling.is_some()
        || !args.access_route.is_empty()
        || !args.exclude_access_route.is_empty()
        || !args.include_application.is_empty()
        || !args.exclude_application.is_empty()
        || !args.include_domain.is_empty()
        || !args.exclude_domain.is_empty();
    if has_st {
        let mut st = match args.split_tunneling.as_deref() {
            Some(s) => parse_kv_object(s, "--split-tunneling")?,
            None => obj
                .get("split_tunneling")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if !args.access_route.is_empty() {
            st.insert(
                "access_route".into(),
                json_string_array(&parse_list(&args.access_route)),
            );
        }
        if !args.exclude_access_route.is_empty() {
            st.insert(
                "exclude_access_route".into(),
                json_string_array(&parse_list(&args.exclude_access_route)),
            );
        }
        if !args.include_application.is_empty() {
            st.insert(
                "include_applications".into(),
                json_string_array(&parse_list(&args.include_application)),
            );
        }
        if !args.exclude_application.is_empty() {
            st.insert(
                "exclude_applications".into(),
                json_string_array(&parse_list(&args.exclude_application)),
            );
        }
        if !args.include_domain.is_empty() {
            let mut items = Vec::with_capacity(args.include_domain.len());
            for d in &args.include_domain {
                items.push(Value::Object(parse_named_spec(d, "--include-domain")?));
            }
            st.insert("include_domains".into(), json!({ "list": items }));
        }
        if !args.exclude_domain.is_empty() {
            let mut items = Vec::with_capacity(args.exclude_domain.len());
            for d in &args.exclude_domain {
                items.push(Value::Object(parse_named_spec(d, "--exclude-domain")?));
            }
            st.insert("exclude_domains".into(), json!({ "list": items }));
        }
        obj.insert("split_tunneling".into(), Value::Object(st));
    }
    Ok(())
}

fn validate_tunnel_update(args: &TunnelProfileUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(&args.os, &args.add_os, &args.remove_os, args.clear_os, "os")?;
    validate_os_list(&args.os, AGENT_OS)?;
    validate_os_list(&args.add_os, AGENT_OS)?;
    validate_list_edit_flags(
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_users,
        "source-user",
    )?;
    validate_list_edit_flags(
        &args.source_ip,
        &args.add_source_ip,
        &args.remove_source_ip,
        args.clear_source_ips,
        "source-ip",
    )?;
    validate_list_edit_flags(
        &args.source_region,
        &args.add_source_region,
        &args.remove_source_region,
        args.clear_source_regions,
        "source-region",
    )?;
    validate_opt_bool(
        "--no-direct-access-to-local-network",
        args.no_direct_access_to_local_network.as_deref(),
    )?;
    validate_opt_bool(
        "--retrieve-framed-ip-address",
        args.retrieve_framed_ip_address.as_deref(),
    )?;
    validate_opt_clear(
        "authentication-override",
        args.authentication_override.is_some(),
        args.clear_authentication_override,
    )?;
    if let Some(ref ao) = args.authentication_override {
        parse_kv_object(ao, "--authentication-override")?;
    }
    validate_opt_clear(
        "split-tunneling",
        args.split_tunneling.is_some(),
        args.clear_split_tunneling,
    )?;
    if let Some(ref st) = args.split_tunneling {
        parse_kv_object(st, "--split-tunneling")?;
    }
    validate_list_edit_flags(
        &args.access_route,
        &args.add_access_route,
        &args.remove_access_route,
        args.clear_access_routes,
        "access-route",
    )?;
    validate_list_edit_flags(
        &args.exclude_access_route,
        &args.add_exclude_access_route,
        &args.remove_exclude_access_route,
        args.clear_exclude_access_routes,
        "exclude-access-route",
    )?;
    validate_list_edit_flags(
        &args.include_application,
        &args.add_include_application,
        &args.remove_include_application,
        args.clear_include_applications,
        "include-application",
    )?;
    validate_list_edit_flags(
        &args.exclude_application,
        &args.add_exclude_application,
        &args.remove_exclude_application,
        args.clear_exclude_applications,
        "exclude-application",
    )?;
    validate_named_item_edit_flags(
        &args.include_domain,
        &args.add_include_domain,
        &args.remove_include_domain,
        args.clear_include_domains,
        "include-domain",
    )?;
    for d in &args.include_domain {
        parse_named_spec(d, "--include-domain")?;
    }
    for d in &args.add_include_domain {
        parse_named_spec(d, "--add-include-domain")?;
    }
    validate_named_item_edit_flags(
        &args.exclude_domain,
        &args.add_exclude_domain,
        &args.remove_exclude_domain,
        args.clear_exclude_domains,
        "exclude-domain",
    )?;
    for d in &args.exclude_domain {
        parse_named_spec(d, "--exclude-domain")?;
    }
    for d in &args.add_exclude_domain {
        parse_named_spec(d, "--add-exclude-domain")?;
    }
    Ok(())
}

fn mutate_tunnel_update(
    obj: &mut Map<String, Value>,
    args: &TunnelProfileUpdateArgs,
) -> Result<(), CliError> {
    apply_json_list_edits(
        obj,
        "os",
        &args.os,
        &args.add_os,
        &args.remove_os,
        args.clear_os,
        "os",
    )?;
    apply_json_list_edits(
        obj,
        "source_user",
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_users,
        "source-user",
    )?;
    if !args.source_ip.is_empty()
        || !args.add_source_ip.is_empty()
        || !args.remove_source_ip.is_empty()
        || args.clear_source_ips
        || !args.source_region.is_empty()
        || !args.add_source_region.is_empty()
        || !args.remove_source_region.is_empty()
        || args.clear_source_regions
    {
        let mut sa = obj
            .get("source_address")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_json_list_edits(
            &mut sa,
            "ip_address",
            &args.source_ip,
            &args.add_source_ip,
            &args.remove_source_ip,
            args.clear_source_ips,
            "source-ip",
        )?;
        apply_json_list_edits(
            &mut sa,
            "region",
            &args.source_region,
            &args.add_source_region,
            &args.remove_source_region,
            args.clear_source_regions,
            "source-region",
        )?;
        if sa.is_empty() {
            obj.remove("source_address");
        } else {
            obj.insert("source_address".into(), Value::Object(sa));
        }
    }
    apply_opt_bool_field(
        obj,
        "no_direct_access_to_local_network",
        "--no-direct-access-to-local-network",
        args.no_direct_access_to_local_network.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "retrieve_framed_ip_address",
        "--retrieve-framed-ip-address",
        args.retrieve_framed_ip_address.as_deref(),
    )?;
    if args.clear_authentication_override {
        obj.remove("authentication_override");
    } else if let Some(ref ao) = args.authentication_override {
        obj.insert(
            "authentication_override".into(),
            Value::Object(parse_kv_object(ao, "--authentication-override")?),
        );
    }
    if args.clear_split_tunneling {
        obj.remove("split_tunneling");
        return Ok(());
    }
    let has_st = args.split_tunneling.is_some()
        || !args.access_route.is_empty()
        || !args.add_access_route.is_empty()
        || !args.remove_access_route.is_empty()
        || args.clear_access_routes
        || !args.exclude_access_route.is_empty()
        || !args.add_exclude_access_route.is_empty()
        || !args.remove_exclude_access_route.is_empty()
        || args.clear_exclude_access_routes
        || !args.include_application.is_empty()
        || !args.add_include_application.is_empty()
        || !args.remove_include_application.is_empty()
        || args.clear_include_applications
        || !args.exclude_application.is_empty()
        || !args.add_exclude_application.is_empty()
        || !args.remove_exclude_application.is_empty()
        || args.clear_exclude_applications
        || !args.include_domain.is_empty()
        || !args.add_include_domain.is_empty()
        || !args.remove_include_domain.is_empty()
        || args.clear_include_domains
        || !args.exclude_domain.is_empty()
        || !args.add_exclude_domain.is_empty()
        || !args.remove_exclude_domain.is_empty()
        || args.clear_exclude_domains;
    if has_st {
        let mut st = match args.split_tunneling.as_deref() {
            Some(s) => parse_kv_object(s, "--split-tunneling")?,
            None => obj
                .get("split_tunneling")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        apply_json_list_edits(
            &mut st,
            "access_route",
            &args.access_route,
            &args.add_access_route,
            &args.remove_access_route,
            args.clear_access_routes,
            "access-route",
        )?;
        apply_json_list_edits(
            &mut st,
            "exclude_access_route",
            &args.exclude_access_route,
            &args.add_exclude_access_route,
            &args.remove_exclude_access_route,
            args.clear_exclude_access_routes,
            "exclude-access-route",
        )?;
        apply_json_list_edits(
            &mut st,
            "include_applications",
            &args.include_application,
            &args.add_include_application,
            &args.remove_include_application,
            args.clear_include_applications,
            "include-application",
        )?;
        apply_json_list_edits(
            &mut st,
            "exclude_applications",
            &args.exclude_application,
            &args.add_exclude_application,
            &args.remove_exclude_application,
            args.clear_exclude_applications,
            "exclude-application",
        )?;
        apply_domain_list_edits(
            &mut st,
            "include_domains",
            &args.include_domain,
            &args.add_include_domain,
            &args.remove_include_domain,
            args.clear_include_domains,
            "include-domain",
        )?;
        apply_domain_list_edits(
            &mut st,
            "exclude_domains",
            &args.exclude_domain,
            &args.add_exclude_domain,
            &args.remove_exclude_domain,
            args.clear_exclude_domains,
            "exclude-domain",
        )?;
        obj.insert("split_tunneling".into(), Value::Object(st));
    }
    Ok(())
}

fn apply_domain_list_edits(
    st: &mut Map<String, Value>,
    field: &str,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_name: &str,
) -> Result<(), CliError> {
    if clear {
        st.remove(field);
        return Ok(());
    }
    if replace.is_empty() && add.is_empty() && remove.is_empty() {
        return Ok(());
    }
    let mut wrapper = st
        .get(field)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    apply_named_item_edits(
        &mut wrapper,
        "list",
        replace,
        add,
        remove,
        false,
        flag_name,
        parse_named_spec,
    )?;
    st.insert(field.into(), Value::Object(wrapper));
    Ok(())
}
