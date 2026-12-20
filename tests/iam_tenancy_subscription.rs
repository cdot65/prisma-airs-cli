//! Loopback end-to-end integration tests for `scm-sdk 0.9.1` Wave A:
//! - `airs iam` (`service-accounts`, `users`, `roles`, `custom-roles`, `permissions`,
//!   `permission-sets`, `userinfo`, `scopes` delegate, `access-policies` delegate)
//! - `airs tenancy` (aliases `tsgs`, `tsg`)
//! - `airs subscription` (alias `subscriptions`: `instances`, `licenses`)
//! - Secret hygiene (`client_secret` written exclusively to `0600` `--secret-file`, never
//!   printed on stdout/stderr/`--debug`; `auth_code` & `extra.wildfire_api_key` redacted)
//! - `scm` alias parity and local exit-2 validation before reading any tenant.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

const TSG: &str = "1880179153";
const TOKEN: &str = "mock-wave-a-oauth-token";
const SA_CREATE_SECRET: &str = "FAKE-SA-CREATE-SECRET-99999";
const SA_RESET_SECRET: &str = "FAKE-SA-RESET-SECRET-88888";
const INST_AUTH_CODE: &str = "FAKE-AUTH-CODE-77777";
const INST_WF_KEY: &str = "FAKE-WILDFIRE-KEY-66666";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct MockState {
    service_accounts: Vec<Value>,
    custom_roles: Vec<Value>,
    tsgs: Vec<Value>,
    last_tsg_ancestors_query: Option<HashMap<String, String>>,
    last_tsg_children_query: Option<HashMap<String, String>>,
    last_permissions_query: Option<HashMap<String, String>>,
    last_instances_query: Option<HashMap<String, String>>,
    last_licenses_query: Option<HashMap<String, String>>,
    last_onboard_body: Option<Value>,
    last_create_free_body: Option<Value>,
    last_custom_role_put: Option<Value>,
}

impl MockState {
    fn seeded() -> Self {
        Self {
            service_accounts: vec![json!({
                "id": "sa-001",
                "name": "existing-sa",
                "client_id": "existing-sa@1880179153.iam.panserviceaccount.com",
                "tsg_id": TSG,
                "contact_email": "ops@example.test",
                "description": "Existing SA"
            })],
            custom_roles: vec![json!({
                "id": "audit_ro:1880179153",
                "name": "audit_ro",
                "label": "Audit Reader",
                "description": "Initial audit description",
                "tsg_id": TSG,
                "permissions": ["iam.role.list"],
                "permission_sets": [{"id": "iam_admin", "access_types": ["read"]}]
            })],
            tsgs: vec![
                json!({
                    "id": TSG,
                    "display_name": "Root Org",
                    "name": "root_org",
                    "support_contact": "root@example.test",
                    "vertical": "Technology"
                }),
                json!({
                    "id": "2000000001",
                    "display_name": "Child Prod",
                    "name": "child_prod",
                    "parent_id": TSG,
                    "support_contact": "prod@example.test",
                    "vertical": "Finance"
                }),
            ],
            ..Default::default()
        }
    }
}

type Shared = Arc<Mutex<MockState>>;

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

async fn token_handler() -> Json<Value> {
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

async fn sa_list(
    headers: HeaderMap,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let items = state.lock().unwrap().service_accounts.clone();
    Ok(Json(json!({"count": items.len(), "items": items})))
}

async fn sa_get(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let guard = state.lock().unwrap();
    guard
        .service_accounts
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn sa_create(
    headers: HeaderMap,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("new-sa")
        .to_owned();
    let stored = json!({
        "id": "sa-002",
        "name": name,
        "client_id": format!("{name}@{TSG}.iam.panserviceaccount.com"),
        "tsg_id": TSG,
        "contact_email": body.get("contact_email").cloned().unwrap_or(Value::Null),
        "description": body.get("description").cloned().unwrap_or(Value::Null),
    });
    state.lock().unwrap().service_accounts.push(stored.clone());
    let mut returned = stored;
    returned["client_secret"] = json!(SA_CREATE_SECRET);
    Ok((StatusCode::CREATED, Json(returned)))
}

async fn sa_update(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    let item = guard
        .service_accounts
        .iter_mut()
        .find(|i| i.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    if let Some(email) = body.get("contact_email") {
        item["contact_email"] = email.clone();
    }
    if let Some(desc) = body.get("description") {
        item["description"] = desc.clone();
    }
    Ok(Json(item.clone()))
}

async fn sa_reset(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let guard = state.lock().unwrap();
    let mut item = guard
        .service_accounts
        .iter()
        .find(|i| i.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .cloned()
        .ok_or(StatusCode::NOT_FOUND)?;
    item["client_secret"] = json!(SA_RESET_SECRET);
    Ok(Json(item))
}

async fn sa_delete(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(state): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    let before = guard.service_accounts.len();
    guard
        .service_accounts
        .retain(|i| i.get("id").and_then(Value::as_str) != Some(id.as_str()));
    if guard.service_accounts.len() < before {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

async fn sso_users_verify(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let exists = query.get("email").map(String::as_str) == Some("alice@example.test");
    Ok(Json(json!({"profile_exists": exists})))
}

async fn sso_users_create(
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    Ok((StatusCode::CREATED, Json(body)))
}

async fn roles_list(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "count": 2,
        "items": [
            {"name": "superuser", "label": "Superuser", "app_id": "iam", "description": "Full access"},
            {"name": "view_only_admin", "label": "View Only", "app_id": "iam", "description": "Read-only"}
        ]
    })))
}

async fn roles_get(
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "name": name,
        "label": "Superuser",
        "app_id": "iam",
        "description": "Full access",
        "permissions": ["iam.role.list"]
    })))
}

async fn custom_roles_list(
    headers: HeaderMap,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let items = state.lock().unwrap().custom_roles.clone();
    Ok(Json(json!({"count": items.len(), "items": items})))
}

async fn custom_roles_get(
    headers: HeaderMap,
    Path(name): Path<String>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state
        .lock()
        .unwrap()
        .custom_roles
        .iter()
        .find(|i| i.get("name").and_then(Value::as_str) == Some(name.as_str()))
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn custom_roles_create(
    headers: HeaderMap,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let name = body["name"].as_str().unwrap().to_owned();
    let mut created = body;
    created["id"] = json!(format!("{name}:{TSG}"));
    created["tsg_id"] = json!(TSG);
    state.lock().unwrap().custom_roles.push(created.clone());
    Ok((StatusCode::CREATED, Json(created)))
}

async fn custom_roles_update(
    headers: HeaderMap,
    Path(name): Path<String>,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    guard.last_custom_role_put = Some(body.clone());
    let item = guard
        .custom_roles
        .iter_mut()
        .find(|i| i.get("name").and_then(Value::as_str) == Some(name.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    if let Some(d) = body.get("description") {
        item["description"] = d.clone();
    }
    if let Some(l) = body.get("label") {
        item["label"] = l.clone();
    }
    if let Some(p) = body.get("permissions") {
        item["permissions"] = p.clone();
    }
    if let Some(ps) = body.get("permission_sets") {
        item["permission_sets"] = ps.clone();
    }
    Ok(Json(item.clone()))
}

async fn custom_roles_delete(
    headers: HeaderMap,
    Path(name): Path<String>,
    State(state): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    let before = guard.custom_roles.len();
    guard
        .custom_roles
        .retain(|i| i.get("name").and_then(Value::as_str) != Some(name.as_str()));
    if guard.custom_roles.len() < before {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

async fn permissions_list(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state.lock().unwrap().last_permissions_query = Some(query);
    Ok(Json(json!({
        "count": 1,
        "items": [{"name": "iam.role.list", "description": "List roles", "access_types": ["read"]}]
    })))
}

async fn permissions_get(
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "name": name,
        "description": "List roles",
        "access_types": ["read"],
        "allowed_apis": [{"method": "GET", "path": "/iam/v1/roles"}]
    })))
}

async fn permission_sets_list(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "count": 1,
        "items": [{"name": "iam_admin", "display_name": "IAM Admin", "supports_custom_roles": "true"}]
    })))
}

async fn permission_sets_get(
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "name": name,
        "display_name": "IAM Admin",
        "supports_custom_roles": "true",
        "permissions": ["iam.role.list"]
    })))
}

async fn userinfo_get(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "sub": "automation@1880179153.iam.panserviceaccount.com",
        "subname": "automation",
        "name": "Automation Service Account",
        "email": "ops@example.test"
    })))
}

async fn scopes_list(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "count": 1,
        "items": [{"id": format!("workspace_default:{TSG}"), "name": "workspace_default", "description": "Default", "resources": [], "tsg_id": TSG}]
    })))
}

async fn access_policies_list(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "count": 1,
        "items": [{
            "id": "11111111-1111-4111-8111-000000000001",
            "principal": "alice@example.test",
            "role": "superuser",
            "resource": format!("prn:{TSG}::::workspace_default")
        }]
    })))
}

async fn tsg_list(
    headers: HeaderMap,
    Query(_query): Query<HashMap<String, String>>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let items = state.lock().unwrap().tsgs.clone();
    Ok(Json(json!({"count": items.len(), "items": items})))
}

async fn tsg_get(
    headers: HeaderMap,
    Path(tsg_id): Path<String>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state
        .lock()
        .unwrap()
        .tsgs
        .iter()
        .find(|i| i.get("id").and_then(Value::as_str) == Some(tsg_id.as_str()))
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn tsg_create(
    headers: HeaderMap,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut created = body;
    created["id"] = json!("2000000002");
    state.lock().unwrap().tsgs.push(created.clone());
    Ok((StatusCode::CREATED, Json(created)))
}

async fn tsg_update(
    headers: HeaderMap,
    Path(tsg_id): Path<String>,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    let item = guard
        .tsgs
        .iter_mut()
        .find(|i| i.get("id").and_then(Value::as_str) == Some(tsg_id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    for k in ["display_name", "support_contact", "vertical"] {
        if let Some(v) = body.get(k) {
            item[k] = v.clone();
        }
    }
    Ok(Json(item.clone()))
}

async fn tsg_delete(
    headers: HeaderMap,
    Path(tsg_id): Path<String>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    let idx = guard
        .tsgs
        .iter()
        .position(|i| i.get("id").and_then(Value::as_str) == Some(tsg_id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    let removed = guard.tsgs.remove(idx);
    Ok(Json(removed))
}

async fn tsg_ancestors(
    headers: HeaderMap,
    Path(_tsg_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    guard.last_tsg_ancestors_query = Some(query);
    let items = guard.tsgs.clone();
    Ok(Json(json!({"count": items.len(), "items": items})))
}

async fn tsg_children(
    headers: HeaderMap,
    Path(_tsg_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    guard.last_tsg_children_query = Some(query);
    let items = vec![guard.tsgs[1].clone()];
    Ok(Json(json!({"count": items.len(), "items": items})))
}

async fn instances_list(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state.lock().unwrap().last_instances_query = Some(query);
    Ok(Json(json!([
        {
            "app_id": "prisma_access",
            "instance_id": "inst-001",
            "tsg_id": TSG,
            "region": "americas",
            "status": "ACTIVE",
            "license_name": "Prisma Access Enterprise",
            "auth_code": INST_AUTH_CODE,
            "extra": {
                "wildfire_api_key": INST_WF_KEY,
                "tier": "enterprise"
            }
        }
    ])))
}

async fn instances_post(
    headers: HeaderMap,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut guard = state.lock().unwrap();
    if body.is_array() {
        guard.last_onboard_body = Some(body);
        Ok((
            StatusCode::ACCEPTED,
            Json(json!({"job_id": "job-onboard-1"})),
        ))
    } else {
        guard.last_create_free_body = Some(body);
        Ok((
            StatusCode::ACCEPTED,
            Json(json!({
                "app_id": "strata_logging_service",
                "job_id": "job-free-1",
                "status": "PROVISIONING"
            })),
        ))
    }
}

async fn licenses_list(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state.lock().unwrap().last_licenses_query = Some(query);
    Ok(Json(json!([
        {
            "app_id": "prisma_access",
            "license_id": "LIC-9001",
            "claim_by": "ops@example.test",
            "claim_at": "2026-01-01T00:00:00Z",
            "licenses": [
                {
                    "app_id": "prisma_access",
                    "license_type": "MU",
                    "license_expiration": "2028-01-01",
                    "purchased_size": 1000,
                    "remaining_size": 500
                }
            ]
        }
    ])))
}

struct WaveAFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl WaveAFx {
    fn start() -> Self {
        let state = Arc::new(Mutex::new(MockState::seeded()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route("/auth/v1/oauth2/userinfo", get(userinfo_get))
            .route("/iam/v1/service_accounts", get(sa_list).post(sa_create))
            .route(
                "/iam/v1/service_accounts/{id}",
                get(sa_get).put(sa_update).delete(sa_delete),
            )
            .route(
                "/iam/v1/service_accounts/{id}/operations/reset",
                post(sa_reset),
            )
            .route(
                "/iam/v1/sso_users",
                get(sso_users_verify).post(sso_users_create),
            )
            .route("/iam/v1/roles", get(roles_list))
            .route("/iam/v1/roles/{name}", get(roles_get))
            .route(
                "/iam/v1/custom_roles",
                get(custom_roles_list).post(custom_roles_create),
            )
            .route(
                "/iam/v1/custom_roles/{name}",
                get(custom_roles_get)
                    .put(custom_roles_update)
                    .delete(custom_roles_delete),
            )
            .route("/iam/v1/permissions", get(permissions_list))
            .route("/iam/v1/permissions/{name}", get(permissions_get))
            .route("/iam/v1/permission_sets", get(permission_sets_list))
            .route("/iam/v1/permission_sets/{name}", get(permission_sets_get))
            .route("/iam/v1/scopes", get(scopes_list))
            .route("/iam/v1/access_policies", get(access_policies_list))
            .route(
                "/tenancy/v1/tenant_service_groups",
                get(tsg_list).post(tsg_create),
            )
            .route(
                "/tenancy/v1/tenant_service_groups/{tsg_id}",
                get(tsg_get).put(tsg_update).delete(tsg_delete),
            )
            .route(
                "/tenancy/v1/tenant_service_groups/{tsg_id}/operations/list_ancestors",
                post(tsg_ancestors),
            )
            .route(
                "/tenancy/v1/tenant_service_groups/{tsg_id}/operations/list_children",
                post(tsg_children),
            )
            .route(
                "/subscription/v1/instances",
                get(instances_list).post(instances_post),
            )
            .route("/subscription/v1/licenses", get(licenses_list))
            .with_state(state.clone());

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                let _ = axum::serve(listener, app)
                    .with_graceful_shutdown(async {
                        let _ = rx.await;
                    })
                    .await;
            });
        });

        let base = format!("http://{addr}");
        let sandbox = Sandbox::new();
        let mut toml = format!(
            "mgmtClientId = \"cid\"\n\
             mgmtClientSecret = \"FAKE-WAVE-A-CLIENT-SECRET\"\n\
             mgmtTsgId = \"{TSG}\"\n"
        );
        for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
            let url = match key {
                "mgmtTokenEndpoint" | "strataTokenEndpoint" => {
                    format!("{base}/oauth2/access_token")
                }
                "iamEndpoint" => format!("{base}/iam/v1"),
                "strataEndpoint" | "aiGwDataEndpoint" | "aiGwAdminEndpoint" => base.clone(),
                _ => format!("{base}/unused/{key}"),
            };
            toml.push_str(&format!("{key} = \"{url}\"\n"));
        }
        let index = airs_test_harness::store::index_toml(&[("dev", TSG)], Some("dev"));
        sandbox.write_store_raw(index.as_bytes(), 0o600);
        sandbox.write_tenant_file_raw("dev", toml.as_bytes(), 0o600);
        sandbox.add_secret("wave-a client secret", "FAKE-WAVE-A-CLIENT-SECRET");
        sandbox.add_secret("wave-a token", TOKEN);
        Self {
            sandbox,
            state,
            _shutdown: tx,
        }
    }

    fn run(&self, args: &[&str]) -> Run {
        run(&airs(), &self.sandbox, args, &RunOptions::new())
    }

    fn run_scm(&self, args: &[&str]) -> Run {
        run(&scm_bin(), &self.sandbox, args, &RunOptions::new())
    }

    fn run_writable(&self, args: &[&str]) -> Run {
        let opts = RunOptions::new()
            .allow_writes_under("cwd")
            .allow_writes_under("home")
            .allow_writes_under("state");
        run(&airs(), &self.sandbox, args, &opts)
    }

    fn cwd(&self) -> std::path::PathBuf {
        self.sandbox.root().join("cwd")
    }
}

#[test]
fn iam_full_crud_secret_hygiene_and_delegates() {
    let fx = WaveAFx::start();

    // 1. Service accounts list & get
    let listed = fx.run(&["iam", "service-accounts", "list", "--output", "json"]);
    assert_eq!(listed.code, 0, "stderr: {}", listed.stderr);
    let arr: Value = serde_json::from_str(&listed.stdout).unwrap();
    assert_eq!(arr[0]["id"], "sa-001");

    let fetched = fx.run_scm(&["iam", "sa", "get", "sa-001", "--output", "json"]);
    assert_eq!(fetched.code, 0, "stderr: {}", fetched.stderr);
    let obj: Value = serde_json::from_str(&fetched.stdout).unwrap();
    assert_eq!(obj["name"], "existing-sa");

    // 2. Service account create: secret written ONLY to 0600 --secret-file, never printed or logged
    let create_secret_path = fx.cwd().join("sa-create.secret");
    let created = fx.run_writable(&[
        "iam",
        "service-accounts",
        "create",
        "--name",
        "ci-bot",
        "--contact-email",
        "ci@example.test",
        "--description",
        "CI automation",
        "--secret-file",
        "sa-create.secret",
        "--debug",
        "--output",
        "json",
    ]);
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    assert!(!created.stdout.contains(SA_CREATE_SECRET));
    assert!(!created.stderr.contains(SA_CREATE_SECRET));
    let created_json: Value = serde_json::from_str(&created.stdout).unwrap();
    assert_eq!(created_json["id"], "sa-002");
    assert!(created_json.get("client_secret").is_none());
    assert!(
        created_json["secretFile"]
            .as_str()
            .unwrap()
            .contains("sa-create.secret")
    );
    let written = std::fs::read_to_string(&create_secret_path).unwrap();
    assert_eq!(written.trim(), SA_CREATE_SECRET);
    let mode = std::fs::metadata(&create_secret_path)
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "secret file must be 0600");

    // Verify debug log does not leak the secret
    let debug_dir = fx
        .sandbox
        .home()
        .join(".local")
        .join("state")
        .join("airs-cli")
        .join("debug");
    for entry in std::fs::read_dir(&debug_dir).unwrap() {
        let log = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!log.contains(SA_CREATE_SECRET), "debug log leaked secret!");
    }

    // Refuses to overwrite an existing --secret-file
    let overwrite = fx.run_writable(&[
        "iam",
        "service-accounts",
        "create",
        "--name",
        "dup",
        "--secret-file",
        "sa-create.secret",
    ]);
    assert_eq!(overwrite.code, 1);
    assert!(overwrite.stderr.contains("already exists"));

    // 3. Service account update & reset (0600 secret file) & delete
    let updated = fx.run(&[
        "iam",
        "service-accounts",
        "update",
        "sa-002",
        "--description",
        "Rotated desc",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let upd_json: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(upd_json["description"], "Rotated desc");

    let reset_secret_path = fx.cwd().join("sa-reset.secret");
    let reset = fx.run_writable(&[
        "iam",
        "service-accounts",
        "reset",
        "sa-002",
        "--secret-file",
        "sa-reset.secret",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(reset.code, 0, "stderr: {}", reset.stderr);
    assert!(!reset.stdout.contains(SA_RESET_SECRET));
    assert!(!reset.stderr.contains(SA_RESET_SECRET));
    assert_eq!(
        std::fs::read_to_string(&reset_secret_path).unwrap().trim(),
        SA_RESET_SECRET
    );
    assert_eq!(
        std::fs::metadata(&reset_secret_path)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    let deleted = fx.run(&[
        "iam",
        "service-accounts",
        "delete",
        "sa-002",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(deleted.code, 0, "stderr: {}", deleted.stderr);
    let del_json: Value = serde_json::from_str(&deleted.stdout).unwrap();
    assert_eq!(del_json["deleted"], true);

    // 4. SSO users verify & create
    let verified = fx.run(&[
        "iam",
        "users",
        "verify",
        "alice@example.test",
        "--output",
        "json",
    ]);
    assert_eq!(verified.code, 0, "stderr: {}", verified.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&verified.stdout).unwrap()["profile_exists"],
        true
    );

    let user_created = fx.run(&[
        "iam",
        "users",
        "create",
        "--email",
        "bob@example.test",
        "--firstname",
        "Bob",
        "--lastname",
        "Builder",
        "--output",
        "json",
    ]);
    assert_eq!(user_created.code, 0, "stderr: {}", user_created.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&user_created.stdout).unwrap()["email"],
        "bob@example.test"
    );

    // 5. Built-in roles list & get
    let roles = fx.run(&["iam", "roles", "list", "--output", "json"]);
    assert_eq!(roles.code, 0, "stderr: {}", roles.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&roles.stdout)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let role = fx.run(&["iam", "roles", "get", "superuser", "--output", "json"]);
    assert_eq!(role.code, 0, "stderr: {}", role.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&role.stdout).unwrap()["name"],
        "superuser"
    );

    // 6. Custom roles list, get, create, RMW update (preserves permissions!), delete
    let cr_create = fx.run(&[
        "iam",
        "custom-roles",
        "create",
        "--name",
        "sec_auditor",
        "--description",
        "Security auditor",
        "--label",
        "Sec Auditor",
        "--permission",
        "iam.role.list",
        "--permission-set",
        "iam_admin=read,write",
        "--output",
        "json",
    ]);
    assert_eq!(cr_create.code, 0, "stderr: {}", cr_create.stderr);
    let cr_json: Value = serde_json::from_str(&cr_create.stdout).unwrap();
    assert_eq!(cr_json["id"], format!("sec_auditor:{TSG}"));

    // RMW update: changing ONLY description preserves existing label/permissions/permission_sets!
    let cr_upd = fx.run(&[
        "iam",
        "custom-roles",
        "update",
        "audit_ro",
        "--description",
        "Updated RMW description",
        "--output",
        "json",
    ]);
    assert_eq!(cr_upd.code, 0, "stderr: {}", cr_upd.stderr);
    let put_body = fx
        .state
        .lock()
        .unwrap()
        .last_custom_role_put
        .clone()
        .unwrap();
    assert_eq!(put_body["description"], "Updated RMW description");
    assert_eq!(put_body["label"], "Audit Reader");
    assert_eq!(put_body["permissions"][0], "iam.role.list");
    assert_eq!(put_body["permission_sets"][0]["id"], "iam_admin");

    let cr_del = fx.run(&[
        "iam",
        "custom-roles",
        "delete",
        "sec_auditor",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(cr_del.code, 0, "stderr: {}", cr_del.stderr);

    // 7. Permissions & permission sets & userinfo
    let perms = fx.run(&[
        "iam",
        "permissions",
        "list",
        "--service",
        "iam",
        "--resource",
        "role",
        "--action",
        "list",
        "--output",
        "json",
    ]);
    assert_eq!(perms.code, 0, "stderr: {}", perms.stderr);
    let pq = fx
        .state
        .lock()
        .unwrap()
        .last_permissions_query
        .clone()
        .unwrap();
    assert_eq!(pq.get("service").map(String::as_str), Some("iam"));
    assert_eq!(pq.get("resource").map(String::as_str), Some("role"));
    assert_eq!(pq.get("action").map(String::as_str), Some("list"));

    let perm = fx.run(&[
        "iam",
        "permissions",
        "get",
        "iam.role.list",
        "--output",
        "json",
    ]);
    assert_eq!(perm.code, 0, "stderr: {}", perm.stderr);

    let psets = fx.run(&["iam", "permission-sets", "list", "--output", "json"]);
    assert_eq!(psets.code, 0, "stderr: {}", psets.stderr);
    let pset = fx.run(&[
        "iam",
        "permission-sets",
        "get",
        "iam_admin",
        "--output",
        "json",
    ]);
    assert_eq!(pset.code, 0, "stderr: {}", pset.stderr);

    let ui = fx.run(&["iam", "userinfo", "--output", "json"]);
    assert_eq!(ui.code, 0, "stderr: {}", ui.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&ui.stdout).unwrap()["subname"],
        "automation"
    );

    // 8. Delegated `iam scopes` and `iam access-policies`
    let sc = fx.run(&["iam", "scopes", "list", "--output", "json"]);
    assert_eq!(sc.code, 0, "stderr: {}", sc.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&sc.stdout).unwrap()[0]["name"],
        "workspace_default"
    );

    let ap = fx.run(&["iam", "access-policies", "list", "--output", "json"]);
    assert_eq!(ap.code, 0, "stderr: {}", ap.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&ap.stdout).unwrap()[0]["principal"],
        "alice@example.test"
    );
}

#[test]
fn tenancy_and_subscription_end_to_end_with_secret_redaction() {
    let fx = WaveAFx::start();

    // 1. Tenancy list, get, create, update, ancestors, children, delete + alias `tsgs`
    let list = fx.run_scm(&["tsgs", "list", "--hierarchy", "--output", "json"]);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&list.stdout)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let get_tsg = fx.run(&["tenancy", "get", TSG, "--output", "json"]);
    assert_eq!(get_tsg.code, 0, "stderr: {}", get_tsg.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&get_tsg.stdout).unwrap()["display_name"],
        "Root Org"
    );

    let created = fx.run(&[
        "tenancy",
        "create",
        "--display-name",
        "Child Staging",
        "--parent-id",
        TSG,
        "--support-contact",
        "stg@example.test",
        "--vertical",
        "Healthcare",
        "--output",
        "json",
    ]);
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&created.stdout).unwrap()["id"],
        "2000000002"
    );

    let updated = fx.run(&[
        "tenancy",
        "update",
        "2000000002",
        "--display-name",
        "Child Staging Renamed",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&updated.stdout).unwrap()["display_name"],
        "Child Staging Renamed"
    );

    let anc = fx.run(&[
        "tenancy",
        "ancestors",
        "2000000001",
        "--sort",
        "asc",
        "--include-self",
        "--fields",
        "display_name,parent_id",
        "--output",
        "json",
    ]);
    assert_eq!(anc.code, 0, "stderr: {}", anc.stderr);
    let aq = fx
        .state
        .lock()
        .unwrap()
        .last_tsg_ancestors_query
        .clone()
        .unwrap();
    assert_eq!(aq.get("sort").map(String::as_str), Some("asc"));
    assert_eq!(aq.get("include_self").map(String::as_str), Some("true"));
    assert_eq!(
        aq.get("fields").map(String::as_str),
        Some("display_name,parent_id")
    );

    let ch = fx.run(&[
        "tenancy",
        "children",
        TSG,
        "--hierarchy",
        "--include-self",
        "--output",
        "json",
    ]);
    assert_eq!(ch.code, 0, "stderr: {}", ch.stderr);
    let cq = fx
        .state
        .lock()
        .unwrap()
        .last_tsg_children_query
        .clone()
        .unwrap();
    assert_eq!(cq.get("hierarchy").map(String::as_str), Some("true"));
    assert_eq!(cq.get("include_self").map(String::as_str), Some("true"));

    let del = fx.run(&[
        "tenancy",
        "delete",
        "2000000002",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(del.code, 0, "stderr: {}", del.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&del.stdout).unwrap()["id"],
        "2000000002"
    );

    // 2. Subscription instances list redacts auth_code AND extra.wildfire_api_key
    let insts = fx.run(&[
        "subscription",
        "instances",
        "list",
        "--with-children",
        "--output",
        "json",
    ]);
    assert_eq!(insts.code, 0, "stderr: {}", insts.stderr);
    assert!(!insts.stdout.contains(INST_AUTH_CODE), "auth_code leaked!");
    assert!(
        !insts.stdout.contains(INST_WF_KEY),
        "wildfire_api_key leaked!"
    );
    let inst_json: Value = serde_json::from_str(&insts.stdout).unwrap();
    assert_eq!(inst_json[0]["auth_code"], "[REDACTED]");
    assert_eq!(inst_json[0]["extra"]["wildfire_api_key"], "[REDACTED]");
    assert_eq!(inst_json[0]["extra"]["tier"], "enterprise");
    let iq = fx
        .state
        .lock()
        .unwrap()
        .last_instances_query
        .clone()
        .unwrap();
    assert_eq!(iq.get("with_children").map(String::as_str), Some("true"));

    // 3. Subscription create-free & onboard (inline and --file)
    let free = fx.run(&[
        "subscription",
        "instances",
        "create-free",
        "--app-id",
        "strata_logging_service",
        "--support-account-id",
        "10001",
        "--support-account-name",
        "Acme Corp",
        "--region",
        "americas",
        "--accept-eula",
        "--output",
        "json",
    ]);
    assert_eq!(free.code, 0, "stderr: {}", free.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&free.stdout).unwrap()["job_id"],
        "job-free-1"
    );

    let onboard = fx.run(&[
        "subscription",
        "instances",
        "onboard",
        "--app-id",
        "prisma_access",
        "--allocation-type",
        "SHARED",
        "--license-id",
        "LIC-9001",
        "--platform-region",
        "americas",
        "--tenant-id",
        "2000000001",
        "--tsg-name",
        "child_prod",
        "--allocation",
        "prisma_access:MU:500",
        "--accept-eula",
        "--output",
        "json",
    ]);
    assert_eq!(onboard.code, 0, "stderr: {}", onboard.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&onboard.stdout).unwrap()["job_id"],
        "job-onboard-1"
    );
    let ob = fx.state.lock().unwrap().last_onboard_body.clone().unwrap();
    assert_eq!(ob[0]["allocation_type"], "SHARED");
    assert_eq!(ob[0]["allocation"][0]["allocation_size"], "500");

    // 4. Subscription licenses list (using `subscriptions` alias)
    let lics = fx.run_scm(&[
        "subscriptions",
        "licenses",
        "list",
        "--license-id",
        "LIC-9001",
        "--output",
        "json",
    ]);
    assert_eq!(lics.code, 0, "stderr: {}", lics.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&lics.stdout).unwrap()[0]["license_id"],
        "LIC-9001"
    );
    let lq = fx
        .state
        .lock()
        .unwrap()
        .last_licenses_query
        .clone()
        .unwrap();
    assert_eq!(lq.get("license_id").map(String::as_str), Some("LIC-9001"));
}

#[test]
fn local_validation_exits_2_without_reading_tenant() {
    let sb = Sandbox::new(); // No tenant configured!
    for args in [
        &["tenancy", "get", "not-numeric"][..],
        &["tenancy", "ancestors", "12345", "--sort", "sideways"],
        &["tenancy", "update", "12345"],
        &["tenancy", "delete", "12345"], // non-interactive without --force
        &["iam", "service-accounts", "delete", "sa-1"],
        &["iam", "service-accounts", "update", "sa-1"],
        &[
            "iam",
            "custom-roles",
            "create",
            "--name",
            "bad role",
            "--description",
            "x",
        ],
        &["iam", "custom-roles", "update", "audit_ro"],
        &[
            "subscription",
            "instances",
            "create-free",
            "--app-id",
            "a",
            "--support-account-id",
            "1",
            "--support-account-name",
            "n",
            "--region",
            "americas",
        ], // missing --accept-eula
        &["subscription", "instances", "onboard"],
    ] {
        let out = run(&airs(), &sb, args, &RunOptions::new());
        assert_eq!(
            out.code, 2,
            "expected exit 2 for {args:?}, got {} (stderr: {})",
            out.code, out.stderr
        );
    }
}
