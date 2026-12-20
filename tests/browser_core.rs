//! Loopback end-to-end integration tests for `scm-sdk 0.9.1` Wave C:
//! - Top-level `airs browser` (aliases `prisma-browser`, `seb`, and `scm browser`)
//! - All 12 Prisma Access Browser core subclients / 78 operations under `/seb-api/v1/*`
//! - Preview headers (`user-group-members`, `application-tags`, `eula-upload`, `evidences`,
//!   `partial-publish`, `discard-draft`)
//! - Multipart binary asset uploads + `assetId` surfacing across all 6 endpoint-specific ID keys
//! - Cloud-storage integration secret hygiene (`--client-secret-stdin`,
//!   `--service-account-key-file`, defensive response redaction, `--debug` scrubbing)
//! - Terraform HCL export to stdout and atomic `--output-file`
//! - Local exit-2 validation without reading any tenant.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

const TSG: &str = "1880179153";
const TOKEN: &str = "mock-wave-c-browser-token";
const MS_SECRET: &str = "FAKE-MS-CLIENT-SECRET-98765";
const GCP_SA_KEY: &str = "FAKE-GCP-PRIVATE-KEY-43210";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct StateData {
    hits: Vec<(String, String)>,
    previews: HashMap<String, Option<String>>,
    last_cloud_storage_body: Option<Value>,
    last_multipart_ct: Option<String>,
    last_multipart_body: Option<String>,
    last_query: HashMap<String, String>,
}

type Shared = Arc<Mutex<StateData>>;

fn check_auth(headers: &HeaderMap) -> Result<(), StatusCode> {
    let ok = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == format!("Bearer {TOKEN}"));
    if ok {
        Ok(())
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

fn record(state: &Shared, method: &str, key: &str, headers: &HeaderMap) {
    let preview = headers
        .get("x-prisma-browser-preview")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mut g = state.lock().unwrap();
    g.hits.push((method.to_owned(), key.to_owned()));
    g.previews.insert(format!("{method} {key}"), preview);
}

async fn token_handler() -> Json<Value> {
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

// --- 1. Users ---

async fn users_list(
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "users.list", &headers);
    s.lock().unwrap().last_query = q;
    Ok(Json(json!({
        "data": [{"id": "u-1", "name": "Alice", "email": "alice@example.test", "status": "active"}],
        "pageInfo": {"hasNextPage": false, "totalCount": 1}
    })))
}

async fn users_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "users.get", &headers);
    Ok(Json(
        json!({"id": id, "name": "Alice", "email": "alice@example.test", "status": "active"}),
    ))
}

async fn users_action(
    headers: HeaderMap,
    Path(action): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", &format!("users.{action}"), &headers);
    Ok(Json(json!({"action": action, "userIds": body["userIds"]})))
}

// --- 2. User Groups ---

async fn user_groups_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "user_groups.list", &headers);
    Ok(Json(json!({
        "data": [{"id": "ug-1", "name": "Engineering", "description": "Eng team"}]
    })))
}

async fn user_groups_create(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "user_groups.create", &headers);
    Ok(Json(json!({"id": "ug-new", "name": body["name"]})))
}

async fn user_groups_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "user_groups.get", &headers);
    Ok(Json(json!({"id": id, "name": "Engineering"})))
}

async fn user_groups_update(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", "user_groups.update", &headers);
    Ok(Json(json!({"id": id, "name": body["name"]})))
}

async fn user_groups_delete(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "user_groups.delete", &headers);
    Ok(Json(json!({"deleted": id})))
}

async fn user_groups_members(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "user_groups.members", &headers);
    Ok(Json(json!({
        "data": [{"id": "u-1", "name": "Alice", "email": "alice@example.test", "status": "active"}]
    })))
}

// --- 3. Devices ---

async fn devices_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "devices.list", &headers);
    Ok(Json(json!({
        "data": [{"id": "d-1", "hostname": "macbook-pro", "osType": "macOS", "status": "active"}]
    })))
}

async fn devices_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "devices.get", &headers);
    Ok(Json(
        json!({"id": id, "hostname": "macbook-pro", "osType": "macOS", "status": "active"}),
    ))
}

async fn devices_action(
    headers: HeaderMap,
    Path(action): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", &format!("devices.{action}"), &headers);
    Ok(Json(
        json!({"action": action, "deviceIds": body["deviceIds"]}),
    ))
}

// --- 4. Device Groups ---

async fn device_groups_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "device_groups.list", &headers);
    Ok(Json(json!({
        "data": [{"id": "dg-1", "name": "Managed Macs", "description": "Corporate laptops"}]
    })))
}

async fn device_groups_create(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "device_groups.create", &headers);
    Ok(Json(json!({"id": "dg-new", "name": body["name"]})))
}

async fn device_groups_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "device_groups.get", &headers);
    s.lock().unwrap().last_query = q;
    Ok(Json(json!({"id": id, "name": "Managed Macs"})))
}

async fn device_groups_update(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", "device_groups.update", &headers);
    Ok(Json(json!({"id": id, "name": body["name"]})))
}

async fn device_groups_patch(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PATCH", "device_groups.patch", &headers);
    Ok(Json(json!({"id": id, "name": body["name"]})))
}

async fn device_groups_delete(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "device_groups.delete", &headers);
    Ok(StatusCode::NO_CONTENT)
}

// --- 5. Applications + Plugins + Tags (note `/applications/tags`, `/applications/categories`, `/applications/plugins`, `/applications/type/{t}`, `/applications/bulk-*`) ---

async fn apps_list(headers: HeaderMap, State(s): State<Shared>) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications.list", &headers);
    Ok(Json(json!({
        "data": [{"id": "app-1", "name": "Internal Portal", "type": "custom", "category": "business"}]
    })))
}

async fn apps_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications.get", &headers);
    Ok(Json(
        json!({"id": id, "name": "Internal Portal", "type": "custom"}),
    ))
}

async fn apps_delete(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "applications.delete", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn apps_list_by_type(
    headers: HeaderMap,
    Path(t): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications.list_by_type", &headers);
    Ok(Json(json!({
        "data": [{"id": "app-1", "name": "Internal Portal", "type": t}]
    })))
}

async fn apps_create(
    headers: HeaderMap,
    Path(_t): Path<String>,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "applications.create", &headers);
    Ok(StatusCode::CREATED)
}

async fn apps_get_by_type(
    headers: HeaderMap,
    Path((t, id)): Path<(String, String)>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications.get_by_type", &headers);
    Ok(Json(
        json!({"id": id, "name": "Internal Portal", "type": t}),
    ))
}

async fn apps_patch_by_type(
    headers: HeaderMap,
    Path((_t, _id)): Path<(String, String)>,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PATCH", "applications.patch_by_type", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn apps_delete_by_type(
    headers: HeaderMap,
    Path((_t, _id)): Path<(String, String)>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "applications.delete_by_type", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn apps_bulk_create(
    headers: HeaderMap,
    Path(_t): Path<String>,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "applications.bulk_create", &headers);
    Ok(StatusCode::CREATED)
}

async fn apps_bulk_delete(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "applications.bulk_delete", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn apps_categories(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications.categories", &headers);
    Ok(Json(json!({"data": ["business", "saas", "ai-tools"]})))
}

async fn apps_plugins_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications.plugins.list", &headers);
    Ok(Json(
        json!({"plugins": [{"id": "plug-1", "name": "Watermark"}]}),
    ))
}

async fn apps_plugins_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications.plugins.get", &headers);
    Ok(Json(json!({"applicationId": id, "enabled": true})))
}

async fn apps_plugins_create(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "applications.plugins.create", &headers);
    Ok(Json(json!({"applicationId": id, "body": body})))
}

async fn apps_plugins_update(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", "applications.plugins.update", &headers);
    Ok(Json(json!({"applicationId": id, "body": body})))
}

async fn apps_plugins_delete(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "applications.plugins.delete", &headers);
    Ok(Json(json!({"applicationId": id, "deleted": true})))
}

// --- 6. Application Groups ---

async fn app_groups_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "application_groups.list", &headers);
    Ok(Json(json!({"data": [{"id": "ag-1", "name": "Core Apps"}]})))
}

async fn app_groups_create(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "application_groups.create", &headers);
    Ok(StatusCode::CREATED)
}

async fn app_groups_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "application_groups.get", &headers);
    Ok(Json(json!({"id": id, "name": "Core Apps"})))
}

async fn app_groups_patch(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PATCH", "application_groups.patch", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn app_groups_delete(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "application_groups.delete", &headers);
    Ok(StatusCode::NO_CONTENT)
}

// --- 7. Application Tags (preview: application-tags) ---

async fn app_tags_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "application_tags.list", &headers);
    Ok(Json(json!({"data": [{"id": "tag-1", "name": "genai"}]})))
}

async fn app_tags_create(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "application_tags.create", &headers);
    Ok(StatusCode::CREATED)
}

async fn app_tags_bulk_update(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "application_tags.bulk_update", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn app_tags_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "application_tags.get", &headers);
    Ok(Json(json!({"id": id, "name": "genai"})))
}

async fn app_tags_update(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", "application_tags.update", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn app_tags_delete(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "application_tags.delete", &headers);
    Ok(StatusCode::NO_CONTENT)
}

// --- 8. Assets (multipart upload) ---

async fn assets_upload(
    headers: HeaderMap,
    Path(kind): Path<String>,
    State(s): State<Shared>,
    body: Bytes,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", &format!("assets.{kind}"), &headers);
    {
        let mut g = s.lock().unwrap();
        g.last_multipart_ct = headers
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        g.last_multipart_body = Some(String::from_utf8_lossy(&body).into_owned());
    }
    let key = match kind.as_str() {
        "background-image" => "backgroundImageId",
        "browser-icon" => "browserIconId",
        "company-logo" => "companyLogoId",
        "eula" => "eulaId",
        "pac-file" => "pacFileId",
        "web-app-icon" => "webAppIconId",
        _ => "id",
    };
    Ok(Json(json!({ key: format!("asset-{kind}-1") })))
}

// --- 9. User Requests ---

async fn user_requests_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "user_requests.list", &headers);
    Ok(Json(
        json!({"data": [{"id": "req-1", "status": "pending"}]}),
    ))
}

async fn user_requests_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "user_requests.get", &headers);
    Ok(Json(json!({"id": id, "status": "pending"})))
}

async fn user_requests_action(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "user_requests.action", &headers);
    Ok(Json(json!({"id": id, "action": body["action"]})))
}

async fn user_requests_revoke(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "user_requests.revoke", &headers);
    Ok(Json(json!({"id": id, "status": "revoked"})))
}

// --- 10. Evidences (preview: evidences) ---

async fn evidences_recordings_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "evidences.recordings.list", &headers);
    Ok(Json(
        json!({"data": [{"sessionId": "sess-1", "status": "ready"}]}),
    ))
}

async fn evidences_recordings_download(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "evidences.recordings.download", &headers);
    Ok(Json(json!({
        "evidenceType": "recording",
        "jobStatus": "COMPLETED",
        "downloadUrl": format!("https://evidence.example.test/{id}.mp4"),
        "expiresAt": "2026-12-31T00:00:00Z"
    })))
}

async fn evidences_screenshots_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "evidences.screenshots.list", &headers);
    Ok(Json(
        json!({"data": [{"eventId": "evt-1", "status": "ready"}]}),
    ))
}

async fn evidences_screenshots_download(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "evidences.screenshots.download", &headers);
    Ok(Json(json!({
        "evidenceType": "screenshot",
        "jobStatus": "COMPLETED",
        "downloadUrl": format!("https://evidence.example.test/{id}.png"),
        "expiresAt": "2026-12-31T00:00:00Z"
    })))
}

// --- 11. Integrations ---

async fn cs_list(headers: HeaderMap, State(s): State<Shared>) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "integrations.cloud_storage.list", &headers);
    Ok(Json(json!({
        "providers": [{
            "id": "prov-ms-1",
            "type": "microsoft",
            "microsoft": {"tenantId": "t-1", "clientSecret": MS_SECRET}
        }]
    })))
}

async fn cs_create(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "integrations.cloud_storage.create", &headers);
    s.lock().unwrap().last_cloud_storage_body = Some(body.clone());
    // Intentionally echo back the secret field to verify defensive CLI redaction.
    Ok(Json(json!({"id": "prov-new", "echo": body})))
}

async fn cs_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "integrations.cloud_storage.get", &headers);
    Ok(Json(json!({
        "id": id,
        "google": {"projectId": "p-1", "serviceAccountKey": GCP_SA_KEY}
    })))
}

async fn cs_update(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", "integrations.cloud_storage.update", &headers);
    s.lock().unwrap().last_cloud_storage_body = Some(body.clone());
    Ok(Json(json!({"id": id, "echo": body})))
}

async fn cs_delete(
    headers: HeaderMap,
    Path(_id): Path<String>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "integrations.cloud_storage.delete", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn idp_list(headers: HeaderMap, State(s): State<Shared>) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "integrations.idp_sync.list", &headers);
    Ok(Json(
        json!({"providers": [{"id": "idp-1", "name": "Okta Sync"}]}),
    ))
}

async fn idp_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "integrations.idp_sync.get", &headers);
    Ok(Json(json!({"id": id, "name": "Okta Sync"})))
}

// --- 12. Configuration Management ---

async fn config_pending(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "config.pending_changes", &headers);
    Ok(Json(json!({
        "draftUpdateTime": "2026-12-20T00:00:00Z",
        "data": [{"entityId": "ent-1", "entityType": "pb_security_rule", "action": "UPDATE"}]
    })))
}

async fn config_publish(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "config.publish", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn config_partial_publish(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "config.partial_publish", &headers);
    Ok(Json(
        json!({"published": body["entityIds"], "status": "ok"}),
    ))
}

async fn config_discard(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "config.discard", &headers);
    Ok(Json(json!({"discarded": true})))
}

async fn config_export_tf(
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    State(s): State<Shared>,
) -> Result<String, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "config.export_terraform", &headers);
    s.lock().unwrap().last_query = q;
    Ok("import {\n  to = pb_user_group.eng\n  id = \"ug-1\"\n}\n".to_owned())
}

async fn spawn_server() -> (String, Shared) {
    let state: Shared = Arc::new(Mutex::new(StateData::default()));
    let app = Router::new()
        .route("/oauth2/access_token", post(token_handler))
        // 1. Users
        .route("/seb-api/v1/users", get(users_list))
        .route("/seb-api/v1/users/{id}", get(users_get).post(users_action))
        // 2. User Groups
        .route(
            "/seb-api/v1/user-groups",
            get(user_groups_list).post(user_groups_create),
        )
        .route(
            "/seb-api/v1/user-groups/{id}",
            get(user_groups_get)
                .put(user_groups_update)
                .delete(user_groups_delete),
        )
        .route(
            "/seb-api/v1/user-groups/{id}/members",
            get(user_groups_members),
        )
        // 3. Devices
        .route("/seb-api/v1/devices", get(devices_list))
        .route(
            "/seb-api/v1/devices/{id}",
            get(devices_get).post(devices_action),
        )
        // 4. Device Groups
        .route(
            "/seb-api/v1/device-groups",
            get(device_groups_list).post(device_groups_create),
        )
        .route(
            "/seb-api/v1/device-groups/{id}",
            get(device_groups_get)
                .put(device_groups_update)
                .patch(device_groups_patch)
                .delete(device_groups_delete),
        )
        // 5 & 7. Applications + Tags + Plugins (static prefixes before `{id}`)
        .route("/seb-api/v1/applications", get(apps_list))
        .route("/seb-api/v1/applications/categories", get(apps_categories))
        .route("/seb-api/v1/applications/plugins", get(apps_plugins_list))
        .route(
            "/seb-api/v1/applications/bulk-delete",
            post(apps_bulk_delete),
        )
        .route(
            "/seb-api/v1/applications/bulk-create/{app_type}",
            post(apps_bulk_create),
        )
        .route(
            "/seb-api/v1/applications/type/{app_type}",
            get(apps_list_by_type).post(apps_create),
        )
        .route(
            "/seb-api/v1/applications/type/{app_type}/{id}",
            get(apps_get_by_type)
                .patch(apps_patch_by_type)
                .delete(apps_delete_by_type),
        )
        .route(
            "/seb-api/v1/applications/tags",
            get(app_tags_list).post(app_tags_create),
        )
        .route(
            "/seb-api/v1/applications/tags/bulk-update",
            post(app_tags_bulk_update),
        )
        .route(
            "/seb-api/v1/applications/tags/{id}",
            get(app_tags_get)
                .put(app_tags_update)
                .delete(app_tags_delete),
        )
        .route(
            "/seb-api/v1/applications/{id}",
            get(apps_get).delete(apps_delete),
        )
        .route(
            "/seb-api/v1/applications/{id}/plugins",
            get(apps_plugins_get)
                .post(apps_plugins_create)
                .put(apps_plugins_update)
                .delete(apps_plugins_delete),
        )
        // 6. Application Groups
        .route(
            "/seb-api/v1/application-groups",
            get(app_groups_list).post(app_groups_create),
        )
        .route(
            "/seb-api/v1/application-groups/{id}",
            get(app_groups_get)
                .patch(app_groups_patch)
                .delete(app_groups_delete),
        )
        // 8. Assets
        .route("/seb-api/v1/assets/{kind}", post(assets_upload))
        // 9. User Requests
        .route("/seb-api/v1/user-requests", get(user_requests_list))
        .route("/seb-api/v1/user-requests/{id}", get(user_requests_get))
        .route(
            "/seb-api/v1/user-requests/{id}/action",
            post(user_requests_action),
        )
        .route(
            "/seb-api/v1/user-requests/{id}/revoke",
            post(user_requests_revoke),
        )
        // 10. Evidences
        .route(
            "/seb-api/v1/evidences/recordings",
            get(evidences_recordings_list),
        )
        .route(
            "/seb-api/v1/evidences/recordings/{id}/download",
            get(evidences_recordings_download),
        )
        .route(
            "/seb-api/v1/evidences/screenshots",
            get(evidences_screenshots_list),
        )
        .route(
            "/seb-api/v1/evidences/screenshots/{id}/download",
            get(evidences_screenshots_download),
        )
        // 11. Integrations
        .route(
            "/seb-api/v1/integrations/cloud-storage",
            get(cs_list).post(cs_create),
        )
        .route(
            "/seb-api/v1/integrations/cloud-storage/{id}",
            get(cs_get).put(cs_update).delete(cs_delete),
        )
        .route(
            "/seb-api/v1/integrations/idp-application-sync",
            get(idp_list),
        )
        .route(
            "/seb-api/v1/integrations/idp-application-sync/{id}",
            get(idp_get),
        )
        // 12. Configuration Management
        .route(
            "/seb-api/v1/configuration-management/draft/pending-changes",
            get(config_pending),
        )
        .route(
            "/seb-api/v1/configuration-management/draft/publish",
            post(config_publish),
        )
        .route(
            "/seb-api/v1/configuration-management/draft/partial-publish",
            post(config_partial_publish),
        )
        .route(
            "/seb-api/v1/configuration-management/draft/discard",
            post(config_discard),
        )
        .route(
            "/seb-api/v1/configuration-management/export-to-terraform",
            get(config_export_tf),
        )
        .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), state)
}

fn setup_sandbox(base_url: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let index = airs_test_harness::store::index_toml(&[("dev", TSG)], Some("dev"));
    sandbox.write_store_raw(index.as_bytes(), 0o600);
    let mut tenant = format!(
        "mgmtClientId = \"cid-browser\"\nmgmtClientSecret = \"csec-browser\"\nmgmtTsgId = \"{TSG}\"\n"
    );
    for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
        if key == "mgmtTokenEndpoint" || key == "strataTokenEndpoint" {
            tenant.push_str(&format!("{key} = \"{base_url}/oauth2/access_token\"\n"));
        } else {
            tenant.push_str(&format!("{key} = \"{base_url}\"\n"));
        }
    }
    sandbox.write_tenant_file_raw("dev", tenant.as_bytes(), 0o600);
    sandbox
}

fn ok_json(sandbox: &Sandbox, cli: &Cli, args: &[&str], opts: RunOptions) -> Value {
    let r: Run = run(cli, sandbox, args, &opts);
    assert_eq!(
        r.code, 0,
        "command {:?} failed (exit {}):\nstdout: {}\nstderr: {}",
        args, r.code, r.stdout, r.stderr
    );
    serde_json::from_str(&r.stdout).unwrap_or_else(|e| {
        panic!(
            "command {:?} did not emit valid JSON ({e}):\nstdout: {}\nstderr: {}",
            args, r.stdout, r.stderr
        )
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn browser_core_covers_all_78_ops_preview_headers_assets_and_secrets() {
    let (base, state) = spawn_server().await;
    let sandbox = setup_sandbox(&base);
    let cwd = sandbox.root().join("cwd");
    std::fs::create_dir_all(&cwd).unwrap();

    // Prepare local fixtures in sandbox cwd.
    let bulk_apps_file = cwd.join("apps.json");
    std::fs::write(&bulk_apps_file, r#"[{"name":"App A"},{"name":"App B"}]"#).unwrap();
    let asset_png = cwd.join("logo.png");
    std::fs::write(&asset_png, b"\x89PNG\r\n\x1a\nFAKEPNGDATA").unwrap();
    let asset_html = cwd.join("eula.html");
    std::fs::write(&asset_html, b"<html><body>EULA</body></html>").unwrap();
    let asset_pac = cwd.join("proxy.pac");
    std::fs::write(
        &asset_pac,
        b"function FindProxyForURL() { return 'DIRECT'; }",
    )
    .unwrap();
    let gcp_key_file = cwd.join("gcp.key");
    std::fs::write(&gcp_key_file, GCP_SA_KEY).unwrap();
    let tf_out = cwd.join("exports.tf");

    let cli = airs();
    let scm = scm_bin();
    let allow_cwd = || RunOptions::new().allow_writes_under("cwd");

    // 1. Users (5 ops) — also test `prisma-browser` and `scm browser` aliases
    let u_list = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "users",
            "list",
            "--email",
            "alice@example.test",
            "--order",
            "asc",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert_eq!(u_list[0]["id"], "u-1");
    assert_eq!(
        state
            .lock()
            .unwrap()
            .last_query
            .get("user.email")
            .map(String::as_str),
        Some("alice@example.test")
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &["prisma-browser", "users", "get", "u-1", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &scm,
        &[
            "browser", "users", "suspend", "--id", "u-1", "--output", "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &["seb", "users", "resume", "--id", "u-1", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "users",
            "force-reauth",
            "--id",
            "u-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 2. User Groups (6 ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &["browser", "user-groups", "list", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &["browser", "user-groups", "get", "ug-1", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-groups",
            "create",
            "--name",
            "Eng",
            "--user-id",
            "u-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-groups",
            "update",
            "ug-1",
            "--name",
            "Eng2",
            "--add-user",
            "u-2",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-groups",
            "delete",
            "ug-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-groups",
            "members",
            "ug-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 3. Devices (8 ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "devices",
            "list",
            "--os-type",
            "macOS",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &["browser", "devices", "get", "d-1", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser", "devices", "suspend", "--id", "d-1", "--output", "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser", "devices", "resume", "--id", "d-1", "--output", "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "devices",
            "force-reauth",
            "--id",
            "d-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser", "devices", "archive", "--id", "d-1", "--force", "--output", "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser", "devices", "restore", "--id", "d-1", "--output", "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser", "devices", "delete", "--id", "d-1", "--force", "--output", "json",
        ],
        RunOptions::new(),
    );

    // 4. Device Groups (6 ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &["browser", "device-groups", "list", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "device-groups",
            "get",
            "dg-1",
            "--config-version",
            "draft",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert_eq!(
        state
            .lock()
            .unwrap()
            .last_query
            .get("configurationVersion")
            .map(String::as_str),
        Some("draft")
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "device-groups",
            "create",
            "--name",
            "Macs",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "device-groups",
            "update",
            "dg-1",
            "--name",
            "Macs2",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "device-groups",
            "patch",
            "dg-1",
            "--description",
            "Updated",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "device-groups",
            "delete",
            "dg-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 5. Applications (16 ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &["browser", "applications", "list", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "list",
            "--by-type",
            "custom",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "get",
            "app-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "get",
            "app-1",
            "--type",
            "custom",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "create",
            "--type",
            "custom",
            "--name",
            "Portal",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "patch",
            "app-1",
            "--type",
            "custom",
            "--description",
            "New",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "delete",
            "app-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "delete",
            "app-1",
            "--type",
            "custom",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "bulk-create",
            "--type",
            "custom",
            "--file",
            bulk_apps_file.to_str().unwrap(),
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "bulk-delete",
            "--id",
            "app-1,app-2",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let cats = ok_json(
        &sandbox,
        &cli,
        &["browser", "applications", "categories", "--output", "json"],
        RunOptions::new(),
    );
    assert_eq!(cats["data"][0], "business");
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "plugins",
            "list",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "plugins",
            "get",
            "app-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "plugins",
            "create",
            "app-1",
            "--set",
            "enabled=true",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "plugins",
            "update",
            "app-1",
            "--set",
            "enabled=false",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "applications",
            "plugins",
            "delete",
            "app-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 6. Application Groups (5 ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &["browser", "application-groups", "list", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-groups",
            "get",
            "ag-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-groups",
            "create",
            "--name",
            "Core",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-groups",
            "patch",
            "ag-1",
            "--description",
            "Upd",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-groups",
            "delete",
            "ag-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 7. Application Tags (6 preview ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &["browser", "application-tags", "list", "--output", "json"],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-tags",
            "get",
            "tag-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-tags",
            "create",
            "--name",
            "genai",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-tags",
            "update",
            "tag-1",
            "--name",
            "genai2",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-tags",
            "delete",
            "tag-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "application-tags",
            "bulk-update",
            "--set",
            "tagIds=[\"tag-1\"]",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 8. Assets (6 multipart upload ops, surfacing assetId across endpoint-specific keys)
    for (sub, file, expected_id) in [
        (
            "upload-background-image",
            &asset_png,
            "asset-background-image-1",
        ),
        ("upload-browser-icon", &asset_png, "asset-browser-icon-1"),
        ("upload-company-logo", &asset_png, "asset-company-logo-1"),
        ("upload-eula", &asset_html, "asset-eula-1"),
        ("upload-pac-file", &asset_pac, "asset-pac-file-1"),
        ("upload-web-app-icon", &asset_png, "asset-web-app-icon-1"),
    ] {
        let up = ok_json(
            &sandbox,
            &cli,
            &[
                "browser",
                "assets",
                sub,
                "--file",
                file.to_str().unwrap(),
                "--output",
                "json",
            ],
            RunOptions::new(),
        );
        assert_eq!(up["assetId"], expected_id, "assetId for {sub}: {up}");
        let g = state.lock().unwrap();
        assert!(
            g.last_multipart_ct
                .as_deref()
                .is_some_and(|ct| ct.starts_with("multipart/form-data; boundary=")),
            "expected multipart/form-data for {sub}"
        );
        assert!(
            g.last_multipart_body
                .as_deref()
                .is_some_and(|b| b.contains("name=\"file\"")),
            "expected multipart part name=file for {sub}"
        );
    }

    // 9. User Requests (4 ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-requests",
            "list",
            "--status",
            "pending",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-requests",
            "get",
            "req-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-requests",
            "action",
            "req-1",
            "--action",
            "approve",
            "--comment",
            "ok",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "user-requests",
            "revoke",
            "req-1",
            "--comment",
            "done",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 10. Evidences (4 preview ops; downloads return JSON status/URL)
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "evidences",
            "recordings",
            "list",
            "--user-id",
            "u-1",
            "--start-time",
            "2026-01-01T00:00:00Z",
            "--end-time",
            "2026-01-02T00:00:00Z",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let rec_dl = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "evidences",
            "recordings",
            "download",
            "sess-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert_eq!(rec_dl["jobStatus"], "COMPLETED");
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "evidences",
            "screenshots",
            "list",
            "--user-id",
            "u-1",
            "--start-time",
            "2026-01-01T00:00:00Z",
            "--end-time",
            "2026-01-02T00:00:00Z",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let shot_dl = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "evidences",
            "screenshots",
            "download",
            "evt-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert_eq!(shot_dl["evidenceType"], "screenshot");

    // 11. Integrations (7 ops + secret hygiene on stdin, file, response, and --debug log)
    let cs_l = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "integrations",
            "cloud-storage",
            "list",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert!(
        !cs_l.to_string().contains(MS_SECRET),
        "list must redact clientSecret"
    );
    assert_eq!(cs_l[0]["microsoft"]["clientSecret"], "[REDACTED]");

    let cs_g = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "integrations",
            "cloud-storage",
            "get",
            "prov-gcp-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert!(
        !cs_g.to_string().contains(GCP_SA_KEY),
        "get must redact serviceAccountKey"
    );
    assert_eq!(cs_g["google"]["serviceAccountKey"], "[REDACTED]");

    // Create with --client-secret-stdin + --debug: secret arrives at server, redacted in stdout/stderr/debug
    let cs_create_run = run(
        &cli,
        &sandbox,
        &[
            "browser",
            "integrations",
            "cloud-storage",
            "create",
            "--set-string",
            "microsoft.tenantId=t-1",
            "--client-secret-stdin",
            "--debug",
            "--output",
            "json",
        ],
        &RunOptions::new()
            .stdin(format!("{MS_SECRET}\n"))
            .allow_writes_under("home"),
    );
    assert_eq!(cs_create_run.code, 0, "stderr: {}", cs_create_run.stderr);
    assert!(!cs_create_run.stdout.contains(MS_SECRET));
    assert!(!cs_create_run.stderr.contains(MS_SECRET));
    assert_eq!(
        state
            .lock()
            .unwrap()
            .last_cloud_storage_body
            .as_ref()
            .unwrap()["microsoft"]["clientSecret"],
        MS_SECRET,
        "inbound clientSecret must reach API payload"
    );
    // Verify debug JSONL file never leaks MS_SECRET.
    let debug_dir = sandbox.root().join("home/.local/state/airs-cli/debug");
    for entry in std::fs::read_dir(&debug_dir).unwrap() {
        let content = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(
            !content.contains(MS_SECRET),
            "debug log leaked clientSecret"
        );
    }

    // Update with --service-account-key-file: key arrives at server, redacted in response
    let cs_upd = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "integrations",
            "cloud-storage",
            "update",
            "prov-gcp-1",
            "--set-string",
            "google.projectId=p-1",
            "--service-account-key-file",
            gcp_key_file.to_str().unwrap(),
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert!(!cs_upd.to_string().contains(GCP_SA_KEY));
    assert_eq!(
        state
            .lock()
            .unwrap()
            .last_cloud_storage_body
            .as_ref()
            .unwrap()["google"]["serviceAccountKey"],
        GCP_SA_KEY
    );

    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "integrations",
            "cloud-storage",
            "delete",
            "prov-gcp-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "integrations",
            "idp-application-sync",
            "list",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "integrations",
            "idp-application-sync",
            "get",
            "idp-1",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );

    // 12. Configuration Management (5 ops)
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "config",
            "pending-changes",
            "--entity-type",
            "pb_security_rule",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "config",
            "publish",
            "--description",
            "rollout",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "config",
            "partial-publish",
            "--entity-id",
            "ent-1",
            "--force",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    let _ = ok_json(
        &sandbox,
        &cli,
        &[
            "browser", "config", "discard", "--force", "--output", "json",
        ],
        RunOptions::new(),
    );

    // Export Terraform: stdout JSON & atomic --output-file
    let tf_json = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "config",
            "export-terraform",
            "--resource-type",
            "pb_user_group",
            "--include-baseline-rules",
            "false",
            "--output",
            "json",
        ],
        RunOptions::new(),
    );
    assert!(
        tf_json["terraform"]
            .as_str()
            .unwrap()
            .contains("pb_user_group.eng")
    );
    let tf_receipt = ok_json(
        &sandbox,
        &cli,
        &[
            "browser",
            "config",
            "export-terraform",
            "--output-file",
            tf_out.to_str().unwrap(),
            "--output",
            "json",
        ],
        allow_cwd(),
    );
    assert_eq!(tf_receipt["exported"], true);
    assert!(
        std::fs::read_to_string(&tf_out)
            .unwrap()
            .contains("import {")
    );

    // Verify ALL 78 distinct operations were hit on the loopback server!
    let g = state.lock().unwrap();
    let distinct: BTreeSet<(String, String)> = g.hits.iter().cloned().collect();
    assert_eq!(
        distinct.len(),
        78,
        "expected all 78 core browser ops hit, got {}: {:?}",
        distinct.len(),
        distinct
    );

    // Verify preview headers match SDK contract:
    for (op, expected) in [
        ("GET user_groups.members", Some("user-group-members")),
        ("GET application_tags.list", Some("application-tags")),
        ("POST application_tags.create", Some("application-tags")),
        (
            "POST application_tags.bulk_update",
            Some("application-tags"),
        ),
        ("GET application_tags.get", Some("application-tags")),
        ("PUT application_tags.update", Some("application-tags")),
        ("DELETE application_tags.delete", Some("application-tags")),
        ("POST assets.eula", Some("eula-upload")),
        ("POST assets.company-logo", None),
        ("GET evidences.recordings.list", Some("evidences")),
        ("GET evidences.recordings.download", Some("evidences")),
        ("GET evidences.screenshots.list", Some("evidences")),
        ("GET evidences.screenshots.download", Some("evidences")),
        ("POST config.partial_publish", Some("partial-publish")),
        ("POST config.discard", Some("discard-draft")),
        ("POST config.publish", None),
    ] {
        assert_eq!(
            g.previews.get(op).and_then(|o| o.as_deref()),
            expected,
            "preview header mismatch for {op}"
        );
    }
}

#[test]
fn browser_core_local_validation_exits_2_without_tenant() {
    let sandbox = Sandbox::new();
    let cli = airs();
    for args in [
        &["browser", "users", "list", "--output", "yaml"][..],
        &["browser", "users", "get", "../escape"],
        &["browser", "users", "list", "--order", "sideways"],
        &[
            "browser",
            "applications",
            "list",
            "--type",
            "custom",
            "--by-type",
            "saas",
        ],
        &[
            "browser",
            "user-requests",
            "action",
            "req-1",
            "--action",
            "bogus",
        ],
        &[
            "browser",
            "integrations",
            "cloud-storage",
            "create",
            "--client-secret-stdin",
            "--service-account-key-file",
            "k.json",
        ],
        &["browser", "devices", "delete", "--id", "d-1"],
        &["browser", "config", "discard"],
        &[
            "browser",
            "config",
            "export-terraform",
            "--include-baseline-rules",
            "maybe",
        ],
    ] {
        let r = run(&cli, &sandbox, args, &RunOptions::new());
        assert_eq!(
            r.code, 2,
            "expected exit 2 for {args:?}, got {} (stderr: {})",
            r.code, r.stderr
        );
    }
}
