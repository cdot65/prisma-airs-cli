//! Loopback end-to-end tests for `airs strata setup` / `scm strata setup`
//! (all 5 Setup services: `devices`, `folders`, `labels`, `snippets` incl. folder
//! `associate`/`disassociate`, and `variables`).

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct Store {
    devices: Vec<Map<String, Value>>,
    folders: Vec<Map<String, Value>>,
    labels: Vec<Map<String, Value>>,
    snippets: Vec<Map<String, Value>>,
    variables: Vec<Map<String, Value>>,
    next_id: u32,
}

impl Store {
    fn seeded() -> Self {
        let mut s = Self {
            next_id: 10,
            ..Default::default()
        };
        s.devices.push(obj(json!({
            "id": "001234567890123",
            "name": "fw-austin-01",
            "serialNumber": "001234567890123",
            "folder": "Texas",
            "model": "PA-440",
            "isConnected": true,
            "labels": ["branch"],
            "snippets": ["base-snip"],
            "description": "Initial device",
            "x_unknown_vendor_field": "preserve-me"
        })));
        s.folders.push(obj(json!({
            "id": "00000000-0000-4000-8000-000000000001",
            "name": "Texas",
            "parent": "All",
            "description": "Texas sites",
            "labels": ["us-south"],
            "snippets": ["base-snip"],
            "x_vendor_ext": 42
        })));
        s.labels.push(obj(json!({
            "id": "00000000-0000-4000-8000-000000000002",
            "name": "us-south",
            "description": "US South region"
        })));
        s.snippets.push(obj(json!({
            "id": "00000000-0000-4000-8000-000000000003",
            "name": "base-snip",
            "description": "Base baseline",
            "labels": ["us-south"]
        })));
        s.snippets.push(obj(json!({
            "id": "00000000-0000-4000-8000-000000000004",
            "name": "dns-snip",
            "description": "DNS standards"
        })));
        s.variables.push(obj(json!({
            "id": "00000000-0000-4000-8000-000000000005",
            "name": "$dns_primary",
            "type": "ip-netmask",
            "value": "10.1.0.53",
            "folder": "Texas",
            "description": "Primary DNS"
        })));
        s
    }

    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-8000-{:012}", self.next_id)
    }
}

fn obj(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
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

fn filter_list(items: &[Map<String, Value>], query: &HashMap<String, String>) -> Value {
    let filtered: Vec<Value> = items
        .iter()
        .filter(|item| {
            if let Some(folder) = query.get("folder")
                && item.get("folder").and_then(Value::as_str) != Some(folder.as_str())
            {
                return false;
            }
            if let Some(snippet) = query.get("snippet")
                && item.get("snippet").and_then(Value::as_str) != Some(snippet.as_str())
            {
                return false;
            }
            if let Some(device) = query.get("device")
                && item.get("device").and_then(Value::as_str) != Some(device.as_str())
            {
                return false;
            }
            if let Some(name) = query.get("name")
                && item.get("name").and_then(Value::as_str) != Some(name.as_str())
            {
                return false;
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

async fn list_collection(
    headers: HeaderMap,
    Path(kind): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let items = match kind.as_str() {
        "devices" => &store.devices,
        "folders" => &store.folders,
        "labels" => &store.labels,
        "snippets" => &store.snippets,
        "variables" => &store.variables,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    Ok(Json(filter_list(items, &query)))
}

async fn create_collection(
    headers: HeaderMap,
    Path(kind): Path<String>,
    State(state): State<Shared>,
    Json(mut body): Json<Map<String, Value>>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let id = store.alloc_uuid();
    body.insert("id".into(), Value::String(id));
    let target = match kind.as_str() {
        "folders" => &mut store.folders,
        "labels" => &mut store.labels,
        "snippets" => &mut store.snippets,
        "variables" => &mut store.variables,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    target.push(body.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(body))))
}

async fn get_item(
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let items = match kind.as_str() {
        "devices" => &store.devices,
        "folders" => &store.folders,
        "labels" => &store.labels,
        "snippets" => &store.snippets,
        "variables" => &store.variables,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    let found = items
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .cloned()
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(Value::Object(found)))
}

async fn update_item(
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    State(state): State<Shared>,
    Json(mut body): Json<Map<String, Value>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let items = match kind.as_str() {
        "devices" => &mut store.devices,
        "folders" => &mut store.folders,
        "labels" => &mut store.labels,
        "snippets" => &mut store.snippets,
        "variables" => &mut store.variables,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    let slot = items
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    body.insert("id".into(), Value::String(id));
    *slot = body.clone();
    Ok(Json(Value::Object(body)))
}

async fn delete_item(
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    State(state): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let items = match kind.as_str() {
        "folders" => &mut store.folders,
        "labels" => &mut store.labels,
        "snippets" => &mut store.snippets,
        "variables" => &mut store.variables,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    let before = items.len();
    items.retain(|item| item.get("id").and_then(Value::as_str) != Some(id.as_str()));
    if items.len() == before {
        Err(StatusCode::NOT_FOUND)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

struct SetupFx {
    base_url: String,
    sandbox: Sandbox,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl SetupFx {
    fn start(default_folder: Option<&str>) -> Self {
        let store = Arc::new(Mutex::new(Store::seeded()));
        let app = Router::new()
            .route("/oauth/token", post(token_handler))
            .route(
                "/config/setup/v1/{kind}",
                get(list_collection).post(create_collection),
            )
            .route(
                "/config/setup/v1/{kind}/{id}",
                get(get_item).put(update_item).delete(delete_item),
            )
            .with_state(store);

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

        let base_url = format!("http://{addr}");
        let sandbox = Sandbox::new();
        let mut toml = format!(
            "mgmtClientId = \"client-{TSG}\"\n\
             mgmtClientSecret = \"FAKE-SECRET-{TSG}\"\n\
             mgmtTsgId = \"{TSG}\"\n"
        );
        for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
            let url = match key {
                "strataEndpoint" => base_url.clone(),
                "strataTokenEndpoint" | "mgmtTokenEndpoint" => format!("{base_url}/oauth/token"),
                _ => format!("{base_url}/unused/{key}"),
            };
            toml.push_str(&format!("{key} = \"{url}\"\n"));
        }
        if let Some(folder) = default_folder {
            toml.push_str(&format!("strataDefaultFolder = \"{folder}\"\n"));
        }
        let index = airs_test_harness::store::index_toml(&[("prod", TSG)], Some("prod"));
        sandbox.write_store_raw(index.as_bytes(), 0o600);
        sandbox.write_tenant_file_raw("prod", toml.as_bytes(), 0o600);
        sandbox.add_secret("strata secret", &format!("FAKE-SECRET-{TSG}"));
        sandbox.add_secret("strata bearer", TOKEN);

        Self {
            base_url,
            sandbox,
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
        let opts = RunOptions::new().allow_writes_under("cwd");
        run(&airs(), &self.sandbox, args, &opts)
    }
}

#[test]
fn setup_devices_list_get_read_modify_write_update_and_backup() {
    let fx = SetupFx::start(None);
    let list = fx.run(&["strata", "setup", "devices", "list", "--output", "json"]);
    list.assert_success();
    assert_eq!(list.json()[0]["name"], "fw-austin-01");

    // `scm` alias behaves identically.
    let scm_list = fx.run_scm(&["strata", "setup", "device", "list", "--output", "json"]);
    scm_list.assert_success();
    assert_eq!(scm_list.stdout, list.stdout);

    // Read-modify-write update preserves untouched fields AND unknown extensions.
    let updated = fx.run(&[
        "strata",
        "setup",
        "devices",
        "update",
        "fw-austin-01",
        "--add-label",
        "tier1,prod",
        "--remove-label",
        "branch",
        "--add-snippet",
        "dns-snip",
        "--clear-description",
        "--output",
        "json",
    ]);
    updated.assert_success();
    let j = updated.json();
    assert_eq!(j["labels"], json!(["tier1", "prod"]));
    assert_eq!(j["snippets"], json!(["base-snip", "dns-snip"]));
    assert!(j.get("description").is_none());
    assert_eq!(j["model"], "PA-440");
    assert_eq!(j["x_unknown_vendor_field"], "preserve-me");

    let backup = fx.run(&["strata", "setup", "devices", "backup", "--format", "yaml"]);
    backup.assert_success();
    assert!(backup.stdout.contains("devices:"));
    assert!(backup.stdout.contains("fw-austin-01"));
    let _ = &fx.base_url;
}

#[test]
fn setup_folders_crud_snippet_association_and_yaml_load() {
    let fx = SetupFx::start(None);

    // Create folder via full ad-hoc CLI flags.
    let created = fx.run(&[
        "strata",
        "setup",
        "folders",
        "create",
        "--name",
        "Branch-West",
        "--parent",
        "All",
        "--description",
        "West Coast",
        "--label",
        "us-west,branch",
        "--snippet",
        "base-snip",
        "--output",
        "json",
    ]);
    created.assert_success();
    let created_json = created.json();
    assert_eq!(created_json["name"], "Branch-West");
    assert_eq!(created_json["parent"], "All");
    assert_eq!(created_json["labels"], json!(["us-west", "branch"]));

    // Associate & disassociate snippet via `strata setup snippets associate|disassociate`.
    let assoc = fx.run(&[
        "strata",
        "setup",
        "snippets",
        "associate",
        "dns-snip",
        "--folder",
        "Texas",
        "--output",
        "json",
    ]);
    assoc.assert_success();
    assert_eq!(assoc.json()["snippets"], json!(["base-snip", "dns-snip"]));
    assert_eq!(assoc.json()["x_vendor_ext"], 42);

    let disassoc = fx.run(&[
        "strata",
        "setup",
        "snippets",
        "disassociate",
        "base-snip",
        "--folder",
        "Texas",
        "--output",
        "json",
    ]);
    disassoc.assert_success();
    assert_eq!(disassoc.json()["snippets"], json!(["dns-snip"]));

    // Delete refuses without --force in non-interactive mode (exit 2).
    let refused = fx.run(&["strata", "setup", "folders", "delete", "Branch-West"]);
    refused.assert_code(2);

    // Delete succeeds with --force.
    let deleted = fx.run(&[
        "strata",
        "setup",
        "folders",
        "delete",
        "Branch-West",
        "--force",
        "--output",
        "json",
    ]);
    deleted.assert_success();
    assert_eq!(deleted.json()["deleted"], true);

    // Declarative YAML load: default --on-conflict error fails closed before creating anything.
    let yaml_path = fx.sandbox.cwd().join("folders.yaml");
    std::fs::write(
        &yaml_path,
        "folders:\n  - name: Texas\n    parent: All\n    description: Updated Texas\n  - name: Branch-East\n    parent: All\n    description: East Coast\n",
    )
    .unwrap();
    let conflict = fx.run(&[
        "strata",
        "setup",
        "folders",
        "load",
        "--file",
        "folders.yaml",
        "--output",
        "json",
    ]);
    conflict.assert_code(1);

    // Dry-run with --on-conflict update previews without mutating.
    let dry = fx.run(&[
        "strata",
        "setup",
        "folders",
        "load",
        "--file",
        "folders.yaml",
        "--on-conflict",
        "update",
        "--dry-run",
        "--output",
        "json",
    ]);
    dry.assert_success();
    assert_eq!(dry.json()["dryRun"], true);
    assert_eq!(dry.json()["created"], 1);
    assert_eq!(dry.json()["updated"], 1);

    // Real load with --on-conflict update creates Branch-East and updates Texas.
    let applied = fx.run(&[
        "strata",
        "setup",
        "folders",
        "load",
        "--file",
        "folders.yaml",
        "--on-conflict",
        "update",
        "--output",
        "json",
    ]);
    applied.assert_success();
    assert_eq!(applied.json()["created"], 1);
    assert_eq!(applied.json()["updated"], 1);

    // Backup to file works and refuses overwrite without --force.
    let backed = fx.run_writable(&[
        "strata",
        "setup",
        "folders",
        "backup",
        "--file",
        "out-folders.yaml",
    ]);
    backed.assert_success();
    assert!(fx.sandbox.cwd().join("out-folders.yaml").exists());
    let overwrite_refused = fx.run_writable(&[
        "strata",
        "setup",
        "folders",
        "backup",
        "--file",
        "out-folders.yaml",
    ]);
    overwrite_refused.assert_code(1);
}

#[test]
fn setup_labels_and_snippets_full_crud() {
    let fx = SetupFx::start(None);
    let label = fx.run(&[
        "strata",
        "setup",
        "labels",
        "create",
        "--name",
        "pci-scope",
        "--description",
        "PCI workloads",
        "--output",
        "json",
    ]);
    label.assert_success();
    assert_eq!(label.json()["name"], "pci-scope");

    let label_upd = fx.run(&[
        "strata",
        "setup",
        "labels",
        "update",
        "pci-scope",
        "--description",
        "PCI DSS v4",
        "--output",
        "json",
    ]);
    label_upd.assert_success();
    assert_eq!(label_upd.json()["description"], "PCI DSS v4");

    let label_del = fx.run(&[
        "strata",
        "setup",
        "labels",
        "delete",
        "pci-scope",
        "--force",
        "--output",
        "json",
    ]);
    label_del.assert_success();

    let snip = fx.run(&[
        "strata",
        "setup",
        "snippets",
        "create",
        "--name",
        "zero-trust",
        "--description",
        "Zero trust defaults",
        "--label",
        "us-south",
        "--enable-prefix",
        "true",
        "--output",
        "json",
    ]);
    snip.assert_success();
    assert_eq!(snip.json()["enable_prefix"], true);
}

#[test]
fn setup_variables_fail_closed_on_container_and_respect_default_folder() {
    // Without strataDefaultFolder, omitting container fails locally with exit 2.
    let fx = SetupFx::start(None);
    let missing = fx.run(&["strata", "setup", "variables", "list", "--output", "json"]);
    missing.assert_code(2);
    assert!(missing.stderr.contains("strataDefaultFolder"));

    // Multiple container flags fail locally with exit 2.
    let both = fx.run(&[
        "strata",
        "setup",
        "variables",
        "list",
        "--folder",
        "Texas",
        "--snippet",
        "base-snip",
    ]);
    both.assert_code(2);

    // Explicit --folder works for full CRUD.
    let created = fx.run(&[
        "strata",
        "setup",
        "variables",
        "create",
        "--folder",
        "Texas",
        "--name",
        "$dns_secondary",
        "--type",
        "ip-netmask",
        "--value",
        "10.1.0.54",
        "--description",
        "Secondary DNS",
        "--output",
        "json",
    ]);
    created.assert_success();
    assert_eq!(created.json()["name"], "$dns_secondary");
    assert_eq!(created.json()["folder"], "Texas");

    let updated = fx.run(&[
        "strata",
        "setup",
        "variables",
        "update",
        "$dns_secondary",
        "--folder",
        "Texas",
        "--value",
        "10.1.0.55",
        "--output",
        "json",
    ]);
    updated.assert_success();
    assert_eq!(updated.json()["value"], "10.1.0.55");

    // With strataDefaultFolder = "Texas", --folder can be omitted.
    let fx_default = SetupFx::start(Some("Texas"));
    let listed = fx_default.run(&["strata", "setup", "variables", "list", "--output", "json"]);
    listed.assert_success();
    assert_eq!(listed.json()[0]["name"], "$dns_primary");
}
