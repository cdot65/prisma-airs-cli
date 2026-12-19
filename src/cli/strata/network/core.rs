//! CLI definitions for `airs strata network` Part 1 (11 services):
//! `ike-crypto-profiles`, `ike-gateways`, `ipsec-crypto-profiles`, `ipsec-tunnels`,
//! `zones`, `zone-protection-profiles`, `qos-profiles`, `qos-rules`, `dns-proxies`,
//! `nat-rules`, and `pbf-rules`.

use crate::cli::{
    RulebaseBackupArgs, RulebaseDeleteArgs, RulebaseGetArgs, RulebaseListArgs, RulebaseLoadArgs,
    RulebaseMoveArgs, ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs,
    ScopedLoadArgs, StrataOverridesArgs,
};
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// 1. ike-crypto-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct IkeCryptoProfilesGroup {
    #[command(subcommand)]
    pub command: Option<IkeCryptoProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum IkeCryptoProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<IkeCryptoProfileCreateArgs>),
    Update(Box<IkeCryptoProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct IkeCryptoProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Diffie-Hellman groups: group1, group2, group5, group14, group19, group20 (repeatable or comma-separated)
    #[arg(long, value_name = "group")]
    pub dh_group: Vec<String>,
    /// Encryption algorithms: des, 3des, aes-128-cbc, aes-192-cbc, aes-256-cbc, aes-128-gcm, aes-256-gcm
    #[arg(long, value_name = "alg")]
    pub encryption: Vec<String>,
    /// Hash algorithms: md5, sha1, sha256, sha384, sha512, non-auth
    #[arg(long, value_name = "alg")]
    pub hash: Vec<String>,
    /// IKEv2 SA reauthentication interval multiple (0..=50)
    #[arg(long, value_name = "n")]
    pub authentication_multiple: Option<String>,
    /// Key lifetime in seconds (mutually exclusive with minutes/hours/days)
    #[arg(long, value_name = "secs")]
    pub lifetime_seconds: Option<String>,
    /// Key lifetime in minutes
    #[arg(long, value_name = "mins")]
    pub lifetime_minutes: Option<String>,
    /// Key lifetime in hours
    #[arg(long, value_name = "hrs")]
    pub lifetime_hours: Option<String>,
    /// Key lifetime in days
    #[arg(long, value_name = "days")]
    pub lifetime_days: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct IkeCryptoProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "group")]
    pub dh_group: Vec<String>,
    #[arg(long, value_name = "group")]
    pub add_dh_group: Vec<String>,
    #[arg(long, value_name = "group")]
    pub remove_dh_group: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub encryption: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub add_encryption: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub remove_encryption: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub hash: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub add_hash: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub remove_hash: Vec<String>,
    #[arg(long, value_name = "n")]
    pub authentication_multiple: Option<String>,
    #[arg(long)]
    pub clear_authentication_multiple: bool,
    #[arg(long, value_name = "secs")]
    pub lifetime_seconds: Option<String>,
    #[arg(long, value_name = "mins")]
    pub lifetime_minutes: Option<String>,
    #[arg(long, value_name = "hrs")]
    pub lifetime_hours: Option<String>,
    #[arg(long, value_name = "days")]
    pub lifetime_days: Option<String>,
    #[arg(long)]
    pub clear_lifetime: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 2. ike-gateways (4-mode PSK secret handling)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct IkeGatewaysGroup {
    #[command(subcommand)]
    pub command: Option<IkeGatewaysCommand>,
}

#[derive(Subcommand, Clone)]
pub enum IkeGatewaysCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<IkeGatewayCreateArgs>),
    Update(Box<IkeGatewayUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct IkeGatewayCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// IKE gateway name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Pre-shared key on argv (emits warning; prefer `--pre-shared-key-stdin` or `--pre-shared-key-file`)
    #[arg(long, value_name = "secret")]
    pub pre_shared_key: Option<String>,
    /// Read IKE pre-shared key from piped stdin
    #[arg(long)]
    pub pre_shared_key_stdin: bool,
    /// Read IKE pre-shared key from a file
    #[arg(long, value_name = "path")]
    pub pre_shared_key_file: Option<String>,
    /// Prompt interactively (hidden TTY input) for IKE pre-shared key
    #[arg(long)]
    pub pre_shared_key_prompt: bool,
    /// Certificate authentication config (`certificate_profile=...,allow_id_payload_mismatch=true,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub certificate_auth: Option<String>,
    /// Peer IP address (mutually exclusive with `--peer-fqdn` and `--peer-dynamic`)
    #[arg(long, value_name = "ip")]
    pub peer_ip: Option<String>,
    /// Peer FQDN
    #[arg(long, value_name = "fqdn")]
    pub peer_fqdn: Option<String>,
    /// Use dynamic peer address (`peer_address.dynamic = {}`)
    #[arg(long)]
    pub peer_dynamic: bool,
    /// IKE protocol version: ikev2-preferred, ikev1, or ikev2
    #[arg(long, value_name = "ikev2-preferred|ikev1|ikev2")]
    pub ike_version: Option<String>,
    /// IKEv1 crypto profile name
    #[arg(long, value_name = "profile")]
    pub ikev1_crypto_profile: Option<String>,
    /// Enable IKEv1 dead peer detection: true or false
    #[arg(long, value_name = "true|false")]
    pub ikev1_dpd: Option<String>,
    /// IKEv2 crypto profile name
    #[arg(long, value_name = "profile")]
    pub ikev2_crypto_profile: Option<String>,
    /// Enable IKEv2 dead peer detection: true or false
    #[arg(long, value_name = "true|false")]
    pub ikev2_dpd: Option<String>,
    /// Local ID type: ipaddr, keyid, fqdn, or ufqdn
    #[arg(long, value_name = "type")]
    pub local_id_type: Option<String>,
    /// Local ID value
    #[arg(long, value_name = "value")]
    pub local_id: Option<String>,
    /// Peer ID type: ipaddr, keyid, fqdn, or ufqdn
    #[arg(long, value_name = "type")]
    pub peer_id_type: Option<String>,
    /// Peer ID value
    #[arg(long, value_name = "value")]
    pub peer_id: Option<String>,
    /// Enable IKE fragmentation: true or false
    #[arg(long, value_name = "true|false")]
    pub fragmentation: Option<String>,
    /// Enable NAT traversal: true or false
    #[arg(long, value_name = "true|false")]
    pub nat_traversal: Option<String>,
    /// Enable passive mode: true or false
    #[arg(long, value_name = "true|false")]
    pub passive_mode: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct IkeGatewayUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "secret")]
    pub pre_shared_key: Option<String>,
    #[arg(long)]
    pub pre_shared_key_stdin: bool,
    #[arg(long, value_name = "path")]
    pub pre_shared_key_file: Option<String>,
    #[arg(long)]
    pub pre_shared_key_prompt: bool,
    #[arg(long, value_name = "spec")]
    pub certificate_auth: Option<String>,
    #[arg(long, value_name = "ip")]
    pub peer_ip: Option<String>,
    #[arg(long, value_name = "fqdn")]
    pub peer_fqdn: Option<String>,
    #[arg(long)]
    pub peer_dynamic: bool,
    #[arg(long, value_name = "ikev2-preferred|ikev1|ikev2")]
    pub ike_version: Option<String>,
    #[arg(long, value_name = "profile")]
    pub ikev1_crypto_profile: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ikev1_dpd: Option<String>,
    #[arg(long, value_name = "profile")]
    pub ikev2_crypto_profile: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub ikev2_dpd: Option<String>,
    #[arg(long, value_name = "type")]
    pub local_id_type: Option<String>,
    #[arg(long, value_name = "value")]
    pub local_id: Option<String>,
    #[arg(long)]
    pub clear_local_id: bool,
    #[arg(long, value_name = "type")]
    pub peer_id_type: Option<String>,
    #[arg(long, value_name = "value")]
    pub peer_id: Option<String>,
    #[arg(long)]
    pub clear_peer_id: bool,
    #[arg(long, value_name = "true|false")]
    pub fragmentation: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub nat_traversal: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub passive_mode: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 3. ipsec-crypto-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct IpsecCryptoProfilesGroup {
    #[command(subcommand)]
    pub command: Option<IpsecCryptoProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum IpsecCryptoProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<IpsecCryptoProfileCreateArgs>),
    Update(Box<IpsecCryptoProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct IpsecCryptoProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// ESP encryption algorithms: des, 3des, aes-128-cbc, aes-192-cbc, aes-256-cbc, aes-128-gcm, aes-256-gcm, null
    #[arg(long, value_name = "alg")]
    pub esp_encryption: Vec<String>,
    /// ESP authentication algorithms (e.g. md5, sha1, sha256, sha384, sha512, none)
    #[arg(long, value_name = "alg")]
    pub esp_authentication: Vec<String>,
    /// AH authentication algorithms: md5, sha1, sha256, sha384, sha512 (mutually exclusive with ESP)
    #[arg(long, value_name = "alg")]
    pub ah_authentication: Vec<String>,
    /// Diffie-Hellman group: no-pfs, group1, group2, group5, group14, group19, group20
    #[arg(long, value_name = "group")]
    pub dh_group: Option<String>,
    /// Key lifetime in seconds (mutually exclusive with minutes/hours/days)
    #[arg(long, value_name = "secs")]
    pub lifetime_seconds: Option<String>,
    #[arg(long, value_name = "mins")]
    pub lifetime_minutes: Option<String>,
    #[arg(long, value_name = "hrs")]
    pub lifetime_hours: Option<String>,
    #[arg(long, value_name = "days")]
    pub lifetime_days: Option<String>,
    /// Key lifesize in KB (mutually exclusive with MB/GB/TB)
    #[arg(long, value_name = "kb")]
    pub lifesize_kb: Option<String>,
    #[arg(long, value_name = "mb")]
    pub lifesize_mb: Option<String>,
    #[arg(long, value_name = "gb")]
    pub lifesize_gb: Option<String>,
    #[arg(long, value_name = "tb")]
    pub lifesize_tb: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct IpsecCryptoProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "alg")]
    pub esp_encryption: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub add_esp_encryption: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub remove_esp_encryption: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub esp_authentication: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub add_esp_authentication: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub remove_esp_authentication: Vec<String>,
    #[arg(long, value_name = "alg")]
    pub ah_authentication: Vec<String>,
    #[arg(long, value_name = "group")]
    pub dh_group: Option<String>,
    #[arg(long)]
    pub clear_dh_group: bool,
    #[arg(long, value_name = "secs")]
    pub lifetime_seconds: Option<String>,
    #[arg(long, value_name = "mins")]
    pub lifetime_minutes: Option<String>,
    #[arg(long, value_name = "hrs")]
    pub lifetime_hours: Option<String>,
    #[arg(long, value_name = "days")]
    pub lifetime_days: Option<String>,
    #[arg(long, value_name = "kb")]
    pub lifesize_kb: Option<String>,
    #[arg(long, value_name = "mb")]
    pub lifesize_mb: Option<String>,
    #[arg(long, value_name = "gb")]
    pub lifesize_gb: Option<String>,
    #[arg(long, value_name = "tb")]
    pub lifesize_tb: Option<String>,
    #[arg(long)]
    pub clear_lifesize: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 4. ipsec-tunnels
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct IpsecTunnelsGroup {
    #[command(subcommand)]
    pub command: Option<IpsecTunnelsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum IpsecTunnelsCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<IpsecTunnelCreateArgs>),
    Update(Box<IpsecTunnelUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct IpsecTunnelCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// IPsec tunnel name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// IKE gateway name(s) (`auto_key.ike_gateway`, repeatable or comma-separated)
    #[arg(long, value_name = "gateway")]
    pub ike_gateway: Vec<String>,
    /// IPsec crypto profile name (`auto_key.ipsec_crypto_profile`)
    #[arg(long, value_name = "profile")]
    pub ipsec_crypto_profile: Option<String>,
    /// IPv4 proxy ID spec (`name=p1,local=10.0.0.0/24,remote=192.168.0.0/24` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub proxy_id: Vec<String>,
    /// IPv6 proxy ID spec (`name=p6,local=...,remote=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub proxy_id_v6: Vec<String>,
    /// Enable anti-replay protection: true or false
    #[arg(long, value_name = "true|false")]
    pub anti_replay: Option<String>,
    /// Copy ToS header: true or false
    #[arg(long, value_name = "true|false")]
    pub copy_tos: Option<String>,
    /// Enable GRE encapsulation: true or false
    #[arg(long, value_name = "true|false")]
    pub enable_gre_encapsulation: Option<String>,
    /// Tunnel monitor destination IP (`tunnel_monitor.destination_ip`)
    #[arg(long, value_name = "ip")]
    pub monitor_destination_ip: Option<String>,
    /// Enable tunnel monitor: true or false
    #[arg(long, value_name = "true|false")]
    pub monitor_enable: Option<String>,
    /// Tunnel monitor proxy ID name
    #[arg(long, value_name = "name")]
    pub monitor_proxy_id: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct IpsecTunnelUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "gateway")]
    pub ike_gateway: Vec<String>,
    #[arg(long, value_name = "profile")]
    pub ipsec_crypto_profile: Option<String>,
    #[arg(long, value_name = "spec")]
    pub proxy_id: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_proxy_id: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_proxy_id: Vec<String>,
    #[arg(long)]
    pub clear_proxy_ids: bool,
    #[arg(long, value_name = "spec")]
    pub proxy_id_v6: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_proxy_id_v6: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_proxy_id_v6: Vec<String>,
    #[arg(long)]
    pub clear_proxy_ids_v6: bool,
    #[arg(long, value_name = "true|false")]
    pub anti_replay: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub copy_tos: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub enable_gre_encapsulation: Option<String>,
    #[arg(long, value_name = "ip")]
    pub monitor_destination_ip: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub monitor_enable: Option<String>,
    #[arg(long, value_name = "name")]
    pub monitor_proxy_id: Option<String>,
    #[arg(long)]
    pub clear_tunnel_monitor: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 5. zones (security-zones)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZonesGroup {
    #[command(subcommand)]
    pub command: Option<ZonesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZonesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<ZoneCreateArgs>),
    Update(Box<ZoneUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZoneCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Security zone name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Layer 3 interfaces (repeatable or comma-separated)
    #[arg(long, value_name = "iface")]
    pub layer3: Vec<String>,
    /// Layer 2 interfaces (repeatable or comma-separated)
    #[arg(long, value_name = "iface")]
    pub layer2: Vec<String>,
    /// Virtual-wire interfaces (repeatable or comma-separated)
    #[arg(long, value_name = "iface")]
    pub virtual_wire: Vec<String>,
    /// Tap interfaces (repeatable or comma-separated)
    #[arg(long, value_name = "iface")]
    pub tap: Vec<String>,
    /// External zone references (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub external: Vec<String>,
    /// Configure as a tunnel inspection zone (`network.tunnel = {}`)
    #[arg(long)]
    pub tunnel: bool,
    /// Zone protection profile name (`network.zone_protection_profile`)
    #[arg(long, value_name = "profile")]
    pub zone_protection_profile: Option<String>,
    /// Enable packet buffer protection: true or false
    #[arg(long, value_name = "true|false")]
    pub packet_buffer_protection: Option<String>,
    /// Network log setting name
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    /// Enable User-ID: true or false
    #[arg(long, value_name = "true|false")]
    pub enable_user_identification: Option<String>,
    /// Enable Device-ID: true or false
    #[arg(long, value_name = "true|false")]
    pub enable_device_identification: Option<String>,
    /// DoS protection profile name
    #[arg(long, value_name = "profile")]
    pub dos_profile: Option<String>,
    /// DoS log setting name
    #[arg(long, value_name = "name")]
    pub dos_log_setting: Option<String>,
    /// User-ID ACL include list (repeatable or comma-separated)
    #[arg(long, value_name = "cidr")]
    pub user_acl_include: Vec<String>,
    /// User-ID ACL exclude list (repeatable or comma-separated)
    #[arg(long, value_name = "cidr")]
    pub user_acl_exclude: Vec<String>,
    /// Device-ID ACL include list (repeatable or comma-separated)
    #[arg(long, value_name = "cidr")]
    pub device_acl_include: Vec<String>,
    /// Device-ID ACL exclude list (repeatable or comma-separated)
    #[arg(long, value_name = "cidr")]
    pub device_acl_exclude: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZoneUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "iface")]
    pub layer3: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub add_layer3: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub remove_layer3: Vec<String>,
    #[arg(long)]
    pub clear_layer3: bool,
    #[arg(long, value_name = "iface")]
    pub layer2: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub add_layer2: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub remove_layer2: Vec<String>,
    #[arg(long)]
    pub clear_layer2: bool,
    #[arg(long, value_name = "iface")]
    pub virtual_wire: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub tap: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub external: Vec<String>,
    #[arg(long)]
    pub tunnel: bool,
    #[arg(long, value_name = "profile")]
    pub zone_protection_profile: Option<String>,
    #[arg(long)]
    pub clear_zone_protection_profile: bool,
    #[arg(long, value_name = "true|false")]
    pub packet_buffer_protection: Option<String>,
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    #[arg(long)]
    pub clear_log_setting: bool,
    #[arg(long, value_name = "true|false")]
    pub enable_user_identification: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub enable_device_identification: Option<String>,
    #[arg(long, value_name = "profile")]
    pub dos_profile: Option<String>,
    #[arg(long)]
    pub clear_dos_profile: bool,
    #[arg(long, value_name = "name")]
    pub dos_log_setting: Option<String>,
    #[arg(long, value_name = "cidr")]
    pub user_acl_include: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub user_acl_exclude: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub device_acl_include: Vec<String>,
    #[arg(long, value_name = "cidr")]
    pub device_acl_exclude: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 6. zone-protection-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ZoneProtectionProfilesGroup {
    #[command(subcommand)]
    pub command: Option<ZoneProtectionProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ZoneProtectionProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<ZoneProtectionProfileCreateArgs>),
    Update(Box<ZoneProtectionProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ZoneProtectionProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Asymmetric path handling (e.g. `global`, `drop`, `bypass`)
    #[arg(long, value_name = "mode")]
    pub asymmetric_path: Option<String>,
    /// MPTCP option strip mode (e.g. `yes`, `no`, `global`)
    #[arg(long, value_name = "mode")]
    pub mptcp_option_strip: Option<String>,
    /// Reject non-SYN TCP mode (e.g. `yes`, `no`, `global`)
    #[arg(long, value_name = "mode")]
    pub reject_non_syn_tcp: Option<String>,
    /// Flood protection config JSON or `k=v,...` (`flood`)
    #[arg(long, value_name = "spec")]
    pub flood: Option<String>,
    /// Reconnaissance scan entry spec (`name=8001,interval=2,threshold=100` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub scan: Vec<String>,
    /// Scan whitelist entry spec (`name=w1,ipv4=10.0.0.0/8` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub scan_white_list: Vec<String>,
    /// L2 Security Group Tag protection config (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub l2_sec_group_tag_protection: Option<String>,
    /// Non-IP protocol protection config (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub non_ip_protocol: Option<String>,
    /// IPv6 protection config (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ipv6: Option<String>,
    // 23 boolean discard/strip flags
    #[arg(long, value_name = "true|false")]
    pub discard_icmp_embedded_error: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub fragmented_traffic_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub icmp_frag_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub icmp_large_packet_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub icmp_ping_zero_id_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub loose_source_routing_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub malformed_option_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub mismatched_overlapping_tcp_segment_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub record_route_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub security_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub spoofed_ip_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub stream_id_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub strict_ip_check: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub strict_source_routing_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub suppress_icmp_needfrag: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub suppress_icmp_timeexceeded: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_fast_open_and_data_strip: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_handshake_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_syn_with_data_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_synack_with_data_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_timestamp_strip: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub timestamp_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub unknown_option_discard: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ZoneProtectionProfileUpdateArgs {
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
    #[arg(long, value_name = "mode")]
    pub asymmetric_path: Option<String>,
    #[arg(long, value_name = "mode")]
    pub mptcp_option_strip: Option<String>,
    #[arg(long, value_name = "mode")]
    pub reject_non_syn_tcp: Option<String>,
    #[arg(long, value_name = "spec")]
    pub flood: Option<String>,
    #[arg(long)]
    pub clear_flood: bool,
    #[arg(long, value_name = "spec")]
    pub scan: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_scan: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_scan: Vec<String>,
    #[arg(long)]
    pub clear_scans: bool,
    #[arg(long, value_name = "spec")]
    pub scan_white_list: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_scan_white_list: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_scan_white_list: Vec<String>,
    #[arg(long)]
    pub clear_scan_white_list: bool,
    #[arg(long, value_name = "spec")]
    pub l2_sec_group_tag_protection: Option<String>,
    #[arg(long, value_name = "spec")]
    pub non_ip_protocol: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ipv6: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub discard_icmp_embedded_error: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub fragmented_traffic_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub icmp_frag_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub icmp_large_packet_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub icmp_ping_zero_id_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub loose_source_routing_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub malformed_option_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub mismatched_overlapping_tcp_segment_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub record_route_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub security_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub spoofed_ip_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub stream_id_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub strict_ip_check: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub strict_source_routing_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub suppress_icmp_needfrag: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub suppress_icmp_timeexceeded: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_fast_open_and_data_strip: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_handshake_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_syn_with_data_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_synack_with_data_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tcp_timestamp_strip: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub timestamp_discard: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub unknown_option_discard: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 7. qos-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct QosProfilesGroup {
    #[command(subcommand)]
    pub command: Option<QosProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum QosProfilesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<QosProfileCreateArgs>),
    Update(Box<QosProfileUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct QosProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// QoS profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Aggregate bandwidth limits (`egress_max=1000,egress_guaranteed=500` or JSON)
    #[arg(long, value_name = "spec")]
    pub aggregate_bandwidth: Option<String>,
    /// Class bandwidth type object (`mbps=...` or `percentage=...` JSON)
    #[arg(long, value_name = "spec")]
    pub class_bandwidth_type: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct QosProfileUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub aggregate_bandwidth: Option<String>,
    #[arg(long)]
    pub clear_aggregate_bandwidth: bool,
    #[arg(long, value_name = "spec")]
    pub class_bandwidth_type: Option<String>,
    #[arg(long)]
    pub clear_class_bandwidth_type: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 8. qos-rules (supports optional --position on list + move)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct QosRulesGroup {
    #[command(subcommand)]
    pub command: Option<QosRulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum QosRulesCommand {
    List(RulebaseListArgs),
    Get(ScopedGetArgs),
    Create(Box<QosRuleCreateArgs>),
    Update(Box<QosRuleUpdateArgs>),
    Move(RulebaseMoveArgs),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct QosRuleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// QoS rule name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// QoS class assignment (`action.class`, e.g. `1`..`8`)
    #[arg(long, value_name = "class")]
    pub action_class: Option<String>,
    /// Full `action` object override (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub action: Option<String>,
    /// DSCP/ToS matching spec (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub dscp_tos: Option<String>,
    /// Schedule name
    #[arg(long, value_name = "schedule")]
    pub schedule: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct QosRuleUpdateArgs {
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
    #[arg(long, value_name = "class")]
    pub action_class: Option<String>,
    #[arg(long, value_name = "spec")]
    pub action: Option<String>,
    #[arg(long, value_name = "spec")]
    pub dscp_tos: Option<String>,
    #[arg(long)]
    pub clear_dscp_tos: bool,
    #[arg(long, value_name = "schedule")]
    pub schedule: Option<String>,
    #[arg(long)]
    pub clear_schedule: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 9. dns-proxies (kebab-case wire keys)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct DnsProxiesGroup {
    #[command(subcommand)]
    pub command: Option<DnsProxiesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DnsProxiesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<DnsProxyCreateArgs>),
    Update(Box<DnsProxyUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DnsProxyCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// DNS proxy name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Enable DNS proxy: true or false
    #[arg(long, value_name = "true|false")]
    pub enabled: Option<String>,
    /// Interfaces to bind (repeatable or comma-separated)
    #[arg(long, value_name = "iface")]
    pub interface: Vec<String>,
    /// Default primary DNS server IP (`default.primary`)
    #[arg(long, value_name = "ip")]
    pub default_primary: Option<String>,
    /// Default secondary DNS server IP (`default.secondary`)
    #[arg(long, value_name = "ip")]
    pub default_secondary: Option<String>,
    /// Default inheritance config (`source=ethernet1/1` or JSON)
    #[arg(long, value_name = "spec")]
    pub default_inheritance: Option<String>,
    /// Enable DNS cache: true or false (`cache.enabled`)
    #[arg(long, value_name = "true|false")]
    pub cache_enabled: Option<String>,
    /// Enable EDNS caching: true or false (`cache.cache-edns`)
    #[arg(long, value_name = "true|false")]
    pub cache_edns: Option<String>,
    /// Enable cache max TTL: true or false (`cache.max-ttl.enabled`)
    #[arg(long, value_name = "true|false")]
    pub cache_max_ttl_enabled: Option<String>,
    /// Cache max TTL in seconds (`cache.max-ttl.time-to-live`)
    #[arg(long, value_name = "secs")]
    pub cache_max_ttl: Option<String>,
    /// Domain server rule spec (`name=corp,primary=10.0.0.53,domain-name=["corp.local"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub domain_server: Vec<String>,
    /// Static DNS entry spec (`name=app,domain=app.local,address=["10.0.1.10"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub static_entry: Vec<String>,
    /// Enable TCP queries: true or false (`tcp-queries.enabled`)
    #[arg(long, value_name = "true|false")]
    pub tcp_queries_enabled: Option<String>,
    /// TCP max pending requests (`tcp-queries.max-pending-requests`)
    #[arg(long, value_name = "n")]
    pub tcp_max_pending_requests: Option<String>,
    /// UDP retry attempts (`udp-queries.retries.attempts`)
    #[arg(long, value_name = "n")]
    pub udp_attempts: Option<String>,
    /// UDP retry interval seconds (`udp-queries.retries.interval`)
    #[arg(long, value_name = "secs")]
    pub udp_interval: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct DnsProxyUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub enabled: Option<String>,
    #[arg(long, value_name = "iface")]
    pub interface: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub add_interface: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub remove_interface: Vec<String>,
    #[arg(long)]
    pub clear_interfaces: bool,
    #[arg(long, value_name = "ip")]
    pub default_primary: Option<String>,
    #[arg(long, value_name = "ip")]
    pub default_secondary: Option<String>,
    #[arg(long, value_name = "spec")]
    pub default_inheritance: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub cache_enabled: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub cache_edns: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub cache_max_ttl_enabled: Option<String>,
    #[arg(long, value_name = "secs")]
    pub cache_max_ttl: Option<String>,
    #[arg(long, value_name = "spec")]
    pub domain_server: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_domain_server: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_domain_server: Vec<String>,
    #[arg(long)]
    pub clear_domain_servers: bool,
    #[arg(long, value_name = "spec")]
    pub static_entry: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub add_static_entry: Vec<String>,
    #[arg(long, value_name = "name")]
    pub remove_static_entry: Vec<String>,
    #[arg(long)]
    pub clear_static_entries: bool,
    #[arg(long, value_name = "true|false")]
    pub tcp_queries_enabled: Option<String>,
    #[arg(long, value_name = "n")]
    pub tcp_max_pending_requests: Option<String>,
    #[arg(long, value_name = "n")]
    pub udp_attempts: Option<String>,
    #[arg(long, value_name = "secs")]
    pub udp_interval: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 10. nat-rules (rulebase --position pre|post; no move in scm-sdk 0.8.0)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct NatRulesGroup {
    #[command(subcommand)]
    pub command: Option<NatRulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum NatRulesCommand {
    List(RulebaseListArgs),
    Get(RulebaseGetArgs),
    Create(Box<NatRuleCreateArgs>),
    Update(Box<NatRuleUpdateArgs>),
    Delete(RulebaseDeleteArgs),
    Backup(RulebaseBackupArgs),
    Load(RulebaseLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct NatRuleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// NAT rule name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// NAT type: ipv4, nat64, or nptv6
    #[arg(long, value_name = "ipv4|nat64|nptv6")]
    pub nat_type: Option<String>,
    /// Source zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    /// Destination zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    /// Destination egress interface
    #[arg(long, value_name = "iface")]
    pub to_interface: Option<String>,
    /// Source addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    /// Destination addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    /// Service name (default `any`)
    #[arg(long, value_name = "service")]
    pub service: Option<String>,
    /// Disable rule: true or false
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    /// Active-active device binding (e.g. `primary`, `both`, `0`, `1`)
    #[arg(long, value_name = "binding")]
    pub active_active_device_binding: Option<String>,
    /// Source translation type: dynamic-ip-and-port, dynamic-ip, or static-ip
    #[arg(long, value_name = "type")]
    pub source_translation_type: Option<String>,
    /// Source translated address(es) (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub source_translated_address: Vec<String>,
    /// Source translation egress interface (for dynamic-ip-and-port interface_address)
    #[arg(long, value_name = "iface")]
    pub source_interface: Option<String>,
    /// Source translation interface IP
    #[arg(long, value_name = "ip")]
    pub source_interface_ip: Option<String>,
    /// Static NAT bi-directional: yes or no
    #[arg(long, value_name = "yes|no")]
    pub bi_directional: Option<String>,
    /// Full `source_translation` object override (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub source_translation: Option<String>,
    /// Destination translated address
    #[arg(long, value_name = "addr")]
    pub destination_translated_address: Option<String>,
    /// Destination translated port (1..=65535)
    #[arg(long, value_name = "port")]
    pub destination_translated_port: Option<String>,
    /// Destination DNS rewrite direction: reverse or forward
    #[arg(long, value_name = "reverse|forward")]
    pub dns_rewrite_direction: Option<String>,
    /// Full `destination_translation` object override (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub destination_translation: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct NatRuleUpdateArgs {
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[arg(long, value_name = "ipv4|nat64|nptv6")]
    pub nat_type: Option<String>,
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_to: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub to_interface: Option<String>,
    #[arg(long)]
    pub clear_to_interface: bool,
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_destination: Vec<String>,
    #[arg(long, value_name = "service")]
    pub service: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub add_tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub remove_tag: Vec<String>,
    #[arg(long)]
    pub clear_tags: bool,
    #[arg(long, value_name = "binding")]
    pub active_active_device_binding: Option<String>,
    #[arg(long, value_name = "type")]
    pub source_translation_type: Option<String>,
    #[arg(long, value_name = "addr")]
    pub source_translated_address: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub source_interface: Option<String>,
    #[arg(long, value_name = "ip")]
    pub source_interface_ip: Option<String>,
    #[arg(long, value_name = "yes|no")]
    pub bi_directional: Option<String>,
    #[arg(long, value_name = "spec")]
    pub source_translation: Option<String>,
    #[arg(long)]
    pub clear_source_translation: bool,
    #[arg(long, value_name = "addr")]
    pub destination_translated_address: Option<String>,
    #[arg(long, value_name = "port")]
    pub destination_translated_port: Option<String>,
    #[arg(long, value_name = "reverse|forward")]
    pub dns_rewrite_direction: Option<String>,
    #[arg(long, value_name = "spec")]
    pub destination_translation: Option<String>,
    #[arg(long)]
    pub clear_destination_translation: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 11. pbf-rules
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct PbfRulesGroup {
    #[command(subcommand)]
    pub command: Option<PbfRulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum PbfRulesCommand {
    List(ScopedListArgs),
    Get(ScopedGetArgs),
    Create(Box<PbfRuleCreateArgs>),
    Update(Box<PbfRuleUpdateArgs>),
    Delete(ScopedDeleteArgs),
    Backup(ScopedBackupArgs),
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct PbfRuleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// PBF rule name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Source zones (`from.zone`, repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub from_zone: Vec<String>,
    /// Source interfaces (`from.interface`, repeatable or comma-separated)
    #[arg(long, value_name = "iface")]
    pub from_interface: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    #[arg(long, value_name = "app")]
    pub application: Vec<String>,
    #[arg(long, value_name = "service")]
    pub service: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    #[arg(long, value_name = "schedule")]
    pub schedule: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    /// PBF action: forward, discard, or no-pbf
    #[arg(long, value_name = "forward|discard|no-pbf")]
    pub action: Option<String>,
    /// Forward egress interface (with `--action forward`)
    #[arg(long, value_name = "iface")]
    pub egress_interface: Option<String>,
    /// Forward next-hop IP address
    #[arg(long, value_name = "ip")]
    pub nexthop_ip: Option<String>,
    /// Forward next-hop FQDN
    #[arg(long, value_name = "fqdn")]
    pub nexthop_fqdn: Option<String>,
    /// Forward monitor config (`ip_address=...,profile=...,disable_if_unreachable=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub monitor: Option<String>,
    /// Enforce symmetric return: true or false
    #[arg(long, value_name = "true|false")]
    pub symmetric_return: Option<String>,
    /// Symmetric return next-hop addresses (repeatable or comma-separated)
    #[arg(long, value_name = "ip")]
    pub symmetric_return_nexthop: Vec<String>,
    /// Destination application config (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub destination_application: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct PbfRuleUpdateArgs {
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
    #[arg(long, value_name = "zone")]
    pub from_zone: Vec<String>,
    #[arg(long, value_name = "iface")]
    pub from_interface: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_source: Vec<String>,
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_destination: Vec<String>,
    #[arg(long, value_name = "app")]
    pub application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub add_application: Vec<String>,
    #[arg(long, value_name = "app")]
    pub remove_application: Vec<String>,
    #[arg(long, value_name = "service")]
    pub service: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub add_tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub remove_tag: Vec<String>,
    #[arg(long)]
    pub clear_tags: bool,
    #[arg(long, value_name = "schedule")]
    pub schedule: Option<String>,
    #[arg(long)]
    pub clear_schedule: bool,
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    #[arg(long, value_name = "forward|discard|no-pbf")]
    pub action: Option<String>,
    #[arg(long, value_name = "iface")]
    pub egress_interface: Option<String>,
    #[arg(long, value_name = "ip")]
    pub nexthop_ip: Option<String>,
    #[arg(long, value_name = "fqdn")]
    pub nexthop_fqdn: Option<String>,
    #[arg(long, value_name = "spec")]
    pub monitor: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub symmetric_return: Option<String>,
    #[arg(long, value_name = "ip")]
    pub symmetric_return_nexthop: Vec<String>,
    #[arg(long, value_name = "spec")]
    pub destination_application: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
