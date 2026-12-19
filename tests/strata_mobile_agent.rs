//! Loopback end-to-end tests for `airs strata mobile-agent` / `scm strata mobile-agent`
//! covering all 11 Prisma Access Mobile Agent / GlobalProtect services
//! (`docs/STRATA_CLI_DESIGN.md` §6).

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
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

struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    agent_versions: Vec<String>,
    global_settings: Value,
    global_settings_empty_update: bool,
    auth_moves: Vec<RecordedAuthMove>,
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
    let omit_id = matches!(resource.as_str(), "agent-profiles" | "tunnel-profiles");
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
                get(
                    |s: State<Shared>, h: HeaderMap, Path(id): Path<String>| async move {
                        get_mobile_resource_by_id(
                            s,
                            h,
                            Path(("authentication-settings".to_owned(), id)),
                        )
                        .await
                    },
                )
                .put(
                    |s: State<Shared>, h: HeaderMap, Path(id): Path<String>, b: Json<Value>| async move {
                        update_mobile_resource_by_id(
                            s,
                            h,
                            Path(("authentication-settings".to_owned(), id)),
                            b,
                        )
                        .await
                    },
                )
                .delete(
                    |s: State<Shared>, h: HeaderMap, Path(id): Path<String>| async move {
                        delete_mobile_resource_by_id(
                            s,
                            h,
                            Path(("authentication-settings".to_owned(), id)),
                        )
                        .await
                    },
                )
                .post(post_auth_move),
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
fn auth_settings_crud_and_move_semantics() {
    let fx = MobileAgentFx::start();

    let first = fx.run(&[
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
        "--output",
        "json",
    ]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let first_json: Value = serde_json::from_str(&first.stdout).unwrap();
    let first_id = first_json["id"].as_str().unwrap().to_owned();

    let second = fx.run(&[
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
        "--output",
        "json",
    ]);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);

    // Move by UUID with `--destination before --destination-rule fallback-auth`.
    let moved = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "move",
        &first_id,
        "--destination",
        "before",
        "--destination-rule",
        "fallback-auth",
        "--output",
        "json",
    ]);
    assert_eq!(moved.code, 0, "stderr: {}", moved.stderr);

    let moves = fx.state.lock().unwrap().auth_moves.clone();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].name, "corp-sso");
    assert_eq!(moves[0].folder.as_deref(), Some("Mobile Users"));
    assert_eq!(moves[0].body["where"], "before");
    assert_eq!(moves[0].body["destination"], "fallback-auth");

    // Local exit-2 validation for invalid move combinations.
    let bad_move = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "move",
        "corp-sso",
        "--destination",
        "before",
    ]);
    assert_eq!(bad_move.code, 2, "stderr: {}", bad_move.stderr);

    let bad_move_top = fx.run(&[
        "strata",
        "mobile-agent",
        "auth-settings",
        "move",
        "corp-sso",
        "--destination",
        "top",
        "--destination-rule",
        "fallback-auth",
    ]);
    assert_eq!(bad_move_top.code, 2, "stderr: {}", bad_move_top.stderr);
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
