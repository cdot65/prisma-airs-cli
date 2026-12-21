//! Loopback end-to-end tests for `airs strata mobile-agent` / `scm strata mobile-agent`
//! covering all 13 Prisma Access Mobile Agent / GlobalProtect services
//! (`docs/STRATA_CLI_DESIGN.md` §6), including the SASE-host Mobile Users `locations`
//! and `enablement` and the name-addressed `auth-settings` of scm-sdk 0.10.0.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run, spawn_pty};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-mobile-agent-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Debug, Clone)]
struct RecordedAuthMove {
    name: String,
    folder: Option<String>,
    body: Value,
}

#[derive(Debug, Clone)]
struct RecordedNamePut {
    resource: String,
    folder: Option<String>,
    body: Value,
}

struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    agent_versions: Vec<String>,
    global_settings: Value,
    global_settings_empty_update: bool,
    auth_moves: Vec<RecordedAuthMove>,
    name_puts: Vec<RecordedNamePut>,
    name_deletes: Vec<HashMap<String, String>>,
    auth_id_requests: u32,
    mu_locations: Vec<Value>,
    mu_locations_shape: &'static str,
    mu_locations_folders: Vec<Option<String>>,
    mu_locations_puts: Vec<Value>,
    mu_locations_put_empty: bool,
    mu_enabled: bool,
    mu_enable_requests: u32,
    mu_enable_posts: u32,
    mu_enable_post_json: bool,
    mu_enable_fail_post: bool,
    /// Every request the fixture server received, the token request included.
    requests: u32,
    next_id: u32,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            collections: BTreeMap::new(),
            agent_versions: vec!["6.2.5".into(), "6.3.0".into(), "6.3.1-c12".into()],
            global_settings: json!({
                "agent_version": "6.2.5",
                "enable_hip_collection": true
            }),
            global_settings_empty_update: false,
            auth_moves: Vec::new(),
            name_puts: Vec::new(),
            name_deletes: Vec::new(),
            auth_id_requests: 0,
            mu_locations: vec![json!({
                "region": [
                    {"name": "americas", "locations": ["us-east-1", "us-west-2"]},
                    {"name": "europe", "locations": ["eu-west-2"]}
                ]
            })],
            mu_locations_shape: "object",
            mu_locations_folders: Vec::new(),
            mu_locations_puts: Vec::new(),
            mu_locations_put_empty: false,
            mu_enabled: false,
            mu_enable_requests: 0,
            mu_enable_posts: 0,
            mu_enable_post_json: false,
            mu_enable_fail_post: false,
            requests: 0,
            next_id: 0,
        }
    }
}

impl Store {
    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-9400-{:012}", self.next_id)
    }
}

type Shared = Arc<Mutex<Store>>;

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

async fn count_requests(
    State(state): State<Shared>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    state.lock().unwrap().requests += 1;
    next.run(request).await
}

async fn token_handler() -> Json<Value> {
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

fn filter_items(items: &[Map<String, Value>], query: &HashMap<String, String>) -> Value {
    let filtered: Vec<Value> = items
        .iter()
        .filter(|item| {
            for key in ["folder", "name"] {
                if let Some(expected) = query.get(key)
                    && item.get(key).and_then(Value::as_str) != Some(expected.as_str())
                {
                    return false;
                }
            }
            true
        })
        .cloned()
        .map(Value::Object)
        .collect();
    let total = filtered.len();
    json!({"data": filtered, "limit": 200, "offset": 0, "total": total})
}

async fn get_agent_versions(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    Ok(Json(json!({"agent_versions": store.agent_versions})))
}

async fn get_global_settings(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    Ok(Json(store.global_settings.clone()))
}

async fn put_global_settings(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<axum::response::Response, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let Some(patch) = body.as_object() else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let current = store.global_settings.as_object_mut().unwrap();
    for (k, v) in patch {
        current.insert(k.clone(), v.clone());
    }
    if store.global_settings_empty_update {
        Ok(StatusCode::OK.into_response())
    } else {
        Ok(Json(store.global_settings.clone()).into_response())
    }
}

async fn post_auth_move(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(tail): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let Some(name) = tail.strip_suffix(":move") else {
        return Err(StatusCode::NOT_FOUND);
    };
    let mut store = state.lock().unwrap();
    store.auth_moves.push(RecordedAuthMove {
        name: name.to_owned(),
        folder: query.get("folder").cloned(),
        body,
    });
    Ok(StatusCode::OK)
}

async fn list_mobile_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let empty = Vec::new();
    let items = store.collections.get(&resource).unwrap_or(&empty);
    Ok(Json(filter_items(items, &query)))
}

async fn create_mobile_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    if let Some(folder) = query.get("folder")
        && !map.contains_key("folder")
    {
        map.insert("folder".into(), Value::String(folder.clone()));
    }
    let omit_id = matches!(
        resource.as_str(),
        "agent-profiles" | "tunnel-profiles" | "authentication-settings"
    );
    let mut store = state.lock().unwrap();
    if !omit_id {
        let id = store.alloc_uuid();
        map.insert("id".into(), Value::String(id));
    }
    store
        .collections
        .entry(resource)
        .or_default()
        .push(map.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn update_name_addressed_mobile_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    state.lock().unwrap().name_puts.push(RecordedNamePut {
        resource: resource.clone(),
        folder: query.get("folder").cloned(),
        body: body.clone(),
    });
    if let Some(folder) = query.get("folder")
        && !map.contains_key("folder")
    {
        map.insert("folder".into(), Value::String(folder.clone()));
    }
    let name = map
        .get("name")
        .and_then(Value::as_str)
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_owned();
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("name").and_then(Value::as_str) == Some(name.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    Ok(Json(Value::Object(map)))
}

async fn delete_name_addressed_mobile_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let name = query.get("name").ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    store.name_deletes.push(query.clone());
    let items = store
        .collections
        .get_mut(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let before = items.len();
    items.retain(|item| item.get("name").and_then(Value::as_str) != Some(name.as_str()));
    if items.len() == before {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

async fn get_mobile_resource_by_id(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let items = store
        .collections
        .get(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let found = items
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(Value::Object(found.clone())))
}

async fn update_mobile_resource_by_id(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    map.insert("id".into(), Value::String(id.clone()));
    if !map.contains_key("folder") {
        map.insert("folder".into(), Value::String("Mobile Users".into()));
    }
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    Ok(Json(Value::Object(map)))
}

async fn delete_mobile_resource_by_id(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let before = items.len();
    items.retain(|item| item.get("id").and_then(Value::as_str) != Some(id.as_str()));
    if items.len() == before {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

async fn auth_settings_by_id(State(state): State<Shared>, headers: HeaderMap) -> StatusCode {
    if check_auth(&headers).is_err() {
        return StatusCode::UNAUTHORIZED;
    }
    state.lock().unwrap().auth_id_requests += 1;
    StatusCode::NOT_FOUND
}

async fn get_mu_locations(
    State(state): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store
        .mu_locations_folders
        .push(query.get("folder").cloned());
    let items = store.mu_locations.clone();
    let body = match store.mu_locations_shape {
        "array" => Value::Array(items),
        "envelope" => {
            json!({"data": items.clone(), "limit": 200, "offset": 0, "total": items.len()})
        }
        _ => items.first().cloned().unwrap_or_else(|| json!({})),
    };
    Ok(Json(body))
}

async fn put_mu_locations(
    State(state): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<axum::response::Response, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store
        .mu_locations_folders
        .push(query.get("folder").cloned());
    store.mu_locations_puts.push(body.clone());
    store.mu_locations = vec![body.clone()];
    if store.mu_locations_put_empty {
        Ok(StatusCode::OK.into_response())
    } else {
        Ok(Json(body).into_response())
    }
}

async fn get_mu_enable(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.mu_enable_requests += 1;
    Ok(Json(json!({"enabled": store.mu_enabled})))
}

async fn post_mu_enable(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<axum::response::Response, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.mu_enable_requests += 1;
    store.mu_enable_posts += 1;
    if store.mu_enable_fail_post {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    store.mu_enabled = true;
    if store.mu_enable_post_json {
        Ok((StatusCode::CREATED, Json(json!({"enabled": true}))).into_response())
    } else {
        Ok(StatusCode::CREATED.into_response())
    }
}

struct MobileAgentFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl MobileAgentFx {
    fn start() -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route(
                "/config/mobile-agent/v1/agent-versions",
                get(get_agent_versions),
            )
            .route(
                "/config/mobile-agent/v1/global-settings",
                get(get_global_settings).put(put_global_settings),
            )
            .route(
                "/config/mobile-agent/v1/authentication-settings/{tail}",
                get(auth_settings_by_id)
                    .put(auth_settings_by_id)
                    .delete(auth_settings_by_id)
                    .post(post_auth_move),
            )
            .route(
                "/sse/config/v1/mobile-agent/locations",
                get(get_mu_locations).put(put_mu_locations),
            )
            .route(
                "/sse/config/v1/mobile-agent/enable",
                get(get_mu_enable).post(post_mu_enable),
            )
            .route(
                "/config/mobile-agent/v1/{resource}",
                get(list_mobile_resource)
                    .post(create_mobile_resource)
                    .put(update_name_addressed_mobile_resource)
                    .delete(delete_name_addressed_mobile_resource),
            )
            .route(
                "/config/mobile-agent/v1/{resource}/{id}",
                get(get_mobile_resource_by_id)
                    .put(update_mobile_resource_by_id)
                    .delete(delete_mobile_resource_by_id),
            )
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                count_requests,
            ))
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
        let mut tenant = format!(
            "mgmtClientId = \"cid-{TSG}\"\n\
             mgmtClientSecret = \"FAKE-SECRET-{TSG}\"\n\
             mgmtTsgId = \"{TSG}\"\n"
        );
        for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
            let value = match key {
                "strataEndpoint" => base.clone(),
                "strataTokenEndpoint" | "mgmtTokenEndpoint" => {
                    format!("{base}/oauth2/access_token")
                }
                _ => format!("{base}/unused/{key}"),
            };
            tenant.push_str(&format!("{key} = \"{value}\"\n"));
        }
        let index = airs_test_harness::store::index_toml(&[("prod", TSG)], Some("prod"));
        sandbox.write_store_raw(index.as_bytes(), 0o600);
        sandbox.write_tenant_file_raw("prod", tenant.as_bytes(), 0o600);
        sandbox.add_secret("strata client secret", &format!("FAKE-SECRET-{TSG}"));
        sandbox.add_secret("strata bearer token", TOKEN);

        Self {
            sandbox,
            state,
            _shutdown: tx,
        }
    }

    fn run(&self, args: &[&str]) -> Run {
        let state_home = airs_test_harness::debug_log::xdg_state_home(&self.sandbox);
        run(
            &airs(),
            &self.sandbox,
            args,
            &RunOptions::new().env("XDG_STATE_HOME", state_home.to_string_lossy().as_ref()),
        )
    }

    fn run_with_stdin(&self, args: &[&str], stdin: &str) -> Run {
        let state_home = airs_test_harness::debug_log::xdg_state_home(&self.sandbox);
        run(
            &airs(),
            &self.sandbox,
            args,
            &RunOptions::new()
                .env("XDG_STATE_HOME", state_home.to_string_lossy().as_ref())
                .stdin(stdin),
        )
    }

    fn run_write(&self, args: &[&str]) -> Run {
        let state_home = airs_test_harness::debug_log::xdg_state_home(&self.sandbox);
        run(
            &airs(),
            &self.sandbox,
            args,
            &RunOptions::new()
                .env("XDG_STATE_HOME", state_home.to_string_lossy().as_ref())
                .allow_writes_under("cwd"),
        )
    }

    fn run_scm(&self, args: &[&str]) -> Run {
        let state_home = airs_test_harness::debug_log::xdg_state_home(&self.sandbox);
        run(
            &scm_bin(),
            &self.sandbox,
            args,
            &RunOptions::new().env("XDG_STATE_HOME", state_home.to_string_lossy().as_ref()),
        )
    }
}

fn extract_debug_log(stderr: &str) -> String {
    let line = stderr
        .lines()
        .find(|l| l.contains("Debug: API log"))
        .expect("expected --debug log path on stderr");
    let path = line
        .split('→')
        .nth(1)
        .expect("expected arrow separator in debug log line")
        .trim();
    std::fs::read_to_string(path).expect("debug log file should be readable")
}

#[test]
fn agent_profiles_crud_and_secret_redaction() {
    let fx = MobileAgentFx::start();
    let passcode = "FAKE-GP-PASSCODE-3319";
    let uninstall_pw = "FAKE-GP-UNINSTALL-7742";
    let uninstall_file = fx.sandbox.cwd().join("gp-uninstall.txt");
    std::fs::write(&uninstall_file, format!("{uninstall_pw}\n")).unwrap();

    let created = fx.run_with_stdin(
        &[
            "strata",
            "mobile-agent",
            "agent-profiles",
            "create",
            "--name",
            "corp-endpoints",
            "--os",
            "Windows,Mac",
            "--source-user",
            "any",
            "--save-user-credentials",
            "1",
            "--passcode-stdin",
            "--uninstall-password-file",
            uninstall_file.to_str().unwrap(),
            "--debug",
            "--output",
            "json",
        ],
        &format!("{passcode}\n"),
    );
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    let body: Value = serde_json::from_str(&created.stdout).unwrap();
    assert_eq!(body["name"], "corp-endpoints");
    assert_eq!(body["folder"], "Mobile Users");
    assert_eq!(body["agent_ui"]["passcode"], passcode);
    assert_eq!(body["agent_ui"]["uninstall_password"], uninstall_pw);
    let debug = extract_debug_log(&created.stderr);
    assert!(
        !debug.contains(passcode),
        "passcode leaked into --debug log"
    );
    assert!(
        !debug.contains(uninstall_pw),
        "uninstall password leaked into --debug log"
    );

    let updated = fx.run(&[
        "strata",
        "gp",
        "agent-profile",
        "update",
        "corp-endpoints",
        "--add-os",
        "Linux",
        "--remove-os",
        "Windows",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let upd: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(upd["os"], json!(["Mac", "Linux"]));

    let del = fx.run(&[
        "strata",
        "mobile-agent",
        "agent-profiles",
        "delete",
        "corp-endpoints",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(del.code, 0, "stderr: {}", del.stderr);
}

#[test]
fn agent_versions_and_global_settings_including_empty_200_update() {
    let fx = MobileAgentFx::start();

    let listed = fx.run(&[
        "strata",
        "mobile",
        "agent-versions",
        "list",
        "--output",
        "json",
    ]);
    assert_eq!(listed.code, 0, "stderr: {}", listed.stderr);
    let versions: Value = serde_json::from_str(&listed.stdout).unwrap();
    assert_eq!(versions, json!(["6.2.5", "6.3.0", "6.3.1-c12"]));

    let got = fx.run(&[
        "strata",
        "mobile-agent",
        "agent-versions",
        "get",
        "6.3.1-C12",
        "--output",
        "json",
    ]);
    assert_eq!(got.code, 0, "stderr: {}", got.stderr);
    let item: Value = serde_json::from_str(&got.stdout).unwrap();
    assert_eq!(item["version"], "6.3.1-c12");

    let gs_get = fx.run(&[
        "strata",
        "mobile-agent",
        "global-settings",
        "get",
        "--output",
        "json",
    ]);
    assert_eq!(gs_get.code, 0, "stderr: {}", gs_get.stderr);
    let gs: Value = serde_json::from_str(&gs_get.stdout).unwrap();
    assert_eq!(gs["agent_version"], "6.2.5");

    // Flip server to return empty 200 OK on PUT to exercise Option<GlobalSettingsResponseModel> fallback.
    fx.state.lock().unwrap().global_settings_empty_update = true;
    let gs_upd = fx.run(&[
        "strata",
        "mobile-agent",
        "global-settings",
        "update",
        "--agent-version",
        "6.3.0",
        "--manual-gateway-region",
        r#"{"name":"us-west","locations":["us-west-1"]}"#,
        "--output",
        "json",
    ]);
    assert_eq!(gs_upd.code, 0, "stderr: {}", gs_upd.stderr);
    let upd: Value = serde_json::from_str(&gs_upd.stdout).unwrap();
    assert_eq!(upd["agent_version"], "6.3.0");
    assert_eq!(upd["manual_gateway"]["region"][0]["name"], "us-west");
}

#[test]
fn auth_settings_are_addressed_by_name_without_id_routes() {
    let fx = MobileAgentFx::start();

    for (name, profile, os) in [
        ("corp-sso", "okta-auth", "Any"),
        ("fallback-auth", "local-auth", "Windows"),
    ] {
        let created = fx.run(&[
            "strata",
            "mobile-agent",
            "auth-settings",
            "create",
            "--name",
            name,
            "--authentication-profile",
            profile,
            "--os",
            os,
            "--output",
            "json",
        ]);
        created.assert_success();
        assert_eq!(created.json()["name"], name);
    }

    let got = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "get",
        "corp-sso",
        "--output",
        "json",
    ]);
    got.assert_success();
    assert_eq!(got.json()["authentication_profile"], "okta-auth");

    let listed = fx.run(&[
        "strata",
        "mobile-agent",
        "authentication-settings",
        "list",
        "--output",
        "json",
    ]);
    listed.assert_success();
    assert_eq!(listed.json().as_array().unwrap().len(), 2);

    let updated = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "update",
        "corp-sso",
        "--authentication-profile",
        "okta-v2",
        "--os",
        "Mac",
        "--output",
        "json",
    ]);
    updated.assert_success();
    assert_eq!(updated.json()["authentication_profile"], "okta-v2");
    {
        let store = fx.state.lock().unwrap();
        let put = store.name_puts.last().unwrap();
        assert_eq!(put.resource, "authentication-settings");
        assert_eq!(put.folder.as_deref(), Some("Mobile Users"));
        assert_eq!(put.body["name"], "corp-sso");
        assert_eq!(put.body["authentication_profile"], "okta-v2");
        assert_eq!(put.body["os"], "Mac");
        assert!(put.body.get("folder").is_none(), "{}", put.body);
        assert!(put.body.get("id").is_none(), "{}", put.body);
    }

    let moved = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "move",
        "corp-sso",
        "--destination",
        "before",
        "--destination-rule",
        "fallback-auth",
        "--output",
        "json",
    ]);
    moved.assert_success();
    {
        let moves = fx.state.lock().unwrap().auth_moves.clone();
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].name, "corp-sso");
        assert_eq!(moves[0].folder.as_deref(), Some("Mobile Users"));
        assert_eq!(moves[0].body["where"], "before");
        assert_eq!(moves[0].body["destination"], "fallback-auth");
    }

    // A UUID-shaped reference is a name like any other: a miss exits 1 with a hint.
    let by_uuid = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "get",
        "35fb1b16-e94a-48ce-861e-55eb136b6069",
    ]);
    by_uuid.assert_code(1);
    assert!(
        by_uuid.stderr.contains("addressed by name"),
        "{}",
        by_uuid.stderr
    );

    let deleted = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "delete",
        "corp-sso",
        "--force",
        "--output",
        "json",
    ]);
    deleted.assert_success();
    assert_eq!(deleted.json()["deleted"], true);
    assert_eq!(deleted.json()["name"], "corp-sso");
    {
        let store = fx.state.lock().unwrap();
        let query = store.name_deletes.last().unwrap();
        assert_eq!(query.get("name").map(String::as_str), Some("corp-sso"));
        assert_eq!(
            query.get("folder").map(String::as_str),
            Some("Mobile Users")
        );
        assert_eq!(store.auth_id_requests, 0, "no /{{id}} request is ever sent");
    }
}

#[test]
fn auth_settings_usage_errors_exit_2() {
    let fx = MobileAgentFx::start();
    let cases: [&[&str]; 4] = [
        // Renaming is impossible when the name is the address.
        &["update", "corp-sso", "--name", "renamed"],
        &["move", "corp-sso", "--destination", "before"],
        &[
            "move",
            "corp-sso",
            "--destination",
            "top",
            "--destination-rule",
            "fallback-auth",
        ],
        &["get", " "],
    ];
    for case in cases {
        let mut args = vec!["strata", "mobile-agent", "auth-settings"];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
    }
    assert_eq!(fx.state.lock().unwrap().auth_id_requests, 0);
}

#[test]
fn auth_settings_delete_without_force_off_a_terminal_exits_2_before_any_request() {
    let fx = MobileAgentFx::start();
    let refused = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "delete",
        "corp-sso",
    ]);
    refused.assert_code(2);
    assert!(
        refused.stderr.contains(
            "refusing to delete Strata auth-setting without --force in non-interactive mode"
        ),
        "{}",
        refused.stderr
    );
    assert!(refused.stdout.is_empty(), "{}", refused.stdout);
    // Refused while planning: no token is minted and nothing is read or deleted.
    let store = fx.state.lock().unwrap();
    assert_eq!(store.requests, 0);
    assert!(store.name_deletes.is_empty());
}

#[test]
fn auth_settings_delete_prompts_on_a_terminal() {
    for (answer, deletes) in [(&b"n\n"[..], 0), (&b"y\n"[..], 1)] {
        let fx = MobileAgentFx::start();
        fx.run(&[
            "strata",
            "mobile-agent",
            "auth-settings",
            "create",
            "--name",
            "corp-sso",
            "--authentication-profile",
            "okta-auth",
        ])
        .assert_success();
        let mut session = spawn_pty(
            &airs(),
            &fx.sandbox,
            &[
                "strata",
                "mobile-agent",
                "auth-settings",
                "delete",
                "corp-sso",
            ],
            &RunOptions::new(),
        );
        session.expect("? Delete Strata auth-setting 'corp-sso'? (y/N) ");
        assert!(fx.state.lock().unwrap().name_deletes.is_empty());
        session.send(answer);
        let out = session.wait();
        out.run.assert_success();
        assert_eq!(
            fx.state.lock().unwrap().name_deletes.len(),
            deletes,
            "{answer:?}"
        );
    }
}

#[test]
fn auth_settings_update_refuses_a_rename_before_any_request() {
    let fx = MobileAgentFx::start();
    let renamed = fx.sandbox.cwd().join("renamed.json");
    std::fs::write(
        &renamed,
        serde_json::to_vec(&json!({"name": "other-sso", "os": "Mac"})).unwrap(),
    )
    .unwrap();
    let renamed = renamed.to_string_lossy().into_owned();
    let cases: [(&[&str], &str); 4] = [
        (&["--set", "name=other-sso"], "--set"),
        (&["--set-string", "name=other-sso"], "--set-string"),
        (&["--set", "name.first=x"], "--set"),
        (&["--file", &renamed], "--file"),
    ];
    for (case, source) in cases {
        let mut args = vec![
            "strata",
            "mobile-agent",
            "auth-settings",
            "update",
            "corp-sso",
        ];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
        assert!(
            ran.stderr.contains("cannot be renamed"),
            "{args:?}: {}",
            ran.stderr
        );
        assert!(ran.stderr.contains(source), "{args:?}: {}", ran.stderr);
        assert!(ran.stderr.contains("create"), "{args:?}: {}", ran.stderr);
    }
    let store = fx.state.lock().unwrap();
    assert_eq!(store.requests, 0, "refused before the tenant is read");
    assert!(store.name_puts.is_empty());
}

#[test]
fn auth_settings_update_accepts_the_same_name() {
    let fx = MobileAgentFx::start();
    fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "create",
        "--name",
        "corp-sso",
        "--authentication-profile",
        "okta-auth",
        "--os",
        "Any",
    ])
    .assert_success();
    let same = fx.sandbox.cwd().join("same.json");
    std::fs::write(
        &same,
        serde_json::to_vec(&json!({"name": "corp-sso", "os": "Mac"})).unwrap(),
    )
    .unwrap();
    let same = same.to_string_lossy().into_owned();

    let updated = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "update",
        "corp-sso",
        "--file",
        &same,
        "--set",
        "name=corp-sso",
        "--set-string",
        "authentication_profile=okta-v2",
        "--output",
        "json",
    ]);
    updated.assert_success();
    assert_eq!(updated.json()["name"], "corp-sso");
    let store = fx.state.lock().unwrap();
    assert_eq!(store.name_puts.len(), 1);
    let put = &store.name_puts[0].body;
    assert_eq!(put["name"], "corp-sso");
    assert_eq!(put["os"], "Mac");
    assert_eq!(put["authentication_profile"], "okta-v2");
}

#[test]
fn auth_settings_backup_and_load_match_by_name() {
    let fx = MobileAgentFx::start();
    let created = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "create",
        "--name",
        "fallback-auth",
        "--authentication-profile",
        "local-auth",
        "--os",
        "Windows",
    ]);
    created.assert_success();

    let backup = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "backup",
        "--format",
        "json",
    ]);
    backup.assert_success();
    assert!(backup.stdout.contains("fallback-auth"), "{}", backup.stdout);

    let path = fx.sandbox.cwd().join("auth-settings.yaml");
    std::fs::write(
        &path,
        "auth_settings:\n  - name: fallback-auth\n    authentication_profile: local-v2\n    os: Mac\n  - name: new-auth\n    authentication_profile: saml-auth\n    os: Any\n",
    )
    .unwrap();
    let dry = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "load",
        "--file",
        path.to_str().unwrap(),
        "--on-conflict",
        "update",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert!(fx.state.lock().unwrap().name_puts.is_empty());

    let loaded = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "load",
        "--file",
        path.to_str().unwrap(),
        "--on-conflict",
        "update",
        "--output",
        "json",
    ]);
    loaded.assert_success();
    let store = fx.state.lock().unwrap();
    assert_eq!(store.name_puts.len(), 1);
    let put = &store.name_puts[0];
    assert_eq!(put.folder.as_deref(), Some("Mobile Users"));
    assert_eq!(put.body["name"], "fallback-auth");
    assert_eq!(put.body["authentication_profile"], "local-v2");
    assert!(put.body.get("folder").is_none(), "{}", put.body);
    let names: Vec<&str> = store.collections["authentication-settings"]
        .iter()
        .filter_map(|item| item.get("name").and_then(Value::as_str))
        .collect();
    assert_eq!(names, ["fallback-auth", "new-auth"]);
    assert_eq!(store.auth_id_requests, 0);
}

#[test]
fn mobile_users_locations_get_reads_every_wire_shape() {
    let fx = MobileAgentFx::start();
    let expected = json!({
        "region": [
            {"name": "americas", "locations": ["us-east-1", "us-west-2"]},
            {"name": "europe", "locations": ["eu-west-2"]}
        ]
    });
    for (shape, command) in [
        ("object", "locations"),
        ("array", "mobile-users-locations"),
        ("envelope", "location"),
    ] {
        fx.state.lock().unwrap().mu_locations_shape = shape;
        let got = fx.run(&["strata", "mobile-agent", command, "get", "--output", "json"]);
        got.assert_success();
        assert_eq!(got.json(), expected, "{shape}");
    }

    let listed = fx.run(&["strata", "gp", "locations", "list", "--output", "table"]);
    listed.assert_success();
    assert!(listed.stdout.contains("americas"), "{}", listed.stdout);
    assert!(
        listed.stdout.contains("us-east-1, us-west-2"),
        "{}",
        listed.stdout
    );

    let folders = fx.state.lock().unwrap().mu_locations_folders.clone();
    assert_eq!(folders.len(), 4);
    assert!(folders.iter().all(|f| f.as_deref() == Some("Mobile Users")));

    let via_scm = fx.run_scm(&[
        "strata",
        "mobile-agent",
        "locations",
        "get",
        "--output",
        "json",
    ]);
    via_scm.assert_success();
    assert_eq!(via_scm.json(), expected);
}

#[test]
fn mobile_users_locations_update_edits_regions_and_locations() {
    let fx = MobileAgentFx::start();

    let edited = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--add-location",
        "americas:us-central-1",
        "--add-location",
        "apac:ap-southeast-1",
        "--remove-location",
        "europe:eu-west-2",
        "--output",
        "json",
    ]);
    edited.assert_success();
    let expected = json!({
        "region": [
            {"name": "americas", "locations": ["us-east-1", "us-west-2", "us-central-1"]},
            {"name": "apac", "locations": ["ap-southeast-1"]}
        ]
    });
    assert_eq!(edited.json(), expected);
    {
        let store = fx.state.lock().unwrap();
        assert_eq!(store.mu_locations_puts, vec![expected.clone()]);
        assert_eq!(
            store.mu_locations_folders.last().unwrap().as_deref(),
            Some("Mobile Users")
        );
    }

    // An empty 200 answer falls back to the body that was sent.
    fx.state.lock().unwrap().mu_locations_put_empty = true;
    let replaced = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--region",
        r#"name=europe,locations=["eu-central-1"]"#,
        "--output",
        "json",
    ]);
    replaced.assert_success();
    let replaced_body = json!({"region": [{"name": "europe", "locations": ["eu-central-1"]}]});
    assert_eq!(replaced.json(), replaced_body);

    let added = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--add-region",
        r#"{"name":"apac","locations":["ap-northeast-1"]}"#,
        "--remove-region",
        "europe",
        "--output",
        "json",
    ]);
    added.assert_success();
    assert_eq!(
        added.json(),
        json!({"region": [{"name": "apac", "locations": ["ap-northeast-1"]}]})
    );

    let dry = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--add-location",
        "apac:ap-south-1",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    let plan = dry.json();
    assert_eq!(plan["dryRun"], true);
    assert_eq!(plan["resource"], "mobile-users-locations");
    assert_eq!(plan["changed"], json!(["region"]));
    assert_eq!(
        plan["request"],
        json!({"region": [{"name": "apac", "locations": ["ap-northeast-1", "ap-south-1"]}]})
    );
    assert_eq!(fx.state.lock().unwrap().mu_locations_puts.len(), 3);
}

#[test]
fn mobile_users_locations_refuses_incremental_edits_on_an_ambiguous_read() {
    let fx = MobileAgentFx::start();
    {
        let mut store = fx.state.lock().unwrap();
        store.mu_locations_shape = "envelope";
        store
            .mu_locations
            .push(json!({"region": [{"name": "apac", "locations": ["ap-south-1"]}]}));
    }
    let got = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "get",
        "--output",
        "json",
    ]);
    got.assert_success();
    assert_eq!(got.json().as_array().unwrap().len(), 2);

    let refused = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--add-location",
        "apac:ap-east-1",
    ]);
    refused.assert_code(1);
    assert!(refused.stderr.contains("--region"), "{}", refused.stderr);
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());
}

#[test]
fn mobile_users_locations_clear_regions_sends_an_empty_region_list() {
    let fx = MobileAgentFx::start();

    // --dry-run reads, never prompts and sends nothing.
    let dry = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--clear-regions",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(
        dry.json(),
        json!({
            "dryRun": true,
            "resource": "mobile-users-locations",
            "changed": ["region"],
            "request": {"region": []}
        })
    );
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());

    let cleared = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--clear-regions",
        "--force",
        "--output",
        "json",
    ]);
    cleared.assert_success();
    assert_eq!(cleared.json(), json!({"region": []}));
    {
        let store = fx.state.lock().unwrap();
        assert_eq!(store.mu_locations_puts, vec![json!({"region": []})]);
        assert_eq!(
            store.mu_locations_folders.last().unwrap().as_deref(),
            Some("Mobile Users")
        );
    }

    // Already empty: nothing to change, so no second PUT.
    let again = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--clear-regions",
        "--force",
        "--output",
        "json",
    ]);
    again.assert_success();
    assert_eq!(again.json(), json!({"region": []}));
    assert_eq!(fx.state.lock().unwrap().mu_locations_puts.len(), 1);
}

#[test]
fn mobile_users_locations_emptying_every_region_needs_force_off_a_terminal() {
    let fx = MobileAgentFx::start();
    let file = fx.sandbox.root().join("no-regions.json");
    std::fs::write(&file, r#"{"region": []}"#).unwrap();
    let file = file.to_string_lossy().into_owned();

    // --clear-regions is refused before the tenant is read.
    let refused = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--clear-regions",
    ]);
    refused.assert_code(2);
    assert!(refused.stderr.contains("--force"), "{}", refused.stderr);
    assert!(fx.state.lock().unwrap().mu_locations_folders.is_empty());

    // Every other way of emptying the list is refused once the read shows it would.
    let cases: [&[&str]; 5] = [
        &["--set", "region=[]"],
        &["--clear", "region"],
        &["--file", &file],
        &["--remove-region", "americas,europe"],
        &[
            "--remove-location",
            "americas:us-east-1",
            "--remove-location",
            "americas:us-west-2",
            "--remove-region",
            "europe",
        ],
    ];
    for case in cases {
        let mut args = vec!["strata", "mobile-agent", "locations", "update"];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
        assert!(ran.stderr.contains("--force"), "{args:?}: {}", ran.stderr);
    }
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());

    // --force sends the empty list; `--clear region` means the same as `--set region=[]`.
    let forced = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--clear",
        "region",
        "--force",
        "--output",
        "json",
    ]);
    forced.assert_success();
    assert_eq!(
        fx.state.lock().unwrap().mu_locations_puts,
        vec![json!({"region": []})]
    );
}

#[test]
fn mobile_users_locations_clear_regions_conflicts_exit_2_before_any_request() {
    let fx = MobileAgentFx::start();
    let cases: [&[&str]; 8] = [
        &["--region", r#"name=apac,locations=["ap-south-1"]"#],
        &["--add-region", r#"name=apac,locations=["ap-south-1"]"#],
        &["--remove-region", "americas"],
        &["--add-location", "apac:ap-south-1"],
        &["--remove-location", "americas:us-east-1"],
        &["--set", "region=[]"],
        &["--clear", "region"],
        &["--file", "regions.json"],
    ];
    for case in cases {
        let mut args = vec![
            "strata",
            "mobile-agent",
            "locations",
            "update",
            "--clear-regions",
            "--force",
        ];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
        assert!(
            ran.stderr.contains("--clear-regions"),
            "{args:?}: {}",
            ran.stderr
        );
    }
    assert!(fx.state.lock().unwrap().mu_locations_folders.is_empty());
}

#[test]
fn mobile_users_locations_clear_regions_prompts_on_a_terminal() {
    for (answer, puts) in [(&b"n\n"[..], 0), (&b"y\n"[..], 1)] {
        let fx = MobileAgentFx::start();
        let mut session = spawn_pty(
            &airs(),
            &fx.sandbox,
            &[
                "strata",
                "mobile-agent",
                "locations",
                "update",
                "--clear-regions",
            ],
            &RunOptions::new(),
        );
        session
            .expect("? Deselect every GlobalProtect Mobile Users location on this tenant? (y/N) ");
        assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());
        session.send(answer);
        let out = session.wait();
        out.run.assert_success();
        assert_eq!(
            fx.state.lock().unwrap().mu_locations_puts.len(),
            puts,
            "{answer:?}"
        );
    }
}

#[test]
fn mobile_users_locations_without_a_live_region_already_match_an_empty_list() {
    let fx = MobileAgentFx::start();
    // A live entry without `region` selects no location: emptying it again changes
    // nothing, so no confirmation is needed off a terminal and no PUT is sent.
    fx.state.lock().unwrap().mu_locations = vec![json!({})];
    let cases: [&[&str]; 3] = [
        &["--clear", "region"],
        &["--set", "region=[]"],
        &["--clear-regions", "--force"],
    ];
    for case in cases {
        let mut args = vec![
            "strata",
            "mobile-agent",
            "locations",
            "update",
            "--output",
            "json",
        ];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.stderr);
        assert!(
            ran.stderr
                .contains("Mobile Users locations already match; nothing was sent"),
            "{args:?}: {}",
            ran.stderr
        );
        assert!(!ran.stderr.contains("--force"), "{args:?}: {}", ran.stderr);
    }
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());

    // scm-sdk 0.10.0 refuses a `"region": null` answer (its `region` is a non-null
    // optional list), so such a read fails closed before any comparison or write.
    fx.state.lock().unwrap().mu_locations = vec![json!({"region": null})];
    let refused = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "update",
        "--clear",
        "region",
    ]);
    refused.assert_code(1);
    assert!(!refused.stderr.contains("--force"), "{}", refused.stderr);
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());
}

#[test]
fn mobile_users_locations_invalid_payload_exits_2_before_dry_run_and_confirmation() {
    let fx = MobileAgentFx::start();
    // `region` must be a list of regions whose `locations` is a list of names.
    let cases: [&[&str]; 4] = [
        &["--set", "region=5", "--dry-run"],
        &["--set", "region=5"],
        &[
            "--set",
            r#"region=[{"name":"apac","locations":"ap-south-1"}]"#,
            "--dry-run",
        ],
        // This one would also select no location: the payload check comes before the
        // confirmation gate, so it is refused as invalid, not as unconfirmed.
        &[
            "--set",
            r#"region=[{"name":"apac","locations":"ap-south-1"}]"#,
        ],
    ];
    for case in cases {
        let mut args = vec![
            "strata",
            "mobile-agent",
            "locations",
            "update",
            "--output",
            "json",
        ];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
        assert!(
            ran.stderr
                .contains("Invalid mobile-users-locations update payload"),
            "{args:?}: {}",
            ran.stderr
        );
        assert!(!ran.stderr.contains("--force"), "{args:?}: {}", ran.stderr);
        assert!(ran.stdout.is_empty(), "{args:?}: {}", ran.stdout);
    }
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());
}

#[test]
fn mobile_users_locations_usage_errors_exit_2_before_any_request() {
    let fx = MobileAgentFx::start();
    let cases: [&[&str]; 9] = [
        &["get", "--folder", "Mobile Users"],
        &["update"],
        &["update", "--add-location", "americas"],
        &["update", "--add-location", ":us-east-1"],
        &["update", "--remove-location", "americas:"],
        &["update", "--add-location", "americas:us\u{1b}east"],
        &[
            "update",
            "--region",
            "name=apac,locations=[\"ap-south-1\"]",
            "--add-location",
            "apac:ap-east-1",
        ],
        &["update", "--region", "locations=[\"ap-south-1\"]"],
        &["update", "--set", "folder=Other"],
    ];
    for case in cases {
        let mut args = vec!["strata", "mobile-agent", "locations"];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
    }
    assert!(fx.state.lock().unwrap().mu_locations_folders.is_empty());
}

#[test]
fn mobile_users_enablement_reads_status_and_enables_once() {
    let fx = MobileAgentFx::start();

    let status = fx.run(&[
        "strata",
        "mobile-agent",
        "enablement",
        "status",
        "--output",
        "json",
    ]);
    status.assert_success();
    assert_eq!(status.json(), json!({"enabled": false}));

    // Non-interactive without --force: refused before the tenant is read.
    let refused = fx.run(&["strata", "mobile-agent", "enablement", "enable"]);
    refused.assert_code(2);
    assert!(refused.stderr.contains("--force"), "{}", refused.stderr);

    let dry = fx.run(&[
        "strata",
        "mobile-agent",
        "mobile-users-enable",
        "enable",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(
        dry.json(),
        json!({"dryRun": true, "enabled": false, "wouldEnable": true})
    );
    assert_eq!(fx.state.lock().unwrap().mu_enable_posts, 0);

    // An empty 201 answer: the status is read back to report it.
    let enabled = fx.run(&[
        "strata",
        "mobile-agent",
        "enablement",
        "enable",
        "--force",
        "--output",
        "json",
    ]);
    enabled.assert_success();
    assert_eq!(enabled.json(), json!({"enabled": true, "changed": true}));
    {
        let store = fx.state.lock().unwrap();
        assert_eq!(store.mu_enable_posts, 1);
        // status, dry-run read, the read before the POST, the POST, the read back.
        assert_eq!(store.mu_enable_requests, 5);
    }

    let again = fx.run(&[
        "strata",
        "mobile-agent",
        "enablement",
        "enable",
        "--force",
        "--output",
        "json",
    ]);
    again.assert_success();
    assert_eq!(again.json(), json!({"enabled": true, "changed": false}));
    assert_eq!(fx.state.lock().unwrap().mu_enable_posts, 1);

    let via_scm = fx.run_scm(&[
        "strata",
        "mobile-agent",
        "enablement",
        "get",
        "--output",
        "json",
    ]);
    via_scm.assert_success();
    assert_eq!(via_scm.json(), json!({"enabled": true}));
}

#[test]
fn mobile_users_enable_json_answer_and_failure_is_sent_once() {
    let fx = MobileAgentFx::start();
    fx.state.lock().unwrap().mu_enable_fail_post = true;
    let failed = fx.run(&[
        "strata",
        "mobile-agent",
        "enablement",
        "enable",
        "--force",
        "--output",
        "json",
    ]);
    failed.assert_code(1);
    assert!(failed.stdout.is_empty());
    assert_eq!(fx.state.lock().unwrap().mu_enable_posts, 1);

    {
        let mut store = fx.state.lock().unwrap();
        store.mu_enable_fail_post = false;
        store.mu_enable_post_json = true;
    }
    let enabled = fx.run(&[
        "strata",
        "mobile-agent",
        "enablement",
        "enable",
        "--force",
        "--output",
        "json",
    ]);
    enabled.assert_success();
    assert_eq!(enabled.json(), json!({"enabled": true, "changed": true}));
    let store = fx.state.lock().unwrap();
    assert_eq!(store.mu_enable_posts, 2);
    // fail: read + POST; JSON answer: read + POST (no read back).
    assert_eq!(store.mu_enable_requests, 4);
}

#[test]
fn mobile_users_enable_prompts_on_a_terminal() {
    for (answer, posts) in [(&b"n\n"[..], 0), (&b"y\n"[..], 1)] {
        let fx = MobileAgentFx::start();
        let mut session = spawn_pty(
            &airs(),
            &fx.sandbox,
            &["strata", "mobile-agent", "enablement", "enable"],
            &RunOptions::new(),
        );
        session.expect(
            "? Enable GlobalProtect Mobile Users on this tenant? This cannot be undone. (y/N) ",
        );
        assert_eq!(fx.state.lock().unwrap().mu_enable_posts, 0);
        session.send(answer);
        let out = session.wait();
        out.run.assert_success();
        assert_eq!(
            fx.state.lock().unwrap().mu_enable_posts,
            posts,
            "{answer:?}"
        );
    }
}

#[test]
fn all_five_forwarding_services_crud_and_rmw() {
    let fx = MobileAgentFx::start();

    // 1. forwarding-profiles
    let fp = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-profiles",
        "create",
        "--name",
        "corp-pac",
        "--type",
        "pac-file",
        "--pac-upload",
        "true",
        "--output",
        "json",
    ]);
    assert_eq!(fp.code, 0, "stderr: {}", fp.stderr);
    let fp_json: Value = serde_json::from_str(&fp.stdout).unwrap();
    assert_eq!(fp_json["name"], "corp-pac");
    assert_eq!(fp_json["type"]["pac_file"]["pac_upload"], true);

    // 2. forwarding-destinations
    let fd = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-destinations",
        "create",
        "--name",
        "saas-dest",
        "--fqdn",
        "name=app.example.com",
        "--ip-address",
        "name=203.0.113.10",
        "--output",
        "json",
    ]);
    assert_eq!(fd.code, 0, "stderr: {}", fd.stderr);
    let fd_upd = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-destinations",
        "update",
        "saas-dest",
        "--add-fqdn",
        "name=api.example.com",
        "--add-ip-address",
        "name=203.0.113.11",
        "--output",
        "json",
    ]);
    assert_eq!(fd_upd.code, 0, "stderr: {}", fd_upd.stderr);
    let fd_json: Value = serde_json::from_str(&fd_upd.stdout).unwrap();
    assert_eq!(fd_json["fqdn"].as_array().unwrap().len(), 2);
    assert_eq!(fd_json["ip_addresses"].as_array().unwrap().len(), 2);

    // 3. forwarding-proxies
    let px = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-proxies",
        "create",
        "--name",
        "us-proxy",
        "--type",
        "gp-and-pac",
        "--proxy-1",
        "fqdn=proxy.corp.local,port=8080",
        "--output",
        "json",
    ]);
    assert_eq!(px.code, 0, "stderr: {}", px.stderr);
    let px_json: Value = serde_json::from_str(&px.stdout).unwrap();
    assert_eq!(px_json["proxy_1"]["fqdn"], "proxy.corp.local");
    assert_eq!(px_json["proxy_1"]["port"], 8080);

    // 4. forwarding-source-apps
    let sa = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-source-apps",
        "create",
        "--name",
        "browsers",
        "--application",
        "chrome.exe",
        "--output",
        "json",
    ]);
    assert_eq!(sa.code, 0, "stderr: {}", sa.stderr);
    let sa_upd = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-source-apps",
        "update",
        "browsers",
        "--add-application",
        "firefox.exe",
        "--output",
        "json",
    ]);
    assert_eq!(sa_upd.code, 0, "stderr: {}", sa_upd.stderr);
    let sa_json: Value = serde_json::from_str(&sa_upd.stdout).unwrap();
    assert_eq!(
        sa_json["applications"],
        json!(["chrome.exe", "firefox.exe"])
    );

    // 5. forwarding-user-locations
    let ul = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-user-locations",
        "create",
        "--name",
        "us-offices",
        "--ip-address",
        "198.51.100.0/24",
        "--output",
        "json",
    ]);
    assert_eq!(ul.code, 0, "stderr: {}", ul.stderr);
    let ul_upd = fx.run(&[
        "strata",
        "mobile-agent",
        "forwarding-user-locations",
        "update",
        "us-offices",
        "--add-ip-address",
        "203.0.113.0/24",
        "--output",
        "json",
    ]);
    assert_eq!(ul_upd.code, 0, "stderr: {}", ul_upd.stderr);
    let ul_json: Value = serde_json::from_str(&ul_upd.stdout).unwrap();
    assert_eq!(
        ul_json["choice"]["ip_addresses"],
        json!([{"name": "198.51.100.0/24"}, {"name": "203.0.113.0/24"}])
    );
}

#[test]
fn infrastructure_settings_and_tunnel_profiles_crud_backup_load_and_scm_alias() {
    let fx = MobileAgentFx::start();

    // infrastructure-settings (name-addressed, list requires --name)
    let infra = fx.run(&[
        "strata",
        "mobile-agent",
        "infrastructure-settings",
        "create",
        "--name",
        "default-infra",
        "--portal-default-domain",
        "gp.corp.example",
        "--ip-pool",
        r#"{"name":"pool1","ip_pool":["10.200.0.0/16"]}"#,
        "--dns-server",
        r#"{"name":"default","primary_public_dns":{"dns_server":"8.8.8.8"}}"#,
        "--ipv6",
        "true",
        "--udp-attempts",
        "3",
        "--output",
        "json",
    ]);
    assert_eq!(infra.code, 0, "stderr: {}", infra.stderr);

    let infra_list = fx.run(&[
        "strata",
        "mobile-agent",
        "infrastructure-settings",
        "list",
        "--name",
        "default-infra",
        "--output",
        "json",
    ]);
    assert_eq!(infra_list.code, 0, "stderr: {}", infra_list.stderr);
    let infra_items: Value = serde_json::from_str(&infra_list.stdout).unwrap();
    assert_eq!(infra_items.as_array().unwrap().len(), 1);
    assert_eq!(
        infra_items[0]["portal_hostname"]["default_domain"]["hostname"],
        "gp.corp.example"
    );

    let infra_del = fx.run(&[
        "strata",
        "mobile-agent",
        "infrastructure-settings",
        "delete",
        "default-infra",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(infra_del.code, 0, "stderr: {}", infra_del.stderr);

    // tunnel-profiles (name-addressed, RMW split-tunneling, YAML backup/load, `scm` alias)
    let tp = fx.run(&[
        "strata",
        "mobile-agent",
        "tunnel-profiles",
        "create",
        "--name",
        "corp-tunnel",
        "--os",
        "Windows,Mac",
        "--access-route",
        "10.0.0.0/8",
        "--include-domain",
        "name=*.corp.local",
        "--output",
        "json",
    ]);
    assert_eq!(tp.code, 0, "stderr: {}", tp.stderr);

    let tp_upd = fx.run_scm(&[
        "strata",
        "mobile-agent",
        "tunnel-profiles",
        "update",
        "corp-tunnel",
        "--add-access-route",
        "172.16.0.0/12",
        "--add-include-domain",
        "name=*.internal.example",
        "--output",
        "json",
    ]);
    assert_eq!(tp_upd.code, 0, "stderr: {}", tp_upd.stderr);
    let tp_json: Value = serde_json::from_str(&tp_upd.stdout).unwrap();
    assert_eq!(
        tp_json["split_tunneling"]["access_route"],
        json!(["10.0.0.0/8", "172.16.0.0/12"])
    );
    assert_eq!(
        tp_json["split_tunneling"]["include_domains"]["list"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let backup_path = fx.sandbox.cwd().join("tunnel-profiles.yaml");
    let backup = fx.run_write(&[
        "strata",
        "mobile-agent",
        "tunnel-profiles",
        "backup",
        "--file",
        backup_path.to_str().unwrap(),
    ]);
    assert_eq!(backup.code, 0, "stderr: {}", backup.stderr);

    let del = fx.run(&[
        "strata",
        "mobile-agent",
        "tunnel-profiles",
        "delete",
        "corp-tunnel",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(del.code, 0, "stderr: {}", del.stderr);

    let loaded = fx.run(&[
        "strata",
        "mobile-agent",
        "tunnel-profiles",
        "load",
        "--file",
        backup_path.to_str().unwrap(),
        "--output",
        "json",
    ]);
    assert_eq!(loaded.code, 0, "stderr: {}", loaded.stderr);
    let report: Value = serde_json::from_str(&loaded.stdout).unwrap();
    assert_eq!(report["created"], 1);
}

// ---------------------------------------------------------------------------
// locations backup / load (Forgejo #11)
// ---------------------------------------------------------------------------

#[test]
fn mobile_users_locations_backup_then_load_dry_run_reports_no_drift() {
    let fx = MobileAgentFx::start();
    let expected = json!({
        "region": [
            {"name": "americas", "locations": ["us-east-1", "us-west-2"]},
            {"name": "europe", "locations": ["eu-west-2"]}
        ]
    });
    let path = fx.sandbox.cwd().join("locations.yaml");
    let path_text = path.to_str().unwrap();

    let backup = fx.run_write(&[
        "strata",
        "mobile-agent",
        "locations",
        "backup",
        "--file",
        path_text,
    ]);
    backup.assert_success();
    assert!(backup.stdout.is_empty(), "{}", backup.stdout);
    let text = std::fs::read_to_string(&path).unwrap();
    let saved: Value = serde_saphyr::from_str(&text).unwrap();
    assert_eq!(saved, expected);

    let refused = fx.run_write(&[
        "strata",
        "mobile-agent",
        "locations",
        "backup",
        "--file",
        path_text,
    ]);
    refused.assert_code(1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);

    let to_stdout = fx.run(&[
        "strata",
        "mobile-agent",
        "mobile-users-locations",
        "backup",
        "--format",
        "json",
    ]);
    to_stdout.assert_success();
    assert_eq!(to_stdout.json(), expected);

    let dry = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "load",
        "--file",
        path_text,
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(
        dry.json(),
        json!({
            "dryRun": true,
            "resource": "mobile-users-locations",
            "changed": [],
            "request": expected
        })
    );
    let via_scm = fx.run_scm(&[
        "strata",
        "mobile-agent",
        "locations",
        "load",
        "--file",
        path_text,
        "--dry-run",
        "--output",
        "json",
    ]);
    via_scm.assert_success();
    assert_eq!(via_scm.stdout, dry.stdout);

    let live = fx.run(&[
        "strata",
        "mobile-agent",
        "location",
        "load",
        "--file",
        path_text,
        "--output",
        "json",
    ]);
    live.assert_success();
    assert_eq!(live.json()["updated"], false);
    assert_eq!(live.json()["changed"], json!([]));
    let store = fx.state.lock().unwrap();
    assert!(store.mu_locations_puts.is_empty());
    assert!(
        store
            .mu_locations_folders
            .iter()
            .all(|f| f.as_deref() == Some("Mobile Users"))
    );
}

#[test]
fn mobile_users_locations_load_replaces_the_regions_in_one_put() {
    let fx = MobileAgentFx::start();
    let desired = json!({"region": [{"name": "apac", "locations": ["ap-south-1"]}]});
    let path = fx.sandbox.cwd().join("desired.json");
    std::fs::write(
        &path,
        serde_json::to_vec(&json!({
            "mobile_users_locations": {
                "folder": "Mobile Users",
                "region": desired["region"].clone()
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let dry = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "load",
        "--file",
        path.to_str().unwrap(),
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(dry.json()["changed"], json!(["region"]));
    assert_eq!(dry.json()["request"], desired);
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());

    let loaded = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "load",
        "--file",
        path.to_str().unwrap(),
        "--output",
        "json",
    ]);
    loaded.assert_success();
    assert!(loaded.stderr.contains("folder"), "{}", loaded.stderr);
    let report = loaded.json();
    assert_eq!(report["dryRun"], false);
    assert_eq!(report["updated"], true);
    assert_eq!(report["changed"], json!(["region"]));
    assert_eq!(report["settings"], desired);
    let store = fx.state.lock().unwrap();
    assert_eq!(store.mu_locations_puts, vec![desired]);
    assert_eq!(
        store.mu_locations_folders.last().unwrap().as_deref(),
        Some("Mobile Users")
    );
}

#[test]
fn mobile_users_locations_load_that_leaves_no_location_needs_force_off_a_terminal() {
    let fx = MobileAgentFx::start();
    let dir = fx.sandbox.root();
    let files = [
        ("empty.json", r#"{"region": []}"#),
        (
            "wrapped-empty.json",
            r#"{"mobile_users_locations": {"region": []}}"#,
        ),
        (
            "emptied.yaml",
            "region:\n  - name: americas\n    locations: []\n  - name: europe\n",
        ),
    ];
    for (name, body) in files {
        std::fs::write(dir.join(name), body).unwrap();
    }
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();

    // Off a terminal and without --force, refused before the tenant is read.
    for (name, _) in files {
        let file = path(name);
        let ran = fx.run(&[
            "strata",
            "mobile-agent",
            "locations",
            "load",
            "--file",
            &file,
        ]);
        assert_eq!(ran.code, 2, "{name}: {}", ran.stderr);
        assert!(ran.stderr.contains("--force"), "{name}: {}", ran.stderr);
        assert!(ran.stdout.is_empty(), "{name}: {}", ran.stdout);
    }
    assert!(fx.state.lock().unwrap().mu_locations_folders.is_empty());

    // --dry-run never prompts and never writes.
    let empty = path("empty.json");
    let dry = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "load",
        "--file",
        &empty,
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(
        dry.json(),
        json!({
            "dryRun": true,
            "resource": "mobile-users-locations",
            "changed": ["region"],
            "request": {"region": []}
        })
    );
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());

    // --force sends the empty list once; a second load has nothing to change.
    let forced = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "load",
        "--file",
        &empty,
        "--force",
        "--output",
        "json",
    ]);
    forced.assert_success();
    assert_eq!(forced.json()["updated"], true);
    let again = fx.run(&[
        "strata",
        "mobile-agent",
        "locations",
        "load",
        "--file",
        &empty,
        "--force",
        "--output",
        "json",
    ]);
    again.assert_success();
    assert_eq!(again.json()["updated"], false);
    assert_eq!(
        fx.state.lock().unwrap().mu_locations_puts,
        vec![json!({"region": []})]
    );
}

#[test]
fn mobile_users_locations_load_that_leaves_no_location_prompts_on_a_terminal() {
    for (answer, puts) in [(&b"n\n"[..], 0), (&b"y\n"[..], 1)] {
        let fx = MobileAgentFx::start();
        let file = fx.sandbox.root().join("empty.json");
        std::fs::write(&file, r#"{"region": []}"#).unwrap();
        let file = file.to_string_lossy().into_owned();
        let mut session = spawn_pty(
            &airs(),
            &fx.sandbox,
            &[
                "strata",
                "mobile-agent",
                "locations",
                "load",
                "--file",
                &file,
            ],
            &RunOptions::new(),
        );
        session
            .expect("? Deselect every GlobalProtect Mobile Users location on this tenant? (y/N) ");
        assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());
        session.send(answer);
        let out = session.wait();
        out.run.assert_success();
        assert_eq!(
            fx.state.lock().unwrap().mu_locations_puts.len(),
            puts,
            "{answer:?}"
        );
    }
}

#[test]
fn mobile_users_locations_backup_and_load_refuse_a_multi_entry_read() {
    let fx = MobileAgentFx::start();
    {
        let mut store = fx.state.lock().unwrap();
        store.mu_locations_shape = "envelope";
        store
            .mu_locations
            .push(json!({"region": [{"name": "apac", "locations": ["ap-south-1"]}]}));
    }
    let path = fx.sandbox.cwd().join("desired.yaml");
    std::fs::write(
        &path,
        "region:\n  - name: apac\n    locations: [ap-east-1]\n",
    )
    .unwrap();

    let backup = fx.run(&["strata", "mobile-agent", "locations", "backup"]);
    backup.assert_code(1);
    assert!(backup.stdout.is_empty(), "{}", backup.stdout);
    for extra in [&[][..], &["--dry-run"][..]] {
        let mut args = vec![
            "strata",
            "mobile-agent",
            "locations",
            "load",
            "--file",
            path.to_str().unwrap(),
        ];
        args.extend(extra.iter().copied());
        let ran = fx.run(&args);
        ran.assert_code(1);
        assert!(ran.stderr.contains("entries"), "{}", ran.stderr);
    }
    assert!(fx.state.lock().unwrap().mu_locations_puts.is_empty());
}

#[test]
fn mobile_users_locations_backup_and_load_usage_errors_exit_2_before_any_request() {
    let fx = MobileAgentFx::start();
    let dir = fx.sandbox.cwd();
    let files = [
        (
            "no-region.json",
            json!({"folder": "Mobile Users"}).to_string(),
        ),
        (
            "region-object.json",
            json!({"region": {"name": "apac"}}).to_string(),
        ),
        (
            "nameless.json",
            json!({"region": [{"locations": ["ap-south-1"]}]}).to_string(),
        ),
        (
            "list.json",
            json!([{"region": [{"name": "apac", "locations": []}]}]).to_string(),
        ),
        (
            "wrapped-list.json",
            json!({"mobile_users_locations": [{"region": []}]}).to_string(),
        ),
    ];
    for (name, body) in &files {
        std::fs::write(dir.join(name), body).unwrap();
    }
    let path = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let mut cases: Vec<Vec<String>> = vec![
        vec!["load".into()],
        vec!["backup".into(), "--format".into(), "xml".into()],
        vec![
            "load".into(),
            "--file".into(),
            path("list.json"),
            "--folder".into(),
            "Mobile Users".into(),
        ],
        vec![
            "load".into(),
            "--file".into(),
            path("list.json"),
            "--on-conflict".into(),
            "update".into(),
        ],
    ];
    for (name, _) in &files {
        cases.push(vec!["load".into(), "--file".into(), path(name)]);
    }
    for case in cases {
        let mut args = vec!["strata", "mobile-agent", "locations"];
        args.extend(case.iter().map(String::as_str));
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
    }
    assert!(fx.state.lock().unwrap().mu_locations_folders.is_empty());
}
