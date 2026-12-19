//! CLI definitions for `airs strata network` Part 2B — Routing & BGP/OSPF (10 services):
//! `logical-routers`, `bgp-address-family-profiles`, `bgp-auth-profiles`,
//! `bgp-filtering-profiles`, `bgp-redistribution-profiles`, `bgp-route-maps`,
//! `bgp-route-map-redistributions`, `ospf-auth-profiles`, `route-access-lists`,
//! and `route-prefix-lists`.

use crate::cli::{
    ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs,
    StrataOverridesArgs,
};
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// 21. logical-routers
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct LogicalRoutersGroup {
    #[command(subcommand)]
    pub command: Option<LogicalRoutersCommand>,
}

#[derive(Subcommand, Clone)]
pub enum LogicalRoutersCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<LogicalRouterCreateArgs>),
    Update(Box<LogicalRouterUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct LogicalRouterCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Logical router name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Routing stack: legacy or advanced
    #[arg(long, value_name = "legacy|advanced")]
    pub routing_stack: Option<String>,
    /// VRF spec (`name=default,interface=["ethernet1/1"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub vrf: Vec<String>,
    /// Shortcut: attach interface(s) to the `default` VRF (repeatable or comma-separated)
    #[arg(long, value_name = "iface")]
    pub default_vrf_interface: Vec<String>,
    /// Shortcut: IPv4 static route spec on `default` VRF (`name=r1,destination=0.0.0.0/0,interface=ethernet1/1,nexthop={"ip_address":"10.0.0.1"}` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub static_route: Vec<String>,
    /// Shortcut: BGP config on `default` VRF (`enable=true,router_id=10.0.0.1,local_as=65001` or JSON)
    #[arg(long, value_name = "spec")]
    pub bgp: Option<String>,
    /// Shortcut: OSPF config on `default` VRF (`enable=true,router_id=10.0.0.1` or JSON)
    #[arg(long, value_name = "spec")]
    pub ospf: Option<String>,
    /// Shortcut: ECMP config on `default` VRF (`enable=true,max_path=4` or JSON)
    #[arg(long, value_name = "spec")]
    pub ecmp: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct LogicalRouterUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "legacy|advanced")]
    pub routing_stack: Option<String>,
    #[arg(long, value_name = "spec")]
    pub vrf: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_vrf: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_vrf: Vec<String>,
    #[arg(long)]
    pub clear_vrfs: bool,
    #[arg(long, value_name = "iface")]
    pub add_default_vrf_interface: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub remove_default_vrf_interface: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_static_route: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_static_route: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub bgp: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ospf: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ecmp: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 22. bgp-address-family-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BgpAddressFamilyProfilesGroup {
    #[command(subcommand)]
    pub command: Option<BgpAddressFamilyProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BgpAddressFamilyProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<BgpAddressFamilyProfileCreateArgs>),
    Update(Box<BgpAddressFamilyProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BgpAddressFamilyProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// IPv4 unicast address-family config (`enable=true,as_override=true,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ipv4_unicast: Option<String>,
    /// IPv4 multicast address-family config (`enable=true,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ipv4_multicast: Option<String>,
    /// Shortcut on `ipv4.unicast`: enable address family (`true|false`)
    #[arg(long, value_name = "true|false")]
    pub enable: Option<String>,
    /// Shortcut on `ipv4.unicast`: AS override (`true|false`)
    #[arg(long, value_name = "true|false")]
    pub as_override: Option<String>,
    /// Shortcut on `ipv4.unicast`: originate default route (`true|false`)
    #[arg(long, value_name = "true|false")]
    pub default_originate: Option<String>,
    /// Shortcut on `ipv4.unicast`: default originate route-map name
    #[arg(long, value_name = "map")]
    pub default_originate_map: Option<String>,
    /// Shortcut on `ipv4.unicast`: route-reflector client (`true|false`)
    #[arg(long, value_name = "true|false")]
    pub route_reflector_client: Option<String>,
    /// Shortcut on `ipv4.unicast`: soft-reconfig with stored info (`true|false`)
    #[arg(long, value_name = "true|false")]
    pub soft_reconfig: Option<String>,
    /// Shortcut on `ipv4.unicast`: next-hop behavior (`self` or `self-force`)
    #[arg(long, value_name = "self|self-force")]
    pub next_hop: Option<String>,
    /// Shortcut on `ipv4.unicast`: remove private AS (`all` or `replace-as`)
    #[arg(long, value_name = "all|replace-as")]
    pub remove_private_as: Option<String>,
    /// Shortcut on `ipv4.unicast`: send community (`all`, `both`, `extended`, `large`, `standard`)
    #[arg(long, value_name = "mode")]
    pub send_community: Option<String>,
    /// Shortcut on `ipv4.unicast`: maximum prefix count
    #[arg(long, value_name = "n")]
    pub maximum_prefix_num: Option<String>,
    /// Shortcut on `ipv4.unicast`: maximum prefix warning threshold %
    #[arg(long, value_name = "pct")]
    pub maximum_prefix_threshold: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BgpAddressFamilyProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ipv4_unicast: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ipv4_multicast: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub enable: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub as_override: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub default_originate: Option<String>,
    #[arg(long, value_name = "map")]
    pub default_originate_map: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub route_reflector_client: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub soft_reconfig: Option<String>,
    #[arg(long, value_name = "self|self-force")]
    pub next_hop: Option<String>,
    #[arg(long, value_name = "all|replace-as")]
    pub remove_private_as: Option<String>,
    #[arg(long, value_name = "mode")]
    pub send_community: Option<String>,
    #[arg(long, value_name = "n")]
    pub maximum_prefix_num: Option<String>,
    #[arg(long, value_name = "pct")]
    pub maximum_prefix_threshold: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 23. bgp-auth-profiles (4-mode secret handling)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BgpAuthProfilesGroup {
    #[command(subcommand)]
    pub command: Option<BgpAuthProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BgpAuthProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<BgpAuthProfileCreateArgs>),
    Update(Box<BgpAuthProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BgpAuthProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// BGP MD5 secret on argv (emits warning; prefer `--secret-stdin` or `--secret-file`)
    #[arg(long, value_name = "secret")]
    pub secret: Option<String>,
    /// Read BGP MD5 secret from piped stdin
    #[arg(long)]
    pub secret_stdin: bool,
    /// Read BGP MD5 secret from a file
    #[arg(long, value_name = "path")]
    pub secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for BGP MD5 secret
    #[arg(long)]
    pub secret_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BgpAuthProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "secret")]
    pub secret: Option<String>,
    #[arg(long)]
    pub secret_stdin: bool,
    #[arg(long, value_name = "path")]
    pub secret_file: Option<String>,
    #[arg(long)]
    pub secret_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 24. bgp-filtering-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BgpFilteringProfilesGroup {
    #[command(subcommand)]
    pub command: Option<BgpFilteringProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BgpFilteringProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<BgpFilteringProfileCreateArgs>),
    Update(Box<BgpFilteringProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BgpFilteringProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Full `ipv4.unicast` filtering object (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ipv4_unicast: Option<String>,
    /// Full `ipv4.multicast` filtering object (`inherit=true,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ipv4_multicast: Option<String>,
    /// Shortcut: `ipv4.unicast.route_maps.inbound`
    #[arg(long, value_name = "map")]
    pub inbound_route_map: Option<String>,
    /// Shortcut: `ipv4.unicast.route_maps.outbound`
    #[arg(long, value_name = "map")]
    pub outbound_route_map: Option<String>,
    /// Shortcut: `ipv4.unicast.inbound_network_filters.prefix_list`
    #[arg(long, value_name = "list")]
    pub inbound_prefix_list: Option<String>,
    /// Shortcut: `ipv4.unicast.outbound_network_filters.prefix_list`
    #[arg(long, value_name = "list")]
    pub outbound_prefix_list: Option<String>,
    /// Shortcut: `ipv4.unicast.filter_list.inbound`
    #[arg(long, value_name = "list")]
    pub inbound_filter_list: Option<String>,
    /// Shortcut: `ipv4.unicast.filter_list.outbound`
    #[arg(long, value_name = "list")]
    pub outbound_filter_list: Option<String>,
    /// Shortcut: `ipv4.unicast.unsuppress_map`
    #[arg(long, value_name = "map")]
    pub unsuppress_map: Option<String>,
    /// Shortcut: `ipv4.multicast.inherit` (`true|false`)
    #[arg(long, value_name = "true|false")]
    pub multicast_inherit: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BgpFilteringProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ipv4_unicast: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ipv4_multicast: Option<String>,
    #[arg(long, value_name = "map")]
    pub inbound_route_map: Option<String>,
    #[arg(long, value_name = "map")]
    pub outbound_route_map: Option<String>,
    #[arg(long, value_name = "list")]
    pub inbound_prefix_list: Option<String>,
    #[arg(long, value_name = "list")]
    pub outbound_prefix_list: Option<String>,
    #[arg(long, value_name = "list")]
    pub inbound_filter_list: Option<String>,
    #[arg(long, value_name = "list")]
    pub outbound_filter_list: Option<String>,
    #[arg(long, value_name = "map")]
    pub unsuppress_map: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub multicast_inherit: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 25. bgp-redistribution-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BgpRedistributionProfilesGroup {
    #[command(subcommand)]
    pub command: Option<BgpRedistributionProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BgpRedistributionProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<BgpRedistributionProfileCreateArgs>),
    Update(Box<BgpRedistributionProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BgpRedistributionProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Connected route redistribution (`enable=true,metric=10,route_map=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub connected: Option<String>,
    /// Static route redistribution (`enable=true,metric=10,route_map=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub static_routes: Option<String>,
    /// OSPF route redistribution (`enable=true,metric=10,route_map=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ospf: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BgpRedistributionProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub connected: Option<String>,
    #[arg(long)]
    pub clear_connected: bool,
    #[arg(long, value_name = "spec")]
    pub static_routes: Option<String>,
    #[arg(long)]
    pub clear_static_routes: bool,
    #[arg(long, value_name = "spec")]
    pub ospf: Option<String>,
    #[arg(long)]
    pub clear_ospf: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 26. bgp-route-maps (integer sequence `name: i64`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BgpRouteMapsGroup {
    #[command(subcommand)]
    pub command: Option<BgpRouteMapsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BgpRouteMapsCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<BgpRouteMapCreateArgs>),
    Update(Box<BgpRouteMapUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BgpRouteMapCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Route map entry spec (`name=10,action=permit,description=...` or JSON, repeatable; `name` is integer sequence)
    #[arg(long, value_name = "spec")]
    pub entry: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BgpRouteMapUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub entry: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_entry: Vec<String>,
    #[arg(long, value_name = "seq")]
    pub remove_entry: Vec<String>,
    #[arg(long)]
    pub clear_entries: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 27. bgp-route-map-redistributions
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BgpRouteMapRedistributionsGroup {
    #[command(subcommand)]
    pub command: Option<BgpRouteMapRedistributionsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BgpRouteMapRedistributionsCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<BgpRouteMapRedistCreateArgs>),
    Update(Box<BgpRouteMapRedistUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BgpRouteMapRedistCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// BGP-to-OSPF route-map entry spec (`name=10,action=permit,...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub bgp_to_ospf: Vec<String>,
    /// BGP-to-RIB route-map entry spec (`name=10,action=permit,...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub bgp_to_rib: Vec<String>,
    /// Connected/Static-to-BGP route-map entry spec (repeatable)
    #[arg(long, value_name = "spec")]
    pub connected_static_to_bgp: Vec<String>,
    /// Connected/Static-to-OSPF route-map entry spec (repeatable)
    #[arg(long, value_name = "spec")]
    pub connected_static_to_ospf: Vec<String>,
    /// Connected/Static-to-RIB route-map entry spec (repeatable)
    #[arg(long, value_name = "spec")]
    pub connected_static_to_rib: Vec<String>,
    /// OSPF-to-BGP route-map entry spec (repeatable)
    #[arg(long, value_name = "spec")]
    pub ospf_to_bgp: Vec<String>,
    /// OSPF-to-RIB route-map entry spec (repeatable)
    #[arg(long, value_name = "spec")]
    pub ospf_to_rib: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BgpRouteMapRedistUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub bgp_to_ospf: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub bgp_to_rib: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub connected_static_to_bgp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub connected_static_to_ospf: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub connected_static_to_rib: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub ospf_to_bgp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub ospf_to_rib: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 28. ospf-auth-profiles (4-mode password & MD5 key secrets)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct OspfAuthProfilesGroup {
    #[command(subcommand)]
    pub command: Option<OspfAuthProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum OspfAuthProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<OspfAuthProfileCreateArgs>),
    Update(Box<OspfAuthProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct OspfAuthProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Simple OSPF auth password on argv (emits warning; prefer `--password-stdin` or `--password-file`)
    #[arg(long, value_name = "secret")]
    pub password: Option<String>,
    /// Read simple OSPF auth password from piped stdin
    #[arg(long)]
    pub password_stdin: bool,
    /// Read simple OSPF auth password from a file
    #[arg(long, value_name = "path")]
    pub password_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for OSPF auth password
    #[arg(long)]
    pub password_prompt: bool,
    /// MD5 key entry spec (`name=1,preferred=true[,key=...]` or JSON, repeatable; pair with `--md5-key-*` to avoid argv secrets)
    #[arg(long, value_name = "spec")]
    pub md5: Vec<String>,
    /// MD5 key secret on argv (applies to `--md5` entry without inline key; emits warning)
    #[arg(long, value_name = "secret")]
    pub md5_key: Option<String>,
    /// Read MD5 key secret from piped stdin
    #[arg(long)]
    pub md5_key_stdin: bool,
    /// Read MD5 key secret from a file
    #[arg(long, value_name = "path")]
    pub md5_key_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for MD5 key secret
    #[arg(long)]
    pub md5_key_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct OspfAuthProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "secret")]
    pub password: Option<String>,
    #[arg(long)]
    pub password_stdin: bool,
    #[arg(long, value_name = "path")]
    pub password_file: Option<String>,
    #[arg(long)]
    pub password_prompt: bool,
    #[arg(long)]
    pub clear_password: bool,
    #[arg(long, value_name = "spec")]
    pub md5: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_md5: Vec<String>,
    #[arg(long, value_name = "key-id")]
    pub remove_md5: Vec<String>,
    #[arg(long)]
    pub clear_md5: bool,
    #[arg(long, value_name = "secret")]
    pub md5_key: Option<String>,
    #[arg(long)]
    pub md5_key_stdin: bool,
    #[arg(long, value_name = "path")]
    pub md5_key_file: Option<String>,
    #[arg(long)]
    pub md5_key_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 29. route-access-lists (`type.ipv4.ipv4_entry`, integer seq `name: i64`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct RouteAccessListsGroup {
    #[command(subcommand)]
    pub command: Option<RouteAccessListsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum RouteAccessListsCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<RouteAccessListCreateArgs>),
    Update(Box<RouteAccessListUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct RouteAccessListCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// IPv4 ACL entry spec (`name=10,action=permit,source_address={"address":"10.0.0.0","wildcard":"0.255.255.255"}` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub entry: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct RouteAccessListUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "spec")]
    pub entry: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_entry: Vec<String>,
    #[arg(long, value_name = "seq")]
    pub remove_entry: Vec<String>,
    #[arg(long)]
    pub clear_entries: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 30. route-prefix-lists (`ipv4.ipv4_entry`, integer seq `name: i64`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct RoutePrefixListsGroup {
    #[command(subcommand)]
    pub command: Option<RoutePrefixListsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum RoutePrefixListsCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<RoutePrefixListCreateArgs>),
    Update(Box<RoutePrefixListUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct RoutePrefixListCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// IPv4 prefix-list entry spec (`name=10,action=permit,network=10.0.0.0/8[,ge=16,le=24]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub entry: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct RoutePrefixListUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "spec")]
    pub entry: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_entry: Vec<String>,
    #[arg(long, value_name = "seq")]
    pub remove_entry: Vec<String>,
    #[arg(long)]
    pub clear_entries: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
