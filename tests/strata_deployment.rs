//! Loopback end-to-end tests for `airs strata deployment` / `scm strata deployment`
//! covering all 7 Prisma Access Deployment services (`docs/STRATA_CLI_DESIGN.md` §6):
//! `remote-networks`, `service-connections`, `bandwidth-allocations`, `bgp-routing`,
//! `internal-dns-servers`, `locations`, and `shared-infrastructure-settings`.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-deployment-token-100";
const EGRESS_KEY: &str = "FAKE-EGRESS-API-KEY-5512";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Debug, Clone)]
struct RecordedBandwidthDelete {
    name: Option<String>,
    spn_name_list: Option<String>,
}

struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    bgp_routing: Value,
    locations: Vec<Value>,
    bandwidth_deletes: Vec<RecordedBandwidthDelete>,
    shared_infra: Value,
    shared_infra_puts: Vec<Value>,
    shared_infra_requests: u32,
    shared_infra_fail_put: bool,
    next_id: u32,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            collections: BTreeMap::new(),
            bgp_routing: json!({
                "routing_preference": {"default": {}},
                "backbone_routing": "no-asymmetric-routing",
                "accept_route_over_SC": false,
                "outbound_routes_for_services": ["10.10.0.0/16"],
                "add_host_route_to_ike_peer": false,
                "withdraw_static_route": false
            }),
            locations: vec![
                json!({
                    "value": "us-east-1",
                    "display": "US East",
                    "continent": "North America",
                    "region": "us-east",
                    "aggregate_region": "us-east-agg",
                    "latitude": 39.04,
                    "longitude": -77.49
                }),
                json!({
                    "value": "eu-west-1",
                    "display": "Europe West",
                    "continent": "Europe",
                    "region": "eu-west",
                    "aggregate_region": "eu-west-agg",
                    "latitude": 50.11,
                    "longitude": 8.68
                }),
            ],
            bandwidth_deletes: Vec::new(),
            shared_infra: json!({
                "folder": "Shared",
                "infra_bgp_as": "65534",
                "infrastructure_subnet": "172.16.0.0/23",
                "ipv6": false,
                "infrastructure_subnet_ipv6": "2001:db8::/56",
                "tunnel_monitor_ip_address": "169.254.0.1",
                "captive_portal_redirect_ip_address": "10.0.0.1",
                "loopback_ips": ["10.1.1.1"],
                "egress_ip_notification_url": "https://hooks.example.test/egress",
                "api_key": EGRESS_KEY,
                "connector-connector-blocks": ["10.200.0.0/24"],
                "connector-application-blocks": ["10.201.0.0/24"],
                "future_wire_field": "preserved"
            }),
            shared_infra_puts: Vec::new(),
            shared_infra_requests: 0,
            shared_infra_fail_put: false,
            next_id: 0,
        }
    }
}

impl Store {
    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-9300-{:012}", self.next_id)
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

fn filter_collection(items: &[Map<String, Value>], query: &HashMap<String, String>) -> Value {
    let filtered: Vec<Value> = items
        .iter()
        .filter(|item| {
            for key in ["folder", "snippet", "device", "name"] {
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

async fn list_remote_networks(
    State(state): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let empty = Vec::new();
    let items = store.collections.get("remote-networks").unwrap_or(&empty);
    Ok(Json(filter_collection(items, &query)))
}

async fn create_remote_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    let id = store.alloc_uuid();
    map.insert("id".into(), Value::String(id));
    store
        .collections
        .entry("remote-networks".into())
        .or_default()
        .push(map.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn get_remote_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let items = store
        .collections
        .get("remote-networks")
        .ok_or(StatusCode::NOT_FOUND)?;
    let found = items
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(Value::Object(found.clone())))
}

async fn update_remote_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    map.insert("id".into(), Value::String(id.clone()));
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut("remote-networks")
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    Ok(Json(Value::Object(map)))
}

async fn delete_remote_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut("remote-networks")
        .ok_or(StatusCode::NOT_FOUND)?;
    let before = items.len();
    items.retain(|item| item.get("id").and_then(Value::as_str) != Some(id.as_str()));
    if items.len() == before {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

async fn list_deployment_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let empty = Vec::new();
    let items = store.collections.get(&resource).unwrap_or(&empty);
    Ok(Json(filter_collection(items, &query)))
}

async fn create_deployment_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    if resource != "bandwidth-allocations" {
        let id = store.alloc_uuid();
        map.insert("id".into(), Value::String(id));
    }
    if resource == "service-connections" && !map.contains_key("folder") {
        map.insert("folder".into(), Value::String("Service Connections".into()));
    }
    store
        .collections
        .entry(resource)
        .or_default()
        .push(map.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn get_deployment_resource(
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

async fn update_deployment_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    map.insert("id".into(), Value::String(id.clone()));
    if resource == "service-connections" && !map.contains_key("folder") {
        map.insert("folder".into(), Value::String("Service Connections".into()));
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

async fn delete_deployment_resource(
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

async fn update_bandwidth_allocation(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let name = map
        .get("name")
        .and_then(Value::as_str)
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_owned();
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut("bandwidth-allocations")
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("name").and_then(Value::as_str) == Some(name.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    Ok(Json(Value::Object(map)))
}

async fn delete_bandwidth_allocation(
    State(state): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let name = query.get("name").cloned();
    let spn_name_list = query.get("spn_name_list").cloned();
    let mut store = state.lock().unwrap();
    store.bandwidth_deletes.push(RecordedBandwidthDelete {
        name: name.clone(),
        spn_name_list: spn_name_list.clone(),
    });
    let Some(target) = name else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let items = store
        .collections
        .get_mut("bandwidth-allocations")
        .ok_or(StatusCode::NOT_FOUND)?;
    let before = items.len();
    items.retain(|item| item.get("name").and_then(Value::as_str) != Some(target.as_str()));
    if items.len() == before {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

async fn get_bgp_routing(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    Ok(Json(store.bgp_routing.clone()))
}

async fn put_bgp_routing(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let Some(patch) = body.as_object() else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let current = store.bgp_routing.as_object_mut().unwrap();
    for (k, v) in patch {
        current.insert(k.clone(), v.clone());
    }
    Ok(Json(store.bgp_routing.clone()))
}

async fn get_shared_infra(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.shared_infra_requests += 1;
    Ok(Json(store.shared_infra.clone()))
}

async fn put_shared_infra(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.shared_infra_requests += 1;
    store.shared_infra_puts.push(body.clone());
    if store.shared_infra_fail_put {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    let Some(patch) = body.as_object() else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let current = store.shared_infra.as_object_mut().unwrap();
    for (k, v) in patch {
        if v.is_null() {
            current.remove(k);
        } else {
            current.insert(k.clone(), v.clone());
        }
    }
    Ok(Json(store.shared_infra.clone()))
}

async fn list_locations(
    State(state): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    Ok(Json(Value::Array(store.locations.clone())))
}

struct DeploymentFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl DeploymentFx {
    fn start() -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route(
                "/sse/config/v1/remote-networks",
                get(list_remote_networks).post(create_remote_network),
            )
            .route(
                "/sse/config/v1/remote-networks/{id}",
                get(get_remote_network)
                    .put(update_remote_network)
                    .delete(delete_remote_network),
            )
            .route(
                "/config/deployment/v1/bandwidth-allocations",
                get(
                    |s: State<Shared>, h: HeaderMap, q: Query<HashMap<String, String>>| async move {
                        list_deployment_resource(s, h, Path("bandwidth-allocations".to_owned()), q)
                            .await
                    },
                )
                .post(
                    |s: State<Shared>, h: HeaderMap, b: Json<Value>| async move {
                        create_deployment_resource(
                            s,
                            h,
                            Path("bandwidth-allocations".to_owned()),
                            b,
                        )
                        .await
                    },
                )
                .put(update_bandwidth_allocation)
                .delete(delete_bandwidth_allocation),
            )
            .route(
                "/config/deployment/v1/bgp-routing",
                get(get_bgp_routing).put(put_bgp_routing),
            )
            .route("/config/deployment/v1/locations", get(list_locations))
            .route(
                "/config/deployment/v1/shared-infrastructure-settings",
                get(get_shared_infra).put(put_shared_infra),
            )
            .route(
                "/config/deployment/v1/{resource}",
                get(list_deployment_resource).post(create_deployment_resource),
            )
            .route(
                "/config/deployment/v1/{resource}/{id}",
                get(get_deployment_resource)
                    .put(update_deployment_resource)
                    .delete(delete_deployment_resource),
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
             mgmtTsgId = \"{TSG}\"\n\
             strataDefaultFolder = \"Remote Networks\"\n"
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
        sandbox.add_secret("egress IP notification API key", EGRESS_KEY);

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
fn remote_networks_crud_rmw_bgp_secret_redaction_and_backup_load() {
    let fx = DeploymentFx::start();
    let bgp_secret = "FAKE-RN-BGP-SECRET-9941";

    let created = fx.run_with_stdin(
        &[
            "strata",
            "deployment",
            "remote-networks",
            "create",
            "--name",
            "branch-nyc",
            "--region",
            "us-east-1",
            "--ipsec-tunnel",
            "tun-nyc",
            "--spn-name",
            "us-east-spn",
            "--subnets",
            "10.10.0.0/16,10.11.0.0/16",
            "--bgp",
            "enable=true,peer_as=65001",
            "--bgp-secret-stdin",
            "--debug",
            "--output",
            "json",
        ],
        &format!("{bgp_secret}\n"),
    );
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    let body: Value = serde_json::from_str(&created.stdout).unwrap();
    assert_eq!(body["name"], "branch-nyc");
    assert_eq!(body["folder"], "Remote Networks");
    assert_eq!(body["region"], "us-east-1");
    assert_eq!(body["protocol"]["bgp"]["peer_as"], "65001");
    assert_eq!(body["protocol"]["bgp"]["secret"], bgp_secret);
    assert!(
        !extract_debug_log(&created.stderr).contains(bgp_secret),
        "BGP secret must never appear in --debug JSONL logs"
    );

    // RMW update adding and removing subnets, plus `scm` alias get.
    let updated = fx.run(&[
        "strata",
        "dep",
        "remote-network",
        "update",
        "branch-nyc",
        "--add-subnet",
        "10.12.0.0/16",
        "--remove-subnet",
        "10.11.0.0/16",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let updated_json: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(
        updated_json["subnets"],
        json!(["10.10.0.0/16", "10.12.0.0/16"])
    );

    let via_scm = fx.run_scm(&[
        "strata",
        "deployment",
        "remote-networks",
        "get",
        "branch-nyc",
        "--output",
        "json",
    ]);
    assert_eq!(via_scm.code, 0, "stderr: {}", via_scm.stderr);
    let got: Value = serde_json::from_str(&via_scm.stdout).unwrap();
    assert_eq!(got["spn_name"], "us-east-spn");

    // YAML backup -> delete -> declarative YAML load.
    let backup_path = fx.sandbox.cwd().join("rn-backup.yaml");
    let backup = fx.run_write(&[
        "strata",
        "deployment",
        "remote-networks",
        "backup",
        "--file",
        backup_path.to_str().unwrap(),
    ]);
    assert_eq!(backup.code, 0, "stderr: {}", backup.stderr);
    assert!(backup_path.exists());

    let del = fx.run(&[
        "strata",
        "deployment",
        "remote-networks",
        "delete",
        "branch-nyc",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(del.code, 0, "stderr: {}", del.stderr);

    let loaded = fx.run(&[
        "strata",
        "deployment",
        "remote-networks",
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

#[test]
fn service_connections_fixed_folder_secret_file_redaction_and_rmw() {
    let fx = DeploymentFx::start();
    let peer_secret = "FAKE-SC-PEER-SECRET-8821";
    let secret_file = fx.sandbox.cwd().join("sc-peer-secret.txt");
    std::fs::write(&secret_file, format!("{peer_secret}\n")).unwrap();

    let created = fx.run(&[
        "strata",
        "deployment",
        "service-connections",
        "create",
        "--name",
        "dc-primary",
        "--region",
        "us-west-1",
        "--ipsec-tunnel",
        "tun-dc1",
        "--backup-sc",
        "dc-secondary",
        "--subnets",
        "172.16.0.0/16",
        "--source-nat",
        "true",
        "--bgp-peer-secret-file",
        secret_file.to_str().unwrap(),
        "--debug",
        "--output",
        "json",
    ]);
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    let body: Value = serde_json::from_str(&created.stdout).unwrap();
    assert_eq!(body["folder"], "Service Connections");
    assert_eq!(body["backup_SC"], "dc-secondary");
    assert_eq!(body["source_nat"], true);
    assert_eq!(body["bgp_peer"]["secret"], peer_secret);
    assert!(
        !extract_debug_log(&created.stderr).contains(peer_secret),
        "Service Connection BGP peer secret must never appear in --debug JSONL logs"
    );

    let updated = fx.run(&[
        "strata",
        "deployment",
        "service-connections",
        "update",
        "dc-primary",
        "--add-subnet",
        "172.17.0.0/16",
        "--no-export-community",
        "Enabled-In",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let upd: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(upd["subnets"], json!(["172.16.0.0/16", "172.17.0.0/16"]));
    assert_eq!(upd["no_export_community"], "Enabled-In");

    let deleted = fx.run(&[
        "strata",
        "deployment",
        "service-connections",
        "delete",
        "dc-primary",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(deleted.code, 0, "stderr: {}", deleted.stderr);
}

#[test]
fn bandwidth_allocations_crud_and_query_addressed_delete() {
    let fx = DeploymentFx::start();

    let created = fx.run(&[
        "strata",
        "deployment",
        "bandwidth-allocations",
        "create",
        "--name",
        "us-east-1",
        "--allocated-bandwidth",
        "500",
        "--spn-name",
        "us-east-spn-1,us-east-spn-2",
        "--qos-enabled",
        "true",
        "--qos-guaranteed-ratio",
        "25.5",
        "--output",
        "json",
    ]);
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    let body: Value = serde_json::from_str(&created.stdout).unwrap();
    assert_eq!(body["name"], "us-east-1");
    assert_eq!(body["allocated_bandwidth"], 500.0);
    assert_eq!(body["qos"]["enabled"], true);

    let fetched = fx.run(&[
        "strata",
        "deployment",
        "bandwidth-allocations",
        "get",
        "us-east-1",
        "--output",
        "json",
    ]);
    assert_eq!(fetched.code, 0, "stderr: {}", fetched.stderr);
    let got: Value = serde_json::from_str(&fetched.stdout).unwrap();
    assert_eq!(
        got["spn_name_list"],
        json!(["us-east-spn-1", "us-east-spn-2"])
    );

    let updated = fx.run(&[
        "strata",
        "deployment",
        "bandwidth-allocations",
        "update",
        "us-east-1",
        "--allocated-bandwidth",
        "1000",
        "--add-spn-name",
        "us-east-spn-3",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let upd: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(upd["allocated_bandwidth"], 1000.0);
    assert_eq!(
        upd["spn_name_list"],
        json!(["us-east-spn-1", "us-east-spn-2", "us-east-spn-3"])
    );

    // Query-addressed delete: DELETE ?name=us-east-1&spn_name_list=us-east-spn-1,us-east-spn-2
    let deleted = fx.run(&[
        "strata",
        "deployment",
        "bandwidth-allocations",
        "delete",
        "--name",
        "us-east-1",
        "--spn-name",
        "us-east-spn-1,us-east-spn-2",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(deleted.code, 0, "stderr: {}", deleted.stderr);
    let deletes = fx.state.lock().unwrap().bandwidth_deletes.clone();
    assert_eq!(deletes.len(), 1);
    assert_eq!(deletes[0].name.as_deref(), Some("us-east-1"));
    assert_eq!(
        deletes[0].spn_name_list.as_deref(),
        Some("us-east-spn-1,us-east-spn-2")
    );
}

#[test]
fn bgp_routing_singleton_get_update_and_reset() {
    let fx = DeploymentFx::start();

    let initial = fx.run(&[
        "strata",
        "deployment",
        "bgp-routing",
        "get",
        "--output",
        "json",
    ]);
    assert_eq!(initial.code, 0, "stderr: {}", initial.stderr);
    let init_json: Value = serde_json::from_str(&initial.stdout).unwrap();
    assert_eq!(init_json["backbone_routing"], "no-asymmetric-routing");

    let updated = fx.run(&[
        "strata",
        "deployment",
        "bgp",
        "update",
        "--routing-preference",
        "hot-potato-routing",
        "--backbone-routing",
        "asymmetric-routing-with-load-share",
        "--accept-route-over-sc",
        "true",
        "--add-outbound-route",
        "10.20.0.0/16",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let upd: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(upd["routing_preference"], json!({"hot_potato_routing": {}}));
    assert_eq!(upd["accept_route_over_SC"], true);
    assert_eq!(
        upd["outbound_routes_for_services"],
        json!(["10.10.0.0/16", "10.20.0.0/16"])
    );

    let reset = fx.run(&[
        "strata",
        "deployment",
        "bgp-routing",
        "reset",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(reset.code, 0, "stderr: {}", reset.stderr);
    let after_reset = fx.run(&[
        "strata",
        "deployment",
        "bgp-routing",
        "get",
        "--output",
        "json",
    ]);
    assert_eq!(after_reset.code, 0, "stderr: {}", after_reset.stderr);
    let reset_json: Value = serde_json::from_str(&after_reset.stdout).unwrap();
    assert_eq!(reset_json["routing_preference"], json!({"default": {}}));
    assert_eq!(reset_json["accept_route_over_SC"], false);
}

#[test]
fn internal_dns_servers_crud_and_locations_read_only() {
    let fx = DeploymentFx::start();

    let created = fx.run(&[
        "strata",
        "deployment",
        "internal-dns-servers",
        "create",
        "--name",
        "corp-dns",
        "--primary",
        "10.0.0.53",
        "--secondary",
        "10.0.0.54",
        "--domain-name",
        "corp.local,internal.example",
        "--output",
        "json",
    ]);
    assert_eq!(created.code, 0, "stderr: {}", created.stderr);
    let body: Value = serde_json::from_str(&created.stdout).unwrap();
    assert_eq!(body["name"], "corp-dns");
    assert_eq!(body["primary"], "10.0.0.53");

    let updated = fx.run(&[
        "strata",
        "deployment",
        "internal-dns-servers",
        "update",
        "corp-dns",
        "--add-domain-name",
        "lab.local",
        "--remove-domain-name",
        "internal.example",
        "--output",
        "json",
    ]);
    assert_eq!(updated.code, 0, "stderr: {}", updated.stderr);
    let upd: Value = serde_json::from_str(&updated.stdout).unwrap();
    assert_eq!(upd["domain_name"], json!(["corp.local", "lab.local"]));

    let listed = fx.run(&[
        "strata",
        "deployment",
        "locations",
        "list",
        "--continent",
        "North America",
        "--output",
        "json",
    ]);
    assert_eq!(listed.code, 0, "stderr: {}", listed.stderr);
    let locs: Value = serde_json::from_str(&listed.stdout).unwrap();
    assert_eq!(locs.as_array().unwrap().len(), 1);
    assert_eq!(locs[0]["value"], "us-east-1");

    let got = fx.run(&[
        "strata",
        "deployment",
        "network-locations",
        "get",
        "EU-WEST-1",
        "--output",
        "json",
    ]);
    assert_eq!(got.code, 0, "stderr: {}", got.stderr);
    let loc: Value = serde_json::from_str(&got.stdout).unwrap();
    assert_eq!(loc["display"], "Europe West");
}

#[test]
fn deployment_local_usage_validation_exits_2() {
    let fx = DeploymentFx::start();

    let bad_bgp = fx.run(&[
        "strata",
        "deployment",
        "bgp-routing",
        "update",
        "--routing-preference",
        "invalid-mode",
    ]);
    assert_eq!(bad_bgp.code, 2, "stderr: {}", bad_bgp.stderr);

    let bad_bw = fx.run(&[
        "strata",
        "deployment",
        "bandwidth-allocations",
        "create",
        "--name",
        "us-east-1",
        "--allocated-bandwidth",
        "-5",
    ]);
    assert_eq!(bad_bw.code, 2, "stderr: {}", bad_bw.stderr);

    let bad_rn = fx.run(&[
        "strata",
        "deployment",
        "remote-networks",
        "create",
        "--name",
        "branch-nyc",
        "--region",
        "us-east-1",
        "--bgp-secret",
        "a",
        "--bgp-secret-stdin",
    ]);
    assert_eq!(bad_rn.code, 2, "stderr: {}", bad_rn.stderr);
}

// ---------------------------------------------------------------------------
// shared-infrastructure-settings (singleton, scm-sdk 0.10.0)
// ---------------------------------------------------------------------------

const SHARED_INFRA_WRITABLE: [&str; 6] = [
    "infrastructure_subnet",
    "infrastructure_subnet_ipv6",
    "infra_bgp_as",
    "egress_ip_notification_url",
    "connector-connector-blocks",
    "connector-application-blocks",
];

#[test]
fn shared_infrastructure_settings_get_redacts_the_api_key_in_every_format() {
    let fx = DeploymentFx::start();

    let got = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "get",
        "--output",
        "json",
    ]);
    got.assert_success();
    let value = got.json();
    assert_eq!(value["api_key"], "[REDACTED]");
    assert_eq!(value["infra_bgp_as"], "65534");
    assert_eq!(value["infrastructure_subnet"], "172.16.0.0/23");
    assert_eq!(value["loopback_ips"], json!(["10.1.1.1"]));
    assert_eq!(
        value["connector-connector-blocks"],
        json!(["10.200.0.0/24"])
    );
    assert_eq!(
        value["egress_ip_notification_url"],
        "https://hooks.example.test/egress"
    );
    assert_eq!(value["future_wire_field"], "preserved");

    for (alias, format) in [
        ("shared-infra", "pretty"),
        ("shared-infrastructure", "table"),
    ] {
        let shown = fx.run(&["strata", "deployment", alias, "get", "--output", format]);
        shown.assert_success();
        assert!(!shown.stdout.contains(EGRESS_KEY));
        assert!(shown.stdout.contains("[REDACTED]"), "{}", shown.stdout);
        assert!(shown.stdout.contains("172.16.0.0/23"), "{}", shown.stdout);
    }

    let debugged = fx.run(&[
        "strata",
        "deployment",
        "shared-infra",
        "get",
        "--debug",
        "--output",
        "json",
    ]);
    debugged.assert_success();
    let log = extract_debug_log(&debugged.stderr);
    assert!(log.contains("shared-infrastructure-settings"), "{log}");
    assert!(!log.contains(EGRESS_KEY));

    let via_scm = fx.run_scm(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "get",
        "--output",
        "json",
    ]);
    via_scm.assert_success();
    assert_eq!(via_scm.stdout, got.stdout);
}

#[test]
fn shared_infrastructure_settings_never_print_url_credentials() {
    let fx = DeploymentFx::start();
    fx.state.lock().unwrap().shared_infra["egress_ip_notification_url"] =
        json!("https://user:pa55@hooks.example.com/x");

    for format in ["json", "pretty", "table"] {
        let got = fx.run(&[
            "strata",
            "deployment",
            "shared-infrastructure-settings",
            "get",
            "--output",
            format,
        ]);
        got.assert_success();
        assert!(!got.stdout.contains("pa55"), "{format}: {}", got.stdout);
        assert!(!got.stdout.contains("user:"), "{format}: {}", got.stdout);
        assert!(
            got.stdout
                .contains("https://[REDACTED]@hooks.example.com/x"),
            "{format}: {}",
            got.stdout
        );
        assert!(!got.stderr.contains("pa55"), "{format}: {}", got.stderr);
    }

    // The dry-run request shows the live URL the same way.
    let dry = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "update",
        "--infra-bgp-as",
        "65000",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert!(!dry.stdout.contains("pa55"), "{}", dry.stdout);
    assert_eq!(
        dry.json()["request"]["egress_ip_notification_url"],
        "https://[REDACTED]@hooks.example.com/x"
    );
    assert!(fx.state.lock().unwrap().shared_infra_puts.is_empty());
}

#[test]
fn shared_infrastructure_settings_update_sends_only_the_writable_fields() {
    let fx = DeploymentFx::start();

    let updated = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "update",
        "--infra-bgp-as",
        "65535",
        "--add-connector-block",
        "10.202.0.0/24",
        "--application-block",
        "10.210.0.0/24,10.211.0.0/24",
        "--clear-egress-ip-notification-url",
        "--output",
        "json",
    ]);
    updated.assert_success();
    let shown = updated.json();
    assert_eq!(shown["api_key"], "[REDACTED]");
    assert_eq!(shown["infra_bgp_as"], "65535");

    let store = fx.state.lock().unwrap();
    assert_eq!(store.shared_infra_puts.len(), 1);
    let body = store.shared_infra_puts[0].as_object().unwrap();
    let keys: BTreeSet<&str> = body.keys().map(String::as_str).collect();
    assert_eq!(keys, BTreeSet::from(SHARED_INFRA_WRITABLE));
    assert_eq!(body["infra_bgp_as"], "65535");
    assert_eq!(body["infrastructure_subnet"], "172.16.0.0/23");
    assert_eq!(body["infrastructure_subnet_ipv6"], "2001:db8::/56");
    assert_eq!(
        body["connector-connector-blocks"],
        json!(["10.200.0.0/24", "10.202.0.0/24"])
    );
    assert_eq!(
        body["connector-application-blocks"],
        json!(["10.210.0.0/24", "10.211.0.0/24"])
    );
    assert!(body["egress_ip_notification_url"].is_null());
}

#[test]
fn shared_infrastructure_settings_file_keeps_only_writable_fields_and_clear_blocks_sends_empty() {
    let fx = DeploymentFx::start();
    let path = fx.sandbox.cwd().join("shared-infra.json");
    std::fs::write(
        &path,
        serde_json::to_vec(&json!({
            "folder": "Shared",
            "api_key": "[REDACTED]",
            "loopback_ips": ["10.9.9.9"],
            "infrastructure_subnet": "172.18.0.0/23",
            "infra_bgp_as": "65000"
        }))
        .unwrap(),
    )
    .unwrap();

    let updated = fx.run(&[
        "strata",
        "deployment",
        "shared-infra",
        "update",
        "--file",
        path.to_str().unwrap(),
        "--clear-application-blocks",
        "--output",
        "json",
    ]);
    updated.assert_success();
    assert!(
        updated.stderr.contains("api_key, folder, loopback_ips"),
        "{}",
        updated.stderr
    );

    let store = fx.state.lock().unwrap();
    assert_eq!(store.shared_infra_puts.len(), 1);
    let body = store.shared_infra_puts[0].as_object().unwrap();
    assert!(
        body.keys()
            .all(|k| SHARED_INFRA_WRITABLE.contains(&k.as_str()))
    );
    assert_eq!(body["infrastructure_subnet"], "172.18.0.0/23");
    assert_eq!(body["infra_bgp_as"], "65000");
    assert_eq!(body["connector-application-blocks"], json!([]));
    assert_eq!(body["connector-connector-blocks"], json!(["10.200.0.0/24"]));
}

#[test]
fn shared_infrastructure_settings_dry_run_reads_but_never_writes() {
    let fx = DeploymentFx::start();

    let dry = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "update",
        "--infra-bgp-as",
        "65000",
        "--remove-connector-block",
        "10.200.0.0/24",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    let plan = dry.json();
    assert_eq!(plan["dryRun"], true);
    assert_eq!(plan["resource"], "shared-infrastructure-settings");
    assert_eq!(
        plan["changed"],
        json!(["connector-connector-blocks", "infra_bgp_as"])
    );
    assert_eq!(plan["request"]["infra_bgp_as"], "65000");
    assert_eq!(plan["request"]["connector-connector-blocks"], json!([]));
    assert!(plan["request"].get("api_key").is_none());

    let unchanged = fx.run(&[
        "strata",
        "deployment",
        "shared-infra",
        "update",
        "--infra-bgp-as",
        "65534",
        "--dry-run",
        "--output",
        "json",
    ]);
    unchanged.assert_success();
    assert_eq!(unchanged.json()["changed"], json!([]));

    let store = fx.state.lock().unwrap();
    assert!(store.shared_infra_puts.is_empty());
    assert_eq!(store.shared_infra_requests, 2);
}

#[test]
fn shared_infrastructure_settings_usage_errors_exit_2_before_any_request() {
    let fx = DeploymentFx::start();
    let many: Vec<String> = (0..101).map(|i| format!("10.0.{i}.0/24")).collect();
    let many = many.join(",");

    let cases: Vec<Vec<&str>> = vec![
        vec!["get", "--folder", "Texas"],
        vec!["update"],
        vec!["update", "--folder", "Shared", "--infra-bgp-as", "65000"],
        vec!["update", "--connector-block", many.as_str()],
        vec!["update", "--application-block", "  "],
        vec![
            "update",
            "--connector-block",
            "10.1.0.0/24",
            "--add-connector-block",
            "10.2.0.0/24",
        ],
        vec![
            "update",
            "--clear-connector-blocks",
            "--remove-connector-block",
            "10.2.0.0/24",
        ],
        vec![
            "update",
            "--egress-ip-notification-url",
            "https://hooks.example.test/x",
            "--clear-egress-ip-notification-url",
        ],
        vec!["update", "--infrastructure-subnet", "bad\u{7}value"],
        vec!["update", "--set", "api_key=x"],
        vec!["update", "--clear", "loopback_ips"],
    ];
    for case in cases {
        let mut args = vec!["strata", "deployment", "shared-infrastructure-settings"];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
    }
    assert_eq!(fx.state.lock().unwrap().shared_infra_requests, 0);
}

#[test]
fn shared_infrastructure_settings_put_is_sent_once_and_failure_exits_1() {
    let fx = DeploymentFx::start();
    fx.state.lock().unwrap().shared_infra_fail_put = true;

    let failed = fx.run(&[
        "strata",
        "deployment",
        "shared-infra",
        "update",
        "--infra-bgp-as",
        "65001",
        "--output",
        "json",
    ]);
    assert_eq!(failed.code, 1, "stderr: {}", failed.stderr);
    assert!(failed.stdout.is_empty());
    let store = fx.state.lock().unwrap();
    assert_eq!(store.shared_infra_puts.len(), 1);
}

#[test]
fn shared_infrastructure_settings_invalid_payload_exits_2_even_under_dry_run() {
    let fx = DeploymentFx::start();
    // The SDK update model wants a string AS number and a list of blocks.
    let path = fx.sandbox.cwd().join("bad-blocks.json");
    std::fs::write(
        &path,
        serde_json::to_vec(&json!({"connector-connector-blocks": "10.9.0.0/24"})).unwrap(),
    )
    .unwrap();
    let file = path.to_str().unwrap();
    let cases: [&[&str]; 4] = [
        &["--set", "infra_bgp_as=65000", "--dry-run"],
        &["--set", "infra_bgp_as=65000"],
        &["--file", file, "--dry-run"],
        &["--file", file],
    ];
    for case in cases {
        let mut args = vec![
            "strata",
            "deployment",
            "shared-infrastructure-settings",
            "update",
            "--output",
            "json",
        ];
        args.extend(case.iter().copied());
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
        assert!(
            ran.stderr
                .contains("Invalid shared-infrastructure-settings update payload"),
            "{args:?}: {}",
            ran.stderr
        );
        assert!(ran.stdout.is_empty(), "{args:?}: {}", ran.stdout);
    }
    assert!(fx.state.lock().unwrap().shared_infra_puts.is_empty());
}

#[test]
fn shared_infrastructure_settings_update_that_changes_nothing_sends_no_put() {
    let fx = DeploymentFx::start();
    let ran = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "update",
        "--infra-bgp-as",
        "65534",
        "--set-string",
        "infrastructure_subnet=172.16.0.0/23",
        "--output",
        "json",
    ]);
    ran.assert_success();
    assert!(
        ran.stderr
            .contains("Shared infrastructure settings already match; nothing was sent"),
        "{}",
        ran.stderr
    );
    // The current settings are shown as `get` shows them: the API key redacted.
    let shown = ran.json();
    assert_eq!(shown["api_key"], "[REDACTED]");
    assert_eq!(shown["infra_bgp_as"], "65534");
    assert_eq!(shown["folder"], "Shared");
    assert!(!ran.stdout.contains(EGRESS_KEY));

    let store = fx.state.lock().unwrap();
    assert!(store.shared_infra_puts.is_empty());
    assert_eq!(store.shared_infra_requests, 1, "only the GET is sent");
}

// ---------------------------------------------------------------------------
// shared-infrastructure-settings backup / load (Forgejo #11)
// ---------------------------------------------------------------------------

#[test]
fn shared_infrastructure_settings_backup_then_load_dry_run_reports_no_drift() {
    let fx = DeploymentFx::start();
    let path = fx.sandbox.cwd().join("shared-infra.yaml");
    let path_text = path.to_str().unwrap();

    let backup = fx.run_write(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "backup",
        "--file",
        path_text,
    ]);
    backup.assert_success();
    assert!(backup.stdout.is_empty(), "{}", backup.stdout);
    assert!(
        backup
            .stderr
            .contains("Backed up shared-infrastructure-settings"),
        "{}",
        backup.stderr
    );
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains(EGRESS_KEY), "{text}");
    assert!(!text.contains("api_key"), "{text}");
    let saved: Value = serde_saphyr::from_str(&text).unwrap();
    let keys: BTreeSet<&str> = saved
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, BTreeSet::from(SHARED_INFRA_WRITABLE));
    assert_eq!(
        saved["egress_ip_notification_url"],
        "https://hooks.example.test/egress"
    );
    assert_eq!(
        saved["connector-connector-blocks"],
        json!(["10.200.0.0/24"])
    );

    // An existing file is refused without --force and kept as it was.
    let again = fx.run_write(&[
        "strata",
        "deployment",
        "shared-infra",
        "backup",
        "--file",
        path_text,
    ]);
    again.assert_code(1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    let forced = fx.run_write(&[
        "strata",
        "deployment",
        "shared-infra",
        "backup",
        "--file",
        path_text,
        "--force",
    ]);
    forced.assert_success();

    // JSON to stdout carries the same six fields and never the key.
    let to_stdout = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure",
        "backup",
        "--format",
        "json",
    ]);
    to_stdout.assert_success();
    assert_eq!(to_stdout.json(), saved);

    let dry = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "load",
        "--file",
        path_text,
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    let plan = dry.json();
    assert_eq!(plan["dryRun"], true);
    assert_eq!(plan["resource"], "shared-infrastructure-settings");
    assert_eq!(plan["changed"], json!([]));
    assert_eq!(plan["request"], saved);

    let via_scm = fx.run_scm(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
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
        "deployment",
        "shared-infra",
        "load",
        "--file",
        path_text,
        "--output",
        "json",
    ]);
    live.assert_success();
    let report = live.json();
    assert_eq!(report["dryRun"], false);
    assert_eq!(report["changed"], json!([]));
    assert_eq!(report["updated"], false);
    assert!(fx.state.lock().unwrap().shared_infra_puts.is_empty());
}

#[test]
fn shared_infrastructure_settings_load_applies_the_differing_fields_in_one_put() {
    let fx = DeploymentFx::start();
    let path = fx.sandbox.cwd().join("desired.json");
    std::fs::write(
        &path,
        serde_json::to_vec(&json!({
            "shared_infrastructure_settings": {
                "folder": "Shared",
                "api_key": "[REDACTED]",
                "loopback_ips": ["10.9.9.9"],
                "infra_bgp_as": "65000",
                "infrastructure_subnet": "172.16.0.0/23",
                "connector-application-blocks": ["10.1.0.0/24"]
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let dry = fx.run(&[
        "strata",
        "deployment",
        "shared-infra",
        "load",
        "--file",
        path.to_str().unwrap(),
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(
        dry.json()["changed"],
        json!(["connector-application-blocks", "infra_bgp_as"])
    );
    assert!(fx.state.lock().unwrap().shared_infra_puts.is_empty());

    let loaded = fx.run(&[
        "strata",
        "deployment",
        "shared-infrastructure-settings",
        "load",
        "--file",
        path.to_str().unwrap(),
        "--debug",
        "--output",
        "json",
    ]);
    loaded.assert_success();
    assert!(
        loaded.stderr.contains("api_key, folder, loopback_ips"),
        "{}",
        loaded.stderr
    );
    let report = loaded.json();
    assert_eq!(report["dryRun"], false);
    assert_eq!(report["updated"], true);
    assert_eq!(
        report["changed"],
        json!(["connector-application-blocks", "infra_bgp_as"])
    );
    assert_eq!(report["settings"]["api_key"], "[REDACTED]");
    assert_eq!(report["settings"]["infra_bgp_as"], "65000");
    let log = extract_debug_log(&loaded.stderr);
    assert!(log.contains("shared-infrastructure-settings"), "{log}");
    assert!(!log.contains(EGRESS_KEY));

    let store = fx.state.lock().unwrap();
    assert_eq!(store.shared_infra_puts.len(), 1);
    let body = store.shared_infra_puts[0].as_object().unwrap();
    let keys: BTreeSet<&str> = body.keys().map(String::as_str).collect();
    assert_eq!(keys, BTreeSet::from(SHARED_INFRA_WRITABLE));
    assert_eq!(body["infra_bgp_as"], "65000");
    assert_eq!(body["connector-application-blocks"], json!(["10.1.0.0/24"]));
    assert_eq!(body["connector-connector-blocks"], json!(["10.200.0.0/24"]));
    assert_eq!(
        body["egress_ip_notification_url"],
        "https://hooks.example.test/egress"
    );
    assert!(!store.shared_infra_puts[0].to_string().contains(EGRESS_KEY));
}

#[test]
fn shared_infrastructure_settings_load_put_is_sent_once_and_failure_exits_1() {
    let fx = DeploymentFx::start();
    fx.state.lock().unwrap().shared_infra_fail_put = true;
    let path = fx.sandbox.cwd().join("desired.yaml");
    std::fs::write(&path, "infra_bgp_as: \"65001\"\n").unwrap();

    let failed = fx.run(&[
        "strata",
        "deployment",
        "shared-infra",
        "load",
        "--file",
        path.to_str().unwrap(),
        "--output",
        "json",
    ]);
    failed.assert_code(1);
    assert!(failed.stdout.is_empty(), "{}", failed.stdout);
    assert_eq!(fx.state.lock().unwrap().shared_infra_puts.len(), 1);
}

#[test]
fn shared_infrastructure_settings_backup_and_load_usage_errors_exit_2_before_any_request() {
    let fx = DeploymentFx::start();
    let dir = fx.sandbox.cwd();
    let many: Vec<String> = (0..101).map(|i| format!("10.0.{i}.0/24")).collect();
    let files = [
        ("list.json", json!([{"infra_bgp_as": "65000"}]).to_string()),
        (
            "wrapped-list.json",
            json!({"shared_infrastructure_settings": [{"infra_bgp_as": "65000"}]}).to_string(),
        ),
        ("scalar.yaml", "just text\n".to_owned()),
        (
            "many.json",
            json!({"connector-connector-blocks": many}).to_string(),
        ),
        ("number.json", json!({"infra_bgp_as": 65000}).to_string()),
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
            path("number.json"),
            "--on-conflict".into(),
            "update".into(),
        ],
        vec![
            "load".into(),
            "--file".into(),
            path("number.json"),
            "--folder".into(),
            "Shared".into(),
        ],
    ];
    for (name, _) in &files {
        cases.push(vec!["load".into(), "--file".into(), path(name)]);
    }
    for case in cases {
        let mut args = vec!["strata", "deployment", "shared-infrastructure-settings"];
        args.extend(case.iter().map(String::as_str));
        let ran = fx.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {}", ran.stderr);
    }
    assert_eq!(fx.state.lock().unwrap().shared_infra_requests, 0);
}
