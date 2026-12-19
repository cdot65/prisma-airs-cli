//! CLI definitions for core network/tagging Strata objects:
//! `addresses`, `address-groups`, `services`, `service-groups`, `regions`, `tags`, `schedules`.

use super::{ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs};
use crate::cli::StrataOverridesArgs;
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// addresses
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AddressesGroup {
    #[command(subcommand)]
    pub command: Option<AddressesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AddressesCommand {
    /// List address objects
    List(ScopedListArgs),
    /// Get an address object by name or UUID
    Get(ScopedGetArgs),
    /// Create an address object
    Create(AddressCreateArgs),
    /// Update an address object (read-modify-write)
    Update(AddressUpdateArgs),
    /// Delete an address object
    Delete(ScopedDeleteArgs),
    /// Export address objects to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load address objects from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AddressCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Object name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// IPv4/IPv6 CIDR address (e.g. 10.1.1.10/32)
    #[arg(long, value_name = "cidr")]
    pub ip_netmask: Option<String>,
    /// IP range (e.g. 10.1.1.1-10.1.1.20)
    #[arg(long, value_name = "range")]
    pub ip_range: Option<String>,
    /// IP wildcard mask (e.g. 10.20.1.0/0.0.248.255)
    #[arg(long, value_name = "wildcard")]
    pub ip_wildcard: Option<String>,
    /// Fully qualified domain name (e.g. api.example.com)
    #[arg(long, value_name = "fqdn")]
    pub fqdn: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AddressUpdateArgs {
    /// Address name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename object
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Set IPv4/IPv6 CIDR (replaces any prior address type)
    #[arg(long, value_name = "cidr")]
    pub ip_netmask: Option<String>,
    /// Set IP range (replaces any prior address type)
    #[arg(long, value_name = "range")]
    pub ip_range: Option<String>,
    /// Set IP wildcard (replaces any prior address type)
    #[arg(long, value_name = "wildcard")]
    pub ip_wildcard: Option<String>,
    /// Set FQDN (replaces any prior address type)
    #[arg(long, value_name = "fqdn")]
    pub fqdn: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Replace tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    /// Add tags (repeatable or comma-separated)
    #[arg(long = "add-tag", value_name = "tag")]
    pub add_tags: Vec<String>,
    /// Remove tags (repeatable or comma-separated)
    #[arg(long = "remove-tag", value_name = "tag")]
    pub remove_tags: Vec<String>,
    /// Clear all tags
    #[arg(long)]
    pub clear_tags: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// address-groups
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct AddressGroupsGroup {
    #[command(subcommand)]
    pub command: Option<AddressGroupsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum AddressGroupsCommand {
    /// List address groups
    List(ScopedListArgs),
    /// Get an address group by name or UUID
    Get(ScopedGetArgs),
    /// Create an address group (static via `--member` or dynamic via `--dynamic-filter`)
    Create(AddressGroupCreateArgs),
    /// Update an address group (read-modify-write)
    Update(AddressGroupUpdateArgs),
    /// Delete an address group
    Delete(ScopedDeleteArgs),
    /// Export address groups to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load address groups from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct AddressGroupCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Static member address names (repeatable or comma-separated)
    #[arg(long = "member", value_name = "address")]
    pub members: Vec<String>,
    /// Dynamic filter expression (e.g. "'prod' and 'web'")
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub dynamic_filter: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct AddressGroupUpdateArgs {
    /// Address group name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename group
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Replace static members (repeatable or comma-separated)
    #[arg(long = "member", value_name = "address")]
    pub members: Vec<String>,
    /// Add static members (repeatable or comma-separated)
    #[arg(long = "add-member", value_name = "address")]
    pub add_members: Vec<String>,
    /// Remove static members (repeatable or comma-separated)
    #[arg(long = "remove-member", value_name = "address")]
    pub remove_members: Vec<String>,
    /// Clear static members
    #[arg(long)]
    pub clear_members: bool,
    /// Set dynamic filter expression (converts group to dynamic)
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub dynamic_filter: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Replace tags
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    /// Add tags
    #[arg(long = "add-tag", value_name = "tag")]
    pub add_tags: Vec<String>,
    /// Remove tags
    #[arg(long = "remove-tag", value_name = "tag")]
    pub remove_tags: Vec<String>,
    /// Clear all tags
    #[arg(long)]
    pub clear_tags: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// services
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ServicesGroup {
    #[command(subcommand)]
    pub command: Option<ServicesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ServicesCommand {
    /// List service objects
    List(ScopedListArgs),
    /// Get a service object by name or UUID
    Get(ScopedGetArgs),
    /// Create a TCP or UDP service object
    Create(ServiceCreateArgs),
    /// Update a service object (read-modify-write)
    Update(ServiceUpdateArgs),
    /// Delete a service object
    Delete(ScopedDeleteArgs),
    /// Export service objects to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load service objects from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ServiceCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Service name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Protocol: tcp or udp
    #[arg(long, value_name = "tcp|udp")]
    pub protocol: Option<String>,
    /// Destination port(s) (e.g. 443, 8080-8090, 80,443)
    #[arg(long, value_name = "ports")]
    pub port: Option<String>,
    /// Optional session timeout override (seconds)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Optional TCP half-close timeout override (seconds)
    #[arg(long, value_name = "secs")]
    pub halfclose_timeout: Option<String>,
    /// Optional TCP time-wait timeout override (seconds)
    #[arg(long, value_name = "secs")]
    pub timewait_timeout: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ServiceUpdateArgs {
    /// Service name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename service
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Protocol: tcp or udp
    #[arg(long, value_name = "tcp|udp")]
    pub protocol: Option<String>,
    /// Destination port(s)
    #[arg(long, value_name = "ports")]
    pub port: Option<String>,
    /// Session timeout override (seconds)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// TCP half-close timeout override (seconds)
    #[arg(long, value_name = "secs")]
    pub halfclose_timeout: Option<String>,
    /// TCP time-wait timeout override (seconds)
    #[arg(long, value_name = "secs")]
    pub timewait_timeout: Option<String>,
    /// Clear protocol timeout overrides
    #[arg(long)]
    pub clear_override: bool,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Replace tags
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    /// Add tags
    #[arg(long = "add-tag", value_name = "tag")]
    pub add_tags: Vec<String>,
    /// Remove tags
    #[arg(long = "remove-tag", value_name = "tag")]
    pub remove_tags: Vec<String>,
    /// Clear all tags
    #[arg(long)]
    pub clear_tags: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// service-groups
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ServiceGroupsGroup {
    #[command(subcommand)]
    pub command: Option<ServiceGroupsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ServiceGroupsCommand {
    /// List service groups
    List(ScopedListArgs),
    /// Get a service group by name or UUID
    Get(ScopedGetArgs),
    /// Create a service group
    Create(ServiceGroupCreateArgs),
    /// Update a service group (read-modify-write)
    Update(ServiceGroupUpdateArgs),
    /// Delete a service group
    Delete(ScopedDeleteArgs),
    /// Export service groups to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load service groups from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ServiceGroupCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Service group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Member service names (repeatable or comma-separated)
    #[arg(long = "member", value_name = "service")]
    pub members: Vec<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ServiceGroupUpdateArgs {
    /// Service group name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename service group
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Replace members
    #[arg(long = "member", value_name = "service")]
    pub members: Vec<String>,
    /// Add members
    #[arg(long = "add-member", value_name = "service")]
    pub add_members: Vec<String>,
    /// Remove members
    #[arg(long = "remove-member", value_name = "service")]
    pub remove_members: Vec<String>,
    /// Clear members
    #[arg(long)]
    pub clear_members: bool,
    /// Replace tags
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    /// Add tags
    #[arg(long = "add-tag", value_name = "tag")]
    pub add_tags: Vec<String>,
    /// Remove tags
    #[arg(long = "remove-tag", value_name = "tag")]
    pub remove_tags: Vec<String>,
    /// Clear tags
    #[arg(long)]
    pub clear_tags: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// regions
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct RegionsGroup {
    #[command(subcommand)]
    pub command: Option<RegionsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum RegionsCommand {
    /// List region objects
    List(ScopedListArgs),
    /// Get a region object by name or UUID
    Get(ScopedGetArgs),
    /// Create a region object
    Create(RegionCreateArgs),
    /// Update a region object (read-modify-write)
    Update(RegionUpdateArgs),
    /// Delete a region object
    Delete(ScopedDeleteArgs),
    /// Export region objects to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load region objects from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct RegionCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Region name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// IP/CIDR addresses in this region (repeatable or comma-separated)
    #[arg(long = "address", value_name = "cidr")]
    pub addresses: Vec<String>,
    /// Latitude (-90 to 90; requires `--longitude`)
    #[arg(long, value_name = "deg", allow_hyphen_values = true)]
    pub latitude: Option<String>,
    /// Longitude (-180 to 180; requires `--latitude`)
    #[arg(long, value_name = "deg", allow_hyphen_values = true)]
    pub longitude: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct RegionUpdateArgs {
    /// Region name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename region
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Replace addresses
    #[arg(long = "address", value_name = "cidr")]
    pub addresses: Vec<String>,
    /// Add addresses
    #[arg(long = "add-address", value_name = "cidr")]
    pub add_addresses: Vec<String>,
    /// Remove addresses
    #[arg(long = "remove-address", value_name = "cidr")]
    pub remove_addresses: Vec<String>,
    /// Clear all addresses
    #[arg(long)]
    pub clear_addresses: bool,
    /// Latitude (-90 to 90)
    #[arg(long, value_name = "deg", allow_hyphen_values = true)]
    pub latitude: Option<String>,
    /// Longitude (-180 to 180)
    #[arg(long, value_name = "deg", allow_hyphen_values = true)]
    pub longitude: Option<String>,
    /// Clear geo_location
    #[arg(long)]
    pub clear_geo_location: bool,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Replace tags
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    /// Add tags
    #[arg(long = "add-tag", value_name = "tag")]
    pub add_tags: Vec<String>,
    /// Remove tags
    #[arg(long = "remove-tag", value_name = "tag")]
    pub remove_tags: Vec<String>,
    /// Clear tags
    #[arg(long)]
    pub clear_tags: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// tags
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct TagsGroup {
    #[command(subcommand)]
    pub command: Option<TagsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum TagsCommand {
    /// List tags
    List(ScopedListArgs),
    /// Get a tag by name or UUID
    Get(ScopedGetArgs),
    /// Create a tag
    Create(TagCreateArgs),
    /// Update a tag (read-modify-write)
    Update(TagUpdateArgs),
    /// Delete a tag
    Delete(ScopedDeleteArgs),
    /// Export tags to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load tags from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct TagCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Tag name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Tag color name (e.g. Red, Green, Blue, "Forest Green")
    #[arg(long, value_name = "color")]
    pub color: Option<String>,
    /// Tag comments
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub comments: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct TagUpdateArgs {
    /// Tag name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename tag
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Tag color name
    #[arg(long, value_name = "color")]
    pub color: Option<String>,
    /// Clear color
    #[arg(long)]
    pub clear_color: bool,
    /// Tag comments
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub comments: Option<String>,
    /// Clear comments
    #[arg(long)]
    pub clear_comments: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// schedules
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SchedulesGroup {
    #[command(subcommand)]
    pub command: Option<SchedulesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SchedulesCommand {
    /// List schedules
    List(ScopedListArgs),
    /// Get a schedule by name or UUID
    Get(ScopedGetArgs),
    /// Create a schedule (non-recurring, recurring daily, or recurring weekly)
    Create(ScheduleCreateArgs),
    /// Update a schedule (read-modify-write)
    Update(ScheduleUpdateArgs),
    /// Delete a schedule
    Delete(ScopedDeleteArgs),
    /// Export schedules to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load schedules from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ScheduleCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Schedule name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Non-recurring date/time ranges (YYYY/MM/DD@hh:mm-YYYY/MM/DD@hh:mm, repeatable or comma-separated)
    #[arg(long = "non-recurring", value_name = "range")]
    pub non_recurring: Vec<String>,
    /// Recurring daily time ranges (hh:mm-hh:mm, repeatable or comma-separated)
    #[arg(long = "daily", value_name = "range")]
    pub daily: Vec<String>,
    /// Recurring Monday time ranges (hh:mm-hh:mm, repeatable or comma-separated)
    #[arg(long = "monday", value_name = "range")]
    pub monday: Vec<String>,
    /// Recurring Tuesday time ranges
    #[arg(long = "tuesday", value_name = "range")]
    pub tuesday: Vec<String>,
    /// Recurring Wednesday time ranges
    #[arg(long = "wednesday", value_name = "range")]
    pub wednesday: Vec<String>,
    /// Recurring Thursday time ranges
    #[arg(long = "thursday", value_name = "range")]
    pub thursday: Vec<String>,
    /// Recurring Friday time ranges
    #[arg(long = "friday", value_name = "range")]
    pub friday: Vec<String>,
    /// Recurring Saturday time ranges
    #[arg(long = "saturday", value_name = "range")]
    pub saturday: Vec<String>,
    /// Recurring Sunday time ranges
    #[arg(long = "sunday", value_name = "range")]
    pub sunday: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ScheduleUpdateArgs {
    /// Schedule name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename schedule
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Replace with non-recurring date/time ranges
    #[arg(long = "non-recurring", value_name = "range")]
    pub non_recurring: Vec<String>,
    /// Replace with recurring daily time ranges
    #[arg(long = "daily", value_name = "range")]
    pub daily: Vec<String>,
    /// Set Monday recurring time ranges
    #[arg(long = "monday", value_name = "range")]
    pub monday: Vec<String>,
    /// Set Tuesday recurring time ranges
    #[arg(long = "tuesday", value_name = "range")]
    pub tuesday: Vec<String>,
    /// Set Wednesday recurring time ranges
    #[arg(long = "wednesday", value_name = "range")]
    pub wednesday: Vec<String>,
    /// Set Thursday recurring time ranges
    #[arg(long = "thursday", value_name = "range")]
    pub thursday: Vec<String>,
    /// Set Friday recurring time ranges
    #[arg(long = "friday", value_name = "range")]
    pub friday: Vec<String>,
    /// Set Saturday recurring time ranges
    #[arg(long = "saturday", value_name = "range")]
    pub saturday: Vec<String>,
    /// Set Sunday recurring time ranges
    #[arg(long = "sunday", value_name = "range")]
    pub sunday: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
