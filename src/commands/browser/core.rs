//! Planning and execution for Prisma Access Browser core & operations
//! (12 subclients, 78 operations under `/seb-api/v1/*`).

use super::{
    BrowserPlan, connect_browser, parse_app_type, parse_config_version, parse_kv_param,
    parse_sort_order, parse_u32, validate_nonblank, validate_segment, write_options,
};
use crate::cli::{
    BrowserAppGroupsCommand, BrowserAppPluginsCommand, BrowserAppTagsCommand,
    BrowserApplicationsCommand, BrowserAssetsCommand, BrowserCloudStorageCommand, BrowserCommand,
    BrowserConfigCommand, BrowserDeviceGroupsCommand, BrowserDevicesCommand,
    BrowserEvidencesCommand, BrowserGroup, BrowserIdpSyncCommand, BrowserIntegrationsCommand,
    BrowserRecordingsCommand, BrowserScreenshotsCommand, BrowserUserGroupsCommand,
    BrowserUserRequestsCommand, BrowserUsersCommand, StrataOverridesArgs,
};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::strata::parse_bool_flag;
use crate::commands::{Invocation, Plan, write_common as wc};
use crate::error::{CliError, InterruptContext, Operation, SecretSet};
use crate::output::{Format, terminal_safe};
use crate::strata::input::{apply_overrides, parse_list, read_document};
use crate::strata::render::{
    Column, render_deleted, render_item, render_json_item, render_json_list, render_list,
};
use crate::strata::{map_error, read_options};
use scm::data::JsonValue;
use scm::prisma_browser::{
    ApplicationGroupsListOptions, ApplicationTagsListOptions, ApplicationType,
    ApplicationsListOptions, BinaryFile, BrowserResource, BulkDeleteApplicationsRequest,
    ConfigurationVersion, DeviceGroupsListOptions, DeviceIdsRequest, DevicesListOptions,
    EvidenceListOptions, PartialPublishDraftRequest, PendingChangesOptions, PublishDraftRequest,
    TerraformExportOptions, UserGroupMembersOptions, UserGroupsListOptions, UserIdsRequest,
    UserRequestActionRequest, UserRequestsListOptions, UsersListOptions,
};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// Maximum asset upload file size (matches SDK 8 MiB request limit; individual endpoints enforce 200 KiB–3 MiB).
const MAX_ASSET_BYTES: u64 = 8 * 1_048_576;

pub struct BrowserCorePlan {
    pub format: Option<Format>,
    pub op: BrowserCoreOp,
}

#[derive(Clone, Copy)]
pub enum AssetKind {
    BackgroundImage,
    BrowserIcon,
    CompanyLogo,
    Eula,
    PacFile,
    WebAppIcon,
}

impl AssetKind {
    fn label(self) -> &'static str {
        match self {
            Self::BackgroundImage => "background image",
            Self::BrowserIcon => "browser icon",
            Self::CompanyLogo => "company logo",
            Self::Eula => "EULA document",
            Self::PacFile => "PAC file",
            Self::WebAppIcon => "web app icon",
        }
    }
}

pub enum BrowserCoreOp {
    // 1. Users (5)
    UsersList(UsersListOptions),
    UsersGet {
        id: String,
    },
    UsersForceReauth {
        ids: Vec<String>,
    },
    UsersResume {
        ids: Vec<String>,
    },
    UsersSuspend {
        ids: Vec<String>,
    },

    // 2. User Groups (6)
    UserGroupsList(UserGroupsListOptions),
    UserGroupsGet {
        id: String,
    },
    UserGroupsCreate {
        name: Option<String>,
        user_ids: Vec<String>,
        overrides: StrataOverridesArgs,
    },
    UserGroupsUpdate {
        id: String,
        name: Option<String>,
        add_users: Vec<String>,
        remove_users: Vec<String>,
        overrides: StrataOverridesArgs,
    },
    UserGroupsDelete {
        id: String,
        force: bool,
    },
    UserGroupsMembers {
        id: String,
        query: UserGroupMembersOptions,
    },

    // 3. Devices (8)
    DevicesList(DevicesListOptions),
    DevicesGet {
        id: String,
    },
    DevicesArchive {
        ids: Vec<String>,
        force: bool,
    },
    DevicesDelete {
        ids: Vec<String>,
        force: bool,
    },
    DevicesForceReauth {
        ids: Vec<String>,
    },
    DevicesRestore {
        ids: Vec<String>,
    },
    DevicesResume {
        ids: Vec<String>,
    },
    DevicesSuspend {
        ids: Vec<String>,
    },

    // 4. Device Groups (6)
    DeviceGroupsList(DeviceGroupsListOptions),
    DeviceGroupsGet {
        id: String,
        version: Option<ConfigurationVersion>,
    },
    DeviceGroupsCreate {
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    DeviceGroupsUpdate {
        id: String,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    DeviceGroupsPatch {
        id: String,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    DeviceGroupsDelete {
        id: String,
        force: bool,
    },

    // 5. Applications (16)
    AppsList {
        by_type: Option<ApplicationType>,
        query: ApplicationsListOptions,
    },
    AppsGet {
        id: String,
        app_type: Option<ApplicationType>,
        version: Option<ConfigurationVersion>,
    },
    AppsCreate {
        app_type: ApplicationType,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    AppsPatch {
        id: String,
        app_type: ApplicationType,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    AppsDelete {
        id: String,
        app_type: Option<ApplicationType>,
        force: bool,
    },
    AppsBulkCreate {
        app_type: ApplicationType,
        file: String,
    },
    AppsBulkDelete {
        ids: Vec<String>,
        force: bool,
    },
    AppsCategories,
    AppsPluginsList,
    AppsPluginsGet {
        id: String,
    },
    AppsPluginsCreate {
        id: String,
        overrides: StrataOverridesArgs,
    },
    AppsPluginsUpdate {
        id: String,
        overrides: StrataOverridesArgs,
    },
    AppsPluginsDelete {
        id: String,
        force: bool,
    },

    // 6. Application Groups (5)
    AppGroupsList(ApplicationGroupsListOptions),
    AppGroupsGet {
        id: String,
        version: Option<ConfigurationVersion>,
    },
    AppGroupsCreate {
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    AppGroupsPatch {
        id: String,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    AppGroupsDelete {
        id: String,
        force: bool,
    },

    // 7. Application Tags (6)
    AppTagsList(ApplicationTagsListOptions),
    AppTagsGet {
        id: String,
        version: Option<ConfigurationVersion>,
    },
    AppTagsCreate {
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    AppTagsUpdate {
        id: String,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    AppTagsDelete {
        id: String,
        force: bool,
    },
    AppTagsBulkUpdate {
        overrides: StrataOverridesArgs,
    },

    // 8. Assets (6)
    AssetsUpload {
        kind: AssetKind,
        file: PathBuf,
        content_type: Option<String>,
    },

    // 9. User Requests (4)
    UserRequestsList(UserRequestsListOptions),
    UserRequestsGet {
        id: String,
    },
    UserRequestsAction {
        id: String,
        action: String,
        comment: Option<String>,
        bypass_timeframe: Option<String>,
        reason: Option<String>,
        bypass_app_scope: Option<String>,
    },
    UserRequestsRevoke {
        id: String,
        comment: Option<String>,
        overrides: StrataOverridesArgs,
    },

    // 10. Evidences (4)
    EvidencesRecordingsList(EvidenceListOptions),
    EvidencesRecordingsDownload {
        session_id: String,
    },
    EvidencesScreenshotsList(EvidenceListOptions),
    EvidencesScreenshotsDownload {
        event_id: String,
    },

    // 11. Integrations (7)
    CloudStorageList,
    CloudStorageGet {
        id: String,
    },
    CloudStorageCreate {
        client_secret_stdin: bool,
        service_account_key_file: Option<PathBuf>,
        overrides: StrataOverridesArgs,
    },
    CloudStorageUpdate {
        id: String,
        client_secret_stdin: bool,
        service_account_key_file: Option<PathBuf>,
        overrides: StrataOverridesArgs,
    },
    CloudStorageDelete {
        id: String,
        force: bool,
    },
    IdpSyncList,
    IdpSyncGet {
        id: String,
    },

    // 12. Config (5)
    ConfigPendingChanges(PendingChangesOptions),
    ConfigPublish {
        description: Option<String>,
        draft_update_time: Option<String>,
        force: bool,
    },
    ConfigPartialPublish {
        entity_ids: Vec<String>,
        description: Option<String>,
        force: bool,
    },
    ConfigDiscard {
        force: bool,
    },
    ConfigExportTerraform {
        query: TerraformExportOptions,
        output_file: Option<PathBuf>,
    },
}

impl BrowserCorePlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match &self.op {
            BrowserCoreOp::UsersList(_)
            | BrowserCoreOp::UsersGet { .. }
            | BrowserCoreOp::UserGroupsList(_)
            | BrowserCoreOp::UserGroupsGet { .. }
            | BrowserCoreOp::UserGroupsMembers { .. }
            | BrowserCoreOp::DevicesList(_)
            | BrowserCoreOp::DevicesGet { .. }
            | BrowserCoreOp::DeviceGroupsList(_)
            | BrowserCoreOp::DeviceGroupsGet { .. }
            | BrowserCoreOp::AppsList { .. }
            | BrowserCoreOp::AppsGet { .. }
            | BrowserCoreOp::AppsCategories
            | BrowserCoreOp::AppsPluginsList
            | BrowserCoreOp::AppsPluginsGet { .. }
            | BrowserCoreOp::AppGroupsList(_)
            | BrowserCoreOp::AppGroupsGet { .. }
            | BrowserCoreOp::AppTagsList(_)
            | BrowserCoreOp::AppTagsGet { .. }
            | BrowserCoreOp::UserRequestsList(_)
            | BrowserCoreOp::UserRequestsGet { .. }
            | BrowserCoreOp::EvidencesRecordingsList(_)
            | BrowserCoreOp::EvidencesRecordingsDownload { .. }
            | BrowserCoreOp::EvidencesScreenshotsList(_)
            | BrowserCoreOp::EvidencesScreenshotsDownload { .. }
            | BrowserCoreOp::CloudStorageList
            | BrowserCoreOp::CloudStorageGet { .. }
            | BrowserCoreOp::IdpSyncList
            | BrowserCoreOp::IdpSyncGet { .. }
            | BrowserCoreOp::ConfigPendingChanges(_)
            | BrowserCoreOp::ConfigExportTerraform { .. } => InterruptContext::NoDataWritten,
            _ => InterruptContext::NothingChanged,
        }
    }
}

// ---------------------------------------------------------------------------
// Query option builders
// ---------------------------------------------------------------------------

macro_rules! apply_common_list {
    ($opts:expr, $common:expr) => {{
        let mut o = $opts;
        if let Some(v) = $common.limit.as_deref() {
            o = o.with_limit(parse_u32("--limit", v)?);
        }
        if let Some(v) = $common.cursor.as_deref() {
            o = o.with_cursor(validate_nonblank("--cursor", v)?);
        }
        if let Some(v) = $common.include_total_count.as_deref() {
            o = o.with_include_total_count(parse_bool_flag("--include-total-count", v)?);
        }
        if let Some(v) = $common.sort.as_deref() {
            o = o.with_sort(validate_nonblank("--sort", v)?);
        }
        if let Some(v) = $common.order.as_deref() {
            o = o.with_order(parse_sort_order(v)?);
        }
        if let Some(v) = $common.config_version.as_deref() {
            o = o.with_configuration_version(parse_config_version(v)?);
        }
        for raw in &$common.params {
            let (k, v) = parse_kv_param(raw)?;
            o = o.with_param(k, v);
        }
        o
    }};
}

fn parse_nonempty_ids(flag: &str, raw: &[String]) -> Result<Vec<String>, CliError> {
    let parsed: Vec<String> = parse_list(raw)
        .into_iter()
        .map(|id| validate_nonblank(flag, &id))
        .collect::<Result<_, _>>()?;
    if parsed.is_empty() {
        return Err(CliError::usage(format!(
            "Provide at least one non-empty value for {flag}"
        )));
    }
    Ok(parsed)
}

fn parse_evidence_list(
    a: &crate::cli::BrowserEvidenceListArgs,
) -> Result<EvidenceListOptions, CliError> {
    let mut q = EvidenceListOptions::new(
        validate_nonblank("--user-id", &a.user_id)?,
        validate_nonblank("--start-time", &a.start_time)?,
        validate_nonblank("--end-time", &a.end_time)?,
    );
    if let Some(v) = a.limit.as_deref() {
        q = q.with_limit(parse_u32("--limit", v)?);
    }
    if let Some(v) = a.cursor.as_deref() {
        q = q.with_cursor(validate_nonblank("--cursor", v)?);
    }
    Ok(q)
}

// ---------------------------------------------------------------------------
// Planning
// ---------------------------------------------------------------------------

pub fn plan(group: &BrowserGroup, format: Option<Format>) -> Result<Plan, CliError> {
    let Some(command) = &group.command else {
        return Ok(Plan::GroupHelp(&["browser"]));
    };
    let wrap = |op: BrowserCoreOp| {
        Ok(Plan::Browser(Box::new(BrowserPlan::Core(Box::new(
            BrowserCorePlan { format, op },
        )))))
    };

    match command {
        BrowserCommand::Users(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "users"])),
            Some(BrowserUsersCommand::List(a)) => {
                let mut q = apply_common_list!(UsersListOptions::new(), &a.common);
                if let Some(v) = a.include_deleted.as_deref() {
                    q = q.with_include_deleted(parse_bool_flag("--include-deleted", v)?);
                }
                if let Some(v) = a.name.as_deref() {
                    q = q.with_user_name(validate_nonblank("--name", v)?);
                }
                if let Some(v) = a.email.as_deref() {
                    q = q.with_user_email(validate_nonblank("--email", v)?);
                }
                if let Some(v) = a.status.as_deref() {
                    q = q.with_user_status(validate_nonblank("--status", v)?);
                }
                if let Some(v) = a.group_id.as_deref() {
                    q = q.with_group_id(validate_nonblank("--group-id", v)?);
                }
                wrap(BrowserCoreOp::UsersList(q))
            }
            Some(BrowserUsersCommand::Get(a)) => wrap(BrowserCoreOp::UsersGet {
                id: validate_segment("<id>", &a.id)?,
            }),
            Some(BrowserUsersCommand::ForceReauth(a)) => wrap(BrowserCoreOp::UsersForceReauth {
                ids: parse_nonempty_ids("--id", &a.ids)?,
            }),
            Some(BrowserUsersCommand::Resume(a)) => wrap(BrowserCoreOp::UsersResume {
                ids: parse_nonempty_ids("--id", &a.ids)?,
            }),
            Some(BrowserUsersCommand::Suspend(a)) => wrap(BrowserCoreOp::UsersSuspend {
                ids: parse_nonempty_ids("--id", &a.ids)?,
            }),
        },
        BrowserCommand::UserGroups(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "user-groups"])),
            Some(BrowserUserGroupsCommand::List(a)) => {
                let q = apply_common_list!(UserGroupsListOptions::new(), a);
                wrap(BrowserCoreOp::UserGroupsList(q))
            }
            Some(BrowserUserGroupsCommand::Get(a)) => wrap(BrowserCoreOp::UserGroupsGet {
                id: validate_segment("<id>", &a.id)?,
            }),
            Some(BrowserUserGroupsCommand::Create(a)) => wrap(BrowserCoreOp::UserGroupsCreate {
                name: a.name.clone(),
                user_ids: parse_list(&a.user_ids),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserUserGroupsCommand::Update(a)) => wrap(BrowserCoreOp::UserGroupsUpdate {
                id: validate_segment("<id>", &a.id)?,
                name: a.name.clone(),
                add_users: parse_list(&a.add_users),
                remove_users: parse_list(&a.remove_users),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserUserGroupsCommand::Delete(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                wc::gate_on_terminals(a.force, &format!("delete browser user group {id}"))?;
                wrap(BrowserCoreOp::UserGroupsDelete { id, force: a.force })
            }
            Some(BrowserUserGroupsCommand::Members(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                let query = apply_common_list!(UserGroupMembersOptions::new(), &a.common);
                wrap(BrowserCoreOp::UserGroupsMembers { id, query })
            }
        },
        BrowserCommand::Devices(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "devices"])),
            Some(BrowserDevicesCommand::List(a)) => {
                let mut q = apply_common_list!(DevicesListOptions::new(), &a.common);
                if let Some(v) = a.hostname.as_deref() {
                    q = q.with_hostname(validate_nonblank("--hostname", v)?);
                }
                if let Some(v) = a.os_type.as_deref() {
                    q = q.with_os_type(validate_nonblank("--os-type", v)?);
                }
                if let Some(v) = a.user_name.as_deref() {
                    q = q.with_user_name(validate_nonblank("--user-name", v)?);
                }
                wrap(BrowserCoreOp::DevicesList(q))
            }
            Some(BrowserDevicesCommand::Get(a)) => wrap(BrowserCoreOp::DevicesGet {
                id: validate_segment("<id>", &a.id)?,
            }),
            Some(BrowserDevicesCommand::Archive(a)) => {
                let ids = parse_nonempty_ids("--id", &a.ids)?;
                wc::gate_on_terminals(a.force, "archive browser devices")?;
                wrap(BrowserCoreOp::DevicesArchive {
                    ids,
                    force: a.force,
                })
            }
            Some(BrowserDevicesCommand::Delete(a)) => {
                let ids = parse_nonempty_ids("--id", &a.ids)?;
                wc::gate_on_terminals(a.force, "delete browser devices")?;
                wrap(BrowserCoreOp::DevicesDelete {
                    ids,
                    force: a.force,
                })
            }
            Some(BrowserDevicesCommand::ForceReauth(a)) => {
                wrap(BrowserCoreOp::DevicesForceReauth {
                    ids: parse_nonempty_ids("--id", &a.ids)?,
                })
            }
            Some(BrowserDevicesCommand::Restore(a)) => wrap(BrowserCoreOp::DevicesRestore {
                ids: parse_nonempty_ids("--id", &a.ids)?,
            }),
            Some(BrowserDevicesCommand::Resume(a)) => wrap(BrowserCoreOp::DevicesResume {
                ids: parse_nonempty_ids("--id", &a.ids)?,
            }),
            Some(BrowserDevicesCommand::Suspend(a)) => wrap(BrowserCoreOp::DevicesSuspend {
                ids: parse_nonempty_ids("--id", &a.ids)?,
            }),
        },
        BrowserCommand::DeviceGroups(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "device-groups"])),
            Some(BrowserDeviceGroupsCommand::List(a)) => {
                let mut q = apply_common_list!(DeviceGroupsListOptions::new(), &a.common);
                if let Some(v) = a.name.as_deref() {
                    q = q.with_name(validate_nonblank("--name", v)?);
                }
                if let Some(v) = a.platform.as_deref() {
                    q = q.with_platform(validate_nonblank("--platform", v)?);
                }
                wrap(BrowserCoreOp::DeviceGroupsList(q))
            }
            Some(BrowserDeviceGroupsCommand::Get(a)) => wrap(BrowserCoreOp::DeviceGroupsGet {
                id: validate_segment("<id>", &a.id)?,
                version: a
                    .config_version
                    .as_deref()
                    .map(parse_config_version)
                    .transpose()?,
            }),
            Some(BrowserDeviceGroupsCommand::Create(a)) => {
                wrap(BrowserCoreOp::DeviceGroupsCreate {
                    name: a.name.clone(),
                    description: a.description.clone(),
                    overrides: a.overrides.clone(),
                })
            }
            Some(BrowserDeviceGroupsCommand::Update(a)) => {
                wrap(BrowserCoreOp::DeviceGroupsUpdate {
                    id: validate_segment("<id>", &a.id)?,
                    name: a.name.clone(),
                    description: a.description.clone(),
                    overrides: a.overrides.clone(),
                })
            }
            Some(BrowserDeviceGroupsCommand::Patch(a)) => wrap(BrowserCoreOp::DeviceGroupsPatch {
                id: validate_segment("<id>", &a.id)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserDeviceGroupsCommand::Delete(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                wc::gate_on_terminals(a.force, &format!("delete browser device group {id}"))?;
                wrap(BrowserCoreOp::DeviceGroupsDelete { id, force: a.force })
            }
        },
        BrowserCommand::Applications(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "applications"])),
            Some(BrowserApplicationsCommand::List(a)) => {
                if a.app_type.is_some() && a.by_type.is_some() {
                    return Err(CliError::usage("--type cannot be combined with --by-type"));
                }
                let mut q = apply_common_list!(ApplicationsListOptions::new(), &a.common);
                if let Some(v) = a.app_type.as_deref() {
                    q = q.with_type(parse_app_type("--type", v)?);
                }
                if let Some(v) = a.name.as_deref() {
                    q = q.with_name(validate_nonblank("--name", v)?);
                }
                if let Some(v) = a.url.as_deref() {
                    q = q.with_url(validate_nonblank("--url", v)?);
                }
                if let Some(v) = a.tag_id.as_deref() {
                    q = q.with_tag_id(validate_nonblank("--tag-id", v)?);
                }
                if let Some(v) = a.tag_name.as_deref() {
                    q = q.with_tag_name(validate_nonblank("--tag-name", v)?);
                }
                if let Some(v) = a.include_catalog_attributes.as_deref() {
                    q = q.with_include_catalog_attributes(parse_bool_flag(
                        "--include-catalog-attributes",
                        v,
                    )?);
                }
                let by_type = a
                    .by_type
                    .as_deref()
                    .map(|v| parse_app_type("--by-type", v))
                    .transpose()?;
                wrap(BrowserCoreOp::AppsList { by_type, query: q })
            }
            Some(BrowserApplicationsCommand::Get(a)) => wrap(BrowserCoreOp::AppsGet {
                id: validate_segment("<id>", &a.id)?,
                app_type: a
                    .app_type
                    .as_deref()
                    .map(|v| parse_app_type("--type", v))
                    .transpose()?,
                version: a
                    .config_version
                    .as_deref()
                    .map(parse_config_version)
                    .transpose()?,
            }),
            Some(BrowserApplicationsCommand::Create(a)) => wrap(BrowserCoreOp::AppsCreate {
                app_type: parse_app_type("--type", &a.app_type)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserApplicationsCommand::Patch(a)) => wrap(BrowserCoreOp::AppsPatch {
                id: validate_segment("<id>", &a.id)?,
                app_type: parse_app_type("--type", &a.app_type)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserApplicationsCommand::Delete(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                let app_type = a
                    .app_type
                    .as_deref()
                    .map(|v| parse_app_type("--type", v))
                    .transpose()?;
                wc::gate_on_terminals(a.force, &format!("delete browser application {id}"))?;
                wrap(BrowserCoreOp::AppsDelete {
                    id,
                    app_type,
                    force: a.force,
                })
            }
            Some(BrowserApplicationsCommand::BulkCreate(a)) => {
                wrap(BrowserCoreOp::AppsBulkCreate {
                    app_type: parse_app_type("--type", &a.app_type)?,
                    file: validate_nonblank("--file", &a.file)?,
                })
            }
            Some(BrowserApplicationsCommand::BulkDelete(a)) => {
                let ids = parse_nonempty_ids("--id", &a.ids)?;
                wc::gate_on_terminals(a.force, "bulk-delete browser applications")?;
                wrap(BrowserCoreOp::AppsBulkDelete {
                    ids,
                    force: a.force,
                })
            }
            Some(BrowserApplicationsCommand::Categories) => wrap(BrowserCoreOp::AppsCategories),
            Some(BrowserApplicationsCommand::Plugins(p)) => match &p.command {
                None => Ok(Plan::GroupHelp(&["browser", "applications", "plugins"])),
                Some(BrowserAppPluginsCommand::List) => wrap(BrowserCoreOp::AppsPluginsList),
                Some(BrowserAppPluginsCommand::Get(a)) => wrap(BrowserCoreOp::AppsPluginsGet {
                    id: validate_segment("<id>", &a.id)?,
                }),
                Some(BrowserAppPluginsCommand::Create(a)) => {
                    wrap(BrowserCoreOp::AppsPluginsCreate {
                        id: validate_segment("<id>", &a.id)?,
                        overrides: a.overrides.clone(),
                    })
                }
                Some(BrowserAppPluginsCommand::Update(a)) => {
                    wrap(BrowserCoreOp::AppsPluginsUpdate {
                        id: validate_segment("<id>", &a.id)?,
                        overrides: a.overrides.clone(),
                    })
                }
                Some(BrowserAppPluginsCommand::Delete(a)) => {
                    let id = validate_segment("<id>", &a.id)?;
                    wc::gate_on_terminals(
                        a.force,
                        &format!("delete plugins for browser application {id}"),
                    )?;
                    wrap(BrowserCoreOp::AppsPluginsDelete { id, force: a.force })
                }
            },
        },
        BrowserCommand::ApplicationGroups(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "application-groups"])),
            Some(BrowserAppGroupsCommand::List(a)) => {
                let mut q = apply_common_list!(ApplicationGroupsListOptions::new(), &a.common);
                if let Some(v) = a.name.as_deref() {
                    q = q.with_name(validate_nonblank("--name", v)?);
                }
                wrap(BrowserCoreOp::AppGroupsList(q))
            }
            Some(BrowserAppGroupsCommand::Get(a)) => wrap(BrowserCoreOp::AppGroupsGet {
                id: validate_segment("<id>", &a.id)?,
                version: a
                    .config_version
                    .as_deref()
                    .map(parse_config_version)
                    .transpose()?,
            }),
            Some(BrowserAppGroupsCommand::Create(a)) => wrap(BrowserCoreOp::AppGroupsCreate {
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserAppGroupsCommand::Patch(a)) => wrap(BrowserCoreOp::AppGroupsPatch {
                id: validate_segment("<id>", &a.id)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserAppGroupsCommand::Delete(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                wc::gate_on_terminals(a.force, &format!("delete browser application group {id}"))?;
                wrap(BrowserCoreOp::AppGroupsDelete { id, force: a.force })
            }
        },
        BrowserCommand::ApplicationTags(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "application-tags"])),
            Some(BrowserAppTagsCommand::List(a)) => {
                let mut q = apply_common_list!(ApplicationTagsListOptions::new(), &a.common);
                if let Some(v) = a.name.as_deref() {
                    q = q.with_name(validate_nonblank("--name", v)?);
                }
                wrap(BrowserCoreOp::AppTagsList(q))
            }
            Some(BrowserAppTagsCommand::Get(a)) => wrap(BrowserCoreOp::AppTagsGet {
                id: validate_segment("<id>", &a.id)?,
                version: a
                    .config_version
                    .as_deref()
                    .map(parse_config_version)
                    .transpose()?,
            }),
            Some(BrowserAppTagsCommand::Create(a)) => wrap(BrowserCoreOp::AppTagsCreate {
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserAppTagsCommand::Update(a)) => wrap(BrowserCoreOp::AppTagsUpdate {
                id: validate_segment("<id>", &a.id)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserAppTagsCommand::Delete(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                wc::gate_on_terminals(a.force, &format!("delete browser application tag {id}"))?;
                wrap(BrowserCoreOp::AppTagsDelete { id, force: a.force })
            }
            Some(BrowserAppTagsCommand::BulkUpdate(a)) => wrap(BrowserCoreOp::AppTagsBulkUpdate {
                overrides: a.overrides.clone(),
            }),
        },
        BrowserCommand::Assets(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "assets"])),
            Some(cmd) => {
                let (kind, a) = match cmd {
                    BrowserAssetsCommand::UploadBackgroundImage(a) => {
                        (AssetKind::BackgroundImage, a)
                    }
                    BrowserAssetsCommand::UploadBrowserIcon(a) => (AssetKind::BrowserIcon, a),
                    BrowserAssetsCommand::UploadCompanyLogo(a) => (AssetKind::CompanyLogo, a),
                    BrowserAssetsCommand::UploadEula(a) => (AssetKind::Eula, a),
                    BrowserAssetsCommand::UploadPacFile(a) => (AssetKind::PacFile, a),
                    BrowserAssetsCommand::UploadWebAppIcon(a) => (AssetKind::WebAppIcon, a),
                };
                if !crate::files::names_a_file(&a.file) {
                    return Err(CliError::usage("Invalid --file: path must name a file"));
                }
                let content_type = a
                    .content_type
                    .as_deref()
                    .map(|v| validate_nonblank("--content-type", v))
                    .transpose()?;
                wrap(BrowserCoreOp::AssetsUpload {
                    kind,
                    file: a.file.clone(),
                    content_type,
                })
            }
        },
        BrowserCommand::UserRequests(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "user-requests"])),
            Some(BrowserUserRequestsCommand::List(a)) => {
                let mut q = apply_common_list!(UserRequestsListOptions::new(), &a.common);
                if let Some(v) = a.status.as_deref() {
                    q = q.with_status(validate_nonblank("--status", v)?);
                }
                if let Some(v) = a.request_type.as_deref() {
                    q = q.with_request_type(validate_nonblank("--request-type", v)?);
                }
                if let Some(v) = a.user_id.as_deref() {
                    q = q.with_user_id(validate_nonblank("--user-id", v)?);
                }
                wrap(BrowserCoreOp::UserRequestsList(q))
            }
            Some(BrowserUserRequestsCommand::Get(a)) => wrap(BrowserCoreOp::UserRequestsGet {
                id: validate_segment("<id>", &a.id)?,
            }),
            Some(BrowserUserRequestsCommand::Action(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                let action = validate_nonblank("--action", &a.action)?;
                if !matches!(action.as_str(), "approve" | "decline") {
                    return Err(CliError::usage(format!(
                        "Invalid --action '{}': expected approve or decline",
                        terminal_safe(&action)
                    )));
                }
                wrap(BrowserCoreOp::UserRequestsAction {
                    id,
                    action,
                    comment: a.comment.clone(),
                    bypass_timeframe: a
                        .bypass_timeframe
                        .as_deref()
                        .map(|v| validate_nonblank("--bypass-timeframe", v))
                        .transpose()?,
                    reason: a.reason.clone(),
                    bypass_app_scope: a
                        .bypass_app_scope
                        .as_deref()
                        .map(|v| validate_nonblank("--bypass-app-scope", v))
                        .transpose()?,
                })
            }
            Some(BrowserUserRequestsCommand::Revoke(a)) => {
                wrap(BrowserCoreOp::UserRequestsRevoke {
                    id: validate_segment("<id>", &a.id)?,
                    comment: a.comment.clone(),
                    overrides: a.overrides.clone(),
                })
            }
        },
        BrowserCommand::Evidences(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "evidences"])),
            Some(BrowserEvidencesCommand::Recordings(r)) => match &r.command {
                None => Ok(Plan::GroupHelp(&["browser", "evidences", "recordings"])),
                Some(BrowserRecordingsCommand::List(a)) => wrap(
                    BrowserCoreOp::EvidencesRecordingsList(parse_evidence_list(a)?),
                ),
                Some(BrowserRecordingsCommand::Download(a)) => {
                    wrap(BrowserCoreOp::EvidencesRecordingsDownload {
                        session_id: validate_segment("<id>", &a.id)?,
                    })
                }
            },
            Some(BrowserEvidencesCommand::Screenshots(s)) => match &s.command {
                None => Ok(Plan::GroupHelp(&["browser", "evidences", "screenshots"])),
                Some(BrowserScreenshotsCommand::List(a)) => wrap(
                    BrowserCoreOp::EvidencesScreenshotsList(parse_evidence_list(a)?),
                ),
                Some(BrowserScreenshotsCommand::Download(a)) => {
                    wrap(BrowserCoreOp::EvidencesScreenshotsDownload {
                        event_id: validate_segment("<id>", &a.id)?,
                    })
                }
            },
        },
        BrowserCommand::Integrations(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "integrations"])),
            Some(BrowserIntegrationsCommand::CloudStorage(cs)) => match &cs.command {
                None => Ok(Plan::GroupHelp(&[
                    "browser",
                    "integrations",
                    "cloud-storage",
                ])),
                Some(BrowserCloudStorageCommand::List) => wrap(BrowserCoreOp::CloudStorageList),
                Some(BrowserCloudStorageCommand::Get(a)) => wrap(BrowserCoreOp::CloudStorageGet {
                    id: validate_segment("<id>", &a.id)?,
                }),
                Some(BrowserCloudStorageCommand::Create(a)) => {
                    if a.client_secret_stdin && a.service_account_key_file.is_some() {
                        return Err(CliError::usage(
                            "--client-secret-stdin cannot be combined with --service-account-key-file",
                        ));
                    }
                    wrap(BrowserCoreOp::CloudStorageCreate {
                        client_secret_stdin: a.client_secret_stdin,
                        service_account_key_file: a.service_account_key_file.clone(),
                        overrides: a.overrides.clone(),
                    })
                }
                Some(BrowserCloudStorageCommand::Update(a)) => {
                    if a.client_secret_stdin && a.service_account_key_file.is_some() {
                        return Err(CliError::usage(
                            "--client-secret-stdin cannot be combined with --service-account-key-file",
                        ));
                    }
                    wrap(BrowserCoreOp::CloudStorageUpdate {
                        id: validate_segment("<provider-id>", &a.id)?,
                        client_secret_stdin: a.client_secret_stdin,
                        service_account_key_file: a.service_account_key_file.clone(),
                        overrides: a.overrides.clone(),
                    })
                }
                Some(BrowserCloudStorageCommand::Delete(a)) => {
                    let id = validate_segment("<id>", &a.id)?;
                    wc::gate_on_terminals(
                        a.force,
                        &format!("delete cloud-storage integration {id}"),
                    )?;
                    wrap(BrowserCoreOp::CloudStorageDelete { id, force: a.force })
                }
            },
            Some(BrowserIntegrationsCommand::IdpApplicationSync(idp)) => match &idp.command {
                None => Ok(Plan::GroupHelp(&[
                    "browser",
                    "integrations",
                    "idp-application-sync",
                ])),
                Some(BrowserIdpSyncCommand::List) => wrap(BrowserCoreOp::IdpSyncList),
                Some(BrowserIdpSyncCommand::Get(a)) => wrap(BrowserCoreOp::IdpSyncGet {
                    id: validate_segment("<id>", &a.id)?,
                }),
            },
        },
        BrowserCommand::Config(sub) => match &sub.command {
            None => Ok(Plan::GroupHelp(&["browser", "config"])),
            Some(BrowserConfigCommand::PendingChanges(a)) => {
                let mut q = apply_common_list!(PendingChangesOptions::new(), &a.common);
                for t in &a.entity_types {
                    q = q.with_entity_type(validate_nonblank("--entity-type", t)?);
                }
                if let Some(u) = a.last_updated_by.as_deref() {
                    q = q.with_last_updated_by(validate_nonblank("--last-updated-by", u)?);
                }
                wrap(BrowserCoreOp::ConfigPendingChanges(q))
            }
            Some(BrowserConfigCommand::Publish(a)) => {
                wc::gate_on_terminals(a.force, "publish Prisma Access Browser draft changes")?;
                wrap(BrowserCoreOp::ConfigPublish {
                    description: a.description.clone(),
                    draft_update_time: a
                        .draft_update_time
                        .as_deref()
                        .map(|v| validate_nonblank("--draft-update-time", v))
                        .transpose()?,
                    force: a.force,
                })
            }
            Some(BrowserConfigCommand::PartialPublish(a)) => {
                let entity_ids = parse_nonempty_ids("--entity-id", &a.entity_ids)?;
                wc::gate_on_terminals(
                    a.force,
                    "partially publish Prisma Access Browser draft entities",
                )?;
                wrap(BrowserCoreOp::ConfigPartialPublish {
                    entity_ids,
                    description: a.description.clone(),
                    force: a.force,
                })
            }
            Some(BrowserConfigCommand::Discard(a)) => {
                wc::gate_on_terminals(a.force, "discard all Prisma Access Browser draft changes")?;
                wrap(BrowserCoreOp::ConfigDiscard { force: a.force })
            }
            Some(BrowserConfigCommand::ExportTerraform(a)) => {
                let mut q = TerraformExportOptions::new();
                for rt in &a.resource_types {
                    q = q.with_resource_type(validate_nonblank("--resource-type", rt)?);
                }
                if let Some(v) = a.include_baseline_rules.as_deref() {
                    q = q.with_include_baseline_rules(parse_bool_flag(
                        "--include-baseline-rules",
                        v,
                    )?);
                }
                if let Some(path) = &a.output_file
                    && !crate::files::names_a_file(path)
                {
                    return Err(CliError::usage(
                        "Invalid --output-file: path must name a file",
                    ));
                }
                wrap(BrowserCoreOp::ConfigExportTerraform {
                    query: q,
                    output_file: a.output_file.clone(),
                })
            }
        },
        BrowserCommand::Policy(_) => unreachable!("policy commands are routed by browser::plan"),
    }
}

// ---------------------------------------------------------------------------
// Helpers (body assembly, secret registration & redaction, ack)
// ---------------------------------------------------------------------------

pub(super) fn build_object_resource(
    overrides: &StrataOverridesArgs,
    name: Option<String>,
    description: Option<String>,
) -> Result<BrowserResource, CliError> {
    let mut map = if let Some(path) = overrides.file.as_deref() {
        let doc = read_document(path)?;
        doc.as_object()
            .cloned()
            .ok_or_else(|| CliError::usage(format!("{path}: expected a JSON or YAML object")))?
    } else {
        Map::new()
    };
    if let Some(n) = name {
        map.insert("name".into(), Value::String(n));
    }
    if let Some(d) = description {
        map.insert("description".into(), Value::String(d));
    }
    apply_overrides(
        &mut map,
        &overrides.sets,
        &overrides.set_strings,
        &overrides.clears,
    )?;
    Ok(BrowserResource::new(JsonValue::new(Value::Object(map))))
}

fn register_and_redact_integration_secrets(value: &mut Value, secrets: &SecretSet, redact: bool) {
    match value {
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                let lower = k.to_ascii_lowercase();
                let is_secret = matches!(
                    lower.as_str(),
                    "clientsecret"
                        | "client_secret"
                        | "serviceaccountkey"
                        | "service_account_key"
                        | "private_key"
                        | "privatekey"
                        | "secret"
                        | "password"
                        | "token"
                        | "apikey"
                        | "api_key"
                );
                if is_secret {
                    if let Value::String(text) = v
                        && !text.is_empty()
                    {
                        secrets.add(text);
                        if redact {
                            *text = "[REDACTED]".to_owned();
                        }
                    }
                } else {
                    register_and_redact_integration_secrets(v, secrets, redact);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                register_and_redact_integration_secrets(item, secrets, redact);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn scrub_value(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::String(s) => *s = secrets.scrub(s).to_owned(),
        Value::Array(items) => {
            for item in items {
                scrub_value(item, secrets);
            }
        }
        Value::Object(map) => {
            for v in map.values_mut() {
                scrub_value(v, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn build_cloud_storage_body(
    invocation: &Invocation,
    overrides: &StrataOverridesArgs,
    client_secret_stdin: bool,
    service_account_key_file: Option<&PathBuf>,
) -> Result<BrowserResource, CliError> {
    let mut map = if let Some(path) = overrides.file.as_deref() {
        let doc = read_document(path)?;
        doc.as_object()
            .cloned()
            .ok_or_else(|| CliError::usage(format!("{path}: expected a JSON or YAML object")))?
    } else {
        Map::new()
    };
    apply_overrides(
        &mut map,
        &overrides.sets,
        &overrides.set_strings,
        &overrides.clears,
    )?;
    if client_secret_stdin {
        let unreadable = || CliError::operational("Cannot read client secret from stdin");
        let bytes = crate::input::read_waiting(
            invocation.output.signals().as_deref(),
            crate::signals::Phase::WaitingBody,
            64 * 1024,
        )?
        .map_err(|_| unreadable())?;
        let buf = String::from_utf8(bytes).map_err(|_| unreadable())?;
        let secret = buf.trim_end_matches(['\r', '\n']).to_owned();
        if secret.is_empty() {
            return Err(CliError::usage(
                "Client secret read from stdin must not be empty",
            ));
        }
        invocation.secrets.add(&secret);
        let entry = map
            .entry("microsoft".to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(ms) = entry {
            ms.insert("clientSecret".into(), Value::String(secret));
        }
    }
    if let Some(key_path) = service_account_key_file {
        let key_text = crate::files::read_text(key_path.as_os_str(), 64 * 1024)?;
        let trimmed = key_text.trim().to_owned();
        if trimmed.is_empty() {
            return Err(CliError::usage(
                "Service account key file must not be empty",
            ));
        }
        invocation.secrets.add(&trimmed);
        let entry = map
            .entry("google".to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(g) = entry {
            g.insert("serviceAccountKey".into(), Value::String(trimmed));
        }
    }
    let mut val = Value::Object(map);
    // Register any inline secrets from --file BEFORE HTTP dispatch so debug/errors scrub them.
    register_and_redact_integration_secrets(&mut val, &invocation.secrets, false);
    Ok(BrowserResource::new(JsonValue::new(val)))
}

fn render_ack(
    invocation: &mut Invocation,
    format: Format,
    action: &str,
    resource: &str,
    id: Option<&str>,
) -> Result<(), CliError> {
    match format {
        Format::Json => {
            let body = match id {
                Some(id) => json!({"ok": true, "action": action, "resource": resource, "id": id}),
                None => json!({"ok": true, "action": action, "resource": resource}),
            };
            invocation.output.json(&body)
        }
        Format::Pretty | Format::Table => {
            let msg = match id {
                Some(id) => format!("{action} {resource} ({})", terminal_safe(id)),
                None => format!("{action} {resource}"),
            };
            invocation.output.success(&msg);
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Table columns
// ---------------------------------------------------------------------------

const USER_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Email", "email"),
    Column::new("Status", "status"),
    Column::new("Provider", "provider"),
];

const GROUP_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Description", "description"),
];

const DEVICE_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Hostname", "hostname"),
    Column::new("OS", "osType"),
    Column::new("Status", "status"),
];

const APP_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Type", "type"),
    Column::new("Category", "category"),
    Column::new("Classification", "classification"),
];

const REQUEST_COLUMNS: &[Column] = &[Column::new("ID", "id"), Column::new("Status", "status")];

const EVIDENCE_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Session ID", "sessionId"),
    Column::new("Event ID", "eventId"),
    Column::new("User ID", "userId"),
];

const PROVIDER_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Type", "type"),
    Column::new("Status", "status"),
];

const PENDING_COLUMNS: &[Column] = &[
    Column::new("ID", "entityId"),
    Column::new("Type", "entityType"),
    Column::new("Action", "action"),
    Column::new("Updated By", "lastUpdatedBy"),
];

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: BrowserCorePlan) -> Result<(), CliError> {
    if let BrowserCoreOp::ConfigExportTerraform {
        output_file: Some(path),
        ..
    } = &plan.op
    {
        crate::files::check_new(path, "--output-file")?;
    }

    let (clients, format) = connect_browser(invocation, plan.format).await?;
    let browser = &clients.browser;

    match plan.op {
        // ---- 1. Users ----
        BrowserCoreOp::UsersList(q) => {
            let opts = read_options()?;
            let page =
                browser.users().list(&q, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Users",
                "Managed browser users",
                &page.data,
                USER_COLUMNS,
            )
        }
        BrowserCoreOp::UsersGet { id } => {
            let opts = read_options()?;
            let user =
                browser.users().get(&id, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User",
                &id,
                &user,
            )
        }
        BrowserCoreOp::UsersForceReauth { ids } => {
            let req = UserIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .users()
                .force_reauth(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Force Re-Auth",
                "User force re-authentication",
                res.as_value(),
            )
        }
        BrowserCoreOp::UsersResume { ids } => {
            let req = UserIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .users()
                .resume(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Resume Users",
                "Users resumed",
                res.as_value(),
            )
        }
        BrowserCoreOp::UsersSuspend { ids } => {
            let req = UserIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .users()
                .suspend(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Suspend Users",
                "Users suspended",
                res.as_value(),
            )
        }

        // ---- 2. User Groups ----
        BrowserCoreOp::UserGroupsList(q) => {
            let opts = read_options()?;
            let page = browser
                .user_groups()
                .list(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Groups",
                "Browser user groups",
                &page.data,
                GROUP_COLUMNS,
            )
        }
        BrowserCoreOp::UserGroupsGet { id } => {
            let opts = read_options()?;
            let group = browser
                .user_groups()
                .get(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Group",
                &id,
                &group,
            )
        }
        BrowserCoreOp::UserGroupsCreate {
            name,
            user_ids,
            overrides,
        } => {
            let mut body_val = build_object_resource(&overrides, name, None)?
                .as_value()
                .clone();
            if !user_ids.is_empty()
                && let Some(map) = body_val.as_object_mut()
            {
                map.insert(
                    "userIds".into(),
                    Value::Array(user_ids.into_iter().map(Value::String).collect()),
                );
            }
            let body = BrowserResource::new(JsonValue::new(body_val));
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = browser
                .user_groups()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Group",
                "Created user group",
                &created,
            )
        }
        BrowserCoreOp::UserGroupsUpdate {
            id,
            name,
            add_users,
            remove_users,
            overrides,
        } => {
            let mut body_val = build_object_resource(&overrides, name, None)?
                .as_value()
                .clone();
            if (!add_users.is_empty() || !remove_users.is_empty())
                && let Some(map) = body_val.as_object_mut()
            {
                let mut entries: Vec<Value> = add_users
                    .into_iter()
                    .map(|u| json!({"userId": u, "action": "add"}))
                    .collect();
                entries.extend(
                    remove_users
                        .into_iter()
                        .map(|u| json!({"userId": u, "action": "remove"})),
                );
                map.insert("users".into(), Value::Array(entries));
            }
            let body = BrowserResource::new(JsonValue::new(body_val));
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let updated = browser
                .user_groups()
                .update(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Group",
                &format!("Updated user group {id}"),
                &updated,
            )
        }
        BrowserCoreOp::UserGroupsDelete { id, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete browser user group {id}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .user_groups()
                .delete(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Group Deleted",
                &id,
                res.as_value(),
            )
        }
        BrowserCoreOp::UserGroupsMembers { id, query } => {
            let opts = read_options()?;
            let page = browser
                .user_groups()
                .list_members(&id, &query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Group Members",
                &format!("Members of group {id}"),
                &page.data,
                USER_COLUMNS,
            )
        }

        // ---- 3. Devices ----
        BrowserCoreOp::DevicesList(q) => {
            let opts = read_options()?;
            let page =
                browser.devices().list(&q, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Devices",
                "Managed browser devices",
                &page.data,
                DEVICE_COLUMNS,
            )
        }
        BrowserCoreOp::DevicesGet { id } => {
            let opts = read_options()?;
            let dev =
                browser.devices().get(&id, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Device",
                &id,
                &dev,
            )
        }
        BrowserCoreOp::DevicesArchive { ids, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Archive {} browser device(s)?", ids.len()),
                )?
            {
                return Ok(());
            }
            let req = DeviceIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .devices()
                .archive(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Archive Devices",
                "Devices archived",
                res.as_value(),
            )
        }
        BrowserCoreOp::DevicesDelete { ids, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete {} browser device(s)?", ids.len()),
                )?
            {
                return Ok(());
            }
            let req = DeviceIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .devices()
                .delete(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Delete Devices",
                "Devices deleted",
                res.as_value(),
            )
        }
        BrowserCoreOp::DevicesForceReauth { ids } => {
            let req = DeviceIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .devices()
                .force_reauth(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Force Re-Auth Devices",
                "Device force re-authentication",
                res.as_value(),
            )
        }
        BrowserCoreOp::DevicesRestore { ids } => {
            let req = DeviceIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .devices()
                .restore(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Restore Devices",
                "Devices restored",
                res.as_value(),
            )
        }
        BrowserCoreOp::DevicesResume { ids } => {
            let req = DeviceIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .devices()
                .resume(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Resume Devices",
                "Devices resumed",
                res.as_value(),
            )
        }
        BrowserCoreOp::DevicesSuspend { ids } => {
            let req = DeviceIdsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .devices()
                .suspend(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Suspend Devices",
                "Devices suspended",
                res.as_value(),
            )
        }

        // ---- 4. Device Groups ----
        BrowserCoreOp::DeviceGroupsList(q) => {
            let opts = read_options()?;
            let page = browser
                .device_groups()
                .list(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Device Groups",
                "Browser device groups",
                &page.data,
                GROUP_COLUMNS,
            )
        }
        BrowserCoreOp::DeviceGroupsGet { id, version } => {
            let opts = read_options()?;
            let dg = browser
                .device_groups()
                .get(&id, version.as_ref(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Device Group",
                &id,
                &dg,
            )
        }
        BrowserCoreOp::DeviceGroupsCreate {
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = browser
                .device_groups()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Device Group",
                "Created device group",
                &created,
            )
        }
        BrowserCoreOp::DeviceGroupsUpdate {
            id,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let updated = browser
                .device_groups()
                .update(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Device Group",
                &format!("Updated device group {id}"),
                &updated,
            )
        }
        BrowserCoreOp::DeviceGroupsPatch {
            id,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let patched = browser
                .device_groups()
                .patch(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Device Group",
                &format!("Patched device group {id}"),
                &patched,
            )
        }
        BrowserCoreOp::DeviceGroupsDelete { id, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete browser device group {id}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .device_groups()
                .delete(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "browser device group",
                &id,
                None,
            );
            Ok(())
        }

        // ---- 5. Applications ----
        BrowserCoreOp::AppsList { by_type, query } => {
            let opts = read_options()?;
            let page = match by_type {
                Some(t) => browser
                    .applications()
                    .list_by_type(&t, &query, Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?,
                None => browser
                    .applications()
                    .list(&query, Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?,
            };
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Applications",
                "Managed browser applications",
                &page.data,
                APP_COLUMNS,
            )
        }
        BrowserCoreOp::AppsGet {
            id,
            app_type,
            version,
        } => {
            let opts = read_options()?;
            let app = match app_type {
                Some(t) => browser
                    .applications()
                    .get_by_type(&t, &id, version.as_ref(), Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?,
                None => browser
                    .applications()
                    .get(&id, version.as_ref(), Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?,
            };
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application",
                &id,
                &app,
            )
        }
        BrowserCoreOp::AppsCreate {
            app_type,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .applications()
                .create(&app_type, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                &format!("browser application ({})", app_type.as_str()),
                None,
            )
        }
        BrowserCoreOp::AppsPatch {
            id,
            app_type,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .applications()
                .patch_by_type(&app_type, &id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Patched",
                &format!("browser application ({})", app_type.as_str()),
                Some(&id),
            )
        }
        BrowserCoreOp::AppsDelete {
            id,
            app_type,
            force,
        } => {
            if !force && !wc::confirm(invocation, &format!("Delete browser application {id}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            match app_type {
                Some(t) => browser
                    .applications()
                    .delete_by_type(&t, &id, Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                    })?,
                None => browser
                    .applications()
                    .delete(&id, Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                    })?,
            }
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "browser application",
                &id,
                None,
            );
            Ok(())
        }
        BrowserCoreOp::AppsBulkCreate { app_type, file } => {
            let doc = read_document(&file)?;
            let body = BrowserResource::new(JsonValue::new(doc));
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .applications()
                .bulk_create(&app_type, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Bulk-created",
                &format!("browser applications ({})", app_type.as_str()),
                None,
            )
        }
        BrowserCoreOp::AppsBulkDelete { ids, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Bulk-delete {} browser application(s)?", ids.len()),
                )?
            {
                return Ok(());
            }
            let req = BulkDeleteApplicationsRequest::new(ids);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .applications()
                .bulk_delete(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Bulk-deleted",
                "browser applications",
                None,
            )
        }
        BrowserCoreOp::AppsCategories => {
            let opts = read_options()?;
            let cats = browser
                .applications()
                .categories(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Categories",
                "Available categories",
                &cats,
            )
        }
        BrowserCoreOp::AppsPluginsList => {
            let opts = read_options()?;
            let res = browser
                .applications()
                .list_plugins(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Plugins",
                "Available plugins",
                res.as_value(),
            )
        }
        BrowserCoreOp::AppsPluginsGet { id } => {
            let opts = read_options()?;
            let res = browser
                .applications()
                .get_app_plugins(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Plugins",
                &format!("Application {id}"),
                res.as_value(),
            )
        }
        BrowserCoreOp::AppsPluginsCreate { id, overrides } => {
            let body = build_object_resource(&overrides, None, None)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .applications()
                .create_app_plugins(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Plugins",
                &format!("Created plugins on application {id}"),
                res.as_value(),
            )
        }
        BrowserCoreOp::AppsPluginsUpdate { id, overrides } => {
            let body = build_object_resource(&overrides, None, None)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .applications()
                .update_app_plugins(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Plugins",
                &format!("Updated plugins on application {id}"),
                res.as_value(),
            )
        }
        BrowserCoreOp::AppsPluginsDelete { id, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete plugins from browser application {id}?"),
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .applications()
                .delete_app_plugins(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Plugins Deleted",
                &id,
                res.as_value(),
            )
        }

        // ---- 6. Application Groups ----
        BrowserCoreOp::AppGroupsList(q) => {
            let opts = read_options()?;
            let page = browser
                .application_groups()
                .list(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Groups",
                "Browser application groups",
                &page.data,
                GROUP_COLUMNS,
            )
        }
        BrowserCoreOp::AppGroupsGet { id, version } => {
            let opts = read_options()?;
            let item = browser
                .application_groups()
                .get(&id, version.as_ref(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Group",
                &id,
                &item,
            )
        }
        BrowserCoreOp::AppGroupsCreate {
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .application_groups()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "browser application group",
                None,
            )
        }
        BrowserCoreOp::AppGroupsPatch {
            id,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .application_groups()
                .patch(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Patched",
                "browser application group",
                Some(&id),
            )
        }
        BrowserCoreOp::AppGroupsDelete { id, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete browser application group {id}?"),
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .application_groups()
                .delete(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "browser application group",
                &id,
                None,
            );
            Ok(())
        }

        // ---- 7. Application Tags ----
        BrowserCoreOp::AppTagsList(q) => {
            let opts = read_options()?;
            let page = browser
                .application_tags()
                .list(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Tags",
                "Browser application tags",
                &page.data,
                GROUP_COLUMNS,
            )
        }
        BrowserCoreOp::AppTagsGet { id, version } => {
            let opts = read_options()?;
            let item = browser
                .application_tags()
                .get(&id, version.as_ref(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Application Tag",
                &id,
                &item,
            )
        }
        BrowserCoreOp::AppTagsCreate {
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .application_tags()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "browser application tag",
                None,
            )
        }
        BrowserCoreOp::AppTagsUpdate {
            id,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .application_tags()
                .update(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "browser application tag",
                Some(&id),
            )
        }
        BrowserCoreOp::AppTagsDelete { id, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete browser application tag {id}?"))?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .application_tags()
                .delete(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "browser application tag",
                &id,
                None,
            );
            Ok(())
        }
        BrowserCoreOp::AppTagsBulkUpdate { overrides } => {
            let body = build_object_resource(&overrides, None, None)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .application_tags()
                .bulk_update(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Bulk-updated",
                "browser application tags",
                None,
            )
        }

        // ---- 8. Assets ----
        BrowserCoreOp::AssetsUpload {
            kind,
            file,
            content_type,
        } => {
            let raw_bytes = crate::files::read_bytes(file.as_os_str(), MAX_ASSET_BYTES)?;
            let filename = file
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| CliError::usage("Invalid --file: filename must be valid UTF-8"))?;
            let mut bin = BinaryFile::new(raw_bytes)
                .and_then(|b| b.with_filename(filename))
                .map_err(|_| CliError::usage("Invalid upload file or filename"))?;
            if let Some(ct) = content_type {
                bin = bin
                    .with_content_type(ct)
                    .map_err(|_| CliError::usage("Invalid --content-type MIME type"))?;
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let uploaded = match kind {
                AssetKind::BackgroundImage => {
                    browser
                        .assets()
                        .upload_background_image(&bin, Some(&opts))
                        .await
                }
                AssetKind::BrowserIcon => {
                    browser
                        .assets()
                        .upload_browser_icon(&bin, Some(&opts))
                        .await
                }
                AssetKind::CompanyLogo => {
                    browser
                        .assets()
                        .upload_company_logo(&bin, Some(&opts))
                        .await
                }
                AssetKind::Eula => browser.assets().upload_eula(&bin, Some(&opts)).await,
                AssetKind::PacFile => browser.assets().upload_pac_file(&bin, Some(&opts)).await,
                AssetKind::WebAppIcon => {
                    browser
                        .assets()
                        .upload_web_app_icon(&bin, Some(&opts))
                        .await
                }
            }
            .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            let mut value = serde_json::to_value(&uploaded).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize asset upload response")
            })?;
            if let Some(asset_id) = uploaded.asset_id() {
                if let Value::Object(ref mut map) = value {
                    map.entry("assetId".to_owned())
                        .or_insert_with(|| Value::String(asset_id.to_owned()));
                }
                if format != Format::Json {
                    invocation.output.success(&format!(
                        "Uploaded {} (asset ID: {})",
                        kind.label(),
                        terminal_safe(asset_id)
                    ));
                }
            }
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Asset Upload",
                kind.label(),
                &value,
            )
        }

        // ---- 9. User Requests ----
        BrowserCoreOp::UserRequestsList(q) => {
            let opts = read_options()?;
            let page = browser
                .user_requests()
                .list(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Requests",
                "End-user access requests",
                &page.data,
                REQUEST_COLUMNS,
            )
        }
        BrowserCoreOp::UserRequestsGet { id } => {
            let opts = read_options()?;
            let item = browser
                .user_requests()
                .get(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Request",
                &id,
                &item,
            )
        }
        BrowserCoreOp::UserRequestsAction {
            id,
            action,
            comment,
            bypass_timeframe,
            reason,
            bypass_app_scope,
        } => {
            let mut req = UserRequestActionRequest::new(action);
            if let Some(c) = comment {
                req = req.with_admin_comment(c);
            }
            if let Some(tf) = bypass_timeframe {
                req = req.with_admin_bypass_timeframe(tf);
            }
            if let Some(r) = reason {
                req = req.with_reason(r);
            }
            if let Some(scope) = bypass_app_scope {
                req.extensions.insert(
                    "adminBypassApplicationScope".into(),
                    JsonValue::new(Value::String(scope)),
                );
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .user_requests()
                .action(&id, &req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Request Action",
                &id,
                res.as_value(),
            )
        }
        BrowserCoreOp::UserRequestsRevoke {
            id,
            comment,
            overrides,
        } => {
            let mut body_val = build_object_resource(&overrides, None, None)?
                .as_value()
                .clone();
            if let Some(c) = comment
                && let Some(map) = body_val.as_object_mut()
            {
                map.insert("revokerComment".into(), Value::String(c));
            }
            let body = BrowserResource::new(JsonValue::new(body_val));
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .user_requests()
                .revoke(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — User Request Revoked",
                &id,
                res.as_value(),
            )
        }

        // ---- 10. Evidences ----
        BrowserCoreOp::EvidencesRecordingsList(q) => {
            let opts = read_options()?;
            let page = browser
                .evidences()
                .list_recordings(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = page.data.iter().map(|r| r.as_value().clone()).collect();
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Session Recordings",
                "Recorded browser sessions",
                &items,
                EVIDENCE_COLUMNS,
            )
        }
        BrowserCoreOp::EvidencesRecordingsDownload { session_id } => {
            let opts = read_options()?;
            let res = browser
                .evidences()
                .download_recording(&session_id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Recording Download",
                &session_id,
                res.as_value(),
            )
        }
        BrowserCoreOp::EvidencesScreenshotsList(q) => {
            let opts = read_options()?;
            let page = browser
                .evidences()
                .list_screenshots(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = page.data.iter().map(|r| r.as_value().clone()).collect();
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Screenshots",
                "Captured browser screenshots",
                &items,
                EVIDENCE_COLUMNS,
            )
        }
        BrowserCoreOp::EvidencesScreenshotsDownload { event_id } => {
            let opts = read_options()?;
            let res = browser
                .evidences()
                .download_screenshot(&event_id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Screenshot Download",
                &event_id,
                res.as_value(),
            )
        }

        // ---- 11. Integrations ----
        BrowserCoreOp::CloudStorageList => {
            let opts = read_options()?;
            let list = browser
                .integrations()
                .list_cloud_storage(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut items: Vec<Value> = list
                .providers
                .iter()
                .map(|p| p.as_value().clone())
                .collect();
            for item in &mut items {
                register_and_redact_integration_secrets(item, &invocation.secrets, true);
                scrub_value(item, &invocation.secrets);
            }
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Cloud Storage Integrations",
                "Configured cloud-storage providers",
                &items,
                PROVIDER_COLUMNS,
            )
        }
        BrowserCoreOp::CloudStorageGet { id } => {
            let opts = read_options()?;
            let res = browser
                .integrations()
                .get_cloud_storage(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut val = res.as_value().clone();
            register_and_redact_integration_secrets(&mut val, &invocation.secrets, true);
            scrub_value(&mut val, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Cloud Storage Integration",
                &id,
                &val,
            )
        }
        BrowserCoreOp::CloudStorageCreate {
            client_secret_stdin,
            service_account_key_file,
            overrides,
        } => {
            let body = build_cloud_storage_body(
                invocation,
                &overrides,
                client_secret_stdin,
                service_account_key_file.as_ref(),
            )?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .integrations()
                .create_cloud_storage(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            let mut val = res.as_value().clone();
            register_and_redact_integration_secrets(&mut val, &invocation.secrets, true);
            scrub_value(&mut val, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Cloud Storage Integration",
                "Created cloud-storage integration",
                &val,
            )
        }
        BrowserCoreOp::CloudStorageUpdate {
            id,
            client_secret_stdin,
            service_account_key_file,
            overrides,
        } => {
            let body = build_cloud_storage_body(
                invocation,
                &overrides,
                client_secret_stdin,
                service_account_key_file.as_ref(),
            )?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .integrations()
                .update_cloud_storage(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            let mut val = res.as_value().clone();
            register_and_redact_integration_secrets(&mut val, &invocation.secrets, true);
            scrub_value(&mut val, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Cloud Storage Integration",
                &format!("Updated cloud-storage integration {id}"),
                &val,
            )
        }
        BrowserCoreOp::CloudStorageDelete { id, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete cloud-storage integration {id}?"),
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .integrations()
                .delete_cloud_storage(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "cloud-storage integration",
                &id,
                None,
            );
            Ok(())
        }
        BrowserCoreOp::IdpSyncList => {
            let opts = read_options()?;
            let list = browser
                .integrations()
                .list_idp_application_sync(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut items: Vec<Value> = list
                .providers
                .iter()
                .map(|p| p.as_value().clone())
                .collect();
            for item in &mut items {
                register_and_redact_integration_secrets(item, &invocation.secrets, true);
                scrub_value(item, &invocation.secrets);
            }
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access Browser — IdP Application Sync",
                "Configured IdP application-sync providers",
                &items,
                PROVIDER_COLUMNS,
            )
        }
        BrowserCoreOp::IdpSyncGet { id } => {
            let opts = read_options()?;
            let res = browser
                .integrations()
                .get_idp_application_sync(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut val = res.as_value().clone();
            register_and_redact_integration_secrets(&mut val, &invocation.secrets, true);
            scrub_value(&mut val, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — IdP Application Sync",
                &id,
                &val,
            )
        }

        // ---- 12. Configuration ----
        BrowserCoreOp::ConfigPendingChanges(q) => {
            let opts = read_options()?;
            let page = browser
                .configuration()
                .pending_changes(&q, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            match format {
                Format::Json => {
                    let val = serde_json::to_value(&page).map_err(|_| {
                        CliError::operational("AISEC_SDK_ERROR:Could not serialize pending changes")
                    })?;
                    invocation.output.json(&val)
                }
                Format::Pretty | Format::Table => {
                    let items: Vec<Value> =
                        page.data.iter().map(|j| j.as_value().clone()).collect();
                    render_json_list(
                        &mut invocation.output,
                        format,
                        "Prisma Access Browser — Pending Draft Changes",
                        "Unpublished configuration changes",
                        &items,
                        PENDING_COLUMNS,
                    )
                }
            }
        }
        BrowserCoreOp::ConfigPublish {
            description,
            draft_update_time,
            force,
        } => {
            if !force
                && !wc::confirm(
                    invocation,
                    "Publish all Prisma Access Browser draft changes to active configuration?",
                )?
            {
                return Ok(());
            }
            let mut req = PublishDraftRequest::new();
            if let Some(d) = description {
                req = req.with_description(d);
            }
            if let Some(t) = draft_update_time {
                req = req.with_draft_update_time(t);
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            browser
                .configuration()
                .publish(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Published",
                "Prisma Access Browser draft configuration",
                None,
            )
        }
        BrowserCoreOp::ConfigPartialPublish {
            entity_ids,
            description,
            force,
        } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!(
                        "Publish {} selected Prisma Access Browser draft entity(ies)?",
                        entity_ids.len()
                    ),
                )?
            {
                return Ok(());
            }
            let mut req = PartialPublishDraftRequest::new(entity_ids);
            if let Some(d) = description {
                req = req.with_description(d);
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .configuration()
                .partial_publish(&req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Partial Publish",
                "Published selected draft entities",
                res.as_value(),
            )
        }
        BrowserCoreOp::ConfigDiscard { force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    "Discard ALL unpublished Prisma Access Browser draft changes?",
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = browser
                .configuration()
                .discard(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access Browser — Draft Discarded",
                "Discarded all draft changes",
                res.as_value(),
            )
        }
        BrowserCoreOp::ConfigExportTerraform { query, output_file } => {
            let opts = read_options()?;
            let hcl = browser
                .configuration()
                .export_to_terraform(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            if let Some(path) = output_file {
                crate::files::publish_new(&path, hcl.as_bytes(), "--output-file")?;
                let shown = crate::files::shown(path.as_os_str());
                let receipt = json!({
                    "exported": true,
                    "bytes": hcl.len(),
                    "path": shown,
                });
                if format != Format::Json {
                    invocation.output.success(&format!(
                        "Exported Terraform import blocks ({} bytes) to {shown}",
                        hcl.len()
                    ));
                }
                render_json_item(
                    &mut invocation.output,
                    format,
                    "Prisma Access Browser — Terraform Export",
                    &shown,
                    &receipt,
                )
            } else {
                match format {
                    Format::Json => invocation.output.json(&json!({"terraform": hcl})),
                    Format::Pretty | Format::Table => {
                        invocation.output.data(&hcl);
                        Ok(())
                    }
                }
            }
        }
    }
}
