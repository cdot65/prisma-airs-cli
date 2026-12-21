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
        Value::Object(map) => match map.iter().next() {
            Some((k, v)) if map.len() == 1 => match v {
                Value::String(s) => format!("{k}: {}", terminal_safe(s)),
                _ => format!("{k}: {}", terminal_safe(&v.to_string())),
            },
            _ => terminal_safe(&Value::Object(map.clone()).to_string()).into_owned(),
        },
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
///
/// The userinfo of every URL embedded in a string (`scheme://user:pass@host...` or
/// `scheme://user@host...`) is replaced by `[REDACTED]` (`https://[REDACTED]@host/path`)
/// and registered in `secrets`, with its password, first for the whole document, so a
/// copy of it in any other string (or later output) is scrubbed too. A userinfo or password
/// shorter than [`MIN_REGISTERED`] bytes, or one holding `[REDACTED]`, is still replaced
/// but not registered: such a form would withhold every printed string that contains it.
pub fn scrub_strings(value: &mut Value, secrets: &SecretSet) {
    register_url_userinfo(value, secrets);
    scrub_registered(value, secrets);
}

fn scrub_registered(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::String(text) => {
            let redacted = redact_url_userinfo(text);
            *text = secrets.scrub(&redacted).to_owned();
        }
        Value::Array(items) => {
            for item in items {
                scrub_registered(item, secrets);
            }
        }
        Value::Object(map) => {
            for entry in map.values_mut() {
                scrub_registered(entry, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The placeholder that replaces URL userinfo.
const REDACTED: &str = "[REDACTED]";

/// The shortest URL userinfo or password registered as a secret (the `SecretSet`
/// fragment rule's floor).
const MIN_REGISTERED: usize = 4;

/// Register the userinfo of every URL in `value`'s strings, and its password, in `secrets`.
fn register_url_userinfo(value: &Value, secrets: &SecretSet) {
    match value {
        Value::String(text) => {
            for span in url_userinfo_spans(text) {
                let userinfo = &text[span];
                let password = userinfo.split_once(':').map(|(_, password)| password);
                for form in std::iter::once(userinfo).chain(password) {
                    if form.len() >= MIN_REGISTERED && !form.contains(REDACTED) {
                        secrets.add(form);
                    }
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                register_url_userinfo(item, secrets);
            }
        }
        Value::Object(map) => {
            for entry in map.values() {
                register_url_userinfo(entry, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// `text` with the userinfo of every embedded URL replaced by [`REDACTED`].
fn redact_url_userinfo(text: &str) -> std::borrow::Cow<'_, str> {
    let spans = url_userinfo_spans(text);
    if spans.is_empty() {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut kept = 0;
    for span in spans {
        out.push_str(&text[kept..span.start]);
        out.push_str(REDACTED);
        kept = span.end;
    }
    out.push_str(&text[kept..]);
    std::borrow::Cow::Owned(out)
}

/// The byte ranges of the non-empty userinfo of every `scheme://userinfo@host` URL in
/// `text`. The scheme is the run of RFC 3986 scheme characters (letters, digits, `+`, `-`,
/// `.`) before `://`, which must hold a letter. The authority ends at `/`, `?`, `#`,
/// whitespace or a character that is never part of one (`"`, `<`, `>`, `` ` ``, `{`, `}`,
/// `|`, `\`, `^`), and the userinfo ends at its last `@`, so an `@` in a path, query or
/// fragment, or in a plain email address, is never taken for one.
fn url_userinfo_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("://") {
        let marker = from + found;
        let start = marker + "://".len();
        let run_start = text[..marker]
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            .last()
            .map_or(marker, |(index, _)| index);
        let has_scheme = text[run_start..marker].contains(|c: char| c.is_ascii_alphabetic());
        let end = text[start..]
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '/' | '?' | '#' | '"' | '<' | '>' | '`' | '{' | '}' | '|' | '\\' | '^'
                    )
            })
            .map_or(text.len(), |offset| start + offset);
        if has_scheme
            && let Some(at) = text[start..end].rfind('@')
            && at > 0
        {
            spans.push(start..start + at);
        }
        from = end.max(start);
    }
    spans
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

    fn scrubbed(text: &str, secrets: &SecretSet) -> String {
        let mut value = json!(text);
        scrub_strings(&mut value, secrets);
        value.as_str().unwrap().to_owned()
    }

    #[test]
    fn url_userinfo_is_redacted_and_registered() {
        let secrets = SecretSet::default();
        assert_eq!(
            scrubbed("https://user:pa55@hooks.example.com/x", &secrets),
            "https://[REDACTED]@hooks.example.com/x"
        );
        // Both the userinfo and its password are scrubbed elsewhere from now on.
        assert!(secrets.taints("user:pa55"));
        assert!(secrets.taints("pa55"));
        assert_eq!(scrubbed("password pa55 in a note", &secrets), "[withheld]");

        let secrets = SecretSet::default();
        assert_eq!(
            scrubbed(
                "https://ghp-FAKE-TOKEN-1234@git.example.com/org/repo",
                &secrets
            ),
            "https://[REDACTED]@git.example.com/org/repo"
        );
        assert!(secrets.taints("ghp-FAKE-TOKEN-1234"));
    }

    #[test]
    fn url_userinfo_redaction_handles_several_and_embedded_urls() {
        let secrets = SecretSet::default();
        assert_eq!(
            scrubbed(
                "primary https://a:FAKE-PW-1@h1.example.com/x, backup ftp://c:FAKE-PW-2@h2.example.com",
                &secrets
            ),
            "primary https://[REDACTED]@h1.example.com/x, backup ftp://[REDACTED]@h2.example.com"
        );
        // The last `@` of the authority ends the userinfo, query and fragment are not
        // part of it, and an IP literal host is kept.
        for (text, expected) in [
            (
                "https://u:FAKE@PW@host.example.com/p?q=1",
                "https://[REDACTED]@host.example.com/p?q=1",
            ),
            (
                "http://u:FAKE-PW-3@[::1]:8080/",
                "http://[REDACTED]@[::1]:8080/",
            ),
            (
                "svn+ssh://u:FAKE-PW-4@host.example.com?a#b",
                "svn+ssh://[REDACTED]@host.example.com?a#b",
            ),
            (
                "(see \"https://u:FAKE-PW-5@h.example.com\")",
                "(see \"https://[REDACTED]@h.example.com\")",
            ),
        ] {
            assert_eq!(scrubbed(text, &secrets), expected, "{text}");
        }
    }

    #[test]
    fn strings_without_url_userinfo_are_unchanged() {
        let secrets = SecretSet::default();
        for text in [
            "ops@example.com",
            "https://host.example.com/a@b",
            "https://host.example.com/?u=a@b",
            "https://host.example.com?u=a@b",
            "https://host.example.com#a@b",
            "https://host.example.com:8443/path",
            "mailto:ops@example.com",
            "urn:example:ops@example.com",
            "://u:p@host",
            "https://@host.example.com/",
            "file:///tmp/a@b",
            "write to ops@example.com or https://host.example.com/x",
            "plain text",
        ] {
            assert_eq!(scrubbed(text, &secrets), text);
        }
        assert!(secrets.snapshot().is_empty(), "nothing was registered");
    }

    #[test]
    fn already_redacted_userinfo_is_left_alone_and_never_registered() {
        let secrets = SecretSet::default();
        let mut value = json!({
            "url": "https://[REDACTED]@hooks.example.com/x",
            "api_key": "[REDACTED]"
        });
        scrub_strings(&mut value, &secrets);
        assert_eq!(value["url"], "https://[REDACTED]@hooks.example.com/x");
        assert_eq!(value["api_key"], "[REDACTED]");
        assert!(secrets.snapshot().is_empty());

        // A userinfo holding the placeholder is replaced but never registered either.
        let mut value = json!({
            "url": "https://svc:[REDACTED]@hooks.example.com/x",
            "api_key": "[REDACTED]"
        });
        scrub_strings(&mut value, &secrets);
        assert_eq!(value["url"], "https://[REDACTED]@hooks.example.com/x");
        assert_eq!(value["api_key"], "[REDACTED]");
        assert!(secrets.snapshot().is_empty());
    }

    #[test]
    fn short_url_userinfo_is_replaced_but_not_registered() {
        let secrets = SecretSet::default();
        assert_eq!(
            scrubbed("ssh://git@github.example.com/org/repo", &secrets),
            "ssh://[REDACTED]@github.example.com/org/repo"
        );
        assert_eq!(
            scrubbed("https://u:x@hooks.example.com/x", &secrets),
            "https://[REDACTED]@hooks.example.com/x"
        );
        // `u:x` is under the floor: registering it (or `git`, `x`) would withhold every
        // string that contains it.
        assert!(secrets.snapshot().is_empty());
        assert_eq!(scrubbed("digital git x", &secrets), "digital git x");
    }

    #[test]
    fn url_userinfo_is_scrubbed_from_every_string_of_the_document() {
        // The password appears in a string that is visited before the URL.
        let secrets = SecretSet::default();
        let mut value = json!({
            "a_note": "rotated FAKE-PW-6 yesterday",
            "nested": [{"z_url": "https://svc:FAKE-PW-6@hooks.example.com/x"}]
        });
        scrub_strings(&mut value, &secrets);
        assert_eq!(value["a_note"], "[withheld]");
        assert_eq!(
            value["nested"][0]["z_url"],
            "https://[REDACTED]@hooks.example.com/x"
        );
    }
}
