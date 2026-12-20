//! Shared `pretty`, `table`, and `json` renderers for Strata Cloud Manager resources.

use crate::error::{CliError, SecretSet};
use crate::output::{Format, Output, terminal_safe};
use crate::render::{pretty, table};
use serde::Serialize;
use serde_json::Value;

/// Column extractor for rendering Strata tables and pretty summaries.
pub struct Column {
    pub header: &'static str,
    pub field: &'static str,
}

impl Column {
    pub const fn new(header: &'static str, field: &'static str) -> Self {
        Self { header, field }
    }
}

/// Extract a human-readable string from a JSON object field (joining arrays with `, `).
pub fn field_text(value: &Value, field: &str) -> String {
    let mut current = value;
    for seg in field.split('.') {
        match current.get(seg) {
            Some(next) => current = next,
            None => return String::new(),
        }
    }
    match current {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => terminal_safe(s).into_owned(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::String(s) => terminal_safe(s).into_owned(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                other => terminal_safe(&other.to_string()).into_owned(),
            })
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(map) => {
            if map.len() == 1 {
                let (k, v) = map.iter().next().unwrap();
                match v {
                    Value::String(s) => format!("{k}: {}", terminal_safe(s)),
                    _ => format!("{k}: {}", terminal_safe(&v.to_string())),
                }
            } else {
                terminal_safe(&Value::Object(map.clone()).to_string()).into_owned()
            }
        }
    }
}

/// Render a list of Strata resources in `json`, `table`, or `pretty` format.
pub fn render_list<T: Serialize>(
    output: &mut Output,
    format: Format,
    title: &str,
    subtitle: &str,
    items: &[T],
    columns: &[Column],
) -> Result<(), CliError> {
    let values: Vec<Value> = items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize Strata list"))?;
    render_json_list(output, format, title, subtitle, &values, columns)
}

/// Render a list of already-serialized JSON Strata resources.
pub fn render_json_list(
    output: &mut Output,
    format: Format,
    title: &str,
    subtitle: &str,
    items: &[Value],
    columns: &[Column],
) -> Result<(), CliError> {
    match format {
        Format::Json => {
            output.json(items)?;
        }
        Format::Table => {
            let headers: Vec<&str> = columns.iter().map(|c| c.header).collect();
            let rows: Vec<Vec<String>> = items
                .iter()
                .map(|item| columns.iter().map(|c| field_text(item, c.field)).collect())
                .collect();
            output.data(&table::table(&headers, &rows));
        }
        Format::Pretty => {
            pretty::banner(output, title, Some(subtitle));
            if items.is_empty() {
                pretty::empty_list(output, "items");
            } else {
                let headers: Vec<&str> = columns.iter().map(|c| c.header).collect();
                let rows: Vec<Vec<String>> = items
                    .iter()
                    .map(|item| columns.iter().map(|c| field_text(item, c.field)).collect())
                    .collect();
                output.data(&table::table(&headers, &rows));
            }
        }
    }
    Ok(())
}

/// Render a single Strata resource in `json`, `table`, or `pretty` format.
pub fn render_item<T: Serialize>(
    output: &mut Output,
    format: Format,
    title: &str,
    subtitle: &str,
    item: &T,
) -> Result<(), CliError> {
    let value = serde_json::to_value(item)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize Strata item"))?;
    render_json_item(output, format, title, subtitle, &value)
}

/// Render a single JSON Strata resource.
pub fn render_json_item(
    output: &mut Output,
    format: Format,
    title: &str,
    subtitle: &str,
    value: &Value,
) -> Result<(), CliError> {
    match format {
        Format::Json => {
            output.json(value)?;
        }
        Format::Table => {
            let mut rows = Vec::new();
            if let Some(map) = value.as_object() {
                for (key, _) in map {
                    rows.push(vec![key.clone(), field_text(value, key)]);
                }
            } else {
                rows.push(vec![
                    "value".into(),
                    terminal_safe(&value.to_string()).into_owned(),
                ]);
            }
            output.data(&table::table(&["Field", "Value"], &rows));
        }
        Format::Pretty => {
            pretty::banner(output, title, Some(subtitle));
            if let Some(map) = value.as_object() {
                let entries: Vec<(String, String)> = map
                    .keys()
                    .map(|key| (key.clone(), field_text(value, key)))
                    .filter(|(_, val)| !val.is_empty())
                    .collect();
                let pairs: Vec<(&str, String)> = entries
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.clone()))
                    .collect();
                pretty::key_value(output, &pairs);
                output.data("\n");
            } else {
                output.data_line(&format!("  {}", terminal_safe(&value.to_string())));
            }
        }
    }
    Ok(())
}

/// Render a delete outcome (`json` prints `{ "deleted": true, "id": ..., "name": ... }`;
/// `pretty`/`table` prints a status line on stderr).
pub fn render_deleted(
    output: &mut Output,
    format: Format,
    resource: &str,
    id: &str,
    name: Option<&str>,
) {
    match format {
        Format::Json => {
            let payload = match name {
                Some(name) => serde_json::json!({
                    "deleted": true,
                    "resource": resource,
                    "id": id,
                    "name": name,
                }),
                None => serde_json::json!({
                    "deleted": true,
                    "resource": resource,
                    "id": id,
                }),
            };
            let _ = output.json(&payload);
        }
        Format::Pretty | Format::Table => {
            let label = match name {
                Some(name) => format!("Deleted {resource} '{}' ({id})", terminal_safe(name)),
                None => format!("Deleted {resource} ({id})"),
            };
            output.success(&label);
        }
    }
}

/// Whether `key` names a secret-bearing field: `api_key`, `secret`, `password`,
/// `token_secret`, `token_active`, or any `*_secret` / `*_password` key (never
/// `token_state`), compared case-insensitively.
fn is_secret_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower == "token_secret"
        || lower == "token_active"
        || lower == "secret"
        || lower == "password"
        || lower == "api_key"
        || (lower != "token_state" && (lower.ends_with("_secret") || lower.ends_with("_password")))
}

/// Register the value of every secret-bearing field (see [`is_secret_key`]) in `secrets`
/// and replace it with `"[REDACTED]"`, at any depth, before a response is rendered in
/// any format (ZTNA connector tokens, the Prisma Access egress IP notification API key).
pub fn redact_secret_fields(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::Object(map) => {
            for (key, entry) in map.iter_mut() {
                if is_secret_key(key) {
                    if let Value::String(text) = entry
                        && !text.is_empty()
                    {
                        secrets.add(text);
                        *text = "[REDACTED]".to_owned();
                    }
                } else {
                    redact_secret_fields(entry, secrets);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                redact_secret_fields(item, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Scrub every string in `value` against the invocation's [`SecretSet`], so printed server
/// text never carries a registered secret.
pub fn scrub_strings(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::String(text) => *text = secrets.scrub(text).to_owned(),
        Value::Array(items) => {
            for item in items {
                scrub_strings(item, secrets);
            }
        }
        Value::Object(map) => {
            for entry in map.values_mut() {
                scrub_strings(entry, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn secret_fields_are_registered_and_redacted_at_any_depth() {
        let secrets = SecretSet::default();
        let mut value = json!({
            "api_key": "egress-key-1",
            "token_state": "active",
            "nested": [{"bind_password": "pw-2", "name": "keep"}],
            "note": "carries egress-key-1 inline"
        });
        redact_secret_fields(&mut value, &secrets);
        scrub_strings(&mut value, &secrets);
        assert_eq!(value["api_key"], "[REDACTED]");
        assert_eq!(value["token_state"], "active");
        assert_eq!(value["nested"][0]["bind_password"], "[REDACTED]");
        assert_eq!(value["nested"][0]["name"], "keep");
        assert!(!value["note"].as_str().unwrap().contains("egress-key-1"));
    }
}
