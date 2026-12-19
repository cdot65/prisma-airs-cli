//! Loopback end-to-end tests for `airs strata objects` / `scm strata objects`
//! covering all 19 Strata Cloud Manager Objects services (`docs/STRATA_CLI_DESIGN.md` §6).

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
const TOKEN: &str = "mock-strata-objects-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    quarantined: Vec<Map<String, Value>>,
    hip_update_queries: Vec<HashMap<String, String>>,
    next_id: u32,
}

impl Store {
    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-9000-{:012}", self.next_id)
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
    let offset = query
        .get("offset")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let limit = query
        .get("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(200);
    let page: Vec<Value> = filtered.into_iter().skip(offset).take(limit).collect();
    json!({"data": page, "limit": limit, "offset": offset, "total": total})
}

async fn list_quarantined(
    State(state): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let out: Vec<Value> = store
        .quarantined
        .iter()
        .filter(|item| {
            if let Some(h) = query.get("host_id")
                && item.get("host_id").and_then(Value::as_str) != Some(h.as_str())
            {
                return false;
            }
            if let Some(s) = query.get("serial_number")
                && item.get("serial_number").and_then(Value::as_str) != Some(s.as_str())
            {
                return false;
            }
            true
        })
        .cloned()
        .map(Value::Object)
        .collect();
    Ok(Json(Value::Array(out)))
}

async fn create_quarantined(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    state.lock().unwrap().quarantined.push(map.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn delete_quarantined(
    State(state): State<Shared>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let host_id = query.get("host_id").ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    let before = store.quarantined.len();
    store
        .quarantined
        .retain(|item| item.get("host_id").and_then(Value::as_str) != Some(host_id.as_str()));
    if store.quarantined.len() == before {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

async fn list_resource(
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

async fn create_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    let id = store.alloc_uuid();
    map.insert("id".into(), Value::String(id));
    store
        .collections
        .entry(resource)
        .or_default()
        .push(map.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn get_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let found = store
        .collections
        .get(&resource)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        })
        .cloned()
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(Value::Object(found)))
}

async fn update_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    if resource == "hip-objects" {
        store.hip_update_queries.push(query.clone());
        for key in ["folder", "snippet", "device"] {
            if let Some(val) = query.get(key) {
                map.insert(key.into(), Value::String(val.clone()));
            }
        }
    }
    map.insert("id".into(), Value::String(id.clone()));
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

async fn delete_resource(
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

struct ObjectsFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl ObjectsFx {
    fn start(default_folder: Option<&str>) -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route(
                "/config/objects/v1/quarantined-devices",
                get(list_quarantined)
                    .post(create_quarantined)
                    .delete(delete_quarantined),
            )
            .route(
                "/config/objects/v1/{resource}",
                get(list_resource).post(create_resource),
            )
            .route(
                "/config/objects/v1/{resource}/{id}",
                get(get_resource)
                    .put(update_resource)
                    .delete(delete_resource),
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
        if let Some(folder) = default_folder {
            tenant.push_str(&format!("strataDefaultFolder = \"{folder}\"\n"));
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

    fn run_opts(&self, args: &[&str], opts: &RunOptions) -> Run {
        run(&airs(), &self.sandbox, args, opts)
    }

    fn run_scm(&self, args: &[&str]) -> Run {
        run(&scm_bin(), &self.sandbox, args, &RunOptions::new())
    }
}

fn ok_json(out: &Run) -> Value {
    assert_eq!(
        out.code, 0,
        "expected exit 0, got {}\nstdout:\n{}\nstderr:\n{}",
        out.code, out.stdout, out.stderr
    );
    serde_json::from_str(&out.stdout)
        .unwrap_or_else(|e| panic!("invalid JSON stdout: {e}\nstdout:\n{}", out.stdout))
}

#[test]
fn strata_objects_network_and_tagging_crud_rmw_and_bulk_yaml() {
    let fx = ObjectsFx::start(None);

    // 1. addresses: create, list via `scm` alias, get by name, update RMW, backup YAML, load
    let created = ok_json(&fx.run(&[
        "strata",
        "objects",
        "addresses",
        "create",
        "--folder",
        "Texas",
        "--name",
        "web-01",
        "--ip-netmask",
        "10.1.1.10/32",
        "--description",
        "Web server",
        "--tag",
        "prod,web",
        "--output",
        "json",
    ]));
    assert_eq!(created["ip_netmask"], "10.1.1.10/32");
    assert_eq!(created["tag"], json!(["prod", "web"]));
    let addr_id = created["id"].as_str().unwrap().to_owned();

    // Update RMW tags + switch to fqdn
    let updated = ok_json(&fx.run(&[
        "strata",
        "objects",
        "addresses",
        "update",
        "web-01",
        "--folder",
        "Texas",
        "--fqdn",
        "web01.example.com",
        "--add-tag",
        "edge",
        "--remove-tag",
        "web",
        "--clear-description",
        "--output",
        "json",
    ]));
    assert_eq!(updated["id"], addr_id);
    assert_eq!(updated["fqdn"], "web01.example.com");
    assert!(updated.get("ip_netmask").is_none());
    assert!(updated.get("description").is_none());
    assert_eq!(updated["tag"], json!(["prod", "edge"]));

    // Invoke via `scm` alias
    let listed = ok_json(&fx.run_scm(&[
        "strata",
        "objects",
        "addresses",
        "list",
        "--folder",
        "Texas",
        "--output",
        "json",
    ]));
    assert_eq!(listed.as_array().unwrap().len(), 1);

    // Backup YAML to file, verify fail-closed default load conflict, then load with --on-conflict skip --dry-run
    let backup_path = fx.sandbox.cwd().join("addresses.yaml");
    let backup_str = backup_path.to_string_lossy().into_owned();
    let b = fx.run_opts(
        &[
            "strata",
            "objects",
            "addresses",
            "backup",
            "--folder",
            "Texas",
            "--file",
            &backup_str,
        ],
        &RunOptions::new().allow_writes_under("cwd"),
    );
    assert_eq!(b.code, 0, "stderr: {}", b.stderr);
    let yaml_text = std::fs::read_to_string(&backup_path).unwrap();
    assert!(yaml_text.contains("addresses:"));
    assert!(yaml_text.contains("web-01"));

    let conflict = fx.run(&[
        "strata",
        "objects",
        "addresses",
        "load",
        "--folder",
        "Texas",
        "--file",
        &backup_str,
    ]);
    assert_eq!(conflict.code, 1, "expected fail-closed conflict error");
    assert!(conflict.stderr.contains("already exists"));

    let dry = ok_json(&fx.run(&[
        "strata",
        "objects",
        "addresses",
        "load",
        "--folder",
        "Texas",
        "--file",
        &backup_str,
        "--on-conflict",
        "skip",
        "--dry-run",
        "--output",
        "json",
    ]));
    assert_eq!(dry["items"][0]["action"], "would-skip");

    // 2. address-groups (static RMW)
    let ag = ok_json(&fx.run(&[
        "strata",
        "objects",
        "address-groups",
        "create",
        "--folder",
        "Texas",
        "--name",
        "web-tier",
        "--member",
        "web-01,web-02",
        "--output",
        "json",
    ]));
    assert_eq!(ag["static"], json!(["web-01", "web-02"]));
    let ag_upd = ok_json(&fx.run(&[
        "strata",
        "objects",
        "address-groups",
        "update",
        "web-tier",
        "--folder",
        "Texas",
        "--add-member",
        "web-03",
        "--remove-member",
        "web-02",
        "--output",
        "json",
    ]));
    assert_eq!(ag_upd["static"], json!(["web-01", "web-03"]));

    // 3. services (TCP with timeout override -> clear override)
    let svc = ok_json(&fx.run(&[
        "strata",
        "objects",
        "services",
        "create",
        "--folder",
        "Texas",
        "--name",
        "https-alt",
        "--protocol",
        "tcp",
        "--port",
        "8443",
        "--timeout",
        "3600",
        "--halfclose-timeout",
        "120",
        "--output",
        "json",
    ]));
    assert_eq!(svc["protocol"]["tcp"]["port"], "8443");
    assert_eq!(svc["protocol"]["tcp"]["override"]["timeout"], 3600);
    let svc_upd = ok_json(&fx.run(&[
        "strata",
        "objects",
        "services",
        "update",
        "https-alt",
        "--folder",
        "Texas",
        "--port",
        "9443",
        "--clear-override",
        "--output",
        "json",
    ]));
    assert_eq!(svc_upd["protocol"]["tcp"]["port"], "9443");
    assert!(svc_upd["protocol"]["tcp"].get("override").is_none());

    // 4. service-groups
    let sg = ok_json(&fx.run(&[
        "strata",
        "objects",
        "service-groups",
        "create",
        "--folder",
        "Texas",
        "--name",
        "web-svcs",
        "--member",
        "https-alt",
        "--output",
        "json",
    ]));
    assert_eq!(sg["members"], json!(["https-alt"]));

    // 5. regions (with geo_location)
    let reg = ok_json(&fx.run(&[
        "strata",
        "objects",
        "regions",
        "create",
        "--folder",
        "Texas",
        "--name",
        "austin-hq",
        "--address",
        "10.10.0.0/16",
        "--latitude",
        "30.2672",
        "--longitude",
        "-97.7431",
        "--output",
        "json",
    ]));
    assert_eq!(reg["geo_location"]["latitude"], 30.2672);

    // 6. tags
    let tag = ok_json(&fx.run(&[
        "strata",
        "objects",
        "tags",
        "create",
        "--folder",
        "Texas",
        "--name",
        "prod",
        "--color",
        "Red",
        "--comments",
        "Production workload",
        "--output",
        "json",
    ]));
    assert_eq!(tag["color"], "Red");

    // 7. schedules (recurring weekly)
    let sched = ok_json(&fx.run(&[
        "strata",
        "objects",
        "schedules",
        "create",
        "--folder",
        "Texas",
        "--name",
        "biz-hours",
        "--monday",
        "08:00-17:00",
        "--friday",
        "08:00-17:00",
        "--output",
        "json",
    ]));
    assert_eq!(
        sched["schedule_type"]["recurring"]["weekly"]["monday"],
        json!(["08:00-17:00"])
    );

    // Delete address by UUID with --force
    let del = ok_json(&fx.run(&[
        "strata",
        "objects",
        "addresses",
        "delete",
        &addr_id,
        "--force",
        "--output",
        "json",
    ]));
    assert_eq!(del["deleted"], true);
    assert_eq!(del["id"], addr_id);
}

#[test]
fn strata_objects_apps_dug_edl_and_scope_enforcement() {
    let fx = ObjectsFx::start(Some("Texas"));

    // FolderSnippet objects MUST reject --device locally with exit code 2!
    let bad_app = fx.run(&[
        "strata",
        "objects",
        "applications",
        "list",
        "--device",
        "fw-01",
    ]);
    assert_eq!(bad_app.code, 2, "stderr: {}", bad_app.stderr);

    let bad_filter = fx.run(&[
        "strata",
        "objects",
        "application-filters",
        "list",
        "--device",
        "fw-01",
    ]);
    assert_eq!(bad_filter.code, 2, "stderr: {}", bad_filter.stderr);

    // 8. applications (falls back to tenant strataDefaultFolder = "Texas")
    let app = ok_json(&fx.run(&[
        "strata",
        "objects",
        "applications",
        "create",
        "--name",
        "custom-grpc",
        "--category",
        "business-systems",
        "--subcategory",
        "database",
        "--technology",
        "client-server",
        "--risk",
        "2",
        "--port",
        "tcp/50051",
        "--transfers-files",
        "true",
        "--output",
        "json",
    ]));
    assert_eq!(app["folder"], "Texas");
    assert_eq!(app["risk"], 2);
    assert_eq!(app["transfers_files"], true);

    // 9. application-filters
    let af = ok_json(&fx.run(&[
        "strata",
        "objects",
        "application-filters",
        "create",
        "--snippet",
        "baseline",
        "--name",
        "high-risk-saas",
        "--category",
        "collaboration",
        "--risk",
        "4,5",
        "--is-saas",
        "true",
        "--output",
        "json",
    ]));
    assert_eq!(af["snippet"], "baseline");
    assert_eq!(af["risk"], json!([4, 5]));
    assert_eq!(af["is_saas"], true);

    // 10. application-groups
    let ag = ok_json(&fx.run(&[
        "strata",
        "objects",
        "application-groups",
        "create",
        "--name",
        "approved-apps",
        "--member",
        "custom-grpc,ssl",
        "--output",
        "json",
    ]));
    assert_eq!(ag["members"], json!(["custom-grpc", "ssl"]));

    // 11. dynamic-user-groups
    let dug = ok_json(&fx.run(&[
        "strata",
        "objects",
        "dynamic-user-groups",
        "create",
        "--name",
        "contractors",
        "--filter",
        "'contractor' and 'vpn'",
        "--output",
        "json",
    ]));
    assert_eq!(dug["filter"], "'contractor' and 'vpn'");

    // 12. external-dynamic-lists with secret password via --auth-password-stdin
    let edl = ok_json(&fx.run_opts(
        &[
            "strata",
            "objects",
            "edl",
            "create",
            "--name",
            "threat-ips",
            "--type",
            "ip",
            "--url",
            "https://feeds.example.com/ips.txt",
            "--recurring",
            "daily",
            "--at",
            "03",
            "--exception",
            "10.0.0.1",
            "--auth-username",
            "feed-reader",
            "--auth-password-stdin",
            "--output",
            "json",
        ],
        &RunOptions::new().stdin("super-secret-feed-pw\n"),
    ));
    assert_eq!(
        edl["type"]["ip"]["url"],
        "https://feeds.example.com/ips.txt"
    );
    assert_eq!(edl["type"]["ip"]["recurring"]["daily"]["at"], "03");
    assert_eq!(edl["type"]["ip"]["auth"]["username"], "feed-reader");
    assert_eq!(
        edl["type"]["ip"]["auth"]["password"],
        "super-secret-feed-pw"
    );

    // Plaintext --auth-password emits stderr warning
    let edl_upd = fx.run(&[
        "strata",
        "objects",
        "external-dynamic-lists",
        "update",
        "threat-ips",
        "--add-exception",
        "10.0.0.2",
        "--auth-password",
        "inline-secret-pw",
        "--output",
        "json",
    ]);
    let parsed = ok_json(&edl_upd);
    assert!(edl_upd.stderr.contains("exposes secrets in process lists"));
    assert_eq!(
        parsed["type"]["ip"]["exception_list"],
        json!(["10.0.0.1", "10.0.0.2"])
    );
}

#[test]
fn strata_objects_profiles_hip_autotag_and_quarantined_devices() {
    let fx = ObjectsFx::start(Some("Texas"));

    // 13. hip-objects (verifying query-param container extraction on PUT!)
    let hip = ok_json(&fx.run(&[
        "strata",
        "objects",
        "hip-objects",
        "create",
        "--name",
        "corp-managed",
        "--description",
        "Managed endpoint",
        "--host-info",
        r#"{"criteria":{"domain":{"contains":"corp.local"}}}"#,
        "--output",
        "json",
    ]));
    assert_eq!(hip["name"], "corp-managed");
    let hip_upd = ok_json(&fx.run(&[
        "strata",
        "objects",
        "hip-objects",
        "update",
        "corp-managed",
        "--description",
        "Updated HIP",
        "--output",
        "json",
    ]));
    assert_eq!(hip_upd["description"], "Updated HIP");
    {
        let store = fx.state.lock().unwrap();
        assert_eq!(store.hip_update_queries.len(), 1);
        assert_eq!(
            store.hip_update_queries[0]
                .get("folder")
                .map(String::as_str),
            Some("Texas")
        );
    }

    // 14. hip-profiles
    let hp = ok_json(&fx.run(&[
        "strata",
        "objects",
        "hip-profiles",
        "create",
        "--name",
        "compliant-devices",
        "--match",
        "\"corp-managed\"",
        "--output",
        "json",
    ]));
    assert_eq!(hp["match"], "\"corp-managed\"");

    // 15. http-profiles (server k=v + secret password from file + format-spec + RMW server)
    let pw_path = fx.sandbox.cwd().join("http-pw.txt");
    std::fs::write(&pw_path, "http-secret-pass\n").unwrap();
    let pw_str = pw_path.to_string_lossy().into_owned();
    let http = ok_json(&fx.run(&[
        "strata",
        "objects",
        "http-profiles",
        "create",
        "--name",
        "siem-webhook",
        "--server",
        "name=primary,address=10.1.5.10,protocol=HTTPS,port=443,http_method=POST,username=ingest",
        "--server-password-file",
        &pw_str,
        "--tag-registration",
        "true",
        "--format-spec",
        "log_type=traffic,name=t1,url_format=/api/logs",
        "--output",
        "json",
    ]));
    assert_eq!(http["server"][0]["name"], "primary");
    assert_eq!(http["server"][0]["password"], "http-secret-pass");
    assert_eq!(http["format"]["traffic"]["url_format"], "/api/logs");

    let http_upd = ok_json(&fx.run(&[
        "strata",
        "objects",
        "http-profiles",
        "update",
        "siem-webhook",
        "--add-server",
        "name=backup,address=10.1.5.11,protocol=HTTPS,port=443,http_method=POST",
        "--remove-server",
        "primary",
        "--output",
        "json",
    ]));
    assert_eq!(http_upd["server"].as_array().unwrap().len(), 1);
    assert_eq!(http_upd["server"][0]["name"], "backup");

    // 16. syslog-profiles (k=v server + format + escaping)
    let syslog = ok_json(&fx.run(&[
        "strata",
        "objects",
        "syslog-profiles",
        "create",
        "--name",
        "soc-syslog",
        "--server",
        "name=s1,server=10.1.5.20,transport=TCP,port=514,format=BSD,facility=LOG_USER",
        "--format-traffic",
        "$src,$dst",
        "--escape-character",
        "\\",
        "--escaped-characters",
        ",\"",
        "--output",
        "json",
    ]));
    assert_eq!(syslog["server"][0]["port"], 514);
    assert_eq!(syslog["format"]["traffic"], "$src,$dst");
    assert_eq!(syslog["format"]["escaping"]["escape_character"], "\\");

    // 17. log-forwarding-profiles
    let lfp = ok_json(&fx.run(&[
        "strata",
        "objects",
        "log-forwarding-profiles",
        "create",
        "--name",
        "default-lfp",
        "--enhanced-application-logging",
        "true",
        "--match-list",
        r#"name=m1,log_type=traffic,filter="All Logs",send_syslog=["soc-syslog"],send_to_panorama=true"#,
        "--output",
        "json",
    ]));
    assert_eq!(lfp["enhanced_application_logging"], true);
    assert_eq!(lfp["match_list"][0]["log_type"], "traffic");
    assert_eq!(lfp["match_list"][0]["send_syslog"], json!(["soc-syslog"]));

    // 18. auto-tag-actions (shorthand action expansion into type.tagging)
    let ata = ok_json(&fx.run(&[
        "strata",
        "objects",
        "auto-tag-actions",
        "create",
        "--name",
        "tag-compromised",
        "--log-type",
        "threat",
        "--filter",
        "(severity eq critical)",
        "--quarantine",
        "true",
        "--action",
        r#"name=a1,action=add-tag,target=source-address,tags=["compromised"],timeout=3600"#,
        "--output",
        "json",
    ]));
    assert_eq!(ata["actions"][0]["type"]["tagging"]["action"], "add-tag");
    assert_eq!(
        ata["actions"][0]["type"]["tagging"]["tags"],
        json!(["compromised"])
    );
    assert_eq!(ata["actions"][0]["type"]["tagging"]["timeout"], 3600);

    // 19. quarantined-devices (unscoped, query-addressed by host_id)
    let q_created = ok_json(&fx.run(&[
        "strata",
        "objects",
        "quarantined-devices",
        "create",
        "--host-id",
        "host-bad-01",
        "--serial-number",
        "001234567890",
        "--output",
        "json",
    ]));
    assert_eq!(q_created["host_id"], "host-bad-01");

    let q_list = ok_json(&fx.run(&[
        "strata",
        "objects",
        "quarantined-devices",
        "list",
        "--host-id",
        "host-bad-01",
        "--output",
        "json",
    ]));
    assert_eq!(q_list.as_array().unwrap().len(), 1);

    let q_del = ok_json(&fx.run(&[
        "strata",
        "objects",
        "quarantined-devices",
        "delete",
        "host-bad-01",
        "--force",
        "--output",
        "json",
    ]));
    assert_eq!(q_del["deleted"], true);
    assert_eq!(q_del["id"], "host-bad-01");
}
