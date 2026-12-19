//! CLI definitions for the 4 ordered Strata Security policy rulebases:
//! `rules`, `decryption-rules`, `app-override-rules`, and `auth-rules`.

use crate::cli::{
    RulebaseBackupArgs, RulebaseDeleteArgs, RulebaseGetArgs, RulebaseListArgs, RulebaseLoadArgs,
    RulebaseMoveArgs, StrataOverridesArgs,
};
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// 1. rules (`security-rules`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SecurityRulesGroup {
    #[command(subcommand)]
    pub command: Option<SecurityRulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SecurityRulesCommand {
    /// List security policy rules in a rulebase
    List(RulebaseListArgs),
    /// Get a security rule by name or UUID
    Get(RulebaseGetArgs),
    /// Create a security policy rule
    Create(Box<SecurityRuleCreateArgs>),
    /// Update a security policy rule (read-modify-write)
    Update(Box<SecurityRuleUpdateArgs>),
    /// Reorder a security policy rule (`top`, `bottom`, `before`, `after`)
    Move(RulebaseMoveArgs),
    /// Delete a security policy rule
    Delete(RulebaseDeleteArgs),
    /// Export security policy rules as YAML or JSON
    Backup(RulebaseBackupArgs),
    /// Load security policy rules from YAML or JSON
    Load(RulebaseLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct SecurityRuleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Rule name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Rule action: allow, deny, drop, reset-client, reset-server, reset-both
    #[arg(long, value_name = "action")]
    pub action: Option<String>,
    /// Source security zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    /// Destination security zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    /// Source addresses or groups (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    /// Destination addresses or groups (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    /// Source users or groups (repeatable or comma-separated)
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    /// Source HIP profiles (repeatable or comma-separated)
    #[arg(long, value_name = "hip")]
    pub source_hip: Vec<String>,
    /// Destination HIP profiles (repeatable or comma-separated)
    #[arg(long, value_name = "hip")]
    pub destination_hip: Vec<String>,
    /// Applications or groups (repeatable or comma-separated)
    #[arg(long, value_name = "app")]
    pub application: Vec<String>,
    /// Services or groups (repeatable or comma-separated)
    #[arg(long, value_name = "svc")]
    pub service: Vec<String>,
    /// URL categories (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub category: Vec<String>,
    /// Security profile group names (`profile_setting.group`, repeatable or comma-separated)
    #[arg(long, value_name = "group")]
    pub profile_group: Vec<String>,
    /// Schedule name
    #[arg(long, value_name = "name")]
    pub schedule: Option<String>,
    /// Log forwarding profile name
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    /// Log at session start: true or false
    #[arg(long, value_name = "true|false")]
    pub log_start: Option<String>,
    /// Log at session end: true or false
    #[arg(long, value_name = "true|false")]
    pub log_end: Option<String>,
    /// Disable rule: true or false
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    /// Negate source addresses: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    /// Negate destination addresses: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    /// Rule description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct SecurityRuleUpdateArgs {
    /// Security rule name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Rename rule
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Rule action: allow, deny, drop, reset-client, reset-server, reset-both
    #[arg(long, value_name = "action")]
    pub action: Option<String>,
    /// Replace source zones
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    /// Append source zones
    #[arg(long, value_name = "zone")]
    pub add_from: Vec<String>,
    /// Remove source zones
    #[arg(long, value_name = "zone")]
    pub remove_from: Vec<String>,
    /// Clear source zones
    #[arg(long)]
    pub clear_from: bool,
    /// Replace destination zones
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    /// Append destination zones
    #[arg(long, value_name = "zone")]
    pub add_to: Vec<String>,
    /// Remove destination zones
    #[arg(long, value_name = "zone")]
    pub remove_to: Vec<String>,
    /// Clear destination zones
    #[arg(long)]
    pub clear_to: bool,
    /// Replace source addresses
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    /// Append source addresses
    #[arg(long, value_name = "addr")]
    pub add_source: Vec<String>,
    /// Remove source addresses
    #[arg(long, value_name = "addr")]
    pub remove_source: Vec<String>,
    /// Clear source addresses
    #[arg(long)]
    pub clear_source: bool,
    /// Replace destination addresses
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    /// Append destination addresses
    #[arg(long, value_name = "addr")]
    pub add_destination: Vec<String>,
    /// Remove destination addresses
    #[arg(long, value_name = "addr")]
    pub remove_destination: Vec<String>,
    /// Clear destination addresses
    #[arg(long)]
    pub clear_destination: bool,
    /// Replace source users
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    /// Append source users
    #[arg(long, value_name = "user")]
    pub add_source_user: Vec<String>,
    /// Remove source users
    #[arg(long, value_name = "user")]
    pub remove_source_user: Vec<String>,
    /// Clear source users
    #[arg(long)]
    pub clear_source_user: bool,
    /// Replace source HIP profiles
    #[arg(long, value_name = "hip")]
    pub source_hip: Vec<String>,
    /// Append source HIP profiles
    #[arg(long, value_name = "hip")]
    pub add_source_hip: Vec<String>,
    /// Remove source HIP profiles
    #[arg(long, value_name = "hip")]
    pub remove_source_hip: Vec<String>,
    /// Clear source HIP profiles
    #[arg(long)]
    pub clear_source_hip: bool,
    /// Replace destination HIP profiles
    #[arg(long, value_name = "hip")]
    pub destination_hip: Vec<String>,
    /// Append destination HIP profiles
    #[arg(long, value_name = "hip")]
    pub add_destination_hip: Vec<String>,
    /// Remove destination HIP profiles
    #[arg(long, value_name = "hip")]
    pub remove_destination_hip: Vec<String>,
    /// Clear destination HIP profiles
    #[arg(long)]
    pub clear_destination_hip: bool,
    /// Replace applications
    #[arg(long, value_name = "app")]
    pub application: Vec<String>,
    /// Append applications
    #[arg(long, value_name = "app")]
    pub add_application: Vec<String>,
    /// Remove applications
    #[arg(long, value_name = "app")]
    pub remove_application: Vec<String>,
    /// Clear applications
    #[arg(long)]
    pub clear_application: bool,
    /// Replace services
    #[arg(long, value_name = "svc")]
    pub service: Vec<String>,
    /// Append services
    #[arg(long, value_name = "svc")]
    pub add_service: Vec<String>,
    /// Remove services
    #[arg(long, value_name = "svc")]
    pub remove_service: Vec<String>,
    /// Clear services
    #[arg(long)]
    pub clear_service: bool,
    /// Replace URL categories
    #[arg(long, value_name = "cat")]
    pub category: Vec<String>,
    /// Append URL categories
    #[arg(long, value_name = "cat")]
    pub add_category: Vec<String>,
    /// Remove URL categories
    #[arg(long, value_name = "cat")]
    pub remove_category: Vec<String>,
    /// Clear URL categories
    #[arg(long)]
    pub clear_category: bool,
    /// Replace security profile groups
    #[arg(long, value_name = "group")]
    pub profile_group: Vec<String>,
    /// Append security profile groups
    #[arg(long, value_name = "group")]
    pub add_profile_group: Vec<String>,
    /// Remove security profile groups
    #[arg(long, value_name = "group")]
    pub remove_profile_group: Vec<String>,
    /// Clear `profile_setting`
    #[arg(long)]
    pub clear_profile_group: bool,
    /// Set schedule name
    #[arg(long, value_name = "name")]
    pub schedule: Option<String>,
    /// Clear schedule
    #[arg(long)]
    pub clear_schedule: bool,
    /// Set log forwarding profile
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    /// Clear log forwarding profile
    #[arg(long)]
    pub clear_log_setting: bool,
    /// Log at session start: true or false
    #[arg(long, value_name = "true|false")]
    pub log_start: Option<String>,
    /// Log at session end: true or false
    #[arg(long, value_name = "true|false")]
    pub log_end: Option<String>,
    /// Disable rule: true or false
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    /// Negate source: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    /// Negate destination: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    /// Replace tags
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    /// Append tags
    #[arg(long, value_name = "tag")]
    pub add_tag: Vec<String>,
    /// Remove tags
    #[arg(long, value_name = "tag")]
    pub remove_tag: Vec<String>,
    /// Clear tags
    #[arg(long)]
    pub clear_tags: bool,
    /// Update description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 2. decryption-rules
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct DecryptionRulesGroup {
    #[command(subcommand)]
    pub command: Option<DecryptionRulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DecryptionRulesCommand {
    /// List decryption policy rules in a rulebase
    List(RulebaseListArgs),
    /// Get a decryption rule by name or UUID
    Get(RulebaseGetArgs),
    /// Create a decryption policy rule
    Create(Box<DecryptionRuleCreateArgs>),
    /// Update a decryption policy rule (read-modify-write)
    Update(Box<DecryptionRuleUpdateArgs>),
    /// Reorder a decryption policy rule
    Move(RulebaseMoveArgs),
    /// Delete a decryption policy rule
    Delete(RulebaseDeleteArgs),
    /// Export decryption policy rules as YAML or JSON
    Backup(RulebaseBackupArgs),
    /// Load decryption policy rules from YAML or JSON
    Load(RulebaseLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DecryptionRuleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Rule name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Action: decrypt or no-decrypt
    #[arg(long, value_name = "decrypt|no-decrypt")]
    pub action: Option<String>,
    /// Decryption type: ssl-forward-proxy or ssl-inbound-inspection
    #[arg(long = "type", value_name = "type")]
    pub rule_type: Option<String>,
    /// Certificate name for `--type ssl-inbound-inspection`
    #[arg(long, value_name = "cert")]
    pub ssl_inbound_certificate: Option<String>,
    /// Decryption profile name
    #[arg(long, value_name = "name")]
    pub profile: Option<String>,
    /// Source zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    /// Destination zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    /// Source addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    /// Destination addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    /// Source users (repeatable or comma-separated)
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    /// Source HIP profiles (repeatable or comma-separated)
    #[arg(long, value_name = "hip")]
    pub source_hip: Vec<String>,
    /// Destination HIP profiles (repeatable or comma-separated)
    #[arg(long, value_name = "hip")]
    pub destination_hip: Vec<String>,
    /// Services (repeatable or comma-separated)
    #[arg(long, value_name = "svc")]
    pub service: Vec<String>,
    /// URL categories (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub category: Vec<String>,
    /// Log forwarding profile name
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    /// Log successful TLS handshakes: true or false
    #[arg(long, value_name = "true|false")]
    pub log_success: Option<String>,
    /// Log failed TLS handshakes: true or false
    #[arg(long, value_name = "true|false")]
    pub log_fail: Option<String>,
    /// Disable rule: true or false
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    /// Negate source: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    /// Negate destination: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    /// Description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct DecryptionRuleUpdateArgs {
    /// Decryption rule name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Rename rule
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Action: decrypt or no-decrypt
    #[arg(long, value_name = "decrypt|no-decrypt")]
    pub action: Option<String>,
    /// Decryption type: ssl-forward-proxy or ssl-inbound-inspection
    #[arg(long = "type", value_name = "type")]
    pub rule_type: Option<String>,
    /// Certificate name for `--type ssl-inbound-inspection`
    #[arg(long, value_name = "cert")]
    pub ssl_inbound_certificate: Option<String>,
    /// Clear decryption type
    #[arg(long)]
    pub clear_type: bool,
    /// Decryption profile name
    #[arg(long, value_name = "name")]
    pub profile: Option<String>,
    /// Clear decryption profile
    #[arg(long)]
    pub clear_profile: bool,
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_from: Vec<String>,
    #[arg(long)]
    pub clear_from: bool,
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_to: Vec<String>,
    #[arg(long)]
    pub clear_to: bool,
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_source: Vec<String>,
    #[arg(long)]
    pub clear_source: bool,
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_destination: Vec<String>,
    #[arg(long)]
    pub clear_destination: bool,
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub add_source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub remove_source_user: Vec<String>,
    #[arg(long)]
    pub clear_source_user: bool,
    #[arg(long, value_name = "hip")]
    pub source_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub add_source_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub remove_source_hip: Vec<String>,
    #[arg(long)]
    pub clear_source_hip: bool,
    #[arg(long, value_name = "hip")]
    pub destination_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub add_destination_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub remove_destination_hip: Vec<String>,
    #[arg(long)]
    pub clear_destination_hip: bool,
    #[arg(long, value_name = "svc")]
    pub service: Vec<String>,
    #[arg(long, value_name = "svc")]
    pub add_service: Vec<String>,
    #[arg(long, value_name = "svc")]
    pub remove_service: Vec<String>,
    #[arg(long)]
    pub clear_service: bool,
    #[arg(long, value_name = "cat")]
    pub category: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub add_category: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub remove_category: Vec<String>,
    #[arg(long)]
    pub clear_category: bool,
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    #[arg(long)]
    pub clear_log_setting: bool,
    #[arg(long, value_name = "true|false")]
    pub log_success: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub log_fail: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub add_tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub remove_tag: Vec<String>,
    #[arg(long)]
    pub clear_tags: bool,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 3. app-override-rules
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AppOverrideRulesGroup {
    #[command(subcommand)]
    pub command: Option<AppOverrideRulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AppOverrideRulesCommand {
    /// List application override rules in a rulebase
    List(RulebaseListArgs),
    /// Get an application override rule by name or UUID
    Get(RulebaseGetArgs),
    /// Create an application override rule
    Create(Box<AppOverrideRuleCreateArgs>),
    /// Update an application override rule (read-modify-write)
    Update(Box<AppOverrideRuleUpdateArgs>),
    /// Reorder an application override rule
    Move(RulebaseMoveArgs),
    /// Delete an application override rule
    Delete(RulebaseDeleteArgs),
    /// Export application override rules as YAML or JSON
    Backup(RulebaseBackupArgs),
    /// Load application override rules from YAML or JSON
    Load(RulebaseLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AppOverrideRuleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Rule name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Overriding application name (required unless supplied via `--file`)
    #[arg(long, value_name = "app")]
    pub application: Option<String>,
    /// Destination port or port range (1-65535, required unless supplied via `--file`)
    #[arg(long, value_name = "port")]
    pub port: Option<String>,
    /// Transport protocol: tcp or udp (required unless supplied via `--file`)
    #[arg(long, value_name = "tcp|udp")]
    pub protocol: Option<String>,
    /// Source zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    /// Destination zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    /// Source addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    /// Destination addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    /// Group tag name
    #[arg(long, value_name = "tag")]
    pub group_tag: Option<String>,
    /// Disable rule: true or false
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    /// Negate source: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    /// Negate destination: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    /// Description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AppOverrideRuleUpdateArgs {
    /// Application override rule name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "app")]
    pub application: Option<String>,
    #[arg(long, value_name = "port")]
    pub port: Option<String>,
    #[arg(long, value_name = "tcp|udp")]
    pub protocol: Option<String>,
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_from: Vec<String>,
    #[arg(long)]
    pub clear_from: bool,
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_to: Vec<String>,
    #[arg(long)]
    pub clear_to: bool,
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_source: Vec<String>,
    #[arg(long)]
    pub clear_source: bool,
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_destination: Vec<String>,
    #[arg(long)]
    pub clear_destination: bool,
    #[arg(long, value_name = "tag")]
    pub group_tag: Option<String>,
    #[arg(long)]
    pub clear_group_tag: bool,
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub add_tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub remove_tag: Vec<String>,
    #[arg(long)]
    pub clear_tags: bool,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 4. auth-rules (`authentication-rules`)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AuthRulesGroup {
    #[command(subcommand)]
    pub command: Option<AuthRulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AuthRulesCommand {
    /// List authentication policy rules in a rulebase
    List(RulebaseListArgs),
    /// Get an authentication rule by name or UUID
    Get(RulebaseGetArgs),
    /// Create an authentication policy rule
    Create(Box<AuthRuleCreateArgs>),
    /// Update an authentication policy rule (read-modify-write)
    Update(Box<AuthRuleUpdateArgs>),
    /// Reorder an authentication policy rule
    Move(RulebaseMoveArgs),
    /// Delete an authentication policy rule
    Delete(RulebaseDeleteArgs),
    /// Export authentication policy rules as YAML or JSON
    Backup(RulebaseBackupArgs),
    /// Load authentication policy rules from YAML or JSON
    Load(RulebaseLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AuthRuleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Rule name (required unless supplied via `--file`)
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    /// Authentication enforcement object name
    #[arg(long, value_name = "name")]
    pub authentication_enforcement: Option<String>,
    /// Authentication timeout in minutes (1–1440)
    #[arg(long, value_name = "minutes")]
    pub timeout: Option<String>,
    /// Source zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    /// Destination zones (repeatable or comma-separated)
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    /// Source addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    /// Destination addresses (repeatable or comma-separated)
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    /// Source users (repeatable or comma-separated)
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    /// Source HIP profiles (repeatable or comma-separated)
    #[arg(long, value_name = "hip")]
    pub source_hip: Vec<String>,
    /// Destination HIP profiles (repeatable or comma-separated)
    #[arg(long, value_name = "hip")]
    pub destination_hip: Vec<String>,
    /// HIP profiles (repeatable or comma-separated)
    #[arg(long, value_name = "hip")]
    pub hip_profiles: Vec<String>,
    /// Services (repeatable or comma-separated)
    #[arg(long, value_name = "svc")]
    pub service: Vec<String>,
    /// URL categories (repeatable or comma-separated)
    #[arg(long, value_name = "cat")]
    pub category: Vec<String>,
    /// Group tag name
    #[arg(long, value_name = "tag")]
    pub group_tag: Option<String>,
    /// Log forwarding profile name
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    /// Log authentication timeout events: true or false
    #[arg(long, value_name = "true|false")]
    pub log_authentication_timeout: Option<String>,
    /// Disable rule: true or false
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    /// Negate source: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    /// Negate destination: true or false
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    /// Description
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AuthRuleUpdateArgs {
    /// Authentication rule name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position: pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    #[arg(long, value_name = "name")]
    pub name: Option<String>,
    #[arg(long, value_name = "name")]
    pub authentication_enforcement: Option<String>,
    #[arg(long)]
    pub clear_authentication_enforcement: bool,
    #[arg(long, value_name = "minutes")]
    pub timeout: Option<String>,
    #[arg(long)]
    pub clear_timeout: bool,
    #[arg(long, value_name = "zone")]
    pub from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_from: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_from: Vec<String>,
    #[arg(long)]
    pub clear_from: bool,
    #[arg(long, value_name = "zone")]
    pub to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub add_to: Vec<String>,
    #[arg(long, value_name = "zone")]
    pub remove_to: Vec<String>,
    #[arg(long)]
    pub clear_to: bool,
    #[arg(long, value_name = "addr")]
    pub source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_source: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_source: Vec<String>,
    #[arg(long)]
    pub clear_source: bool,
    #[arg(long, value_name = "addr")]
    pub destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub add_destination: Vec<String>,
    #[arg(long, value_name = "addr")]
    pub remove_destination: Vec<String>,
    #[arg(long)]
    pub clear_destination: bool,
    #[arg(long, value_name = "user")]
    pub source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub add_source_user: Vec<String>,
    #[arg(long, value_name = "user")]
    pub remove_source_user: Vec<String>,
    #[arg(long)]
    pub clear_source_user: bool,
    #[arg(long, value_name = "hip")]
    pub source_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub add_source_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub remove_source_hip: Vec<String>,
    #[arg(long)]
    pub clear_source_hip: bool,
    #[arg(long, value_name = "hip")]
    pub destination_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub add_destination_hip: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub remove_destination_hip: Vec<String>,
    #[arg(long)]
    pub clear_destination_hip: bool,
    #[arg(long, value_name = "hip")]
    pub hip_profiles: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub add_hip_profiles: Vec<String>,
    #[arg(long, value_name = "hip")]
    pub remove_hip_profiles: Vec<String>,
    #[arg(long)]
    pub clear_hip_profiles: bool,
    #[arg(long, value_name = "svc")]
    pub service: Vec<String>,
    #[arg(long, value_name = "svc")]
    pub add_service: Vec<String>,
    #[arg(long, value_name = "svc")]
    pub remove_service: Vec<String>,
    #[arg(long)]
    pub clear_service: bool,
    #[arg(long, value_name = "cat")]
    pub category: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub add_category: Vec<String>,
    #[arg(long, value_name = "cat")]
    pub remove_category: Vec<String>,
    #[arg(long)]
    pub clear_category: bool,
    #[arg(long, value_name = "tag")]
    pub group_tag: Option<String>,
    #[arg(long)]
    pub clear_group_tag: bool,
    #[arg(long, value_name = "name")]
    pub log_setting: Option<String>,
    #[arg(long)]
    pub clear_log_setting: bool,
    #[arg(long, value_name = "true|false")]
    pub log_authentication_timeout: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub disabled: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub negate_source: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub negate_destination: Option<String>,
    #[arg(long, value_name = "tag")]
    pub tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub add_tag: Vec<String>,
    #[arg(long, value_name = "tag")]
    pub remove_tag: Vec<String>,
    #[arg(long)]
    pub clear_tags: bool,
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
