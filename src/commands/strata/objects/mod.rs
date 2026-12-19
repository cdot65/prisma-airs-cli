//! Planning and execution for `airs strata objects` (all 19 Strata Cloud Manager object
//! services, `docs/STRATA_CLI_DESIGN.md` §6).

mod app_objs;
mod network_objs;
mod profile_objs;

use crate::cli::{
    AddressCreateArgs, AddressGroupCreateArgs, AddressGroupUpdateArgs, AddressGroupsCommand,
    AddressUpdateArgs, AddressesCommand, ApplicationCreateArgs, ApplicationFilterCreateArgs,
    ApplicationFilterUpdateArgs, ApplicationFiltersCommand, ApplicationGroupCreateArgs,
    ApplicationGroupUpdateArgs, ApplicationGroupsCommand, ApplicationUpdateArgs,
    ApplicationsCommand, AutoTagActionCreateArgs, AutoTagActionUpdateArgs, AutoTagActionsCommand,
    DynamicUserGroupCreateArgs, DynamicUserGroupUpdateArgs, DynamicUserGroupsCommand,
    EdlCreateArgs, EdlUpdateArgs, ExternalDynamicListsCommand, HipObjectCreateArgs,
    HipObjectUpdateArgs, HipObjectsCommand, HipProfileCreateArgs, HipProfileUpdateArgs,
    HipProfilesCommand, HttpProfileCreateArgs, HttpProfileUpdateArgs, HttpProfilesCommand,
    LogForwardingCreateArgs, LogForwardingProfilesCommand, LogForwardingUpdateArgs, ObjectsCommand,
    QuarantinedCreateArgs, QuarantinedDeleteArgs, QuarantinedDevicesCommand, QuarantinedListArgs,
    RegionCreateArgs, RegionUpdateArgs, RegionsCommand, ScheduleCreateArgs, ScheduleUpdateArgs,
    SchedulesCommand, ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs,
    ScopedLoadArgs, ServiceCreateArgs, ServiceGroupCreateArgs, ServiceGroupUpdateArgs,
    ServiceGroupsCommand, ServiceUpdateArgs, ServicesCommand, StrataBackupArgs,
    SyslogProfileCreateArgs, SyslogProfileUpdateArgs, SyslogProfilesCommand, TagCreateArgs,
    TagUpdateArgs, TagsCommand,
};
use crate::commands::Invocation;
use crate::commands::strata::helpers::{
    ScopedGenericOp, apply_named_item_edits, apply_opt_bool_field, apply_opt_description_update,
    dispatch_scoped_generic as dispatch_generic, impl_scoped_client, parse_f64_range,
    parse_i64_range, plan_scoped_backup, plan_scoped_delete, plan_scoped_get, plan_scoped_list,
    plan_scoped_load, validate_list_edit_flags, validate_named_item_edit_flags, validate_opt_bool,
    validate_overrides,
};
use crate::commands::strata::{StrataPlan, validate_ref};
use crate::error::CliError;
use crate::output::Format;
use crate::strata::bulk::BulkFormat;
use crate::strata::connect;
use crate::strata::container::{ContainerScope, validate_explicit_container};
use crate::strata::crud::{run_create, run_update};
use crate::strata::input::resolve_secret;
use crate::strata::render::Column;
use scm::strata::objects::{
    AddressClient, AddressGroupClient, ApplicationClient, ApplicationFiltersClient,
    ApplicationGroupClient, AutoTagActionsClient, DynamicUserGroupClient,
    ExternalDynamicListsClient, HipObjectClient, HipProfileClient, HttpServerProfileClient,
    LogForwardingProfileClient, RegionClient, ScheduleClient, ServiceClient, ServiceGroupClient,
    SyslogServerProfileClient, TagClient, models,
};
use scm::strata::{Container, StrataClient};

// ---------------------------------------------------------------------------
// ScopedCrudClient implementations for all 18 container-scoped object clients
// ---------------------------------------------------------------------------

const COLS_ADDRESS: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "IP/NETMASK",
        field: "ip_netmask",
    },
    Column {
        header: "FQDN",
        field: "fqdn",
    },
    Column {
        header: "TAG",
        field: "tag",
    },
];
const COLS_ADDRESS_GROUP: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "STATIC",
        field: "static",
    },
    Column {
        header: "TAG",
        field: "tag",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];
const COLS_APPLICATION: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "CATEGORY",
        field: "category",
    },
    Column {
        header: "TECHNOLOGY",
        field: "technology",
    },
    Column {
        header: "RISK",
        field: "risk",
    },
];
const COLS_APP_FILTER: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "CATEGORY",
        field: "category",
    },
    Column {
        header: "RISK",
        field: "risk",
    },
    Column {
        header: "TAG",
        field: "tag",
    },
];
const COLS_MEMBERS: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "MEMBERS",
        field: "members",
    },
    Column {
        header: "FOLDER",
        field: "folder",
    },
];
const COLS_AUTO_TAG: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "LOG TYPE",
        field: "log_type",
    },
    Column {
        header: "FILTER",
        field: "filter",
    },
    Column {
        header: "QUARANTINE",
        field: "quarantine",
    },
];
const COLS_DUG: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "FILTER",
        field: "filter",
    },
    Column {
        header: "TAG",
        field: "tag",
    },
];
const COLS_NAME_ID_FOLDER: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "FOLDER",
        field: "folder",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];
const COLS_HIP_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "MATCH",
        field: "match",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];
const COLS_SERVERS: &[Column] = &[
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
const COLS_LOG_FORWARDING: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "MATCH LIST",
        field: "match_list",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];
const COLS_REGION: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "ADDRESSES",
        field: "address",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];
const COLS_SCHEDULE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "FOLDER",
        field: "folder",
    },
    Column {
        header: "SNIPPET",
        field: "snippet",
    },
];
const COLS_SERVICE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "TAG",
        field: "tag",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];
const COLS_TAG: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "COLOR",
        field: "color",
    },
    Column {
        header: "COMMENTS",
        field: "comments",
    },
];

impl_scoped_client!(
    AddressClient,
    create: models::address::AddressCreateModel,
    update: models::address::AddressUpdateModel,
    response: models::address::AddressResponseModel,
    singular: "address",
    plural: "addresses",
    title: "Addresses",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_ADDRESS
);
impl_scoped_client!(
    AddressGroupClient,
    create: models::address_group::AddressGroupCreateModel,
    update: models::address_group::AddressGroupUpdateModel,
    response: models::address_group::AddressGroupResponseModel,
    singular: "address-group",
    plural: "address-groups",
    title: "Address Groups",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_ADDRESS_GROUP
);
impl_scoped_client!(
    ApplicationClient,
    create: models::application::ApplicationCreateModel,
    update: models::application::ApplicationUpdateModel,
    response: models::application::ApplicationResponseModel,
    singular: "application",
    plural: "applications",
    title: "Applications",
    scope: ContainerScope::FolderSnippet,
    columns: COLS_APPLICATION
);
impl_scoped_client!(
    ApplicationFiltersClient,
    create: models::application_filters::ApplicationFiltersCreateModel,
    update: models::application_filters::ApplicationFiltersUpdateModel,
    response: models::application_filters::ApplicationFiltersResponseModel,
    singular: "application-filter",
    plural: "application-filters",
    title: "Application Filters",
    scope: ContainerScope::FolderSnippet,
    columns: COLS_APP_FILTER
);
impl_scoped_client!(
    ApplicationGroupClient,
    create: models::application_group::ApplicationGroupCreateModel,
    update: models::application_group::ApplicationGroupUpdateModel,
    response: models::application_group::ApplicationGroupResponseModel,
    singular: "application-group",
    plural: "application-groups",
    title: "Application Groups",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_MEMBERS
);
impl_scoped_client!(
    AutoTagActionsClient,
    create: models::auto_tag_actions::AutoTagActionCreateModel,
    update: models::auto_tag_actions::AutoTagActionUpdateModel,
    response: models::auto_tag_actions::AutoTagActionResponseModel,
    singular: "auto-tag-action",
    plural: "auto-tag-actions",
    title: "Auto-Tag Actions",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_AUTO_TAG
);
impl_scoped_client!(
    DynamicUserGroupClient,
    create: models::dynamic_user_group::DynamicUserGroupCreateModel,
    update: models::dynamic_user_group::DynamicUserGroupUpdateModel,
    response: models::dynamic_user_group::DynamicUserGroupResponseModel,
    singular: "dynamic-user-group",
    plural: "dynamic-user-groups",
    title: "Dynamic User Groups",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_DUG
);
impl_scoped_client!(
    ExternalDynamicListsClient,
    create: models::external_dynamic_lists::ExternalDynamicListsCreateModel,
    update: models::external_dynamic_lists::ExternalDynamicListsUpdateModel,
    response: models::external_dynamic_lists::ExternalDynamicListsResponseModel,
    singular: "external-dynamic-list",
    plural: "external-dynamic-lists",
    title: "External Dynamic Lists",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_NAME_ID_FOLDER
);
impl_scoped_client!(
    HipObjectClient,
    create: models::hip_object::HIPObjectCreateModel,
    update: models::hip_object::HIPObjectUpdateModel,
    response: models::hip_object::HIPObjectResponseModel,
    singular: "hip-object",
    plural: "hip-objects",
    title: "HIP Objects",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_NAME_ID_FOLDER
);
impl_scoped_client!(
    HipProfileClient,
    create: models::hip_profile::HIPProfileCreateModel,
    update: models::hip_profile::HIPProfileUpdateModel,
    response: models::hip_profile::HIPProfileResponseModel,
    singular: "hip-profile",
    plural: "hip-profiles",
    title: "HIP Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_HIP_PROFILE
);
impl_scoped_client!(
    HttpServerProfileClient,
    create: models::http_server_profiles::HTTPServerProfileCreateModel,
    update: models::http_server_profiles::HTTPServerProfileUpdateModel,
    response: models::http_server_profiles::HTTPServerProfileResponseModel,
    singular: "http-profile",
    plural: "http-profiles",
    title: "HTTP Server Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SERVERS
);
impl_scoped_client!(
    LogForwardingProfileClient,
    create: models::log_forwarding_profile::LogForwardingProfileCreateModel,
    update: models::log_forwarding_profile::LogForwardingProfileUpdateModel,
    response: models::log_forwarding_profile::LogForwardingProfileResponseModel,
    singular: "log-forwarding-profile",
    plural: "log-forwarding-profiles",
    title: "Log Forwarding Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_LOG_FORWARDING
);
impl_scoped_client!(
    RegionClient,
    create: models::regions::RegionCreateModel,
    update: models::regions::RegionUpdateModel,
    response: models::regions::RegionResponseModel,
    singular: "region",
    plural: "regions",
    title: "Regions",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_REGION
);
impl_scoped_client!(
    ScheduleClient,
    create: models::schedules::ScheduleCreateModel,
    update: models::schedules::ScheduleUpdateModel,
    response: models::schedules::ScheduleResponseModel,
    singular: "schedule",
    plural: "schedules",
    title: "Schedules",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SCHEDULE
);
impl_scoped_client!(
    ServiceClient,
    create: models::service::ServiceCreateModel,
    update: models::service::ServiceUpdateModel,
    response: models::service::ServiceResponseModel,
    singular: "service",
    plural: "services",
    title: "Services",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SERVICE
);
impl_scoped_client!(
    ServiceGroupClient,
    create: models::service_group::ServiceGroupCreateModel,
    update: models::service_group::ServiceGroupUpdateModel,
    response: models::service_group::ServiceGroupResponseModel,
    singular: "service-group",
    plural: "service-groups",
    title: "Service Groups",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_MEMBERS
);
impl_scoped_client!(
    SyslogServerProfileClient,
    create: models::syslog_server_profiles::SyslogServerProfileCreateModel,
    update: models::syslog_server_profiles::SyslogServerProfileUpdateModel,
    response: models::syslog_server_profiles::SyslogServerProfileResponseModel,
    singular: "syslog-profile",
    plural: "syslog-profiles",
    title: "Syslog Server Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SERVERS
);
impl_scoped_client!(
    TagClient,
    create: models::tag::TagCreateModel,
    update: models::tag::TagUpdateModel,
    response: models::tag::TagResponseModel,
    singular: "tag",
    plural: "tags",
    title: "Tags",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_TAG
);

// ---------------------------------------------------------------------------
// Validated execution plans
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum ScopedKind {
    Addresses,
    AddressGroups,
    Applications,
    ApplicationFilters,
    ApplicationGroups,
    AutoTagActions,
    DynamicUserGroups,
    ExternalDynamicLists,
    HipObjects,
    HipProfiles,
    HttpProfiles,
    LogForwardingProfiles,
    Regions,
    Schedules,
    Services,
    ServiceGroups,
    SyslogProfiles,
    Tags,
}

impl ScopedKind {
    fn scope(self) -> ContainerScope {
        match self {
            Self::Applications | Self::ApplicationFilters => ContainerScope::FolderSnippet,
            _ => ContainerScope::FolderSnippetDevice,
        }
    }
}

pub enum ObjectsPlan {
    Generic {
        kind: ScopedKind,
        op: ScopedGenericOp,
    },
    AddressCreate {
        container: Option<Container>,
        args: AddressCreateArgs,
        format: Format,
    },
    AddressUpdate {
        reference: String,
        container: Option<Container>,
        args: AddressUpdateArgs,
        format: Format,
    },
    AddressGroupCreate {
        container: Option<Container>,
        args: AddressGroupCreateArgs,
        format: Format,
    },
    AddressGroupUpdate {
        reference: String,
        container: Option<Container>,
        args: AddressGroupUpdateArgs,
        format: Format,
    },
    ServiceCreate {
        container: Option<Container>,
        args: ServiceCreateArgs,
        format: Format,
    },
    ServiceUpdate {
        reference: String,
        container: Option<Container>,
        args: ServiceUpdateArgs,
        format: Format,
    },
    ServiceGroupCreate {
        container: Option<Container>,
        args: ServiceGroupCreateArgs,
        format: Format,
    },
    ServiceGroupUpdate {
        reference: String,
        container: Option<Container>,
        args: ServiceGroupUpdateArgs,
        format: Format,
    },
    RegionCreate {
        container: Option<Container>,
        args: RegionCreateArgs,
        format: Format,
    },
    RegionUpdate {
        reference: String,
        container: Option<Container>,
        args: RegionUpdateArgs,
        format: Format,
    },
    TagCreate {
        container: Option<Container>,
        args: TagCreateArgs,
        format: Format,
    },
    TagUpdate {
        reference: String,
        container: Option<Container>,
        args: TagUpdateArgs,
        format: Format,
    },
    ScheduleCreate {
        container: Option<Container>,
        args: ScheduleCreateArgs,
        format: Format,
    },
    ScheduleUpdate {
        reference: String,
        container: Option<Container>,
        args: ScheduleUpdateArgs,
        format: Format,
    },
    ApplicationCreate {
        container: Option<Container>,
        args: ApplicationCreateArgs,
        format: Format,
    },
    ApplicationUpdate {
        reference: String,
        container: Option<Container>,
        args: ApplicationUpdateArgs,
        format: Format,
    },
    AppFilterCreate {
        container: Option<Container>,
        args: ApplicationFilterCreateArgs,
        format: Format,
    },
    AppFilterUpdate {
        reference: String,
        container: Option<Container>,
        args: ApplicationFilterUpdateArgs,
        format: Format,
    },
    AppGroupCreate {
        container: Option<Container>,
        args: ApplicationGroupCreateArgs,
        format: Format,
    },
    AppGroupUpdate {
        reference: String,
        container: Option<Container>,
        args: ApplicationGroupUpdateArgs,
        format: Format,
    },
    DugCreate {
        container: Option<Container>,
        args: DynamicUserGroupCreateArgs,
        format: Format,
    },
    DugUpdate {
        reference: String,
        container: Option<Container>,
        args: DynamicUserGroupUpdateArgs,
        format: Format,
    },
    EdlCreate {
        container: Option<Container>,
        args: EdlCreateArgs,
        format: Format,
    },
    EdlUpdate {
        reference: String,
        container: Option<Container>,
        args: EdlUpdateArgs,
        format: Format,
    },
    HipObjectCreate {
        container: Option<Container>,
        args: HipObjectCreateArgs,
        format: Format,
    },
    HipObjectUpdate {
        reference: String,
        container: Option<Container>,
        args: HipObjectUpdateArgs,
        format: Format,
    },
    HipProfileCreate {
        container: Option<Container>,
        args: HipProfileCreateArgs,
        format: Format,
    },
    HipProfileUpdate {
        reference: String,
        container: Option<Container>,
        args: HipProfileUpdateArgs,
        format: Format,
    },
    HttpProfileCreate {
        container: Option<Container>,
        args: HttpProfileCreateArgs,
        format: Format,
    },
    HttpProfileUpdate {
        reference: String,
        container: Option<Container>,
        args: HttpProfileUpdateArgs,
        format: Format,
    },
    SyslogProfileCreate {
        container: Option<Container>,
        args: SyslogProfileCreateArgs,
        format: Format,
    },
    SyslogProfileUpdate {
        reference: String,
        container: Option<Container>,
        args: SyslogProfileUpdateArgs,
        format: Format,
    },
    LogForwardingCreate {
        container: Option<Container>,
        args: LogForwardingCreateArgs,
        format: Format,
    },
    LogForwardingUpdate {
        reference: String,
        container: Option<Container>,
        args: LogForwardingUpdateArgs,
        format: Format,
    },
    AutoTagCreate {
        container: Option<Container>,
        args: AutoTagActionCreateArgs,
        format: Format,
    },
    AutoTagUpdate {
        reference: String,
        container: Option<Container>,
        args: AutoTagActionUpdateArgs,
        format: Format,
    },
    QuarantinedList {
        args: QuarantinedListArgs,
        explicit_output: Option<Format>,
    },
    QuarantinedCreate {
        args: QuarantinedCreateArgs,
        format: Format,
    },
    QuarantinedDelete {
        args: QuarantinedDeleteArgs,
        format: Format,
    },
    QuarantinedBackup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
}

// ---------------------------------------------------------------------------
// Local validation (planning) before reading tenant
// ---------------------------------------------------------------------------

pub fn plan(
    command: &ObjectsCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let format = explicit_output.unwrap_or(Format::Pretty);
    let planned = match command {
        ObjectsCommand::Addresses(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "objects", "addresses"])),
            Some(AddressesCommand::List(a)) => {
                plan_list(ScopedKind::Addresses, a, explicit_output)?
            }
            Some(AddressesCommand::Get(a)) => plan_get(ScopedKind::Addresses, a, explicit_output)?,
            Some(AddressesCommand::Delete(a)) => plan_delete(ScopedKind::Addresses, a, format)?,
            Some(AddressesCommand::Backup(a)) => plan_backup(ScopedKind::Addresses, a)?,
            Some(AddressesCommand::Load(a)) => plan_load(ScopedKind::Addresses, a, format)?,
            Some(AddressesCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_address_create(a)?;
                ObjectsPlan::AddressCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(AddressesCommand::Update(a)) => {
                let reference = validate_ref("address", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_address_update(a)?;
                ObjectsPlan::AddressUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::AddressGroups(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "address-groups",
                ]));
            }
            Some(AddressGroupsCommand::List(a)) => {
                plan_list(ScopedKind::AddressGroups, a, explicit_output)?
            }
            Some(AddressGroupsCommand::Get(a)) => {
                plan_get(ScopedKind::AddressGroups, a, explicit_output)?
            }
            Some(AddressGroupsCommand::Delete(a)) => {
                plan_delete(ScopedKind::AddressGroups, a, format)?
            }
            Some(AddressGroupsCommand::Backup(a)) => plan_backup(ScopedKind::AddressGroups, a)?,
            Some(AddressGroupsCommand::Load(a)) => plan_load(ScopedKind::AddressGroups, a, format)?,
            Some(AddressGroupsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_address_group_create(a)?;
                ObjectsPlan::AddressGroupCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(AddressGroupsCommand::Update(a)) => {
                let reference = validate_ref("address-group", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_address_group_update(a)?;
                ObjectsPlan::AddressGroupUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::Applications(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "applications",
                ]));
            }
            Some(ApplicationsCommand::List(a)) => {
                plan_list(ScopedKind::Applications, a, explicit_output)?
            }
            Some(ApplicationsCommand::Get(a)) => {
                plan_get(ScopedKind::Applications, a, explicit_output)?
            }
            Some(ApplicationsCommand::Delete(a)) => {
                plan_delete(ScopedKind::Applications, a, format)?
            }
            Some(ApplicationsCommand::Backup(a)) => plan_backup(ScopedKind::Applications, a)?,
            Some(ApplicationsCommand::Load(a)) => plan_load(ScopedKind::Applications, a, format)?,
            Some(ApplicationsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippet)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_application_create(a)?;
                ObjectsPlan::ApplicationCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(ApplicationsCommand::Update(a)) => {
                let reference = validate_ref("application", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippet)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_application_update(a)?;
                ObjectsPlan::ApplicationUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::ApplicationFilters(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "application-filters",
                ]));
            }
            Some(ApplicationFiltersCommand::List(a)) => {
                plan_list(ScopedKind::ApplicationFilters, a, explicit_output)?
            }
            Some(ApplicationFiltersCommand::Get(a)) => {
                plan_get(ScopedKind::ApplicationFilters, a, explicit_output)?
            }
            Some(ApplicationFiltersCommand::Delete(a)) => {
                plan_delete(ScopedKind::ApplicationFilters, a, format)?
            }
            Some(ApplicationFiltersCommand::Backup(a)) => {
                plan_backup(ScopedKind::ApplicationFilters, a)?
            }
            Some(ApplicationFiltersCommand::Load(a)) => {
                plan_load(ScopedKind::ApplicationFilters, a, format)?
            }
            Some(ApplicationFiltersCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippet)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_app_filter_create(a)?;
                ObjectsPlan::AppFilterCreate {
                    container,
                    args: (**a).clone(),
                    format,
                }
            }
            Some(ApplicationFiltersCommand::Update(a)) => {
                let reference = validate_ref("application-filter", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippet)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_app_filter_update(a)?;
                ObjectsPlan::AppFilterUpdate {
                    reference,
                    container,
                    args: (**a).clone(),
                    format,
                }
            }
        },
        ObjectsCommand::ApplicationGroups(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "application-groups",
                ]));
            }
            Some(ApplicationGroupsCommand::List(a)) => {
                plan_list(ScopedKind::ApplicationGroups, a, explicit_output)?
            }
            Some(ApplicationGroupsCommand::Get(a)) => {
                plan_get(ScopedKind::ApplicationGroups, a, explicit_output)?
            }
            Some(ApplicationGroupsCommand::Delete(a)) => {
                plan_delete(ScopedKind::ApplicationGroups, a, format)?
            }
            Some(ApplicationGroupsCommand::Backup(a)) => {
                plan_backup(ScopedKind::ApplicationGroups, a)?
            }
            Some(ApplicationGroupsCommand::Load(a)) => {
                plan_load(ScopedKind::ApplicationGroups, a, format)?
            }
            Some(ApplicationGroupsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_app_group_create(a)?;
                ObjectsPlan::AppGroupCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(ApplicationGroupsCommand::Update(a)) => {
                let reference = validate_ref("application-group", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_app_group_update(a)?;
                ObjectsPlan::AppGroupUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::AutoTagActions(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "auto-tag-actions",
                ]));
            }
            Some(AutoTagActionsCommand::List(a)) => {
                plan_list(ScopedKind::AutoTagActions, a, explicit_output)?
            }
            Some(AutoTagActionsCommand::Get(a)) => {
                plan_get(ScopedKind::AutoTagActions, a, explicit_output)?
            }
            Some(AutoTagActionsCommand::Delete(a)) => {
                plan_delete(ScopedKind::AutoTagActions, a, format)?
            }
            Some(AutoTagActionsCommand::Backup(a)) => plan_backup(ScopedKind::AutoTagActions, a)?,
            Some(AutoTagActionsCommand::Load(a)) => {
                plan_load(ScopedKind::AutoTagActions, a, format)?
            }
            Some(AutoTagActionsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_auto_tag_create(a)?;
                ObjectsPlan::AutoTagCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(AutoTagActionsCommand::Update(a)) => {
                let reference = validate_ref("auto-tag-action", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_auto_tag_update(a)?;
                ObjectsPlan::AutoTagUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::DynamicUserGroups(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "dynamic-user-groups",
                ]));
            }
            Some(DynamicUserGroupsCommand::List(a)) => {
                plan_list(ScopedKind::DynamicUserGroups, a, explicit_output)?
            }
            Some(DynamicUserGroupsCommand::Get(a)) => {
                plan_get(ScopedKind::DynamicUserGroups, a, explicit_output)?
            }
            Some(DynamicUserGroupsCommand::Delete(a)) => {
                plan_delete(ScopedKind::DynamicUserGroups, a, format)?
            }
            Some(DynamicUserGroupsCommand::Backup(a)) => {
                plan_backup(ScopedKind::DynamicUserGroups, a)?
            }
            Some(DynamicUserGroupsCommand::Load(a)) => {
                plan_load(ScopedKind::DynamicUserGroups, a, format)?
            }
            Some(DynamicUserGroupsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_dug_create(a)?;
                ObjectsPlan::DugCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(DynamicUserGroupsCommand::Update(a)) => {
                let reference = validate_ref("dynamic-user-group", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_dug_update(a)?;
                ObjectsPlan::DugUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::ExternalDynamicLists(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "external-dynamic-lists",
                ]));
            }
            Some(ExternalDynamicListsCommand::List(a)) => {
                plan_list(ScopedKind::ExternalDynamicLists, a, explicit_output)?
            }
            Some(ExternalDynamicListsCommand::Get(a)) => {
                plan_get(ScopedKind::ExternalDynamicLists, a, explicit_output)?
            }
            Some(ExternalDynamicListsCommand::Delete(a)) => {
                plan_delete(ScopedKind::ExternalDynamicLists, a, format)?
            }
            Some(ExternalDynamicListsCommand::Backup(a)) => {
                plan_backup(ScopedKind::ExternalDynamicLists, a)?
            }
            Some(ExternalDynamicListsCommand::Load(a)) => {
                plan_load(ScopedKind::ExternalDynamicLists, a, format)?
            }
            Some(ExternalDynamicListsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_edl_create(a)?;
                ObjectsPlan::EdlCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(ExternalDynamicListsCommand::Update(a)) => {
                let reference = validate_ref("external-dynamic-list", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                app_objs::validate_edl_update(a)?;
                ObjectsPlan::EdlUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::HipObjects(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&["strata", "objects", "hip-objects"]));
            }
            Some(HipObjectsCommand::List(a)) => {
                plan_list(ScopedKind::HipObjects, a, explicit_output)?
            }
            Some(HipObjectsCommand::Get(a)) => {
                plan_get(ScopedKind::HipObjects, a, explicit_output)?
            }
            Some(HipObjectsCommand::Delete(a)) => plan_delete(ScopedKind::HipObjects, a, format)?,
            Some(HipObjectsCommand::Backup(a)) => plan_backup(ScopedKind::HipObjects, a)?,
            Some(HipObjectsCommand::Load(a)) => plan_load(ScopedKind::HipObjects, a, format)?,
            Some(HipObjectsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_hip_object_create(a)?;
                ObjectsPlan::HipObjectCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(HipObjectsCommand::Update(a)) => {
                let reference = validate_ref("hip-object", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_hip_object_update(a)?;
                ObjectsPlan::HipObjectUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::HipProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "hip-profiles",
                ]));
            }
            Some(HipProfilesCommand::List(a)) => {
                plan_list(ScopedKind::HipProfiles, a, explicit_output)?
            }
            Some(HipProfilesCommand::Get(a)) => {
                plan_get(ScopedKind::HipProfiles, a, explicit_output)?
            }
            Some(HipProfilesCommand::Delete(a)) => plan_delete(ScopedKind::HipProfiles, a, format)?,
            Some(HipProfilesCommand::Backup(a)) => plan_backup(ScopedKind::HipProfiles, a)?,
            Some(HipProfilesCommand::Load(a)) => plan_load(ScopedKind::HipProfiles, a, format)?,
            Some(HipProfilesCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_hip_profile_create(a)?;
                ObjectsPlan::HipProfileCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(HipProfilesCommand::Update(a)) => {
                let reference = validate_ref("hip-profile", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_hip_profile_update(a)?;
                ObjectsPlan::HipProfileUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::HttpProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "http-profiles",
                ]));
            }
            Some(HttpProfilesCommand::List(a)) => {
                plan_list(ScopedKind::HttpProfiles, a, explicit_output)?
            }
            Some(HttpProfilesCommand::Get(a)) => {
                plan_get(ScopedKind::HttpProfiles, a, explicit_output)?
            }
            Some(HttpProfilesCommand::Delete(a)) => {
                plan_delete(ScopedKind::HttpProfiles, a, format)?
            }
            Some(HttpProfilesCommand::Backup(a)) => plan_backup(ScopedKind::HttpProfiles, a)?,
            Some(HttpProfilesCommand::Load(a)) => plan_load(ScopedKind::HttpProfiles, a, format)?,
            Some(HttpProfilesCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_http_profile_create(a)?;
                ObjectsPlan::HttpProfileCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(HttpProfilesCommand::Update(a)) => {
                let reference = validate_ref("http-profile", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_http_profile_update(a)?;
                ObjectsPlan::HttpProfileUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::LogForwardingProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "log-forwarding-profiles",
                ]));
            }
            Some(LogForwardingProfilesCommand::List(a)) => {
                plan_list(ScopedKind::LogForwardingProfiles, a, explicit_output)?
            }
            Some(LogForwardingProfilesCommand::Get(a)) => {
                plan_get(ScopedKind::LogForwardingProfiles, a, explicit_output)?
            }
            Some(LogForwardingProfilesCommand::Delete(a)) => {
                plan_delete(ScopedKind::LogForwardingProfiles, a, format)?
            }
            Some(LogForwardingProfilesCommand::Backup(a)) => {
                plan_backup(ScopedKind::LogForwardingProfiles, a)?
            }
            Some(LogForwardingProfilesCommand::Load(a)) => {
                plan_load(ScopedKind::LogForwardingProfiles, a, format)?
            }
            Some(LogForwardingProfilesCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_log_forwarding_create(a)?;
                ObjectsPlan::LogForwardingCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(LogForwardingProfilesCommand::Update(a)) => {
                let reference = validate_ref("log-forwarding-profile", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_log_forwarding_update(a)?;
                ObjectsPlan::LogForwardingUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::QuarantinedDevices(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "quarantined-devices",
                ]));
            }
            Some(QuarantinedDevicesCommand::List(a)) => ObjectsPlan::QuarantinedList {
                args: a.clone(),
                explicit_output,
            },
            Some(QuarantinedDevicesCommand::Create(a)) => {
                validate_ref("host-id", &a.host_id)?;
                validate_overrides(&a.overrides)?;
                ObjectsPlan::QuarantinedCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(QuarantinedDevicesCommand::Delete(a)) => {
                validate_ref("host-id", &a.host_id)?;
                ObjectsPlan::QuarantinedDelete {
                    args: a.clone(),
                    format,
                }
            }
            Some(QuarantinedDevicesCommand::Backup(a)) => ObjectsPlan::QuarantinedBackup {
                args: a.clone(),
                format: BulkFormat::resolve(a.format.as_deref(), a.file.as_deref())?,
            },
        },
        ObjectsCommand::Regions(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "objects", "regions"])),
            Some(RegionsCommand::List(a)) => plan_list(ScopedKind::Regions, a, explicit_output)?,
            Some(RegionsCommand::Get(a)) => plan_get(ScopedKind::Regions, a, explicit_output)?,
            Some(RegionsCommand::Delete(a)) => plan_delete(ScopedKind::Regions, a, format)?,
            Some(RegionsCommand::Backup(a)) => plan_backup(ScopedKind::Regions, a)?,
            Some(RegionsCommand::Load(a)) => plan_load(ScopedKind::Regions, a, format)?,
            Some(RegionsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_region_create(a)?;
                ObjectsPlan::RegionCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(RegionsCommand::Update(a)) => {
                let reference = validate_ref("region", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_region_update(a)?;
                ObjectsPlan::RegionUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::Schedules(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "objects", "schedules"])),
            Some(SchedulesCommand::List(a)) => {
                plan_list(ScopedKind::Schedules, a, explicit_output)?
            }
            Some(SchedulesCommand::Get(a)) => plan_get(ScopedKind::Schedules, a, explicit_output)?,
            Some(SchedulesCommand::Delete(a)) => plan_delete(ScopedKind::Schedules, a, format)?,
            Some(SchedulesCommand::Backup(a)) => plan_backup(ScopedKind::Schedules, a)?,
            Some(SchedulesCommand::Load(a)) => plan_load(ScopedKind::Schedules, a, format)?,
            Some(SchedulesCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_schedule_create(a)?;
                ObjectsPlan::ScheduleCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(SchedulesCommand::Update(a)) => {
                let reference = validate_ref("schedule", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_schedule_update(a)?;
                ObjectsPlan::ScheduleUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::Services(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "objects", "services"])),
            Some(ServicesCommand::List(a)) => plan_list(ScopedKind::Services, a, explicit_output)?,
            Some(ServicesCommand::Get(a)) => plan_get(ScopedKind::Services, a, explicit_output)?,
            Some(ServicesCommand::Delete(a)) => plan_delete(ScopedKind::Services, a, format)?,
            Some(ServicesCommand::Backup(a)) => plan_backup(ScopedKind::Services, a)?,
            Some(ServicesCommand::Load(a)) => plan_load(ScopedKind::Services, a, format)?,
            Some(ServicesCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_service_create(a)?;
                ObjectsPlan::ServiceCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(ServicesCommand::Update(a)) => {
                let reference = validate_ref("service", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_service_update(a)?;
                ObjectsPlan::ServiceUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::ServiceGroups(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "service-groups",
                ]));
            }
            Some(ServiceGroupsCommand::List(a)) => {
                plan_list(ScopedKind::ServiceGroups, a, explicit_output)?
            }
            Some(ServiceGroupsCommand::Get(a)) => {
                plan_get(ScopedKind::ServiceGroups, a, explicit_output)?
            }
            Some(ServiceGroupsCommand::Delete(a)) => {
                plan_delete(ScopedKind::ServiceGroups, a, format)?
            }
            Some(ServiceGroupsCommand::Backup(a)) => plan_backup(ScopedKind::ServiceGroups, a)?,
            Some(ServiceGroupsCommand::Load(a)) => plan_load(ScopedKind::ServiceGroups, a, format)?,
            Some(ServiceGroupsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_service_group_create(a)?;
                ObjectsPlan::ServiceGroupCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(ServiceGroupsCommand::Update(a)) => {
                let reference = validate_ref("service-group", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_service_group_update(a)?;
                ObjectsPlan::ServiceGroupUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::SyslogProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "objects",
                    "syslog-profiles",
                ]));
            }
            Some(SyslogProfilesCommand::List(a)) => {
                plan_list(ScopedKind::SyslogProfiles, a, explicit_output)?
            }
            Some(SyslogProfilesCommand::Get(a)) => {
                plan_get(ScopedKind::SyslogProfiles, a, explicit_output)?
            }
            Some(SyslogProfilesCommand::Delete(a)) => {
                plan_delete(ScopedKind::SyslogProfiles, a, format)?
            }
            Some(SyslogProfilesCommand::Backup(a)) => plan_backup(ScopedKind::SyslogProfiles, a)?,
            Some(SyslogProfilesCommand::Load(a)) => {
                plan_load(ScopedKind::SyslogProfiles, a, format)?
            }
            Some(SyslogProfilesCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_syslog_profile_create(a)?;
                ObjectsPlan::SyslogProfileCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(SyslogProfilesCommand::Update(a)) => {
                let reference = validate_ref("syslog-profile", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                profile_objs::validate_syslog_profile_update(a)?;
                ObjectsPlan::SyslogProfileUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        ObjectsCommand::Tags(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "objects", "tags"])),
            Some(TagsCommand::List(a)) => plan_list(ScopedKind::Tags, a, explicit_output)?,
            Some(TagsCommand::Get(a)) => plan_get(ScopedKind::Tags, a, explicit_output)?,
            Some(TagsCommand::Delete(a)) => plan_delete(ScopedKind::Tags, a, format)?,
            Some(TagsCommand::Backup(a)) => plan_backup(ScopedKind::Tags, a)?,
            Some(TagsCommand::Load(a)) => plan_load(ScopedKind::Tags, a, format)?,
            Some(TagsCommand::Create(a)) => {
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_tag_create(a)?;
                ObjectsPlan::TagCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(TagsCommand::Update(a)) => {
                let reference = validate_ref("tag", &a.reference)?;
                let container =
                    validate_explicit_container(&a.container, ContainerScope::FolderSnippetDevice)?;
                validate_overrides(&a.overrides)?;
                network_objs::validate_tag_update(a)?;
                ObjectsPlan::TagUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
    };
    Ok(StrataPlan::Objects(Box::new(planned)))
}

fn plan_list(
    kind: ScopedKind,
    args: &ScopedListArgs,
    explicit_output: Option<Format>,
) -> Result<ObjectsPlan, CliError> {
    Ok(ObjectsPlan::Generic {
        kind,
        op: plan_scoped_list(kind.scope(), args, explicit_output)?,
    })
}

fn plan_get(
    kind: ScopedKind,
    args: &ScopedGetArgs,
    explicit_output: Option<Format>,
) -> Result<ObjectsPlan, CliError> {
    Ok(ObjectsPlan::Generic {
        kind,
        op: plan_scoped_get(kind.scope(), args, explicit_output)?,
    })
}

fn plan_delete(
    kind: ScopedKind,
    args: &ScopedDeleteArgs,
    format: Format,
) -> Result<ObjectsPlan, CliError> {
    Ok(ObjectsPlan::Generic {
        kind,
        op: plan_scoped_delete(kind.scope(), args, format)?,
    })
}

fn plan_backup(kind: ScopedKind, args: &ScopedBackupArgs) -> Result<ObjectsPlan, CliError> {
    Ok(ObjectsPlan::Generic {
        kind,
        op: plan_scoped_backup(kind.scope(), args)?,
    })
}

fn plan_load(
    kind: ScopedKind,
    args: &ScopedLoadArgs,
    format: Format,
) -> Result<ObjectsPlan, CliError> {
    Ok(ObjectsPlan::Generic {
        kind,
        op: plan_scoped_load(kind.scope(), args, format)?,
    })
}

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: ObjectsPlan) -> Result<(), CliError> {
    match plan {
        ObjectsPlan::Generic { kind, op } => run_generic(invocation, kind, op).await,
        ObjectsPlan::QuarantinedList {
            args,
            explicit_output,
        } => profile_objs::run_quarantined_list(invocation, &args, explicit_output).await,
        ObjectsPlan::QuarantinedCreate { args, format } => {
            profile_objs::run_quarantined_create(invocation, &args, format).await
        }
        ObjectsPlan::QuarantinedDelete { args, format } => {
            profile_objs::run_quarantined_delete(invocation, &args, format).await
        }
        ObjectsPlan::QuarantinedBackup { args, format } => {
            profile_objs::run_quarantined_backup(invocation, &args, format).await
        }
        ObjectsPlan::AddressCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.addresses();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::populate_address_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::AddressUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.addresses();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::mutate_address_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::AddressGroupCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.address_groups();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::populate_address_group_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::AddressGroupUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.address_groups();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::mutate_address_group_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::ServiceCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.services();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::populate_service_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::ServiceUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.services();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::mutate_service_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::ServiceGroupCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.service_groups();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::populate_service_group_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::ServiceGroupUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.service_groups();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::mutate_service_group_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::RegionCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.regions();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::populate_region_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::RegionUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.regions();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::mutate_region_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::TagCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.tags();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::populate_tag_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::TagUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.tags();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::mutate_tag_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::ScheduleCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.schedules();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::populate_schedule_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::ScheduleUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.schedules();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| network_objs::mutate_schedule_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::ApplicationCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.applications();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::populate_application_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::ApplicationUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.applications();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::mutate_application_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::AppFilterCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.application_filters();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::populate_app_filter_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::AppFilterUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.application_filters();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::mutate_app_filter_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::AppGroupCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.application_groups();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::populate_app_group_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::AppGroupUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.application_groups();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::mutate_app_group_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::DugCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.dynamic_user_groups();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::populate_dug_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::DugUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.dynamic_user_groups();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::mutate_dug_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::EdlCreate {
            container,
            args,
            format,
        } => {
            let password = resolve_secret(&app_objs::edl_create_secret_input(&args), invocation)?;
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.external_dynamic_lists();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::populate_edl_create(obj, &args, password.as_deref()),
            )
            .await
        }
        ObjectsPlan::EdlUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let password = resolve_secret(&app_objs::edl_update_secret_input(&args), invocation)?;
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.external_dynamic_lists();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| app_objs::mutate_edl_update(obj, &args, password.as_deref()),
            )
            .await
        }
        ObjectsPlan::HipObjectCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.hip_objects();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::populate_hip_object_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::HipObjectUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.hip_objects();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::mutate_hip_object_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::HipProfileCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.hip_profiles();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::populate_hip_profile_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::HipProfileUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.hip_profiles();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::mutate_hip_profile_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::HttpProfileCreate {
            container,
            args,
            format,
        } => {
            let password =
                resolve_secret(&profile_objs::http_create_secret_input(&args), invocation)?;
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.http_server_profiles();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::populate_http_profile_create(obj, &args, password.as_deref()),
            )
            .await
        }
        ObjectsPlan::HttpProfileUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let password =
                resolve_secret(&profile_objs::http_update_secret_input(&args), invocation)?;
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.http_server_profiles();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::mutate_http_profile_update(obj, &args, password.as_deref()),
            )
            .await
        }
        ObjectsPlan::SyslogProfileCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.syslog_server_profiles();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::populate_syslog_profile_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::SyslogProfileUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.syslog_server_profiles();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::mutate_syslog_profile_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::LogForwardingCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.log_forwarding_profiles();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::populate_log_forwarding_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::LogForwardingUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.log_forwarding_profiles();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::mutate_log_forwarding_update(obj, &args),
            )
            .await
        }
        ObjectsPlan::AutoTagCreate {
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.auto_tag_actions();
            run_create(
                &client,
                invocation,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::populate_auto_tag_create(obj, &args),
            )
            .await
        }
        ObjectsPlan::AutoTagUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let conn = connect(invocation, None).await?;
            let client = conn.clients.strata.auto_tag_actions();
            run_update(
                &client,
                invocation,
                &reference,
                container,
                conn.config.effective_str("strataDefaultFolder"),
                &args.overrides,
                format,
                |obj| profile_objs::mutate_auto_tag_update(obj, &args),
            )
            .await
        }
    }
}

async fn run_generic(
    invocation: &mut Invocation,
    kind: ScopedKind,
    op: ScopedGenericOp,
) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let default_folder = conn.config.effective_str("strataDefaultFolder");
    let default_output = conn.config.default_output();
    let strata: &StrataClient = &conn.clients.strata;
    match kind {
        ScopedKind::Addresses => {
            dispatch_generic(
                &strata.addresses(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::AddressGroups => {
            dispatch_generic(
                &strata.address_groups(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::Applications => {
            dispatch_generic(
                &strata.applications(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::ApplicationFilters => {
            dispatch_generic(
                &strata.application_filters(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::ApplicationGroups => {
            dispatch_generic(
                &strata.application_groups(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::AutoTagActions => {
            dispatch_generic(
                &strata.auto_tag_actions(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::DynamicUserGroups => {
            dispatch_generic(
                &strata.dynamic_user_groups(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::ExternalDynamicLists => {
            dispatch_generic(
                &strata.external_dynamic_lists(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::HipObjects => {
            dispatch_generic(
                &strata.hip_objects(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::HipProfiles => {
            dispatch_generic(
                &strata.hip_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::HttpProfiles => {
            dispatch_generic(
                &strata.http_server_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::LogForwardingProfiles => {
            dispatch_generic(
                &strata.log_forwarding_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::Regions => {
            dispatch_generic(
                &strata.regions(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::Schedules => {
            dispatch_generic(
                &strata.schedules(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::Services => {
            dispatch_generic(
                &strata.services(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::ServiceGroups => {
            dispatch_generic(
                &strata.service_groups(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::SyslogProfiles => {
            dispatch_generic(
                &strata.syslog_server_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedKind::Tags => {
            dispatch_generic(
                &strata.tags(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
    }
}
