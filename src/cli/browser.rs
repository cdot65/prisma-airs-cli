//! Top-level `airs browser` (aliases `prisma-browser`, `seb`) CLI definitions
//! targeting Palo Alto Networks Prisma Access Browser (`/seb-api/v1/*`).

use super::strata::StrataOverridesArgs;
use clap::{Args, Subcommand};
use std::path::PathBuf;

const BROWSER_EXAMPLES: &str = "Examples:
  $ airs browser users list --output table
  $ airs browser devices list --os-type macOS --output json
  $ airs browser applications list --type custom --output table
  $ airs browser assets upload-company-logo --file ./logo.png --output json
  $ airs browser config pending-changes --output json
  $ airs browser config export-terraform --output-file ./imports.tf
  $ airs browser policy security overview --output table
  $ airs browser policy access-and-data rules get <rule-id> --config-version draft --output json";

#[derive(Args)]
#[command(after_help = BROWSER_EXAMPLES)]
pub struct BrowserGroup {
    #[command(subcommand)]
    pub command: Option<BrowserCommand>,
}

#[derive(Subcommand)]
pub enum BrowserCommand {
    /// Manage Prisma Access Browser application groups (/seb-api/v1/application-groups)
    #[command(visible_alias = "app-groups")]
    ApplicationGroups(BrowserAppGroupsGroup),
    /// Manage Prisma Access Browser application tags (preview, /seb-api/v1/applications/tags)
    #[command(visible_alias = "app-tags")]
    ApplicationTags(BrowserAppTagsGroup),
    /// Manage Prisma Access Browser applications, categories, and plugins (/seb-api/v1/applications)
    #[command(visible_alias = "apps")]
    Applications(BrowserApplicationsGroup),
    /// Upload binary branding, EULA, PAC, and icon assets (/seb-api/v1/assets/*)
    #[command(visible_alias = "asset")]
    Assets(BrowserAssetsGroup),
    /// Manage draft configuration publishing, discard, pending changes, and Terraform export
    #[command(visible_alias = "configuration")]
    Config(BrowserConfigGroup),
    /// Manage Prisma Access Browser device groups (/seb-api/v1/device-groups)
    #[command(visible_alias = "device-group")]
    DeviceGroups(BrowserDeviceGroupsGroup),
    /// Inspect and manage Prisma Access Browser devices (/seb-api/v1/devices)
    #[command(visible_alias = "device")]
    Devices(BrowserDevicesGroup),
    /// List and request download URLs for session recordings and screenshots (preview)
    #[command(visible_alias = "evidence")]
    Evidences(BrowserEvidencesGroup),
    /// Manage cloud-storage and IdP application-sync integrations (/seb-api/v1/integrations)
    #[command(visible_alias = "integration")]
    Integrations(BrowserIntegrationsGroup),
    /// Manage Prisma Access Browser policy planes (access-and-data, customization, security, sign-in)
    #[command(visible_alias = "policies")]
    Policy(BrowserPolicyGroup),
    /// Manage Prisma Access Browser user groups and membership (/seb-api/v1/user-groups)
    #[command(visible_alias = "user-group")]
    UserGroups(BrowserUserGroupsGroup),
    /// Review, approve/decline, and revoke end-user access requests (/seb-api/v1/user-requests)
    #[command(visible_alias = "requests")]
    UserRequests(BrowserUserRequestsGroup),
    /// Inspect and control Prisma Access Browser users (/seb-api/v1/users)
    #[command(visible_alias = "user")]
    Users(BrowserUsersGroup),
}

// ---------------------------------------------------------------------------
// Shared browser arguments
// ---------------------------------------------------------------------------

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserListCommonArgs {
    /// Maximum items per page
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Pagination cursor from previous `pageInfo.cursor`
    #[arg(long, value_name = "cursor", allow_hyphen_values = true)]
    pub cursor: Option<String>,
    /// Include total item count (`true` or `false`)
    #[arg(
        long = "include-total-count",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub include_total_count: Option<String>,
    /// Sort field name
    #[arg(long, value_name = "field", allow_hyphen_values = true)]
    pub sort: Option<String>,
    /// Sort direction (`asc` or `desc`)
    #[arg(long, value_name = "asc|desc", allow_hyphen_values = true)]
    pub order: Option<String>,
    /// Configuration version (`draft`, `active`, or custom version ID)
    #[arg(
        long = "config-version",
        value_name = "ver",
        allow_hyphen_values = true
    )]
    pub config_version: Option<String>,
    /// Additional raw query parameter `key=value` (repeatable)
    #[arg(long = "param", value_name = "key=value", allow_hyphen_values = true)]
    pub params: Vec<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserIdArgs {
    /// Resource identifier
    #[arg(value_name = "id")]
    pub id: String,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserVersionedIdArgs {
    /// Resource identifier
    #[arg(value_name = "id")]
    pub id: String,
    /// Configuration version (`draft`, `active`, or custom version ID)
    #[arg(
        long = "config-version",
        value_name = "ver",
        allow_hyphen_values = true
    )]
    pub config_version: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserIdForceArgs {
    /// Resource identifier
    #[arg(value_name = "id")]
    pub id: String,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserIdsActionArgs {
    /// Target IDs (repeatable or comma-separated)
    #[arg(
        long = "id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub ids: Vec<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserIdsForceActionArgs {
    /// Target IDs (repeatable or comma-separated)
    #[arg(
        long = "id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub ids: Vec<String>,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserNamedWriteArgs {
    /// Resource name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Resource description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserNamedIdWriteArgs {
    /// Resource identifier
    #[arg(value_name = "id")]
    pub id: String,
    /// Resource name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Resource description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserBodyArgs {
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserIdBodyArgs {
    /// Resource identifier
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 1. Users
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserUsersGroup {
    #[command(subcommand)]
    pub command: Option<BrowserUsersCommand>,
}

#[derive(Subcommand)]
pub enum BrowserUsersCommand {
    /// Force re-authentication for one or more users
    ForceReauth(BrowserIdsActionArgs),
    /// Fetch a browser user by ID
    Get(BrowserIdArgs),
    /// List browser users
    #[command(visible_alias = "ls")]
    List(Box<BrowserUsersListArgs>),
    /// Resume one or more suspended browser users
    Resume(BrowserIdsActionArgs),
    /// Suspend one or more browser users
    Suspend(BrowserIdsActionArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserUsersListArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Include deleted users (`true` or `false`)
    #[arg(
        long = "include-deleted",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub include_deleted: Option<String>,
    /// Filter by user display name (`user.name`)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Filter by user email (`user.email`)
    #[arg(long, value_name = "email", allow_hyphen_values = true)]
    pub email: Option<String>,
    /// Filter by user status (`user.status`)
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Option<String>,
    /// Filter by user group ID (`groupId`)
    #[arg(long = "group-id", value_name = "id", allow_hyphen_values = true)]
    pub group_id: Option<String>,
}

// ---------------------------------------------------------------------------
// 2. User Groups
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserUserGroupsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserUserGroupsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserUserGroupsCommand {
    /// Create a user group
    Create(BrowserUserGroupCreateArgs),
    /// Delete a user group by ID
    #[command(visible_alias = "rm")]
    Delete(BrowserIdForceArgs),
    /// Fetch a user group by ID
    Get(BrowserIdArgs),
    /// List user groups
    #[command(visible_alias = "ls")]
    List(BrowserListCommonArgs),
    /// List members of a user group (preview)
    Members(BrowserUserGroupMembersArgs),
    /// Update a user group name or membership
    Update(BrowserUserGroupUpdateArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BrowserUserGroupCreateArgs {
    /// Group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Initial member user IDs (repeatable or comma-separated)
    #[arg(long = "user-id", value_name = "id", allow_hyphen_values = true)]
    pub user_ids: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserUserGroupUpdateArgs {
    /// User group ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Updated group name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Member user IDs to add (repeatable or comma-separated)
    #[arg(long = "add-user", value_name = "id", allow_hyphen_values = true)]
    pub add_users: Vec<String>,
    /// Member user IDs to remove (repeatable or comma-separated)
    #[arg(long = "remove-user", value_name = "id", allow_hyphen_values = true)]
    pub remove_users: Vec<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserUserGroupMembersArgs {
    /// User group ID
    #[arg(value_name = "id")]
    pub id: String,
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
}

// ---------------------------------------------------------------------------
// 3. Devices
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserDevicesGroup {
    #[command(subcommand)]
    pub command: Option<BrowserDevicesCommand>,
}

#[derive(Subcommand)]
pub enum BrowserDevicesCommand {
    /// Archive one or more devices
    Archive(BrowserIdsForceActionArgs),
    /// Delete one or more devices (suspended devices must be resumed first)
    #[command(visible_alias = "rm")]
    Delete(BrowserIdsForceActionArgs),
    /// Force re-authentication on one or more devices (max 100 per call)
    ForceReauth(BrowserIdsActionArgs),
    /// Fetch a browser device by ID
    Get(BrowserIdArgs),
    /// List browser devices
    #[command(visible_alias = "ls")]
    List(Box<BrowserDevicesListArgs>),
    /// Restore one or more archived devices
    Restore(BrowserIdsActionArgs),
    /// Resume one or more suspended devices
    Resume(BrowserIdsActionArgs),
    /// Suspend one or more devices
    Suspend(BrowserIdsActionArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserDevicesListArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Filter by hostname (`device.hostname`)
    #[arg(long, value_name = "hostname", allow_hyphen_values = true)]
    pub hostname: Option<String>,
    /// Filter by OS type (`device.os_type`)
    #[arg(long = "os-type", value_name = "os", allow_hyphen_values = true)]
    pub os_type: Option<String>,
    /// Filter by user name (`user.name`)
    #[arg(long = "user-name", value_name = "name", allow_hyphen_values = true)]
    pub user_name: Option<String>,
}

// ---------------------------------------------------------------------------
// 4. Device Groups
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserDeviceGroupsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserDeviceGroupsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserDeviceGroupsCommand {
    /// Create a device group
    Create(BrowserNamedWriteArgs),
    /// Delete a device group by ID
    #[command(visible_alias = "rm")]
    Delete(BrowserIdForceArgs),
    /// Fetch a device group by ID
    Get(BrowserVersionedIdArgs),
    /// List device groups
    #[command(visible_alias = "ls")]
    List(BrowserDeviceGroupsListArgs),
    /// Patch a device group by ID
    Patch(BrowserNamedIdWriteArgs),
    /// Replace a device group by ID (PUT)
    Update(BrowserNamedIdWriteArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserDeviceGroupsListArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Filter by device group name (`deviceGroup.name`)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Filter by platform (`deviceGroup.platform`)
    #[arg(long, value_name = "platform", allow_hyphen_values = true)]
    pub platform: Option<String>,
}

// ---------------------------------------------------------------------------
// 5. Applications (16 ops)
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserApplicationsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserApplicationsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserApplicationsCommand {
    /// Bulk-create applications of a given type (`POST /applications/bulk-create/{type}`)
    BulkCreate(BrowserAppBulkCreateArgs),
    /// Bulk-delete applications by ID (`POST /applications/bulk-delete`)
    BulkDelete(BrowserIdsForceActionArgs),
    /// List built-in application categories
    Categories,
    /// Create an application of a given type (`POST /applications/type/{type}`)
    Create(BrowserAppCreateArgs),
    /// Delete an application by ID (optionally scoped by `--type`)
    #[command(visible_alias = "rm")]
    Delete(BrowserAppDeleteArgs),
    /// Fetch an application by ID (optionally scoped by `--type`)
    Get(BrowserAppGetArgs),
    /// List applications (use `--by-type <type>` for `/applications/type/{type}`)
    #[command(visible_alias = "ls")]
    List(BrowserAppsListArgs),
    /// Patch an application of a given type (`PATCH /applications/type/{type}/{id}`)
    Patch(BrowserAppPatchArgs),
    /// Manage application plugins
    Plugins(BrowserAppPluginsGroup),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserAppsListArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Query filter by application type (`?type=...`)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub app_type: Option<String>,
    /// Route to `/applications/type/{type}` instead of `/applications` (mutually exclusive with `--type`)
    #[arg(long = "by-type", value_name = "type", allow_hyphen_values = true)]
    pub by_type: Option<String>,
    /// Filter by application name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Filter by URL
    #[arg(long, value_name = "url", allow_hyphen_values = true)]
    pub url: Option<String>,
    /// Filter by tag ID (`tagId`)
    #[arg(long = "tag-id", value_name = "id", allow_hyphen_values = true)]
    pub tag_id: Option<String>,
    /// Filter by tag name (`tagName`)
    #[arg(long = "tag-name", value_name = "name", allow_hyphen_values = true)]
    pub tag_name: Option<String>,
    /// Include catalog attributes (`true` or `false`)
    #[arg(
        long = "include-catalog-attributes",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub include_catalog_attributes: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserAppGetArgs {
    /// Application ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Application type for `/applications/type/{type}/{id}` (omit for `/applications/{id}`)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub app_type: Option<String>,
    /// Configuration version (`draft`, `active`, or custom version ID)
    #[arg(
        long = "config-version",
        value_name = "ver",
        allow_hyphen_values = true
    )]
    pub config_version: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserAppCreateArgs {
    /// Application type (`custom`, `private`, `non-web`, `localdesktopcustom`, `saas`, `remote`, etc.)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub app_type: String,
    /// Application name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Application description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserAppPatchArgs {
    /// Application ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Application type (`custom`, `private`, `non-web`, `localdesktopcustom`, `saas`, `remote`, `catalog`, etc.)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub app_type: String,
    /// Application name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Application description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserAppDeleteArgs {
    /// Application ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Application type for `/applications/type/{type}/{id}` (omit for `/applications/{id}`)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub app_type: Option<String>,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserAppBulkCreateArgs {
    /// Application type (`custom`, `private`, `non-web`, `localdesktopcustom`, `saas`, `remote`)
    #[arg(long = "type", value_name = "type", allow_hyphen_values = true)]
    pub app_type: String,
    /// JSON or YAML file containing an array of application payloads (`-` for stdin)
    #[arg(long, value_name = "path")]
    pub file: String,
}

#[derive(Args)]
pub struct BrowserAppPluginsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserAppPluginsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserAppPluginsCommand {
    /// Attach plugin configuration to an application
    Create(BrowserIdBodyArgs),
    /// Remove plugin configuration from an application
    #[command(visible_alias = "rm")]
    Delete(BrowserIdForceArgs),
    /// Get plugin configuration for an application
    Get(BrowserIdArgs),
    /// List available browser application plugins
    #[command(visible_alias = "ls")]
    List,
    /// Replace plugin configuration for an application
    Update(BrowserIdBodyArgs),
}

// ---------------------------------------------------------------------------
// 6. Application Groups
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserAppGroupsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserAppGroupsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserAppGroupsCommand {
    /// Create an application group
    Create(BrowserNamedWriteArgs),
    /// Delete an application group by ID
    #[command(visible_alias = "rm")]
    Delete(BrowserIdForceArgs),
    /// Fetch an application group by ID
    Get(BrowserVersionedIdArgs),
    /// List application groups
    #[command(visible_alias = "ls")]
    List(BrowserNameFilterListArgs),
    /// Patch an application group by ID
    Patch(BrowserNamedIdWriteArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserNameFilterListArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Filter by name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
}

// ---------------------------------------------------------------------------
// 7. Application Tags (preview)
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserAppTagsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserAppTagsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserAppTagsCommand {
    /// Bulk-update application tag assignments (`POST /applications/tags/bulk-update`)
    BulkUpdate(BrowserBodyArgs),
    /// Create an application tag
    Create(BrowserNamedWriteArgs),
    /// Delete an application tag by ID
    #[command(visible_alias = "rm")]
    Delete(BrowserIdForceArgs),
    /// Fetch an application tag by ID
    Get(BrowserVersionedIdArgs),
    /// List application tags
    #[command(visible_alias = "ls")]
    List(BrowserNameFilterListArgs),
    /// Replace an application tag by ID (PUT)
    Update(BrowserNamedIdWriteArgs),
}

// ---------------------------------------------------------------------------
// 8. Assets (multipart upload)
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserAssetsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserAssetsCommand>,
}

#[derive(Subcommand)]
#[allow(clippy::enum_variant_names)]
pub enum BrowserAssetsCommand {
    /// Upload a background image (max 3 MiB; .png, .svg, .jpg, .jpeg)
    UploadBackgroundImage(BrowserAssetUploadArgs),
    /// Upload a browser icon (max 3 MiB; .png)
    UploadBrowserIcon(BrowserAssetUploadArgs),
    /// Upload a company logo (max 1 MiB; .png)
    UploadCompanyLogo(BrowserAssetUploadArgs),
    /// Upload an HTML EULA document (preview; max 2 MiB; .html, .htm)
    UploadEula(BrowserAssetUploadArgs),
    /// Upload a PAC file (max 2 MiB; .pac, .dat, .js)
    UploadPacFile(BrowserAssetUploadArgs),
    /// Upload a web app icon (max 200 KiB; .png, .jpg, .jpeg, .gif)
    UploadWebAppIcon(BrowserAssetUploadArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BrowserAssetUploadArgs {
    /// Local file path to upload via multipart form field `file`
    #[arg(long, value_name = "path")]
    pub file: PathBuf,
    /// Optional explicit MIME Content-Type (e.g. `image/png`, `text/html`)
    #[arg(long = "content-type", value_name = "mime", allow_hyphen_values = true)]
    pub content_type: Option<String>,
}

// ---------------------------------------------------------------------------
// 9. User Requests
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserUserRequestsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserUserRequestsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserUserRequestsCommand {
    /// Approve or decline a user request (`POST /user-requests/{id}/action`)
    Action(BrowserUserRequestActionArgs),
    /// Fetch a user request by ID
    Get(BrowserIdArgs),
    /// List user requests
    #[command(visible_alias = "ls")]
    List(BrowserUserRequestsListArgs),
    /// Revoke an approved user request (`POST /user-requests/{id}/revoke`)
    Revoke(BrowserUserRequestRevokeArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserUserRequestsListArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Filter by request status (`request.status`)
    #[arg(long, value_name = "status", allow_hyphen_values = true)]
    pub status: Option<String>,
    /// Filter by request type (`request.type`)
    #[arg(long = "request-type", value_name = "type", allow_hyphen_values = true)]
    pub request_type: Option<String>,
    /// Filter by user ID (`request.user_id`)
    #[arg(long = "user-id", value_name = "id", allow_hyphen_values = true)]
    pub user_id: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserUserRequestActionArgs {
    /// User request ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Decision action (`approve` or `decline`)
    #[arg(long, value_name = "approve|decline", allow_hyphen_values = true)]
    pub action: String,
    /// Optional admin comment (`adminComment`)
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub comment: Option<String>,
    /// Optional admin bypass timeframe (e.g. `Once`, `1h`, `24h`, `7d`, `30d`)
    #[arg(
        long = "bypass-timeframe",
        value_name = "tf",
        allow_hyphen_values = true
    )]
    pub bypass_timeframe: Option<String>,
    /// Optional reason
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub reason: Option<String>,
    /// Optional bypass application scope (`entireRule` or `specificSite`)
    #[arg(
        long = "bypass-app-scope",
        value_name = "scope",
        allow_hyphen_values = true
    )]
    pub bypass_app_scope: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserUserRequestRevokeArgs {
    /// User request ID
    #[arg(value_name = "id")]
    pub id: String,
    /// Optional revoker comment (`revokerComment`)
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub comment: Option<String>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

// ---------------------------------------------------------------------------
// 10. Evidences (preview)
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserEvidencesGroup {
    #[command(subcommand)]
    pub command: Option<BrowserEvidencesCommand>,
}

#[derive(Subcommand)]
pub enum BrowserEvidencesCommand {
    /// List and request download links for session recordings (preview)
    Recordings(BrowserRecordingsGroup),
    /// List and request download links for screenshots (preview)
    Screenshots(BrowserScreenshotsGroup),
}

#[derive(Args)]
pub struct BrowserRecordingsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserRecordingsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserRecordingsCommand {
    /// Request download status/URL for a session recording by session ID
    Download(BrowserIdArgs),
    /// List session recordings for a user and time window
    #[command(visible_alias = "ls")]
    List(BrowserEvidenceListArgs),
}

#[derive(Args)]
pub struct BrowserScreenshotsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserScreenshotsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserScreenshotsCommand {
    /// Request download status/URL for a screenshot by event ID
    Download(BrowserIdArgs),
    /// List screenshots for a user and time window
    #[command(visible_alias = "ls")]
    List(BrowserEvidenceListArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BrowserEvidenceListArgs {
    /// Target user ID (`userId`)
    #[arg(long = "user-id", value_name = "id", allow_hyphen_values = true)]
    pub user_id: String,
    /// Window start time (`startTime`, e.g. RFC 3339)
    #[arg(long = "start-time", value_name = "time", allow_hyphen_values = true)]
    pub start_time: String,
    /// Window end time (`endTime`, e.g. RFC 3339)
    #[arg(long = "end-time", value_name = "time", allow_hyphen_values = true)]
    pub end_time: String,
    /// Maximum items per page
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Pagination cursor
    #[arg(long, value_name = "cursor", allow_hyphen_values = true)]
    pub cursor: Option<String>,
}

// ---------------------------------------------------------------------------
// 11. Integrations
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserIntegrationsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserIntegrationsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserIntegrationsCommand {
    /// Manage cloud-storage provider integrations (/seb-api/v1/integrations/cloud-storage)
    CloudStorage(BrowserCloudStorageGroup),
    /// Inspect IdP application-sync provider integrations (/seb-api/v1/integrations/idp-application-sync)
    IdpApplicationSync(BrowserIdpSyncGroup),
}

#[derive(Args)]
pub struct BrowserCloudStorageGroup {
    #[command(subcommand)]
    pub command: Option<BrowserCloudStorageCommand>,
}

#[derive(Subcommand)]
pub enum BrowserCloudStorageCommand {
    /// Create a cloud-storage integration (Microsoft or Google provider payload)
    Create(BrowserCloudStorageCreateArgs),
    /// Delete a cloud-storage integration by provider ID
    #[command(visible_alias = "rm")]
    Delete(BrowserIdForceArgs),
    /// Fetch a cloud-storage integration by provider ID
    Get(BrowserIdArgs),
    /// List cloud-storage integrations
    #[command(visible_alias = "ls")]
    List,
    /// Replace a cloud-storage integration by provider ID
    Update(BrowserCloudStorageUpdateArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BrowserCloudStorageCreateArgs {
    /// Read `microsoft.clientSecret` from stdin (never pass secrets in argv)
    #[arg(long = "client-secret-stdin")]
    pub client_secret_stdin: bool,
    /// Read `google.serviceAccountKey` from a local file path
    #[arg(long = "service-account-key-file", value_name = "path")]
    pub service_account_key_file: Option<PathBuf>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserCloudStorageUpdateArgs {
    /// Cloud-storage provider ID
    #[arg(value_name = "provider-id")]
    pub id: String,
    /// Read `microsoft.clientSecret` from stdin (never pass secrets in argv)
    #[arg(long = "client-secret-stdin")]
    pub client_secret_stdin: bool,
    /// Read `google.serviceAccountKey` from a local file path
    #[arg(long = "service-account-key-file", value_name = "path")]
    pub service_account_key_file: Option<PathBuf>,
    #[command(flatten)]
    pub overrides: StrataOverridesArgs,
}

#[derive(Args)]
pub struct BrowserIdpSyncGroup {
    #[command(subcommand)]
    pub command: Option<BrowserIdpSyncCommand>,
}

#[derive(Subcommand)]
pub enum BrowserIdpSyncCommand {
    /// Fetch an IdP application-sync provider by ID
    Get(BrowserIdArgs),
    /// List IdP application-sync providers
    #[command(visible_alias = "ls")]
    List,
}

// ---------------------------------------------------------------------------
// 12. Configuration Management
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserConfigGroup {
    #[command(subcommand)]
    pub command: Option<BrowserConfigCommand>,
}

#[derive(Subcommand)]
pub enum BrowserConfigCommand {
    /// Discard all unpublished draft changes (preview; destructive)
    Discard(BrowserDiscardArgs),
    /// Export Prisma Access Browser resources as Terraform `import {}` blocks
    ExportTerraform(BrowserTerraformExportArgs),
    /// Publish selected draft entities by ID (preview)
    PartialPublish(BrowserPartialPublishArgs),
    /// List unpublished draft pending changes
    PendingChanges(BrowserPendingChangesArgs),
    /// Publish all draft changes to active configuration
    Publish(BrowserPublishArgs),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserPendingChangesArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Filter by entity type (`entityTypes`, repeatable)
    #[arg(long = "entity-type", value_name = "type", allow_hyphen_values = true)]
    pub entity_types: Vec<String>,
    /// Filter by author (`lastUpdatedBy`)
    #[arg(
        long = "last-updated-by",
        value_name = "user",
        allow_hyphen_values = true
    )]
    pub last_updated_by: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserPublishArgs {
    /// Optional publish description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Optional optimistic concurrency timestamp (`draftUpdateTime`)
    #[arg(
        long = "draft-update-time",
        value_name = "time",
        allow_hyphen_values = true
    )]
    pub draft_update_time: Option<String>,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserPartialPublishArgs {
    /// Entity IDs to publish (repeatable or comma-separated)
    #[arg(
        long = "entity-id",
        value_name = "id",
        required = true,
        allow_hyphen_values = true
    )]
    pub entity_ids: Vec<String>,
    /// Optional publish description
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug)]
pub struct BrowserDiscardArgs {
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserTerraformExportArgs {
    /// Resource type to include (repeatable, e.g. `pb_security_rule`, `pb_user_group`)
    #[arg(
        long = "resource-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub resource_types: Vec<String>,
    /// Include baseline rules (`true` or `false`)
    #[arg(
        long = "include-baseline-rules",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub include_baseline_rules: Option<String>,
    /// Write exported HCL to a new file path instead of stdout
    #[arg(long = "output-file", value_name = "path")]
    pub output_file: Option<PathBuf>,
}

// ---------------------------------------------------------------------------
// 13. Policy Planes (4 planes × 12 ops = 48 ops)
// ---------------------------------------------------------------------------

#[derive(Args)]
pub struct BrowserPolicyGroup {
    #[command(subcommand)]
    pub command: Option<BrowserPolicyCommand>,
}

#[derive(Subcommand)]
pub enum BrowserPolicyCommand {
    /// Manage access-and-data policy rules, sections, and positions (/seb-api/v1/policy/access-and-data)
    #[command(visible_alias = "access")]
    AccessAndData(BrowserPolicyPlaneGroup),
    /// Manage customization policy rules, sections, and positions (/seb-api/v1/policy/customization)
    Customization(BrowserPolicyPlaneGroup),
    /// Manage security policy rules, sections, and positions (/seb-api/v1/policy/security)
    Security(BrowserPolicyPlaneGroup),
    /// Manage sign-in policy rules, sections, and positions (/seb-api/v1/policy/sign-in)
    #[command(visible_alias = "signin")]
    SignIn(BrowserPolicyPlaneGroup),
}

#[derive(Args)]
pub struct BrowserPolicyPlaneGroup {
    #[command(subcommand)]
    pub command: Option<BrowserPolicyPlaneCommand>,
}

#[derive(Subcommand)]
pub enum BrowserPolicyPlaneCommand {
    /// List policy rules and sections in evaluation order
    Overview(Box<BrowserPolicyOverviewArgs>),
    /// Reorder policy rules and sections (`positions`)
    Positions(BrowserPolicyPositionsGroup),
    /// Create, fetch, patch, and delete policy rules
    #[command(visible_alias = "rule")]
    Rules(BrowserPolicyRulesGroup),
    /// Create, fetch, replace, patch, and delete policy sections
    #[command(visible_alias = "section")]
    Sections(BrowserPolicySectionsGroup),
}

#[derive(Args, Clone, Debug, Default)]
pub struct BrowserPolicyOverviewArgs {
    #[command(flatten)]
    pub common: BrowserListCommonArgs,
    /// Filter by rule or section name (`name`)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Filter by rule or section ID (`id`)
    #[arg(long, value_name = "id", allow_hyphen_values = true)]
    pub id: Option<String>,
    /// Filter by rule mode (`mode`, e.g. `enforce`, `monitor`, `disabled`)
    #[arg(long, value_name = "mode", allow_hyphen_values = true)]
    pub mode: Option<String>,
    /// Filter by control type (`control`, repeatable)
    #[arg(long = "control", value_name = "control", allow_hyphen_values = true)]
    pub controls: Vec<String>,
    /// Filter by user ID (`user`)
    #[arg(long, value_name = "user-id", allow_hyphen_values = true)]
    pub user: Option<String>,
    /// Filter by user group ID (`userGroup`)
    #[arg(
        long = "user-group",
        value_name = "group-id",
        allow_hyphen_values = true
    )]
    pub user_group: Option<String>,
    /// Filter by device group ID (`deviceGroup`)
    #[arg(
        long = "device-group",
        value_name = "group-id",
        allow_hyphen_values = true
    )]
    pub device_group: Option<String>,
    /// Filter by application ID (`application`)
    #[arg(long, value_name = "app-id", allow_hyphen_values = true)]
    pub application: Option<String>,
    /// Filter by application group ID (`applicationGroup`)
    #[arg(
        long = "application-group",
        value_name = "group-id",
        allow_hyphen_values = true
    )]
    pub application_group: Option<String>,
}

#[derive(Args)]
pub struct BrowserPolicyPositionsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserPolicyPositionsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserPolicyPositionsCommand {
    /// Partially update policy item positions (`PATCH .../positions`)
    Patch(BrowserBodyArgs),
    /// Replace all policy item positions (`PUT .../positions`)
    Replace(BrowserBodyArgs),
}

#[derive(Args)]
pub struct BrowserPolicyRulesGroup {
    #[command(subcommand)]
    pub command: Option<BrowserPolicyRulesCommand>,
}

#[derive(Subcommand)]
pub enum BrowserPolicyRulesCommand {
    /// Create a policy rule (`POST .../rules`)
    Create(BrowserNamedWriteArgs),
    /// Delete a policy rule by ID (`DELETE .../rules/{id}`)
    #[command(visible_alias = "rm")]
    Delete(BrowserIdForceArgs),
    /// Fetch a policy rule by ID (`GET .../rules/{id}`)
    Get(BrowserVersionedIdArgs),
    /// Patch a policy rule by ID (`PATCH .../rules/{id}`)
    Patch(BrowserNamedIdWriteArgs),
}

#[derive(Args)]
pub struct BrowserPolicySectionsGroup {
    #[command(subcommand)]
    pub command: Option<BrowserPolicySectionsCommand>,
}

#[derive(Subcommand)]
pub enum BrowserPolicySectionsCommand {
    /// Create a policy section (`POST .../sections`)
    Create(BrowserNamedWriteArgs),
    /// Delete a policy section by ID (`DELETE .../sections/{id}`)
    #[command(visible_alias = "rm")]
    Delete(BrowserPolicySectionDeleteArgs),
    /// Fetch a policy section by ID (`GET .../sections/{id}`)
    Get(BrowserVersionedIdArgs),
    /// Patch a policy section by ID (`PATCH .../sections/{id}`)
    Patch(BrowserNamedIdWriteArgs),
    /// Replace a policy section by ID (`PUT .../sections/{id}`)
    Update(BrowserNamedIdWriteArgs),
}

#[derive(Args, Clone, Debug)]
pub struct BrowserPolicySectionDeleteArgs {
    /// Policy section identifier
    #[arg(value_name = "id")]
    pub id: String,
    /// Also delete rules contained in the section (`true` or `false`)
    #[arg(
        long = "delete-rules",
        value_name = "true|false",
        allow_hyphen_values = true
    )]
    pub delete_rules: Option<String>,
    /// Skip interactive confirmation prompt
    #[arg(long)]
    pub force: bool,
}
