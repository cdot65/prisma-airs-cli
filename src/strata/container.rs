//! Fail-closed Strata Cloud Manager container scoping (`--folder`, `--snippet`,
//! `--device`, `docs/STRATA_CLI_DESIGN.md` §5.1).

use crate::error::CliError;
use crate::tenant::config::js_trim;
use clap::Args;
use scm::strata::Container;
use serde_json::{Map, Value};

/// Container scope policy for a Strata resource endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerScope {
    /// Accepts exactly one of `--folder`, `--snippet`, or `--device` (or `strataDefaultFolder`).
    FolderSnippetDevice,
    /// Accepts `--folder` or `--snippet` only (rejects `--device`).
    FolderSnippet,
    /// Accepts `--folder` only (rejects `--snippet` and `--device`).
    #[allow(dead_code)] // Used by Wave 3 (`mobile-agent`)
    FolderOnly,
    /// Unscoped endpoint (rejects `--folder`, `--snippet`, and `--device`).
    None,
}

/// Mutually exclusive container flags shared across scoped Strata commands.
#[derive(Args, Clone, Debug, Default)]
pub struct ContainerArgs {
    /// Target Strata folder (e.g. "Prisma Access", "Texas", "Shared")
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub folder: Option<String>,
    /// Target Strata snippet
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub snippet: Option<String>,
    /// Target Strata device
    #[arg(long, value_name = "name", allow_hyphen_values = true)]
    pub device: Option<String>,
}

/// Validate explicit container flags locally (before loading tenant config).
///
/// Enforces mutual exclusion, scope restrictions, and non-empty container names so
/// bad flags fail fast with exit code `2` before any file I/O or HTTP call.
pub fn validate_explicit_container(
    args: &ContainerArgs,
    scope: ContainerScope,
) -> Result<Option<Container>, CliError> {
    let provided = [
        args.folder.as_deref().map(|v| ("--folder", v)),
        args.snippet.as_deref().map(|v| ("--snippet", v)),
        args.device.as_deref().map(|v| ("--device", v)),
    ];
    let present: Vec<(&str, &str)> = provided.into_iter().flatten().collect();

    if scope == ContainerScope::None {
        if let Some((flag, _)) = present.first() {
            return Err(CliError::usage(format!(
                "{flag} is not supported on this unscoped Strata resource"
            )));
        }
        return Ok(None);
    }

    if present.len() > 1 {
        let names: Vec<&str> = present.iter().map(|(flag, _)| *flag).collect();
        return Err(CliError::usage(format!(
            "{} are mutually exclusive; specify only one container",
            names.join(" and ")
        )));
    }

    let Some((flag, value)) = present.first().copied() else {
        return Ok(None);
    };

    if js_trim(value).is_empty() || value.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {flag}: container name must be non-empty without control characters"
        )));
    }

    match (scope, flag) {
        (ContainerScope::FolderSnippet, "--device") => {
            return Err(CliError::usage(
                "--device is not supported on this resource; use --folder or --snippet",
            ));
        }
        (ContainerScope::FolderOnly, "--snippet" | "--device") => {
            return Err(CliError::usage(format!(
                "{flag} is not supported on this resource; use --folder"
            )));
        }
        _ => {}
    }

    let container = match flag {
        "--folder" => Container::folder(value),
        "--snippet" => Container::snippet(value),
        "--device" => Container::device(value),
        _ => unreachable!(),
    }
    .map_err(|_| {
        CliError::usage(format!(
            "Invalid {flag}: container name failed SDK validation"
        ))
    })?;
    Ok(Some(container))
}

/// Resolve the effective container after reading tenant config, applying optional
/// `strataDefaultFolder` fallback and failing closed (exit code `2`) if still missing.
pub fn resolve_container(
    explicit: Option<Container>,
    scope: ContainerScope,
    default_folder: Option<&str>,
) -> Result<Option<Container>, CliError> {
    if scope == ContainerScope::None {
        return Ok(None);
    }
    if let Some(container) = explicit {
        return Ok(Some(container));
    }
    if let Some(folder) = default_folder.filter(|v| !js_trim(v).is_empty()) {
        return Container::folder(folder).map(Some).map_err(|_| {
            CliError::usage(
                "Invalid strataDefaultFolder in tenant config; pass --folder explicitly or fix the tenant setting",
            )
        });
    }
    let hint = match scope {
        ContainerScope::FolderSnippetDevice => "--folder, --snippet, or --device",
        ContainerScope::FolderSnippet => "--folder or --snippet",
        ContainerScope::FolderOnly => "--folder",
        ContainerScope::None => unreachable!(),
    };
    Err(CliError::usage(format!(
        "A container scope is required ({hint}), or configure strataDefaultFolder on the tenant"
    )))
}

/// Write the active container (`folder`, `snippet`, or `device`) into a JSON payload object,
/// clearing any competing container keys so the wire body stays strictly mutually exclusive.
pub fn apply_container_to_object(map: &mut Map<String, Value>, container: &Container) {
    map.remove("folder");
    map.remove("snippet");
    map.remove("device");
    let (key, value) = container.query_pair();
    map.insert(key.to_owned(), Value::String(value.to_owned()));
}

/// Human-readable container label for status/pretty headers (`folder 'Texas'`).
pub fn container_label(container: &Container) -> String {
    let (kind, name) = container.query_pair();
    format!("{kind} '{name}'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_container_rejects_multiple_flags_and_disallowed_scopes() {
        let both = ContainerArgs {
            folder: Some("Texas".into()),
            snippet: Some("s1".into()),
            device: None,
        };
        assert!(matches!(
            validate_explicit_container(&both, ContainerScope::FolderSnippetDevice),
            Err(CliError::Usage(msg)) if msg.contains("mutually exclusive")
        ));

        let dev = ContainerArgs {
            device: Some("fw-01".into()),
            ..Default::default()
        };
        assert!(matches!(
            validate_explicit_container(&dev, ContainerScope::FolderSnippet),
            Err(CliError::Usage(msg)) if msg.contains("--device is not supported")
        ));
        assert!(matches!(
            validate_explicit_container(&dev, ContainerScope::FolderOnly),
            Err(CliError::Usage(msg)) if msg.contains("--device is not supported")
        ));
        assert!(matches!(
            validate_explicit_container(&dev, ContainerScope::None),
            Err(CliError::Usage(msg)) if msg.contains("unscoped")
        ));
    }

    #[test]
    fn resolve_container_fails_closed_without_default_and_uses_default_folder() {
        let err = resolve_container(None, ContainerScope::FolderSnippetDevice, None).unwrap_err();
        assert!(matches!(err, CliError::Usage(msg) if msg.contains("strataDefaultFolder")));

        let from_default =
            resolve_container(None, ContainerScope::FolderOnly, Some("Prisma Access"))
                .unwrap()
                .unwrap();
        assert_eq!(from_default.query_pair(), ("folder", "Prisma Access"));

        let explicit = Container::snippet("branch-std").unwrap();
        let kept = resolve_container(
            Some(explicit),
            ContainerScope::FolderSnippetDevice,
            Some("Prisma Access"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(kept.query_pair(), ("snippet", "branch-std"));
    }

    #[test]
    fn apply_container_replaces_competing_keys() {
        let mut obj = Map::new();
        obj.insert("snippet".into(), Value::String("old".into()));
        obj.insert("device".into(), Value::String("old-dev".into()));
        apply_container_to_object(&mut obj, &Container::folder("Texas").unwrap());
        assert_eq!(obj.get("folder").and_then(Value::as_str), Some("Texas"));
        assert!(!obj.contains_key("snippet"));
        assert!(!obj.contains_key("device"));
    }
}
