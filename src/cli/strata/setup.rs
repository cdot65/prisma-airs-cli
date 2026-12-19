//! CLI definitions for `airs strata setup` (`devices`, `folders`, `labels`, `snippets`, `variables`).

use super::{DeleteRefArgs, GetRefArgs, StrataBackupArgs, StrataLoadArgs, StrataOverridesArgs};
use crate::strata::container::ContainerArgs;
use crate::strata::list_query::StrataListArgs;
use clap::{Args, Subcommand};

const SETUP_EXAMPLES: &str = "Examples:
  $ airs strata setup folders list --output table
  $ airs strata setup folders create --name Texas --parent All --description \"Texas branch firewalls\"
  $ airs strata setup variables create --folder Texas --name '$dns_primary' --type ip-netmask --value 10.1.0.53";

#[derive(Args, Clone)]
#[command(after_help = SETUP_EXAMPLES)]
pub struct SetupGroup {
    #[command(subcommand)]
    pub command: Option<SetupCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SetupCommand {
    /// Manage Strata Cloud Manager onboarded devices (`list`, `get`, `update`, `backup`)
    #[command(visible_alias = "device")]
    Devices(SetupDevicesGroup),
    /// Manage Strata Cloud Manager configuration folders
    #[command(visible_alias = "folder")]
    Folders(SetupFoldersGroup),
    /// Manage Strata Cloud Manager labels
    #[command(visible_alias = "label")]
    Labels(SetupLabelsGroup),
    /// Manage Strata Cloud Manager configuration snippets and folder associations
    #[command(visible_alias = "snippet")]
    Snippets(SetupSnippetsGroup),
    /// Manage Strata Cloud Manager configuration variables
    #[command(visible_alias = "variable")]
    Variables(SetupVariablesGroup),
}

// ---------------------------------------------------------------------------
// setup devices (read + update + backup; onboarded out-of-band)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SetupDevicesGroup {
    #[command(subcommand)]
    pub command: Option<SetupDevicesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SetupDevicesCommand {
    /// List onboarded devices
    List(StrataListArgs),
    /// Get a device by name or ID
    Get(GetRefArgs),
    /// Update writable fields of a device (read-modify-write)
    Update(Box<DeviceUpdateArgs>),
    /// Export onboarded devices to YAML or JSON
    Backup(StrataBackupArgs),
}

#[derive(Args, Clone, Debug)]
pub struct DeviceUpdateArgs {
    /// Device name or ID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub display_name: Option<String>,
    /// Target folder name
    #[arg(long, value_name = "folder", allow_hyphen_values = true)]
    pub folder: Option<String>,
    /// Device hostname
    #[arg(long, value_name = "hostname", allow_hyphen_values = true)]
    pub hostname: Option<String>,
    /// Replace labels (repeatable or comma-separated)
    #[arg(long = "label", value_name = "label")]
    pub labels: Vec<String>,
    /// Add labels (repeatable or comma-separated)
    #[arg(long = "add-label", value_name = "label")]
    pub add_labels: Vec<String>,
    /// Remove labels (repeatable or comma-separated)
    #[arg(long = "remove-label", value_name = "label")]
    pub remove_labels: Vec<String>,
    /// Clear all labels
    #[arg(long)]
    pub clear_labels: bool,
    /// Replace snippets (repeatable or comma-separated)
    #[arg(long = "snippet", value_name = "snippet")]
    pub snippets: Vec<String>,
    /// Add snippets (repeatable or comma-separated)
    #[arg(long = "add-snippet", value_name = "snippet")]
    pub add_snippets: Vec<String>,
    /// Remove snippets (repeatable or comma-separated)
    #[arg(long = "remove-snippet", value_name = "snippet")]
    pub remove_snippets: Vec<String>,
    /// Clear all snippets
    #[arg(long)]
    pub clear_snippets: bool,
    /// Whether this device is device-only (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub device_only: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// setup folders
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SetupFoldersGroup {
    #[command(subcommand)]
    pub command: Option<SetupFoldersCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SetupFoldersCommand {
    /// List folders
    List(StrataListArgs),
    /// Get a folder by name or UUID
    Get(GetRefArgs),
    /// Create a folder
    Create(FolderCreateArgs),
    /// Update a folder (read-modify-write)
    Update(FolderUpdateArgs),
    /// Delete a folder by name or UUID
    Delete(DeleteRefArgs),
    /// Export folders to YAML or JSON
    Backup(StrataBackupArgs),
    /// Bulk-load folders from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct FolderCreateArgs {
    /// Folder name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Parent folder name (e.g. "All")
    #[arg(long, value_name = "parent", allow_hyphen_values = true)]
    pub parent: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub display_name: Option<String>,
    /// Labels to attach (repeatable or comma-separated)
    #[arg(long = "label", value_name = "label")]
    pub labels: Vec<String>,
    /// Snippets to associate with this folder (repeatable or comma-separated)
    #[arg(long = "snippet", value_name = "snippet")]
    pub snippets: Vec<String>,
    /// Folder type
    #[arg(long = "type", value_name = "type")]
    pub folder_type: Option<String>,
    /// Device model (for device-only folders)
    #[arg(long, value_name = "model")]
    pub model: Option<String>,
    /// Device serial number (for device-only folders)
    #[arg(long, value_name = "serial")]
    pub serial_number: Option<String>,
    /// Mark folder as device-only (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub device_only: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct FolderUpdateArgs {
    /// Folder name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    /// Rename the folder
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Parent folder name
    #[arg(long, value_name = "parent", allow_hyphen_values = true)]
    pub parent: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub display_name: Option<String>,
    /// Replace labels (repeatable or comma-separated)
    #[arg(long = "label", value_name = "label")]
    pub labels: Vec<String>,
    /// Add labels (repeatable or comma-separated)
    #[arg(long = "add-label", value_name = "label")]
    pub add_labels: Vec<String>,
    /// Remove labels (repeatable or comma-separated)
    #[arg(long = "remove-label", value_name = "label")]
    pub remove_labels: Vec<String>,
    /// Clear all labels
    #[arg(long)]
    pub clear_labels: bool,
    /// Replace associated snippets (repeatable or comma-separated)
    #[arg(long = "snippet", value_name = "snippet")]
    pub snippets: Vec<String>,
    /// Associate additional snippets (repeatable or comma-separated)
    #[arg(long = "add-snippet", value_name = "snippet")]
    pub add_snippets: Vec<String>,
    /// Disassociate snippets (repeatable or comma-separated)
    #[arg(long = "remove-snippet", value_name = "snippet")]
    pub remove_snippets: Vec<String>,
    /// Clear all associated snippets
    #[arg(long)]
    pub clear_snippets: bool,
    /// Folder type
    #[arg(long = "type", value_name = "type")]
    pub folder_type: Option<String>,
    /// Device model
    #[arg(long, value_name = "model")]
    pub model: Option<String>,
    /// Device serial number
    #[arg(long, value_name = "serial")]
    pub serial_number: Option<String>,
    /// Mark folder as device-only (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub device_only: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// setup labels
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SetupLabelsGroup {
    #[command(subcommand)]
    pub command: Option<SetupLabelsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SetupLabelsCommand {
    /// List labels
    List(StrataListArgs),
    /// Get a label by name or UUID
    Get(GetRefArgs),
    /// Create a label
    Create(LabelCreateArgs),
    /// Update a label (read-modify-write)
    Update(LabelUpdateArgs),
    /// Delete a label by name or UUID
    Delete(DeleteRefArgs),
    /// Export labels to YAML or JSON
    Backup(StrataBackupArgs),
    /// Bulk-load labels from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct LabelCreateArgs {
    /// Label name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct LabelUpdateArgs {
    /// Label name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    /// Rename the label
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// setup snippets (+ associate / disassociate folder)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SetupSnippetsGroup {
    #[command(subcommand)]
    pub command: Option<SetupSnippetsCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SetupSnippetsCommand {
    /// List snippets
    List(StrataListArgs),
    /// Get a snippet by name or UUID
    Get(GetRefArgs),
    /// Create a snippet
    Create(SnippetCreateArgs),
    /// Update a snippet (read-modify-write)
    Update(SnippetUpdateArgs),
    /// Delete a snippet by name or UUID
    Delete(DeleteRefArgs),
    /// Associate a snippet with a folder (updates folder's `snippets` list)
    Associate(SnippetFolderArgs),
    /// Disassociate a snippet from a folder (updates folder's `snippets` list)
    Disassociate(SnippetFolderArgs),
    /// Export snippets to YAML or JSON
    Backup(StrataBackupArgs),
    /// Bulk-load snippets from YAML or JSON
    Load(StrataLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct SnippetCreateArgs {
    /// Snippet name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Labels to attach (repeatable or comma-separated)
    #[arg(long = "label", value_name = "label")]
    pub labels: Vec<String>,
    /// Enable snippet prefix (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub enable_prefix: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct SnippetUpdateArgs {
    /// Snippet name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    /// Rename the snippet
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    /// Replace labels (repeatable or comma-separated)
    #[arg(long = "label", value_name = "label")]
    pub labels: Vec<String>,
    /// Add labels (repeatable or comma-separated)
    #[arg(long = "add-label", value_name = "label")]
    pub add_labels: Vec<String>,
    /// Remove labels (repeatable or comma-separated)
    #[arg(long = "remove-label", value_name = "label")]
    pub remove_labels: Vec<String>,
    /// Clear all labels
    #[arg(long)]
    pub clear_labels: bool,
    /// Enable snippet prefix (`true` or `false`)
    #[arg(long, value_name = "true|false")]
    pub enable_prefix: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct SnippetFolderArgs {
    /// Snippet name or UUID
    #[arg(value_name = "snippet")]
    pub snippet: String,
    /// Target folder name or UUID
    #[arg(long, value_name = "folder")]
    pub folder: String,
}

// ---------------------------------------------------------------------------
// setup variables (container-scoped: folder / snippet / device)
// ---------------------------------------------------------------------------

#[derive(Args, Clone)]
pub struct SetupVariablesGroup {
    #[command(subcommand)]
    pub command: Option<SetupVariablesCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SetupVariablesCommand {
    /// List variables in a container
    List(VariableListArgs),
    /// Get a variable by name or UUID
    Get(VariableGetArgs),
    /// Create a variable in a container
    Create(VariableCreateArgs),
    /// Update a variable (read-modify-write)
    Update(VariableUpdateArgs),
    /// Delete a variable by name or UUID
    Delete(VariableDeleteArgs),
    /// Export variables from a container to YAML or JSON
    Backup(VariableBackupArgs),
    /// Bulk-load variables into a container from YAML or JSON
    Load(VariableLoadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct VariableListArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[command(flatten)]
    pub list: StrataListArgs,
}

#[derive(Args, Clone, Debug)]
pub struct VariableGetArgs {
    /// Variable name (e.g. `$dns_primary`) or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
}

#[derive(Args, Clone, Debug)]
pub struct VariableCreateArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Variable name (starts with `$`, e.g. `$dns_primary`)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Variable type (e.g. ip-netmask, ip-range, fqdn, group-id, interface, percent, count, zone, ip-wildcard, device-priority, device-id, egress-max, as-number, qos-profile, link-tag)
    #[arg(long = "type", value_name = "type")]
    pub var_type: Option<String>,
    /// Variable value
    #[arg(long, value_name = "value", allow_hyphen_values = true)]
    pub value: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct VariableUpdateArgs {
    /// Variable name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rename the variable
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Variable type
    #[arg(long = "type", value_name = "type")]
    pub var_type: Option<String>,
    /// Variable value
    #[arg(long, value_name = "value", allow_hyphen_values = true)]
    pub value: Option<String>,
    /// Description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description
    #[arg(long)]
    pub clear_description: bool,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct VariableDeleteArgs {
    /// Variable name or UUID
    #[arg(value_name = "name-or-id")]
    pub reference: String,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct VariableBackupArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[command(flatten)]
    pub backup: StrataBackupArgs,
}

#[derive(Args, Clone, Debug)]
pub struct VariableLoadArgs {
    #[command(flatten)]
    pub container: ContainerArgs,
    #[command(flatten)]
    pub load: StrataLoadArgs,
}
