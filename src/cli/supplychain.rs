//! `airs supplychain` CLI definitions.

use clap::{Args, Subcommand};
use std::ffi::OsString;

/// `supplychain` (DESIGN §20.2; TypeScript `agentguard`, renamed with no alias, D308).
#[derive(Args)]
pub struct SupplychainGroup {
    #[command(subcommand)]
    pub command: Option<SupplychainCommand>,
}

/// The `supplychain` subcommands, sorted as TypeScript lists them.
#[derive(Subcommand)]
pub enum SupplychainCommand {
    /// Generate an aggregate-only 30-day HTML report
    Report(ScReportArgs),
    /// Rule catalog (not effective tenant policy)
    Rules(ScRulesGroup),
    /// Inspect agent and skill scans (read-only)
    Scans(ScScansGroup),
    /// Read server rolling 30-day skill statistics
    Stats(ScStatsArgs),
}

/// `supplychain report` (DESIGN §20.9); the leaf `--output` is refused (D155).
#[derive(Args, Clone, Default)]
pub struct ScReportArgs {
    /// Page budget per inventory (1–100, 10 rows/page) (default: 40)
    #[arg(long = "max-pages", value_name = "n", allow_hyphen_values = true)]
    pub max_pages: Option<String>,
    /// New file in CWD by default; - for stdout; never overwrite
    #[arg(long = "output-file", value_name = "path", allow_hyphen_values = true, value_parser = clap::value_parser!(OsString))]
    pub output_file: Option<OsString>,
    /// Exit 1 after writing if any source is incomplete
    #[arg(long)]
    pub strict: bool,
    /// Report title (default: "Supply chain environment report")
    #[arg(long, value_name = "text", allow_hyphen_values = true)]
    pub title: Option<String>,
}

#[derive(Args)]
pub struct ScScansGroup {
    #[command(subcommand)]
    pub command: Option<ScScansCommand>,
}

#[derive(Subcommand)]
pub enum ScScansCommand {
    /// List one page of scans; sensitive metadata is excluded
    #[command(visible_alias = "ls")]
    List(ScScanListArgs),
    /// List finding metadata; --include-content explicitly reveals sensitive details
    Vulnerabilities(ScVulnerabilitiesArgs),
}

#[derive(Args)]
pub struct ScRulesGroup {
    #[command(subcommand)]
    pub command: Option<ScRulesCommand>,
}

#[derive(Subcommand)]
pub enum ScRulesCommand {
    /// List rule catalog defaults
    #[command(visible_alias = "ls")]
    List(ScListFlags),
}

/// The list flags of `scans list` and `rules list` (TS `pageOptions` plus the added
/// `--all` and `--max`); values are validated during planning (§20.3). The leaf options
/// keep TypeScript's sorted order (§20.2): the flattened flags and `scans list`'s window
/// take their places from [`sc_order`], since a flattened struct would otherwise list
/// its own flags first.
#[derive(Args, Clone, Default)]
pub struct ScListFlags {
    /// Walk all pages
    #[arg(long, display_order = sc_order::ALL)]
    pub all: bool,
    /// Page size (default: 10)
    #[arg(long, value_name = "n", allow_hyphen_values = true, display_order = sc_order::LIMIT)]
    pub limit: Option<String>,
    /// Maximum items with --all; 0 removes the cap (default: 10000)
    #[arg(long, value_name = "n", allow_hyphen_values = true, display_order = sc_order::MAX)]
    pub max: Option<String>,
    /// Starting offset (default: 0)
    #[arg(long, value_name = "n", allow_hyphen_values = true, display_order = sc_order::OFFSET)]
    pub offset: Option<String>,
}

/// The help positions of the supplychain list options: TypeScript's sorted order
/// `--all, --end, --limit, --max, --offset, --start` (§20.2, choice 81).
mod sc_order {
    pub const ALL: usize = 0;
    pub const END: usize = 1;
    pub const LIMIT: usize = 2;
    pub const MAX: usize = 3;
    pub const OFFSET: usize = 4;
    pub const START: usize = 5;
}

/// `supplychain scans list|ls` (§20.5).
#[derive(Args, Clone, Default)]
pub struct ScScanListArgs {
    #[command(flatten)]
    pub paging: ScListFlags,
    /// Creation time end (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true, display_order = sc_order::END)]
    pub end: Option<String>,
    /// Inclusive creation time start (ISO timestamp)
    #[arg(long, value_name = "iso", allow_hyphen_values = true, display_order = sc_order::START)]
    pub start: Option<String>,
}

/// `supplychain scans vulnerabilities <scanUuid>` (§20.6).
#[derive(Args, Clone)]
pub struct ScVulnerabilitiesArgs {
    #[arg(value_name = "scanUuid")]
    pub scan_uuid: String,
    /// Include source code, paths and finding text (sensitive)
    #[arg(long = "include-content")]
    pub include_content: bool,
}

/// `supplychain stats` (§20.7).
#[derive(Args, Clone, Default)]
pub struct ScStatsArgs {
    /// Verified period: 30_DAYS (default: "30_DAYS")
    #[arg(
        long = "time-period",
        value_name = "period",
        allow_hyphen_values = true
    )]
    pub time_period: Option<String>,
}
