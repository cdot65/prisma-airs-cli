//! Top-level `airs iam` CLI definitions (`/iam/v1/*` and `/auth/v1/oauth2/userinfo`).

use super::scopes::{AccessPoliciesGroup, ScopesGroup};
use clap::{Args, Subcommand};
use std::path::PathBuf;

const IAM_EXAMPLES: &str = "Examples:
  $ airs iam service-accounts list --output json
  $ airs iam users verify alice@example.com
  $ airs iam roles list --output table
  $ airs iam custom-roles list --output json
  $ airs iam permissions list --service iam --output table
  $ airs iam userinfo --output json
  $ airs iam scopes list
  $ airs iam access-policies list --output json";

const SA_LIST_EXAMPLES: &str = "Examples:
  $ airs iam service-accounts list
  $ airs iam service-accounts list --output json";

const SA_GET_EXAMPLES: &str = "Examples:
  $ airs iam service-accounts get 12345678-1234-1234-1234-1234567890ab --output json";

const SA_CREATE_EXAMPLES: &str = "Examples:
  $ airs iam service-accounts create --name ci-deployer --contact-email ops@example.com --secret-file ./ci-deployer.secret --output json";

const SA_UPDATE_EXAMPLES: &str = "Examples:
  $ airs iam service-accounts update 12345678-1234-1234-1234-1234567890ab --description 'Updated CI automation account'";

const SA_RESET_EXAMPLES: &str = "Examples:
  $ airs iam service-accounts reset 12345678-1234-1234-1234-1234567890ab --secret-file ./ci-deployer-rotated.secret --force";

const SA_DELETE_EXAMPLES: &str = "Examples:
  $ airs iam service-accounts delete 12345678-1234-1234-1234-1234567890ab --force";

const USER_VERIFY_EXAMPLES: &str = "Examples:
  $ airs iam users verify alice@example.com --output json";

const USER_CREATE_EXAMPLES: &str = "Examples:
  $ airs iam users create --email alice@example.com --firstname Alice --lastname Example --output json";

const ROLES_LIST_EXAMPLES: &str = "Examples:
  $ airs iam roles list
  $ airs iam roles list --output json";

const ROLES_GET_EXAMPLES: &str = "Examples:
  $ airs iam roles get superuser --output json";

const CUSTOM_ROLES_LIST_EXAMPLES: &str = "Examples:
  $ airs iam custom-roles list
  $ airs iam custom-roles list --output json";

const CUSTOM_ROLES_GET_EXAMPLES: &str = "Examples:
  $ airs iam custom-roles get audit_reader --output json";

const CUSTOM_ROLES_CREATE_EXAMPLES: &str = "Examples:
  $ airs iam custom-roles create --name audit_reader --description 'Read-only IAM audit role' --permission iam.role.list --permission iam.scope.list
  $ airs iam custom-roles create --file custom-role.json --output json";

const CUSTOM_ROLES_UPDATE_EXAMPLES: &str = "Examples:
  $ airs iam custom-roles update audit_reader --description 'Updated description' --permission iam.role.list
  $ airs iam custom-roles update audit_reader --file custom-role-update.json";

const CUSTOM_ROLES_DELETE_EXAMPLES: &str = "Examples:
  $ airs iam custom-roles delete audit_reader --force";

const PERMS_LIST_EXAMPLES: &str = "Examples:
  $ airs iam permissions list --service iam --output table
  $ airs iam permissions list --service iam --resource role --action list --output json";

const PERMS_GET_EXAMPLES: &str = "Examples:
  $ airs iam permissions get iam.role.list --output json";

const PERM_SETS_LIST_EXAMPLES: &str = "Examples:
  $ airs iam permission-sets list --output table";

const PERM_SETS_GET_EXAMPLES: &str = "Examples:
  $ airs iam permission-sets get iam_admin --output json";

const USERINFO_EXAMPLES: &str = "Examples:
  $ airs iam userinfo
  $ airs iam userinfo --output json";

#[derive(Args)]
#[command(after_help = IAM_EXAMPLES)]
pub struct IamGroup {
    #[command(subcommand)]
    pub command: Option<IamCommand>,
}

#[derive(Subcommand)]
pub enum IamCommand {
    /// Manage IAM access policies (role assignments on scopes or tenant root, /iam/v1/access_policies)
    #[command(visible_alias = "policies")]
    AccessPolicies(AccessPoliciesGroup),
    /// Manage IAM custom roles (/iam/v1/custom_roles)
    #[command(visible_alias = "custom-role")]
    CustomRoles(IamCustomRolesGroup),
    /// Inspect IAM permission sets catalog (/iam/v1/permission_sets)
    #[command(visible_alias = "permission-set")]
    PermissionSets(IamPermissionSetsGroup),
    /// Inspect IAM permissions catalog (/iam/v1/permissions)
    #[command(visible_alias = "permission")]
    Permissions(IamPermissionsGroup),
    /// Inspect built-in IAM roles (/iam/v1/roles)
    #[command(visible_alias = "role")]
    Roles(IamRolesGroup),
    /// Manage IAM scopes (/iam/v1/scopes)
    #[command(visible_alias = "scope")]
    Scopes(ScopesGroup),
    /// Manage IAM service accounts (/iam/v1/service_accounts)
    #[command(visible_alias = "sa")]
    ServiceAccounts(IamServiceAccountsGroup),
    /// Fetch authenticated principal claims (GET /auth/v1/oauth2/userinfo)
    #[command(after_help = USERINFO_EXAMPLES)]
    Userinfo,
    /// Verify or register Palo Alto Networks SSO user accounts (/iam/v1/sso_users)
    #[command(visible_alias = "user")]
    Users(IamUsersGroup),
}

// ---------------------------------------------------------------------------
// Service Accounts
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct IamServiceAccountsGroup {
    #[command(subcommand)]
    pub command: Option<IamServiceAccountsCommand>,
}

#[derive(Subcommand)]
pub enum IamServiceAccountsCommand {
    /// Create a service account and write its one-time client secret to a new 0600 file
    #[command(after_help = SA_CREATE_EXAMPLES)]
    Create(IamServiceAccountCreateArgs),
    /// Delete a service account by ID
    #[command(visible_alias = "rm", after_help = SA_DELETE_EXAMPLES)]
    Delete(IamIdForceArgs),
    /// Fetch a service account by ID
    #[command(after_help = SA_GET_EXAMPLES)]
    Get(IamIdArgs),
    /// List service accounts in the tenant
    #[command(visible_alias = "ls", after_help = SA_LIST_EXAMPLES)]
    List,
    /// Rotate a service account's client secret and write the new secret to a new 0600 file
    #[command(after_help = SA_RESET_EXAMPLES)]
    Reset(IamServiceAccountResetArgs),
    /// Update a service account's contact email or description
    #[command(after_help = SA_UPDATE_EXAMPLES)]
    Update(IamServiceAccountUpdateArgs),
}

#[derive(Args)]
pub struct IamIdArgs {
    /// Resource identifier
    #[arg(value_name = "id")]
    pub id: String,
}

#[derive(Args)]
pub struct IamIdForceArgs {
    /// Resource identifier
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct IamNameArgs {
    /// Resource name
    #[arg(value_name = "name")]
    pub name: String,
}

#[derive(Args)]
pub struct IamNameForceArgs {
    /// Resource name
    #[arg(value_name = "name")]
    pub name: String,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct IamServiceAccountCreateArgs {
    /// Service account display name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: String,
    /// Contact email address for the service account
    #[arg(
        long = "contact-email",
        value_name = "email",
        allow_hyphen_values = true
    )]
    pub contact_email: Option<String>,
    /// Description of the service account
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Path to a new 0600 file where the one-time client secret will be written (never printed)
    #[arg(long = "secret-file", value_name = "path")]
    pub secret_file: PathBuf,
}

#[derive(Args)]
pub struct IamServiceAccountUpdateArgs {
    /// Service account ID
    #[arg(value_name = "id")]
    pub id: String,
    /// New contact email address
    #[arg(
        long = "contact-email",
        value_name = "email",
        allow_hyphen_values = true
    )]
    pub contact_email: Option<String>,
    /// Clear contact email to null
    #[arg(long = "clear-contact-email")]
    pub clear_contact_email: bool,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Clear description to null
    #[arg(long = "clear-description")]
    pub clear_description: bool,
}

#[derive(Args)]
pub struct IamServiceAccountResetArgs {
    /// Service account ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Path to a new 0600 file where the rotated client secret will be written (never printed)
    #[arg(long = "secret-file", value_name = "path")]
    pub secret_file: PathBuf,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

// ---------------------------------------------------------------------------
// SSO Users
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct IamUsersGroup {
    #[command(subcommand)]
    pub command: Option<IamUsersCommand>,
}

#[derive(Subcommand)]
pub enum IamUsersCommand {
    /// Register a new Palo Alto Networks SSO user account (POST /iam/v1/sso_users)
    #[command(after_help = USER_CREATE_EXAMPLES)]
    Create(IamUserCreateArgs),
    /// Verify whether an email address has an existing SSO account (GET /iam/v1/sso_users?email=...)
    #[command(after_help = USER_VERIFY_EXAMPLES)]
    Verify(IamUserVerifyArgs),
}

#[derive(Args)]
pub struct IamUserVerifyArgs {
    /// Email address to verify
    #[arg(value_name = "email")]
    pub email: String,
}

#[derive(Args)]
pub struct IamUserCreateArgs {
    /// User email address
    #[arg(long, value_name = "email", allow_hyphen_values = true)]
    pub email: String,
    /// User first name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub firstname: String,
    /// User last name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub lastname: String,
}

// ---------------------------------------------------------------------------
// Built-in Roles
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct IamRolesGroup {
    #[command(subcommand)]
    pub command: Option<IamRolesCommand>,
}

#[derive(Subcommand)]
pub enum IamRolesCommand {
    /// Fetch a built-in IAM role by slug name
    #[command(after_help = ROLES_GET_EXAMPLES)]
    Get(IamNameArgs),
    /// List all built-in IAM roles
    #[command(visible_alias = "ls", after_help = ROLES_LIST_EXAMPLES)]
    List,
}

// ---------------------------------------------------------------------------
// Custom Roles
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct IamCustomRolesGroup {
    #[command(subcommand)]
    pub command: Option<IamCustomRolesCommand>,
}

#[derive(Subcommand)]
pub enum IamCustomRolesCommand {
    /// Create a custom IAM role (POST /iam/v1/custom_roles; SCM enforces max 20 chars for name)
    #[command(after_help = CUSTOM_ROLES_CREATE_EXAMPLES)]
    Create(IamCustomRoleCreateArgs),
    /// Delete a custom IAM role by name
    #[command(visible_alias = "rm", after_help = CUSTOM_ROLES_DELETE_EXAMPLES)]
    Delete(IamNameForceArgs),
    /// Fetch a custom IAM role by name
    #[command(after_help = CUSTOM_ROLES_GET_EXAMPLES)]
    Get(IamNameArgs),
    /// List custom IAM roles in the tenant
    #[command(visible_alias = "ls", after_help = CUSTOM_ROLES_LIST_EXAMPLES)]
    List,
    /// Update a custom IAM role by name (read-modify-write unless --file is supplied)
    #[command(after_help = CUSTOM_ROLES_UPDATE_EXAMPLES)]
    Update(IamCustomRoleUpdateArgs),
}

#[derive(Args)]
pub struct IamCustomRoleCreateArgs {
    /// Custom role name (SCM enforces <= 20 characters; required unless --file is used)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Custom role description (required unless --file is used)
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Display label
    #[arg(long, value_name = "label", allow_hyphen_values = true)]
    pub label: Option<String>,
    /// Permission name to include (repeatable, e.g. --permission iam.role.list)
    #[arg(long = "permission", value_name = "perm", allow_hyphen_values = true)]
    pub permissions: Vec<String>,
    /// Permission set grant as <id>=<access1,access2> (repeatable, e.g. --permission-set iam_admin=read,write)
    #[arg(
        long = "permission-set",
        value_name = "id=access",
        allow_hyphen_values = true
    )]
    pub permission_sets: Vec<String>,
    /// JSON or YAML request body file (mutually exclusive with inline role fields)
    #[arg(long, value_name = "path")]
    pub file: Option<PathBuf>,
}

#[derive(Args)]
pub struct IamCustomRoleUpdateArgs {
    /// Custom role name (do not include :<tsg_id> suffix)
    #[arg(value_name = "name")]
    pub name: String,
    /// New description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// New display label
    #[arg(long, value_name = "label", allow_hyphen_values = true)]
    pub label: Option<String>,
    /// Clear display label to null
    #[arg(long = "clear-label")]
    pub clear_label: bool,
    /// Replace permissions list with these entries (repeatable)
    #[arg(long = "permission", value_name = "perm", allow_hyphen_values = true)]
    pub permissions: Vec<String>,
    /// Clear permissions list to empty
    #[arg(long = "clear-permissions")]
    pub clear_permissions: bool,
    /// Replace permission sets with <id>=<access1,access2> entries (repeatable)
    #[arg(
        long = "permission-set",
        value_name = "id=access",
        allow_hyphen_values = true
    )]
    pub permission_sets: Vec<String>,
    /// Clear permission sets list to empty
    #[arg(long = "clear-permission-sets")]
    pub clear_permission_sets: bool,
    /// Full JSON or YAML PUT body file (mutually exclusive with inline update flags)
    #[arg(long, value_name = "path")]
    pub file: Option<PathBuf>,
}

// ---------------------------------------------------------------------------
// Permissions & Permission Sets
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct IamPermissionsGroup {
    #[command(subcommand)]
    pub command: Option<IamPermissionsCommand>,
}

#[derive(Subcommand)]
pub enum IamPermissionsCommand {
    /// Fetch one permission definition by name (e.g. iam.role.list)
    #[command(after_help = PERMS_GET_EXAMPLES)]
    Get(IamNameArgs),
    /// List IAM permissions with optional service, resource, and action filters
    #[command(visible_alias = "ls", after_help = PERMS_LIST_EXAMPLES)]
    List(IamPermissionListArgs),
}

#[derive(Args)]
pub struct IamPermissionListArgs {
    /// Filter by service name (e.g. iam)
    #[arg(long, value_name = "service", allow_hyphen_values = true)]
    pub service: Option<String>,
    /// Filter by resource name (e.g. role)
    #[arg(long, value_name = "resource", allow_hyphen_values = true)]
    pub resource: Option<String>,
    /// Filter by action name (e.g. list)
    #[arg(long, value_name = "action", allow_hyphen_values = true)]
    pub action: Option<String>,
}

#[derive(Args)]
pub struct IamPermissionSetsGroup {
    #[command(subcommand)]
    pub command: Option<IamPermissionSetsCommand>,
}

#[derive(Subcommand)]
pub enum IamPermissionSetsCommand {
    /// Fetch one UI permission set by name
    #[command(after_help = PERM_SETS_GET_EXAMPLES)]
    Get(IamNameArgs),
    /// List UI permission sets
    #[command(visible_alias = "ls", after_help = PERM_SETS_LIST_EXAMPLES)]
    List,
}
