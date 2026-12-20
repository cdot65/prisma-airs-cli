//! Top-level `airs subscription` (alias `subscriptions`) CLI definitions
//! (`/subscription/v1/instances` and `/subscription/v1/licenses`).

use clap::{Args, Subcommand};
use std::path::PathBuf;

const SUBSCRIPTION_EXAMPLES: &str = "Examples:
  $ airs subscription instances list --output table
  $ airs subscription instances list --with-children --output json
  $ airs subscription licenses list --output table
  $ airs subscription licenses list --license-id LIC-12345 --output json";

const INSTANCES_LIST_EXAMPLES: &str = "Examples:
  $ airs subscription instances list
  $ airs subscription instances list --with-children --output json";

const INSTANCES_CREATE_FREE_EXAMPLES: &str = "Examples:
  $ airs subscription instances create-free --app-id strata_logging_service --support-account-id 10001 --support-account-name 'Acme Corp' --region americas --accept-eula --output json";

const INSTANCES_ONBOARD_EXAMPLES: &str = "Examples:
  $ airs subscription instances onboard --file onboard-batch.json --output json
  $ airs subscription instances onboard --app-id prisma_access --allocation-type SHARED --license-id LIC-12345 --platform-region americas --tenant-id 1234567890 --tsg-name prod-child --allocation prisma_access:MU:500 --accept-eula --output json";

const LICENSES_LIST_EXAMPLES: &str = "Examples:
  $ airs subscription licenses list
  $ airs subscription licenses list --license-id LIC-12345 --output json";

#[derive(Args)]
#[command(after_help = SUBSCRIPTION_EXAMPLES)]
pub struct SubscriptionGroup {
    #[command(subcommand)]
    pub command: Option<SubscriptionCommand>,
}

#[derive(Subcommand)]
pub enum SubscriptionCommand {
    /// Manage provisioned SCM application instances (/subscription/v1/instances)
    #[command(visible_alias = "instance")]
    Instances(SubscriptionInstancesGroup),
    /// Inspect claimed SCM licenses (/subscription/v1/licenses)
    #[command(visible_alias = "license")]
    Licenses(SubscriptionLicensesGroup),
}

#[derive(Args)]
pub struct SubscriptionInstancesGroup {
    #[command(subcommand)]
    pub command: Option<SubscriptionInstancesCommand>,
}

#[derive(Subcommand)]
pub enum SubscriptionInstancesCommand {
    /// Provision a free application instance (POST /subscription/v1/instances)
    #[command(after_help = INSTANCES_CREATE_FREE_EXAMPLES)]
    CreateFree(SubscriptionCreateFreeArgs),
    /// List provisioned application instances (redacts auth_code and extra.wildfire_api_key)
    #[command(visible_alias = "ls", after_help = INSTANCES_LIST_EXAMPLES)]
    List(SubscriptionInstancesListArgs),
    /// Onboard licensed child tenant instances (POST /subscription/v1/instances)
    #[command(after_help = INSTANCES_ONBOARD_EXAMPLES)]
    Onboard(SubscriptionOnboardArgs),
}

#[derive(Args)]
pub struct SubscriptionInstancesListArgs {
    /// Include child TSG instances (`?with_children=true`)
    #[arg(long = "with-children")]
    pub with_children: bool,
}

#[derive(Args)]
pub struct SubscriptionCreateFreeArgs {
    /// Application identifier (e.g. strata_logging_service)
    #[arg(long = "app-id", value_name = "id", allow_hyphen_values = true)]
    pub app_id: String,
    /// Customer Support Portal account ID
    #[arg(
        long = "support-account-id",
        value_name = "id",
        allow_hyphen_values = true
    )]
    pub support_account_id: String,
    /// Customer Support Portal account name
    #[arg(
        long = "support-account-name",
        value_name = "name",
        allow_hyphen_values = true
    )]
    pub support_account_name: String,
    /// Provisioning region (e.g. americas, europe)
    #[arg(long, value_name = "region", allow_hyphen_values = true)]
    pub region: String,
    /// Confirm acceptance of the Palo Alto Networks EULA (required)
    #[arg(long = "accept-eula")]
    pub accept_eula: bool,
}

#[derive(Args)]
pub struct SubscriptionOnboardArgs {
    /// JSON or YAML file containing an array of onboard items (or a single onboard object)
    #[arg(long, value_name = "path")]
    pub file: Option<PathBuf>,
    /// Application identifier for an inline single-item onboard request
    #[arg(long = "app-id", value_name = "id", allow_hyphen_values = true)]
    pub app_id: Option<String>,
    /// Allocation mode: FULL, SHARED, or a custom value
    #[arg(
        long = "allocation-type",
        value_name = "type",
        allow_hyphen_values = true
    )]
    pub allocation_type: Option<String>,
    /// Claimed license ID
    #[arg(long = "license-id", value_name = "id", allow_hyphen_values = true)]
    pub license_id: Option<String>,
    /// Platform region (e.g. americas)
    #[arg(
        long = "platform-region",
        value_name = "region",
        allow_hyphen_values = true
    )]
    pub platform_region: Option<String>,
    /// Target child tenant ID
    #[arg(long = "tenant-id", value_name = "id", allow_hyphen_values = true)]
    pub tenant_id: Option<String>,
    /// Target child TSG name
    #[arg(long = "tsg-name", value_name = "name", allow_hyphen_values = true)]
    pub tsg_name: Option<String>,
    /// SKU allocation entry as <app_id>:<license_type>:<allocation_size> (repeatable)
    #[arg(
        long = "allocation",
        value_name = "app:type:size",
        allow_hyphen_values = true
    )]
    pub allocations: Vec<String>,
    /// Mark EULA accepted on the inline onboard item (`is_eula_accepted: true`)
    #[arg(long = "accept-eula")]
    pub accept_eula: bool,
}

#[derive(Args)]
pub struct SubscriptionLicensesGroup {
    #[command(subcommand)]
    pub command: Option<SubscriptionLicensesCommand>,
}

#[derive(Subcommand)]
pub enum SubscriptionLicensesCommand {
    /// List claimed licenses, optionally filtered by --license-id
    #[command(visible_alias = "ls", after_help = LICENSES_LIST_EXAMPLES)]
    List(SubscriptionLicensesListArgs),
}

#[derive(Args)]
pub struct SubscriptionLicensesListArgs {
    /// Filter by specific license ID (`?license_id=...`)
    #[arg(long = "license-id", value_name = "id", allow_hyphen_values = true)]
    pub license_id: Option<String>,
}
