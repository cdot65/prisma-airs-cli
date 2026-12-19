//! CLI definitions for the 8 Strata Security profile & category services:
//! `anti-spyware`, `decryption-profiles`, `dns-security`, `file-blocking`,
//! `url-access`, `url-categories`, `vulnerability-protection`, and `wildfire-antivirus`.

use crate::cli::{
    ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs,
    StrataOverridesArgs,
};
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// 5. anti-spyware (`anti-spyware-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AntiSpywareGroup {
    #[command(subcommand)]
    pub command: Option<AntiSpywareCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AntiSpywareCommand {
    /// List anti-spyware profiles
    List(ScopedListArgs),
    /// Get an anti-spyware profile by name or UUID
    Get(ScopedGetArgs),
    /// Create an anti-spyware profile
    Create(Box<AntiSpywareCreateArgs>),
    /// Update an anti-spyware profile (read-modify-write)
    Update(Box<AntiSpywareUpdateArgs>),
    /// Delete an anti-spyware profile
    Delete(ScopedDeleteArgs),
    /// Export anti-spyware profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load anti-spyware profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AntiSpywareCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Profile description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Enable inline cloud analysis: true or false
    #[arg(long, value_name = "true|false")]
    pub cloud_inline_analysis: Option<String>,
    /// Inline exception EDL URLs (repeatable or comma-separated)
    #[arg(long, value_name = "url")]
    pub inline_exception_edl_url: Vec<String>,
    /// Inline exception IP addresses (repeatable or comma-separated)
    #[arg(long, value_name = "ip")]
    pub inline_exception_ip_address: Vec<String>,
    /// MICA engine spyware detector spec (`name=...,inline_policy_action=alert|allow|drop|reset-both|reset-client|reset-server` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub mica_engine: Vec<String>,
    /// Anti-spyware rule spec (`name=...,category=...,severity=["high"],action=alert,packet_capture=disable` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    /// Threat exception spec (`name=...,packet_capture=disable,action=alert,notes=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub threat_exception: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AntiSpywareUpdateArgs {
    /// Anti-spyware profile name or UUID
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
    #[arg(long, value_name = "true|false")]
    pub cloud_inline_analysis: Option<String>,
    #[arg(long, value_name = "url")]
    pub inline_exception_edl_url: Vec<String>,
    #[arg(long, value_name = "url")]
    pub add_inline_exception_edl_url: Vec<String>,
    #[arg(long, value_name = "url")]
    pub remove_inline_exception_edl_url: Vec<String>,
    #[arg(long)]
    pub clear_inline_exception_edl_urls: bool,
    #[arg(long, value_name = "ip")]
    pub inline_exception_ip_address: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub add_inline_exception_ip_address: Vec<String>,
    #[arg(long, value_name = "ip")]
    pub remove_inline_exception_ip_address: Vec<String>,
    #[arg(long)]
    pub clear_inline_exception_ip_addresses: bool,
    /// Replace MICA engine detector entries
    #[arg(long, value_name = "spec")]
    pub mica_engine: Vec<String>,
    /// Add or replace a MICA engine entry by `name`
    #[arg(long, value_name = "spec")]
    pub add_mica_engine: Vec<String>,
    /// Remove MICA engine entries by name
    #[arg(long, value_name = "name")]
    pub remove_mica_engine: Vec<String>,
    /// Clear MICA engine entries
    #[arg(long)]
    pub clear_mica_engines: bool,
    /// Replace anti-spyware rules
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    /// Add or replace a rule by `name`
    #[arg(long, value_name = "spec")]
    pub add_rule: Vec<String>,
    /// Remove rules by name
    #[arg(long, value_name = "name")]
    pub remove_rule: Vec<String>,
    /// Clear all rules
    #[arg(long)]
    pub clear_rules: bool,
    /// Replace threat exceptions
    #[arg(long, value_name = "spec")]
    pub threat_exception: Vec<String>,
    /// Add or replace a threat exception by `name`
    #[arg(long, value_name = "spec")]
    pub add_threat_exception: Vec<String>,
    /// Remove threat exceptions by name
    #[arg(long, value_name = "name")]
    pub remove_threat_exception: Vec<String>,
    /// Clear all threat exceptions
    #[arg(long)]
    pub clear_threat_exceptions: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 6. decryption-profiles
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct DecryptionProfilesGroup {
    #[command(subcommand)]
    pub command: Option<DecryptionProfilesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DecryptionProfilesCommand {
    /// List SSL/TLS decryption profiles
    List(ScopedListArgs),
    /// Get a decryption profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a decryption profile
    Create(Box<DecryptionProfileCreateArgs>),
    /// Update a decryption profile (read-modify-write)
    Update(Box<DecryptionProfileUpdateArgs>),
    /// Delete a decryption profile
    Delete(ScopedDeleteArgs),
    /// Export decryption profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load decryption profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DecryptionProfileCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// SSL Forward Proxy settings (`k=v,...` or JSON, e.g. `block_expired_certificate=true,block_untrusted_issuer=true`)
    #[arg(long, value_name = "spec")]
    pub ssl_forward_proxy: Option<String>,
    /// SSL Inbound Proxy settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub ssl_inbound_proxy: Option<String>,
    /// SSL No-Proxy settings (`block_expired_certificate=true,block_untrusted_issuer=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub ssl_no_proxy: Option<String>,
    /// SSL protocol settings (`min_version=tls1-2,max_version=max,enc_algo_aes_256_gcm=true` or JSON)
    #[arg(long, value_name = "spec")]
    pub ssl_protocol_settings: Option<String>,
    /// Minimum TLS version (`sslv3`, `tls1-0`, `tls1-1`, `tls1-2`, `tls1-3`, `max`)
    #[arg(long, value_name = "tls")]
    pub min_version: Option<String>,
    /// Maximum TLS version (`sslv3`, `tls1-0`, `tls1-1`, `tls1-2`, `tls1-3`, `max`)
    #[arg(long, value_name = "tls")]
    pub max_version: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct DecryptionProfileUpdateArgs {
    /// Decryption profile name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "spec")]
    pub ssl_forward_proxy: Option<String>,
    #[arg(long)]
    pub clear_ssl_forward_proxy: bool,
    #[arg(long, value_name = "spec")]
    pub ssl_inbound_proxy: Option<String>,
    #[arg(long)]
    pub clear_ssl_inbound_proxy: bool,
    #[arg(long, value_name = "spec")]
    pub ssl_no_proxy: Option<String>,
    #[arg(long)]
    pub clear_ssl_no_proxy: bool,
    #[arg(long, value_name = "spec")]
    pub ssl_protocol_settings: Option<String>,
    #[arg(long)]
    pub clear_ssl_protocol_settings: bool,
    #[arg(long, value_name = "tls")]
    pub min_version: Option<String>,
    #[arg(long, value_name = "tls")]
    pub max_version: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 7. dns-security (`dns-security-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct DnsSecurityGroup {
    #[command(subcommand)]
    pub command: Option<DnsSecurityCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DnsSecurityCommand {
    /// List DNS security profiles
    List(ScopedListArgs),
    /// Get a DNS security profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a DNS security profile
    Create(Box<DnsSecurityCreateArgs>),
    /// Update a DNS security profile (read-modify-write)
    Update(Box<DnsSecurityUpdateArgs>),
    /// Delete a DNS security profile
    Delete(ScopedDeleteArgs),
    /// Export DNS security profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load DNS security profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DnsSecurityCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Profile description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// DNS security category spec (`name=pan-dns-sec-malware,action=sinkhole,log_level=high,packet_capture=disable` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub dns_security_category: Vec<String>,
    /// External DNS list spec (`name=custom-list,action=block,packet_capture=disable` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub list: Vec<String>,
    /// Sinkhole IPv4 address: pan-sinkhole-default-ip or 127.0.0.1
    #[arg(long, value_name = "addr")]
    pub sinkhole_ipv4: Option<String>,
    /// Sinkhole IPv6 address (e.g. `::1`)
    #[arg(long, value_name = "addr")]
    pub sinkhole_ipv6: Option<String>,
    /// Whitelist entry spec (`name=example.com,description=trusted` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub whitelist: Vec<String>,
    /// Full `botnet_domains` JSON/k=v object override
    #[arg(long, value_name = "spec")]
    pub botnet_domains: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct DnsSecurityUpdateArgs {
    /// DNS security profile name or UUID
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
    /// Replace DNS security categories
    #[arg(long, value_name = "spec")]
    pub dns_security_category: Vec<String>,
    /// Add or replace a DNS security category by `name`
    #[arg(long, value_name = "spec")]
    pub add_dns_security_category: Vec<String>,
    /// Remove DNS security categories by name
    #[arg(long, value_name = "name")]
    pub remove_dns_security_category: Vec<String>,
    /// Clear DNS security categories
    #[arg(long)]
    pub clear_dns_security_categories: bool,
    /// Replace external DNS lists
    #[arg(long, value_name = "spec")]
    pub list: Vec<String>,
    /// Add or replace an external DNS list by `name`
    #[arg(long, value_name = "spec")]
    pub add_list: Vec<String>,
    /// Remove external DNS lists by name
    #[arg(long, value_name = "name")]
    pub remove_list: Vec<String>,
    /// Clear external DNS lists
    #[arg(long)]
    pub clear_lists: bool,
    #[arg(long, value_name = "addr")]
    pub sinkhole_ipv4: Option<String>,
    #[arg(long, value_name = "addr")]
    pub sinkhole_ipv6: Option<String>,
    #[arg(long)]
    pub clear_sinkhole: bool,
    /// Replace DNS whitelist entries
    #[arg(long, value_name = "spec")]
    pub whitelist: Vec<String>,
    /// Add or replace a whitelist entry by `name`
    #[arg(long, value_name = "spec")]
    pub add_whitelist: Vec<String>,
    /// Remove whitelist entries by name
    #[arg(long, value_name = "name")]
    pub remove_whitelist: Vec<String>,
    /// Clear whitelist entries
    #[arg(long)]
    pub clear_whitelists: bool,
    #[arg(long, value_name = "spec")]
    pub botnet_domains: Option<String>,
    #[arg(long)]
    pub clear_botnet_domains: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 8. file-blocking (`file-blocking-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct FileBlockingGroup {
    #[command(subcommand)]
    pub command: Option<FileBlockingCommand>,
}

#[derive(Subcommand, Clone)]
pub enum FileBlockingCommand {
    /// List file blocking profiles
    List(ScopedListArgs),
    /// Get a file blocking profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a file blocking profile
    Create(Box<FileBlockingCreateArgs>),
    /// Update a file blocking profile (read-modify-write)
    Update(Box<FileBlockingUpdateArgs>),
    /// Delete a file blocking profile
    Delete(ScopedDeleteArgs),
    /// Export file blocking profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load file blocking profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct FileBlockingCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Profile description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// File blocking rule spec (`name=block-exe,action=block,direction=both,application=["any"],file_type=["pe"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct FileBlockingUpdateArgs {
    /// File blocking profile name or UUID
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
    /// Replace file blocking rules
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    /// Add or replace a rule by `name`
    #[arg(long, value_name = "spec")]
    pub add_rule: Vec<String>,
    /// Remove rules by name
    #[arg(long, value_name = "name")]
    pub remove_rule: Vec<String>,
    /// Clear all rules
    #[arg(long)]
    pub clear_rules: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 9. url-access (`url-access-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct UrlAccessGroup {
    #[command(subcommand)]
    pub command: Option<UrlAccessCommand>,
}

#[derive(Subcommand, Clone)]
pub enum UrlAccessCommand {
    /// List URL access profiles
    List(ScopedListArgs),
    /// Get a URL access profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a URL access profile
    Create(Box<UrlAccessCreateArgs>),
    /// Update a URL access profile (read-modify-write)
    Update(Box<UrlAccessUpdateArgs>),
    /// Delete a URL access profile
    Delete(ScopedDeleteArgs),
    /// Export URL access profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load URL access profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct UrlAccessCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Profile description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Allowed URL categories (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub allow: Vec<String>,
    /// Alerted URL categories (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub alert: Vec<String>,
    /// Blocked URL categories (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub block: Vec<String>,
    /// Continue-prompt URL categories (repeatable or comma-separated)
    #[arg(long = "continue", value_name = "cat")]
    pub continue_cats: Vec<String>,
    /// Redirected URL categories (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub redirect: Vec<String>,
    /// MLAV category exceptions (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub mlav_category_exception: Vec<String>,
    /// Enable cloud inline categorization: true or false
    #[arg(long, value_name = "true|false")]
    pub cloud_inline_cat: Option<String>,
    /// Enable local inline categorization: true or false
    #[arg(long, value_name = "true|false")]
    pub local_inline_cat: Option<String>,
    /// Enforce safe search: true or false
    #[arg(long, value_name = "true|false")]
    pub safe_search_enforcement: Option<String>,
    /// Log container page only: true or false
    #[arg(long, value_name = "true|false")]
    pub log_container_page_only: Option<String>,
    /// Log HTTP Referer header: true or false
    #[arg(long, value_name = "true|false")]
    pub log_http_hdr_referer: Option<String>,
    /// Log HTTP User-Agent header: true or false
    #[arg(long, value_name = "true|false")]
    pub log_http_hdr_user_agent: Option<String>,
    /// Log HTTP X-Forwarded-For header: true or false
    #[arg(long, value_name = "true|false")]
    pub log_http_hdr_xff: Option<String>,
    /// Credential enforcement settings (`k=v,...` or JSON)
    #[arg(long, value_name = "spec")]
    pub credential_enforcement: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct UrlAccessUpdateArgs {
    /// URL access profile name or UUID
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
    #[arg(long, value_name = "cat")]
    pub allow: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub add_allow: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub remove_allow: Vec<String>,
    #[arg(long)]
    pub clear_allow: bool,
    #[arg(long, value_name = "cat")]
    pub alert: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub add_alert: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub remove_alert: Vec<String>,
    #[arg(long)]
    pub clear_alert: bool,
    #[arg(long, value_name = "cat")]
    pub block: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub add_block: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub remove_block: Vec<String>,
    #[arg(long)]
    pub clear_block: bool,
    #[arg(long = "continue", value_name = "cat")]
    pub continue_cats: Vec<String>,
    #[arg(long = "add-continue", value_name = "cat")]
    pub add_continue: Vec<String>,
    #[arg(long = "remove-continue", value_name = "cat")]
    pub remove_continue: Vec<String>,
    #[arg(long = "clear-continue")]
    pub clear_continue: bool,
    #[arg(long, value_name = "cat")]
    pub redirect: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub add_redirect: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub remove_redirect: Vec<String>,
    #[arg(long)]
    pub clear_redirect: bool,
    #[arg(long, value_name = "cat")]
    pub mlav_category_exception: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub add_mlav_category_exception: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub remove_mlav_category_exception: Vec<String>,
    #[arg(long)]
    pub clear_mlav_category_exceptions: bool,
    #[arg(long, value_name = "true|false")]
    pub cloud_inline_cat: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub local_inline_cat: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub safe_search_enforcement: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub log_container_page_only: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub log_http_hdr_referer: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub log_http_hdr_user_agent: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub log_http_hdr_xff: Option<String>,
    #[arg(long, value_name = "spec")]
    pub credential_enforcement: Option<String>,
    #[arg(long)]
    pub clear_credential_enforcement: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 10. url-categories
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct UrlCategoriesGroup {
    #[command(subcommand)]
    pub command: Option<UrlCategoriesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum UrlCategoriesCommand {
    /// List custom URL categories
    List(ScopedListArgs),
    /// Get a custom URL category by name or UUID
    Get(ScopedGetArgs),
    /// Create a custom URL category
    Create(Box<UrlCategoryCreateArgs>),
    /// Update a custom URL category (read-modify-write)
    Update(Box<UrlCategoryUpdateArgs>),
    /// Delete a custom URL category
    Delete(ScopedDeleteArgs),
    /// Export custom URL categories as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load custom URL categories from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct UrlCategoryCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Category name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Category type: "URL List" (or url-list) or "Category Match" (or category-match)
    #[arg(long = "type", value_name = "type")]
    pub category_type: Option<String>,
    /// URL or category entries (`list`, repeatable or comma-separated)
    #[arg(long, value_name = "value")]
    pub entry: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct UrlCategoryUpdateArgs {
    /// Custom URL category name or UUID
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
    #[arg(long = "type", value_name = "type")]
    pub category_type: Option<String>,
    /// Replace all list entries
    #[arg(long, value_name = "value")]
    pub entry: Vec<String>,
    /// Append list entries
    #[arg(long, value_name = "value")]
    pub add_entry: Vec<String>,
    /// Remove list entries
    #[arg(long, value_name = "value")]
    pub remove_entry: Vec<String>,
    /// Clear all list entries
    #[arg(long)]
    pub clear_entries: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 11. vulnerability-protection (`vulnerability-protection-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct VulnerabilityProtectionGroup {
    #[command(subcommand)]
    pub command: Option<VulnerabilityProtectionCommand>,
}

#[derive(Subcommand, Clone)]
pub enum VulnerabilityProtectionCommand {
    /// List vulnerability protection profiles
    List(ScopedListArgs),
    /// Get a vulnerability protection profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a vulnerability protection profile
    Create(Box<VulnerabilityProtectionCreateArgs>),
    /// Update a vulnerability protection profile (read-modify-write)
    Update(Box<VulnerabilityProtectionUpdateArgs>),
    /// Delete a vulnerability protection profile
    Delete(ScopedDeleteArgs),
    /// Export vulnerability protection profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load vulnerability protection profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct VulnerabilityProtectionCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Profile description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Vulnerability protection rule spec (`name=block-crit,host=any,severity=["critical","high"],category=any,action=reset-both` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    /// Threat exception spec (`name=...,packet_capture=disable,action=allow,notes=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub threat_exception: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct VulnerabilityProtectionUpdateArgs {
    /// Vulnerability protection profile name or UUID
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
    /// Replace rules
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    /// Add or replace a rule by `name`
    #[arg(long, value_name = "spec")]
    pub add_rule: Vec<String>,
    /// Remove rules by name
    #[arg(long, value_name = "name")]
    pub remove_rule: Vec<String>,
    /// Clear all rules
    #[arg(long)]
    pub clear_rules: bool,
    /// Replace threat exceptions
    #[arg(long, value_name = "spec")]
    pub threat_exception: Vec<String>,
    /// Add or replace a threat exception by `name`
    #[arg(long, value_name = "spec")]
    pub add_threat_exception: Vec<String>,
    /// Remove threat exceptions by name
    #[arg(long, value_name = "name")]
    pub remove_threat_exception: Vec<String>,
    /// Clear threat exceptions
    #[arg(long)]
    pub clear_threat_exceptions: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 12. wildfire-antivirus (`wildfire-anti-virus-profiles`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct WildfireAntivirusGroup {
    #[command(subcommand)]
    pub command: Option<WildfireAntivirusCommand>,
}

#[derive(Subcommand, Clone)]
pub enum WildfireAntivirusCommand {
    /// List WildFire antivirus profiles
    List(ScopedListArgs),
    /// Get a WildFire antivirus profile by name or UUID
    Get(ScopedGetArgs),
    /// Create a WildFire antivirus profile
    Create(Box<WildfireAntivirusCreateArgs>),
    /// Update a WildFire antivirus profile (read-modify-write)
    Update(Box<WildfireAntivirusUpdateArgs>),
    /// Delete a WildFire antivirus profile
    Delete(ScopedDeleteArgs),
    /// Export WildFire antivirus profiles as YAML or JSON
    Backup(ScopedBackupArgs),
    /// Load WildFire antivirus profiles from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct WildfireAntivirusCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Profile name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Profile description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Enable packet capture: true or false
    #[arg(long, value_name = "true|false")]
    pub packet_capture: Option<String>,
    /// WildFire rule spec (`name=wf-default,direction=both,analysis=public-cloud,application=["any"],file_type=["any"]` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    /// MLAV exception spec (`name=...,filename=...,description=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub mlav_exception: Vec<String>,
    /// Threat exception spec (`name=...,notes=...` or JSON, repeatable)
    #[arg(long, value_name = "spec")]
    pub threat_exception: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct WildfireAntivirusUpdateArgs {
    /// WildFire antivirus profile name or UUID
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
    #[arg(long, value_name = "true|false")]
    pub packet_capture: Option<String>,
    /// Replace WildFire rules
    #[arg(long, value_name = "spec")]
    pub rule: Vec<String>,
    /// Add or replace a rule by `name`
    #[arg(long, value_name = "spec")]
    pub add_rule: Vec<String>,
    /// Remove rules by name
    #[arg(long, value_name = "name")]
    pub remove_rule: Vec<String>,
    /// Clear all rules
    #[arg(long)]
    pub clear_rules: bool,
    /// Replace MLAV exceptions
    #[arg(long, value_name = "spec")]
    pub mlav_exception: Vec<String>,
    /// Add or replace an MLAV exception by `name`
    #[arg(long, value_name = "spec")]
    pub add_mlav_exception: Vec<String>,
    /// Remove MLAV exceptions by name
    #[arg(long, value_name = "name")]
    pub remove_mlav_exception: Vec<String>,
    /// Clear MLAV exceptions
    #[arg(long)]
    pub clear_mlav_exceptions: bool,
    /// Replace threat exceptions
    #[arg(long, value_name = "spec")]
    pub threat_exception: Vec<String>,
    /// Add or replace a threat exception by `name`
    #[arg(long, value_name = "spec")]
    pub add_threat_exception: Vec<String>,
    /// Remove threat exceptions by name
    #[arg(long, value_name = "name")]
    pub remove_threat_exception: Vec<String>,
    /// Clear threat exceptions
    #[arg(long)]
    pub clear_threat_exceptions: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
