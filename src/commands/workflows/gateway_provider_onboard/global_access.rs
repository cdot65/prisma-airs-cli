//! The global workspace access of a reused integration: read before any write and sent
//! back as it is, limits included, unless `--global-access` changes it.

use super::plan::{PROVIDER_PLACEHOLDER, bind_body};
use super::render::{program, quote};
use crate::clients::{GatewayClients, SINGLE_REQUEST_BUDGET};
use crate::commands::workflows::scrub_line;
use crate::commands::{Invocation, nothing_changed};
use crate::error::CliError;
use crate::gateway::writes::{Typed, Write};
use crate::gateway::{self, GwPlane};
use crate::json::{OValue, page_value};
use scm::error::{DiagnosticPathSegment, JsonKind};
use serde_json::{Map, Value, json};

/// The limit lists and the row fields their write schemas accept (the read schemas pass
/// any other field through; the write schemas refuse it).
const LIMITS: [(&str, &[&str]); 2] = [
    (
        "usage_limits",
        &[
            "credit_limit",
            "type",
            "alert_threshold",
            "periodic_reset",
            "periodic_reset_days",
            "next_usage_reset_at",
        ],
    ),
    ("rate_limits", &["type", "unit", "value"]),
];

/// Fields that only report on a setting or a limit: left out without notice. Any other
/// field the write schemas do not know could define the setting, so it stops the run.
const REPORTED: [&str; 7] = [
    "id",
    "current_usage",
    "last_reset_at",
    "created_at",
    "last_updated_at",
    "is_threshold_alerts_sent",
    "is_exhausted_alerts_sent",
];

/// The stored setting, narrowed to what the write request accepts.
#[derive(Clone, Debug, Default)]
pub(super) struct GlobalAccess {
    pub(super) enabled: bool,
    limits: Map<String, Value>,
}

impl GlobalAccess {
    /// From the `global_workspace_access` object of the workspaces answer. A limit value
    /// of another shape is kept as it is, so the write schema refuses it.
    pub(super) fn stored(setting: &Value) -> Self {
        let mut limits = Map::new();
        for (key, fields) in LIMITS {
            let kept = match setting.get(key) {
                None => continue,
                // An empty object holds no limit (the write takes a list or null).
                Some(Value::Object(object)) if object.is_empty() => continue,
                Some(Value::Array(rows)) => rows
                    .iter()
                    .map(|row| match row {
                        Value::Object(row) => row
                            .iter()
                            .filter(|(field, _)| fields.contains(&field.as_str()))
                            .map(|(field, value)| (field.clone(), value.clone()))
                            .collect(),
                        other => other.clone(),
                    })
                    .collect(),
                Some(other) => other.clone(),
            };
            limits.insert(key.to_owned(), kept);
        }
        Self {
            enabled: setting.get("enabled") == Some(&Value::Bool(true)),
            limits,
        }
    }

    /// The fields with a value that [`Self::stored`] leaves out and that are not known to
    /// be [`REPORTED`] only (`hard_stop`, `usage_limits.hard_stop`).
    pub(super) fn unknown_fields(setting: &Value) -> Vec<String> {
        let unknown = |object: &Map<String, Value>, known: &[&str], prefix: &str| {
            object
                .iter()
                .filter(|(field, value)| {
                    !value.is_null()
                        && !known.contains(&field.as_str())
                        && !REPORTED.contains(&field.as_str())
                })
                .map(|(field, _)| format!("{prefix}{field}"))
                .collect::<Vec<_>>()
        };
        let Some(object) = setting.as_object() else {
            return Vec::new();
        };
        let mut names = unknown(object, &["enabled", LIMITS[0].0, LIMITS[1].0], "");
        for (key, fields) in LIMITS {
            for row in object
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Value::Object(row) = row {
                    names.extend(unknown(row, fields, &format!("{key}.")));
                }
            }
        }
        names
    }

    pub(super) fn limited(&self) -> bool {
        self.limits
            .values()
            .any(|value| value.as_array().is_some_and(|rows| !rows.is_empty()))
    }

    /// The request's `global_workspace_access`: `enabled` with the stored limits.
    pub(super) fn body(&self, enabled: bool) -> Value {
        let mut body = self.limits.clone();
        body.insert("enabled".to_owned(), json!(enabled));
        Value::Object(body)
    }
}

/// `GET /integrations/{id}/workspaces`, for its `global_workspace_access`. The service
/// answers `null` there while the setting was never written, which the SDK's response
/// schema refuses; when exactly that failed, an explicit `null` in the integration detail
/// confirms it (off, no limits). Anything unread or not writable stops the run.
pub(super) async fn read(
    invocation: &mut Invocation,
    clients: &GatewayClients,
    id: &str,
    slug: &str,
) -> Result<GlobalAccess, CliError> {
    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    let integrations = clients.gateway.integrations();
    let shown = gateway::shown(slug);
    let program = program(invocation);
    let by_hand = format!(
        "To leave the setting out of the request, set the models with '{program} gateway integrations models set {id}' and bind with '{program} gateway integrations workspaces set {id} --preserve-existing --create-default-provider true --default-provider-slug {} --workspace-binding <workspace-id>=true'",
        quote(slug)
    );
    let unreadable = |place: &str| {
        CliError::operational(format!(
            "The global workspace access of integration '{shown}' could not be read{place}; nothing was sent. Check it with '{program} gateway integrations get {id}'. {by_hand}"
        ))
    };
    let answer = match integrations.get_workspaces(id, Some(&options)).await {
        Ok(answer) => answer,
        Err(error) if null_setting(&error) => {
            let detail = integrations
                .get(id, Some(&options))
                .await
                .and_then(|answer| page_value(&answer))
                .map_err(|error| {
                    nothing_changed(invocation.gateway_error(&error, GwPlane::Admin))
                })?;
            return if explicitly_unset(&detail) {
                Ok(GlobalAccess::default())
            } else {
                Err(unreadable(&refused_at(&error)))
            };
        }
        Err(error)
            if error.kind() == scm::ErrorKind::Decode
                && error.status().is_some_and(|s| (200..300).contains(&s)) =>
        {
            return Err(unreadable(&refused_at(&error)));
        }
        Err(error) => {
            return Err(nothing_changed(
                invocation.gateway_error(&error, GwPlane::Admin),
            ));
        }
    };
    let setting =
        serde_json::to_value(&answer.global_workspace_access).map_err(|_| unreadable(""))?;
    let unknown = GlobalAccess::unknown_fields(&setting);
    if !unknown.is_empty() {
        let names = scrub_line(&gateway::shown(&unknown.join(", ")), &invocation.secrets);
        return Err(CliError::operational(format!(
            "The global workspace access of integration '{shown}' carries fields this command does not know and cannot send back ({names}), so binding could drop them; nothing was sent. {by_hand}"
        )));
    }
    let access = GlobalAccess::stored(&setting);
    let body = bind_body(
        &[PROVIDER_PLACEHOLDER.to_owned()],
        &access.body(access.enabled),
        "x",
    );
    let write = Write::IntegrationWorkspacesSet(id.to_owned());
    if Typed::parse(&write, &body, None).is_err() {
        return Err(CliError::operational(format!(
            "The global workspace access of integration '{shown}' carries limits this command cannot send back, so binding would drop them; nothing was sent. Check them with '{program} gateway integrations workspaces list {id}'. {by_hand}"
        )));
    }
    Ok(access)
}

/// Whether the answer was refused because its `global_workspace_access` is `null`.
fn null_setting(error: &scm::Error) -> bool {
    error.diagnostic().is_some_and(|diagnostic| {
        diagnostic.received() == Some(JsonKind::Null)
            && matches!(diagnostic.path(), [DiagnosticPathSegment::Field(field)] if field == "global_workspace_access")
    })
}

/// Where the SDK refused the answer: schema field names and indexes only.
fn refused_at(error: &scm::Error) -> String {
    let path: Vec<String> = error
        .diagnostic()
        .map(|diagnostic| diagnostic.path())
        .unwrap_or_default()
        .iter()
        .map(|segment| match segment {
            DiagnosticPathSegment::Field(field) => field.clone(),
            DiagnosticPathSegment::Index(index) => index.to_string(),
            _ => "*".to_owned(),
        })
        .collect();
    if path.is_empty() {
        String::new()
    } else {
        format!(" (unexpected value at {})", path.join("."))
    }
}

/// Whether the integration detail names the setting (under its live or its documented
/// key) and every value it gives is `null`.
fn explicitly_unset(detail: &OValue) -> bool {
    let mut values = [
        "global_workspace_access",
        "global_workspace_access_settings",
    ]
    .into_iter()
    .filter_map(|key| detail.get(key))
    .peekable();
    values.peek().is_some() && values.all(|value| matches!(value, OValue::Null))
}
