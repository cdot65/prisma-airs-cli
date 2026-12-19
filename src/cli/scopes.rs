//! Top-level `airs scopes` and `access-policies` CLI definitions.

use super::gateway::{GwScopeBindArgs, GwScopeCreateArgs, GwScopeDeleteArgs, GwScopeNameArgs};
use clap::{Args, Subcommand};

const SCOPES_CREATE_EXAMPLES: &str = "Examples:
  $ airs scopes create --name ws_production_bx7qw0 --description 'All production applications'";

const SCOPES_BIND_EXAMPLES: &str = "Examples:
  $ airs scopes bind ws_production_bx7qw0 --workspace 35fb1b16-e94a-48ce-861e-55eb136b6069
  $ airs scopes bind ws_production_bx7qw0 --workspace Production";

const SCOPES_UNBIND_EXAMPLES: &str = "Examples:
  $ airs scopes unbind ws_production_bx7qw0 --workspace 35fb1b16-e94a-48ce-861e-55eb136b6069
  $ airs scopes unbind ws_production_bx7qw0 --workspace Production";

const SCOPES_DELETE_EXAMPLES: &str = "Examples:
  $ airs scopes delete ws_truffles_ggolfu --force";

const SCOPES_LIST_EXAMPLES: &str = "Examples:
  $ airs scopes list
  $ airs scopes list --output json";

const SCOPES_GET_EXAMPLES: &str = "Examples:
  $ airs scopes get ws_production_bx7qw0";

const SCOPES_ASSIGN_EXAMPLES: &str = "Examples:
  $ airs scopes assign ws_production_bx7qw0 --principal alice@example.com --role superuser
  $ airs scopes assign ws_production_bx7qw0 --principal alice@example.com --role view_only_admin --output json
  $ airs scopes assign ws_production_bx7qw0 --principal automation@123456789.iam.panserviceaccount.com --role superuser";

const SCOPES_ACCESS_POLICIES_LIST_EXAMPLES: &str = "Examples:
  $ airs scopes access-policies list
  $ airs scopes access-policies list --scope ws_production_bx7qw0 --output json
  $ airs scopes access-policies list --principal alice@example.com --role view_only_admin --output json";

const SCOPES_ACCESS_POLICIES_GET_EXAMPLES: &str = "Examples:
  $ airs scopes access-policies get 550e8400-e29b-41d4-a716-446655440000 --output json";

const SCOPES_ACCESS_POLICIES_CREATE_EXAMPLES: &str = "Examples:
  $ airs scopes access-policies create --principal alice@example.com --role superuser --scope ws_production_bx7qw0
  $ airs scopes access-policies create --principal alice@example.com --role view_only_admin --tenant-root
  $ airs scopes access-policies create --principal alice@example.com --role superuser --resource prn:123456789::::ws_production_bx7qw0";

const SCOPES_ACCESS_POLICIES_DELETE_EXAMPLES: &str = "Examples:
  $ airs scopes access-policies delete 550e8400-e29b-41d4-a716-446655440000 --force";

#[derive(Args)]
pub struct ScopesGroup {
    #[command(subcommand)]
    pub command: Option<ScopesCommand>,
}

#[derive(Subcommand)]
pub enum ScopesCommand {
    /// Manage SCM IAM access policies (role assignments on scopes or tenant root, /iam/v1/access_policies)
    #[command(visible_alias = "policies")]
    AccessPolicies(AccessPoliciesGroup),
    /// Assign a user or service account a role on an IAM scope (POST /iam/v1/access_policies)
    #[command(after_help = SCOPES_ASSIGN_EXAMPLES)]
    Assign(ScopeAssignArgs),
    /// Bind a workspace (airs_workspace:<uuid>) to an existing IAM scope (step 3 of provisioning, on its own)
    #[command(after_help = SCOPES_BIND_EXAMPLES)]
    Bind(GwScopeBindArgs),
    /// Unbind a workspace (airs_workspace:<uuid>) from an existing IAM scope
    #[command(after_help = SCOPES_UNBIND_EXAMPLES)]
    Unbind(GwScopeBindArgs),
    /// Create an unbound IAM scope (step 1 of provisioning, on its own)
    #[command(after_help = SCOPES_CREATE_EXAMPLES)]
    Create(GwScopeCreateArgs),
    /// Delete an IAM scope by name (not live-verified upstream; the API may decline)
    #[command(visible_alias = "rm", after_help = SCOPES_DELETE_EXAMPLES)]
    Delete(GwScopeDeleteArgs),
    /// Get one IAM scope by name
    #[command(after_help = SCOPES_GET_EXAMPLES)]
    Get(GwScopeNameArgs),
    /// List every IAM scope in the tenant (unbound scopes have no resources)
    #[command(visible_alias = "ls", after_help = SCOPES_LIST_EXAMPLES)]
    List,
}

/// `airs scopes assign <name> --principal <principal> --role <role>`.
#[derive(Args)]
pub struct ScopeAssignArgs {
    /// IAM scope name, e.g. ws_production_bx7qw0
    #[arg(value_name = "name")]
    pub name: String,
    /// User email or service account principal
    #[arg(long, value_name = "principal", allow_hyphen_values = true)]
    pub principal: String,
    /// IAM role slug or custom role ID (e.g. superuser, view_only_admin)
    #[arg(long, value_name = "role", allow_hyphen_values = true)]
    pub role: String,
}

/// `airs scopes access-policies` (alias `policies`).
#[derive(Args)]
pub struct AccessPoliciesGroup {
    #[command(subcommand)]
    pub command: Option<AccessPoliciesCommand>,
}

#[derive(Subcommand)]
pub enum AccessPoliciesCommand {
    /// Create an IAM access policy targeting a scope, tenant root, or explicit resource PRN
    #[command(after_help = SCOPES_ACCESS_POLICIES_CREATE_EXAMPLES)]
    Create(AccessPolicyCreateArgs),
    /// Delete an IAM access policy by ID
    #[command(visible_alias = "rm", after_help = SCOPES_ACCESS_POLICIES_DELETE_EXAMPLES)]
    Delete(AccessPolicyDeleteArgs),
    /// Get one IAM access policy by ID
    #[command(after_help = SCOPES_ACCESS_POLICIES_GET_EXAMPLES)]
    Get(AccessPolicyIdArgs),
    /// List IAM access policies in the tenant
    #[command(visible_alias = "ls", after_help = SCOPES_ACCESS_POLICIES_LIST_EXAMPLES)]
    List(AccessPolicyListArgs),
}

/// `airs scopes access-policies list|ls`.
#[derive(Args)]
pub struct AccessPolicyListArgs {
    /// Filter by IAM role slug or custom role ID (server-side query filter)
    #[arg(long, value_name = "role", allow_hyphen_values = true)]
    pub role: Option<String>,
    /// Filter by user email or service account principal (server-side query filter)
    #[arg(long, value_name = "principal", allow_hyphen_values = true)]
    pub principal: Option<String>,
    /// Filter listed policies to those targeting this IAM scope name (prn:<tsg>::::<scope>)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub scope: Option<String>,
}

/// `airs scopes access-policies get <id>`.
#[derive(Args)]
pub struct AccessPolicyIdArgs {
    /// IAM access policy ID
    #[arg(value_name = "id")]
    pub id: String,
}

/// `airs scopes access-policies create`.
#[derive(Args)]
pub struct AccessPolicyCreateArgs {
    /// User email or service account principal
    #[arg(long, value_name = "principal", allow_hyphen_values = true)]
    pub principal: String,
    /// IAM role slug or custom role ID (e.g. superuser, view_only_admin)
    #[arg(long, value_name = "role", allow_hyphen_values = true)]
    pub role: String,
    /// Target an IAM scope by name (formats prn:<tsg>::::<name>)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub scope: Option<String>,
    /// Target the tenant root (formats prn:<tsg>::::)
    #[arg(long)]
    pub tenant_root: bool,
    /// Target an explicit IAM resource PRN (e.g. prn:<tsg>::::<scope> or prn:<tsg>::::)
    #[arg(long, value_name = "prn", allow_hyphen_values = true)]
    pub resource: Option<String>,
}

/// `airs scopes access-policies delete|rm <id>`.
#[derive(Args)]
pub struct AccessPolicyDeleteArgs {
    /// IAM access policy ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip confirmation prompt
    #[arg(long)]
    pub force: bool,
}
