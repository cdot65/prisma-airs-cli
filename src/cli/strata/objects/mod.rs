//! CLI definitions for `airs strata objects` (all 19 configuration object services,
//! `docs/STRATA_CLI_DESIGN.md` §6).

mod app_objs;
mod network_objs;
mod profile_objs;

pub use app_objs::*;
pub use network_objs::*;
pub use profile_objs::*;

use crate::cli::{StrataBackupArgs, StrataLoadArgs};
use crate::strata::container::ContainerArgs;
use crate::strata::list_query::StrataListArgs;
use clap::{Args, Subcommand};

const OBJECTS_EXAMPLES: &str = "Examples:
  $ airs strata objects addresses create --folder Texas --name web-01 --ip-netmask 10.1.1.10/32 --tag prod,web
  $ airs strata objects address-groups update web-servers --folder Texas --add-member web-02 --remove-member web-01
  $ airs strata objects syslog-profiles create --folder Texas --name siem --server name=s1,server=10.1.5.10,transport=TCP,port=514,format=BSD,facility=LOG_USER";

#[derive(Args, Clone)]
#[command(after_help = OBJECTS_EXAMPLES)]
pub struct ObjectsGroup {
    #[command(subcommand)]
    pub command: Option<ObjectsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ObjectsCommand {
    /// Manage address objects (`ip_netmask`, `ip_range`, `ip_wildcard`, `fqdn`)
    #[command(visible_alias = "address")]
    Addresses(AddressesGroup),
    /// Manage static and dynamic address groups
    #[command(visible_alias = "address-group")]
    AddressGroups(AddressGroupsGroup),
    /// Manage custom application objects (`folder` or `snippet` only)
    #[command(visible_alias = "application")]
    Applications(ApplicationsGroup),
    /// Manage application filters (`folder` or `snippet` only)
    #[command(visible_alias = "application-filter")]
    ApplicationFilters(ApplicationFiltersGroup),
    /// Manage application groups
    #[command(visible_alias = "application-group")]
    ApplicationGroups(ApplicationGroupsGroup),
    /// Manage auto-tag actions
    #[command(visible_alias = "auto-tag-action")]
    AutoTagActions(AutoTagActionsGroup),
    /// Manage dynamic user groups
    #[command(visible_alias = "dynamic-user-group")]
    DynamicUserGroups(DynamicUserGroupsGroup),
    /// Manage external dynamic lists (IP, domain, URL, IMSI, IMEI, predefined)
    #[command(visible_aliases = ["external-dynamic-list", "edls", "edl"])]
    ExternalDynamicLists(ExternalDynamicListsGroup),
    /// Manage HIP objects
    #[command(visible_alias = "hip-object")]
    HipObjects(HipObjectsGroup),
    /// Manage HIP profiles
    #[command(visible_alias = "hip-profile")]
    HipProfiles(HipProfilesGroup),
    /// Manage HTTP server profiles
    #[command(visible_aliases = ["http-server-profiles", "http-profile", "http-server-profile"])]
    HttpProfiles(HttpProfilesGroup),
    /// Manage log forwarding profiles
    #[command(visible_alias = "log-forwarding-profile")]
    LogForwardingProfiles(LogForwardingProfilesGroup),
    /// Manage quarantined devices (unscoped, query-addressed by `host_id`)
    #[command(visible_alias = "quarantined-device")]
    QuarantinedDevices(QuarantinedDevicesGroup),
    /// Manage region objects
    #[command(visible_alias = "region")]
    Regions(RegionsGroup),
    /// Manage schedule objects
    #[command(visible_alias = "schedule")]
    Schedules(SchedulesGroup),
    /// Manage TCP/UDP service objects
    #[command(visible_alias = "service")]
    Services(ServicesGroup),
    /// Manage service groups
    #[command(visible_alias = "service-group")]
    ServiceGroups(ServiceGroupsGroup),
    /// Manage syslog server profiles
    #[command(visible_aliases = ["syslog-server-profiles", "syslog-profile", "syslog-server-profile"])]
    SyslogProfiles(SyslogProfilesGroup),
    /// Manage tag objects
    #[command(visible_alias = "tag")]
    Tags(TagsGroup),
}

// ---------------------------------------------------------------------------
// Shared scoped verb argument structs
// ---------------------------------------------------------------------------

#[derive(Args, Clone, Debug)]
pub struct ScopedListArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[command(flatten)]
    pub list: StrataListArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ScopedGetArgs {
    /// Resource name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ScopedDeleteArgs {
    /// Resource name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct ScopedBackupArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[command(flatten)]
    pub backup: StrataBackupArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ScopedLoadArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[command(flatten)]
    pub load: StrataLoadArgs,
}
