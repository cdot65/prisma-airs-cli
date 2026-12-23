//! `airs workflows strata-deploy` (`scm workflows strata-deploy`):
//! declarative multi-step Strata Cloud Manager deployment workflow.
//!
//! Steps:
//! 1. Discover & validate YAML/JSON resource files from `--dir` and/or `--file <resource>=<path>`
//!    in deterministic dependency order (Objects → Identity → Prisma Access → Network → Security).
//! 2. Load each resource collection into Strata Cloud Manager via the typed `scm-sdk` clients
//!    (honoring `--on-conflict error|skip|update`, `--position pre|post`, and container scoping).
//! 3. Optionally push candidate configuration (`--commit`) and wait for the commit job (`--wait`).
//!
//! The Prisma Access tier (Forgejo #11) is not container-scoped: `shared-infrastructure-settings`
//! and `mobile-users-locations` are tenant singletons (one object per file, applied with a
//! read-modify-write that sends no `PUT` when nothing differs), and `auth-settings` is
//! name-addressed in `folder="Mobile Users"`. A bundle holding only these keys needs no
//! `--folder`. Before any write, a live run that deploys `auth-settings` or
//! `mobile-users-locations` reads the Mobile Users enablement status and stops when it is
//! off; it never enables Mobile Users. `--commit` adds `Mobile Users` and the folder the
//! shared infrastructure settings report to the commit folders.
//!
//! Supports offline `--dry-run` (zero API calls, full local YAML + `scm-sdk` schema validation),
//! structured `pretty|table|json` receipts, and actionable `resumeCommands` on partial failure.

use super::{BANNER_SUBTITLE, BANNER_TITLE, StepReceipt, StepStatus, WorkflowStatus};
use crate::cli::WorkflowStrataDeployArgs;
use crate::clients::{SINGLE_REQUEST_BUDGET, StrataClients};
use crate::commands::Invocation;
use crate::commands::strata::network::core::execute_nat_load;
use crate::commands::strata::push::{
    self, JobWait, check_description, command_line, parse_admins, parse_names, program_words,
    push_names, push_option,
};
use crate::commands::strata::singleton::SingletonLoad;
use crate::commands::strata::{
    mobile_auth_settings, mobile_users_bulk, parse_positive_secs, shared_infra,
};
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext, Operation};
use crate::gateway::{views, withhold};
use crate::json::OValue;
use crate::output::{self, Format, terminal_safe};
use crate::render::{pretty, table};
use crate::strata::bulk::{LoadReport, OnConflict, parse_load_items};
use crate::strata::container::{
    ContainerScope, apply_container_to_object, container_label, resolve_container,
    validate_explicit_container,
};
use crate::strata::crud::execute_load;
use crate::strata::rulebase::{execute_rule_load, parse_rulebase};
use crate::strata::{connect, map_error, read_options, strip_id};
use scm::prisma_access::PrismaAccessClient;
use scm::prisma_access::mobile_agent::MOBILE_USERS_FOLDER;
use scm::strata::operations::models::candidate_push::CandidatePushRequestModel;
use scm::strata::{Container, Rulebase, StrataClient};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::path::Path;
use std::time::Duration;

/// Ordered Strata resource kinds supported by `workflows strata-deploy`.
///
/// The discriminant order defines the deterministic dependency load order:
/// leaf objects -> groups -> identity -> Prisma Access settings -> network profiles/interfaces
/// -> tunnels/zones/routers/rules -> security profiles -> security rulebases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeployResource {
    // Tier 1: Leaf objects
    Tags,
    Schedules,
    Regions,
    Addresses,
    Services,
    ExternalDynamicLists,
    Applications,
    ApplicationFilters,
    // Tier 2: Grouping objects
    AddressGroups,
    ServiceGroups,
    ApplicationGroups,
    DynamicUserGroups,
    // Tier 3: Identity profiles
    LdapProfiles,
    RadiusProfiles,
    SamlProfiles,
    TacacsProfiles,
    KerberosProfiles,
    AuthProfiles,
    // Tier 3b: Prisma Access settings (not container-scoped; `auth-settings` follows the
    // authentication profiles it names)
    SharedInfrastructureSettings,
    AuthSettings,
    MobileUsersLocations,
    // Tier 4: Network profiles & routing building blocks
    InterfaceManagementProfiles,
    IkeCryptoProfiles,
    IpsecCryptoProfiles,
    ZoneProtectionProfiles,
    QosProfiles,
    BgpAuthProfiles,
    OspfAuthProfiles,
    BgpAddressFamilyProfiles,
    BgpFilteringProfiles,
    BgpRedistributionProfiles,
    RouteAccessLists,
    RoutePrefixLists,
    BgpRouteMaps,
    BgpRouteMapRedistributions,
    // Tier 5: Network interfaces
    EthernetInterfaces,
    AggregateInterfaces,
    LoopbackInterfaces,
    TunnelInterfaces,
    VlanInterfaces,
    Layer2Subinterfaces,
    Layer3Subinterfaces,
    DhcpInterfaces,
    // Tier 6: Tunnels, zones, proxies, routers, network rules
    IkeGateways,
    IpsecTunnels,
    Zones,
    DnsProxies,
    LogicalRouters,
    QosRules,
    NatRules,
    PbfRules,
    // Tier 7: Security profiles
    AntiSpyware,
    DecryptionProfiles,
    DnsSecurity,
    FileBlocking,
    UrlCategories,
    UrlAccess,
    VulnerabilityProtection,
    WildfireAntivirus,
    // Tier 8: Security rulebases
    SecurityRules,
    DecryptionRules,
    AppOverrideRules,
    AuthRules,
}

impl DeployResource {
    pub fn canonical_slug(self) -> &'static str {
        match self {
            Self::Tags => "tags",
            Self::Schedules => "schedules",
            Self::Regions => "regions",
            Self::Addresses => "addresses",
            Self::Services => "services",
            Self::ExternalDynamicLists => "external-dynamic-lists",
            Self::Applications => "applications",
            Self::ApplicationFilters => "application-filters",
            Self::AddressGroups => "address-groups",
            Self::ServiceGroups => "service-groups",
            Self::ApplicationGroups => "application-groups",
            Self::DynamicUserGroups => "dynamic-user-groups",
            Self::LdapProfiles => "ldap-profiles",
            Self::RadiusProfiles => "radius-profiles",
            Self::SamlProfiles => "saml-profiles",
            Self::TacacsProfiles => "tacacs-profiles",
            Self::KerberosProfiles => "kerberos-profiles",
            Self::AuthProfiles => "auth-profiles",
            Self::SharedInfrastructureSettings => shared_infra::RESOURCE,
            Self::AuthSettings => "auth-settings",
            Self::MobileUsersLocations => "mobile-users-locations",
            Self::InterfaceManagementProfiles => "interface-management-profiles",
            Self::IkeCryptoProfiles => "ike-crypto-profiles",
            Self::IpsecCryptoProfiles => "ipsec-crypto-profiles",
            Self::ZoneProtectionProfiles => "zone-protection-profiles",
            Self::QosProfiles => "qos-profiles",
            Self::BgpAuthProfiles => "bgp-auth-profiles",
            Self::OspfAuthProfiles => "ospf-auth-profiles",
            Self::BgpAddressFamilyProfiles => "bgp-address-family-profiles",
            Self::BgpFilteringProfiles => "bgp-filtering-profiles",
            Self::BgpRedistributionProfiles => "bgp-redistribution-profiles",
            Self::RouteAccessLists => "route-access-lists",
            Self::RoutePrefixLists => "route-prefix-lists",
            Self::BgpRouteMaps => "bgp-route-maps",
            Self::BgpRouteMapRedistributions => "bgp-route-map-redistributions",
            Self::EthernetInterfaces => "ethernet-interfaces",
            Self::AggregateInterfaces => "aggregate-interfaces",
            Self::LoopbackInterfaces => "loopback-interfaces",
            Self::TunnelInterfaces => "tunnel-interfaces",
            Self::VlanInterfaces => "vlan-interfaces",
            Self::Layer2Subinterfaces => "layer2-subinterfaces",
            Self::Layer3Subinterfaces => "layer3-subinterfaces",
            Self::DhcpInterfaces => "dhcp-interfaces",
            Self::IkeGateways => "ike-gateways",
            Self::IpsecTunnels => "ipsec-tunnels",
            Self::Zones => "zones",
            Self::DnsProxies => "dns-proxies",
            Self::LogicalRouters => "logical-routers",
            Self::QosRules => "qos-rules",
            Self::NatRules => "nat-rules",
            Self::PbfRules => "pbf-rules",
            Self::AntiSpyware => "anti-spyware",
            Self::DecryptionProfiles => "decryption-profiles",
            Self::DnsSecurity => "dns-security",
            Self::FileBlocking => "file-blocking",
            Self::UrlCategories => "url-categories",
            Self::UrlAccess => "url-access",
            Self::VulnerabilityProtection => "vulnerability-protection",
            Self::WildfireAntivirus => "wildfire-antivirus",
            Self::SecurityRules => "security-rules",
            Self::DecryptionRules => "decryption-rules",
            Self::AppOverrideRules => "app-override-rules",
            Self::AuthRules => "auth-rules",
        }
    }

    pub fn parse_slug(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase().replace('_', "-");
        match normalized.as_str() {
            "tags" | "tag" => Some(Self::Tags),
            "schedules" | "schedule" => Some(Self::Schedules),
            "regions" | "region" => Some(Self::Regions),
            "addresses" | "address" => Some(Self::Addresses),
            "services" | "service" => Some(Self::Services),
            "external-dynamic-lists" | "edls" | "edl" => Some(Self::ExternalDynamicLists),
            "applications" | "application" => Some(Self::Applications),
            "application-filters" | "application-filter" => Some(Self::ApplicationFilters),
            "address-groups" | "address-group" => Some(Self::AddressGroups),
            "service-groups" | "service-group" => Some(Self::ServiceGroups),
            "application-groups" | "application-group" => Some(Self::ApplicationGroups),
            "dynamic-user-groups" | "dynamic-user-group" => Some(Self::DynamicUserGroups),
            "ldap-profiles" | "ldap-server-profiles" => Some(Self::LdapProfiles),
            "radius-profiles" | "radius-server-profiles" => Some(Self::RadiusProfiles),
            "saml-profiles" | "saml-server-profiles" => Some(Self::SamlProfiles),
            "tacacs-profiles" | "tacacs-server-profiles" => Some(Self::TacacsProfiles),
            "kerberos-profiles" | "kerberos-server-profiles" => Some(Self::KerberosProfiles),
            "auth-profiles" | "authentication-profiles" => Some(Self::AuthProfiles),
            "shared-infrastructure-settings"
            | "shared-infrastructure"
            | "shared-infra"
            | "shared-infrastructure-setting" => Some(Self::SharedInfrastructureSettings),
            "auth-settings"
            | "authentication-settings"
            | "auth-setting"
            | "authentication-setting" => Some(Self::AuthSettings),
            "mobile-users-locations" | "locations" | "location" => Some(Self::MobileUsersLocations),
            "interface-management-profiles" => Some(Self::InterfaceManagementProfiles),
            "ike-crypto-profiles" => Some(Self::IkeCryptoProfiles),
            "ipsec-crypto-profiles" => Some(Self::IpsecCryptoProfiles),
            "zone-protection-profiles" => Some(Self::ZoneProtectionProfiles),
            "qos-profiles" => Some(Self::QosProfiles),
            "bgp-auth-profiles" => Some(Self::BgpAuthProfiles),
            "ospf-auth-profiles" => Some(Self::OspfAuthProfiles),
            "bgp-address-family-profiles" => Some(Self::BgpAddressFamilyProfiles),
            "bgp-filtering-profiles" => Some(Self::BgpFilteringProfiles),
            "bgp-redistribution-profiles" => Some(Self::BgpRedistributionProfiles),
            "route-access-lists" => Some(Self::RouteAccessLists),
            "route-prefix-lists" => Some(Self::RoutePrefixLists),
            "bgp-route-maps" => Some(Self::BgpRouteMaps),
            "bgp-route-map-redistributions" => Some(Self::BgpRouteMapRedistributions),
            "ethernet-interfaces" => Some(Self::EthernetInterfaces),
            "aggregate-interfaces" => Some(Self::AggregateInterfaces),
            "loopback-interfaces" => Some(Self::LoopbackInterfaces),
            "tunnel-interfaces" => Some(Self::TunnelInterfaces),
            "vlan-interfaces" => Some(Self::VlanInterfaces),
            "layer2-subinterfaces" => Some(Self::Layer2Subinterfaces),
            "layer3-subinterfaces" => Some(Self::Layer3Subinterfaces),
            "dhcp-interfaces" => Some(Self::DhcpInterfaces),
            "ike-gateways" => Some(Self::IkeGateways),
            "ipsec-tunnels" => Some(Self::IpsecTunnels),
            "zones" | "security-zones" => Some(Self::Zones),
            "dns-proxies" => Some(Self::DnsProxies),
            "logical-routers" => Some(Self::LogicalRouters),
            "qos-rules" | "qos-policy-rules" => Some(Self::QosRules),
            "nat-rules" => Some(Self::NatRules),
            "pbf-rules" => Some(Self::PbfRules),
            "anti-spyware" | "anti-spyware-profiles" => Some(Self::AntiSpyware),
            "decryption-profiles" => Some(Self::DecryptionProfiles),
            "dns-security" | "dns-security-profiles" => Some(Self::DnsSecurity),
            "file-blocking" | "file-blocking-profiles" => Some(Self::FileBlocking),
            "url-categories" => Some(Self::UrlCategories),
            "url-access" | "url-access-profiles" => Some(Self::UrlAccess),
            "vulnerability-protection" | "vulnerability-protection-profiles" => {
                Some(Self::VulnerabilityProtection)
            }
            "wildfire-antivirus" | "wildfire-anti-virus-profiles" => Some(Self::WildfireAntivirus),
            "security-rules" | "rules" => Some(Self::SecurityRules),
            "decryption-rules" => Some(Self::DecryptionRules),
            "app-override-rules" => Some(Self::AppOverrideRules),
            "auth-rules" | "authentication-rules" => Some(Self::AuthRules),
            _ => None,
        }
    }

    /// A Prisma Access tier key: not scoped by `--folder`/`--snippet`/`--device`.
    pub fn is_prisma_access(self) -> bool {
        matches!(
            self,
            Self::SharedInfrastructureSettings | Self::AuthSettings | Self::MobileUsersLocations
        )
    }

    /// A key that needs GlobalProtect Mobile Users enabled (folder `Mobile Users`).
    pub fn needs_mobile_users(self) -> bool {
        matches!(self, Self::AuthSettings | Self::MobileUsersLocations)
    }

    fn wrapper_key(self) -> String {
        match self {
            Self::SharedInfrastructureSettings => shared_infra::WRAPPER.to_owned(),
            Self::AuthSettings => mobile_auth_settings::WRAPPER.to_owned(),
            Self::MobileUsersLocations => mobile_users_bulk::WRAPPER.to_owned(),
            Self::AntiSpyware => "anti_spyware_profiles".to_owned(),
            Self::DnsSecurity => "dns_security_profiles".to_owned(),
            Self::FileBlocking => "file_blocking_profiles".to_owned(),
            Self::UrlAccess => "url_access_profiles".to_owned(),
            Self::VulnerabilityProtection => "vulnerability_protection_profiles".to_owned(),
            Self::WildfireAntivirus => "wildfire_antivirus_profiles".to_owned(),
            _ => self.canonical_slug().replace('-', "_"),
        }
    }
}

/// One scheduled resource file in a `strata-deploy` run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploySource {
    pub resource: DeployResource,
    pub path: String,
}

/// Validated offline plan for `airs workflows strata-deploy`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrataDeployPlan {
    pub dir: Option<String>,
    pub explicit_files: Vec<DeploySource>,
    pub container: Option<Container>,
    pub position: Rulebase,
    pub on_conflict: OnConflict,
    pub commit: bool,
    pub commit_folders: Vec<String>,
    pub description: String,
    pub admins: Vec<String>,
    pub wait: bool,
    pub timeout: Duration,
    pub poll_interval: Duration,
    pub dry_run: bool,
    pub format: Option<Format>,
}

impl StrataDeployPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        if self.dry_run {
            InterruptContext::NoDataWritten
        } else {
            InterruptContext::NothingChanged
        }
    }

    pub fn debug_policy(&self) -> DebugPolicy {
        if self.dry_run {
            DebugPolicy::None
        } else {
            DebugPolicy::Log
        }
    }
}

/// `--timeout` / `--poll-interval` defaults when `--wait` is set; `airs strata commit` has
/// the same ones, so a resume that pushes names only the values that differ.
const DEFAULT_WAIT_TIMEOUT_SECS: u64 = 300;
const DEFAULT_POLL_INTERVAL_SECS: u64 = 5;

/// Validate all CLI flags locally before reading tenant config or touching the network (exit 2).
pub fn plan(
    args: &WorkflowStrataDeployArgs,
    format: Option<Format>,
) -> Result<StrataDeployPlan, CliError> {
    if args.dir.is_none() && args.file.is_empty() {
        return Err(CliError::usage(
            "Specify --dir <path> and/or at least one --file <resource>=<path>",
        ));
    }
    if args.wait && !args.commit {
        return Err(CliError::usage("--wait requires --commit"));
    }
    if (args.timeout.is_some() || args.poll_interval.is_some()) && !args.wait {
        return Err(CliError::usage(
            "--timeout and --poll-interval require --wait",
        ));
    }
    if !args.commit && (!args.commit_folder.is_empty() || !args.admin.is_empty()) {
        return Err(CliError::usage(
            "--commit-folder and --admin require --commit",
        ));
    }

    let container =
        validate_explicit_container(&args.container, ContainerScope::FolderSnippetDevice)?;
    let position = parse_rulebase(args.position.as_deref())?;
    let on_conflict = OnConflict::parse(args.on_conflict.as_deref())?;
    let timeout = parse_positive_secs(
        "--timeout",
        args.timeout.as_deref(),
        DEFAULT_WAIT_TIMEOUT_SECS,
    )?;
    let poll_interval = parse_positive_secs(
        "--poll-interval",
        args.poll_interval.as_deref(),
        DEFAULT_POLL_INTERVAL_SECS,
    )?;

    let mut explicit_files = Vec::with_capacity(args.file.len());
    for raw in &args.file {
        let Some((res_raw, path)) = raw.split_once('=') else {
            return Err(CliError::usage(format!(
                "Invalid --file '{raw}': expected <resource>=<path> (e.g. addresses=addrs.yaml)"
            )));
        };
        if path.trim().is_empty() {
            return Err(CliError::usage(format!(
                "Invalid --file '{raw}': file path cannot be empty"
            )));
        }
        // Each source is read twice (validation, then the load), and stdin only once.
        if path == "-" {
            return Err(CliError::usage(format!(
                "Invalid --file '{raw}': strata-deploy cannot read stdin; give a file path"
            )));
        }
        let Some(resource) = DeployResource::parse_slug(res_raw) else {
            return Err(CliError::usage(format!(
                "Unsupported --file resource '{res_raw}' for strata-deploy"
            )));
        };
        explicit_files.push(DeploySource {
            resource,
            path: path.to_owned(),
        });
    }

    let commit_folders = parse_names(&args.commit_folder);
    if commit_folders
        .iter()
        .any(|f| f.chars().any(char::is_control))
    {
        return Err(CliError::usage(
            "Invalid --commit-folder: folder names cannot contain control characters",
        ));
    }
    let admins = parse_admins(&args.admin)?;
    let description = args
        .description
        .clone()
        .unwrap_or_else(|| "Strata deploy workflow".to_owned());
    if args.commit {
        check_description(&description)?;
    }

    Ok(StrataDeployPlan {
        dir: args.dir.clone(),
        explicit_files,
        container,
        position,
        on_conflict,
        commit: args.commit,
        commit_folders,
        description,
        admins,
        wait: args.wait,
        timeout,
        poll_interval,
        dry_run: args.dry_run,
        format,
    })
}

/// Discover files from `--dir` + `--file` and sort into deterministic dependency order.
fn resolve_sources(plan: &StrataDeployPlan) -> Result<Vec<DeploySource>, CliError> {
    let mut sources = Vec::new();
    if let Some(ref dir) = plan.dir {
        let dir_path = Path::new(dir);
        let entries = std::fs::read_dir(dir_path)
            .map_err(|err| CliError::usage(format!("Could not read --dir '{dir}': {err}")))?;
        for entry in entries {
            let entry = entry.map_err(|err| {
                CliError::usage(format!("Could not read entry in --dir '{dir}': {err}"))
            })?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !matches!(ext.to_ascii_lowercase().as_str(), "yaml" | "yml" | "json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some(resource) = DeployResource::parse_slug(stem) else {
                return Err(CliError::usage(format!(
                    "Unrecognized Strata resource file '{}' in --dir '{dir}' (filename stem '{stem}' does not match a supported resource slug)",
                    path.display()
                )));
            };
            sources.push(DeploySource {
                resource,
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    sources.extend(plan.explicit_files.iter().cloned());
    if sources.is_empty() {
        return Err(CliError::usage(
            "No Strata YAML/JSON resource files found to deploy",
        ));
    }
    sources.sort_by(|a, b| {
        a.resource
            .cmp(&b.resource)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(sources)
}

/// Validate every resource item locally against its exact `scm-sdk` CreateModel schema (the
/// Prisma Access singletons: one object checked like their `load`). Returns the item count
/// and, for a singleton, the warning that names the file keys it leaves out.
fn validate_source_offline(
    source: &DeploySource,
    container: Option<&Container>,
    tenant: Option<&str>,
) -> Result<(usize, Option<String>), CliError> {
    match source.resource {
        DeployResource::SharedInfrastructureSettings => {
            let (_, ignored) = shared_infra::read_load_file(&source.path)?;
            return Ok((1, shared_infra::ignored_warning(&source.path, &ignored)));
        }
        DeployResource::MobileUsersLocations => {
            let (region, ignored) = mobile_users_bulk::read_load_file(&source.path)?;
            // A bundle has no `--force` or prompt, so it never deselects every location.
            if mobile_users_bulk::leaves_no_location_selected(&region) {
                let mut load = program_words(tenant);
                load.extend(
                    ["strata", "mobile-agent", "locations", "load", "--file"].map(str::to_owned),
                );
                load.push(source.path.clone());
                return Err(CliError::usage(format!(
                    "{}: this file leaves no Mobile Users location selected, which strata-deploy does not do; run `{}` (it asks for confirmation) instead",
                    source.path,
                    command_line(&load)
                )));
            }
            return Ok((
                1,
                mobile_users_bulk::ignored_warning(&source.path, &ignored),
            ));
        }
        _ => {}
    }
    let items = parse_load_items(&source.path, &source.resource.wrapper_key())?;
    for (idx, mut item) in items.iter().cloned().enumerate() {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                CliError::usage(format!(
                    "{}: item #{idx} for {} is missing a non-empty 'name'",
                    source.path,
                    source.resource.canonical_slug()
                ))
            })?;
        if source.resource == DeployResource::AuthSettings {
            // Authentication settings live in `Mobile Users`; any other folder is refused.
            if item
                .get("folder")
                .is_some_and(|folder| folder.as_str() != Some(MOBILE_USERS_FOLDER))
            {
                return Err(CliError::usage(format!(
                    "{}: auth-settings '{name}' must be in folder '{MOBILE_USERS_FOLDER}' (leave folder out)",
                    source.path
                )));
            }
        } else if let Some(c) = container {
            apply_container_to_object(&mut item, c);
        }
        strip_id(&mut item);
        validate_create_schema(source.resource, &item).map_err(|err| {
            CliError::usage(format!(
                "{}: invalid {} payload for '{name}': {err}",
                source.path,
                source.resource.canonical_slug()
            ))
        })?;
    }
    Ok((items.len(), None))
}

fn check_model<T: DeserializeOwned>(item: &Map<String, Value>) -> Result<(), serde_json::Error> {
    let _: T = serde_json::from_value(Value::Object(item.clone()))?;
    Ok(())
}

fn validate_create_schema(
    resource: DeployResource,
    item: &Map<String, Value>,
) -> Result<(), serde_json::Error> {
    use scm::prisma_access::deployment::models as depm;
    use scm::prisma_access::mobile_agent::models as mam;
    use scm::strata::identity::models as idm;
    use scm::strata::network::models as netm;
    use scm::strata::objects::models as objm;
    use scm::strata::security::models as secm;

    match resource {
        DeployResource::Tags => check_model::<objm::tag::TagCreateModel>(item),
        DeployResource::Schedules => check_model::<objm::schedules::ScheduleCreateModel>(item),
        DeployResource::Regions => check_model::<objm::regions::RegionCreateModel>(item),
        DeployResource::Addresses => check_model::<objm::address::AddressCreateModel>(item),
        DeployResource::Services => check_model::<objm::service::ServiceCreateModel>(item),
        DeployResource::ExternalDynamicLists => {
            check_model::<objm::external_dynamic_lists::ExternalDynamicListsCreateModel>(item)
        }
        DeployResource::Applications => {
            check_model::<objm::application::ApplicationCreateModel>(item)
        }
        DeployResource::ApplicationFilters => {
            check_model::<objm::application_filters::ApplicationFiltersCreateModel>(item)
        }
        DeployResource::AddressGroups => {
            check_model::<objm::address_group::AddressGroupCreateModel>(item)
        }
        DeployResource::ServiceGroups => {
            check_model::<objm::service_group::ServiceGroupCreateModel>(item)
        }
        DeployResource::ApplicationGroups => {
            check_model::<objm::application_group::ApplicationGroupCreateModel>(item)
        }
        DeployResource::DynamicUserGroups => {
            check_model::<objm::dynamic_user_group::DynamicUserGroupCreateModel>(item)
        }
        DeployResource::LdapProfiles => {
            check_model::<idm::ldap_server_profiles::LdapServerProfileCreateModel>(item)
        }
        DeployResource::RadiusProfiles => {
            check_model::<idm::radius_server_profiles::RadiusServerProfileCreateModel>(item)
        }
        DeployResource::SamlProfiles => {
            check_model::<idm::saml_server_profiles::SamlServerProfileCreateModel>(item)
        }
        DeployResource::TacacsProfiles => {
            check_model::<idm::tacacs_server_profiles::TacacsServerProfileCreateModel>(item)
        }
        DeployResource::KerberosProfiles => {
            check_model::<idm::kerberos_server_profiles::KerberosServerProfileCreateModel>(item)
        }
        DeployResource::AuthProfiles => {
            check_model::<idm::authentication_profiles::AuthenticationProfileCreateModel>(item)
        }
        DeployResource::SharedInfrastructureSettings => check_model::<
            depm::shared_infrastructure_settings::SharedInfrastructureSettingsUpdateModel,
        >(item),
        DeployResource::AuthSettings => {
            check_model::<mam::auth_settings::AuthSettingsCreateModel>(item)
        }
        DeployResource::MobileUsersLocations => {
            check_model::<mam::mobile_users_locations::MobileUsersLocationsModel>(item)
        }
        DeployResource::InterfaceManagementProfiles => check_model::<
            netm::interface_management_profile::InterfaceManagementProfileCreateModel,
        >(item),
        DeployResource::IkeCryptoProfiles => {
            check_model::<netm::ike_crypto_profile::IKECryptoProfileCreateModel>(item)
        }
        DeployResource::IpsecCryptoProfiles => {
            check_model::<netm::ipsec_crypto_profile::IPsecCryptoProfileCreateModel>(item)
        }
        DeployResource::ZoneProtectionProfiles => {
            check_model::<netm::zone_protection_profile::ZoneProtectionProfileCreateModel>(item)
        }
        DeployResource::QosProfiles => {
            check_model::<netm::qos_profile::QosProfileCreateModel>(item)
        }
        DeployResource::BgpAuthProfiles => {
            check_model::<netm::bgp_auth_profile::BgpAuthProfileCreateModel>(item)
        }
        DeployResource::OspfAuthProfiles => {
            check_model::<netm::ospf_auth_profile::OspfAuthProfileCreateModel>(item)
        }
        DeployResource::BgpAddressFamilyProfiles => check_model::<
            netm::bgp_address_family_profile::BgpAddressFamilyProfileCreateModel,
        >(item),
        DeployResource::BgpFilteringProfiles => {
            check_model::<netm::bgp_filtering_profile::BgpFilteringProfileCreateModel>(item)
        }
        DeployResource::BgpRedistributionProfiles => check_model::<
            netm::bgp_redistribution_profile::BgpRedistributionProfileCreateModel,
        >(item),
        DeployResource::RouteAccessLists => {
            check_model::<netm::route_access_list::RouteAccessListCreateModel>(item)
        }
        DeployResource::RoutePrefixLists => {
            check_model::<netm::route_prefix_list::RoutePrefixListCreateModel>(item)
        }
        DeployResource::BgpRouteMaps => {
            check_model::<netm::bgp_route_map::BgpRouteMapCreateModel>(item)
        }
        DeployResource::BgpRouteMapRedistributions => check_model::<
            netm::bgp_route_map_redistribution::BgpRouteMapRedistributionCreateModel,
        >(item),
        DeployResource::EthernetInterfaces => {
            check_model::<netm::ethernet_interface::EthernetInterfaceCreateModel>(item)
        }
        DeployResource::AggregateInterfaces => {
            check_model::<netm::aggregate_interface::AggregateInterfaceCreateModel>(item)
        }
        DeployResource::LoopbackInterfaces => {
            check_model::<netm::loopback_interface::LoopbackInterfaceCreateModel>(item)
        }
        DeployResource::TunnelInterfaces => {
            check_model::<netm::tunnel_interface::TunnelInterfaceCreateModel>(item)
        }
        DeployResource::VlanInterfaces => {
            check_model::<netm::vlan_interface::VlanInterfaceCreateModel>(item)
        }
        DeployResource::Layer2Subinterfaces => {
            check_model::<netm::layer2_subinterface::Layer2SubinterfaceCreateModel>(item)
        }
        DeployResource::Layer3Subinterfaces => {
            check_model::<netm::layer3_subinterface::Layer3SubinterfaceCreateModel>(item)
        }
        DeployResource::DhcpInterfaces => {
            check_model::<netm::dhcp_interface::DhcpInterfaceCreateModel>(item)
        }
        DeployResource::IkeGateways => {
            check_model::<netm::ike_gateway::IKEGatewayCreateModel>(item)
        }
        DeployResource::IpsecTunnels => {
            check_model::<netm::ipsec_tunnel::IPsecTunnelCreateModel>(item)
        }
        DeployResource::Zones => check_model::<netm::security_zone::SecurityZoneCreateModel>(item),
        DeployResource::DnsProxies => check_model::<netm::dns_proxy::DnsProxyCreateModel>(item),
        DeployResource::LogicalRouters => {
            check_model::<netm::logical_router::LogicalRouterCreateModel>(item)
        }
        DeployResource::QosRules => check_model::<netm::qos_rule::QosRuleCreateModel>(item),
        DeployResource::NatRules => check_model::<netm::nat_rules::NatRuleCreateModel>(item),
        DeployResource::PbfRules => check_model::<netm::pbf_rule::PbfRuleCreateModel>(item),
        DeployResource::AntiSpyware => {
            check_model::<secm::anti_spyware_profiles::AntiSpywareProfileCreateModel>(item)
        }
        DeployResource::DecryptionProfiles => {
            check_model::<secm::decryption_profiles::DecryptionProfileCreateModel>(item)
        }
        DeployResource::DnsSecurity => {
            check_model::<secm::dns_security_profiles::DNSSecurityProfileCreateModel>(item)
        }
        DeployResource::FileBlocking => {
            check_model::<secm::file_blocking_profiles::FileBlockingProfileCreateModel>(item)
        }
        DeployResource::UrlCategories => {
            check_model::<secm::url_categories::URLCategoriesCreateModel>(item)
        }
        DeployResource::UrlAccess => {
            check_model::<secm::url_access_profiles::URLAccessProfileCreateModel>(item)
        }
        DeployResource::VulnerabilityProtection => check_model::<
            secm::vulnerability_protection_profiles::VulnerabilityProfileCreateModel,
        >(item),
        DeployResource::WildfireAntivirus => {
            check_model::<secm::wildfire_antivirus_profiles::WildfireAvProfileCreateModel>(item)
        }
        DeployResource::SecurityRules => {
            check_model::<secm::security_rules::SecurityRuleCreateModel>(item)
        }
        DeployResource::DecryptionRules => {
            check_model::<secm::decryption_rules::DecryptionRuleCreateModel>(item)
        }
        DeployResource::AppOverrideRules => {
            check_model::<secm::app_override_rules::AppOverrideRuleCreateModel>(item)
        }
        DeployResource::AuthRules => {
            check_model::<secm::authentication_rules::AuthenticationRuleCreateModel>(item)
        }
    }
}

async fn load_one_source(
    strata: &StrataClient,
    invocation: &mut Invocation,
    source: &DeploySource,
    container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    on_conflict: OnConflict,
) -> Result<LoadReport, CliError> {
    let f = &source.path;
    match source.resource {
        DeployResource::Tags => {
            execute_load(
                &strata.tags(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Schedules => {
            execute_load(
                &strata.schedules(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Regions => {
            execute_load(
                &strata.regions(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Addresses => {
            execute_load(
                &strata.addresses(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Services => {
            execute_load(
                &strata.services(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::ExternalDynamicLists => {
            execute_load(
                &strata.external_dynamic_lists(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Applications => {
            execute_load(
                &strata.applications(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::ApplicationFilters => {
            execute_load(
                &strata.application_filters(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::AddressGroups => {
            execute_load(
                &strata.address_groups(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::ServiceGroups => {
            execute_load(
                &strata.service_groups(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::ApplicationGroups => {
            execute_load(
                &strata.application_groups(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::DynamicUserGroups => {
            execute_load(
                &strata.dynamic_user_groups(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::LdapProfiles => {
            execute_load(
                &strata.ldap_server_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::RadiusProfiles => {
            execute_load(
                &strata.radius_server_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::SamlProfiles => {
            execute_load(
                &strata.saml_server_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::TacacsProfiles => {
            execute_load(
                &strata.tacacs_server_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::KerberosProfiles => {
            execute_load(
                &strata.kerberos_server_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::AuthProfiles => {
            execute_load(
                &strata.authentication_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::InterfaceManagementProfiles => {
            execute_load(
                &strata.interface_management_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::IkeCryptoProfiles => {
            execute_load(
                &strata.ike_crypto_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::IpsecCryptoProfiles => {
            execute_load(
                &strata.ipsec_crypto_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::ZoneProtectionProfiles => {
            execute_load(
                &strata.zone_protection_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::QosProfiles => {
            execute_load(
                &strata.qos_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::BgpAuthProfiles => {
            execute_load(
                &strata.bgp_auth_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::OspfAuthProfiles => {
            execute_load(
                &strata.ospf_auth_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::BgpAddressFamilyProfiles => {
            execute_load(
                &strata.bgp_address_family_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::BgpFilteringProfiles => {
            execute_load(
                &strata.bgp_filtering_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::BgpRedistributionProfiles => {
            execute_load(
                &strata.bgp_redistribution_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::RouteAccessLists => {
            execute_load(
                &strata.route_access_lists(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::RoutePrefixLists => {
            execute_load(
                &strata.route_prefix_lists(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::BgpRouteMaps => {
            execute_load(
                &strata.bgp_route_maps(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::BgpRouteMapRedistributions => {
            execute_load(
                &strata.bgp_route_map_redistributions(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::EthernetInterfaces => {
            execute_load(
                &strata.ethernet_interfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::AggregateInterfaces => {
            execute_load(
                &strata.aggregate_interfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::LoopbackInterfaces => {
            execute_load(
                &strata.loopback_interfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::TunnelInterfaces => {
            execute_load(
                &strata.tunnel_interfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::VlanInterfaces => {
            execute_load(
                &strata.vlan_interfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Layer2Subinterfaces => {
            execute_load(
                &strata.layer2_subinterfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Layer3Subinterfaces => {
            execute_load(
                &strata.layer3_subinterfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::DhcpInterfaces => {
            execute_load(
                &strata.dhcp_interfaces(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::IkeGateways => {
            execute_load(
                &strata.ike_gateways(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::IpsecTunnels => {
            execute_load(
                &strata.ipsec_tunnels(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::Zones => {
            execute_load(
                &strata.security_zones(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::DnsProxies => {
            execute_load(
                &strata.dns_proxies(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::LogicalRouters => {
            execute_load(
                &strata.logical_routers(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::QosRules => {
            execute_load(
                &strata.qos_rules(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::NatRules => {
            execute_nat_load(
                &strata.nat_rules(),
                invocation,
                container,
                default_folder,
                position,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::PbfRules => {
            execute_load(
                &strata.pbf_rules(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::AntiSpyware => {
            execute_load(
                &strata.anti_spyware_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::DecryptionProfiles => {
            execute_load(
                &strata.decryption_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::DnsSecurity => {
            execute_load(
                &strata.dns_security_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::FileBlocking => {
            execute_load(
                &strata.file_blocking_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::UrlCategories => {
            execute_load(
                &strata.url_categories(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::UrlAccess => {
            execute_load(
                &strata.url_access_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::VulnerabilityProtection => {
            execute_load(
                &strata.vulnerability_protection_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::WildfireAntivirus => {
            execute_load(
                &strata.wildfire_antivirus_profiles(),
                invocation,
                container,
                default_folder,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::SecurityRules => {
            execute_rule_load(
                &strata.security_rules(),
                invocation,
                container,
                default_folder,
                position,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::DecryptionRules => {
            execute_rule_load(
                &strata.decryption_rules(),
                invocation,
                container,
                default_folder,
                position,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::AppOverrideRules => {
            execute_rule_load(
                &strata.app_override_rules(),
                invocation,
                container,
                default_folder,
                position,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::AuthRules => {
            execute_rule_load(
                &strata.authentication_rules(),
                invocation,
                container,
                default_folder,
                position,
                f,
                false,
                on_conflict,
            )
            .await
        }
        DeployResource::SharedInfrastructureSettings
        | DeployResource::AuthSettings
        | DeployResource::MobileUsersLocations => {
            unreachable!("the Prisma Access tier loads through load_source")
        }
    }
}

/// What loading one file did.
enum SourceOutcome {
    Collection(LoadReport),
    Singleton(SingletonLoad),
}

impl SourceOutcome {
    fn detail(&self, path: &str) -> String {
        match self {
            Self::Collection(report) => format!(
                "created={}, updated={}, skipped={} ({path})",
                report.created, report.updated, report.skipped
            ),
            Self::Singleton(load) if load.updated() => {
                format!("updated {} ({path})", load.changed.join(", "))
            }
            Self::Singleton(_) => format!("unchanged; nothing was sent ({path})"),
        }
    }
}

/// Load one file: the Prisma Access tier through its own clients (no container), every
/// other key through [`load_one_source`].
async fn load_source(
    clients: &StrataClients,
    invocation: &mut Invocation,
    source: &DeploySource,
    container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    on_conflict: OnConflict,
) -> Result<SourceOutcome, CliError> {
    let pa = &clients.prisma_access;
    match source.resource {
        DeployResource::SharedInfrastructureSettings => {
            let (fields, _) = shared_infra::read_load_file(&source.path)?;
            let client = pa.shared_infrastructure_settings();
            shared_infra::load_settings(&client, invocation, fields, false)
                .await
                .map(SourceOutcome::Singleton)
        }
        DeployResource::AuthSettings => mobile_auth_settings::execute_load(
            &pa.auth_settings(),
            invocation,
            &source.path,
            false,
            on_conflict,
        )
        .await
        .map(SourceOutcome::Collection),
        DeployResource::MobileUsersLocations => {
            let (region, _) = mobile_users_bulk::read_load_file(&source.path)?;
            let client = pa
                .mobile_users_locations()
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            // Validation refused a file that leaves no location selected, so the
            // confirmation gate never applies here.
            match mobile_users_bulk::load_locations(&client, invocation, region, false, false)
                .await?
            {
                Some(outcome) => Ok(SourceOutcome::Singleton(outcome)),
                None => Err(CliError::operational(format!(
                    "{}: declined; nothing was sent",
                    source.path
                ))),
            }
        }
        _ => load_one_source(
            &clients.strata,
            invocation,
            source,
            container,
            default_folder,
            position,
            on_conflict,
        )
        .await
        .map(SourceOutcome::Collection),
    }
}

/// The command that turns Mobile Users on, named in the precondition hints (on the run's
/// tenant: enabling cannot be undone).
fn enable_command(tenant: Option<&str>) -> String {
    let mut words = program_words(tenant);
    words.extend(["strata", "mobile-agent", "enablement", "enable"].map(str::to_owned));
    command_line(&words)
}

/// Read the Mobile Users enablement status; stop (exit 1) when it is off. Never enables it.
async fn require_mobile_users(
    pa: &PrismaAccessClient,
    invocation: &Invocation,
    tenant: Option<&str>,
) -> Result<(), CliError> {
    let client = pa
        .mobile_users_enable()
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    let opts = read_options()?;
    let status = client
        .get(Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    if status.enabled {
        return Ok(());
    }
    Err(CliError::operational(format!(
        "GlobalProtect Mobile Users is not enabled on this tenant, so auth-settings and mobile-users-locations cannot be deployed; nothing was written. Enable it with `{}` (this cannot be undone), then re-run",
        enable_command(tenant)
    )))
}

struct StrataDeployReceipt {
    status: WorkflowStatus,
    dry_run: bool,
    container: Option<String>,
    position: String,
    commit_folders: Vec<String>,
    commit_job_id: Option<String>,
    steps: Vec<StepReceipt>,
    resume_commands: Vec<String>,
}

impl StrataDeployReceipt {
    fn to_ovalue(&self) -> OValue {
        let mut entries = vec![
            (
                "workflow".to_owned(),
                OValue::String("strata-deploy".into()),
            ),
            (
                "status".to_owned(),
                OValue::String(self.status.as_str().into()),
            ),
            ("dryRun".to_owned(), OValue::Bool(self.dry_run)),
            ("position".to_owned(), OValue::String(self.position.clone())),
        ];
        if let Some(ref c) = self.container {
            entries.push(("container".to_owned(), OValue::String(c.clone())));
        }
        if !self.commit_folders.is_empty() {
            entries.push((
                "commitFolders".to_owned(),
                OValue::Array(
                    self.commit_folders
                        .iter()
                        .map(|f| OValue::String(f.clone()))
                        .collect(),
                ),
            ));
        }
        if let Some(ref jid) = self.commit_job_id {
            entries.push(("commitJobId".to_owned(), OValue::String(jid.clone())));
        }
        let steps = self
            .steps
            .iter()
            .map(|step| {
                OValue::Object(vec![
                    ("step".to_owned(), OValue::String(step.step.into())),
                    (
                        "status".to_owned(),
                        OValue::String(step.status.as_str().into()),
                    ),
                    ("target".to_owned(), OValue::String(step.target.clone())),
                    ("detail".to_owned(), OValue::String(step.detail.clone())),
                ])
            })
            .collect();
        entries.push(("steps".to_owned(), OValue::Array(steps)));
        let resume = self
            .resume_commands
            .iter()
            .map(|c| OValue::String(c.clone()))
            .collect();
        entries.push(("resumeCommands".to_owned(), OValue::Array(resume)));
        OValue::Object(entries)
    }
}

fn render_deploy_receipt(
    invocation: &mut Invocation,
    receipt: &StrataDeployReceipt,
    format: Format,
) -> Result<(), CliError> {
    let mut raw = receipt.to_ovalue();
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);

    match format {
        Format::Json => views::json(&mut invocation.output, &raw),
        Format::Table => {
            let rows: Vec<Vec<String>> = receipt
                .steps
                .iter()
                .map(|step| {
                    vec![
                        step.step.to_owned(),
                        step.status.as_str().to_owned(),
                        terminal_safe(&step.target).into_owned(),
                        terminal_safe(&step.detail).into_owned(),
                    ]
                })
                .collect();
            let rendered = table::table(&["Step", "Status", "Target", "Detail"], &rows);
            invocation.output.data_line(&rendered);
            if !receipt.resume_commands.is_empty() {
                invocation.output.status("Resume commands:");
                for cmd in &receipt.resume_commands {
                    invocation
                        .output
                        .status(&format!("  {}", terminal_safe(cmd)));
                }
            }
            Ok(())
        }
        Format::Pretty => {
            pretty::banner(&mut invocation.output, BANNER_TITLE, Some(BANNER_SUBTITLE));
            let mut summary = vec![
                ("Workflow", "strata-deploy".to_owned()),
                ("Status", receipt.status.as_str().to_owned()),
                ("Position", receipt.position.clone()),
            ];
            if let Some(ref c) = receipt.container {
                summary.push(("Container", terminal_safe(c).into_owned()));
            }
            if !receipt.commit_folders.is_empty() {
                summary.push(("Commit Folders", receipt.commit_folders.join(", ")));
            }
            if let Some(ref jid) = receipt.commit_job_id {
                summary.push(("Commit Job", terminal_safe(jid).into_owned()));
            }
            if receipt.dry_run {
                summary.push((
                    "Mode",
                    "dry-run (validated offline; no API calls sent)".to_owned(),
                ));
            }
            pretty::section(&mut invocation.output, "Summary");
            pretty::key_value(&mut invocation.output, &summary);
            pretty::section(&mut invocation.output, "Steps");
            for step in &receipt.steps {
                pretty::bullet(
                    &mut invocation.output,
                    &format!(
                        "{} [{}] {}: {}",
                        step.step,
                        step.status.as_str(),
                        terminal_safe(&step.target),
                        terminal_safe(&step.detail)
                    ),
                    step.status.bullet(),
                );
            }
            if !receipt.resume_commands.is_empty() {
                pretty::section(&mut invocation.output, "Resume Commands");
                for cmd in &receipt.resume_commands {
                    pretty::bullet(
                        &mut invocation.output,
                        &terminal_safe(cmd),
                        pretty::Bullet::Warn,
                    );
                }
            }
            invocation.output.data_line("");
            Ok(())
        }
    }
}

/// The folders `--commit` pushes. An explicit `--commit-folder` wins. Otherwise the
/// container's folder (required, as before, when the bundle holds folder-scoped keys) and
/// then `pa_folders`, the folders the Prisma Access tier touches, de-duplicated in order.
/// A commit with no folder exits `2`: a folder name is never guessed.
fn resolve_commit_folders(
    plan: &StrataDeployPlan,
    resolved_container: Option<&Container>,
    scoped: bool,
    pa_folders: &[String],
) -> Result<Vec<String>, CliError> {
    if !plan.commit {
        return Ok(Vec::new());
    }
    if !plan.commit_folders.is_empty() {
        return Ok(plan.commit_folders.clone());
    }
    let mut folders: Vec<String> = Vec::new();
    match resolved_container {
        Some(Container::Folder(folder)) => folders.push(folder.clone()),
        _ if scoped => {
            return Err(CliError::usage(
                "--commit requires --folder <name>, tenant strataDefaultFolder, or explicit --commit-folder <name>",
            ));
        }
        _ => {}
    }
    for folder in pa_folders {
        if !folders.contains(folder) {
            folders.push(folder.clone());
        }
    }
    if folders.is_empty() {
        return Err(CliError::usage(
            "--commit has no folder to push: the Prisma Access settings in this bundle report none; pass --commit-folder <name>",
        ));
    }
    Ok(folders)
}

/// The commit folders the Prisma Access tier adds that are known offline: `Mobile Users`
/// for `auth-settings` / `mobile-users-locations`. The shared infrastructure settings
/// folder is only known from a live read.
fn offline_pa_folders(sources: &[DeploySource]) -> Vec<String> {
    if sources.iter().any(|s| s.resource.needs_mobile_users()) {
        vec![MOBILE_USERS_FOLDER.to_owned()]
    } else {
        Vec::new()
    }
}

/// A shell command that resumes the deploy at `remaining`, the sources not loaded yet, with
/// every option that changes what the rest of the run does. Every word is POSIX-quoted when
/// needed (folder names such as `Mobile Users` hold spaces). `commit_folders` are passed as
/// `--commit-folder` so the resume pushes the same folders. The failed source may be partly
/// loaded, so `--on-conflict error` resumes as `update`; `skip` and `update` are kept.
/// A push that was not sent resumes with [`build_commit_resume_command`] instead.
fn build_resume_command(
    plan: &StrataDeployPlan,
    remaining: &[DeploySource],
    commit_folders: &[String],
    tenant: Option<&str>,
) -> String {
    let mut words = program_words(tenant);
    words.extend(["workflows", "strata-deploy"].map(str::to_owned));
    for src in remaining {
        let file = format!("{}={}", src.resource.canonical_slug(), src.path);
        push_option(&mut words, "--file", &file);
    }
    match &plan.container {
        Some(Container::Folder(f)) => push_option(&mut words, "--folder", f),
        Some(Container::Snippet(s)) => push_option(&mut words, "--snippet", s),
        Some(Container::Device(d)) => push_option(&mut words, "--device", d),
        _ => {}
    }
    if plan.position != Rulebase::Pre {
        push_option(&mut words, "--position", plan.position.as_str());
    }
    let on_conflict = match plan.on_conflict {
        OnConflict::Skip => "skip",
        OnConflict::Error | OnConflict::Update => "update",
    };
    push_option(&mut words, "--on-conflict", on_conflict);
    if plan.commit {
        words.push("--commit".to_owned());
        push_names(&mut words, "--commit-folder", commit_folders);
        push_commit_options(&mut words, plan);
    }
    command_line(&words)
}

/// The shell command that repeats a push that was not accepted. Every resource is written by
/// then, so only the push is left: `airs strata commit` with the folders the failed push
/// carried (`commit_folders`).
fn build_commit_resume_command(
    plan: &StrataDeployPlan,
    commit_folders: &[String],
    tenant: Option<&str>,
) -> String {
    let mut words = program_words(tenant);
    words.extend(["strata", "commit"].map(str::to_owned));
    push_names(&mut words, "--folder", commit_folders);
    push_commit_options(&mut words, plan);
    command_line(&words)
}

/// The push options `strata-deploy --commit` and `strata commit` share. `--admin` carries
/// only the admins the user passed: without one, both commands fall back to the tenant's
/// `mgmtClientId`, else `all`. With `--wait`, a `--timeout` / `--poll-interval` that differs
/// from the defaults both commands share carries over.
fn push_commit_options(words: &mut Vec<String>, plan: &StrataDeployPlan) {
    push_option(words, "--description", &plan.description);
    push_names(words, "--admin", &plan.admins);
    if plan.wait {
        words.push("--wait".to_owned());
        let timeout = plan.timeout.as_secs();
        if timeout != DEFAULT_WAIT_TIMEOUT_SECS {
            push_option(words, "--timeout", &timeout.to_string());
        }
        let poll_interval = plan.poll_interval.as_secs();
        if poll_interval != DEFAULT_POLL_INTERVAL_SECS {
            push_option(words, "--poll-interval", &poll_interval.to_string());
        }
    }
}

/// Execute a validated `strata-deploy` workflow.
pub async fn run(invocation: &mut Invocation, plan: StrataDeployPlan) -> Result<(), CliError> {
    let sources = resolve_sources(&plan)?;
    // Folder-scoped keys need a container; the Prisma Access tier does not.
    let scoped = sources.iter().any(|s| !s.resource.is_prisma_access());
    let mobile = sources.iter().any(|s| s.resource.needs_mobile_users());
    let has_pa = sources.iter().any(|s| s.resource.is_prisma_access());
    // The shared infrastructure settings' folder is only known from a live read.
    let reads_shared_folder = plan.commit
        && plan.commit_folders.is_empty()
        && sources
            .iter()
            .any(|s| s.resource == DeployResource::SharedInfrastructureSettings);

    // Offline `--dry-run`: validate every YAML/JSON file and schema locally with zero network calls.
    if plan.dry_run {
        // No tenant is loaded offline: hints name an explicit `--tenant` only.
        let tenant = invocation.tenant_flag.clone();
        let fmt = plan.format.unwrap_or(Format::Pretty);
        // Offline, a folder from tenant strataDefaultFolder or from the shared
        // infrastructure settings is not known yet: the commit target names it instead.
        let (commit_folders, default_folder_pending) = match resolve_commit_folders(
            &plan,
            plan.container.as_ref(),
            scoped,
            &offline_pa_folders(&sources),
        ) {
            Ok(folders) => (folders, false),
            Err(_) => (offline_pa_folders(&sources), scoped),
        };
        let mut steps = Vec::new();
        if mobile {
            steps.push(StepReceipt {
                step: "mobile_users_enablement",
                status: StepStatus::Planned,
                target: MOBILE_USERS_FOLDER.to_owned(),
                detail: format!(
                    "A live run reads the Mobile Users enablement status before any write and stops when it is off (not checked offline; `{}` turns it on and cannot be undone)",
                    enable_command(tenant.as_deref())
                ),
            });
        }
        for src in &sources {
            let (count, warning) =
                validate_source_offline(src, plan.container.as_ref(), tenant.as_deref())?;
            if let Some(warning) = warning {
                invocation.output.warning(&warning);
            }
            steps.push(StepReceipt {
                step: "validate_and_load",
                status: StepStatus::Planned,
                target: src.resource.canonical_slug().to_owned(),
                detail: format!("{count} item(s) validated from {}", src.path),
            });
        }
        if plan.commit {
            let mut parts = Vec::new();
            if default_folder_pending {
                parts.push("(from tenant strataDefaultFolder)".to_owned());
            }
            parts.extend(commit_folders.iter().cloned());
            if reads_shared_folder {
                parts.push("(the folder shared-infrastructure-settings reports)".to_owned());
            }
            let target = parts.join(", ");
            steps.push(StepReceipt {
                step: "commit",
                status: StepStatus::Planned,
                target: target.clone(),
                detail: format!(
                    "Push candidate config ({}){}",
                    plan.description,
                    if plan.wait { " and wait for job" } else { "" }
                ),
            });
        } else {
            steps.push(StepReceipt {
                step: "commit",
                status: StepStatus::Skipped,
                target: "candidate".to_owned(),
                detail: "Skipped (--commit not set)".to_owned(),
            });
        }
        let receipt = StrataDeployReceipt {
            status: WorkflowStatus::Planned,
            dry_run: true,
            container: plan.container.as_ref().map(container_label),
            position: plan.position.as_str().to_owned(),
            commit_folders,
            commit_job_id: None,
            steps,
            resume_commands: Vec::new(),
        };
        return render_deploy_receipt(invocation, &receipt, fmt);
    }

    // Live execution: connect to Strata, resolve container & commit folders, pre-validate ALL
    // files before mutating anything so a malformed file later in the directory never leaves
    // earlier resources half-applied!
    let conn = connect(invocation, None).await?;
    // Every recovery command names the tenant this run loaded.
    let tenant = Some(conn.tenant.clone());
    let default_output = conn.config.default_output().map(str::to_owned);
    let default_folder = conn
        .config
        .effective_str("strataDefaultFolder")
        .map(str::to_owned);
    let fmt = output::resolve_tenant_default(plan.format, default_output.as_deref());

    // A bundle holding only Prisma Access keys needs no container; an explicit one is kept
    // for the receipt and the commit folders.
    let resolved_container = if scoped {
        resolve_container(
            plan.container.clone(),
            ContainerScope::FolderSnippetDevice,
            default_folder.as_deref(),
        )?
    } else {
        plan.container.clone()
    };
    let mut commit_folders = if reads_shared_folder {
        Vec::new()
    } else {
        resolve_commit_folders(
            &plan,
            resolved_container.as_ref(),
            scoped,
            &offline_pa_folders(&sources),
        )?
    };

    // Phase 1: Validate every file offline BEFORE any writes.
    let mut validated_counts = Vec::with_capacity(sources.len());
    for src in &sources {
        let (count, warning) =
            validate_source_offline(src, resolved_container.as_ref(), tenant.as_deref())?;
        if let Some(warning) = warning {
            invocation.output.warning(&warning);
        }
        validated_counts.push(count);
    }

    let mut steps = Vec::new();
    let total_items: usize = validated_counts.iter().sum();
    steps.push(StepReceipt {
        step: "validate",
        status: StepStatus::Validated,
        target: format!("{} file(s)", sources.len()),
        detail: format!("Validated {total_items} resource item(s) against scm-sdk schemas"),
    });

    // Prisma Access preconditions, still before any write: Mobile Users must be enabled,
    // and a commit needs the folder the shared infrastructure settings report.
    let pa = &conn.clients.prisma_access;
    if mobile {
        require_mobile_users(pa, invocation, tenant.as_deref()).await?;
        steps.push(StepReceipt {
            step: "mobile_users_enablement",
            status: StepStatus::Validated,
            target: MOBILE_USERS_FOLDER.to_owned(),
            detail: "GlobalProtect Mobile Users is enabled".to_owned(),
        });
    }
    if reads_shared_folder {
        let mut pa_folders = Vec::new();
        let client = pa.shared_infrastructure_settings();
        if let Some(folder) = shared_infra::reported_folder(&client, invocation).await? {
            pa_folders.push(folder);
        }
        pa_folders.extend(offline_pa_folders(&sources));
        commit_folders =
            resolve_commit_folders(&plan, resolved_container.as_ref(), scoped, &pa_folders)?;
    }
    // A resume pushes the same folders, including the ones the Prisma Access tier derived.
    let resume_folders = if has_pa && plan.commit_folders.is_empty() {
        commit_folders.clone()
    } else {
        plan.commit_folders.clone()
    };

    // Phase 2: Load each resource collection in strict dependency order.
    for (idx, src) in sources.iter().enumerate() {
        match load_source(
            &conn.clients,
            invocation,
            src,
            resolved_container.clone(),
            default_folder.as_deref(),
            plan.position,
            plan.on_conflict,
        )
        .await
        {
            Ok(outcome) => {
                steps.push(StepReceipt {
                    step: "load",
                    status: StepStatus::Loaded,
                    target: src.resource.canonical_slug().to_owned(),
                    detail: outcome.detail(&src.path),
                });
            }
            Err(err) => {
                steps.push(StepReceipt {
                    step: "load",
                    status: StepStatus::Failed,
                    target: src.resource.canonical_slug().to_owned(),
                    detail: error_summary(&err),
                });
                let receipt = StrataDeployReceipt {
                    status: WorkflowStatus::Failed,
                    dry_run: false,
                    container: resolved_container.as_ref().map(container_label),
                    position: plan.position.as_str().to_owned(),
                    commit_folders,
                    commit_job_id: None,
                    steps,
                    resume_commands: vec![build_resume_command(
                        &plan,
                        &sources[idx..],
                        &resume_folders,
                        tenant.as_deref(),
                    )],
                };
                render_deploy_receipt(invocation, &receipt, fmt)?;
                return Err(invocation.output.commit_failed(err));
            }
        }
    }

    // Phase 3: Optional commit & wait.
    let strata = &conn.clients.strata;
    let mut commit_job_id = None;
    if plan.commit {
        let effective_admins = if !plan.admins.is_empty() {
            plan.admins.clone()
        } else if let Some(cid) = conn.config.effective_str("mgmtClientId") {
            vec![cid.to_owned()]
        } else {
            vec!["all".to_owned()]
        };
        let req = CandidatePushRequestModel::builder()
            .folders(commit_folders.clone())
            .description(plan.description.clone())
            .admin(effective_admins)
            .build()
            .map_err(|_| CliError::usage("Invalid commit request parameters"))?;
        let wait = plan.wait.then_some(JobWait {
            timeout: plan.timeout,
            poll_interval: plan.poll_interval,
        });
        let step = if plan.wait {
            "commit_and_wait"
        } else {
            "commit"
        };
        match push::push(invocation, strata, &req, wait, &conn.tenant).await {
            Ok((commit_resp, final_job)) => {
                let jid = commit_resp.job_id;
                let detail = if plan.wait {
                    let first_job = final_job.as_ref().and_then(|resp| resp.data.first());
                    let job_status = first_job.map(|j| j.status_str.as_str()).unwrap_or("FIN");
                    let job_result = first_job.map(|j| j.result_str.as_str()).unwrap_or("OK");
                    format!("Job {jid} finished (status={job_status}, result={job_result})")
                } else {
                    format!(
                        "Enqueued commit job {jid} (run `{}` to monitor)",
                        push::wait_command(&conn.tenant, &jid, None)
                    )
                };
                steps.push(StepReceipt {
                    step,
                    status: StepStatus::Committed,
                    target: commit_folders.join(", "),
                    detail,
                });
                commit_job_id = Some(jid);
            }
            Err(failure) => {
                let retry = build_commit_resume_command(&plan, &commit_folders, tenant.as_deref());
                let mut err = failure.error;
                match &mut err {
                    // Nothing is written to stdout after a signal: the error says it all.
                    CliError::Interrupted(InterruptContext::NothingChanged) => {
                        let text = format!(
                            "every resource was written, but nothing was pushed. Push with `{retry}`."
                        );
                        return Err(CliError::Interrupted(InterruptContext::Context(
                            terminal_safe(&text).into_owned(),
                        )));
                    }
                    CliError::Interrupted(_) => return Err(err),
                    // Outcome unknown: the push command is only for a job list without it.
                    CliError::Operational(error)
                        if failure.recovery.is_some() && failure.job_id.is_none() =>
                    {
                        error
                            .details
                            .push(format!("If there is no such job, push with `{retry}`."));
                    }
                    _ => {}
                }
                steps.push(StepReceipt {
                    step,
                    status: StepStatus::Failed,
                    target: commit_folders.join(", "),
                    detail: push_error_summary(&err),
                });
                let receipt = StrataDeployReceipt {
                    status: WorkflowStatus::Failed,
                    dry_run: false,
                    container: resolved_container.as_ref().map(container_label),
                    position: plan.position.as_str().to_owned(),
                    commit_folders,
                    commit_job_id: failure.job_id,
                    steps,
                    resume_commands: vec![failure.recovery.unwrap_or(retry)],
                };
                render_deploy_receipt(invocation, &receipt, fmt)?;
                return Err(invocation.output.commit_failed(err));
            }
        }
    } else {
        steps.push(StepReceipt {
            step: "commit",
            status: StepStatus::Skipped,
            target: "candidate".to_owned(),
            detail: "Skipped (--commit not set)".to_owned(),
        });
    }

    let receipt = StrataDeployReceipt {
        status: WorkflowStatus::Succeeded,
        dry_run: false,
        container: resolved_container.as_ref().map(container_label),
        position: plan.position.as_str().to_owned(),
        commit_folders,
        commit_job_id,
        steps,
        resume_commands: Vec::new(),
    };
    render_deploy_receipt(invocation, &receipt, fmt)
}

/// [`error_summary`] and the detail lines, which say what became of the push.
fn push_error_summary(err: &CliError) -> String {
    let mut text = error_summary(err);
    if let CliError::Operational(failure) = err {
        for line in &failure.details {
            text.push_str(if text.ends_with('.') { " " } else { ". " });
            text.push_str(line);
        }
    }
    text
}

fn error_summary(err: &CliError) -> String {
    match err {
        CliError::Usage(msg) => msg.clone(),
        CliError::Operational(failure) => failure.message.clone(),
        CliError::Interrupted(_) => "Interrupted".to_owned(),
        CliError::Reported(code) => format!("Failed with exit code {code}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::PROGRAM;

    fn plan(commit: bool, commit_folders: &[&str]) -> StrataDeployPlan {
        StrataDeployPlan {
            dir: None,
            explicit_files: Vec::new(),
            container: None,
            position: Rulebase::Pre,
            on_conflict: OnConflict::Error,
            commit,
            commit_folders: commit_folders.iter().map(|f| (*f).to_owned()).collect(),
            description: "d".to_owned(),
            admins: Vec::new(),
            wait: false,
            timeout: Duration::from_secs(300),
            poll_interval: Duration::from_secs(5),
            dry_run: false,
            format: None,
        }
    }

    fn folders(list: &[&str]) -> Vec<String> {
        list.iter().map(|f| (*f).to_owned()).collect()
    }

    #[test]
    fn the_prisma_access_tier_follows_auth_profiles_in_order_with_cli_aliases() {
        for (alias, expected) in [
            ("shared-infra", DeployResource::SharedInfrastructureSettings),
            (
                "shared_infrastructure",
                DeployResource::SharedInfrastructureSettings,
            ),
            ("authentication-settings", DeployResource::AuthSettings),
            ("locations", DeployResource::MobileUsersLocations),
            (
                "mobile_users_locations",
                DeployResource::MobileUsersLocations,
            ),
        ] {
            assert_eq!(DeployResource::parse_slug(alias), Some(expected), "{alias}");
        }
        assert!(DeployResource::AuthProfiles < DeployResource::SharedInfrastructureSettings);
        assert!(DeployResource::SharedInfrastructureSettings < DeployResource::AuthSettings);
        assert!(DeployResource::AuthSettings < DeployResource::MobileUsersLocations);
        assert!(DeployResource::MobileUsersLocations < DeployResource::InterfaceManagementProfiles);
        assert_eq!(
            DeployResource::SharedInfrastructureSettings.wrapper_key(),
            "shared_infrastructure_settings"
        );
        assert!(!DeployResource::Tags.is_prisma_access());
        assert!(!DeployResource::SharedInfrastructureSettings.needs_mobile_users());
    }

    #[test]
    fn commit_folders_union_the_container_and_the_prisma_access_tier() {
        let texas = Container::Folder("Texas".to_owned());
        let snippet = Container::Snippet("s".to_owned());
        let pa = folders(&["Shared", "Mobile Users", "Texas"]);
        assert_eq!(
            resolve_commit_folders(&plan(true, &[]), Some(&texas), true, &pa).unwrap(),
            folders(&["Texas", "Shared", "Mobile Users"])
        );
        // An explicit --commit-folder wins; no --commit means no folders.
        assert_eq!(
            resolve_commit_folders(&plan(true, &["X"]), Some(&texas), true, &pa).unwrap(),
            folders(&["X"])
        );
        assert!(
            resolve_commit_folders(&plan(false, &[]), None, true, &[])
                .unwrap()
                .is_empty()
        );
        // Folder-scoped keys keep today's rule; a Prisma Access-only bundle does not need it.
        assert!(resolve_commit_folders(&plan(true, &[]), Some(&snippet), true, &pa).is_err());
        assert_eq!(
            resolve_commit_folders(&plan(true, &[]), Some(&snippet), false, &pa).unwrap(),
            folders(&["Shared", "Mobile Users", "Texas"])
        );
        // Nothing to derive: exit 2 rather than guess.
        let err = resolve_commit_folders(&plan(true, &[]), None, false, &[]).unwrap_err();
        assert!(
            err.message().contains("--commit-folder"),
            "{}",
            err.message()
        );
    }

    #[test]
    fn resume_commands_quote_words_and_carry_the_commit_folders() {
        let mut p = plan(true, &[]);
        p.container = Some(Container::Folder("Remote Networks".to_owned()));
        let remaining = [DeploySource {
            resource: DeployResource::MobileUsersLocations,
            path: "bundle/locations.yaml".to_owned(),
        }];
        assert_eq!(
            build_resume_command(&p, &remaining, &folders(&["Shared", "Mobile Users"]), None),
            format!(
                "{PROGRAM} workflows strata-deploy --file mobile-users-locations=bundle/locations.yaml --folder 'Remote Networks' --on-conflict update --commit --commit-folder Shared --commit-folder 'Mobile Users' --description d"
            )
        );
    }

    /// Splits `line` as a POSIX shell does for the words `shell_word` emits: blanks
    /// separate words, `'…'` is literal and `\` escapes the next character. Any other
    /// shell syntax left unquoted (`$`, a backquote, `"`, `;`, `~`, `#`, globs, non-ASCII)
    /// is an error, never a guess.
    fn posix_words(line: &str) -> Result<Vec<String>, String> {
        let mut words = Vec::new();
        let mut word = String::new();
        let mut in_word = false;
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match c {
                ' ' | '\t' | '\n' => {
                    if in_word {
                        words.push(std::mem::take(&mut word));
                        in_word = false;
                    }
                }
                '\'' => {
                    in_word = true;
                    loop {
                        match chars.next() {
                            Some('\'') => break,
                            Some(quoted) => word.push(quoted),
                            None => return Err(format!("unterminated quote: {line}")),
                        }
                    }
                }
                '\\' => match chars.next() {
                    Some(escaped) => {
                        word.push(escaped);
                        in_word = true;
                    }
                    None => return Err(format!("trailing backslash: {line}")),
                },
                c if c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c) => {
                    word.push(c);
                    in_word = true;
                }
                c => return Err(format!("unquoted {c:?}: {line}")),
            }
        }
        if in_word {
            words.push(word);
        }
        Ok(words)
    }

    /// What `airs strata commit` would push for `line`: its folders, description, admins,
    /// wait flag, timeout and poll interval after clap (`cli`, from `crate::cli::command()`)
    /// and `plan_commit`.
    fn parsed_commit(
        cli: &mut clap::Command,
        line: &str,
    ) -> (Vec<String>, String, Vec<String>, bool, Duration, Duration) {
        use crate::cli::{Cli, StrataCommand, TopCommand};
        use crate::commands::strata::operations::{OperationsPlan, plan_commit};
        use clap::FromArgMatches;

        let words = posix_words(line).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(words.first().map(String::as_str), Some(PROGRAM), "{line}");
        let matches = cli
            .try_get_matches_from_mut(&words)
            .unwrap_or_else(|err| panic!("{line}: {err}"));
        let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|err| panic!("{line}: {err}"));
        let Some(TopCommand::Strata(group)) = cli.command else {
            panic!("not `strata`: {line}");
        };
        let Some(StrataCommand::Commit(args)) = group.command else {
            panic!("not `strata commit`: {line}");
        };
        let Ok(OperationsPlan::Commit {
            folders,
            description,
            admins,
            wait,
            timeout,
            poll_interval,
            ..
        }) = plan_commit(&args, None)
        else {
            panic!("`strata commit` refused {line}");
        };
        (folders, description, admins, wait, timeout, poll_interval)
    }

    #[test]
    fn the_test_splitter_follows_posix_quoting_and_refuses_shell_syntax() {
        assert_eq!(
            posix_words("a  'b c' 'd'\\''e' f\\ g").unwrap(),
            folders(&["a", "b c", "d'e", "f g"])
        );
        for line in [
            "a $b", "a `b`", "a \"b\"", "a;b", "~a", "a*", "'a", "a\\", "d'\\''e",
        ] {
            assert!(posix_words(line).is_err(), "{line}");
        }
    }

    #[test]
    fn commit_resume_commands_are_shell_quoted_strata_commits() {
        let both = folders(&["Mobile Users", "Remote Networks"]);
        let mut p = plan(true, &[]);
        p.description = "Ops's deploy".to_owned();
        assert_eq!(
            build_commit_resume_command(&p, &both, None),
            format!(
                "{PROGRAM} strata commit --folder 'Mobile Users' --folder 'Remote Networks' --description 'Ops'\\''s deploy'"
            )
        );
        p.admins = folders(&["ops@example.com"]);
        p.wait = true;
        assert_eq!(
            build_commit_resume_command(&p, &both, None),
            format!(
                "{PROGRAM} strata commit --folder 'Mobile Users' --folder 'Remote Networks' --description 'Ops'\\''s deploy' --admin ops@example.com --wait"
            )
        );
        p.timeout = Duration::from_secs(60);
        p.poll_interval = Duration::from_secs(1);
        assert_eq!(
            build_commit_resume_command(&p, &both, None),
            format!(
                "{PROGRAM} strata commit --folder 'Mobile Users' --folder 'Remote Networks' --description 'Ops'\\''s deploy' --admin ops@example.com --wait --timeout 60 --poll-interval 1"
            )
        );
    }

    #[test]
    fn commit_resume_commands_split_and_parse_back_into_the_same_push() {
        let descriptions = [
            "Ops's deploy",
            "Ops' wave $HOME `id` \"q\" \\ ; * ~ # é",
            "-starts with a hyphen",
        ];
        let folder_sets = [
            folders(&["Mobile Users", "Remote Networks"]),
            folders(&["Texas"]),
            folders(&["-edge", "Shared"]),
            folders(&["Austin, TX", r"a\,b\", "O'Brien, [x"]),
        ];
        let admin_sets = [
            Vec::new(),
            folders(&["ops@example.com"]),
            folders(&["ops@example.com", "Sec Ops", "-svc"]),
            folders(&["Ops, Sec", r"CORP\ops"]),
        ];
        let waits = [
            (false, 300, 5),
            (true, 300, 5),
            (true, 60, 1),
            (true, 300, 30),
        ];
        let mut cli = crate::cli::command();
        for description in descriptions {
            for commit_folders in &folder_sets {
                for admins in &admin_sets {
                    for (wait, timeout, poll) in waits {
                        let mut p = plan(true, &[]);
                        p.description = description.to_owned();
                        p.admins = admins.clone();
                        p.wait = wait;
                        p.timeout = Duration::from_secs(timeout);
                        p.poll_interval = Duration::from_secs(poll);
                        let line = build_commit_resume_command(&p, commit_folders, None);
                        let (
                            got_folders,
                            got_description,
                            got_admins,
                            got_wait,
                            got_timeout,
                            got_poll,
                        ) = parsed_commit(&mut cli, &line);
                        assert_eq!(&got_folders, commit_folders, "{line}");
                        assert_eq!(got_description, description, "{line}");
                        assert_eq!(&got_admins, admins, "{line}");
                        assert_eq!(got_wait, wait, "{line}");
                        if wait {
                            assert_eq!(got_timeout, p.timeout, "{line}");
                            assert_eq!(got_poll, p.poll_interval, "{line}");
                        }
                    }
                }
            }
        }
    }

    /// The plan `airs workflows strata-deploy` makes of `line`.
    fn parsed_deploy(cli: &mut clap::Command, line: &str) -> StrataDeployPlan {
        use crate::cli::{Cli, TopCommand, WorkflowsCommand};
        use clap::FromArgMatches;

        let words = posix_words(line).unwrap_or_else(|err| panic!("{err}"));
        let matches = cli
            .try_get_matches_from_mut(&words)
            .unwrap_or_else(|err| panic!("{line}: {err}"));
        let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|err| panic!("{line}: {err}"));
        let Some(TopCommand::Workflows(group)) = cli.command else {
            panic!("not `workflows`: {line}");
        };
        let Some(WorkflowsCommand::StrataDeploy(args)) = group.command else {
            panic!("not `strata-deploy`: {line}");
        };
        super::plan(&args, None).unwrap_or_else(|err| panic!("{line}: {}", err.message()))
    }

    #[test]
    fn deploy_resume_commands_parse_back_into_the_same_plan() {
        let remaining = vec![DeploySource {
            resource: DeployResource::SecurityRules,
            path: "my bundle/rules.yaml".to_owned(),
        }];
        let mut full = plan(true, &["Austin, TX", r"a\b", "-edge"]);
        full.explicit_files = remaining.clone();
        full.container = Some(Container::Folder("-Texas, West".to_owned()));
        full.position = Rulebase::Post;
        full.on_conflict = OnConflict::Skip;
        full.description = "-Ops' wave, 2".to_owned();
        full.admins = folders(&["Ops, Sec", "ops@example.com"]);
        full.wait = true;
        full.timeout = Duration::from_secs(60);
        full.poll_interval = Duration::from_secs(1);

        // Defaults, and no push: the push options stay out.
        let mut plain = plan(false, &[]);
        plain.explicit_files = remaining.clone();
        plain.container = Some(Container::Snippet("web".to_owned()));
        plain.on_conflict = OnConflict::Update;
        plain.description = "Strata deploy workflow".to_owned();

        let mut cli = crate::cli::command();
        for expected in [full, plain] {
            let line = build_resume_command(
                &expected,
                &remaining,
                &expected.commit_folders,
                Some("prod"),
            );
            assert_eq!(parsed_deploy(&mut cli, &line), expected, "{line}");
        }
    }

    #[test]
    fn recovery_commands_name_the_tenant_the_run_used() {
        let mobile = folders(&["Mobile Users"]);
        let mut p = plan(true, &[]);
        p.description = "Deploy".to_owned();
        let commit = build_commit_resume_command(&p, &mobile, Some("prod-east"));
        assert_eq!(
            commit,
            format!(
                "{PROGRAM} --tenant prod-east strata commit --folder 'Mobile Users' --description Deploy"
            )
        );
        let remaining = [DeploySource {
            resource: DeployResource::MobileUsersLocations,
            path: "bundle/locations.yaml".to_owned(),
        }];
        assert_eq!(
            build_resume_command(&p, &remaining, &mobile, Some("prod-east")),
            format!(
                "{PROGRAM} --tenant prod-east workflows strata-deploy --file mobile-users-locations=bundle/locations.yaml --on-conflict update --commit --commit-folder 'Mobile Users' --description Deploy"
            )
        );
        assert_eq!(
            enable_command(Some("prod-east")),
            format!("{PROGRAM} --tenant prod-east strata mobile-agent enablement enable")
        );
        assert_eq!(
            enable_command(None),
            format!("{PROGRAM} strata mobile-agent enablement enable")
        );

        // The global flag parses back, ahead of the same `strata commit`.
        use crate::cli::Cli;
        use clap::FromArgMatches;
        let mut cli = crate::cli::command();
        let words = posix_words(&commit).unwrap_or_else(|err| panic!("{err}"));
        let matches = cli
            .try_get_matches_from_mut(&words)
            .unwrap_or_else(|err| panic!("{commit}: {err}"));
        let parsed = Cli::from_arg_matches(&matches).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(parsed.global.tenant.as_deref(), Some("prod-east"));
        let (got_folders, got_description, ..) = parsed_commit(&mut cli, &commit);
        assert_eq!(got_folders, mobile);
        assert_eq!(got_description, "Deploy");
    }
}
