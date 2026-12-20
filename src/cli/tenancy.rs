//! Top-level `airs tenancy` (aliases `tsgs`, `tsg`) CLI definitions
//! (`/tenancy/v1/tenant_service_groups`).

use clap::{Args, Subcommand};

const TENANCY_EXAMPLES: &str = "Examples:
  $ airs tenancy list --output table
  $ airs tenancy list --hierarchy --output json
  $ airs tenancy get 1234567890 --output json
  $ airs tenancy ancestors 1234567890 --sort asc --include-self --output json
  $ airs tenancy children 1234567890 --hierarchy --output json";

const TSG_LIST_EXAMPLES: &str = "Examples:
  $ airs tenancy list
  $ airs tenancy list --hierarchy --output json";

const TSG_GET_EXAMPLES: &str = "Examples:
  $ airs tenancy get 1234567890 --output json";

const TSG_CREATE_EXAMPLES: &str = "Examples:
  $ airs tenancy create --display-name 'Production Child TSG' --parent-id 1234567890 --support-contact ops@example.com --output json";

const TSG_UPDATE_EXAMPLES: &str = "Examples:
  $ airs tenancy update 1234567890 --display-name 'Updated TSG Name' --support-contact ops@example.com";

const TSG_DELETE_EXAMPLES: &str = "Examples:
  $ airs tenancy delete 1234567890 --force";

const TSG_ANCESTORS_EXAMPLES: &str = "Examples:
  $ airs tenancy ancestors 1234567890 --sort asc --include-self --output json
  $ airs tenancy ancestors 1234567890 --sort desc --fields display_name,parent_id --output json";

const TSG_CHILDREN_EXAMPLES: &str = "Examples:
  $ airs tenancy children 1234567890 --hierarchy --output json
  $ airs tenancy children 1234567890 --include-self --output table";

#[derive(Args)]
#[command(after_help = TENANCY_EXAMPLES)]
pub struct TenancyGroup {
    #[command(subcommand)]
    pub command: Option<TenancyCommand>,
}

#[derive(Subcommand)]
pub enum TenancyCommand {
    /// List ancestor Tenant Service Groups for a TSG ID
    #[command(after_help = TSG_ANCESTORS_EXAMPLES)]
    Ancestors(TsgAncestorsArgs),
    /// List descendant Tenant Service Groups for a TSG ID
    #[command(after_help = TSG_CHILDREN_EXAMPLES)]
    Children(TsgChildrenArgs),
    /// Create a Tenant Service Group (POST /tenancy/v1/tenant_service_groups)
    #[command(after_help = TSG_CREATE_EXAMPLES)]
    Create(TsgCreateArgs),
    /// Delete a Tenant Service Group by numeric TSG ID
    #[command(visible_alias = "rm", after_help = TSG_DELETE_EXAMPLES)]
    Delete(TsgDeleteArgs),
    /// Fetch a Tenant Service Group by numeric TSG ID
    #[command(after_help = TSG_GET_EXAMPLES)]
    Get(TsgIdArgs),
    /// List Tenant Service Groups accessible to the authenticated principal
    #[command(visible_alias = "ls", after_help = TSG_LIST_EXAMPLES)]
    List(TsgListArgs),
    /// Update a Tenant Service Group by numeric TSG ID
    #[command(after_help = TSG_UPDATE_EXAMPLES)]
    Update(TsgUpdateArgs),
}

#[derive(Args)]
pub struct TsgListArgs {
    /// Return recursive TSG hierarchy trees (`?hierarchy=true`)
    #[arg(long)]
    pub hierarchy: bool,
}

#[derive(Args)]
pub struct TsgIdArgs {
    /// Numeric Tenant Service Group ID (1–32 ASCII digits)
    #[arg(value_name = "tsg-id")]
    pub tsg_id: String,
}

#[derive(Args)]
pub struct TsgCreateArgs {
    /// Display name for the new TSG
    #[arg(long = "display-name", value_name = "name", allow_hyphen_values = true)]
    pub display_name: String,
    /// Optional parent numeric TSG ID
    #[arg(long = "parent-id", value_name = "tsg-id", allow_hyphen_values = true)]
    pub parent_id: Option<String>,
    /// Optional support contact email
    #[arg(
        long = "support-contact",
        value_name = "email",
        allow_hyphen_values = true
    )]
    pub support_contact: Option<String>,
    /// Optional industry vertical
    #[arg(long, value_name = "vertical", allow_hyphen_values = true)]
    pub vertical: Option<String>,
}

#[derive(Args)]
pub struct TsgUpdateArgs {
    /// Numeric Tenant Service Group ID (1–32 ASCII digits)
    #[arg(value_name = "tsg-id")]
    pub tsg_id: String,
    /// New display name
    #[arg(long = "display-name", value_name = "name", allow_hyphen_values = true)]
    pub display_name: Option<String>,
    /// New support contact email
    #[arg(
        long = "support-contact",
        value_name = "email",
        allow_hyphen_values = true
    )]
    pub support_contact: Option<String>,
    /// New industry vertical
    #[arg(long, value_name = "vertical", allow_hyphen_values = true)]
    pub vertical: Option<String>,
}

#[derive(Args)]
pub struct TsgDeleteArgs {
    /// Numeric Tenant Service Group ID (1–32 ASCII digits)
    #[arg(value_name = "tsg-id")]
    pub tsg_id: String,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct TsgAncestorsArgs {
    /// Numeric Tenant Service Group ID (1–32 ASCII digits)
    #[arg(value_name = "tsg-id")]
    pub tsg_id: String,
    /// Sort order: asc (root to leaf) or desc (leaf to root)
    #[arg(long, value_name = "order", allow_hyphen_values = true)]
    pub sort: Option<String>,
    /// Include the requested TSG itself in the ancestor list
    #[arg(long = "include-self")]
    pub include_self: bool,
    /// Comma-separated fields projection query parameter
    #[arg(long, value_name = "fields", allow_hyphen_values = true)]
    pub fields: Option<String>,
}

#[derive(Args)]
pub struct TsgChildrenArgs {
    /// Numeric Tenant Service Group ID (1–32 ASCII digits)
    #[arg(value_name = "tsg-id")]
    pub tsg_id: String,
    /// Return recursive child hierarchy trees (`?hierarchy=true`)
    #[arg(long)]
    pub hierarchy: bool,
    /// Include the requested TSG itself in the result
    #[arg(long = "include-self")]
    pub include_self: bool,
}
