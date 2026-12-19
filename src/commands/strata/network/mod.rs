//! Planning and execution for `airs strata network` (all 30 Strata Cloud Manager
//! Network services, `docs/STRATA_CLI_DESIGN.md` §6).

pub mod core;
pub mod interfaces;
pub mod routing;

use crate::cli::*;
use crate::commands::Invocation;
use crate::commands::strata::helpers::{
    ScopedGenericOp, dispatch_scoped_generic, impl_scoped_client, plan_scoped_backup,
    plan_scoped_delete, plan_scoped_get, plan_scoped_list, plan_scoped_load, validate_overrides,
};
use crate::commands::strata::{StrataPlan, validate_ref};
use crate::error::CliError;
use crate::output::Format;
use crate::strata::bulk::{BulkFormat, OnConflict};
use crate::strata::connect;
use crate::strata::container::{ContainerScope, validate_explicit_container};
use crate::strata::crud::{run_create, run_update};
use crate::strata::input::{
    SecretInput, parse_kv_object, parse_list, resolve_secret, validate_secret_flags,
};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::render::Column;
use crate::strata::rulebase::{parse_rulebase, validate_move_args};
use scm::strata::network::{
    AggregateInterfaceClient, BgpAddressFamilyProfileClient, BgpAuthProfileClient,
    BgpFilteringProfileClient, BgpRedistributionProfileClient, BgpRouteMapClient,
    BgpRouteMapRedistributionClient, DhcpInterfaceClient, DnsProxyClient, EthernetInterfaceClient,
    IkeCryptoProfileClient, IkeGatewayClient, InterfaceManagementProfileClient,
    IpsecCryptoProfileClient, IpsecTunnelClient, Layer2SubinterfaceClient,
    Layer3SubinterfaceClient, LogicalRouterClient, LoopbackInterfaceClient, OspfAuthProfileClient,
    PbfRuleClient, QosProfileClient, QosRuleClient, RouteAccessListClient, RoutePrefixListClient,
    SecurityZoneClient, TunnelInterfaceClient, VlanInterfaceClient, ZoneProtectionProfileClient,
    models,
};
use scm::strata::{Container, MoveDestination, Rulebase};
use serde_json::{Map, Value, json};

// ---------------------------------------------------------------------------
// Table column definitions
// ---------------------------------------------------------------------------

const COLS_BASIC: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Folder", "folder"),
];
const COLS_DESC: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Description", "description"),
    Column::new("Folder", "folder"),
];
const COLS_IFACE: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Comment", "comment"),
    Column::new("Folder", "folder"),
];
pub(crate) const COLS_NAT: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Type", "nat_type"),
    Column::new("Service", "service"),
    Column::new("Disabled", "disabled"),
];
pub(crate) const COLS_QOS_RULE: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Schedule", "schedule"),
    Column::new("Description", "description"),
];
const COLS_LR: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Stack", "routing_stack"),
    Column::new("Folder", "folder"),
];

// ---------------------------------------------------------------------------
// ScopedCrudClient implementations for all 29 standard FolderSnippetDevice clients
// ---------------------------------------------------------------------------

impl_scoped_client!(IkeCryptoProfileClient,
    create: models::ike_crypto_profile::IKECryptoProfileCreateModel,
    update: models::ike_crypto_profile::IKECryptoProfileUpdateModel,
    response: models::ike_crypto_profile::IKECryptoProfileResponseModel,
    singular: "ike-crypto-profile", plural: "ike-crypto-profiles",
    title: "Strata Network — IKE Crypto Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(IkeGatewayClient,
    create: models::ike_gateway::IKEGatewayCreateModel,
    update: models::ike_gateway::IKEGatewayUpdateModel,
    response: models::ike_gateway::IKEGatewayResponseModel,
    singular: "ike-gateway", plural: "ike-gateways",
    title: "Strata Network — IKE Gateways",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(IpsecCryptoProfileClient,
    create: models::ipsec_crypto_profile::IPsecCryptoProfileCreateModel,
    update: models::ipsec_crypto_profile::IPsecCryptoProfileUpdateModel,
    response: models::ipsec_crypto_profile::IPsecCryptoProfileResponseModel,
    singular: "ipsec-crypto-profile", plural: "ipsec-crypto-profiles",
    title: "Strata Network — IPsec Crypto Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(IpsecTunnelClient,
    create: models::ipsec_tunnel::IPsecTunnelCreateModel,
    update: models::ipsec_tunnel::IPsecTunnelUpdateModel,
    response: models::ipsec_tunnel::IPsecTunnelResponseModel,
    singular: "ipsec-tunnel", plural: "ipsec-tunnels",
    title: "Strata Network — IPsec Tunnels",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(SecurityZoneClient,
    create: models::security_zone::SecurityZoneCreateModel,
    update: models::security_zone::SecurityZoneUpdateModel,
    response: models::security_zone::SecurityZoneResponseModel,
    singular: "zone", plural: "zones",
    title: "Strata Network — Security Zones",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(ZoneProtectionProfileClient,
    create: models::zone_protection_profile::ZoneProtectionProfileCreateModel,
    update: models::zone_protection_profile::ZoneProtectionProfileUpdateModel,
    response: models::zone_protection_profile::ZoneProtectionProfileResponseModel,
    singular: "zone-protection-profile", plural: "zone-protection-profiles",
    title: "Strata Network — Zone Protection Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_DESC);

impl_scoped_client!(QosProfileClient,
    create: models::qos_profile::QosProfileCreateModel,
    update: models::qos_profile::QosProfileUpdateModel,
    response: models::qos_profile::QosProfileResponseModel,
    singular: "qos-profile", plural: "qos-profiles",
    title: "Strata Network — QoS Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(QosRuleClient,
    create: models::qos_rule::QosRuleCreateModel,
    update: models::qos_rule::QosRuleUpdateModel,
    response: models::qos_rule::QosRuleResponseModel,
    singular: "qos-rule", plural: "qos-rules",
    title: "Strata Network — QoS Rules",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_QOS_RULE);

impl_scoped_client!(DnsProxyClient,
    create: models::dns_proxy::DnsProxyCreateModel,
    update: models::dns_proxy::DnsProxyUpdateModel,
    response: models::dns_proxy::DnsProxyResponseModel,
    singular: "dns-proxy", plural: "dns-proxies",
    title: "Strata Network — DNS Proxies",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(PbfRuleClient,
    create: models::pbf_rule::PbfRuleCreateModel,
    update: models::pbf_rule::PbfRuleUpdateModel,
    response: models::pbf_rule::PbfRuleResponseModel,
    singular: "pbf-rule", plural: "pbf-rules",
    title: "Strata Network — PBF Rules",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_DESC);

// Part 2A: 9 Interfaces
impl_scoped_client!(AggregateInterfaceClient,
    create: models::aggregate_interface::AggregateInterfaceCreateModel,
    update: models::aggregate_interface::AggregateInterfaceUpdateModel,
    response: models::aggregate_interface::AggregateInterfaceResponseModel,
    singular: "aggregate-interface", plural: "aggregate-interfaces",
    title: "Strata Network — Aggregate Interfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_IFACE);

impl_scoped_client!(DhcpInterfaceClient,
    create: models::dhcp_interface::DhcpInterfaceCreateModel,
    update: models::dhcp_interface::DhcpInterfaceUpdateModel,
    response: models::dhcp_interface::DhcpInterfaceResponseModel,
    singular: "dhcp-interface", plural: "dhcp-interfaces",
    title: "Strata Network — DHCP Interfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(EthernetInterfaceClient,
    create: models::ethernet_interface::EthernetInterfaceCreateModel,
    update: models::ethernet_interface::EthernetInterfaceUpdateModel,
    response: models::ethernet_interface::EthernetInterfaceResponseModel,
    singular: "ethernet-interface", plural: "ethernet-interfaces",
    title: "Strata Network — Ethernet Interfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_IFACE);

impl_scoped_client!(InterfaceManagementProfileClient,
    create: models::interface_management_profile::InterfaceManagementProfileCreateModel,
    update: models::interface_management_profile::InterfaceManagementProfileUpdateModel,
    response: models::interface_management_profile::InterfaceManagementProfileResponseModel,
    singular: "interface-management-profile", plural: "interface-management-profiles",
    title: "Strata Network — Interface Management Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(Layer2SubinterfaceClient,
    create: models::layer2_subinterface::Layer2SubinterfaceCreateModel,
    update: models::layer2_subinterface::Layer2SubinterfaceUpdateModel,
    response: models::layer2_subinterface::Layer2SubinterfaceResponseModel,
    singular: "layer2-subinterface", plural: "layer2-subinterfaces",
    title: "Strata Network — Layer 2 Subinterfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_IFACE);

impl_scoped_client!(Layer3SubinterfaceClient,
    create: models::layer3_subinterface::Layer3SubinterfaceCreateModel,
    update: models::layer3_subinterface::Layer3SubinterfaceUpdateModel,
    response: models::layer3_subinterface::Layer3SubinterfaceResponseModel,
    singular: "layer3-subinterface", plural: "layer3-subinterfaces",
    title: "Strata Network — Layer 3 Subinterfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_IFACE);

impl_scoped_client!(LoopbackInterfaceClient,
    create: models::loopback_interface::LoopbackInterfaceCreateModel,
    update: models::loopback_interface::LoopbackInterfaceUpdateModel,
    response: models::loopback_interface::LoopbackInterfaceResponseModel,
    singular: "loopback-interface", plural: "loopback-interfaces",
    title: "Strata Network — Loopback Interfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_IFACE);

impl_scoped_client!(TunnelInterfaceClient,
    create: models::tunnel_interface::TunnelInterfaceCreateModel,
    update: models::tunnel_interface::TunnelInterfaceUpdateModel,
    response: models::tunnel_interface::TunnelInterfaceResponseModel,
    singular: "tunnel-interface", plural: "tunnel-interfaces",
    title: "Strata Network — Tunnel Interfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_IFACE);

impl_scoped_client!(VlanInterfaceClient,
    create: models::vlan_interface::VlanInterfaceCreateModel,
    update: models::vlan_interface::VlanInterfaceUpdateModel,
    response: models::vlan_interface::VlanInterfaceResponseModel,
    singular: "vlan-interface", plural: "vlan-interfaces",
    title: "Strata Network — VLAN Interfaces",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_IFACE);

// Part 2B: 10 Routing & BGP/OSPF
impl_scoped_client!(LogicalRouterClient,
    create: models::logical_router::LogicalRouterCreateModel,
    update: models::logical_router::LogicalRouterUpdateModel,
    response: models::logical_router::LogicalRouterResponseModel,
    singular: "logical-router", plural: "logical-routers",
    title: "Strata Network — Logical Routers",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_LR);

impl_scoped_client!(BgpAddressFamilyProfileClient,
    create: models::bgp_address_family_profile::BgpAddressFamilyProfileCreateModel,
    update: models::bgp_address_family_profile::BgpAddressFamilyProfileUpdateModel,
    response: models::bgp_address_family_profile::BgpAddressFamilyProfileResponseModel,
    singular: "bgp-address-family-profile", plural: "bgp-address-family-profiles",
    title: "Strata Network — BGP Address Family Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(BgpAuthProfileClient,
    create: models::bgp_auth_profile::BgpAuthProfileCreateModel,
    update: models::bgp_auth_profile::BgpAuthProfileUpdateModel,
    response: models::bgp_auth_profile::BgpAuthProfileResponseModel,
    singular: "bgp-auth-profile", plural: "bgp-auth-profiles",
    title: "Strata Network — BGP Auth Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(BgpFilteringProfileClient,
    create: models::bgp_filtering_profile::BgpFilteringProfileCreateModel,
    update: models::bgp_filtering_profile::BgpFilteringProfileUpdateModel,
    response: models::bgp_filtering_profile::BgpFilteringProfileResponseModel,
    singular: "bgp-filtering-profile", plural: "bgp-filtering-profiles",
    title: "Strata Network — BGP Filtering Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(BgpRedistributionProfileClient,
    create: models::bgp_redistribution_profile::BgpRedistributionProfileCreateModel,
    update: models::bgp_redistribution_profile::BgpRedistributionProfileUpdateModel,
    response: models::bgp_redistribution_profile::BgpRedistributionProfileResponseModel,
    singular: "bgp-redistribution-profile", plural: "bgp-redistribution-profiles",
    title: "Strata Network — BGP Redistribution Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(BgpRouteMapClient,
    create: models::bgp_route_map::BgpRouteMapCreateModel,
    update: models::bgp_route_map::BgpRouteMapUpdateModel,
    response: models::bgp_route_map::BgpRouteMapResponseModel,
    singular: "bgp-route-map", plural: "bgp-route-maps",
    title: "Strata Network — BGP Route Maps",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(BgpRouteMapRedistributionClient,
    create: models::bgp_route_map_redistribution::BgpRouteMapRedistributionCreateModel,
    update: models::bgp_route_map_redistribution::BgpRouteMapRedistributionUpdateModel,
    response: models::bgp_route_map_redistribution::BgpRouteMapRedistributionResponseModel,
    singular: "bgp-route-map-redistribution", plural: "bgp-route-map-redistributions",
    title: "Strata Network — BGP Route Map Redistributions",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(OspfAuthProfileClient,
    create: models::ospf_auth_profile::OspfAuthProfileCreateModel,
    update: models::ospf_auth_profile::OspfAuthProfileUpdateModel,
    response: models::ospf_auth_profile::OspfAuthProfileResponseModel,
    singular: "ospf-auth-profile", plural: "ospf-auth-profiles",
    title: "Strata Network — OSPF Auth Profiles",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_BASIC);

impl_scoped_client!(RouteAccessListClient,
    create: models::route_access_list::RouteAccessListCreateModel,
    update: models::route_access_list::RouteAccessListUpdateModel,
    response: models::route_access_list::RouteAccessListResponseModel,
    singular: "route-access-list", plural: "route-access-lists",
    title: "Strata Network — Route Access Lists",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_DESC);

impl_scoped_client!(RoutePrefixListClient,
    create: models::route_prefix_list::RoutePrefixListCreateModel,
    update: models::route_prefix_list::RoutePrefixListUpdateModel,
    response: models::route_prefix_list::RoutePrefixListResponseModel,
    singular: "route-prefix-list", plural: "route-prefix-lists",
    title: "Strata Network — Route Prefix Lists",
    scope: ContainerScope::FolderSnippetDevice, columns: COLS_DESC);

// ---------------------------------------------------------------------------
// Plan types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub enum ScopedNetworkKind {
    IkeCryptoProfile,
    IkeGateway,
    IpsecCryptoProfile,
    IpsecTunnel,
    Zone,
    ZoneProtectionProfile,
    QosProfile,
    QosRule,
    DnsProxy,
    PbfRule,
    AggregateInterface,
    DhcpInterface,
    EthernetInterface,
    InterfaceManagementProfile,
    Layer2Subinterface,
    Layer3Subinterface,
    LoopbackInterface,
    TunnelInterface,
    VlanInterface,
    LogicalRouter,
    BgpAddressFamilyProfile,
    BgpAuthProfile,
    BgpFilteringProfile,
    BgpRedistributionProfile,
    BgpRouteMap,
    BgpRouteMapRedistribution,
    OspfAuthProfile,
    RouteAccessList,
    RoutePrefixList,
}

pub enum NetworkPlan {
    Generic {
        kind: ScopedNetworkKind,
        op: ScopedGenericOp,
    },
    // Part 1 custom create/update/special ops
    IkeCryptoCreate {
        container: Option<Container>,
        args: Box<IkeCryptoProfileCreateArgs>,
        format: Format,
    },
    IkeCryptoUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<IkeCryptoProfileUpdateArgs>,
        format: Format,
    },
    IkeGatewayCreate {
        container: Option<Container>,
        args: Box<IkeGatewayCreateArgs>,
        format: Format,
    },
    IkeGatewayUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<IkeGatewayUpdateArgs>,
        format: Format,
    },
    IpsecCryptoCreate {
        container: Option<Container>,
        args: Box<IpsecCryptoProfileCreateArgs>,
        format: Format,
    },
    IpsecCryptoUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<IpsecCryptoProfileUpdateArgs>,
        format: Format,
    },
    IpsecTunnelCreate {
        container: Option<Container>,
        args: Box<IpsecTunnelCreateArgs>,
        format: Format,
    },
    IpsecTunnelUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<IpsecTunnelUpdateArgs>,
        format: Format,
    },
    ZoneCreate {
        container: Option<Container>,
        args: Box<ZoneCreateArgs>,
        format: Format,
    },
    ZoneUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<ZoneUpdateArgs>,
        format: Format,
    },
    ZoneProtectionCreate {
        container: Option<Container>,
        args: Box<ZoneProtectionProfileCreateArgs>,
        format: Format,
    },
    ZoneProtectionUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<ZoneProtectionProfileUpdateArgs>,
        format: Format,
    },
    QosProfileCreate {
        container: Option<Container>,
        args: Box<QosProfileCreateArgs>,
        format: Format,
    },
    QosProfileUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<QosProfileUpdateArgs>,
        format: Format,
    },
    QosRuleList {
        container: Option<Container>,
        position: Option<Rulebase>,
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    QosRuleCreate {
        container: Option<Container>,
        args: Box<QosRuleCreateArgs>,
        format: Format,
    },
    QosRuleUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<QosRuleUpdateArgs>,
        format: Format,
    },
    QosRuleMove {
        reference: String,
        container: Option<Container>,
        position: Rulebase,
        destination: MoveDestination,
        destination_rule: Option<String>,
        format: Format,
    },
    DnsProxyCreate {
        container: Option<Container>,
        args: Box<DnsProxyCreateArgs>,
        format: Format,
    },
    DnsProxyUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<DnsProxyUpdateArgs>,
        format: Format,
    },
    NatRuleList {
        container: Option<Container>,
        position: Rulebase,
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    NatRuleGet {
        reference: String,
        container: Option<Container>,
        position: Rulebase,
        explicit_output: Option<Format>,
    },
    NatRuleCreate {
        container: Option<Container>,
        position: Rulebase,
        args: Box<NatRuleCreateArgs>,
        format: Format,
    },
    NatRuleUpdate {
        reference: String,
        container: Option<Container>,
        position: Rulebase,
        args: Box<NatRuleUpdateArgs>,
        format: Format,
    },
    NatRuleDelete {
        reference: String,
        container: Option<Container>,
        position: Rulebase,
        force: bool,
        format: Format,
    },
    NatRuleBackup {
        container: Option<Container>,
        position: Rulebase,
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    NatRuleLoad {
        container: Option<Container>,
        position: Rulebase,
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
    PbfRuleCreate {
        container: Option<Container>,
        args: Box<PbfRuleCreateArgs>,
        format: Format,
    },
    PbfRuleUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<PbfRuleUpdateArgs>,
        format: Format,
    },
    // Part 2A: 9 Interfaces
    AggregateCreate {
        container: Option<Container>,
        args: Box<AggregateInterfaceCreateArgs>,
        format: Format,
    },
    AggregateUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<AggregateInterfaceUpdateArgs>,
        format: Format,
    },
    DhcpCreate {
        container: Option<Container>,
        args: Box<DhcpInterfaceCreateArgs>,
        format: Format,
    },
    DhcpUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<DhcpInterfaceUpdateArgs>,
        format: Format,
    },
    EthernetCreate {
        container: Option<Container>,
        args: Box<EthernetInterfaceCreateArgs>,
        format: Format,
    },
    EthernetUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<EthernetInterfaceUpdateArgs>,
        format: Format,
    },
    IfaceMgmtCreate {
        container: Option<Container>,
        args: Box<InterfaceMgmtProfileCreateArgs>,
        format: Format,
    },
    IfaceMgmtUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<InterfaceMgmtProfileUpdateArgs>,
        format: Format,
    },
    Layer2SubCreate {
        container: Option<Container>,
        args: Box<Layer2SubinterfaceCreateArgs>,
        format: Format,
    },
    Layer2SubUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<Layer2SubinterfaceUpdateArgs>,
        format: Format,
    },
    Layer3SubCreate {
        container: Option<Container>,
        args: Box<Layer3SubinterfaceCreateArgs>,
        format: Format,
    },
    Layer3SubUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<Layer3SubinterfaceUpdateArgs>,
        format: Format,
    },
    LoopbackCreate {
        container: Option<Container>,
        args: Box<LoopbackInterfaceCreateArgs>,
        format: Format,
    },
    LoopbackUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<LoopbackInterfaceUpdateArgs>,
        format: Format,
    },
    TunnelCreate {
        container: Option<Container>,
        args: Box<TunnelInterfaceCreateArgs>,
        format: Format,
    },
    TunnelUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<TunnelInterfaceUpdateArgs>,
        format: Format,
    },
    VlanCreate {
        container: Option<Container>,
        args: Box<VlanInterfaceCreateArgs>,
        format: Format,
    },
    VlanUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<VlanInterfaceUpdateArgs>,
        format: Format,
    },
    // Part 2B: 10 Routing & BGP/OSPF
    LogicalRouterCreate {
        container: Option<Container>,
        args: Box<LogicalRouterCreateArgs>,
        format: Format,
    },
    LogicalRouterUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<LogicalRouterUpdateArgs>,
        format: Format,
    },
    BgpAfCreate {
        container: Option<Container>,
        args: Box<BgpAddressFamilyProfileCreateArgs>,
        format: Format,
    },
    BgpAfUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<BgpAddressFamilyProfileUpdateArgs>,
        format: Format,
    },
    BgpAuthCreate {
        container: Option<Container>,
        args: Box<BgpAuthProfileCreateArgs>,
        format: Format,
    },
    BgpAuthUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<BgpAuthProfileUpdateArgs>,
        format: Format,
    },
    BgpFilterCreate {
        container: Option<Container>,
        args: Box<BgpFilteringProfileCreateArgs>,
        format: Format,
    },
    BgpFilterUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<BgpFilteringProfileUpdateArgs>,
        format: Format,
    },
    BgpRedistCreate {
        container: Option<Container>,
        args: Box<BgpRedistributionProfileCreateArgs>,
        format: Format,
    },
    BgpRedistUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<BgpRedistributionProfileUpdateArgs>,
        format: Format,
    },
    BgpRouteMapCreate {
        container: Option<Container>,
        args: Box<BgpRouteMapCreateArgs>,
        format: Format,
    },
    BgpRouteMapUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<BgpRouteMapUpdateArgs>,
        format: Format,
    },
    BgpRouteMapRedistCreate {
        container: Option<Container>,
        args: Box<BgpRouteMapRedistCreateArgs>,
        format: Format,
    },
    BgpRouteMapRedistUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<BgpRouteMapRedistUpdateArgs>,
        format: Format,
    },
    OspfAuthCreate {
        container: Option<Container>,
        args: Box<OspfAuthProfileCreateArgs>,
        format: Format,
    },
    OspfAuthUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<OspfAuthProfileUpdateArgs>,
        format: Format,
    },
    RouteAclCreate {
        container: Option<Container>,
        args: Box<RouteAccessListCreateArgs>,
        format: Format,
    },
    RouteAclUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<RouteAccessListUpdateArgs>,
        format: Format,
    },
    RoutePrefixCreate {
        container: Option<Container>,
        args: Box<RoutePrefixListCreateArgs>,
        format: Format,
    },
    RoutePrefixUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<RoutePrefixListUpdateArgs>,
        format: Format,
    },
}

// ---------------------------------------------------------------------------
// Local planning (exit code 2 before touching tenant)
// ---------------------------------------------------------------------------

macro_rules! plan_std_network {
    ($group:expr, $slug:literal, $kind:expr, $cmd_enum:ident, $label:literal, $validate_c:expr, $validate_u:expr, $c_var:ident, $u_var:ident, $explicit_output:expr, $format:expr) => {{
        let scope = ContainerScope::FolderSnippetDevice;
        match &$group.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "network", $slug])),
            Some($cmd_enum::List(a)) => NetworkPlan::Generic {
                kind: $kind,
                op: plan_scoped_list(scope, a, $explicit_output)?,
            },
            Some($cmd_enum::Get(a)) => NetworkPlan::Generic {
                kind: $kind,
                op: plan_scoped_get(scope, a, $explicit_output)?,
            },
            Some($cmd_enum::Delete(a)) => NetworkPlan::Generic {
                kind: $kind,
                op: plan_scoped_delete(scope, a, $format)?,
            },
            Some($cmd_enum::Backup(a)) => NetworkPlan::Generic {
                kind: $kind,
                op: plan_scoped_backup(scope, a)?,
            },
            Some($cmd_enum::Load(a)) => NetworkPlan::Generic {
                kind: $kind,
                op: plan_scoped_load(scope, a, $format)?,
            },
            Some($cmd_enum::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                $validate_c(a)?;
                NetworkPlan::$c_var {
                    container,
                    args: a.clone(),
                    format: $format,
                }
            }
            Some($cmd_enum::Update(a)) => {
                let reference = validate_ref($label, &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                $validate_u(a)?;
                NetworkPlan::$u_var {
                    reference,
                    container,
                    args: a.clone(),
                    format: $format,
                }
            }
        }
    }};
}

pub fn plan(
    command: &NetworkCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let format = explicit_output.unwrap_or(Format::Pretty);
    let scope = ContainerScope::FolderSnippetDevice;
    let planned = match command {
        NetworkCommand::IkeCryptoProfiles(g) => plan_std_network!(
            g,
            "ike-crypto-profiles",
            ScopedNetworkKind::IkeCryptoProfile,
            IkeCryptoProfilesCommand,
            "IKE crypto profile",
            core::validate_ike_crypto_create,
            core::validate_ike_crypto_update,
            IkeCryptoCreate,
            IkeCryptoUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::IkeGateways(g) => plan_std_network!(
            g,
            "ike-gateways",
            ScopedNetworkKind::IkeGateway,
            IkeGatewaysCommand,
            "IKE gateway",
            core::validate_ike_gw_create,
            core::validate_ike_gw_update,
            IkeGatewayCreate,
            IkeGatewayUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::IpsecCryptoProfiles(g) => plan_std_network!(
            g,
            "ipsec-crypto-profiles",
            ScopedNetworkKind::IpsecCryptoProfile,
            IpsecCryptoProfilesCommand,
            "IPsec crypto profile",
            core::validate_ipsec_crypto_create,
            core::validate_ipsec_crypto_update,
            IpsecCryptoCreate,
            IpsecCryptoUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::IpsecTunnels(g) => plan_std_network!(
            g,
            "ipsec-tunnels",
            ScopedNetworkKind::IpsecTunnel,
            IpsecTunnelsCommand,
            "IPsec tunnel",
            core::validate_ipsec_tunnel_create,
            core::validate_ipsec_tunnel_update,
            IpsecTunnelCreate,
            IpsecTunnelUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::Zones(g) => plan_std_network!(
            g,
            "zones",
            ScopedNetworkKind::Zone,
            ZonesCommand,
            "security zone",
            core::validate_zone_create,
            core::validate_zone_update,
            ZoneCreate,
            ZoneUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::ZoneProtectionProfiles(g) => plan_std_network!(
            g,
            "zone-protection-profiles",
            ScopedNetworkKind::ZoneProtectionProfile,
            ZoneProtectionProfilesCommand,
            "zone protection profile",
            core::validate_zpp_create,
            core::validate_zpp_update,
            ZoneProtectionCreate,
            ZoneProtectionUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::QosProfiles(g) => plan_std_network!(
            g,
            "qos-profiles",
            ScopedNetworkKind::QosProfile,
            QosProfilesCommand,
            "QoS profile",
            core::validate_qos_profile_create,
            core::validate_qos_profile_update,
            QosProfileCreate,
            QosProfileUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::QosRules(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "network", "qos-rules"])),
            Some(QosRulesCommand::List(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let position = match a.position.as_deref() {
                    Some(p) => Some(parse_rulebase(Some(p))?),
                    None => None,
                };
                let query = ValidatedListQuery::parse(&a.list)?;
                NetworkPlan::QosRuleList {
                    container,
                    position,
                    query,
                    explicit_output,
                }
            }
            Some(QosRulesCommand::Get(a)) => NetworkPlan::Generic {
                kind: ScopedNetworkKind::QosRule,
                op: plan_scoped_get(scope, a, explicit_output)?,
            },
            Some(QosRulesCommand::Delete(a)) => NetworkPlan::Generic {
                kind: ScopedNetworkKind::QosRule,
                op: plan_scoped_delete(scope, a, format)?,
            },
            Some(QosRulesCommand::Backup(a)) => NetworkPlan::Generic {
                kind: ScopedNetworkKind::QosRule,
                op: plan_scoped_backup(scope, a)?,
            },
            Some(QosRulesCommand::Load(a)) => NetworkPlan::Generic {
                kind: ScopedNetworkKind::QosRule,
                op: plan_scoped_load(scope, a, format)?,
            },
            Some(QosRulesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                core::validate_qos_rule_create(a)?;
                NetworkPlan::QosRuleCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(QosRulesCommand::Update(a)) => {
                let reference = validate_ref("QoS rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                core::validate_qos_rule_update(a)?;
                NetworkPlan::QosRuleUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(QosRulesCommand::Move(a)) => {
                let reference = validate_ref("QoS rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                let (destination, destination_rule) =
                    validate_move_args(&a.destination, a.destination_rule.as_deref())?;
                NetworkPlan::QosRuleMove {
                    reference,
                    container,
                    position,
                    destination,
                    destination_rule,
                    format,
                }
            }
        },
        NetworkCommand::DnsProxies(g) => plan_std_network!(
            g,
            "dns-proxies",
            ScopedNetworkKind::DnsProxy,
            DnsProxiesCommand,
            "DNS proxy",
            core::validate_dns_proxy_create,
            core::validate_dns_proxy_update,
            DnsProxyCreate,
            DnsProxyUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::NatRules(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "network", "nat-rules"])),
            Some(NatRulesCommand::List(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                let query = ValidatedListQuery::parse(&a.list)?;
                NetworkPlan::NatRuleList {
                    container,
                    position,
                    query,
                    explicit_output,
                }
            }
            Some(NatRulesCommand::Get(a)) => {
                let reference = validate_ref("NAT rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                NetworkPlan::NatRuleGet {
                    reference,
                    container,
                    position,
                    explicit_output,
                }
            }
            Some(NatRulesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                core::validate_nat_create(a)?;
                NetworkPlan::NatRuleCreate {
                    container,
                    position,
                    args: a.clone(),
                    format,
                }
            }
            Some(NatRulesCommand::Update(a)) => {
                let reference = validate_ref("NAT rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                core::validate_nat_update(a)?;
                NetworkPlan::NatRuleUpdate {
                    reference,
                    container,
                    position,
                    args: a.clone(),
                    format,
                }
            }
            Some(NatRulesCommand::Delete(a)) => {
                let reference = validate_ref("NAT rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                NetworkPlan::NatRuleDelete {
                    reference,
                    container,
                    position,
                    force: a.force,
                    format,
                }
            }
            Some(NatRulesCommand::Backup(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                let bfmt =
                    BulkFormat::resolve(a.backup.format.as_deref(), a.backup.file.as_deref())?;
                NetworkPlan::NatRuleBackup {
                    container,
                    position,
                    args: a.backup.clone(),
                    format: bfmt,
                }
            }
            Some(NatRulesCommand::Load(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let position = parse_rulebase(a.position.as_deref())?;
                let on_conflict = OnConflict::parse(a.load.on_conflict.as_deref())?;
                NetworkPlan::NatRuleLoad {
                    container,
                    position,
                    args: a.load.clone(),
                    on_conflict,
                    format,
                }
            }
        },
        NetworkCommand::PbfRules(g) => plan_std_network!(
            g,
            "pbf-rules",
            ScopedNetworkKind::PbfRule,
            PbfRulesCommand,
            "PBF rule",
            core::validate_pbf_create,
            core::validate_pbf_update,
            PbfRuleCreate,
            PbfRuleUpdate,
            explicit_output,
            format
        ),
        // Part 2A: 9 Interfaces
        NetworkCommand::AggregateInterfaces(g) => plan_std_network!(
            g,
            "aggregate-interfaces",
            ScopedNetworkKind::AggregateInterface,
            AggregateInterfacesCommand,
            "aggregate interface",
            interfaces::validate_aggregate_create,
            interfaces::validate_aggregate_update,
            AggregateCreate,
            AggregateUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::DhcpInterfaces(g) => plan_std_network!(
            g,
            "dhcp-interfaces",
            ScopedNetworkKind::DhcpInterface,
            DhcpInterfacesCommand,
            "DHCP interface",
            interfaces::validate_dhcp_create,
            interfaces::validate_dhcp_update,
            DhcpCreate,
            DhcpUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::EthernetInterfaces(g) => plan_std_network!(
            g,
            "ethernet-interfaces",
            ScopedNetworkKind::EthernetInterface,
            EthernetInterfacesCommand,
            "ethernet interface",
            interfaces::validate_ethernet_create,
            interfaces::validate_ethernet_update,
            EthernetCreate,
            EthernetUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::InterfaceManagementProfiles(g) => plan_std_network!(
            g,
            "interface-management-profiles",
            ScopedNetworkKind::InterfaceManagementProfile,
            InterfaceManagementProfilesCommand,
            "interface management profile",
            interfaces::validate_iface_mgmt_create,
            interfaces::validate_iface_mgmt_update,
            IfaceMgmtCreate,
            IfaceMgmtUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::Layer2Subinterfaces(g) => plan_std_network!(
            g,
            "layer2-subinterfaces",
            ScopedNetworkKind::Layer2Subinterface,
            Layer2SubinterfacesCommand,
            "layer2 subinterface",
            interfaces::validate_l2_sub_create,
            interfaces::validate_l2_sub_update,
            Layer2SubCreate,
            Layer2SubUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::Layer3Subinterfaces(g) => plan_std_network!(
            g,
            "layer3-subinterfaces",
            ScopedNetworkKind::Layer3Subinterface,
            Layer3SubinterfacesCommand,
            "layer3 subinterface",
            interfaces::validate_l3_sub_create,
            interfaces::validate_l3_sub_update,
            Layer3SubCreate,
            Layer3SubUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::LoopbackInterfaces(g) => plan_std_network!(
            g,
            "loopback-interfaces",
            ScopedNetworkKind::LoopbackInterface,
            LoopbackInterfacesCommand,
            "loopback interface",
            interfaces::validate_loopback_create,
            interfaces::validate_loopback_update,
            LoopbackCreate,
            LoopbackUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::TunnelInterfaces(g) => plan_std_network!(
            g,
            "tunnel-interfaces",
            ScopedNetworkKind::TunnelInterface,
            TunnelInterfacesCommand,
            "tunnel interface",
            interfaces::validate_tunnel_create,
            interfaces::validate_tunnel_update,
            TunnelCreate,
            TunnelUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::VlanInterfaces(g) => plan_std_network!(
            g,
            "vlan-interfaces",
            ScopedNetworkKind::VlanInterface,
            VlanInterfacesCommand,
            "VLAN interface",
            interfaces::validate_vlan_create,
            interfaces::validate_vlan_update,
            VlanCreate,
            VlanUpdate,
            explicit_output,
            format
        ),
        // Part 2B: 10 Routing & BGP/OSPF
        NetworkCommand::LogicalRouters(g) => plan_std_network!(
            g,
            "logical-routers",
            ScopedNetworkKind::LogicalRouter,
            LogicalRoutersCommand,
            "logical router",
            routing::validate_lr_create,
            routing::validate_lr_update,
            LogicalRouterCreate,
            LogicalRouterUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::BgpAddressFamilyProfiles(g) => plan_std_network!(
            g,
            "bgp-address-family-profiles",
            ScopedNetworkKind::BgpAddressFamilyProfile,
            BgpAddressFamilyProfilesCommand,
            "BGP address family profile",
            routing::validate_bgp_af_create,
            routing::validate_bgp_af_update,
            BgpAfCreate,
            BgpAfUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::BgpAuthProfiles(g) => plan_std_network!(
            g,
            "bgp-auth-profiles",
            ScopedNetworkKind::BgpAuthProfile,
            BgpAuthProfilesCommand,
            "BGP auth profile",
            routing::validate_bgp_auth_create,
            routing::validate_bgp_auth_update,
            BgpAuthCreate,
            BgpAuthUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::BgpFilteringProfiles(g) => plan_std_network!(
            g,
            "bgp-filtering-profiles",
            ScopedNetworkKind::BgpFilteringProfile,
            BgpFilteringProfilesCommand,
            "BGP filtering profile",
            routing::validate_bgp_filter_create,
            routing::validate_bgp_filter_update,
            BgpFilterCreate,
            BgpFilterUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::BgpRedistributionProfiles(g) => plan_std_network!(
            g,
            "bgp-redistribution-profiles",
            ScopedNetworkKind::BgpRedistributionProfile,
            BgpRedistributionProfilesCommand,
            "BGP redistribution profile",
            routing::validate_bgp_redist_create,
            routing::validate_bgp_redist_update,
            BgpRedistCreate,
            BgpRedistUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::BgpRouteMaps(g) => plan_std_network!(
            g,
            "bgp-route-maps",
            ScopedNetworkKind::BgpRouteMap,
            BgpRouteMapsCommand,
            "BGP route map",
            routing::validate_bgp_rm_create,
            routing::validate_bgp_rm_update,
            BgpRouteMapCreate,
            BgpRouteMapUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::BgpRouteMapRedistributions(g) => plan_std_network!(
            g,
            "bgp-route-map-redistributions",
            ScopedNetworkKind::BgpRouteMapRedistribution,
            BgpRouteMapRedistributionsCommand,
            "BGP route map redistribution",
            routing::validate_bgp_rm_redist_create,
            routing::validate_bgp_rm_redist_update,
            BgpRouteMapRedistCreate,
            BgpRouteMapRedistUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::OspfAuthProfiles(g) => plan_std_network!(
            g,
            "ospf-auth-profiles",
            ScopedNetworkKind::OspfAuthProfile,
            OspfAuthProfilesCommand,
            "OSPF auth profile",
            routing::validate_ospf_auth_create,
            routing::validate_ospf_auth_update,
            OspfAuthCreate,
            OspfAuthUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::RouteAccessLists(g) => plan_std_network!(
            g,
            "route-access-lists",
            ScopedNetworkKind::RouteAccessList,
            RouteAccessListsCommand,
            "route access list",
            routing::validate_route_acl_create,
            routing::validate_route_acl_update,
            RouteAclCreate,
            RouteAclUpdate,
            explicit_output,
            format
        ),
        NetworkCommand::RoutePrefixLists(g) => plan_std_network!(
            g,
            "route-prefix-lists",
            ScopedNetworkKind::RoutePrefixList,
            RoutePrefixListsCommand,
            "route prefix list",
            routing::validate_route_prefix_create,
            routing::validate_route_prefix_update,
            RoutePrefixCreate,
            RoutePrefixUpdate,
            explicit_output,
            format
        ),
    };
    Ok(StrataPlan::Network(Box::new(planned)))
}

// ---------------------------------------------------------------------------
// Execution (resolves & registers ALL secrets BEFORE connect())
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: NetworkPlan) -> Result<(), CliError> {
    // Resolve and register all secrets into `invocation.secrets` BEFORE `connect()`
    // so `--debug` JSONL logs and error diagnostics always redact them.
    let (primary_secret, secondary_secret) = match &plan {
        NetworkPlan::IkeGatewayCreate { args, .. } => {
            let s = resolve_secret(
                &network_secret_spec(
                    "IKE pre-shared key",
                    "pre-shared-key",
                    args.pre_shared_key.as_deref(),
                    args.pre_shared_key_stdin,
                    args.pre_shared_key_file.as_deref(),
                    args.pre_shared_key_prompt,
                ),
                invocation,
            )?;
            (s, None)
        }
        NetworkPlan::IkeGatewayUpdate { args, .. } => {
            let s = resolve_secret(
                &network_secret_spec(
                    "IKE pre-shared key",
                    "pre-shared-key",
                    args.pre_shared_key.as_deref(),
                    args.pre_shared_key_stdin,
                    args.pre_shared_key_file.as_deref(),
                    args.pre_shared_key_prompt,
                ),
                invocation,
            )?;
            (s, None)
        }
        NetworkPlan::EthernetCreate { args, .. } => {
            interfaces::register_inline_pppoe_secret(args.pppoe.as_deref(), invocation);
            let s = resolve_secret(
                &network_secret_spec(
                    "PPPoE password",
                    "pppoe-password",
                    args.pppoe_password.as_deref(),
                    args.pppoe_password_stdin,
                    args.pppoe_password_file.as_deref(),
                    args.pppoe_password_prompt,
                ),
                invocation,
            )?;
            (s, None)
        }
        NetworkPlan::EthernetUpdate { args, .. } => {
            interfaces::register_inline_pppoe_secret(args.pppoe.as_deref(), invocation);
            let s = resolve_secret(
                &network_secret_spec(
                    "PPPoE password",
                    "pppoe-password",
                    args.pppoe_password.as_deref(),
                    args.pppoe_password_stdin,
                    args.pppoe_password_file.as_deref(),
                    args.pppoe_password_prompt,
                ),
                invocation,
            )?;
            (s, None)
        }
        NetworkPlan::BgpAuthCreate { args, .. } => {
            let s = resolve_secret(
                &network_secret_spec(
                    "BGP auth secret",
                    "secret",
                    args.secret.as_deref(),
                    args.secret_stdin,
                    args.secret_file.as_deref(),
                    args.secret_prompt,
                ),
                invocation,
            )?;
            (s, None)
        }
        NetworkPlan::BgpAuthUpdate { args, .. } => {
            let s = resolve_secret(
                &network_secret_spec(
                    "BGP auth secret",
                    "secret",
                    args.secret.as_deref(),
                    args.secret_stdin,
                    args.secret_file.as_deref(),
                    args.secret_prompt,
                ),
                invocation,
            )?;
            (s, None)
        }
        NetworkPlan::OspfAuthCreate { args, .. } => {
            routing::register_inline_ospf_md5_secrets(&args.md5, invocation);
            let s1 = resolve_secret(
                &network_secret_spec(
                    "OSPF auth password",
                    "password",
                    args.password.as_deref(),
                    args.password_stdin,
                    args.password_file.as_deref(),
                    args.password_prompt,
                ),
                invocation,
            )?;
            let s2 = resolve_secret(
                &network_secret_spec(
                    "OSPF MD5 key",
                    "md5-key",
                    args.md5_key.as_deref(),
                    args.md5_key_stdin,
                    args.md5_key_file.as_deref(),
                    args.md5_key_prompt,
                ),
                invocation,
            )?;
            (s1, s2)
        }
        NetworkPlan::OspfAuthUpdate { args, .. } => {
            routing::register_inline_ospf_md5_secrets(&args.md5, invocation);
            routing::register_inline_ospf_md5_secrets(&args.add_md5, invocation);
            let s1 = resolve_secret(
                &network_secret_spec(
                    "OSPF auth password",
                    "password",
                    args.password.as_deref(),
                    args.password_stdin,
                    args.password_file.as_deref(),
                    args.password_prompt,
                ),
                invocation,
            )?;
            let s2 = resolve_secret(
                &network_secret_spec(
                    "OSPF MD5 key",
                    "md5-key",
                    args.md5_key.as_deref(),
                    args.md5_key_stdin,
                    args.md5_key_file.as_deref(),
                    args.md5_key_prompt,
                ),
                invocation,
            )?;
            (s1, s2)
        }
        NetworkPlan::LogicalRouterCreate { args, .. } => {
            routing::register_inline_lr_secrets(&args.vrf, args.ospf.as_deref(), invocation);
            (None, None)
        }
        NetworkPlan::LogicalRouterUpdate { args, .. } => {
            routing::register_inline_lr_secrets(&args.vrf, args.ospf.as_deref(), invocation);
            routing::register_inline_lr_secrets(&args.add_vrf, None, invocation);
            (None, None)
        }
        _ => (None, None),
    };

    let conn = connect(invocation, None).await?;
    let default_output = conn.config.default_output().map(str::to_owned);
    let default_folder = conn
        .config
        .effective_str("strataDefaultFolder")
        .map(str::to_owned);
    let strata = &conn.clients.strata;

    match plan {
        NetworkPlan::Generic { kind, op } => {
            dispatch_generic(
                strata,
                invocation,
                default_folder.as_deref(),
                default_output.as_deref(),
                kind,
                op,
            )
            .await
        }
        // Part 1
        NetworkPlan::IkeCryptoCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.ike_crypto_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_ike_crypto_create(o, &args),
            )
            .await
        }
        NetworkPlan::IkeCryptoUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.ike_crypto_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_ike_crypto_update(o, &args),
            )
            .await
        }
        NetworkPlan::IkeGatewayCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.ike_gateways(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_ike_gw_create(o, &args, primary_secret.as_deref()),
            )
            .await
        }
        NetworkPlan::IkeGatewayUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.ike_gateways(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_ike_gw_update(o, &args, primary_secret.as_deref()),
            )
            .await
        }
        NetworkPlan::IpsecCryptoCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.ipsec_crypto_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_ipsec_crypto_create(o, &args),
            )
            .await
        }
        NetworkPlan::IpsecCryptoUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.ipsec_crypto_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_ipsec_crypto_update(o, &args),
            )
            .await
        }
        NetworkPlan::IpsecTunnelCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.ipsec_tunnels(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_ipsec_tunnel_create(o, &args),
            )
            .await
        }
        NetworkPlan::IpsecTunnelUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.ipsec_tunnels(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_ipsec_tunnel_update(o, &args),
            )
            .await
        }
        NetworkPlan::ZoneCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.security_zones(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_zone_create(o, &args),
            )
            .await
        }
        NetworkPlan::ZoneUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.security_zones(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_zone_update(o, &args),
            )
            .await
        }
        NetworkPlan::ZoneProtectionCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.zone_protection_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_zpp_create(o, &args),
            )
            .await
        }
        NetworkPlan::ZoneProtectionUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.zone_protection_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_zpp_update(o, &args),
            )
            .await
        }
        NetworkPlan::QosProfileCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.qos_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_qos_profile_create(o, &args),
            )
            .await
        }
        NetworkPlan::QosProfileUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.qos_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_qos_profile_update(o, &args),
            )
            .await
        }
        NetworkPlan::QosRuleList {
            container,
            position,
            query,
            explicit_output,
        } => {
            core::run_qos_rule_list(
                &strata.qos_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                position,
                &query,
                explicit_output,
                default_output.as_deref(),
            )
            .await
        }
        NetworkPlan::QosRuleCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.qos_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_qos_rule_create(o, &args),
            )
            .await
        }
        NetworkPlan::QosRuleUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.qos_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_qos_rule_update(o, &args),
            )
            .await
        }
        NetworkPlan::QosRuleMove {
            reference,
            container,
            position,
            destination,
            destination_rule,
            format,
        } => {
            core::run_qos_rule_move(
                &strata.qos_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                position,
                destination,
                destination_rule.as_deref(),
                format,
            )
            .await
        }
        NetworkPlan::DnsProxyCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.dns_proxies(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_dns_proxy_create(o, &args),
            )
            .await
        }
        NetworkPlan::DnsProxyUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.dns_proxies(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_dns_proxy_update(o, &args),
            )
            .await
        }
        NetworkPlan::NatRuleList {
            container,
            position,
            query,
            explicit_output,
        } => {
            core::run_nat_list(
                &strata.nat_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                position,
                &query,
                explicit_output,
                default_output.as_deref(),
            )
            .await
        }
        NetworkPlan::NatRuleGet {
            reference,
            container,
            position,
            explicit_output,
        } => {
            core::run_nat_get(
                &strata.nat_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                position,
                explicit_output,
                default_output.as_deref(),
            )
            .await
        }
        NetworkPlan::NatRuleCreate {
            container,
            position,
            args,
            format,
        } => {
            core::run_nat_create(
                &strata.nat_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                position,
                &args,
                format,
            )
            .await
        }
        NetworkPlan::NatRuleUpdate {
            reference,
            container,
            position,
            args,
            format,
        } => {
            core::run_nat_update(
                &strata.nat_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                position,
                &args,
                format,
            )
            .await
        }
        NetworkPlan::NatRuleDelete {
            reference,
            container,
            position,
            force,
            format,
        } => {
            core::run_nat_delete(
                &strata.nat_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                position,
                force,
                format,
            )
            .await
        }
        NetworkPlan::NatRuleBackup {
            container,
            position,
            args,
            format,
        } => {
            core::run_nat_backup(
                &strata.nat_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                position,
                &args,
                format,
            )
            .await
        }
        NetworkPlan::NatRuleLoad {
            container,
            position,
            args,
            on_conflict,
            format,
        } => {
            core::run_nat_load(
                &strata.nat_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                position,
                &args,
                on_conflict,
                format,
            )
            .await
        }
        NetworkPlan::PbfRuleCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.pbf_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::populate_pbf_create(o, &args),
            )
            .await
        }
        NetworkPlan::PbfRuleUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.pbf_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| core::mutate_pbf_update(o, &args),
            )
            .await
        }
        // Part 2A: 9 Interfaces
        NetworkPlan::AggregateCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.aggregate_interfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_aggregate_create(o, &args),
            )
            .await
        }
        NetworkPlan::AggregateUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.aggregate_interfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_aggregate_update(o, &args),
            )
            .await
        }
        NetworkPlan::DhcpCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.dhcp_interfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_dhcp_create(o, &args),
            )
            .await
        }
        NetworkPlan::DhcpUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.dhcp_interfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_dhcp_update(o, &args),
            )
            .await
        }
        NetworkPlan::EthernetCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.ethernet_interfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_ethernet_create(o, &args, primary_secret.as_deref()),
            )
            .await
        }
        NetworkPlan::EthernetUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.ethernet_interfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_ethernet_update(o, &args, primary_secret.as_deref()),
            )
            .await
        }
        NetworkPlan::IfaceMgmtCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.interface_management_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_iface_mgmt_create(o, &args),
            )
            .await
        }
        NetworkPlan::IfaceMgmtUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.interface_management_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_iface_mgmt_update(o, &args),
            )
            .await
        }
        NetworkPlan::Layer2SubCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.layer2_subinterfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_l2_sub_create(o, &args),
            )
            .await
        }
        NetworkPlan::Layer2SubUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.layer2_subinterfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_l2_sub_update(o, &args),
            )
            .await
        }
        NetworkPlan::Layer3SubCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.layer3_subinterfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_l3_sub_create(o, &args),
            )
            .await
        }
        NetworkPlan::Layer3SubUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.layer3_subinterfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_l3_sub_update(o, &args),
            )
            .await
        }
        NetworkPlan::LoopbackCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.loopback_interfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_loopback_create(o, &args),
            )
            .await
        }
        NetworkPlan::LoopbackUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.loopback_interfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_loopback_update(o, &args),
            )
            .await
        }
        NetworkPlan::TunnelCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.tunnel_interfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_tunnel_create(o, &args),
            )
            .await
        }
        NetworkPlan::TunnelUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.tunnel_interfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_tunnel_update(o, &args),
            )
            .await
        }
        NetworkPlan::VlanCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.vlan_interfaces(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::populate_vlan_create(o, &args),
            )
            .await
        }
        NetworkPlan::VlanUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.vlan_interfaces(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| interfaces::mutate_vlan_update(o, &args),
            )
            .await
        }
        // Part 2B: 10 Routing & BGP/OSPF
        NetworkPlan::LogicalRouterCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.logical_routers(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_lr_create(o, &args),
            )
            .await
        }
        NetworkPlan::LogicalRouterUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.logical_routers(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_lr_update(o, &args),
            )
            .await
        }
        NetworkPlan::BgpAfCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.bgp_address_family_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_bgp_af_create(o, &args),
            )
            .await
        }
        NetworkPlan::BgpAfUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.bgp_address_family_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_bgp_af_update(o, &args),
            )
            .await
        }
        NetworkPlan::BgpAuthCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.bgp_auth_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_bgp_auth_create(o, &args, primary_secret.as_deref()),
            )
            .await
        }
        NetworkPlan::BgpAuthUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.bgp_auth_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_bgp_auth_update(o, &args, primary_secret.as_deref()),
            )
            .await
        }
        NetworkPlan::BgpFilterCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.bgp_filtering_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_bgp_filter_create(o, &args),
            )
            .await
        }
        NetworkPlan::BgpFilterUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.bgp_filtering_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_bgp_filter_update(o, &args),
            )
            .await
        }
        NetworkPlan::BgpRedistCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.bgp_redistribution_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_bgp_redist_create(o, &args),
            )
            .await
        }
        NetworkPlan::BgpRedistUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.bgp_redistribution_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_bgp_redist_update(o, &args),
            )
            .await
        }
        NetworkPlan::BgpRouteMapCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.bgp_route_maps(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_bgp_rm_create(o, &args),
            )
            .await
        }
        NetworkPlan::BgpRouteMapUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.bgp_route_maps(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_bgp_rm_update(o, &args),
            )
            .await
        }
        NetworkPlan::BgpRouteMapRedistCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.bgp_route_map_redistributions(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_bgp_rm_redist_create(o, &args),
            )
            .await
        }
        NetworkPlan::BgpRouteMapRedistUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.bgp_route_map_redistributions(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_bgp_rm_redist_update(o, &args),
            )
            .await
        }
        NetworkPlan::OspfAuthCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.ospf_auth_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| {
                    routing::populate_ospf_auth_create(
                        o,
                        &args,
                        primary_secret.as_deref(),
                        secondary_secret.as_deref(),
                    )
                },
            )
            .await
        }
        NetworkPlan::OspfAuthUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.ospf_auth_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| {
                    routing::mutate_ospf_auth_update(
                        o,
                        &args,
                        primary_secret.as_deref(),
                        secondary_secret.as_deref(),
                    )
                },
            )
            .await
        }
        NetworkPlan::RouteAclCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.route_access_lists(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_route_acl_create(o, &args),
            )
            .await
        }
        NetworkPlan::RouteAclUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.route_access_lists(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_route_acl_update(o, &args),
            )
            .await
        }
        NetworkPlan::RoutePrefixCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.route_prefix_lists(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::populate_route_prefix_create(o, &args),
            )
            .await
        }
        NetworkPlan::RoutePrefixUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.route_prefix_lists(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |o| routing::mutate_route_prefix_update(o, &args),
            )
            .await
        }
    }
}

async fn dispatch_generic(
    strata: &scm::strata::StrataClient,
    invocation: &mut Invocation,
    default_folder: Option<&str>,
    default_output: Option<&str>,
    kind: ScopedNetworkKind,
    op: ScopedGenericOp,
) -> Result<(), CliError> {
    match kind {
        ScopedNetworkKind::IkeCryptoProfile => {
            dispatch_scoped_generic(
                &strata.ike_crypto_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::IkeGateway => {
            dispatch_scoped_generic(
                &strata.ike_gateways(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::IpsecCryptoProfile => {
            dispatch_scoped_generic(
                &strata.ipsec_crypto_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::IpsecTunnel => {
            dispatch_scoped_generic(
                &strata.ipsec_tunnels(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::Zone => {
            dispatch_scoped_generic(
                &strata.security_zones(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::ZoneProtectionProfile => {
            dispatch_scoped_generic(
                &strata.zone_protection_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::QosProfile => {
            dispatch_scoped_generic(
                &strata.qos_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::QosRule => {
            dispatch_scoped_generic(
                &strata.qos_rules(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::DnsProxy => {
            dispatch_scoped_generic(
                &strata.dns_proxies(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::PbfRule => {
            dispatch_scoped_generic(
                &strata.pbf_rules(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::AggregateInterface => {
            dispatch_scoped_generic(
                &strata.aggregate_interfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::DhcpInterface => {
            dispatch_scoped_generic(
                &strata.dhcp_interfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::EthernetInterface => {
            dispatch_scoped_generic(
                &strata.ethernet_interfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::InterfaceManagementProfile => {
            dispatch_scoped_generic(
                &strata.interface_management_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::Layer2Subinterface => {
            dispatch_scoped_generic(
                &strata.layer2_subinterfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::Layer3Subinterface => {
            dispatch_scoped_generic(
                &strata.layer3_subinterfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::LoopbackInterface => {
            dispatch_scoped_generic(
                &strata.loopback_interfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::TunnelInterface => {
            dispatch_scoped_generic(
                &strata.tunnel_interfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::VlanInterface => {
            dispatch_scoped_generic(
                &strata.vlan_interfaces(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::LogicalRouter => {
            dispatch_scoped_generic(
                &strata.logical_routers(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::BgpAddressFamilyProfile => {
            dispatch_scoped_generic(
                &strata.bgp_address_family_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::BgpAuthProfile => {
            dispatch_scoped_generic(
                &strata.bgp_auth_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::BgpFilteringProfile => {
            dispatch_scoped_generic(
                &strata.bgp_filtering_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::BgpRedistributionProfile => {
            dispatch_scoped_generic(
                &strata.bgp_redistribution_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::BgpRouteMap => {
            dispatch_scoped_generic(
                &strata.bgp_route_maps(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::BgpRouteMapRedistribution => {
            dispatch_scoped_generic(
                &strata.bgp_route_map_redistributions(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::OspfAuthProfile => {
            dispatch_scoped_generic(
                &strata.ospf_auth_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::RouteAccessList => {
            dispatch_scoped_generic(
                &strata.route_access_lists(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ScopedNetworkKind::RoutePrefixList => {
            dispatch_scoped_generic(
                &strata.route_prefix_lists(),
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
// Shared network validation, secret & structured item helpers
// ---------------------------------------------------------------------------

pub(crate) fn network_secret_spec<'a>(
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

pub(crate) fn validate_secret_combo(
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
    validate_secret_flags(&network_secret_spec(
        label, flag, argv, from_stdin, from_file, prompt,
    ))
}

pub(crate) fn validate_opt_clear(flag: &str, present: bool, clear: bool) -> Result<(), CliError> {
    if present && clear {
        return Err(CliError::usage(format!(
            "--{flag} cannot be combined with --clear-{flag}"
        )));
    }
    Ok(())
}

pub(crate) fn validate_enum_opt(
    flag: &str,
    value: Option<&str>,
    allowed: &[&str],
) -> Result<(), CliError> {
    if let Some(v) = value
        && !allowed.contains(&v)
    {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{v}': expected one of {}",
            allowed.join(", ")
        )));
    }
    Ok(())
}

pub(crate) fn validate_enum_list(
    flag: &str,
    raw: &[String],
    allowed: &[&str],
) -> Result<(), CliError> {
    for v in parse_list(raw) {
        if !allowed.contains(&v.as_str()) {
            return Err(CliError::usage(format!(
                "Invalid {flag} '{v}': expected one of {}",
                allowed.join(", ")
            )));
        }
    }
    Ok(())
}

pub(crate) fn parse_i64_range(flag: &str, raw: &str, min: i64, max: i64) -> Result<i64, CliError> {
    let v: i64 = raw
        .parse()
        .map_err(|_| CliError::usage(format!("Invalid {flag} '{raw}': expected integer")))?;
    if !(min..=max).contains(&v) {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{raw}': expected integer between {min} and {max}"
        )));
    }
    Ok(v)
}

pub(crate) fn validate_opt_i64_range(
    flag: &str,
    raw: Option<&str>,
    min: i64,
    max: i64,
) -> Result<(), CliError> {
    if let Some(v) = raw {
        parse_i64_range(flag, v, min, max)?;
    }
    Ok(())
}

pub(crate) fn parse_named_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_kv_object(spec, flag)?;
    if let Some(val) = map.get_mut("name")
        && let Value::Number(n) = val
    {
        *val = Value::String(n.to_string());
    }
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

/// Parse an entry spec whose `name` is a positive integer sequence number (`i64`).
pub(crate) fn parse_seq_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_kv_object(spec, flag)?;
    let seq = match map.get("name") {
        Some(Value::Number(n)) => n
            .as_i64()
            .ok_or_else(|| CliError::usage(format!("Invalid {flag}: 'name' must be an integer")))?,
        Some(Value::String(s)) => s
            .parse::<i64>()
            .map_err(|_| CliError::usage(format!("Invalid {flag}: 'name' must be an integer")))?,
        _ => {
            return Err(CliError::usage(format!(
                "Invalid {flag}: every item must specify an integer sequence name=<n>"
            )));
        }
    };
    if seq < 1 {
        return Err(CliError::usage(format!(
            "Invalid {flag}: sequence number 'name' must be >= 1"
        )));
    }
    map.insert("name".into(), json!(seq));
    Ok(map)
}

/// Apply replace / add-or-upsert / remove / clear edits to an array of integer-sequenced items.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_seq_item_edits<F>(
    obj: &mut Map<String, Value>,
    field: &str,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_label: &str,
    parse_fn: F,
) -> Result<(), CliError>
where
    F: Fn(&str, &str) -> Result<Map<String, Value>, CliError>,
{
    if clear {
        obj.remove(field);
        return Ok(());
    }
    if !replace.is_empty() {
        let mut items = Vec::with_capacity(replace.len());
        for spec in replace {
            items.push(Value::Object(parse_fn(spec, &format!("--{flag_label}"))?));
        }
        obj.insert(field.into(), Value::Array(items));
        return Ok(());
    }
    if add.is_empty() && remove.is_empty() {
        return Ok(());
    }
    let mut current: Vec<Value> = obj
        .get(field)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !remove.is_empty() {
        let mut ids = Vec::new();
        for raw in parse_list(remove) {
            ids.push(parse_i64_range(
                &format!("--remove-{flag_label}"),
                &raw,
                1,
                i64::MAX,
            )?);
        }
        current.retain(|entry| {
            entry
                .get("name")
                .and_then(Value::as_i64)
                .is_none_or(|n| !ids.contains(&n))
        });
    }
    for spec in add {
        let parsed = parse_fn(spec, &format!("--add-{flag_label}"))?;
        let seq = parsed.get("name").and_then(Value::as_i64);
        if let Some(pos) = seq.and_then(|s| {
            current
                .iter()
                .position(|item| item.get("name").and_then(Value::as_i64) == Some(s))
        }) {
            current[pos] = Value::Object(parsed);
        } else {
            current.push(Value::Object(parsed));
        }
    }
    obj.insert(field.into(), Value::Array(current));
    Ok(())
}

/// Convert static IP string list into `[{"name": "10.0.0.1/24"}, ...]`.
pub(crate) fn static_ip_entries(raw: &[String]) -> Value {
    let entries: Vec<Value> = parse_list(raw)
        .into_iter()
        .map(|ip| json!({ "name": ip }))
        .collect();
    Value::Array(entries)
}

/// Apply replace / add / remove / clear edits to an `[{"name": "<ip>"}]` array.
pub(crate) fn apply_static_ip_edits(
    obj: &mut Map<String, Value>,
    field: &str,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
) {
    if clear {
        obj.remove(field);
        return;
    }
    if !replace.is_empty() {
        obj.insert(field.into(), static_ip_entries(replace));
        return;
    }
    if add.is_empty() && remove.is_empty() {
        return;
    }
    let mut current: Vec<String> = obj
        .get(field)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.get("name").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    for item in parse_list(add) {
        if !current.contains(&item) {
            current.push(item);
        }
    }
    let removals = parse_list(remove);
    current.retain(|e| !removals.contains(e));
    let entries: Vec<Value> = current
        .into_iter()
        .map(|ip| json!({ "name": ip }))
        .collect();
    obj.insert(field.into(), Value::Array(entries));
}
