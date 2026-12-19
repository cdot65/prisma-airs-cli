//! CLI definitions for `airs strata network` (all 30 Strata Cloud Manager Network services,
//! `docs/STRATA_CLI_DESIGN.md` §6).

mod core;
mod interfaces;
mod routing;

pub use core::*;
pub use interfaces::*;
pub use routing::*;

use clap::{Args, Subcommand};

const NETWORK_EXAMPLES: &str = "Examples:
  $ airs strata network zones create --folder Texas --name trust --layer3 ethernet1/1,ethernet1/2
  $ airs strata network ike-crypto-profiles create --folder Texas --name ike-strong --dh-group group14 --encryption aes-256-cbc --hash sha256 --lifetime-hours 8
  $ airs strata network ipsec-tunnels create --folder Texas --name tun-hq --ike-gateway gw-hq --ipsec-crypto-profile ipsec-strong
  $ airs strata network nat-rules create --folder Texas --position pre --name snat-inet --from trust --to untrust --source 10.0.0.0/8 --destination any --source-translation-type dynamic-ip-and-port --source-interface ethernet1/1
  $ airs strata network ethernet-interfaces create --folder Texas --name ethernet1/1 --mode layer3 --ip 10.1.1.1/24 --management-profile mgmt-https
  $ airs strata network logical-routers create --folder Texas --name lr-main --routing-stack advanced --vrf name=default,interface=ethernet1/1";

#[derive(Args, Clone)]
#[command(after_help = NETWORK_EXAMPLES)]
pub struct NetworkGroup {
    #[command(subcommand)]
    pub command: Option<NetworkCommand>,
}

#[derive(Subcommand, Clone)]
pub enum NetworkCommand {
    // --- Part 1: Tunnels, zones, QoS, DNS, NAT, PBF (11 services) ---
    /// Manage IKE Crypto Profiles (`/config/network/v1/ike-crypto-profiles`)
    #[command(visible_alias = "ike-crypto-profile")]
    IkeCryptoProfiles(IkeCryptoProfilesGroup),
    /// Manage IKE Gateways (`/config/network/v1/ike-gateways`, 4-mode PSK secrets)
    #[command(visible_alias = "ike-gateway")]
    IkeGateways(IkeGatewaysGroup),
    /// Manage IPsec Crypto Profiles (`/config/network/v1/ipsec-crypto-profiles`)
    #[command(visible_alias = "ipsec-crypto-profile")]
    IpsecCryptoProfiles(IpsecCryptoProfilesGroup),
    /// Manage IPsec Tunnels (`/config/network/v1/ipsec-tunnels`)
    #[command(visible_alias = "ipsec-tunnel")]
    IpsecTunnels(IpsecTunnelsGroup),
    /// Manage Security Zones (`/config/network/v1/zones`)
    #[command(visible_aliases = ["security-zones", "zone", "security-zone"])]
    Zones(ZonesGroup),
    /// Manage Zone Protection Profiles (`/config/network/v1/zone-protection-profiles`)
    #[command(visible_alias = "zone-protection-profile")]
    ZoneProtectionProfiles(ZoneProtectionProfilesGroup),
    /// Manage QoS Profiles (`/config/network/v1/qos-profiles`)
    #[command(visible_alias = "qos-profile")]
    QosProfiles(QosProfilesGroup),
    /// Manage QoS Policy Rules (`/config/network/v1/qos-policy-rules`, supports `--position` and `move`)
    #[command(visible_aliases = ["qos-policy-rules", "qos-rule", "qos-policy-rule"])]
    QosRules(QosRulesGroup),
    /// Manage DNS Proxies (`/config/network/v1/dns-proxies`)
    #[command(visible_alias = "dns-proxy")]
    DnsProxies(DnsProxiesGroup),
    /// Manage NAT Rules (`/config/network/v1/nat-rules`, rulebase `--position pre|post`)
    #[command(visible_alias = "nat-rule")]
    NatRules(NatRulesGroup),
    /// Manage Policy-Based Forwarding Rules (`/config/network/v1/pbf-rules`)
    #[command(visible_alias = "pbf-rule")]
    PbfRules(PbfRulesGroup),

    // --- Part 2A: Interfaces (9 services) ---
    /// Manage Aggregate Interfaces (`/config/network/v1/aggregate-interfaces`)
    #[command(visible_alias = "aggregate-interface")]
    AggregateInterfaces(AggregateInterfacesGroup),
    /// Manage DHCP Interfaces (`/config/network/v1/dhcp-interfaces`)
    #[command(visible_alias = "dhcp-interface")]
    DhcpInterfaces(DhcpInterfacesGroup),
    /// Manage Ethernet Interfaces (`/config/network/v1/ethernet-interfaces`, 4-mode PPPoE password)
    #[command(visible_alias = "ethernet-interface")]
    EthernetInterfaces(EthernetInterfacesGroup),
    /// Manage Interface Management Profiles (`/config/network/v1/interface-management-profiles`)
    #[command(visible_alias = "interface-management-profile")]
    InterfaceManagementProfiles(InterfaceManagementProfilesGroup),
    /// Manage Layer 2 Subinterfaces (`/config/network/v1/layer2-subinterfaces`)
    #[command(visible_alias = "layer2-subinterface")]
    Layer2Subinterfaces(Layer2SubinterfacesGroup),
    /// Manage Layer 3 Subinterfaces (`/config/network/v1/layer3-subinterfaces`)
    #[command(visible_alias = "layer3-subinterface")]
    Layer3Subinterfaces(Layer3SubinterfacesGroup),
    /// Manage Loopback Interfaces (`/config/network/v1/loopback-interfaces`)
    #[command(visible_alias = "loopback-interface")]
    LoopbackInterfaces(LoopbackInterfacesGroup),
    /// Manage Tunnel Interfaces (`/config/network/v1/tunnel-interfaces`)
    #[command(visible_alias = "tunnel-interface")]
    TunnelInterfaces(TunnelInterfacesGroup),
    /// Manage VLAN Interfaces (`/config/network/v1/vlan-interfaces`)
    #[command(visible_alias = "vlan-interface")]
    VlanInterfaces(VlanInterfacesGroup),

    // --- Part 2B: Routing & BGP/OSPF (10 services) ---
    /// Manage Logical Routers (`/config/network/v1/logical-routers`)
    #[command(visible_alias = "logical-router")]
    LogicalRouters(LogicalRoutersGroup),
    /// Manage BGP Address Family Profiles (`/config/network/v1/bgp-address-family-profiles`)
    #[command(visible_alias = "bgp-address-family-profile")]
    BgpAddressFamilyProfiles(BgpAddressFamilyProfilesGroup),
    /// Manage BGP Auth Profiles (`/config/network/v1/bgp-auth-profiles`, 4-mode secret)
    #[command(visible_alias = "bgp-auth-profile")]
    BgpAuthProfiles(BgpAuthProfilesGroup),
    /// Manage BGP Filtering Profiles (`/config/network/v1/bgp-filtering-profiles`)
    #[command(visible_alias = "bgp-filtering-profile")]
    BgpFilteringProfiles(BgpFilteringProfilesGroup),
    /// Manage BGP Redistribution Profiles (`/config/network/v1/bgp-redistribution-profiles`)
    #[command(visible_alias = "bgp-redistribution-profile")]
    BgpRedistributionProfiles(BgpRedistributionProfilesGroup),
    /// Manage BGP Route Maps (`/config/network/v1/bgp-route-maps`)
    #[command(visible_alias = "bgp-route-map")]
    BgpRouteMaps(BgpRouteMapsGroup),
    /// Manage BGP Route Map Redistributions (`/config/network/v1/bgp-route-map-redistributions`)
    #[command(visible_alias = "bgp-route-map-redistribution")]
    BgpRouteMapRedistributions(BgpRouteMapRedistributionsGroup),
    /// Manage OSPF Auth Profiles (`/config/network/v1/ospf-auth-profiles`, 4-mode password/MD5 secrets)
    #[command(visible_alias = "ospf-auth-profile")]
    OspfAuthProfiles(OspfAuthProfilesGroup),
    /// Manage Route Access Lists (`/config/network/v1/route-access-lists`)
    #[command(visible_alias = "route-access-list")]
    RouteAccessLists(RouteAccessListsGroup),
    /// Manage Route Prefix Lists (`/config/network/v1/route-prefix-lists`)
    #[command(visible_alias = "route-prefix-list")]
    RoutePrefixLists(RoutePrefixListsGroup),
}
