//! Declarative bulk `backup` and `load` support for Strata Cloud Manager resources
//! (`docs/STRATA_CLI_DESIGN.md` §4.5): YAML & JSON (`pan-scm-cli` compatible), `--dry-run`,
//! and fail-closed `--on-conflict error` default (`skip` | `update` opt-in).

use crate::error::CliError;
use crate::output::{Format, Output, terminal_safe};
use crate::render::{pretty, table};
use crate::strata::input::read_document;
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::Path;

/// Serialization format for `backup` output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkFormat {
    Yaml,
    Json,
}

impl BulkFormat {
    /// Parse an explicit `--format <yaml|json>` value, or infer from `--file` extension
    /// (defaulting to YAML).
    pub fn resolve(explicit: Option<&str>, file_path: Option<&str>) -> Result<Self, CliError> {
        if let Some(raw) = explicit {
            return match raw.to_ascii_lowercase().as_str() {
                "yaml" | "yml" => Ok(Self::Yaml),
                "json" => Ok(Self::Json),
                _ => Err(CliError::usage(format!(
                    "Invalid --format '{raw}'. Expected: yaml, json"
                ))),
            };
        }
        if let Some(path) = file_path {
            let lower = path.to_ascii_lowercase();
            if lower.ends_with(".json") {
                return Ok(Self::Json);
            }
            if lower.ends_with(".yaml") || lower.ends_with(".yml") {
                return Ok(Self::Yaml);
            }
        }
        Ok(Self::Yaml)
    }
}

/// Conflict-handling strategy for `load` (`--on-conflict <error|skip|update>`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnConflict {
    /// Fail closed on the first existing resource (default).
    #[default]
    Error,
    /// Skip resources that already exist by name.
    Skip,
    /// Update existing resources in place.
    Update,
}

impl OnConflict {
    pub fn parse(raw: Option<&str>) -> Result<Self, CliError> {
        match raw.map(str::to_ascii_lowercase).as_deref() {
            None | Some("error") => Ok(Self::Error),
            Some("skip") => Ok(Self::Skip),
            Some("update") => Ok(Self::Update),
            Some(other) => Err(CliError::usage(format!(
                "Invalid --on-conflict '{other}'. Expected: error, skip, update"
            ))),
        }
    }
}

/// Serialize backup items into YAML (`pan-scm-cli` wrapper `{ "<wrapper_key>": [...] }`) or
/// pretty-printed JSON.
pub fn serialize_backup(
    items: &[Value],
    wrapper_key: &str,
    format: BulkFormat,
) -> Result<String, CliError> {
    let mut root = Map::new();
    root.insert(wrapper_key.to_owned(), Value::Array(items.to_vec()));
    serialize_document(&Value::Object(root), format)
}

/// Serialize one backup document (a wrapped collection, or a tenant singleton's single
/// object) as YAML or pretty-printed JSON, newline-terminated.
pub fn serialize_document(document: &Value, format: BulkFormat) -> Result<String, CliError> {
    match format {
        BulkFormat::Yaml => {
            let mut text = serde_saphyr::to_string(document).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Backup could not be serialized to YAML")
            })?;
            if !text.ends_with('\n') {
                text.push('\n');
            }
            Ok(text)
        }
        BulkFormat::Json => {
            let mut text = serde_json::to_string_pretty(document).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Backup could not be serialized to JSON")
            })?;
            text.push('\n');
            Ok(text)
        }
    }
}

/// Write backup content to `--file` (creating a new file without overwriting unless `--force`)
/// or to stdout when `file_path` is `None`.
pub fn write_backup(
    content: &str,
    file_path: Option<&str>,
    force: bool,
    output: &mut Output,
) -> Result<(), CliError> {
    let Some(path) = file_path else {
        output.data(content);
        return Ok(());
    };
    let target = Path::new(path);
    if force {
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty())
            && !parent.is_dir()
        {
            return Err(CliError::operational(format!(
                "Cannot write {}; check that its directory exists and is writable",
                crate::files::shown(target.as_os_str())
            )));
        }
        std::fs::write(target, content.as_bytes()).map_err(|_| {
            CliError::operational(format!(
                "Cannot write {}; check that its directory exists and is writable",
                crate::files::shown(target.as_os_str())
            ))
        })?;
    } else {
        crate::files::write_new(target.as_os_str(), content.as_bytes())?;
    }
    Ok(())
}

/// Parse a YAML or JSON `load` document into resource payload objects.
///
/// Accepts both `pan-scm-cli` wrapper objects (`{ "<wrapper_key>": [...] }` or `{ "data": [...] }`)
/// and bare arrays (`[...]`).
pub fn parse_load_items(
    path: &str,
    wrapper_key: &str,
) -> Result<Vec<Map<String, Value>>, CliError> {
    let doc = read_document(path)?;
    let array = match doc {
        Value::Array(items) => items,
        Value::Object(mut map) => {
            if let Some(Value::Array(items)) = map.remove(wrapper_key) {
                items
            } else if let Some(Value::Array(items)) = map.remove("data") {
                items
            } else {
                return Err(CliError::usage(format!(
                    "{path}: expected a YAML/JSON array or an object with a '{wrapper_key}' array"
                )));
            }
        }
        _ => {
            return Err(CliError::usage(format!(
                "{path}: expected a YAML/JSON array or '{wrapper_key}' object"
            )));
        }
    };
    let mut objects = Vec::with_capacity(array.len());
    for (idx, item) in array.into_iter().enumerate() {
        match item {
            Value::Object(map) => objects.push(map),
            _ => {
                return Err(CliError::usage(format!(
                    "{path}: item #{idx} must be an object"
                )));
            }
        }
    }
    Ok(objects)
}

/// Action taken (or planned under `--dry-run`) for one item during `load`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoadAction {
    Created,
    Updated,
    Skipped,
    WouldCreate,
    WouldUpdate,
    WouldSkip,
}

impl LoadAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Updated => "updated",
            Self::Skipped => "skipped",
            Self::WouldCreate => "would-create",
            Self::WouldUpdate => "would-update",
            Self::WouldSkip => "would-skip",
        }
    }
}

/// One item in a [`LoadReport`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LoadItemResult {
    pub name: String,
    pub action: LoadAction,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// Structured result of a Strata `load` command.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadReport {
    pub resource: String,
    pub dry_run: bool,
    pub created: usize,
    pub updated: usize,
    pub skipped: usize,
    pub items: Vec<LoadItemResult>,
}

impl LoadReport {
    pub fn new(resource: impl Into<String>, dry_run: bool) -> Self {
        Self {
            resource: resource.into(),
            dry_run,
            created: 0,
            updated: 0,
            skipped: 0,
            items: Vec::new(),
        }
    }

    pub fn record(&mut self, name: String, action: LoadAction, id: Option<String>) {
        match action {
            LoadAction::Created | LoadAction::WouldCreate => self.created += 1,
            LoadAction::Updated | LoadAction::WouldUpdate => self.updated += 1,
            LoadAction::Skipped | LoadAction::WouldSkip => self.skipped += 1,
        }
        self.items.push(LoadItemResult { name, action, id });
    }

    /// Render the load report according to `format`.
    pub fn render(&self, output: &mut Output, format: Format) -> Result<(), CliError> {
        match format {
            Format::Json => {
                output.json(self)?;
            }
            Format::Table => {
                let rows: Vec<Vec<String>> = self
                    .items
                    .iter()
                    .map(|item| {
                        vec![
                            terminal_safe(&item.name).into_owned(),
                            item.action.as_str().to_owned(),
                            item.id
                                .as_deref()
                                .map(|id| terminal_safe(id).into_owned())
                                .unwrap_or_default(),
                        ]
                    })
                    .collect();
                output.data(&table::table(&["Name", "Action", "ID"], &rows));
            }
            Format::Pretty => {
                let title = if self.dry_run {
                    format!("Strata {} load (dry-run)", self.resource)
                } else {
                    format!("Strata {} load", self.resource)
                };
                let subtitle = format!(
                    "{} created, {} updated, {} skipped",
                    self.created, self.updated, self.skipped
                );
                pretty::banner(output, &title, Some(&subtitle));
                for item in &self.items {
                    let bullet = match item.action {
                        LoadAction::Created | LoadAction::Updated => pretty::Bullet::Pass,
                        LoadAction::Skipped => pretty::Bullet::Skip,
                        LoadAction::WouldCreate
                        | LoadAction::WouldUpdate
                        | LoadAction::WouldSkip => pretty::Bullet::Warn,
                    };
                    let detail = match &item.id {
                        Some(id) => format!(
                            "{} — {} ({id})",
                            terminal_safe(&item.name),
                            item.action.as_str()
                        ),
                        None => format!("{} — {}", terminal_safe(&item.name), item.action.as_str()),
                    };
                    pretty::bullet(output, &detail, bullet);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn format_and_conflict_parsing_follow_defaults() {
        assert_eq!(BulkFormat::resolve(None, None).unwrap(), BulkFormat::Yaml);
        assert_eq!(
            BulkFormat::resolve(None, Some("export.json")).unwrap(),
            BulkFormat::Json
        );
        assert_eq!(
            BulkFormat::resolve(Some("yaml"), Some("export.json")).unwrap(),
            BulkFormat::Yaml
        );
        assert!(BulkFormat::resolve(Some("xml"), None).is_err());

        assert_eq!(OnConflict::parse(None).unwrap(), OnConflict::Error);
        assert_eq!(OnConflict::parse(Some("skip")).unwrap(), OnConflict::Skip);
        assert_eq!(
            OnConflict::parse(Some("update")).unwrap(),
            OnConflict::Update
        );
        assert!(OnConflict::parse(Some("overwrite")).is_err());
    }

    #[test]
    fn yaml_and_json_backup_roundtrip_via_load_parser() {
        let items = vec![
            json!({"name": "web-01", "ip_netmask": "10.0.0.1/32"}),
            json!({"name": "web-02", "fqdn": "example.com"}),
        ];
        for format in [BulkFormat::Yaml, BulkFormat::Json] {
            let text = serialize_backup(&items, "addresses", format).unwrap();
            let parsed = crate::strata::input::parse_json_or_yaml(&text, "roundtrip").unwrap();
            assert_eq!(parsed["addresses"][0]["name"], "web-01");
            assert_eq!(parsed["addresses"][1]["fqdn"], "example.com");
        }
    }
}
