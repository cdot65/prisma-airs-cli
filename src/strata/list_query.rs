//! Shared Strata list/pagination CLI flags (`--limit`, `--offset`, `--all`, `--name`,
//! `--exact-match`, `--exclude-folder`, `--exclude-snippet`, `--exclude-device`).

use crate::error::CliError;
use crate::strata::input::parse_list;
use clap::Args;
use scm::strata::{Container, ListOptions, Rulebase};

/// Maximum `limit` accepted by Strata Cloud Manager list endpoints.
pub const MAX_LIST_LIMIT: u32 = 5_000;

/// Pagination and filter flags shared by Strata `list` commands.
#[derive(Args, Clone, Debug, Default)]
pub struct StrataListArgs {
    /// Maximum number of records to return (1-5000)
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub limit: Option<String>,
    /// Number of records to skip before returning results
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub offset: Option<String>,
    /// Fetch all pages automatically
    #[arg(long)]
    pub all: bool,
    /// Filter results by name
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub name: Option<String>,
    /// Return only items directly defined in the selected container (exclude inherited)
    #[arg(long)]
    pub exact_match: bool,
    /// Exclude items from one or more folders (repeatable or comma-separated)
    #[arg(long = "exclude-folder", value_name = "folder")]
    pub exclude_folders: Vec<String>,
    /// Exclude items from one or more snippets (repeatable or comma-separated)
    #[arg(long = "exclude-snippet", value_name = "snippet")]
    pub exclude_snippets: Vec<String>,
    /// Exclude items from one or more devices (repeatable or comma-separated)
    #[arg(long = "exclude-device", value_name = "device")]
    pub exclude_devices: Vec<String>,
}

/// Validated Strata list options ready to execute.
#[derive(Clone, Debug)]
pub struct ValidatedListQuery {
    pub limit: Option<u32>,
    pub offset: Option<u32>,
    pub all: bool,
    pub name: Option<String>,
    pub exact_match: bool,
    pub exclude_folders: Vec<String>,
    pub exclude_snippets: Vec<String>,
    pub exclude_devices: Vec<String>,
}

impl ValidatedListQuery {
    /// Validate raw CLI list flags locally (exit code 2 on bad values).
    pub fn parse(args: &StrataListArgs) -> Result<Self, CliError> {
        let limit = match args.limit.as_deref() {
            None => None,
            Some(raw) => {
                let parsed: u32 = raw.parse().map_err(|_| {
                    CliError::usage(format!(
                        "Invalid --limit '{raw}': expected an integer between 1 and {MAX_LIST_LIMIT}"
                    ))
                })?;
                if parsed == 0 || parsed > MAX_LIST_LIMIT {
                    return Err(CliError::usage(format!(
                        "Invalid --limit '{raw}': expected an integer between 1 and {MAX_LIST_LIMIT}"
                    )));
                }
                Some(parsed)
            }
        };
        let offset = match args.offset.as_deref() {
            None => None,
            Some(raw) => {
                let parsed: u32 = raw.parse().map_err(|_| {
                    CliError::usage(format!(
                        "Invalid --offset '{raw}': expected a non-negative integer"
                    ))
                })?;
                Some(parsed)
            }
        };
        if let Some(name) = args.name.as_deref()
            && (name.trim().is_empty() || name.chars().any(char::is_control))
        {
            return Err(CliError::usage(
                "Invalid --name: filter must be non-empty without control characters",
            ));
        }
        Ok(Self {
            limit,
            offset,
            all: args.all,
            name: args.name.clone(),
            exact_match: args.exact_match,
            exclude_folders: parse_list(&args.exclude_folders),
            exclude_snippets: parse_list(&args.exclude_snippets),
            exclude_devices: parse_list(&args.exclude_devices),
        })
    }

    /// Convert into `scm::strata::ListOptions`, attaching container and optional rulebase.
    pub fn to_sdk_options(
        &self,
        container: Option<Container>,
        position: Option<Rulebase>,
    ) -> ListOptions {
        let mut opts = ListOptions::new();
        if let Some(container) = container {
            opts = opts.container(container);
        }
        if let Some(limit) = self.limit {
            opts = opts.limit(limit);
        }
        if let Some(offset) = self.offset {
            opts = opts.offset(offset);
        }
        if let Some(ref name) = self.name {
            opts = opts.name(name.clone());
        }
        if let Some(position) = position {
            opts = opts.position(position);
        }
        if self.exact_match {
            opts = opts.exact_match(true);
        }
        if !self.exclude_folders.is_empty() {
            opts = opts.exclude_folders(self.exclude_folders.clone());
        }
        if !self.exclude_snippets.is_empty() {
            opts = opts.exclude_snippets(self.exclude_snippets.clone());
        }
        if !self.exclude_devices.is_empty() {
            opts = opts.exclude_devices(self.exclude_devices.clone());
        }
        opts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_query_validates_bounds_and_merges_excludes() {
        let bad_limit = StrataListArgs {
            limit: Some("0".into()),
            ..Default::default()
        };
        assert!(ValidatedListQuery::parse(&bad_limit).is_err());

        let too_large = StrataListArgs {
            limit: Some("5001".into()),
            ..Default::default()
        };
        assert!(ValidatedListQuery::parse(&too_large).is_err());

        let ok = ValidatedListQuery::parse(&StrataListArgs {
            limit: Some("50".into()),
            offset: Some("10".into()),
            all: true,
            name: Some("web".into()),
            exact_match: true,
            exclude_folders: vec!["Shared,All".into()],
            exclude_snippets: vec!["predefined".into()],
            exclude_devices: vec![],
        })
        .unwrap();
        let sdk = ok.to_sdk_options(Some(Container::folder("Texas").unwrap()), None);
        assert_eq!(sdk.limit, Some(50));
        assert_eq!(sdk.offset, Some(10));
        assert!(sdk.exact_match);
        assert_eq!(sdk.exclude_folders, vec!["Shared", "All"]);
    }
}
