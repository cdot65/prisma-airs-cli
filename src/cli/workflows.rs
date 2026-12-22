//! `airs workflows` CLI definitions.

use crate::strata::container::ContainerArgs;
use clap::{Args, Subcommand};

const WORKFLOW_WORKSPACE_BOOTSTRAP_EXAMPLES: &str = "\
Examples:
  $ airs workflows workspace-bootstrap --name Billing --description 'Billing workloads'
  $ airs workflows workspace-bootstrap --name Billing --assign alice@example.com:view_only_admin --dry-run
  $ airs workflows workspace-bootstrap --name Billing --skip-bind --assign alice@example.com:superuser --output json
  $ airs workflows workspace-bootstrap --workspace Billing --existing-scope --skip-bind --assign bob@example.com:view_only_admin";

const WORKFLOW_STRATA_DEPLOY_EXAMPLES: &str = "\
Examples:
  $ airs workflows strata-deploy --dir ./strata-config --folder Texas --dry-run --output json
  $ airs workflows strata-deploy --dir ./strata-config --folder Texas --on-conflict update --commit --wait
  $ airs workflows strata-deploy --file addresses=addrs.yaml --file security-rules=rules.yaml --folder Texas --commit --description 'Deploy web tier'
  $ airs workflows strata-deploy --file shared-infra=shared-infra.yaml --file locations=locations.yaml --commit --dry-run --output json";

const WORKFLOW_GATEWAY_PROVIDER_ONBOARD_EXAMPLES: &str = "\
Examples:
  $ airs workflows gateway-provider-onboard --workspace Billing --ai-provider openai --name 'Self-hosted Qwen' --slug qwen-prod --base-url https://llm.example.com/v1 --key-file ./provider.key --model qwen3-32b --dry-run
  $ airs workflows gateway-provider-onboard --workspace Billing --ai-provider openai --name 'Self-hosted Qwen' --slug qwen-prod --base-url https://llm.example.com/v1 --key-stdin --model qwen3-32b --force < provider.key
  $ airs workflows gateway-provider-onboard --existing-integration qwen-prod --skip-egress-allowlist --workspace Billing --workspace Analytics --model qwen3-32b --keep-catalog-models";

#[derive(Args)]
pub struct WorkflowsGroup {
    #[command(subcommand)]
    pub command: Option<WorkflowsCommand>,
}

#[derive(Subcommand)]
pub enum WorkflowsCommand {
    /// Bootstrap a workspace end-to-end: IAM scope → workspace → bind → assign principals
    #[command(after_help = WORKFLOW_WORKSPACE_BOOTSTRAP_EXAMPLES)]
    WorkspaceBootstrap(Box<WorkflowWorkspaceBootstrapArgs>),
    /// Declarative Strata deploy: validate/load YAML/JSON resources in dependency order → optional commit & wait
    #[command(after_help = WORKFLOW_STRATA_DEPLOY_EXAMPLES)]
    StrataDeploy(Box<WorkflowStrataDeployArgs>),
    /// Onboard an AI Gateway provider integration: egress allowlist → integration → models → workspace binding → verify
    #[command(
        visible_alias = "gateway-model-onboard",
        after_help = WORKFLOW_GATEWAY_PROVIDER_ONBOARD_EXAMPLES
    )]
    GatewayProviderOnboard(Box<WorkflowGatewayProviderOnboardArgs>),
}

#[derive(Args, Clone, Debug)]
pub struct WorkflowGatewayProviderOnboardArgs {
    /// Workspace to expose the model(s) in, by UUID, slug or unique display name (repeatable)
    #[arg(
        long,
        value_name = "uuid|slug|name",
        action = clap::ArgAction::Append,
        allow_hyphen_values = true
    )]
    pub workspace: Vec<String>,
    /// Provider catalog slug or name for a new integration (see 'gateway integrations providers'; `openai` also matches `open-ai`)
    #[arg(
        long = "ai-provider",
        value_name = "slug-or-name",
        allow_hyphen_values = true
    )]
    pub ai_provider: Option<String>,
    /// Provider catalog UUID for a new integration
    #[arg(
        long = "ai-provider-id",
        value_name = "uuid",
        allow_hyphen_values = true
    )]
    pub ai_provider_id: Option<String>,
    /// Display name of the new integration
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Slug of the new integration; also the workspace provider slug of `@<slug>/<model>`
    #[arg(long, value_name = "slug", allow_hyphen_values = true)]
    pub slug: Option<String>,
    /// Description of the new integration
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Self-hosted or OpenAI-compatible endpoint with its API prefix (e.g. https://llm.example.com/v1); its hostname is added to the egress allowlist
    #[arg(long = "base-url", value_name = "url", allow_hyphen_values = true)]
    pub base_url: Option<String>,
    /// Read the provider credential of a new integration from a file
    #[arg(long = "key-file", value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(std::ffi::OsString))]
    pub key_file: Option<std::ffi::OsString>,
    /// Read the provider credential of a new integration from piped stdin
    #[arg(long = "key-stdin")]
    pub key_stdin: bool,
    /// Reuse an existing integration by UUID or slug instead of creating one (resume)
    #[arg(
        long = "existing-integration",
        value_name = "id-or-slug",
        allow_hyphen_values = true
    )]
    pub existing_integration: Option<String>,
    /// Neither check nor add the --base-url hostname on the egress allowlist
    #[arg(long = "skip-egress-allowlist")]
    pub skip_egress_allowlist: bool,
    /// Raw upstream model id to enable, never @<slug>/<model> (repeatable)
    #[arg(
        long,
        value_name = "raw-model-id",
        action = clap::ArgAction::Append,
        allow_hyphen_values = true
    )]
    pub model: Vec<String>,
    /// Only enable the --model ids: leave the other enabled models and allow_all_models as they are
    #[arg(long = "keep-catalog-models")]
    pub keep_catalog_models: bool,
    /// Enable the integration for every workspace created in the future: true or false (default: false for a new integration, the current setting for --existing-integration)
    #[arg(
        long = "global-access",
        value_name = "boolean",
        allow_hyphen_values = true
    )]
    pub global_access: Option<String>,
    /// Skip the confirmation prompt
    #[arg(long)]
    pub force: bool,
    /// Run the reads and print the plan without changing anything
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}

#[derive(Args, Clone, Debug)]
pub struct WorkflowStrataDeployArgs {
    /// Directory containing `<resource>.yaml|yml|json` files (loaded in dependency order; Prisma Access keys `shared-infrastructure-settings`, `auth-settings`, `mobile-users-locations` need no `--folder`)
    #[arg(long, value_name = "path")]
    pub dir: Option<String>,
    /// Explicit `<resource>=<path>` YAML/JSON resource files (repeatable, e.g. `--file addresses=addrs.yaml`)
    #[arg(long, value_name = "resource=path")]
    pub file: Vec<String>,
    #[command(flatten)]
    pub container: ContainerArgs,
    /// Rulebase position for rule files (`security-rules`, `decryption-rules`, `app-override-rules`, `auth-rules`, `nat-rules`): pre (default) or post
    #[arg(long, value_name = "pre|post")]
    pub position: Option<String>,
    /// Conflict behavior when a named resource already exists: error (default), skip, or update (the Prisma Access singletons ignore it)
    #[arg(long, value_name = "error|skip|update")]
    pub on_conflict: Option<String>,
    /// Push candidate configuration after loading resources
    #[arg(long)]
    pub commit: bool,
    /// Folder(s) to commit, replacing the derived ones (`--folder` / `strataDefaultFolder`, plus `Mobile Users` and the shared infrastructure settings folder for Prisma Access keys; repeatable or comma-separated; write `\,` for a comma inside a name and `\\` for a backslash)
    #[arg(long, value_name = "folder")]
    pub commit_folder: Vec<String>,
    /// Commit description (1-255 characters; used with `--commit`)
    #[arg(long, value_name = "text")]
    pub description: Option<String>,
    /// Admin email(s) to commit (used with `--commit`; repeatable or comma-separated; write `\,` for a comma inside a name and `\\` for a backslash)
    #[arg(long, value_name = "email")]
    pub admin: Vec<String>,
    /// Wait for the commit job to finish (requires `--commit`)
    #[arg(long)]
    pub wait: bool,
    /// Maximum wait timeout in seconds (default 300; requires `--wait`)
    #[arg(long, value_name = "secs")]
    pub timeout: Option<String>,
    /// Poll interval in seconds when waiting (default 5; requires `--wait`)
    #[arg(long, value_name = "secs")]
    pub poll_interval: Option<String>,
    /// Validate all resource files and emit the deployment plan offline without making API calls
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}

#[derive(Args, Clone, Debug)]
pub struct WorkflowWorkspaceBootstrapArgs {
    /// Display name for a new Workspace Service workspace (mutually exclusive with --workspace)
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Description for the new IAM scope and workspace
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Explicit IAM scope name (defaults to ws_<name>_<suffix> when creating a new scope)
    #[arg(long = "scope-name", value_name = "name", allow_hyphen_values = true)]
    pub scope_name: Option<String>,
    /// Reuse an existing IAM scope instead of creating one (skips Step 1)
    #[arg(long = "existing-scope")]
    pub existing_scope: bool,
    /// Reuse an existing workspace by UUID or exact name instead of creating one (skips Step 2)
    #[arg(long, value_name = "ref", allow_hyphen_values = true)]
    pub workspace: Option<String>,
    /// Skip Step 3 (binding the workspace to the IAM scope)
    #[arg(long = "skip-bind")]
    pub skip_bind: bool,
    /// Do not assign the active tenant's CLI service account (mgmtClientId) to the scope
    #[arg(long = "no-assign-self")]
    pub no_assign_self: bool,
    /// IAM role slug for the CLI service account (mgmtClientId) when self-assignment is enabled (default: superuser)
    #[arg(long = "self-role", value_name = "role", allow_hyphen_values = true)]
    pub self_role: Option<String>,
    /// Assign an additional user or service account to the scope as <principal>:<role> (repeatable)
    #[arg(
        long,
        value_name = "principal:role",
        action = clap::ArgAction::Append,
        allow_hyphen_values = true
    )]
    pub assign: Vec<String>,
    /// Plan every step offline without making any API calls
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}
