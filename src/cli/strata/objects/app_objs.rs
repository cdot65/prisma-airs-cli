//! CLI definitions for application, user-group, and EDL Strata objects:
//! `applications`, `application-filters`, `application-groups`, `dynamic-user-groups`,
//! `external-dynamic-lists`.

use super::{ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs};
use crate::cli::StrataOverridesArgs;
use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

// ---------------------------------------------------------------------------
// applications (`folder` or `snippet` only)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ApplicationsGroup {
    #[command(subcommand)]
    pub command: Option<ApplicationsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ApplicationsCommand {
    /// List custom applications
    List(ScopedListArgs),
    /// Get a custom application by name or UUID
    Get(ScopedGetArgs),
    /// Create a custom application (`--folder` or `--snippet` only)
    Create(ApplicationCreateArgs),
    /// Update a custom application (read-modify-write)
    Update(ApplicationUpdateArgs),
    /// Delete a custom application
    Delete(ScopedDeleteArgs),
    /// Export custom applications to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load custom applications from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ApplicationCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Application name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Application category (e.g. business-systems)
    #[arg(long, value_name = "category")]
    pub category: Option<String>,
    /// Application subcategory (e.g. database)
    #[arg(long, value_name = "subcategory")]
    pub subcategory: Option<String>,
    /// Underlying technology (e.g. client-server)
    #[arg(long, value_name = "tech")]
    pub technology: Option<String>,
    /// Risk rating (1-5)
    #[arg(long, value_name = "1-5")]
    pub risk: Option<String>,
    /// Default ports (e.g. tcp/8080,udp/9000, repeatable or comma-separated)
    #[arg(long = "port", value_name = "proto/port")]
    pub ports: Vec<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    /// Application is evasive (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub evasive: Option<String>,
    /// Excessive bandwidth use (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub excessive_bandwidth_use: Option<String>,
    /// Has known vulnerabilities (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub has_known_vulnerabilities: Option<String>,
    /// No certifications (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub no_certifications: Option<String>,
    /// Pervasive (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub pervasive: Option<String>,
    /// Prone to misuse (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub prone_to_misuse: Option<String>,
    /// Transfers files (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub transfers_files: Option<String>,
    /// Tunnels other apps (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub tunnels_other_apps: Option<String>,
    /// Used by malware (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub used_by_malware: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ApplicationUpdateArgs {
    /// Application name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename application
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Application category
    #[arg(long, value_name = "category")]
    pub category: Option<String>,
    /// Application subcategory
    #[arg(long, value_name = "subcategory")]
    pub subcategory: Option<String>,
    /// Underlying technology
    #[arg(long, value_name = "tech")]
    pub technology: Option<String>,
    /// Risk rating (1-5)
    #[arg(long, value_name = "1-5")]
    pub risk: Option<String>,
    /// Replace ports
    #[arg(long = "port", value_name = "proto/port")]
    pub ports: Vec<String>,
    /// Add ports
    #[arg(long = "add-port", value_name = "proto/port")]
    pub add_ports: Vec<String>,
    /// Remove ports
    #[arg(long = "remove-port", value_name = "proto/port")]
    pub remove_ports: Vec<String>,
    /// Clear ports
    #[arg(long)]
    pub clear_ports: bool,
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
    #[arg(long, value_name = "true|false")]
    pub evasive: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub excessive_bandwidth_use: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub has_known_vulnerabilities: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub no_certifications: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub pervasive: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub prone_to_misuse: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub transfers_files: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tunnels_other_apps: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub used_by_malware: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// application-filters (`folder` or `snippet` only)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ApplicationFiltersGroup {
    #[command(subcommand)]
    pub command: Option<ApplicationFiltersCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ApplicationFiltersCommand {
    /// List application filters
    List(ScopedListArgs),
    /// Get an application filter by name or UUID
    Get(ScopedGetArgs),
    /// Create an application filter (`--folder` or `--snippet` only)
    Create(Box<ApplicationFilterCreateArgs>),
    /// Update an application filter (read-modify-write)
    Update(Box<ApplicationFilterUpdateArgs>),
    /// Delete an application filter
    Delete(ScopedDeleteArgs),
    /// Export application filters to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load application filters from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ApplicationFilterCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Filter name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Match categories (repeatable or comma-separated)
    #[arg(long = "category", value_name = "cat")]
    pub categories: Vec<String>,
    /// Match sub-categories (repeatable or comma-separated)
    #[arg(long = "sub-category", value_name = "subcat")]
    pub sub_categories: Vec<String>,
    /// Match technologies (repeatable or comma-separated)
    #[arg(long = "technology", value_name = "tech")]
    pub technologies: Vec<String>,
    /// Excluded application names (repeatable or comma-separated)
    #[arg(long = "exclude", value_name = "app")]
    pub exclude: Vec<String>,
    /// Match risk levels 1-5 (repeatable or comma-separated)
    #[arg(long = "risk", value_name = "1-5")]
    pub risks: Vec<String>,
    /// SaaS certifications (repeatable or comma-separated)
    #[arg(long = "saas-certification", value_name = "cert")]
    pub saas_certifications: Vec<String>,
    /// SaaS risk levels (repeatable or comma-separated)
    #[arg(long = "saas-risk", value_name = "level")]
    pub saas_risks: Vec<String>,
    /// Tags (repeatable or comma-separated)
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    #[arg(long, value_name = "true|false")]
    pub is_saas: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub new_appid: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub evasive: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub excessive_bandwidth_use: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub has_known_vulnerabilities: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub pervasive: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub prone_to_misuse: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub transfers_files: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tunnels_other_apps: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub used_by_malware: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ApplicationFilterUpdateArgs {
    /// Application filter name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename filter
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    #[arg(long = "category", value_name = "cat")]
    pub categories: Vec<String>,
    #[arg(long = "add-category", value_name = "cat")]
    pub add_categories: Vec<String>,
    #[arg(long = "remove-category", value_name = "cat")]
    pub remove_categories: Vec<String>,
    #[arg(long)]
    pub clear_categories: bool,
    #[arg(long = "sub-category", value_name = "subcat")]
    pub sub_categories: Vec<String>,
    #[arg(long = "add-sub-category", value_name = "subcat")]
    pub add_sub_categories: Vec<String>,
    #[arg(long = "remove-sub-category", value_name = "subcat")]
    pub remove_sub_categories: Vec<String>,
    #[arg(long)]
    pub clear_sub_categories: bool,
    #[arg(long = "technology", value_name = "tech")]
    pub technologies: Vec<String>,
    #[arg(long = "add-technology", value_name = "tech")]
    pub add_technologies: Vec<String>,
    #[arg(long = "remove-technology", value_name = "tech")]
    pub remove_technologies: Vec<String>,
    #[arg(long)]
    pub clear_technologies: bool,
    #[arg(long = "exclude", value_name = "app")]
    pub exclude: Vec<String>,
    #[arg(long = "add-exclude", value_name = "app")]
    pub add_exclude: Vec<String>,
    #[arg(long = "remove-exclude", value_name = "app")]
    pub remove_exclude: Vec<String>,
    #[arg(long)]
    pub clear_exclude: bool,
    #[arg(long = "risk", value_name = "1-5")]
    pub risks: Vec<String>,
    #[arg(long)]
    pub clear_risks: bool,
    #[arg(long = "saas-certification", value_name = "cert")]
    pub saas_certifications: Vec<String>,
    #[arg(long = "saas-risk", value_name = "level")]
    pub saas_risks: Vec<String>,
    #[arg(long = "tag", value_name = "tag")]
    pub tags: Vec<String>,
    #[arg(long = "add-tag", value_name = "tag")]
    pub add_tags: Vec<String>,
    #[arg(long = "remove-tag", value_name = "tag")]
    pub remove_tags: Vec<String>,
    #[arg(long)]
    pub clear_tags: bool,
    #[arg(long, value_name = "true|false")]
    pub is_saas: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub new_appid: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub evasive: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub excessive_bandwidth_use: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub has_known_vulnerabilities: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub pervasive: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub prone_to_misuse: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub transfers_files: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub tunnels_other_apps: Option<String>,
    #[arg(long, value_name = "true|false")]
    pub used_by_malware: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// application-groups
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ApplicationGroupsGroup {
    #[command(subcommand)]
    pub command: Option<ApplicationGroupsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ApplicationGroupsCommand {
    /// List application groups
    List(ScopedListArgs),
    /// Get an application group by name or UUID
    Get(ScopedGetArgs),
    /// Create an application group
    Create(ApplicationGroupCreateArgs),
    /// Update an application group (read-modify-write)
    Update(ApplicationGroupUpdateArgs),
    /// Delete an application group
    Delete(ScopedDeleteArgs),
    /// Export application groups to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load application groups from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct ApplicationGroupCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Member application/filter/group names (repeatable or comma-separated)
    #[arg(long = "member", value_name = "app")]
    pub members: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct ApplicationGroupUpdateArgs {
    /// Application group name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename group
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Replace members
    #[arg(long = "member", value_name = "app")]
    pub members: Vec<String>,
    /// Add members
    #[arg(long = "add-member", value_name = "app")]
    pub add_members: Vec<String>,
    /// Remove members
    #[arg(long = "remove-member", value_name = "app")]
    pub remove_members: Vec<String>,
    /// Clear members
    #[arg(long)]
    pub clear_members: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// dynamic-user-groups
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct DynamicUserGroupsGroup {
    #[command(subcommand)]
    pub command: Option<DynamicUserGroupsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum DynamicUserGroupsCommand {
    /// List dynamic user groups
    List(ScopedListArgs),
    /// Get a dynamic user group by name or UUID
    Get(ScopedGetArgs),
    /// Create a dynamic user group
    Create(DynamicUserGroupCreateArgs),
    /// Update a dynamic user group (read-modify-write)
    Update(DynamicUserGroupUpdateArgs),
    /// Delete a dynamic user group
    Delete(ScopedDeleteArgs),
    /// Export dynamic user groups to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load dynamic user groups from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DynamicUserGroupCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Tag-based user match filter expression
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filter: Option<String>,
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
pub struct DynamicUserGroupUpdateArgs {
    /// Dynamic user group name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename group
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Tag-based user match filter expression
    #[arg(long, value_name = "expr", allow_hyphen_values = true)]
    pub filter: Option<String>,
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
// external-dynamic-lists (EDL, with secret auth password channels)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct ExternalDynamicListsGroup {
    #[command(subcommand)]
    pub command: Option<ExternalDynamicListsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum ExternalDynamicListsCommand {
    /// List external dynamic lists
    List(ScopedListArgs),
    /// Get an external dynamic list by name or UUID
    Get(ScopedGetArgs),
    /// Create an external dynamic list
    Create(EdlCreateArgs),
    /// Update an external dynamic list (read-modify-write)
    Update(EdlUpdateArgs),
    /// Delete an external dynamic list
    Delete(ScopedDeleteArgs),
    /// Export external dynamic lists to YAML or JSON
    Backup(ScopedBackupArgs),
    /// Bulk-load external dynamic lists from YAML or JSON
    Load(ScopedLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct EdlCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// EDL name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// EDL type: ip, domain, url, imsi, imei, predefined-ip, predefined-url
    #[arg(long = "type", value_name = "kind")]
    pub edl_type: Option<String>,
    /// Source list URL
    #[arg(long, value_name = "url")]
    pub url: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Certificate profile for HTTPS verification
    #[arg(long, value_name = "profile")]
    pub certificate_profile: Option<String>,
    /// Expand subdomains for domain EDLs (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub expand_domain: Option<String>,
    /// Exception entries (repeatable or comma-separated)
    #[arg(long = "exception", value_name = "entry")]
    pub exceptions: Vec<String>,
    /// Update schedule: five-minute, hourly, daily, weekly, monthly
    #[arg(long, value_name = "freq")]
    pub recurring: Option<String>,
    /// Hour of day (`00`-`23`) for daily/weekly/monthly schedules
    #[arg(long, value_name = "HH")]
    pub at: Option<String>,
    /// Day of week (`sunday`..`saturday`) for weekly schedules
    #[arg(long, value_name = "day")]
    pub day_of_week: Option<String>,
    /// Day of month (`1`-`31`) for monthly schedules
    #[arg(long, value_name = "1-31")]
    pub day_of_month: Option<String>,
    /// HTTP basic auth username
    #[arg(long, value_name = "user")]
    pub auth_username: Option<String>,
    /// HTTP basic auth password (warns on stderr; prefer --auth-password-stdin or --auth-password-file)
    #[arg(long, value_name = "secret", allow_hyphen_values = true)]
    pub auth_password: Option<String>,
    /// Read HTTP basic auth password from piped stdin
    #[arg(long)]
    pub auth_password_stdin: bool,
    /// Read HTTP basic auth password from a file
    #[arg(long, value_name = "path")]
    pub auth_password_file: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct EdlUpdateArgs {
    /// EDL name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename EDL
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// EDL type (if changing or disambiguating): ip, domain, url, imsi, imei, predefined-ip, predefined-url
    #[arg(long = "type", value_name = "kind")]
    pub edl_type: Option<String>,
    /// Source list URL
    #[arg(long, value_name = "url")]
    pub url: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Certificate profile
    #[arg(long, value_name = "profile")]
    pub certificate_profile: Option<String>,
    /// Expand subdomains (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub expand_domain: Option<String>,
    /// Replace exception entries
    #[arg(long = "exception", value_name = "entry")]
    pub exceptions: Vec<String>,
    /// Add exception entries
    #[arg(long = "add-exception", value_name = "entry")]
    pub add_exceptions: Vec<String>,
    /// Remove exception entries
    #[arg(long = "remove-exception", value_name = "entry")]
    pub remove_exceptions: Vec<String>,
    /// Clear all exception entries
    #[arg(long)]
    pub clear_exceptions: bool,
    /// Update schedule: five-minute, hourly, daily, weekly, monthly
    #[arg(long, value_name = "freq")]
    pub recurring: Option<String>,
    /// Hour of day (`00`-`23`)
    #[arg(long, value_name = "HH")]
    pub at: Option<String>,
    /// Day of week (`sunday`..`saturday`)
    #[arg(long, value_name = "day")]
    pub day_of_week: Option<String>,
    /// Day of month (`1`-`31`)
    #[arg(long, value_name = "1-31")]
    pub day_of_month: Option<String>,
    /// HTTP basic auth username
    #[arg(long, value_name = "user")]
    pub auth_username: Option<String>,
    /// HTTP basic auth password (warns on stderr; prefer --auth-password-stdin or --auth-password-file)
    #[arg(long, value_name = "secret", allow_hyphen_values = true)]
    pub auth_password: Option<String>,
    /// Read HTTP basic auth password from piped stdin
    #[arg(long)]
    pub auth_password_stdin: bool,
    /// Read HTTP basic auth password from a file
    #[arg(long, value_name = "path")]
    pub auth_password_file: Option<String>,
    /// Remove HTTP basic auth
    #[arg(long)]
    pub clear_auth: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}
