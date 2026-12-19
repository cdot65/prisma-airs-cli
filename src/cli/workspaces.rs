//! Top-level `airs workspaces` CLI definitions.

use super::gateway::{
    GW_WORKSPACES_ARCHIVE_EXAMPLES, GW_WORKSPACES_CREATE_EXAMPLES, GW_WORKSPACES_GET_EXAMPLES,
    GW_WORKSPACES_LIST_EXAMPLES, GW_WORKSPACES_UPDATE_EXAMPLES, GwRefForceArgs,
    GwWorkspaceFieldArgs,
};
use clap::{Args, Subcommand};

#[derive(Args)]
pub struct WorkspacesGroup {
    #[command(subcommand)]
    pub command: Option<WorkspacesCommand>,
}

#[derive(Subcommand)]
pub enum WorkspacesCommand {
    /// Archive a workspace on the Gateway admin plane (soft delete — there is no hard delete)
    #[command(after_help = GW_WORKSPACES_ARCHIVE_EXAMPLES)]
    Archive(GwRefForceArgs),
    /// Create a workspace: IAM scope → workspace → bind scope (Workspace Service primary; --plane admin for Gateway settings)
    #[command(after_help = GW_WORKSPACES_CREATE_EXAMPLES)]
    Create(Box<WorkspaceCreateArgs>),
    /// Deprecated compatibility command for archive
    #[command(hide = true)]
    Delete(GwRefForceArgs),
    /// Get one workspace by UUID or name (Workspace Service primary; --plane data|admin for Gateway settings)
    #[command(after_help = GW_WORKSPACES_GET_EXAMPLES)]
    Get(WorkspaceGetArgs),
    /// List workspaces (Workspace Service primary; --plane data|admin or --all for Gateway planes)
    #[command(visible_alias = "ls", after_help = GW_WORKSPACES_LIST_EXAMPLES)]
    List(WorkspaceListArgs),
    /// Update a workspace (Workspace Service primary; --plane admin for Gateway settings)
    #[command(after_help = GW_WORKSPACES_UPDATE_EXAMPLES)]
    Update(Box<WorkspaceUpdateArgs>),
}

#[derive(Args, Clone)]
pub struct WorkspaceListArgs {
    /// Merge active + archived Gateway admin-plane reads (whole tenant, both states)
    #[arg(long)]
    pub all: bool,
    /// Filter by exact workspace name (Workspace Service)
    #[arg(long = "exact-name", value_name = "name", allow_hyphen_values = true)]
    pub exact_name: Option<String>,
    /// Maximum workspaces per page, 1–100 (Workspace Service)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Filter by substring of workspace name (Workspace Service)
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Pagination offset (Workspace Service)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Control plane: service (default, Workspace Service), data (Gateway scoped), or admin (Gateway whole tenant)
    #[arg(long, value_name = "plane", allow_hyphen_values = true)]
    pub plane: Option<String>,
    /// Filter by lifecycle state on Gateway planes: active or archived
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Option<String>,
}

#[derive(Args, Clone)]
pub struct WorkspaceGetArgs {
    #[arg(value_name = "ref")]
    pub reference: String,
    /// Control plane: service (default, Workspace Service), data (Gateway scoped), or admin (Gateway whole tenant)
    #[arg(long, value_name = "plane", allow_hyphen_values = true)]
    pub plane: Option<String>,
}

#[derive(Args, Clone)]
pub struct WorkspaceCreateArgs {
    /// Workspace description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Bind an IAM scope that already exists instead of creating one (requires --scope-name)
    #[arg(long = "existing-scope")]
    pub existing_scope: bool,
    /// Workspace icon (Gateway admin plane)
    #[arg(long, value_name = "icon", allow_hyphen_values = true)]
    pub icon: Option<String>,
    /// Display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: String,
    /// Control plane: service (default, Workspace Service) or admin (Gateway admin plane)
    #[arg(long, value_name = "plane", allow_hyphen_values = true)]
    pub plane: Option<String>,
    /// IAM scope to create and bind (e.g. ws_production_bx7qw0). Default: ws_<name>_<suffix>
    #[arg(long = "scope-name", value_name = "scope", allow_hyphen_values = true)]
    pub scope_name: Option<String>,
    /// Comma-separated user ids to seed the workspace with (Gateway admin plane)
    #[arg(long, value_name = "ids", allow_hyphen_values = true)]
    pub users: Option<String>,
    #[command(flatten)]
    pub fields: GwWorkspaceFieldArgs,
}

#[derive(Args, Clone)]
pub struct WorkspaceUpdateArgs {
    #[arg(value_name = "ref")]
    pub reference: String,
    /// Clear the workspace description to null (Workspace Service)
    #[arg(long = "clear-description")]
    pub clear_description: bool,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// New icon (Gateway admin plane)
    #[arg(long, value_name = "icon", allow_hyphen_values = true)]
    pub icon: Option<String>,
    /// New display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Control plane: service (default, Workspace Service) or admin (Gateway admin plane)
    #[arg(long, value_name = "plane", allow_hyphen_values = true)]
    pub plane: Option<String>,
    #[command(flatten)]
    pub fields: GwWorkspaceFieldArgs,
}
