//! Ad-hoc CLI input parsers for Strata Cloud Manager resources (`docs/STRATA_CLI_DESIGN.md`
//! §4.2, §4.3, §4.4): repeatable/comma lists, read-modify-write list edits, `k=v,...`
//! structured nested sub-objects, `--file` (JSON or YAML), `--set`/`--set-string`/`--clear`
//! overrides, and secret input channels.

use crate::commands::Invocation;
use crate::error::CliError;
use crate::input::{self, Terminals};
use crate::signals::Phase;
use crate::tenant::config::js_trim;
use serde_json::{Map, Value};
use std::path::Path;

/// Maximum input document size for `--file` and bulk `load` (8 MiB, matching SDK limits).
pub const MAX_DOCUMENT_BYTES: u64 = 8 * 1_048_576;

/// JSON object keys refused in dotted paths to prevent prototype-pollution patterns.
const UNSAFE_KEYS: [&str; 3] = ["__proto__", "constructor", "prototype"];

/// Split repeated flag values that may each be comma-separated (supporting `\,` escapes),
/// trimming whitespace and dropping empty segments.
pub fn parse_list(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for entry in raw {
        for item in split_unquoted(entry, ',') {
            let trimmed = js_trim(&item);
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
        }
    }
    out
}

/// Apply read-modify-write edits to a string list field (`--<field>`, `--add-<field>`,
/// `--remove-<field>`, `--clear-<field>`).
///
/// Rejects conflicting combinations locally (exit code `2`):
/// - `--clear-<field>` combined with replace, add, or remove
/// - replace combined with add or remove
pub fn apply_list_edits(
    current: &mut Vec<String>,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_name: &str,
) -> Result<bool, CliError> {
    let has_replace = !replace.is_empty();
    let has_inc = !add.is_empty() || !remove.is_empty();
    if clear && (has_replace || has_inc) {
        return Err(CliError::usage(format!(
            "--clear-{flag_name} cannot be combined with --{flag_name}, --add-{flag_name}, or --remove-{flag_name}"
        )));
    }
    if has_replace && has_inc {
        return Err(CliError::usage(format!(
            "--{flag_name} (replace) cannot be combined with --add-{flag_name} or --remove-{flag_name}"
        )));
    }
    if clear {
        current.clear();
        return Ok(true);
    }
    if has_replace {
        *current = parse_list(replace);
        return Ok(true);
    }
    if !has_inc {
        return Ok(false);
    }
    for item in parse_list(add) {
        if !current.contains(&item) {
            current.push(item);
        }
    }
    let removals = parse_list(remove);
    if !removals.is_empty() {
        current.retain(|existing| !removals.contains(existing));
    }
    Ok(true)
}

/// Apply read-modify-write list edits directly to a JSON object field.
pub fn apply_json_list_edits(
    obj: &mut Map<String, Value>,
    field: &str,
    replace: &[String],
    add: &[String],
    remove: &[String],
    clear: bool,
    flag_name: &str,
) -> Result<bool, CliError> {
    let mut current: Vec<String> = obj
        .get(field)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let changed = apply_list_edits(&mut current, replace, add, remove, clear, flag_name)?;
    if changed {
        if current.is_empty() && clear {
            obj.remove(field);
        } else {
            obj.insert(
                field.to_owned(),
                Value::Array(current.into_iter().map(Value::String).collect()),
            );
        }
    }
    Ok(changed)
}

/// Parse a structured nested sub-object flag value (`k=v,k2=v2` or inline JSON `{...}`).
///
/// Supports:
/// - Inline JSON objects when trimmed input starts with `{`
/// - `key=value` pairs separated by `,` (respecting `'...'`, `"..."`, `[...]`, `{...}`, and `\,`)
/// - Dotted keys (`nested.field=val`)
/// - Typed scalars (`true`, `false`, integers, JSON arrays/objects, otherwise string)
pub fn parse_kv_object(spec: &str, flag_name: &str) -> Result<Map<String, Value>, CliError> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(CliError::usage(format!(
            "Invalid {flag_name}: expected key=value pairs or a JSON object"
        )));
    }
    if trimmed.starts_with('{') {
        let value: Value = serde_json::from_str(trimmed).map_err(|_| {
            CliError::usage(format!(
                "Invalid {flag_name}: inline JSON must be a valid JSON object"
            ))
        })?;
        return match value {
            Value::Object(map) => {
                reject_unsafe_keys(&map, flag_name)?;
                Ok(map)
            }
            _ => Err(CliError::usage(format!(
                "Invalid {flag_name}: expected a JSON object"
            ))),
        };
    }

    let mut out = Map::new();
    for pair in split_unquoted(trimmed, ',') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        let Some((raw_key, raw_val)) = pair.split_once('=') else {
            return Err(CliError::usage(format!(
                "Invalid {flag_name}: each field must use key=value syntax"
            )));
        };
        let key = raw_key.trim();
        if key.is_empty() {
            return Err(CliError::usage(format!(
                "Invalid {flag_name}: empty key in key=value specification"
            )));
        }
        let val = parse_typed_scalar(raw_val.trim());
        set_dotted_path(&mut out, key, val, flag_name)?;
    }
    if out.is_empty() {
        return Err(CliError::usage(format!(
            "Invalid {flag_name}: expected at least one key=value pair"
        )));
    }
    Ok(out)
}

/// Apply repeatable `--set path=value`, `--set-string path=value`, and `--clear path`
/// overrides onto a mutable JSON object.
pub fn apply_overrides(
    target: &mut Map<String, Value>,
    sets: &[String],
    set_strings: &[String],
    clears: &[String],
) -> Result<(), CliError> {
    for raw in sets {
        let Some((path, value)) = raw.split_once('=') else {
            return Err(CliError::usage("Invalid --set: expected dotted.path=value"));
        };
        let path = path.trim();
        let parsed = parse_typed_scalar(value.trim());
        set_dotted_path(target, path, parsed, "--set")?;
    }
    for raw in set_strings {
        let Some((path, value)) = raw.split_once('=') else {
            return Err(CliError::usage(
                "Invalid --set-string: expected dotted.path=value",
            ));
        };
        let path = path.trim();
        set_dotted_path(
            target,
            path,
            Value::String(value.to_owned()),
            "--set-string",
        )?;
    }
    for path in clears {
        clear_dotted_path(target, path.trim(), "--clear")?;
    }
    Ok(())
}

/// Read a JSON or YAML document from `path` (or `-` for stdin), bounded by
/// [`MAX_DOCUMENT_BYTES`].
pub fn read_document(path: &str) -> Result<Value, CliError> {
    let text = if path == "-" {
        let bytes = input::read_waiting(
            crate::signals::installed().as_deref(),
            Phase::WaitingBody,
            MAX_DOCUMENT_BYTES + 1,
        )?
        .map_err(|_| CliError::operational("Cannot read stdin"))?;
        if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(CliError::operational(
                "Input on stdin exceeds maximum document size (8 MiB)",
            ));
        }
        String::from_utf8(bytes)
            .map_err(|_| CliError::usage("Input on stdin must be valid UTF-8"))?
    } else {
        crate::files::read_text(Path::new(path).as_os_str(), MAX_DOCUMENT_BYTES)?
    };
    parse_json_or_yaml(&text, path)
}

/// Parse a UTF-8 string as JSON (if it begins with `{` or `[`) or YAML (fallback).
pub fn parse_json_or_yaml(text: &str, source_label: &str) -> Result<Value, CliError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(CliError::usage(format!(
            "{source_label}: input document is empty"
        )));
    }
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && let Ok(value) = serde_json::from_str::<Value>(trimmed)
    {
        return Ok(value);
    }
    serde_saphyr::from_str::<Value>(trimmed).map_err(|_| {
        CliError::usage(format!(
            "{source_label}: input is neither valid JSON nor valid YAML"
        ))
    })
}

/// Read a `--file` base payload and require that it is a single JSON/YAML mapping object.
pub fn read_object_file(path: &str) -> Result<Map<String, Value>, CliError> {
    match read_document(path)? {
        Value::Object(map) => {
            reject_unsafe_keys(&map, "--file")?;
            Ok(map)
        }
        _ => Err(CliError::usage(format!(
            "{path}: --file must contain a JSON or YAML object"
        ))),
    }
}

/// Read a tenant-singleton `load` file: one JSON/YAML object, bare or nested under
/// `wrapper_key` (`{"<wrapper_key>": {...}}`). A list, a scalar, or a wrapper holding
/// anything but one object exits `2`.
pub fn read_singleton_file(path: &str, wrapper_key: &str) -> Result<Map<String, Value>, CliError> {
    let Value::Object(mut map) = read_document(path)? else {
        return Err(CliError::usage(format!(
            "{path}: expected one YAML/JSON object (a singleton file holds one object, not a list)"
        )));
    };
    if map.len() == 1 && map.contains_key(wrapper_key) {
        map = match map.remove(wrapper_key) {
            Some(Value::Object(inner)) => inner,
            _ => {
                return Err(CliError::usage(format!(
                    "{path}: '{wrapper_key}' must hold one object, not a list"
                )));
            }
        };
    }
    reject_unsafe_keys(&map, "--file")?;
    Ok(map)
}

/// Specification of a CLI secret input supporting all 4 modes of `docs/STRATA_CLI_DESIGN.md` §4.4:
/// `--<flag>-stdin`, `--<flag>-file <path>`, hidden TTY prompt (when `required`), or plaintext
/// `--<flag> <value>` (emits a stderr warning). Always registers resolved secrets in `SecretSet`.
pub struct SecretInput<'a> {
    /// Human-readable label for interactive prompts (e.g. `"Pre-shared key"`).
    pub label: &'a str,
    /// Flag stem without leading dashes (e.g. `"bind-password"` or `"pre-shared-key"`).
    pub flag: &'a str,
    /// Optional plaintext argv value (`--<flag> <value>`).
    pub argv: Option<&'a str>,
    /// Whether `--<flag>-stdin` was set.
    pub from_stdin: bool,
    /// Optional path passed via `--<flag>-file <path>`.
    pub from_file: Option<&'a str>,
    /// Whether the secret is required (prompts on TTY if omitted, fails with exit 2 otherwise).
    pub required: bool,
}

/// Validate mutual exclusion of a secret's input flags locally during planning (exit code 2).
pub fn validate_secret_flags(spec: &SecretInput<'_>) -> Result<(), CliError> {
    let sources = usize::from(spec.argv.is_some())
        + usize::from(spec.from_stdin)
        + usize::from(spec.from_file.is_some());
    if sources > 1 {
        return Err(CliError::usage(format!(
            "--{f}, --{f}-stdin, and --{f}-file are mutually exclusive",
            f = spec.flag
        )));
    }
    if let Some(value) = spec.argv
        && (js_trim(value).is_empty() || value.chars().any(char::is_control))
    {
        return Err(CliError::usage(format!(
            "Invalid --{}: secret must be non-empty without control characters",
            spec.flag
        )));
    }
    if spec.from_stdin && Terminals::detect().stdin {
        return Err(CliError::usage(format!(
            "--{}-stdin requires piped input",
            spec.flag
        )));
    }
    if spec.required && sources == 0 && !Terminals::detect().interactive() {
        return Err(CliError::usage(format!(
            "--{f} is required in non-interactive mode (prefer --{f}-stdin or --{f}-file <path>)",
            f = spec.flag
        )));
    }
    Ok(())
}

/// Resolve a secret from argv / stdin / file / interactive hidden prompt and register it in
/// `invocation.secrets` so debug logs, error diagnostics, and output never leak it.
pub fn resolve_secret(
    spec: &SecretInput<'_>,
    invocation: &mut Invocation,
) -> Result<Option<String>, CliError> {
    validate_secret_flags(spec)?;
    let value = if let Some(raw) = spec.argv {
        invocation.output.warning(&format!(
            "Passing --{f} on the command line exposes secrets in process lists; prefer --{f}-stdin or --{f}-file <path>",
            f = spec.flag
        ));
        Some(raw.to_owned())
    } else if spec.from_stdin {
        let raw = input::read_piped_stdin(&invocation.output)?;
        Some(raw)
    } else if let Some(path) = spec.from_file {
        let text = crate::files::read_text(Path::new(path).as_os_str(), 65_536)?;
        let trimmed = text.trim_end_matches(['\r', '\n']);
        if js_trim(trimmed).is_empty() || trimmed.chars().any(char::is_control) {
            return Err(CliError::usage(format!(
                "Invalid --{}-file: file must contain one non-empty secret line",
                spec.flag
            )));
        }
        Some(trimmed.to_owned())
    } else if spec.required {
        let entered = crate::commands::prompt_hidden(invocation, spec.label)?;
        if js_trim(&entered).is_empty() || entered.chars().any(char::is_control) {
            return Err(CliError::usage(format!(
                "Invalid --{}: secret must be non-empty without control characters",
                spec.flag
            )));
        }
        Some(entered)
    } else {
        None
    };

    if let Some(ref secret) = value {
        invocation.secrets.add(secret);
    }
    Ok(value)
}

/// Parse a scalar value as JSON if it represents a boolean, null, integer, float, array,
/// or object; otherwise return a string (stripping balanced outer quotes if present).
pub fn parse_typed_scalar(raw: &str) -> Value {
    if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        return Value::String(raw[1..raw.len() - 1].to_owned());
    }
    match raw {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "null" => Value::Null,
        _ => {
            if let Ok(n) = raw.parse::<i64>() {
                return Value::Number(n.into());
            }
            if ((raw.starts_with('[') && raw.ends_with(']'))
                || (raw.starts_with('{') && raw.ends_with('}')))
                && let Ok(v) = serde_json::from_str::<Value>(raw)
            {
                return v;
            }
            Value::String(raw.to_owned())
        }
    }
}

fn split_unquoted(input: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut depth: usize = 0;
    let mut escaped = false;
    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            current.push(ch);
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '[' | '{' => {
                depth += 1;
                current.push(ch);
            }
            ']' | '}' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            c if c == sep && depth == 0 => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if escaped {
        current.push('\\');
    }
    parts.push(current);
    parts
}

fn validate_path_segments<'a>(path: &'a str, flag: &str) -> Result<Vec<&'a str>, CliError> {
    if path.is_empty() {
        return Err(CliError::usage(format!("Invalid {flag}: path is empty")));
    }
    let segments: Vec<&str> = path.split('.').collect();
    for seg in &segments {
        if seg.is_empty() || UNSAFE_KEYS.contains(seg) {
            return Err(CliError::usage(format!(
                "Invalid {flag}: disallowed path segment in '{path}'"
            )));
        }
    }
    Ok(segments)
}

fn set_dotted_path(
    root: &mut Map<String, Value>,
    path: &str,
    value: Value,
    flag: &str,
) -> Result<(), CliError> {
    let segments = validate_path_segments(path, flag)?;
    let mut current = root;
    for seg in &segments[..segments.len() - 1] {
        let entry = current
            .entry((*seg).to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        current = entry
            .as_object_mut()
            .expect("inserted or replaced with object");
    }
    current.insert(segments[segments.len() - 1].to_owned(), value);
    Ok(())
}

fn clear_dotted_path(
    root: &mut Map<String, Value>,
    path: &str,
    flag: &str,
) -> Result<(), CliError> {
    let segments = validate_path_segments(path, flag)?;
    let mut current = root;
    for seg in &segments[..segments.len() - 1] {
        let Some(Value::Object(next)) = current.get_mut(*seg) else {
            return Ok(());
        };
        current = next;
    }
    current.remove(segments[segments.len() - 1]);
    Ok(())
}

fn reject_unsafe_keys(map: &Map<String, Value>, flag: &str) -> Result<(), CliError> {
    for (key, value) in map {
        if UNSAFE_KEYS.contains(&key.as_str()) {
            return Err(CliError::usage(format!(
                "Invalid {flag}: disallowed object key '{key}'"
            )));
        }
        if let Value::Object(nested) = value {
            reject_unsafe_keys(nested, flag)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_singleton_file_is_one_object_bare_or_under_its_wrapper() {
        let dir = crate::test_support::TempDir::new("singleton");
        let write = |name: &str, body: &str| {
            let path = dir.join(name);
            std::fs::write(&path, body).unwrap();
            path.to_str().unwrap().to_owned()
        };
        let bare = write("bare.yaml", "region: []\n");
        let wrapped = write("wrapped.json", r#"{"w": {"region": []}}"#);
        let with_sibling = write("sibling.json", r#"{"w": {"a": 1}, "b": 2}"#);
        let list = write("list.json", r#"[{"region": []}]"#);
        let wrapped_list = write("wrapped-list.json", r#"{"w": [{"region": []}]}"#);
        let unsafe_key = write("unsafe.json", r#"{"w": {"__proto__": {}}}"#);
        assert_eq!(
            Value::Object(read_singleton_file(&bare, "w").unwrap()),
            json!({"region": []})
        );
        assert_eq!(
            Value::Object(read_singleton_file(&wrapped, "w").unwrap()),
            json!({"region": []})
        );
        // A wrapper key next to other keys is a field like any other.
        assert_eq!(
            Value::Object(read_singleton_file(&with_sibling, "w").unwrap()),
            json!({"w": {"a": 1}, "b": 2})
        );
        for path in [&list, &wrapped_list, &unsafe_key] {
            assert!(
                matches!(read_singleton_file(path, "w"), Err(CliError::Usage(_))),
                "{path}"
            );
        }
    }

    #[test]
    fn parse_list_merges_repeated_and_comma_values() {
        let raw = vec![
            "web-01, web-02".into(),
            "web-03".into(),
            r"a\,b, c".into(),
            " , ".into(),
        ];
        assert_eq!(
            parse_list(&raw),
            vec!["web-01", "web-02", "web-03", "a,b", "c"]
        );
    }

    #[test]
    fn list_edits_support_replace_incremental_clear_and_reject_conflicts() {
        let mut items = vec!["a".into(), "b".into()];
        assert!(
            apply_list_edits(
                &mut items,
                &[],
                &["c,b".into()],
                &["a".into()],
                false,
                "member"
            )
            .unwrap()
        );
        assert_eq!(items, vec!["b", "c"]);

        assert!(apply_list_edits(&mut items, &["x,y".into()], &[], &[], false, "member").unwrap());
        assert_eq!(items, vec!["x", "y"]);

        assert!(apply_list_edits(&mut items, &[], &[], &[], true, "member").unwrap());
        assert!(items.is_empty());

        assert!(
            apply_list_edits(
                &mut items,
                &["x".into()],
                &["y".into()],
                &[],
                false,
                "member"
            )
            .is_err()
        );
        assert!(apply_list_edits(&mut items, &[], &["y".into()], &[], true, "member").is_err());
    }

    #[test]
    fn kv_object_parses_structured_specs_and_inline_json() {
        let parsed = parse_kv_object(
            "name=siem1,server=10.1.5.10,port=514,ssl=true,nested.mode=strict",
            "--server",
        )
        .unwrap();
        assert_eq!(
            Value::Object(parsed),
            json!({
                "name": "siem1",
                "server": "10.1.5.10",
                "port": 514,
                "ssl": true,
                "nested": {"mode": "strict"}
            })
        );

        let inline = parse_kv_object(r#"{"name":"s1","port":6514}"#, "--server").unwrap();
        assert_eq!(Value::Object(inline), json!({"name": "s1", "port": 6514}));

        assert!(parse_kv_object("not-a-pair", "--server").is_err());
        assert!(parse_kv_object("__proto__=1", "--server").is_err());
    }

    #[test]
    fn overrides_apply_set_set_string_and_clear() {
        let mut obj = Map::new();
        obj.insert("keep".into(), json!("yes"));
        obj.insert("drop_me".into(), json!(123));
        apply_overrides(
            &mut obj,
            &["port=443".into(), "nested.enabled=true".into()],
            &["code=007".into()],
            &["drop_me".into()],
        )
        .unwrap();
        assert_eq!(
            Value::Object(obj),
            json!({
                "keep": "yes",
                "port": 443,
                "nested": {"enabled": true},
                "code": "007"
            })
        );
    }

    #[test]
    fn json_and_yaml_documents_both_parse() {
        let yaml = "addresses:\n  - name: web-01\n    ip_netmask: 10.0.0.1/32\n";
        let doc = parse_json_or_yaml(yaml, "test.yaml").unwrap();
        assert_eq!(doc["addresses"][0]["name"], "web-01");

        let json_doc = parse_json_or_yaml(r#"{"name":"web-02"}"#, "test.json").unwrap();
        assert_eq!(json_doc["name"], "web-02");
    }
}
