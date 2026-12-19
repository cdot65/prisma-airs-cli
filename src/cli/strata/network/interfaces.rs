//! CLI definitions for `airs strata network` Part 2A — Interfaces (9 services):
//! `aggregate-interfaces`, `dhcp-interfaces`, `ethernet-interfaces`,
//! `interface-management-profiles`, `layer2-subinterfaces`, `layer3-subinterfaces`,
//! `loopback-interfaces`, `tunnel-interfaces`, and `vlan-interfaces`.

use crate::cli::{
    ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs,
    StrataOverridesArgs,
};
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// 12. aggregate-interfaces
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AggregateInterfacesGroup {
    #[command(subcommand)]
    pub command: Option<AggregateInterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AggregateInterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<AggregateInterfaceCreateArgs>),
    Update(Box<AggregateInterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AggregateInterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    /// Interface mode: layer2 or layer3
    #[arg(long, value_name = "layer2|layer3")]
    pub mode: Option<String>,
    /// Static IP addresses/CIDRs (`layer3.ip`, repeatable or comma-separated)
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    /// Layer 3 MTU
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    /// Interface management profile name (`layer3.interface_management_profile`)
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    /// Layer 2 VLAN tag (`layer2.vlan_tag`)
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    /// LACP config (`enable=true,mode=active,transmission_rate=fast,fast_failover=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub lacp: Option<String>,
    /// Static ARP entry spec (`name=10.0.0.2,hw_address=00:11:22:33:44:55` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    /// DHCP client config (`enable=true,create_default_route=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    /// DDNS config (`ddns_enabled=true,ddns_hostname=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AggregateInterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long)]
    pub clear_comment: bool,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "layer2|layer3")]
    pub mode: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_ip: Vec<String>,
    #[arg(long)]
    pub clear_ips: bool,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[arg(long)]
    pub clear_management_profile: bool,
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    #[arg(long, value_name = "spec")]
    pub lacp: Option<String>,
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_arp: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_arp: Vec<String>,
    #[arg(long)]
    pub clear_arp: bool,
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 13. dhcp-interfaces
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct DhcpInterfacesGroup {
    #[command(subcommand)]
    pub command: Option<DhcpInterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DhcpInterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<DhcpInterfaceCreateArgs>),
    Update(Box<DhcpInterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DhcpInterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Interface name (e.g. `ethernet1/1`, required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// DHCP server mode: auto, enabled, or disabled
    #[arg(long, value_name = "auto|enabled|disabled")]
    pub server_mode: Option<String>,
    /// DHCP server IP pools (repeatable or comma-separated ranges)
    #[arg(long, value_name = "range")]
    pub ip_pool: Vec<String>,
    /// Probe IP before assigning: true or false
    #[arg(long, value_name = "true|false")]
    pub probe_ip: Option<String>,
    /// Static DHCP reservation spec (`name=10.0.1.50,mac=00:11:22:33:44:55[,description=...]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub reserved: Vec<String>,
    /// DHCP server options (`gateway=...,subnet_mask=...,dns_suffix=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub server_option: Option<String>,
    /// DHCP relay server IPs (`relay.ip.server`, repeatable or comma-separated)
    #[arg(long, value_name = "ip")]
    pub relay_server: Vec<String>,
    /// Enable DHCP relay: true or false (`relay.ip.enabled`)
    #[arg(long, value_name = "true|false")]
    pub relay_enabled: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct DhcpInterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "auto|enabled|disabled")]
    pub server_mode: Option<String>,
    #[arg(long, value_name = "range")]
    pub ip_pool: Vec<String>,
    #[arg(long, value_name = "range")]
    pub add_ip_pool: Vec<String>,
    #[arg(long, value_name = "range")]
    pub remove_ip_pool: Vec<String>,
    #[arg(long)]
    pub clear_ip_pools: bool,
    #[arg(long, value_name = "true|false")]
    pub probe_ip: Option<String>,
    #[arg(long, value_name = "spec")]
    pub reserved: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_reserved: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_reserved: Vec<String>,
    #[arg(long)]
    pub clear_reserved: bool,
    #[arg(long, value_name = "spec")]
    pub server_option: Option<String>,
    #[arg(long, value_name = "ip")]
    pub relay_server: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub add_relay_server: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_relay_server: Vec<String>,
    #[arg(long, value_name = "true|false")]
    pub relay_enabled: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 14. ethernet-interfaces (4-mode PPPoE password secret)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct EthernetInterfacesGroup {
    #[command(subcommand)]
    pub command: Option<EthernetInterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum EthernetInterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<EthernetInterfaceCreateArgs>),
    Update(Box<EthernetInterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct EthernetInterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Interface name (e.g. `ethernet1/1`, required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    /// Link speed (e.g. `auto`, `10`, `100`, `1000`, `10000`, `40000`, `100000`)
    #[arg(long, value_name = "speed")]
    pub link_speed: Option<String>,
    /// Link duplex (e.g. `auto`, `half`, `full`)
    #[arg(long, value_name = "duplex")]
    pub link_duplex: Option<String>,
    /// Link state (e.g. `auto`, `up`, `down`)
    #[arg(long, value_name = "state")]
    pub link_state: Option<String>,
    /// Hardware slot number
    #[arg(long, value_name = "n")]
    pub slot: Option<String>,
    /// Interface mode: layer3, layer2, or tap
    #[arg(long, value_name = "layer3|layer2|tap")]
    pub mode: Option<String>,
    /// Static IP addresses/CIDRs (`layer3.ip`, repeatable or comma-separated)
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    /// Layer 3 MTU
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    /// Interface management profile name (`layer3.interface_management_profile`)
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    /// Layer 2 VLAN tag (`layer2.vlan_tag`)
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    /// Enable LLDP: true or false
    #[arg(long, value_name = "true|false")]
    pub lldp_enable: Option<String>,
    /// Allow untagged sub-interface: true or false
    #[arg(long, value_name = "true|false")]
    pub untagged_sub_interface: Option<String>,
    /// Static ARP entry spec (`name=10.0.0.2,hw_address=00:11:22:33:44:55` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    /// DHCP client config (`enable=true,create_default_route=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    /// DDNS config (`ddns_enabled=true,ddns_hostname=...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    /// IPv6 config (`enabled=true,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ipv6: Option<String>,
    /// PoE config (`poe_enabled=true,poe_rsvd_pwr=15` or JSON)
    #[arg(long, value_name = "spec")]
    pub poe: Option<String>,
    /// Adjust TCP MSS config (`enable=true,ipv4_mss_adjustment=40` or JSON)
    #[arg(long, value_name = "spec")]
    pub adjust_tcp_mss: Option<String>,
    /// Enable Bonjour reflector: true or false
    #[arg(long, value_name = "true|false")]
    pub bonjour_enable: Option<String>,
    /// Enable NDP proxy: true or false
    #[arg(long, value_name = "true|false")]
    pub ndp_proxy_enabled: Option<String>,
    /// PPPoE config (`username=isp,authentication=CHAP,enable=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub pppoe: Option<String>,
    /// PPPoE password on argv (emits warning; prefer `--pppoe-password-stdin` or `--pppoe-password-file`)
    #[arg(long, value_name = "secret")]
    pub pppoe_password: Option<String>,
    /// Read PPPoE password from piped stdin
    #[arg(long)]
    pub pppoe_password_stdin: bool,
    /// Read PPPoE password from a file
    #[arg(long, value_name = "path")]
    pub pppoe_password_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for PPPoE password
    #[arg(long)]
    pub pppoe_password_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct EthernetInterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long)]
    pub clear_comment: bool,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "speed")]
    pub link_speed: Option<String>,
    #[arg(long, value_name = "duplex")]
    pub link_duplex: Option<String>,
    #[arg(long, value_name = "state")]
    pub link_state: Option<String>,
    #[arg(long, value_name = "n")]
    pub slot: Option<String>,
    #[arg(long, value_name = "layer3|layer2|tap")]
    pub mode: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_ip: Vec<String>,
    #[arg(long)]
    pub clear_ips: bool,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[arg(long)]
    pub clear_management_profile: bool,
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub lldp_enable: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub untagged_sub_interface: Option<String>,
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_arp: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_arp: Vec<String>,
    #[arg(long)]
    pub clear_arp: bool,
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ipv6: Option<String>,
    #[arg(long, value_name = "spec")]
    pub poe: Option<String>,
    #[arg(long, value_name = "spec")]
    pub adjust_tcp_mss: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub bonjour_enable: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ndp_proxy_enabled: Option<String>,
    #[arg(long, value_name = "spec")]
    pub pppoe: Option<String>,
    #[arg(long)]
    pub clear_pppoe: bool,
    #[arg(long, value_name = "secret")]
    pub pppoe_password: Option<String>,
    #[arg(long)]
    pub pppoe_password_stdin: bool,
    #[arg(long, value_name = "path")]
    pub pppoe_password_file: Option<String>,
    #[arg(long)]
    pub pppoe_password_prompt: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 15. interface-management-profiles (kebab-case wire keys)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct InterfaceManagementProfilesGroup {
    #[command(subcommand)]
    pub command: Option<InterfaceManagementProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum InterfaceManagementProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<InterfaceMgmtProfileCreateArgs>),
    Update(Box<InterfaceMgmtProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct InterfaceMgmtProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub http: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub http_ocsp: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub https: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ping: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub response_pages: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub snmp: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ssh: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub telnet: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub userid_service: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub userid_syslog_listener_ssl: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub userid_syslog_listener_udp: Option<String>,
    /// Permitted source IPs/CIDRs (`permitted-ip`, repeatable or comma-separated)
    #[arg(long, value_name = "cidr")]
    pub permitted_ip: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct InterfaceMgmtProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub http: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub http_ocsp: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub https: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ping: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub response_pages: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub snmp: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ssh: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub telnet: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub userid_service: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub userid_syslog_listener_ssl: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub userid_syslog_listener_udp: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub permitted_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_permitted_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_permitted_ip: Vec<String>,
    #[arg(long)]
    pub clear_permitted_ips: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 16. layer2-subinterfaces (required vlan_tag: String)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct Layer2SubinterfacesGroup {
    #[command(subcommand)]
    pub command: Option<Layer2SubinterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum Layer2SubinterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<Layer2SubinterfaceCreateArgs>),
    Update(Box<Layer2SubinterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct Layer2SubinterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Subinterface name (e.g. `ethernet1/1.100`, required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Required VLAN tag (e.g. `100`, required unless supplied via `--file`)
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    /// Parent interface name (e.g. `ethernet1/1`)
    #[arg(long, value_name = "iface")]
    pub parent_interface: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct Layer2SubinterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    #[arg(long, value_name = "iface")]
    pub parent_interface: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long)]
    pub clear_comment: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 17. layer3-subinterfaces
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct Layer3SubinterfacesGroup {
    #[command(subcommand)]
    pub command: Option<Layer3SubinterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum Layer3SubinterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<Layer3SubinterfaceCreateArgs>),
    Update(Box<Layer3SubinterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct Layer3SubinterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Parent interface name
    #[arg(long, value_name = "iface")]
    pub parent_interface: Option<String>,
    /// 802.1Q VLAN tag integer (`tag`, 1..=4096)
    #[arg(long, value_name = "n")]
    pub tag: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct Layer3SubinterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "iface")]
    pub parent_interface: Option<String>,
    #[arg(long, value_name = "n")]
    pub tag: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long)]
    pub clear_comment: bool,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_ip: Vec<String>,
    #[arg(long)]
    pub clear_ips: bool,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[arg(long)]
    pub clear_management_profile: bool,
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_arp: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_arp: Vec<String>,
    #[arg(long)]
    pub clear_arp: bool,
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 18. loopback-interfaces
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct LoopbackInterfacesGroup {
    #[command(subcommand)]
    pub command: Option<LoopbackInterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum LoopbackInterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<LoopbackInterfaceCreateArgs>),
    Update(Box<LoopbackInterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct LoopbackInterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    /// Enable IPv6: true or false (`ipv6.enabled`)
    #[arg(long, value_name = "true|false")]
    pub ipv6_enabled: Option<String>,
    /// IPv6 address specs (`name=2001:db8::1/128[,enable_on_interface=true]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub ipv6_address: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct LoopbackInterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long)]
    pub clear_comment: bool,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_ip: Vec<String>,
    #[arg(long)]
    pub clear_ips: bool,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[arg(long)]
    pub clear_management_profile: bool,
    #[arg(long, value_name = "true|false")]
    pub ipv6_enabled: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ipv6_address: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_ipv6_address: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_ipv6_address: Vec<String>,
    #[arg(long)]
    pub clear_ipv6: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 19. tunnel-interfaces
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct TunnelInterfacesGroup {
    #[command(subcommand)]
    pub command: Option<TunnelInterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum TunnelInterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<TunnelInterfaceCreateArgs>),
    Update(Box<TunnelInterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct TunnelInterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct TunnelInterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long)]
    pub clear_comment: bool,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_ip: Vec<String>,
    #[arg(long)]
    pub clear_ips: bool,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[arg(long)]
    pub clear_management_profile: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 20. vlan-interfaces
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct VlanInterfacesGroup {
    #[command(subcommand)]
    pub command: Option<VlanInterfacesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum VlanInterfacesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<VlanInterfaceCreateArgs>),
    Update(Box<VlanInterfaceUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct VlanInterfaceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    /// Static ARP entry spec (`name=10.0.0.2,hw_address=...,interface=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct VlanInterfaceUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub comment: Option<String>,
    #[arg(long)]
    pub clear_comment: bool,
    #[arg(long, value_name = "val")]
    pub default_value: Option<String>,
    #[arg(long, value_name = "tag")]
    pub vlan_tag: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub add_ip: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub remove_ip: Vec<String>,
    #[arg(long)]
    pub clear_ips: bool,
    #[arg(long, value_name = "bytes")]
    pub mtu: Option<String>,
    #[arg(long, value_name = "profile")]
    pub management_profile: Option<String>,
    #[arg(long)]
    pub clear_management_profile: bool,
    #[arg(long, value_name = "spec")]
    pub arp: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_arp: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_arp: Vec<String>,
    #[arg(long)]
    pub clear_arp: bool,
    #[arg(long, value_name = "spec")]
    pub dhcp_client: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ddns_config: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
