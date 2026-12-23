//! Loopback end-to-end tests for `airs workflows strata-deploy` / `scm workflows strata-deploy`:
//! offline `--dry-run` schema validation & dependency ordering, live multi-resource load +
//! commit + wait, fail-closed conflict handling with partial-failure receipts & resume commands,
//! local exit-2 argument validation, and the Prisma Access tier (`shared-infrastructure-settings`,
//! `auth-settings`, `mobile-users-locations`, Forgejo #11).

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run, spawn};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-deploy-workflow-token-100";
const EGRESS_KEY: &str = "FAKE-DEPLOY-EGRESS-API-KEY-7731";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Clone, Copy, PartialEq)]
enum Push {
    Accepted,
    /// This status: 4xx refuses the push, 5xx leaves its outcome unknown.
    Status(u16),
    /// The connection is closed without an answer.
    Dropped,
    /// `success: false`.
    NotAccepted,
    /// 200 without the required fields.
    Unreadable,
    /// Never answered.
    Hangs,
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Succeeds,
    Fails,
    /// Never finishes.
    Runs,
    Status(u16),
    /// The connection is closed without an answer.
    Dropped,
}

struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    create_order: Vec<String>,
    commits: Vec<Value>,
    requests: usize,
    next_id: u32,
    /// Every API call after the token, as `METHOD target`, in arrival order.
    log: Vec<String>,
    shared_infra: Value,
    shared_infra_puts: Vec<Value>,
    mu_locations: Value,
    mu_locations_puts: Vec<Value>,
    mu_locations_fail_put: bool,
    mu_enabled: bool,
    /// How `candidate:push` answers (the body is always recorded in `commits`).
    push: Push,
    /// How `GET jobs/{id}` answers.
    job: Job,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            collections: BTreeMap::new(),
            create_order: Vec::new(),
            commits: Vec::new(),
            requests: 0,
            next_id: 0,
            log: Vec::new(),
            shared_infra: json!({
                "folder": "Shared",
                "infra_bgp_as": "65534",
                "infrastructure_subnet": "172.16.0.0/23",
                "infrastructure_subnet_ipv6": "2001:db8::/56",
                "egress_ip_notification_url": "https://hooks.example.test/egress",
                "api_key": EGRESS_KEY,
                "loopback_ips": ["10.1.1.1"],
                "connector-connector-blocks": ["10.200.0.0/24"],
                "connector-application-blocks": ["10.201.0.0/24"]
            }),
            shared_infra_puts: Vec::new(),
            mu_locations: json!({"region": [{"name": "europe", "locations": ["eu-west-2"]}]}),
            mu_locations_puts: Vec::new(),
            mu_locations_fail_put: false,
            mu_enabled: true,
            push: Push::Accepted,
            job: Job::Succeeds,
        }
    }
}

impl Store {
    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-9600-{:012}", self.next_id)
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

async fn token_handler(State(state): State<Shared>) -> Json<Value> {
    state.lock().unwrap().requests += 1;
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

async fn list_any(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((plane, resource)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    let key = format!("{plane}/{resource}");
    store.log.push(format!("GET {key}"));
    let empty = Vec::new();
    let items = store.collections.get(&key).unwrap_or(&empty);
    let filtered: Vec<Value> = items
        .iter()
        .filter(|item| {
            for k in ["folder", "snippet", "device", "name"] {
                if let Some(expected) = query.get(k)
                    && item.get(k).and_then(Value::as_str) != Some(expected.as_str())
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
    Ok(Json(
        json!({"data": filtered, "limit": 200, "offset": 0, "total": total}),
    ))
}

async fn create_any(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((plane, resource)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    // Name-addressed Mobile Users services take the folder as a query, not in the body.
    if let Some(folder) = query.get("folder")
        && !map.contains_key("folder")
    {
        map.insert("folder".into(), Value::String(folder.clone()));
    }
    let id = store.alloc_uuid();
    map.insert("id".into(), Value::String(id));
    let key = format!("{plane}/{resource}");
    store.log.push(format!("POST {key}"));
    store.create_order.push(key.clone());
    store.collections.entry(key).or_default().push(map.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn update_any(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((plane, resource, id)): Path<(String, String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    map.insert("id".into(), Value::String(id.clone()));
    let mut store = state.lock().unwrap();
    store.requests += 1;
    let key = format!("{plane}/{resource}");
    store.log.push(format!("PUT {key}"));
    let items = store
        .collections
        .get_mut(&key)
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    Ok(Json(Value::Object(map)))
}

/// Name-addressed update (`PUT /config/mobile-agent/v1/authentication-settings?folder=…`).
async fn update_by_name(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((plane, resource)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    let key = format!("{plane}/{resource}");
    store.log.push(format!("PUT {key}"));
    if let Some(folder) = query.get("folder") {
        map.insert("folder".into(), Value::String(folder.clone()));
    }
    let name = map.get("name").and_then(Value::as_str).map(str::to_owned);
    let items = store
        .collections
        .get_mut(&key)
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("name").and_then(Value::as_str) == name.as_deref())
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    Ok(Json(Value::Object(map)))
}

async fn get_shared_infra(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.log.push("GET shared-infrastructure-settings".into());
    Ok(Json(store.shared_infra.clone()))
}

async fn put_shared_infra(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.log.push("PUT shared-infrastructure-settings".into());
    store.shared_infra_puts.push(body.clone());
    let patch = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let current = store.shared_infra.as_object_mut().unwrap();
    for (k, v) in patch {
        current.insert(k, v);
    }
    Ok(Json(store.shared_infra.clone()))
}

async fn get_mu_locations(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.log.push("GET mobile-agent/locations".into());
    Ok(Json(store.mu_locations.clone()))
}

async fn put_mu_locations(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.log.push("PUT mobile-agent/locations".into());
    store.mu_locations_puts.push(body.clone());
    if store.mu_locations_fail_put {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    store.mu_locations = body.clone();
    Ok(Json(body))
}

async fn get_mu_enable(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.log.push("GET mobile-agent/enable".into());
    Ok(Json(json!({"enabled": store.mu_enabled})))
}

async fn post_mu_enable(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.log.push("POST mobile-agent/enable".into());
    Ok(StatusCode::CREATED)
}

async fn candidate_push(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let push = {
        let mut store = state.lock().unwrap();
        store.requests += 1;
        store.log.push("POST candidate:push".into());
        store.commits.push(body);
        store.push
    };
    match push {
        Push::Status(code) => return Err(StatusCode::from_u16(code).unwrap()),
        Push::Dropped => panic!("planned: the push connection drops"),
        Push::Unreadable => return Ok(Json(json!({"message": "Commit enqueued"}))),
        Push::Hangs => std::future::pending::<()>().await,
        Push::Accepted | Push::NotAccepted => {}
    }
    Ok(Json(json!({
        "success": push == Push::Accepted,
        "job_id": "4201",
        "message": "Commit enqueued"
    })))
}

async fn get_job(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.log.push(format!("GET jobs/{job_id}"));
    let job = store.job;
    drop(store);
    match job {
        Job::Status(code) => return Err(StatusCode::from_u16(code).unwrap()),
        Job::Dropped => panic!("planned: the job connection drops"),
        Job::Succeeds | Job::Fails | Job::Runs => {}
    }
    Ok(Json(json!({
        "data": [{
            "id": job_id,
            "parent_id": "0",
            "details": "{\"description\":\"ok\"}",
            "insert_ts": "2026-12-19 15:00:00",
            "last_update": "2026-12-19 15:00:02",
            "owner": "cid-100",
            "job_type": "53",
            "type_i": "53",
            "type_str": "CommitAndPush",
            "job_status": "2",
            "status_i": "2",
            "status_str": if job == Job::Runs { "ACT" } else { "FIN" },
            "job_result": "2",
            "result_i": "2",
            "result_str": if job == Job::Fails { "FAIL" } else { "OK" },
            "percent": "100",
            "uname": "cid-100",
            "start_ts": "2026-12-19 15:00:00"
        }]
    })))
}

struct WorkflowFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

/// Serves the fixture routes for `state` on a loopback port: the base URL and the
/// sender that shuts the server down.
fn serve(state: Shared) -> (String, tokio::sync::oneshot::Sender<()>) {
    let app = Router::new()
        .route("/oauth2/access_token", post(token_handler))
        .route(
            "/config/operations/v1/config-versions/candidate:push",
            post(candidate_push),
        )
        .route("/config/operations/v1/jobs/{job_id}", get(get_job))
        .route(
            "/config/deployment/v1/shared-infrastructure-settings",
            get(get_shared_infra).put(put_shared_infra),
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
            "/config/{plane}/v1/{resource}",
            get(list_any).post(create_any).put(update_by_name),
        )
        .route(
            "/config/{plane}/v1/{resource}/{id}",
            axum::routing::put(update_any),
        )
        .with_state(state);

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

    (format!("http://{addr}"), tx)
}

/// A tenant file whose Strata and token endpoints point at `base`.
fn tenant_file(base: &str) -> String {
    let mut tenant = format!(
        "mgmtClientId = \"cid-{TSG}\"\n\
         mgmtClientSecret = \"FAKE-SECRET-{TSG}\"\n\
         mgmtTsgId = \"{TSG}\"\n"
    );
    for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
        let value = match key {
            "strataEndpoint" => base.to_owned(),
            "strataTokenEndpoint" | "mgmtTokenEndpoint" => {
                format!("{base}/oauth2/access_token")
            }
            _ => format!("{base}/unused/{key}"),
        };
        tenant.push_str(&format!("{key} = \"{value}\"\n"));
    }
    tenant
}

impl WorkflowFx {
    fn start() -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let (base, shutdown) = serve(state.clone());
        let sandbox = Sandbox::new();
        let index = airs_test_harness::store::index_toml(&[("prod", TSG)], Some("prod"));
        sandbox.write_store_raw(index.as_bytes(), 0o600);
        sandbox.write_tenant_file_raw("prod", tenant_file(&base).as_bytes(), 0o600);
        sandbox.add_secret("strata client secret", &format!("FAKE-SECRET-{TSG}"));
        sandbox.add_secret("strata bearer token", TOKEN);
        sandbox.add_secret("egress IP notification API key", EGRESS_KEY);

        Self {
            sandbox,
            state,
            _shutdown: shutdown,
        }
    }

    /// Registers a second tenant, `dev`, on its own fixture server and makes it the active
    /// tenant, so `prod` is reached only through an explicit `--tenant prod`.
    fn add_active_dev_tenant(&self) -> (Shared, tokio::sync::oneshot::Sender<()>) {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let (base, shutdown) = serve(state.clone());
        let index =
            airs_test_harness::store::index_toml(&[("prod", TSG), ("dev", TSG)], Some("dev"));
        self.sandbox.write_store_raw(index.as_bytes(), 0o600);
        self.sandbox
            .write_tenant_file_raw("dev", tenant_file(&base).as_bytes(), 0o600);
        (state, shutdown)
    }

    fn run(&self, args: &[&str]) -> Run {
        run(&airs(), &self.sandbox, args, &RunOptions::new())
    }

    fn run_scm(&self, args: &[&str]) -> Run {
        run(&scm_bin(), &self.sandbox, args, &RunOptions::new())
    }
}

fn write_sample_deploy_dir(fx: &WorkflowFx) -> std::path::PathBuf {
    let dir = fx.sandbox.cwd().join("deploy-bundle");
    std::fs::create_dir_all(&dir).unwrap();
    // Intentionally write in reverse alphabetical/dependency order to verify sorting.
    std::fs::write(
        dir.join("security-rules.yaml"),
        "security_rules:\n  - name: allow-web\n    action: allow\n    from: [trust]\n    to: [untrust]\n    source: [web-01]\n    destination: [any]\n    application: [ssl]\n    service: [application-default]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("zones.yaml"),
        "zones:\n  - name: trust\n    network:\n      layer3: [ethernet1/1]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("addresses.yaml"),
        "addresses:\n  - name: web-01\n    ip_netmask: 10.1.1.10/32\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("tags.yaml"),
        "tags:\n  - name: prod\n    color: Blue\n",
    )
    .unwrap();
    dir
}

#[test]
fn strata_deploy_dry_run_is_offline_ordered_and_validates_schemas() {
    let fx = WorkflowFx::start();
    let dir = write_sample_deploy_dir(&fx);

    let dry = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--folder",
        "Texas",
        "--commit",
        "--wait",
        "--dry-run",
        "--output",
        "json",
    ]);
    assert_eq!(dry.code, 0, "stderr: {}", dry.stderr);
    assert_eq!(
        fx.state.lock().unwrap().requests,
        0,
        "--dry-run must make zero HTTP requests"
    );
    let receipt: Value = serde_json::from_str(&dry.stdout).unwrap();
    assert_eq!(receipt["workflow"], "strata-deploy");
    assert_eq!(receipt["status"], "planned");
    assert_eq!(receipt["dryRun"], true);
    let targets: Vec<&str> = receipt["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        vec!["tags", "addresses", "zones", "security-rules", "Texas"]
    );

    // Invalid schema file is caught locally with exit code 2 (zero requests).
    let bad = fx.sandbox.cwd().join("bad-addrs.yaml");
    std::fs::write(&bad, "addresses:\n  - ip_netmask: 10.0.0.1/32\n").unwrap();
    let invalid = fx.run(&[
        "workflows",
        "strata-deploy",
        "--file",
        &format!("addresses={}", bad.to_str().unwrap()),
        "--folder",
        "Texas",
        "--dry-run",
    ]);
    assert_eq!(invalid.code, 2, "stderr: {}", invalid.stderr);
    assert_eq!(fx.state.lock().unwrap().requests, 0);
}

#[test]
fn strata_deploy_live_load_commit_wait_and_conflict_resume() {
    let fx = WorkflowFx::start();
    let dir = write_sample_deploy_dir(&fx);

    // Live deploy via `scm` alias with `--commit --wait`!
    let live = fx.run_scm(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--folder",
        "Texas",
        "--commit",
        "--description",
        "Wave 4 deploy",
        "--wait",
        "--poll-interval",
        "1",
        "--output",
        "json",
    ]);
    assert_eq!(live.code, 0, "stderr: {}", live.stderr);
    let receipt: Value = serde_json::from_str(&live.stdout).unwrap();
    assert_eq!(receipt["status"], "succeeded");
    assert_eq!(receipt["commitJobId"], "4201");
    assert_eq!(receipt["commitFolders"], json!(["Texas"]));

    // Verify strict dependency creation order on the wire!
    let order = fx.state.lock().unwrap().create_order.clone();
    assert_eq!(
        order,
        vec![
            "objects/tags",
            "objects/addresses",
            "network/zones",
            "security/security-rules",
        ]
    );
    assert_eq!(fx.state.lock().unwrap().commits.len(), 1);
    assert_eq!(
        fx.state.lock().unwrap().commits[0]["folders"],
        json!(["Texas"])
    );

    // Re-running with default `--on-conflict error` fails closed with partial receipt + resumeCommands!
    let conflict = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--folder",
        "Texas",
        "--output",
        "json",
    ]);
    assert_eq!(conflict.code, 1, "stderr: {}", conflict.stderr);
    let fail_receipt: Value = serde_json::from_str(&conflict.stdout).unwrap();
    assert_eq!(fail_receipt["status"], "failed");
    assert!(
        !fail_receipt["resumeCommands"]
            .as_array()
            .unwrap()
            .is_empty(),
        "failed deploy must emit actionable resumeCommands"
    );

    // Re-running with `--on-conflict update` updates all 4 resources cleanly.
    let updated = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--folder",
        "Texas",
        "--on-conflict",
        "update",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let upd_receipt: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(upd_receipt["status"], "succeeded");
}

#[test]
fn strata_deploy_local_usage_validation_exits_2() {
    let fx = WorkflowFx::start();

    let missing_src = fx.run(&["workflows", "strata-deploy", "--folder", "Texas"]);
    assert_eq!(missing_src.code, 2, "stderr: {}", missing_src.stderr);

    let wait_no_commit = fx.run(&["workflows", "strata-deploy", "--dir", "./bundle", "--wait"]);
    assert_eq!(wait_no_commit.code, 2, "stderr: {}", wait_no_commit.stderr);

    let timeout_no_wait = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        "./bundle",
        "--commit",
        "--timeout",
        "60",
    ]);
    assert_eq!(
        timeout_no_wait.code, 2,
        "stderr: {}",
        timeout_no_wait.stderr
    );
}

// ---------------------------------------------------------------------------
// Prisma Access tier (Forgejo #11)
// ---------------------------------------------------------------------------

const SHARED_INFRA_FILE: &str = "infra_bgp_as: \"65000\"\nfolder: Shared\n";
const AUTH_SETTINGS_FILE: &str =
    "auth_settings:\n  - name: corp-sso\n    authentication_profile: corp-auth\n    os: Any\n";
const LOCATIONS_FILE: &str = "region:\n  - name: americas\n    locations: [us-east-1]\n";

fn write_files(fx: &WorkflowFx, dir: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = fx.sandbox.cwd().join(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, body) in files {
        std::fs::write(dir.join(name), body).unwrap();
    }
    dir
}

fn step_targets<'a>(receipt: &'a Value, step: &str) -> Vec<&'a str> {
    receipt["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["step"] == step)
        .map(|s| s["target"].as_str().unwrap())
        .collect()
}

/// The index of the first API call that is not a read.
fn first_write(log: &[String]) -> Option<usize> {
    log.iter().position(|entry| !entry.starts_with("GET "))
}

#[test]
fn strata_deploy_dry_run_orders_the_prisma_access_tier_offline() {
    let fx = WorkflowFx::start();
    let dir = write_files(
        &fx,
        "pa-bundle",
        &[
            (
                "security-rules.yaml",
                "security_rules:\n  - name: allow-web\n    action: allow\n    from: [trust]\n    to: [untrust]\n    source: [any]\n    destination: [any]\n    application: [ssl]\n    service: [application-default]\n",
            ),
            ("locations.yaml", LOCATIONS_FILE),
            ("auth-settings.yaml", AUTH_SETTINGS_FILE),
            ("shared-infra.yaml", SHARED_INFRA_FILE),
            (
                "auth-profiles.yaml",
                "auth_profiles:\n  - name: corp-auth\n",
            ),
            ("tags.yaml", "tags:\n  - name: prod\n    color: Blue\n"),
        ],
    );

    let dry = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--folder",
        "Texas",
        "--commit",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(fx.state.lock().unwrap().requests, 0, "--dry-run is offline");
    let receipt = dry.json();
    assert_eq!(receipt["status"], "planned");
    assert_eq!(
        step_targets(&receipt, "validate_and_load"),
        vec![
            "tags",
            "auth-profiles",
            "shared-infrastructure-settings",
            "auth-settings",
            "mobile-users-locations",
            "security-rules",
        ]
    );
    let steps = receipt["steps"].as_array().unwrap();
    assert_eq!(steps[0]["step"], "mobile_users_enablement");
    assert_eq!(steps[0]["status"], "planned");
    assert!(
        steps[0]["detail"]
            .as_str()
            .unwrap()
            .contains("mobile-agent enablement enable"),
        "{}",
        steps[0]
    );
    assert_eq!(receipt["commitFolders"], json!(["Texas", "Mobile Users"]));
    let commit = step_targets(&receipt, "commit");
    assert!(
        commit[0].contains("shared-infrastructure-settings"),
        "{commit:?}"
    );

    // A Prisma Access-only bundle needs no container, and `scm` prints the same receipt.
    let pa_only = write_files(
        &fx,
        "pa-only",
        &[
            (
                "shared-infrastructure-settings.json",
                r#"{"shared_infrastructure_settings": {"infra_bgp_as": "65000"}}"#,
            ),
            ("mobile-users-locations.yaml", LOCATIONS_FILE),
        ],
    );
    let args = [
        "workflows",
        "strata-deploy",
        "--dir",
        pa_only.to_str().unwrap(),
        "--dry-run",
        "--output",
        "json",
    ];
    let bare = fx.run(&args);
    bare.assert_success();
    assert!(bare.json().get("container").is_none(), "{}", bare.stdout);
    let via_scm = fx.run_scm(&args);
    via_scm.assert_success();
    assert_eq!(via_scm.stdout, bare.stdout);
    assert_eq!(fx.state.lock().unwrap().requests, 0);
}

#[test]
fn strata_deploy_rejects_invalid_prisma_access_files_offline() {
    let fx = WorkflowFx::start();
    let dir = write_files(
        &fx,
        "bad",
        &[
            ("shared-list.json", r#"[{"infra_bgp_as": "65000"}]"#),
            ("shared-type.json", r#"{"infra_bgp_as": 65000}"#),
            ("locations-none.yaml", "folder: Mobile Users\n"),
            ("locations-empty.yaml", "region: []\n"),
            ("auth-missing.yaml", "auth_settings:\n  - name: corp-sso\n"),
            (
                "auth-folder.yaml",
                "auth_settings:\n  - name: corp-sso\n    authentication_profile: corp-auth\n    folder: Texas\n",
            ),
        ],
    );
    for (key, file) in [
        ("shared-infra", "shared-list.json"),
        ("shared-infrastructure-settings", "shared-type.json"),
        ("locations", "locations-none.yaml"),
        ("mobile-users-locations", "locations-empty.yaml"),
        ("auth-settings", "auth-missing.yaml"),
        ("auth-settings", "auth-folder.yaml"),
    ] {
        let spec = format!("{key}={}", dir.join(file).to_str().unwrap());
        for dry_run in [true, false] {
            let mut args = vec!["workflows", "strata-deploy", "--file", spec.as_str()];
            if dry_run {
                args.push("--dry-run");
            }
            let ran = fx.run(&args);
            assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
            // A bundle never deselects every Mobile Users location.
            if file == "locations-empty.yaml" {
                assert!(ran.stderr.contains("locations load"), "{}", ran.stderr);
            }
        }
    }
    // Stdin can be read only once, so it is refused before anything is read or written.
    let ran = fx.run(&["workflows", "strata-deploy", "--file", "addresses=-"]);
    assert_eq!(ran.code, 2, "{}", ran.stderr);
    assert!(ran.stderr.contains("cannot read stdin"), "{}", ran.stderr);
    let log = fx.state.lock().unwrap().log.clone();
    assert!(first_write(&log).is_none(), "{log:?}");
}

#[test]
fn strata_deploy_prisma_access_bundle_loads_without_a_folder_and_commits_derived_folders() {
    let fx = WorkflowFx::start();
    let dir = write_files(
        &fx,
        "pa-live",
        &[
            ("shared-infrastructure-settings.yaml", SHARED_INFRA_FILE),
            ("auth-settings.yaml", AUTH_SETTINGS_FILE),
            ("mobile-users-locations.yaml", LOCATIONS_FILE),
        ],
    );

    let live = fx.run_scm(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--commit",
        "--wait",
        "--poll-interval",
        "1",
        "--output",
        "json",
    ]);
    live.assert_success();
    let receipt = live.json();
    assert_eq!(receipt["status"], "succeeded");
    assert!(receipt.get("container").is_none(), "{}", live.stdout);
    assert_eq!(receipt["commitFolders"], json!(["Shared", "Mobile Users"]));
    assert_eq!(
        step_targets(&receipt, "load"),
        vec![
            "shared-infrastructure-settings",
            "auth-settings",
            "mobile-users-locations"
        ]
    );
    assert_eq!(step_targets(&receipt, "mobile_users_enablement").len(), 1);
    let shared_step = receipt["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["target"] == "shared-infrastructure-settings")
        .unwrap();
    assert!(
        shared_step["detail"]
            .as_str()
            .unwrap()
            .contains("infra_bgp_as"),
        "{shared_step}"
    );

    {
        let store = fx.state.lock().unwrap();
        let enable = store
            .log
            .iter()
            .position(|e| e == "GET mobile-agent/enable")
            .expect("the enablement status is read");
        assert!(enable < first_write(&store.log).unwrap(), "{:?}", store.log);
        assert!(!store.log.iter().any(|e| e == "POST mobile-agent/enable"));
        assert_eq!(store.shared_infra_puts.len(), 1);
        let body = store.shared_infra_puts[0].as_object().unwrap();
        assert_eq!(body["infra_bgp_as"], "65000");
        assert!(body.get("folder").is_none() && body.get("api_key").is_none());
        assert!(!store.shared_infra_puts[0].to_string().contains(EGRESS_KEY));
        assert_eq!(
            store.mu_locations_puts,
            vec![json!({"region": [{"name": "americas", "locations": ["us-east-1"]}]})]
        );
        assert_eq!(
            store.collections["mobile-agent/authentication-settings"][0]["name"],
            "corp-sso"
        );
        assert_eq!(store.commits.len(), 1);
        assert_eq!(
            store.commits[0]["folders"],
            json!(["Shared", "Mobile Users"])
        );
    }

    // Re-running converges: the singletons are unchanged and send nothing.
    let again = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--on-conflict",
        "update",
        "--output",
        "json",
    ]);
    again.assert_success();
    let store = fx.state.lock().unwrap();
    assert_eq!(store.shared_infra_puts.len(), 1);
    assert_eq!(store.mu_locations_puts.len(), 1);
}

#[test]
fn strata_deploy_refuses_mobile_users_keys_before_any_write_when_not_enabled() {
    let fx = WorkflowFx::start();
    fx.state.lock().unwrap().mu_enabled = false;
    let dir = write_files(
        &fx,
        "mixed",
        &[
            ("tags.yaml", "tags:\n  - name: prod\n    color: Blue\n"),
            ("auth-settings.yaml", AUTH_SETTINGS_FILE),
        ],
    );

    let refused = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--folder",
        "Texas",
        "--commit",
        "--output",
        "json",
    ]);
    refused.assert_code(1);
    assert!(
        refused.stderr.contains("mobile-agent enablement enable"),
        "{}",
        refused.stderr
    );
    {
        let store = fx.state.lock().unwrap();
        assert!(first_write(&store.log).is_none(), "{:?}", store.log);
        assert!(store.log.iter().any(|e| e == "GET mobile-agent/enable"));
        assert!(store.create_order.is_empty());
    }

    // Shared infrastructure settings alone do not need Mobile Users.
    let shared = write_files(
        &fx,
        "shared-only",
        &[("shared-infra.yaml", SHARED_INFRA_FILE)],
    );
    let loaded = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        shared.to_str().unwrap(),
        "--output",
        "json",
    ]);
    loaded.assert_success();
    let store = fx.state.lock().unwrap();
    assert_eq!(
        store
            .log
            .iter()
            .filter(|e| *e == "GET mobile-agent/enable")
            .count(),
        1
    );
    assert_eq!(store.shared_infra_puts.len(), 1);
}

#[test]
fn strata_deploy_resumes_at_the_failed_prisma_access_key() {
    let fx = WorkflowFx::start();
    fx.state.lock().unwrap().mu_locations_fail_put = true;
    let dir = write_files(
        &fx,
        "resume",
        &[
            ("shared-infra.yaml", SHARED_INFRA_FILE),
            ("locations.yaml", LOCATIONS_FILE),
        ],
    );

    let failed = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--commit",
        "--output",
        "json",
    ]);
    failed.assert_code(1);
    let receipt = failed.json();
    assert_eq!(receipt["status"], "failed");
    let resume = receipt["resumeCommands"][0].as_str().unwrap();
    assert!(
        resume.contains("--file mobile-users-locations="),
        "{resume}"
    );
    assert!(
        !resume.contains("shared-infrastructure-settings="),
        "{resume}"
    );
    assert!(resume.contains("--commit-folder Shared"), "{resume}");
    assert!(
        resume.contains("--commit-folder 'Mobile Users'"),
        "{resume}"
    );
    let store = fx.state.lock().unwrap();
    assert_eq!(store.shared_infra_puts.len(), 1);
    assert_eq!(store.mu_locations_puts.len(), 1, "the PUT is never retried");
    assert!(store.commits.is_empty());
}

#[test]
fn strata_deploy_commit_needs_a_folder_the_prisma_access_tier_cannot_derive() {
    let fx = WorkflowFx::start();
    fx.state
        .lock()
        .unwrap()
        .shared_infra
        .as_object_mut()
        .unwrap()
        .remove("folder");
    let dir = write_files(
        &fx,
        "no-folder",
        &[("shared-infra.yaml", SHARED_INFRA_FILE)],
    );

    let refused = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--commit",
        "--output",
        "json",
    ]);
    refused.assert_code(2);
    assert!(
        refused.stderr.contains("--commit-folder"),
        "{}",
        refused.stderr
    );
    assert!(fx.state.lock().unwrap().shared_infra_puts.is_empty());

    let explicit = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--commit",
        "--commit-folder",
        "Prisma Access",
        "--output",
        "json",
    ]);
    explicit.assert_success();
    let store = fx.state.lock().unwrap();
    assert_eq!(store.commits[0]["folders"], json!(["Prisma Access"]));

    // Folder-scoped keys still need a container.
    drop(store);
    let mixed = write_files(
        &fx,
        "mixed-no-folder",
        &[
            ("tags.yaml", "tags:\n  - name: prod\n"),
            ("shared-infra.yaml", SHARED_INFRA_FILE),
        ],
    );
    let no_container = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        mixed.to_str().unwrap(),
    ]);
    no_container.assert_code(2);
}

// ---------------------------------------------------------------------------
// A failed push resumes with `airs strata commit` (every resource is already written)
// ---------------------------------------------------------------------------

/// The words a POSIX shell makes of `command`, as when a user pastes it at a prompt.
fn sh_words(command: &str) -> Vec<String> {
    let out = std::process::Command::new("sh")
        .env_clear()
        .arg("-c")
        .arg(format!("printf '%s\\0' {command}"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "sh rejected {command}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .split_terminator('\0')
        .map(str::to_owned)
        .collect()
}

/// Runs a receipt's resume command (it must start with `airs`) in the same sandbox.
fn run_resume(fx: &WorkflowFx, resume: &str) -> Run {
    let words = sh_words(resume);
    assert_eq!(words.first().map(String::as_str), Some("airs"), "{resume}");
    let mut args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
    args.extend(["--output", "json"]);
    fx.run(&args)
}

#[test]
fn strata_deploy_failed_push_resumes_with_a_runnable_strata_commit() {
    let fx = WorkflowFx::start();
    fx.state.lock().unwrap().push = Push::Status(400);
    let dir = write_files(
        &fx,
        "push-fails",
        &[
            ("shared-infra.yaml", SHARED_INFRA_FILE),
            ("locations.yaml", LOCATIONS_FILE),
        ],
    );

    let failed = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--commit",
        "--description",
        "Ops' wave $HOME `id`",
        "--output",
        "json",
    ]);
    failed.assert_code(1);
    let receipt = failed.json();
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["commitFolders"], json!(["Shared", "Mobile Users"]));
    assert_eq!(step_targets(&receipt, "load").len(), 2, "{receipt}");
    assert_eq!(
        receipt["resumeCommands"],
        json!([
            "airs --tenant prod strata commit --folder Shared --folder 'Mobile Users' --description 'Ops'\\'' wave $HOME `id`'"
        ])
    );

    // The resume pushes the same request the failed push sent, and writes nothing else.
    fx.state.lock().unwrap().push = Push::Accepted;
    let resumed = run_resume(&fx, receipt["resumeCommands"][0].as_str().unwrap());
    resumed.assert_success();
    assert_eq!(resumed.json()["job_id"], "4201", "{}", resumed.stdout);
    let store = fx.state.lock().unwrap();
    assert_eq!(store.commits.len(), 2);
    assert_eq!(store.commits[1], store.commits[0]);
    assert_eq!(store.commits[1]["admin"], json!([format!("cid-{TSG}")]));
    assert_eq!(store.shared_infra_puts.len(), 1);
    assert_eq!(store.mu_locations_puts.len(), 1);
}

const TAGS_FILE: &str = "tags:\n  - name: prod\n    color: Blue\n";

/// A deploy of one tag to `Remote Networks`, pushed with `--wait`.
fn push_and_wait_args(dir: &std::path::Path) -> Vec<String> {
    [
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--folder",
        "Remote Networks",
        "--commit",
        "--description",
        "Ops' wave",
        "--admin",
        "ops@example.com",
        "--wait",
        "--timeout",
        "2",
        "--poll-interval",
        "1",
        "--output",
        "json",
    ]
    .map(str::to_owned)
    .to_vec()
}

const REPUSH: &str = "airs --tenant prod strata commit --folder 'Remote Networks' --description 'Ops'\\'' wave' --admin ops@example.com --wait --timeout 2 --poll-interval 1";
const WAIT: &str = "airs --tenant prod strata jobs wait 4201 --timeout 2 --poll-interval 1";

#[test]
fn strata_deploy_refused_push_with_wait_resumes_with_a_runnable_strata_commit_wait() {
    let fx = WorkflowFx::start();
    fx.state.lock().unwrap().push = Push::Status(400);
    let dir = write_files(&fx, "push-refused", &[("tags.yaml", TAGS_FILE)]);
    let args = push_and_wait_args(&dir);
    let failed = fx.run(&args.iter().map(String::as_str).collect::<Vec<_>>());
    failed.assert_code(1);
    let receipt = failed.json();
    assert_eq!(
        step_targets(&receipt, "commit_and_wait"),
        vec!["Remote Networks"]
    );
    assert_eq!(receipt["resumeCommands"], json!([REPUSH]));

    fx.state.lock().unwrap().push = Push::Accepted;
    let resumed = run_resume(&fx, receipt["resumeCommands"][0].as_str().unwrap());
    resumed.assert_success();
    assert_eq!(resumed.json()["job"]["data"][0]["status_str"], "FIN");
    let store = fx.state.lock().unwrap();
    assert_eq!(store.commits.len(), 2);
    assert_eq!(store.commits[1], store.commits[0]);
    assert_eq!(store.commits[1]["admin"], json!(["ops@example.com"]));
    assert_eq!(store.collections["objects/tags"].len(), 1);
}

// ---------------------------------------------------------------------------
// An accepted push is never repeated, and its job is always named (Forgejo #22)
// ---------------------------------------------------------------------------

#[test]
fn strata_deploy_failed_wait_names_the_job_and_never_pushes_again() {
    for job in [Job::Runs, Job::Dropped, Job::Status(500)] {
        let fx = WorkflowFx::start();
        fx.state.lock().unwrap().job = job;
        let dir = write_files(&fx, "wait-fails", &[("tags.yaml", TAGS_FILE)]);
        let args = push_and_wait_args(&dir);
        let failed = fx.run(&args.iter().map(String::as_str).collect::<Vec<_>>());
        failed.assert_code(1);
        let receipt = failed.json();
        assert_eq!(receipt["status"], "failed");
        assert_eq!(receipt["commitJobId"], "4201");
        assert_eq!(receipt["resumeCommands"], json!([WAIT]));
        let note = format!(
            "The push was accepted as commit job 4201; do not push again. Wait for it with `{WAIT}`."
        );
        assert!(failed.stderr.contains(&note), "{}", failed.stderr);
        assert!(receipt["steps"].to_string().contains(&note), "{receipt}");
        assert!(!failed.stderr.contains("Re-run"), "{}", failed.stderr);

        // The resume waits for the same job and pushes nothing.
        fx.state.lock().unwrap().job = Job::Succeeds;
        let resumed = run_resume(&fx, WAIT);
        resumed.assert_success();
        assert_eq!(resumed.json()["data"][0]["id"], "4201");
        assert_eq!(fx.state.lock().unwrap().commits.len(), 1);
    }
}

#[test]
fn strata_deploy_failed_job_is_reported_and_neither_waits_nor_pushes_again() {
    let fx = WorkflowFx::start();
    fx.state.lock().unwrap().job = Job::Fails;
    let dir = write_files(&fx, "job-fails", &[("tags.yaml", TAGS_FILE)]);
    let args = push_and_wait_args(&dir);
    let failed = fx.run(&args.iter().map(String::as_str).collect::<Vec<_>>());
    failed.assert_code(1);
    let receipt = failed.json();
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["commitJobId"], "4201");
    assert_eq!(
        receipt["resumeCommands"],
        json!(["airs --tenant prod strata jobs get 4201"])
    );
    assert!(
        failed
            .stderr
            .contains("Commit job 4201 finished with result 'FAIL'")
            && failed.stderr.contains("waiting again does not help"),
        "{}",
        failed.stderr
    );
    run_resume(&fx, receipt["resumeCommands"][0].as_str().unwrap()).assert_success();
    assert_eq!(fx.state.lock().unwrap().commits.len(), 1);
}

#[test]
fn strata_deploy_unknown_push_outcome_looks_at_the_jobs_first() {
    for push in [
        Push::Status(500),
        Push::Dropped,
        Push::NotAccepted,
        Push::Unreadable,
    ] {
        let fx = WorkflowFx::start();
        fx.state.lock().unwrap().push = push;
        let dir = write_files(&fx, "push-unknown", &[("tags.yaml", TAGS_FILE)]);
        let args = push_and_wait_args(&dir);
        let failed = fx.run(&args.iter().map(String::as_str).collect::<Vec<_>>());
        failed.assert_code(1);
        let receipt = failed.json();
        assert!(receipt.get("commitJobId").is_none(), "{receipt}");
        assert_eq!(
            receipt["resumeCommands"],
            json!(["airs --tenant prod strata jobs list"])
        );
        for text in [
            "Look for its job with `airs --tenant prod strata jobs list` before pushing again."
                .to_owned(),
            format!("If there is no such job, push with `{REPUSH}`."),
        ] {
            assert!(failed.stderr.contains(&text), "{}", failed.stderr);
        }
        assert!(!failed.stderr.contains("Re-run"), "{}", failed.stderr);
        assert_eq!(fx.state.lock().unwrap().commits.len(), 1);
    }
}

#[test]
fn strata_deploy_signal_during_the_push_names_the_job_list() {
    for (signal, code) in [("INT", 130), ("TERM", 143)] {
        let fx = WorkflowFx::start();
        fx.state.lock().unwrap().push = Push::Hangs;
        let dir = write_files(&fx, "push-signal", &[("tags.yaml", TAGS_FILE)]);
        let args = push_and_wait_args(&dir);
        let running = spawn(
            &airs(),
            &fx.sandbox,
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            &RunOptions::new().expect_signal(),
        );
        let deadline = Instant::now() + Duration::from_secs(20);
        while fx.state.lock().unwrap().commits.is_empty() {
            assert!(Instant::now() < deadline, "the push never started");
            std::thread::sleep(Duration::from_millis(20));
        }
        running.send_signal(signal);
        let out = running.wait();
        out.assert_code(code);
        assert_eq!(out.stdout, "");
        assert_eq!(
            out.stderr,
            "\n  ✗ Error: Interrupted; the push may have been accepted (outcome unknown). Look for its job with `airs --tenant prod strata jobs list` before pushing again.\n\n"
        );
        assert_eq!(fx.state.lock().unwrap().commits.len(), 1);
    }
}

/// A receipt that cannot be written never hides the job or the first failure.
#[cfg(target_os = "linux")]
#[test]
fn strata_deploy_names_the_job_when_the_receipt_is_lost() {
    let lost = "AISEC_SDK_ERROR:Output could not be written to stdout";
    for job in [Job::Runs, Job::Succeeds] {
        let fx = WorkflowFx::start();
        fx.state.lock().unwrap().job = job;
        let dir = write_files(&fx, "receipt-lost", &[("tags.yaml", TAGS_FILE)]);
        let args = push_and_wait_args(&dir);
        let failed = run(
            &airs(),
            &fx.sandbox,
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            &RunOptions::new().full_stdout(),
        );
        failed.assert_code(1);
        let note = format!(
            "    The push was accepted as commit job 4201; do not push again. Wait for it with `{WAIT}`.\n"
        );
        let expected = if job == Job::Runs {
            format!("\n  ✗ Error: AISEC_SDK_ERROR:Request timed out after 2s\n{note}    {lost}\n\n")
        } else {
            format!("\n  ✗ Error: {lost}\n{note}\n")
        };
        assert_eq!(failed.stderr, expected);
        assert_eq!(fx.state.lock().unwrap().commits.len(), 1);
    }
}

#[test]
fn strata_deploy_signal_during_the_wait_names_the_job() {
    for (signal, code) in [("INT", 130), ("TERM", 143)] {
        let fx = WorkflowFx::start();
        fx.state.lock().unwrap().job = Job::Runs;
        let dir = write_files(&fx, "wait-signal", &[("tags.yaml", TAGS_FILE)]);
        let mut args = push_and_wait_args(&dir);
        let timeout = args.iter().position(|arg| arg == "--timeout").unwrap() + 1;
        args[timeout] = "60".to_owned();
        let running = spawn(
            &airs(),
            &fx.sandbox,
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            &RunOptions::new().expect_signal(),
        );
        let deadline = Instant::now() + Duration::from_secs(20);
        while !fx
            .state
            .lock()
            .unwrap()
            .log
            .contains(&"GET jobs/4201".to_owned())
        {
            assert!(Instant::now() < deadline, "the wait never started");
            std::thread::sleep(Duration::from_millis(20));
        }
        running.send_signal(signal);
        let out = running.wait();
        out.assert_code(code);
        assert_eq!(out.stdout, "");
        assert_eq!(
            out.stderr,
            "\n  ✗ Error: Interrupted; the push was accepted as commit job 4201; do not push again. Wait for it with `airs --tenant prod strata jobs wait 4201 --timeout 60 --poll-interval 1`.\n\n"
        );
        assert_eq!(fx.state.lock().unwrap().commits.len(), 1);
    }
}

// ---------------------------------------------------------------------------
// The push options are checked first and survive a resume (Forgejo #23, #24)
// ---------------------------------------------------------------------------

#[test]
fn strata_deploy_checks_the_push_options_before_any_request() {
    let fx = WorkflowFx::start();
    let dir = write_files(&fx, "bad-push", &[("tags.yaml", TAGS_FILE)]);
    let long = "x".repeat(256);
    for (flag, value) in [
        ("--description", ""),
        ("--description", long.as_str()),
        ("--description", "a\nb"),
        ("--admin", "a\nb"),
        ("--commit-folder", "a\nb"),
    ] {
        for dry_run in [false, true] {
            let mut args = vec![
                "workflows",
                "strata-deploy",
                "--dir",
                dir.to_str().unwrap(),
                "--folder",
                "Texas",
                "--commit",
                flag,
                value,
            ];
            if dry_run {
                args.push("--dry-run");
            }
            let refused = fx.run(&args);
            refused.assert_code(2);
            assert!(
                refused.stderr.contains(&format!("Invalid {flag}: ")),
                "{}",
                refused.stderr
            );
        }
    }
    assert_eq!(fx.state.lock().unwrap().requests, 0);
}

#[test]
fn strata_deploy_resume_after_a_failed_load_keeps_every_option() {
    let fx = WorkflowFx::start();
    fx.state.lock().unwrap().mu_locations_fail_put = true;
    let dir = write_files(&fx, "all-options", &[("locations.yaml", LOCATIONS_FILE)]);
    let failed = fx.run(&[
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--position",
        "post",
        "--commit",
        "--commit-folder",
        r"Austin\, TX,Dallas",
        "--description",
        "wave 2",
        "--admin",
        r"Ops\, Sec",
        "--wait",
        "--timeout",
        "60",
        "--poll-interval",
        "1",
        "--output",
        "json",
    ]);
    failed.assert_code(1);
    let receipt = failed.json();
    let resume = receipt["resumeCommands"][0].as_str().unwrap();
    assert!(
        resume.ends_with(
            r"--position post --on-conflict update --commit --commit-folder 'Austin\, TX' --commit-folder Dallas --description 'wave 2' --admin 'Ops\, Sec' --wait --timeout 60 --poll-interval 1"
        ),
        "{resume}"
    );

    fx.state.lock().unwrap().mu_locations_fail_put = false;
    run_resume(&fx, resume).assert_success();
    let store = fx.state.lock().unwrap();
    assert_eq!(store.commits.len(), 1);
    assert_eq!(store.commits[0]["folders"], json!(["Austin, TX", "Dallas"]));
    assert_eq!(store.commits[0]["admin"], json!(["Ops, Sec"]));
    assert_eq!(store.commits[0]["description"], "wave 2");
}

// ---------------------------------------------------------------------------
// Recovery commands keep the tenant the run used (9.8.1 review, Forgejo #20)
// ---------------------------------------------------------------------------

#[test]
fn strata_deploy_recovery_commands_keep_the_explicit_tenant() {
    let fx = WorkflowFx::start();
    let (dev, _dev_server) = fx.add_active_dev_tenant();
    fx.state.lock().unwrap().push = Push::Status(400);
    let dir = write_files(
        &fx,
        "two-tenants",
        &[
            ("shared-infra.yaml", SHARED_INFRA_FILE),
            ("locations.yaml", LOCATIONS_FILE),
        ],
    );

    // `prod` is not the active tenant: only the explicit flag selects it.
    let failed = fx.run(&[
        "--tenant",
        "prod",
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--commit",
        "--description",
        "review",
        "--output",
        "json",
    ]);
    failed.assert_code(1);
    let receipt = failed.json();
    assert_eq!(
        receipt["resumeCommands"],
        json!([
            "airs --tenant prod strata commit --folder Shared --folder 'Mobile Users' --description review"
        ]),
        "{receipt}"
    );

    // Pasted as printed (with `dev` still active), the resume pushes `prod` again and
    // never reaches `dev`.
    fx.state.lock().unwrap().push = Push::Accepted;
    let resumed = run_resume(&fx, receipt["resumeCommands"][0].as_str().unwrap());
    resumed.assert_success();
    assert_eq!(fx.state.lock().unwrap().commits.len(), 2);
    let dev = dev.lock().unwrap();
    assert!(dev.commits.is_empty(), "the active tenant was committed");
    assert!(dev.shared_infra_puts.is_empty() && dev.mu_locations_puts.is_empty());
}

#[test]
fn strata_deploy_commit_job_hint_names_the_tenant() {
    let fx = WorkflowFx::start();
    let (dev, _dev_server) = fx.add_active_dev_tenant();
    let dir = write_files(&fx, "job-hint", &[("shared-infra.yaml", SHARED_INFRA_FILE)]);
    let out = fx.run(&[
        "--tenant",
        "prod",
        "workflows",
        "strata-deploy",
        "--dir",
        dir.to_str().unwrap(),
        "--commit",
        "--description",
        "review",
        "--output",
        "json",
    ]);
    out.assert_success();
    let receipt = out.json();
    let commit = receipt["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["step"] == "commit")
        .unwrap();
    assert!(
        commit["detail"]
            .as_str()
            .unwrap()
            .contains("run `airs --tenant prod strata jobs wait 4201` to monitor"),
        "{commit}"
    );
    assert!(dev.lock().unwrap().commits.is_empty());
}
