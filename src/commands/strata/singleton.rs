//! Shared `backup` / `load` support for the Prisma Access tenant singletons
//! (`deployment shared-infrastructure-settings`, `mobile-agent locations`; Forgejo #11,
//! `docs/STRATA_CLI_DESIGN.md` §4.1).
//!
//! A singleton backup is one object (no wrapper, no list), so a backup file is also a valid
//! `update --file`, `load --file` and `workflows strata-deploy` file. A `load` reads the
//! live settings, diffs the file against them and sends at most one non-replayable `PUT`,
//! none when nothing differs. `--dry-run` reads but never writes and prints the drift as
//! `{"dryRun": true, "resource", "changed", "request"}`.

use crate::cli::StrataBackupArgs;
use crate::commands::Invocation;
use crate::error::CliError;
use crate::output::{Format, terminal_safe};
use crate::strata::bulk::{BulkFormat, serialize_document, write_backup};
use crate::strata::render::{render_json_item, scrub_strings};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The outcome of one singleton `load`.
pub struct SingletonLoad {
    /// The fields whose value the file changes, sorted.
    pub changed: Vec<String>,
    /// The body a `PUT` sends (or would send under `--dry-run`).
    pub request: Map<String, Value>,
    /// The printable answer of the `PUT`, when one was sent.
    pub answer: Option<Value>,
}

impl SingletonLoad {
    /// Whether a `PUT` was sent.
    pub fn updated(&self) -> bool {
        self.answer.is_some()
    }
}

/// The keys whose value differs between `before` and `after`, sorted.
pub fn changed_fields(before: &Map<String, Value>, after: &Map<String, Value>) -> Vec<String> {
    let keys: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    keys.into_iter()
        .filter(|key| before.get(*key) != after.get(*key))
        .cloned()
        .collect()
}

/// Write a singleton backup to `--file` (refusing an existing file unless `--force`) or to
/// stdout. A file keeps the values as read, since they are needed to restore; a backup
/// printed to stdout is scrubbed against the invocation's `SecretSet` first.
pub fn write_singleton_backup(
    invocation: &mut Invocation,
    mut document: Value,
    resource: &str,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    if args.file.is_none() {
        scrub_strings(&mut document, &invocation.secrets);
    }
    let text = serialize_document(&document, format)?;
    write_backup(
        &text,
        args.file.as_deref(),
        args.force,
        &mut invocation.output,
    )?;
    if let Some(ref path) = args.file {
        invocation
            .output
            .success(&format!("Backed up {resource} to {}", terminal_safe(path)));
    }
    Ok(())
}

/// Print a singleton `load` result. `--dry-run`: `{"dryRun": true, "resource", "changed",
/// "request"}`. Otherwise `{"dryRun": false, "resource", "changed", "updated"}`, plus the
/// `settings` the service answered when a `PUT` was sent. Every string is scrubbed.
pub fn render_load(
    invocation: &mut Invocation,
    format: Format,
    title: &str,
    resource: &str,
    dry_run: bool,
    outcome: SingletonLoad,
) -> Result<(), CliError> {
    let updated = outcome.updated();
    let (mut report, title, subtitle) = if dry_run {
        (
            json!({
                "dryRun": true,
                "resource": resource,
                "changed": outcome.changed,
                "request": Value::Object(outcome.request),
            }),
            format!("{title} load (dry run)"),
            "nothing was sent",
        )
    } else {
        let mut report = json!({
            "dryRun": false,
            "resource": resource,
            "changed": outcome.changed,
            "updated": updated,
        });
        if let Some(answer) = outcome.answer {
            report["settings"] = answer;
        }
        (
            report,
            format!("{title} load"),
            if updated {
                "updated"
            } else {
                "already up to date; nothing was sent"
            },
        )
    };
    scrub_strings(&mut report, &invocation.secrets);
    render_json_item(&mut invocation.output, format, &title, subtitle, &report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_fields_are_the_sorted_union_of_differing_keys() {
        let before = json!({"a": 1, "b": [1], "c": "x"});
        let after = json!({"a": 1, "b": [2], "d": null});
        assert_eq!(
            changed_fields(before.as_object().unwrap(), after.as_object().unwrap()),
            ["b", "c", "d"]
        );
    }

    #[test]
    fn a_yaml_backup_escapes_control_characters() {
        let text =
            serialize_document(&json!({"url": "https://x/\u{1b}[31m"}), BulkFormat::Yaml).unwrap();
        assert!(!text.contains('\u{1b}'), "{text}");
        let parsed = crate::strata::input::parse_json_or_yaml(&text, "roundtrip").unwrap();
        assert_eq!(parsed["url"], "https://x/\u{1b}[31m");
    }
}
