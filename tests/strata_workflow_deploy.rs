//! Loopback end-to-end tests for `airs workflows strata-deploy` / `scm workflows strata-deploy`:
//! offline `--dry-run` schema validation & dependency ordering, live multi-resource load +
//! commit + wait, fail-closed conflict handling with partial-failure receipts & resume commands,
//! and local exit-2 argument validation.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-deploy-workflow-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    create_order: Vec<String>,
    commits: Vec<Value>,
    requests: usize,
    next_id: u32,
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
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    let id = store.alloc_uuid();
    map.insert("id".into(), Value::String(id));
    let key = format!("{plane}/{resource}");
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

async fn candidate_push(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.requests += 1;
    store.commits.push(body);
    Ok(Json(json!({
        "success": true,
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
    state.lock().unwrap().requests += 1;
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
            "status_str": "FIN",
            "job_result": "2",
            "result_i": "2",
            "result_str": "OK",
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

impl WorkflowFx {
    fn start() -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route(
                "/config/operations/v1/config-versions/candidate:push",
                post(candidate_push),
            )
            .route("/config/operations/v1/jobs/{job_id}", get(get_job))
            .route(
                "/config/{plane}/v1/{resource}",
                get(list_any).post(create_any),
            )
            .route(
                "/config/{plane}/v1/{resource}/{id}",
                axum::routing::put(update_any),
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
