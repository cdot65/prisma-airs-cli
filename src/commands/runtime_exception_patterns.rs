//! `runtime exception-patterns create` (`scm-sdk 0.5.0`, `POST /v1/mgmt/exceptionpattern`).
//!
//! Validates all CLI inputs (inline flags or `--config <file>`) locally before any tenant,
//! OAuth, or HTTP access (exit 2). Sends one non-retried write (with the single 401 replay
//! of `crate::writes`); ambiguous transport or post-send decode failures retain
//! `RemoteOutcome::Unknown` and report the standard `"Outcome unknown"` guidance (exit 1).

use super::Invocation;
use super::runtime_write as w;
use crate::cli::ExceptionPatternCreateArgs;
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::error::CliError;
use crate::output::{Format, terminal_safe};
use crate::runtime::{self, views};
use crate::tenant::config::js_trim;
use crate::writes::Change;
use scm::airs::management::CreateExceptionPatternRequest;
use scm::data::JsonValue;
use serde_json::{Map, Value};
use std::ffi::OsString;

/// Validated input source for `runtime exception-patterns create`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreateInput {
    Flags {
        label: String,
        pattern: String,
        match_type: String,
        description: Option<String>,
        performed_by: Option<String>,
    },
    Config(OsString),
}

/// Validated `runtime exception-patterns create` plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatePlan {
    pub input: CreateInput,
    pub format: Option<Format>,
}

/// Plan `runtime exception-patterns create` (exit 2 on usage/validation errors).
pub fn plan_create(
    args: &ExceptionPatternCreateArgs,
    format: Option<Format>,
) -> Result<CreatePlan, CliError> {
    let has_inline = args.label.is_some()
        || args.pattern.is_some()
        || args.match_type.is_some()
        || args.description.is_some()
        || args.performed_by.is_some();
    if args.config.is_some() && has_inline {
        return Err(CliError::usage(
            "Pass --config or exception-pattern flags (--label/--pattern/--match-type/--description/--performed-by), not both",
        ));
    }
    if let Some(config) = &args.config {
        if config.is_empty() {
            return Err(CliError::usage("--config needs a path"));
        }
        return Ok(CreatePlan {
            input: CreateInput::Config(config.clone()),
            format,
        });
    }
    let (Some(label), Some(pattern), Some(match_type)) =
        (&args.label, &args.pattern, &args.match_type)
    else {
        return Err(CliError::usage(
            "Pass --config <file> or all of --label, --pattern, and --match-type",
        ));
    };
    if js_trim(label).is_empty() {
        return Err(CliError::usage("--label must not be empty"));
    }
    if js_trim(pattern).is_empty() {
        return Err(CliError::usage("--pattern must not be empty"));
    }
    if js_trim(match_type).is_empty() {
        return Err(CliError::usage("--match-type must not be empty"));
    }
    if let Some(actor) = &args.performed_by
        && js_trim(actor).is_empty()
    {
        return Err(CliError::usage("--performed-by must not be empty"));
    }
    Ok(CreatePlan {
        input: CreateInput::Flags {
            label: label.clone(),
            pattern: pattern.clone(),
            match_type: match_type.clone(),
            description: args.description.clone(),
            performed_by: args.performed_by.clone(),
        },
        format,
    })
}

/// Parse and validate a `--config` JSON object into a [`CreateExceptionPatternRequest`]
/// before any tenant or network access (validation failures exit 2).
fn parse_config_object(
    mut object: Map<String, Value>,
) -> Result<CreateExceptionPatternRequest, CliError> {
    let required_nonblank =
        |map: &mut Map<String, Value>, field: &str| -> Result<String, CliError> {
            let Some(value) = map.remove(field) else {
                return Err(CliError::usage(format!(
                    "Exception pattern config is missing required field '{field}'"
                )));
            };
            let Value::String(text) = value else {
                return Err(CliError::usage(format!(
                    "Exception pattern field '{field}' must be a string"
                )));
            };
            if js_trim(&text).is_empty() {
                return Err(CliError::usage(format!(
                    "Exception pattern field '{field}' must not be empty"
                )));
            }
            Ok(text)
        };
    let label = required_nonblank(&mut object, "label")?;
    let pattern = required_nonblank(&mut object, "pattern")?;
    let match_type = required_nonblank(&mut object, "match_type")?;
    let mut request = CreateExceptionPatternRequest::new(label, pattern, match_type);
    if let Some(value) = object.remove("description") {
        let Value::String(description) = value else {
            return Err(CliError::usage(
                "Exception pattern field 'description' must be a string",
            ));
        };
        request = request.with_description(description);
    }
    if let Some(value) = object.remove("performed_by") {
        let Value::String(actor) = value else {
            return Err(CliError::usage(
                "Exception pattern field 'performed_by' must be a string",
            ));
        };
        if js_trim(&actor).is_empty() {
            return Err(CliError::usage(
                "Exception pattern field 'performed_by' must not be empty",
            ));
        }
        request = request.with_performed_by(actor);
    }
    for (key, value) in object {
        request = request.with_extension(key, JsonValue::new(value));
    }
    Ok(request)
}

fn build_request(input: &CreateInput) -> Result<CreateExceptionPatternRequest, CliError> {
    match input {
        CreateInput::Flags {
            label,
            pattern,
            match_type,
            description,
            performed_by,
        } => {
            let mut request = CreateExceptionPatternRequest::new(label, pattern, match_type);
            if let Some(description) = description {
                request = request.with_description(description);
            }
            if let Some(performed_by) = performed_by {
                request = request.with_performed_by(performed_by);
            }
            Ok(request)
        }
        CreateInput::Config(path) => {
            let object = crate::files::read_config(path)?;
            parse_config_object(object)
        }
    }
}

/// Execute `runtime exception-patterns create`: build & validate the request locally,
/// prepare the workspace-scoped management client, authenticate, send one `POST
/// /v1/mgmt/exceptionpattern`, and render the returned record.
pub async fn create(invocation: &mut Invocation, plan: &CreatePlan) -> Result<(), CliError> {
    let request = build_request(&plan.input)?;
    let clients = w::prepare(invocation)?;
    w::authenticate(&clients).await?;
    let patterns = clients.management.exception_patterns();
    let created = w::send(
        invocation,
        Change::Words("exception pattern", "created"),
        "Verify the workspace exception patterns before retrying.",
        async || {
            let options = runtime::request_options(SINGLE_REQUEST_BUDGET)?;
            patterns.create(&request, Some(&options)).await
        },
    )
    .await?;
    invocation.committed = true;
    let mut doc = views::ordered(&created).map_err(|_| {
        CliError::operational("AISEC_SDK_ERROR:Output could not be serialized as JSON")
    })?;
    views::sanitize(&mut doc, &invocation.secrets);
    let summary = views::text(&doc, "label")
        .or_else(|| views::text(&doc, "pattern_id"))
        .unwrap_or("created");
    invocation.output.success(&format!(
        "Exception pattern created: {}",
        terminal_safe(summary)
    ));
    views::render_exception_pattern(&mut invocation.output, &doc, w::format(plan.format))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_config_object_validates_fields_and_preserves_extensions() {
        let obj = json!({
            "label": "Jira Ticket",
            "pattern": "PROJ-[0-9]+",
            "match_type": "exact",
            "description": "Allow internal Jira IDs",
            "performed_by": "secops@example.com",
            "custom_flag": true
        })
        .as_object()
        .unwrap()
        .clone();
        let req = parse_config_object(obj).unwrap();
        let serialized = serde_json::to_value(&req).unwrap();
        assert_eq!(serialized["label"], "Jira Ticket");
        assert_eq!(serialized["pattern"], "PROJ-[0-9]+");
        assert_eq!(serialized["match_type"], "exact");
        assert_eq!(serialized["description"], "Allow internal Jira IDs");
        assert_eq!(serialized["performed_by"], "secops@example.com");
        assert_eq!(serialized["custom_flag"], true);
    }

    #[test]
    fn parse_config_object_rejects_missing_or_blank_fields_as_usage_errors() {
        for bad in [
            json!({"pattern": "p", "match_type": "exact"}),
            json!({"label": "   ", "pattern": "p", "match_type": "exact"}),
            json!({"label": "l", "pattern": "\t\n", "match_type": "exact"}),
            json!({"label": "l", "pattern": "p", "match_type": ""}),
            json!({"label": "l", "pattern": "p", "match_type": "exact", "performed_by": " "}),
            json!({"label": "l", "pattern": "p", "match_type": "exact", "description": 123}),
            json!({"label": 42, "pattern": "p", "match_type": "exact"}),
        ] {
            let err = parse_config_object(bad.as_object().unwrap().clone()).unwrap_err();
            assert!(
                matches!(err, CliError::Usage(_)),
                "expected usage error for {bad}, got {err:?}"
            );
        }
    }
}
