//! CLI definitions for `airs strata deployment` (all 7 Prisma Access Deployment services,
//! `docs/STRATA_CLI_DESIGN.md` §6).

use crate::cli::{
    ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs,
    StrataBackupArgs, StrataLoadArgs, StrataOverridesArgs, StrataSingletonLoadArgs,
};
use crate::strata::container::ContainerArgs;
use crate::strata::list_query::StrataListArgs;
use clap::{Args, Subcommand};

const DEPLOYMENT_EXAMPLES: &str = "Examples:
  $ airs strata deployment locations list --continent North\\ America --output table
  $ airs strata deployment remote-networks create --folder \"Remote Networks\" --name branch-nyc --region us-east-1 --ipsec-tunnel tun-nyc --spn-name us-east-spn --subnets 10.10.0.0/16
  $ airs strata deployment service-connections create --name dc-primary --region us-west-1 --ipsec-tunnel tun-dc1 --subnets 172.16.0.0/12 --source-nat true
  $ airs strata deployment bgp-routing update --routing-preference hot-potato-routing --backbone-routing asymmetric-routing-with-load-share
  $ airs strata deployment internal-dns-servers create --name corp-dns --primary 10.0.0.53 --secondary 10.0.0.54 --domain-name corp.local,internal.example
  $ airs strata deployment shared-infrastructure-settings get --output json
  $ airs strata deployment shared-infra update --add-connector-block 10.202.0.0/24 --dry-run --output json";

#[derive(Args, Clone)]
#[command(after_help = DEPLOYMENT_EXAMPLES)]
pub struct DeploymentGroup {
    #[command(subcommand)]
    pub command: Option<DeploymentCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DeploymentCommand {
    /// Manage Prisma Access Remote Networks (`/sse/config/v1/remote-networks`, dual-host SASE routing)
    #[command(visible_alias = "remote-network")]
    RemoteNetworks(RemoteNetworksGroup),
    /// Manage Prisma Access Service Connections (fixed folder `Service Connections`)
    #[command(visible_alias = "service-connection")]
    ServiceConnections(ServiceConnectionsGroup),
    /// Manage Prisma Access Bandwidth Allocations (unscoped, query-addressed delete)
    #[command(visible_alias = "bandwidth-allocation")]
    BandwidthAllocations(BandwidthAllocationsGroup),
    /// Manage singleton Prisma Access BGP Routing settings (`get`, `update`, `reset`)
    #[command(visible_alias = "bgp")]
    BgpRouting(BgpRoutingGroup),
    /// Manage Prisma Access Internal DNS Servers (unscoped)
    #[command(visible_alias = "internal-dns-server")]
    InternalDnsServers(InternalDnsServersGroup),
    /// Inspect Prisma Access Network Locations (read-only)
    #[command(visible_aliases = ["network-locations", "location", "network-location"])]
    Locations(LocationsGroup),
    /// Manage singleton Prisma Access Shared Infrastructure Settings (`get`, `update`, `backup`, `load`; the egress API key is always redacted)
    #[command(visible_aliases = ["shared-infrastructure", "shared-infra", "shared-infrastructure-setting"])]
    SharedInfrastructureSettings(SharedInfraGroup),
}

// ---------------------------------------------------------------------------
// 1. remote-networks
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct RemoteNetworksGroup {
    #[command(subcommand)]
    pub command: Option<RemoteNetworksCommand>,
}

#[derive(Subcommand, Clone)]
pub enum RemoteNetworksCommand {
    /// List remote networks
    List(ScopedListArgs),
    /// Get a remote network by name or UUID
    Get(ScopedGetArgs),
    /// Create a remote network
    Create(Box<RemoteNetworkCreateArgs>),
    /// Update a remote network (read-modify-write)
    Update(Box<RemoteNetworkUpdateArgs>),
    /// Delete a remote network
    Delete(ScopedDeleteArgs),
    /// Export remote networks as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load remote networks from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct RemoteNetworkCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Remote network name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Prisma Access compute region (required unless supplied via `--file`)
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// License type (e.g. `FWAAS-AGGREGATE`)
    #[arg(long, value_name = "type")]
    pub license_type: Option<String>,
    /// Service Processing Node (SPN) name (required for `FWAAS-AGGREGATE`)
    #[arg(long, value_name = "spn")]
    pub spn_name: Option<String>,
    /// Primary IPSec tunnel name
    #[arg(long, value_name = "tunnel")]
    pub ipsec_tunnel: Option<String>,
    /// Secondary IPSec tunnel name
    #[arg(long, value_name = "tunnel")]
    pub secondary_ipsec_tunnel: Option<String>,
    /// ECMP load balancing: enable or disable
    #[arg(long, value_name = "enable|disable")]
    pub ecmp_load_balancing: Option<String>,
    /// ECMP tunnel spec (`name=...,ipsec_tunnel=...,peer_as=...,local_ip_address=...,peer_ip_address=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub ecmp_tunnel: Vec<String>,
    /// Routed subnets (repeatable or comma-separated CIDRs)
    #[arg(long, value_name = "cidr")]
    pub subnets: Vec<String>,
    /// Primary BGP config (`enable=true,peer_as=65001,local_ip_address=...,peer_ip_address=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub bgp: Option<String>,
    /// Secondary BGP peer config (`local_ip_address=...,peer_ip_address=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub bgp_peer: Option<String>,
    /// Primary BGP MD5 auth secret on argv (emits warning; prefer `--bgp-secret-stdin` or `--bgp-secret-file`)
    #[arg(long, value_name = "secret")]
    pub bgp_secret: Option<String>,
    /// Read primary BGP MD5 auth secret from piped stdin
    #[arg(long)]
    pub bgp_secret_stdin: bool,
    /// Read primary BGP MD5 auth secret from a file
    #[arg(long, value_name = "path")]
    pub bgp_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for primary BGP secret
    #[arg(long)]
    pub bgp_secret_prompt: bool,
    /// Secondary BGP peer secret on argv (emits warning; prefer `--bgp-peer-secret-stdin` or `--bgp-peer-secret-file`)
    #[arg(long, value_name = "secret")]
    pub bgp_peer_secret: Option<String>,
    /// Read secondary BGP peer secret from piped stdin
    #[arg(long)]
    pub bgp_peer_secret_stdin: bool,
    /// Read secondary BGP peer secret from a file
    #[arg(long, value_name = "path")]
    pub bgp_peer_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for secondary BGP peer secret
    #[arg(long)]
    pub bgp_peer_secret_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct RemoteNetworkUpdateArgs {
    /// Remote network name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "type")]
    pub license_type: Option<String>,
    #[arg(long, value_name = "spn")]
    pub spn_name: Option<String>,
    #[arg(long)]
    pub clear_spn_name: bool,
    #[arg(long, value_name = "tunnel")]
    pub ipsec_tunnel: Option<String>,
    #[arg(long)]
    pub clear_ipsec_tunnel: bool,
    #[arg(long, value_name = "tunnel")]
    pub secondary_ipsec_tunnel: Option<String>,
    #[arg(long)]
    pub clear_secondary_ipsec_tunnel: bool,
    #[arg(long, value_name = "enable|disable")]
    pub ecmp_load_balancing: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ecmp_tunnel: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_ecmp_tunnel: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_ecmp_tunnel: Vec<String>,
    #[arg(long)]
    pub clear_ecmp_tunnels: bool,
    #[arg(long, value_name = "cidr")]
    pub subnets: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_subnet: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_subnet: Vec<String>,
    #[arg(long)]
    pub clear_subnets: bool,
    #[arg(long, value_name = "spec")]
    pub bgp: Option<String>,
    #[arg(long)]
    pub clear_bgp: bool,
    #[arg(long, value_name = "spec")]
    pub bgp_peer: Option<String>,
    #[arg(long)]
    pub clear_bgp_peer: bool,
    #[arg(long, value_name = "secret")]
    pub bgp_secret: Option<String>,
    #[arg(long)]
    pub bgp_secret_stdin: bool,
    #[arg(long, value_name = "path")]
    pub bgp_secret_file: Option<String>,
    #[arg(long)]
    pub bgp_secret_prompt: bool,
    #[arg(long, value_name = "secret")]
    pub bgp_peer_secret: Option<String>,
    #[arg(long)]
    pub bgp_peer_secret_stdin: bool,
    #[arg(long, value_name = "path")]
    pub bgp_peer_secret_file: Option<String>,
    #[arg(long)]
    pub bgp_peer_secret_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 2. service-connections (fixed folder = "Service Connections")
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ServiceConnectionsGroup {
    #[command(subcommand)]
    pub command: Option<ServiceConnectionsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ServiceConnectionsCommand {
    /// List service connections (fixed folder `Service Connections`)
    List(UnscopedListArgs),
    /// Get a service connection by name or UUID
    Get(UnscopedGetArgs),
    /// Create a service connection
    Create(Box<ServiceConnectionCreateArgs>),
    /// Update a service connection (read-modify-write)
    Update(Box<ServiceConnectionUpdateArgs>),
    /// Delete a service connection
    Delete(UnscopedDeleteArgs),
    /// Export service connections as YAML or JSON
    Backup(StrataBackupArgs),
    /// Load service connections from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ServiceConnectionCreateArgs {
    /// Service connection name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Prisma Access compute region (required unless supplied via `--file`)
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Primary IPSec tunnel name (required unless supplied via `--file`)
    #[arg(long, value_name = "tunnel")]
    pub ipsec_tunnel: Option<String>,
    /// Secondary IPSec tunnel name
    #[arg(long, value_name = "tunnel")]
    pub secondary_ipsec_tunnel: Option<String>,
    /// Backup service connection name (`backup_SC`)
    #[arg(long, value_name = "name")]
    pub backup_sc: Option<String>,
    /// NAT pool address object name
    #[arg(long, value_name = "pool")]
    pub nat_pool: Option<String>,
    /// No-export community: Disabled, Enabled-In, Enabled-Out, Enabled-Both
    #[arg(long, value_name = "mode")]
    pub no_export_community: Option<String>,
    /// Onboarding type: classic
    #[arg(long, value_name = "type")]
    pub onboarding_type: Option<String>,
    /// Enable source NAT: true or false
    #[arg(long, value_name = "true|false")]
    pub source_nat: Option<String>,
    /// Routed subnets (repeatable or comma-separated CIDRs)
    #[arg(long, value_name = "cidr")]
    pub subnets: Vec<String>,
    /// Primary BGP config (`enable=true,peer_as=65001,local_ip_address=...,peer_ip_address=...,fast_failover=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub bgp: Option<String>,
    /// Secondary BGP peer config (`local_ip_address=...,peer_ip_address=...,local_ipv6_address=...,peer_ipv6_address=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub bgp_peer: Option<String>,
    /// Primary BGP auth secret on argv (emits warning; prefer `--bgp-secret-stdin` or `--bgp-secret-file`)
    #[arg(long, value_name = "secret")]
    pub bgp_secret: Option<String>,
    /// Read primary BGP auth secret from piped stdin
    #[arg(long)]
    pub bgp_secret_stdin: bool,
    /// Read primary BGP auth secret from a file
    #[arg(long, value_name = "path")]
    pub bgp_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for primary BGP secret
    #[arg(long)]
    pub bgp_secret_prompt: bool,
    /// Secondary BGP peer secret on argv (emits warning; prefer `--bgp-peer-secret-stdin` or `--bgp-peer-secret-file`)
    #[arg(long, value_name = "secret")]
    pub bgp_peer_secret: Option<String>,
    /// Read secondary BGP peer secret from piped stdin
    #[arg(long)]
    pub bgp_peer_secret_stdin: bool,
    /// Read secondary BGP peer secret from a file
    #[arg(long, value_name = "path")]
    pub bgp_peer_secret_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for secondary BGP peer secret
    #[arg(long)]
    pub bgp_peer_secret_prompt: bool,
    /// Enable QoS: true or false
    #[arg(long, value_name = "true|false")]
    pub qos_enable: Option<String>,
    /// QoS profile name
    #[arg(long, value_name = "name")]
    pub qos_profile: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ServiceConnectionUpdateArgs {
    /// Service connection name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    #[arg(long, value_name = "tunnel")]
    pub ipsec_tunnel: Option<String>,
    #[arg(long, value_name = "tunnel")]
    pub secondary_ipsec_tunnel: Option<String>,
    #[arg(long)]
    pub clear_secondary_ipsec_tunnel: bool,
    #[arg(long, value_name = "name")]
    pub backup_sc: Option<String>,
    #[arg(long)]
    pub clear_backup_sc: bool,
    #[arg(long, value_name = "pool")]
    pub nat_pool: Option<String>,
    #[arg(long)]
    pub clear_nat_pool: bool,
    #[arg(long, value_name = "mode")]
    pub no_export_community: Option<String>,
    #[arg(long, value_name = "type")]
    pub onboarding_type: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub source_nat: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub subnets: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_subnet: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_subnet: Vec<String>,
    #[arg(long)]
    pub clear_subnets: bool,
    #[arg(long, value_name = "spec")]
    pub bgp: Option<String>,
    #[arg(long)]
    pub clear_bgp: bool,
    #[arg(long, value_name = "spec")]
    pub bgp_peer: Option<String>,
    #[arg(long)]
    pub clear_bgp_peer: bool,
    #[arg(long, value_name = "secret")]
    pub bgp_secret: Option<String>,
    #[arg(long)]
    pub bgp_secret_stdin: bool,
    #[arg(long, value_name = "path")]
    pub bgp_secret_file: Option<String>,
    #[arg(long)]
    pub bgp_secret_prompt: bool,
    #[arg(long, value_name = "secret")]
    pub bgp_peer_secret: Option<String>,
    #[arg(long)]
    pub bgp_peer_secret_stdin: bool,
    #[arg(long, value_name = "path")]
    pub bgp_peer_secret_file: Option<String>,
    #[arg(long)]
    pub bgp_peer_secret_prompt: bool,
    #[arg(long, value_name = "true|false")]
    pub qos_enable: Option<String>,
    #[arg(long, value_name = "name")]
    pub qos_profile: Option<String>,
    #[arg(long)]
    pub clear_qos: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 3. bandwidth-allocations (unscoped, query-addressed delete)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BandwidthAllocationsGroup {
    #[command(subcommand)]
    pub command: Option<BandwidthAllocationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BandwidthAllocationsCommand {
    /// List bandwidth allocations
    List(UnscopedListArgs),
    /// Get a bandwidth allocation by region name
    Get(BandwidthGetArgs),
    /// Create a bandwidth allocation
    Create(Box<BandwidthCreateArgs>),
    /// Update a bandwidth allocation by region name (read-modify-write)
    Update(Box<BandwidthUpdateArgs>),
    /// Delete a bandwidth allocation (`--name` + `--spn-name` query-addressed)
    Delete(BandwidthDeleteArgs),
    /// Export bandwidth allocations as YAML or JSON
    Backup(StrataBackupArgs),
    /// Load bandwidth allocations from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BandwidthGetArgs {
    /// Aggregated bandwidth region name
    #[arg(value_name = "name")]
    pub name: String,
}

#[derive(Args, Clone, Debug)]
pub struct BandwidthCreateArgs {
    /// Aggregated bandwidth region name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Allocated bandwidth in Mbps (required unless supplied via `--file`)
    #[arg(long, value_name = "mbps")]
    pub allocated_bandwidth: Option<String>,
    /// SPN names (`spn_name_list`, repeatable or comma-separated)
    #[arg(long, value_name = "spn")]
    pub spn_name: Vec<String>,
    /// Enable QoS: true or false
    #[arg(long, value_name = "true|false")]
    pub qos_enabled: Option<String>,
    /// Customized QoS: true or false
    #[arg(long, value_name = "true|false")]
    pub qos_customized: Option<String>,
    /// QoS guaranteed ratio (0–100)
    #[arg(long, value_name = "ratio")]
    pub qos_guaranteed_ratio: Option<String>,
    /// QoS profile name
    #[arg(long, value_name = "profile")]
    pub qos_profile: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BandwidthUpdateArgs {
    /// Aggregated bandwidth region name
    #[arg(value_name = "name")]
    pub name: String,
    /// Allocated bandwidth in Mbps
    #[arg(long, value_name = "mbps")]
    pub allocated_bandwidth: Option<String>,
    /// Replace SPN names
    #[arg(long, value_name = "spn")]
    pub spn_name: Vec<String>,
    /// Append SPN names
    #[arg(long, value_name = "spn")]
    pub add_spn_name: Vec<String>,
    /// Remove SPN names
    #[arg(long, value_name = "spn")]
    pub remove_spn_name: Vec<String>,
    /// Clear SPN names
    #[arg(long)]
    pub clear_spn_names: bool,
    #[arg(long, value_name = "true|false")]
    pub qos_enabled: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub qos_customized: Option<String>,
    #[arg(long, value_name = "ratio")]
    pub qos_guaranteed_ratio: Option<String>,
    #[arg(long, value_name = "profile")]
    pub qos_profile: Option<String>,
    #[arg(long)]
    pub clear_qos: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BandwidthDeleteArgs {
    /// Aggregated bandwidth region name
    #[arg(long, value_name = "name")]
    pub name: String,
    /// SPN names to remove (repeatable or comma-separated)
    #[arg(long, value_name = "spn", required = true)]
    pub spn_name: Vec<String>,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

// ---------------------------------------------------------------------------
// 4. bgp-routing (singleton)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct BgpRoutingGroup {
    #[command(subcommand)]
    pub command: Option<BgpRoutingCommand>,
}

#[derive(Subcommand, Clone)]
pub enum BgpRoutingCommand {
    /// Get the tenant's singleton BGP routing settings
    Get,
    /// Update singleton BGP routing settings (read-modify-write)
    Update(Box<BgpRoutingUpdateArgs>),
    /// Reset singleton BGP routing settings to Strata defaults
    Reset(BgpRoutingResetArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BgpRoutingUpdateArgs {
    /// Routing preference: default or hot-potato-routing
    #[arg(long, value_name = "default|hot-potato-routing")]
    pub routing_preference: Option<String>,
    /// Backbone routing mode: no-asymmetric-routing, asymmetric-routing-only, asymmetric-routing-with-load-share
    #[arg(long, value_name = "mode")]
    pub backbone_routing: Option<String>,
    /// Accept routes over service connections (`accept_route_over_SC`): true or false
    #[arg(long, value_name = "true|false")]
    pub accept_route_over_sc: Option<String>,
    /// Add host route to IKE peer: true or false
    #[arg(long, value_name = "true|false")]
    pub add_host_route_to_ike_peer: Option<String>,
    /// Withdraw static route: true or false
    #[arg(long, value_name = "true|false")]
    pub withdraw_static_route: Option<String>,
    /// Replace outbound routes for services (repeatable or comma-separated CIDRs)
    #[arg(long, value_name = "cidr")]
    pub outbound_route: Vec<String>,
    /// Append outbound routes for services
    #[arg(long, value_name = "cidr")]
    pub add_outbound_route: Vec<String>,
    /// Remove outbound routes for services
    #[arg(long, value_name = "cidr")]
    pub remove_outbound_route: Vec<String>,
    /// Clear outbound routes for services
    #[arg(long)]
    pub clear_outbound_routes: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BgpRoutingResetArgs {
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

// ---------------------------------------------------------------------------
// 5. internal-dns-servers (unscoped)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct InternalDnsServersGroup {
    #[command(subcommand)]
    pub command: Option<InternalDnsServersCommand>,
}

#[derive(Subcommand, Clone)]
pub enum InternalDnsServersCommand {
    /// List internal DNS servers
    List(UnscopedListArgs),
    /// Get an internal DNS server by name or UUID
    Get(UnscopedGetArgs),
    /// Create an internal DNS server
    Create(Box<InternalDnsCreateArgs>),
    /// Update an internal DNS server (read-modify-write)
    Update(Box<InternalDnsUpdateArgs>),
    /// Delete an internal DNS server
    Delete(UnscopedDeleteArgs),
    /// Export internal DNS servers as YAML or JSON
    Backup(StrataBackupArgs),
    /// Load internal DNS servers from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct InternalDnsCreateArgs {
    /// Internal DNS server object name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Primary DNS server IPv4 address (required unless supplied via `--file`)
    #[arg(long, value_name = "ip")]
    pub primary: Option<String>,
    /// Secondary DNS server IPv4 address
    #[arg(long, value_name = "ip")]
    pub secondary: Option<String>,
    /// Domain names resolved by this server (repeatable or comma-separated, required unless supplied via `--file`)
    #[arg(long, value_name = "domain")]
    pub domain_name: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct InternalDnsUpdateArgs {
    /// Internal DNS server name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "ip")]
    pub primary: Option<String>,
    #[arg(long, value_name = "ip")]
    pub secondary: Option<String>,
    #[arg(long)]
    pub clear_secondary: bool,
    /// Replace domain names
    #[arg(long, value_name = "domain")]
    pub domain_name: Vec<String>,
    /// Append domain names
    #[arg(long, value_name = "domain")]
    pub add_domain_name: Vec<String>,
    /// Remove domain names
    #[arg(long, value_name = "domain")]
    pub remove_domain_name: Vec<String>,
    /// Clear domain names
    #[arg(long)]
    pub clear_domain_names: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 6. locations (`network-locations`, read-only)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct LocationsGroup {
    #[command(subcommand)]
    pub command: Option<LocationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum LocationsCommand {
    /// List Prisma Access network locations
    List(LocationsListArgs),
    /// Get a Prisma Access network location by value (case-insensitive)
    Get(LocationsGetArgs),
}

#[derive(Args, Clone, Debug)]
pub struct LocationsListArgs {
    /// Optional case-insensitive filter on `continent`
    #[arg(long, value_name = "continent")]
    pub continent: Option<String>,
    /// Optional case-insensitive filter on `region`
    #[arg(long, value_name = "region")]
    pub region: Option<String>,
    /// Optional case-insensitive filter on `aggregate_region`
    #[arg(long, value_name = "agg")]
    pub aggregate_region: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct LocationsGetArgs {
    /// Location value identifier (e.g. `us-east`)
    #[arg(value_name = "value")]
    pub value: String,
}

// ---------------------------------------------------------------------------
// Shared unscoped verb args (reused by deployment & mobile-agent)
// ---------------------------------------------------------------------------

#[derive(Args, Clone, Debug)]
pub struct UnscopedListArgs {
    #[command(flatten)]
    pub list: StrataListArgs,
}

#[derive(Args, Clone, Debug)]
pub struct UnscopedGetArgs {
    /// Resource name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
}

#[derive(Args, Clone, Debug)]
pub struct UnscopedDeleteArgs {
    /// Resource name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

// ---------------------------------------------------------------------------
// 7. shared-infrastructure-settings (singleton)
// ---------------------------------------------------------------------------

const SHARED_INFRA_EXAMPLES: &str = "Examples:
  $ airs strata deployment shared-infrastructure-settings get --output json
  $ airs strata deployment shared-infra update --infra-bgp-as 65534 --output json
  $ airs strata deployment shared-infra update --add-connector-block 10.202.0.0/24 --dry-run --output json
  $ airs strata deployment shared-infra update --file shared-infra.json --dry-run --output json
  $ airs strata deployment shared-infra backup --file shared-infra.yaml
  $ airs strata deployment shared-infra load --file shared-infra.yaml --dry-run --output json";

#[derive(Args, Clone)]
#[command(after_help = SHARED_INFRA_EXAMPLES)]
pub struct SharedInfraGroup {
    #[command(subcommand)]
    pub command: Option<SharedInfraCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SharedInfraCommand {
    /// Get the tenant's singleton shared infrastructure settings (`api_key` redacted)
    Get,
    /// Update the six writable shared infrastructure settings (read-modify-write, non-replayable `PUT`; none when nothing changes)
    Update(Box<SharedInfraUpdateArgs>),
    /// Export the six writable settings as one YAML or JSON object (`api_key` and read-only fields are never written)
    Backup(StrataBackupArgs),
    /// Apply the writable settings of a backup file: one `PUT` when they differ from the live settings, none otherwise
    Load(StrataSingletonLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct SharedInfraUpdateArgs {
    /// IPv4 infrastructure subnet CIDR
    #[arg(long, value_name = "cidr")]
    pub infrastructure_subnet: Option<String>,
    /// IPv6 infrastructure subnet CIDR
    #[arg(long, value_name = "cidr")]
    pub infrastructure_subnet_ipv6: Option<String>,
    /// Clear the IPv6 infrastructure subnet (sends `null`)
    #[arg(long)]
    pub clear_infrastructure_subnet_ipv6: bool,
    /// Infrastructure BGP autonomous system number
    #[arg(long, value_name = "asn")]
    pub infra_bgp_as: Option<String>,
    /// Egress IP notification webhook URL
    #[arg(long, value_name = "url")]
    pub egress_ip_notification_url: Option<String>,
    /// Clear the egress IP notification URL (sends `null`)
    #[arg(long)]
    pub clear_egress_ip_notification_url: bool,
    /// Replace the connector-to-connector CIDR blocks (`connector-connector-blocks`; repeatable or comma-separated, at most 100)
    #[arg(long, value_name = "cidr", aliases = ["connector-connector-block", "connector-connector-blocks"])]
    pub connector_block: Vec<String>,
    /// Append connector-to-connector CIDR blocks
    #[arg(long, value_name = "cidr")]
    pub add_connector_block: Vec<String>,
    /// Remove connector-to-connector CIDR blocks
    #[arg(long, value_name = "cidr")]
    pub remove_connector_block: Vec<String>,
    /// Clear the connector-to-connector CIDR blocks (sends `[]`)
    #[arg(long)]
    pub clear_connector_blocks: bool,
    /// Replace the connector-to-application CIDR blocks (`connector-application-blocks`; repeatable or comma-separated, at most 100)
    #[arg(long, value_name = "cidr", aliases = ["connector-application-block", "connector-application-blocks"])]
    pub application_block: Vec<String>,
    /// Append connector-to-application CIDR blocks
    #[arg(long, value_name = "cidr")]
    pub add_application_block: Vec<String>,
    /// Remove connector-to-application CIDR blocks
    #[arg(long, value_name = "cidr")]
    pub remove_application_block: Vec<String>,
    /// Clear the connector-to-application CIDR blocks (sends `[]`)
    #[arg(long)]
    pub clear_application_blocks: bool,
    /// Read the current settings and print the planned `PUT` body and changed fields without writing
    #[arg(long = "dry-run")]
    pub dry_run: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
