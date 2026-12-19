//! `airs workflows strata-deploy` (`scm workflows strata-deploy`):
//! declarative multi-step Strata Cloud Manager deployment workflow.
//!
//! Steps:
//! 1. Discover & validate YAML/JSON resource files from `--dir` and/or `--file <resource>=<path>`
//!    in deterministic dependency order (Objects → Identity → Network → Security).
//! 2. Load each resource collection into Strata Cloud Manager via the typed `scm-sdk 0.8.0`
//!    clients (honoring `--on-conflict error|skip|update`, `--position pre|post`, and container scoping).
//! 3. Optionally push candidate configuration (`--commit`) and wait for the commit job (`--wait`).
//!
//! Supports offline `--dry-run` (zero API calls, full local YAML + `scm-sdk` schema validation),
//! structured `pretty|table|json` receipts, and actionable `resumeCommands` on partial failure.

use super::{BANNER_SUBTITLE, BANNER_TITLE, StepReceipt, StepStatus, WorkflowStatus};
use crate::cli::WorkflowStrataDeployArgs;
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::commands::strata::network::core::execute_nat_load;
use crate::commands::strata::parse_positive_secs;
use crate::debug::DebugPolicy;
use crate::error::{CliError, InterruptContext, Operation};
use crate::gateway::{views, withhold};
use crate::json::OValue;
use crate::output::{self, Format, terminal_safe};
use crate::render::{pretty, table};
use crate::store::PROGRAM;
use crate::strata::bulk::{LoadReport, OnConflict, parse_load_items};
use crate::strata::container::{
    ContainerScope, apply_container_to_object, container_label, resolve_container,
    validate_explicit_container,
};
use crate::strata::crud::execute_load;
use crate::strata::input::parse_list;
use crate::strata::rulebase::{execute_rule_load, parse_rulebase};
use crate::strata::{connect, map_error, read_options, strip_id};
use scm::strata::JobPollOptions;
use scm::strata::operations::models::candidate_push::CandidatePushRequestModel;
use scm::strata::{Container, Rulebase, StrataClient};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

/// Ordered Strata resource kinds supported by `workflows strata-deploy`.
///
/// The discriminant order defines the deterministic dependency load order:
/// leaf objects -> groups -> identity -> network profiles/interfaces -> tunnels/zones/routers/rules -> security profiles -> security rulebases.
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

    fn wrapper_key(self) -> String {
        match self {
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
    let timeout = parse_positive_secs("--timeout", args.timeout.as_deref(), 300)?;
    let poll_interval = parse_positive_secs("--poll-interval", args.poll_interval.as_deref(), 5)?;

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

    let commit_folders = parse_list(&args.commit_folder);
    let admins = parse_list(&args.admin);
    let description = args
        .description
        .clone()
        .unwrap_or_else(|| "Strata deploy workflow".to_owned());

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

/// Validate every resource item locally against its exact `scm-sdk 0.8.0` CreateModel schema.
fn validate_source_offline(
    source: &DeploySource,
    container: Option<&Container>,
) -> Result<usize, CliError> {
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
        if let Some(c) = container {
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
    Ok(items.len())
}

fn check_model<T: DeserializeOwned>(item: &Map<String, Value>) -> Result<(), serde_json::Error> {
    let _: T = serde_json::from_value(Value::Object(item.clone()))?;
    Ok(())
}

fn validate_create_schema(
    resource: DeployResource,
    item: &Map<String, Value>,
) -> Result<(), serde_json::Error> {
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
    }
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

fn resolve_commit_folders(
    plan: &StrataDeployPlan,
    resolved_container: Option<&Container>,
) -> Result<Vec<String>, CliError> {
    if !plan.commit {
        return Ok(Vec::new());
    }
    if !plan.commit_folders.is_empty() {
        return Ok(plan.commit_folders.clone());
    }
    if let Some(Container::Folder(folder)) = resolved_container {
        return Ok(vec![folder.clone()]);
    }
    Err(CliError::usage(
        "--commit requires --folder <name>, tenant strataDefaultFolder, or explicit --commit-folder <name>",
    ))
}

fn build_resume_command(
    plan: &StrataDeployPlan,
    remaining: &[DeploySource],
    commit_only: bool,
) -> String {
    let mut parts = vec![
        PROGRAM.to_owned(),
        "workflows".to_owned(),
        "strata-deploy".to_owned(),
    ];
    if !commit_only {
        for src in remaining {
            parts.push("--file".to_owned());
            parts.push(format!("{}={}", src.resource.canonical_slug(), src.path));
        }
    }
    if let Some(ref c) = plan.container {
        match c {
            Container::Folder(f) => {
                parts.push("--folder".to_owned());
                parts.push(f.clone());
            }
            Container::Snippet(s) => {
                parts.push("--snippet".to_owned());
                parts.push(s.clone());
            }
            Container::Device(d) => {
                parts.push("--device".to_owned());
                parts.push(d.clone());
            }
            _ => {}
        }
    }
    parts.push("--on-conflict".to_owned());
    parts.push("update".to_owned());
    if plan.commit {
        parts.push("--commit".to_owned());
        for f in &plan.commit_folders {
            parts.push("--commit-folder".to_owned());
            parts.push(f.clone());
        }
        if plan.wait {
            parts.push("--wait".to_owned());
        }
    }
    parts.join(" ")
}

/// Execute a validated `strata-deploy` workflow.
pub async fn run(invocation: &mut Invocation, plan: StrataDeployPlan) -> Result<(), CliError> {
    let sources = resolve_sources(&plan)?;

    // Offline `--dry-run`: validate every YAML/JSON file and schema locally with zero network calls.
    if plan.dry_run {
        let fmt = plan.format.unwrap_or(Format::Pretty);
        let commit_folders = if plan.commit {
            resolve_commit_folders(&plan, plan.container.as_ref()).unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut steps = Vec::new();
        for src in &sources {
            let count = validate_source_offline(src, plan.container.as_ref())?;
            steps.push(StepReceipt {
                step: "validate_and_load",
                status: StepStatus::Planned,
                target: src.resource.canonical_slug().to_owned(),
                detail: format!("{count} item(s) validated from {}", src.path),
            });
        }
        if plan.commit {
            let target = if commit_folders.is_empty() {
                "(from tenant strataDefaultFolder)".to_owned()
            } else {
                commit_folders.join(", ")
            };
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
    let default_output = conn.config.default_output().map(str::to_owned);
    let default_folder = conn
        .config
        .effective_str("strataDefaultFolder")
        .map(str::to_owned);
    let fmt = output::resolve_tenant_default(plan.format, default_output.as_deref());

    let resolved_container = resolve_container(
        plan.container.clone(),
        ContainerScope::FolderSnippetDevice,
        default_folder.as_deref(),
    )?;
    let commit_folders = resolve_commit_folders(&plan, resolved_container.as_ref())?;

    // Phase 1: Validate every file offline BEFORE any writes.
    let mut validated_counts = Vec::with_capacity(sources.len());
    for src in &sources {
        let count = validate_source_offline(src, resolved_container.as_ref())?;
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

    // Phase 2: Load each resource collection in strict dependency order.
    let strata = &conn.clients.strata;
    let mut touched_folders: BTreeSet<String> = commit_folders.iter().cloned().collect();
    if let Some(Container::Folder(ref f)) = resolved_container {
        touched_folders.insert(f.clone());
    }

    for (idx, src) in sources.iter().enumerate() {
        match load_one_source(
            strata,
            invocation,
            src,
            resolved_container.clone(),
            default_folder.as_deref(),
            plan.position,
            plan.on_conflict,
        )
        .await
        {
            Ok(report) => {
                steps.push(StepReceipt {
                    step: "load",
                    status: StepStatus::Loaded,
                    target: src.resource.canonical_slug().to_owned(),
                    detail: format!(
                        "created={}, updated={}, skipped={} ({})",
                        report.created, report.updated, report.skipped, src.path
                    ),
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
                    resume_commands: vec![build_resume_command(&plan, &sources[idx..], false)],
                };
                render_deploy_receipt(invocation, &receipt, fmt)?;
                invocation.output.commit_data()?;
                return Err(err);
            }
        }
    }

    // Phase 3: Optional commit & wait.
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
        let opts = read_options()?;
        if plan.wait {
            let poll = JobPollOptions::new()
                .timeout(plan.timeout)
                .poll_interval(plan.poll_interval);
            match strata.commit_and_wait(&req, &poll, Some(&opts)).await {
                Ok((commit_resp, final_job)) => {
                    let jid = commit_resp.job_id.clone();
                    commit_job_id = Some(jid.clone());
                    let first_job = final_job.as_ref().and_then(|resp| resp.data.first());
                    let job_status = first_job.map(|j| j.status_str.as_str()).unwrap_or("FIN");
                    let job_result = first_job.map(|j| j.result_str.as_str()).unwrap_or("OK");
                    steps.push(StepReceipt {
                        step: "commit_and_wait",
                        status: StepStatus::Committed,
                        target: commit_folders.join(", "),
                        detail: format!(
                            "Job {jid} finished (status={job_status}, result={job_result})"
                        ),
                    });
                }
                Err(e) => {
                    let err = map_error(invocation, &e, Operation::Write, plan.timeout);
                    steps.push(StepReceipt {
                        step: "commit_and_wait",
                        status: StepStatus::Failed,
                        target: commit_folders.join(", "),
                        detail: error_summary(&err),
                    });
                    let receipt = StrataDeployReceipt {
                        status: WorkflowStatus::Failed,
                        dry_run: false,
                        container: resolved_container.as_ref().map(container_label),
                        position: plan.position.as_str().to_owned(),
                        commit_folders: commit_folders.clone(),
                        commit_job_id: None,
                        steps,
                        resume_commands: vec![format!(
                            "{PROGRAM} strata commit {} --description {:?} --wait",
                            commit_folders
                                .iter()
                                .map(|f| format!("--folder {f:?}"))
                                .collect::<Vec<_>>()
                                .join(" "),
                            plan.description
                        )],
                    };
                    render_deploy_receipt(invocation, &receipt, fmt)?;
                    invocation.output.commit_data()?;
                    return Err(err);
                }
            }
        } else {
            match strata.commit(&req, Some(&opts)).await {
                Ok(commit_resp) => {
                    let jid = commit_resp.job_id.clone();
                    commit_job_id = Some(jid.clone());
                    steps.push(StepReceipt {
                        step: "commit",
                        status: StepStatus::Committed,
                        target: commit_folders.join(", "),
                        detail: format!("Enqueued commit job {jid} (run `{PROGRAM} strata jobs wait {jid}` to monitor)"),
                    });
                }
                Err(e) => {
                    let err = map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET);
                    steps.push(StepReceipt {
                        step: "commit",
                        status: StepStatus::Failed,
                        target: commit_folders.join(", "),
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
                        resume_commands: vec![build_resume_command(&plan, &[], true)],
                    };
                    render_deploy_receipt(invocation, &receipt, fmt)?;
                    invocation.output.commit_data()?;
                    return Err(err);
                }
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

fn error_summary(err: &CliError) -> String {
    match err {
        CliError::Usage(msg) => msg.clone(),
        CliError::Operational(failure) => failure.message.clone(),
        CliError::Interrupted(_) => "Interrupted".to_owned(),
        CliError::Reported(code) => format!("Failed with exit code {code}"),
    }
}
