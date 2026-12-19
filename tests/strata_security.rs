//! Loopback end-to-end tests for `airs strata security` / `scm strata security`
//! covering all 12 Strata Cloud Manager Security services (4 ordered rulebases +
//! 8 security profiles, `docs/STRATA_CLI_DESIGN.md` §6).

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
const TOKEN: &str = "mock-strata-security-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Debug, Clone)]
struct RecordedMove {
    resource: String,
    id: String,
    body: Value,
}

#[derive(Default)]
struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    moves: Vec<RecordedMove>,
    positions_seen: Vec<(String, String, Option<String>)>,
    next_id: u32,
}

impl Store {
    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-9100-{:012}", self.next_id)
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
            if let Some(pos) = query.get("position")
                && let Some(item_pos) = item.get("_position").and_then(Value::as_str)
                && item_pos != pos.as_str()
            {
                return false;
            }
            true
        })
        .map(|item| {
            let mut clean = item.clone();
            clean.remove("_position");
            Value::Object(clean)
        })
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

async fn list_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.positions_seen.push((
        "GET".into(),
        resource.clone(),
        query.get("position").cloned(),
    ));
    let empty = Vec::new();
    let items = store.collections.get(&resource).unwrap_or(&empty);
    Ok(Json(filter_items(items, &query)))
}

async fn create_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    store.positions_seen.push((
        "POST".into(),
        resource.clone(),
        query.get("position").cloned(),
    ));
    let id = store.alloc_uuid();
    map.insert("id".into(), Value::String(id));
    if let Some(pos) = query.get("position") {
        map.insert("_position".into(), Value::String(pos.clone()));
    }
    store
        .collections
        .entry(resource)
        .or_default()
        .push(map.clone());
    map.remove("_position");
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn get_resource(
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
    let mut clean = found.clone();
    clean.remove("_position");
    Ok(Json(Value::Object(clean)))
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
    store.positions_seen.push((
        "PUT".into(),
        resource.clone(),
        query.get("position").cloned(),
    ));
    map.insert("id".into(), Value::String(id.clone()));
    if let Some(pos) = query.get("position") {
        map.insert("_position".into(), Value::String(pos.clone()));
    }
    let items = store
        .collections
        .get_mut(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    map.remove("_position");
    Ok(Json(Value::Object(map)))
}

async fn move_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id_action)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let id = id_action
        .strip_suffix(":move")
        .ok_or(StatusCode::NOT_FOUND)?
        .to_owned();
    let mut store = state.lock().unwrap();
    let exists = store.collections.get(&resource).is_some_and(|items| {
        items
            .iter()
            .any(|i| i.get("id").and_then(Value::as_str) == Some(&id))
    });
    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }
    store.moves.push(RecordedMove { resource, id, body });
    Ok(StatusCode::OK)
}

async fn delete_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    store.positions_seen.push((
        "DELETE".into(),
        resource.clone(),
        query.get("position").cloned(),
    ));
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

struct SecurityFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl SecurityFx {
    fn start(default_folder: Option<&str>) -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route(
                "/config/security/v1/{resource}",
                get(list_resource).post(create_resource),
            )
            .route(
                "/config/security/v1/{resource}/{id}",
                get(get_resource)
                    .put(update_resource)
                    .post(move_resource)
                    .delete(delete_resource),
            )
            .route(
                "/config/identity/v1/{resource}",
                get(list_resource).post(create_resource),
            )
            .route(
                "/config/identity/v1/{resource}/{id}",
                get(get_resource)
                    .put(update_resource)
                    .post(move_resource)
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

#[test]
fn security_rulebase_crud_move_positions_rmw_and_backup_load() {
    let fx = SecurityFx::start(None);

    // Local exit-2 validation before touching network.
    let bad_move = fx.run(&[
        "strata",
        "security",
        "rules",
        "move",
        "allow-web",
        "--folder",
        "Texas",
        "--destination",
        "before",
    ]);
    assert_eq!(bad_move.code, 2, "missing --destination-rule must exit 2");
    assert!(bad_move.stderr.contains("--destination-rule"));

    let bad_top = fx.run(&[
        "strata",
        "security",
        "rules",
        "move",
        "allow-web",
        "--folder",
        "Texas",
        "--destination",
        "top",
        "--destination-rule",
        "other",
    ]);
    assert_eq!(bad_top.code, 2, "top + destination-rule must exit 2");

    // 1. Create two pre-rules and one post-rule via `scm` alias.
    let c1 = fx.run_scm(&[
        "strata",
        "security",
        "rules",
        "create",
        "--folder",
        "Texas",
        "--name",
        "deny-all",
        "--from",
        "any",
        "--to",
        "any",
        "--source",
        "any",
        "--destination",
        "any",
        "--application",
        "any",
        "--service",
        "any",
        "--action",
        "deny",
        "--output",
        "json",
    ]);
    assert_eq!(c1.code, 0, "stderr: {}", c1.stderr);
    let deny_id = c1.json()["id"].as_str().unwrap().to_owned();

    let c2 = fx.run(&[
        "strata",
        "security",
        "rules",
        "create",
        "--folder",
        "Texas",
        "--position",
        "pre",
        "--name",
        "allow-https",
        "--from",
        "trust",
        "--to",
        "untrust",
        "--source",
        "10.0.0.0/8",
        "--destination",
        "any",
        "--application",
        "ssl,web-browsing",
        "--service",
        "application-default",
        "--action",
        "allow",
        "--profile-group",
        "best-practice",
        "--log-end",
        "true",
        "--tag",
        "prod",
        "--output",
        "json",
    ]);
    assert_eq!(c2.code, 0, "stderr: {}", c2.stderr);
    let allow_val = c2.json();
    let allow_id = allow_val["id"].as_str().unwrap().to_owned();
    assert_eq!(
        allow_val["profile_setting"]["group"],
        json!(["best-practice"])
    );

    let c_post = fx.run(&[
        "strata",
        "security",
        "rules",
        "create",
        "--folder",
        "Texas",
        "--position",
        "post",
        "--name",
        "post-fallback",
        "--action",
        "drop",
        "--output",
        "json",
    ]);
    assert_eq!(c_post.code, 0, "stderr: {}", c_post.stderr);

    // List post-rules only returns post-fallback.
    let list_post = fx.run(&[
        "strata",
        "security",
        "rules",
        "list",
        "--folder",
        "Texas",
        "--position",
        "post",
        "--output",
        "json",
    ]);
    assert_eq!(list_post.code, 0, "stderr: {}", list_post.stderr);
    assert_eq!(list_post.json().as_array().unwrap().len(), 1);
    assert_eq!(list_post.json()[0]["name"], "post-fallback");

    // Read-modify-write update on allow-https (add source, remove tag, add profile group).
    let upd = fx.run(&[
        "strata",
        "security",
        "rules",
        "update",
        "allow-https",
        "--folder",
        "Texas",
        "--add-source",
        "192.168.0.0/16",
        "--add-profile-group",
        "strict-dns",
        "--disabled",
        "false",
        "--output",
        "json",
    ]);
    assert_eq!(upd.code, 0, "stderr: {}", upd.stderr);
    let updated = upd.json();
    assert_eq!(updated["source"], json!(["10.0.0.0/8", "192.168.0.0/16"]));
    assert_eq!(
        updated["profile_setting"]["group"],
        json!(["best-practice", "strict-dns"])
    );

    // Move allow-https before deny-all by NAME — both names resolve to UUIDs!
    let mv = fx.run(&[
        "strata",
        "security",
        "rules",
        "move",
        "allow-https",
        "--folder",
        "Texas",
        "--position",
        "pre",
        "--destination",
        "before",
        "--destination-rule",
        "deny-all",
        "--output",
        "json",
    ]);
    assert_eq!(mv.code, 0, "stderr: {}", mv.stderr);
    let mv_json = mv.json();
    assert_eq!(mv_json["moved"], true);
    assert_eq!(mv_json["id"], allow_id);
    assert_eq!(mv_json["destination_rule"], deny_id);

    {
        let store = fx.state.lock().unwrap();
        assert_eq!(store.moves.len(), 1);
        assert_eq!(store.moves[0].resource, "security-rules");
        assert_eq!(store.moves[0].id, allow_id);
        assert_eq!(store.moves[0].body["destination"], "before");
        assert_eq!(store.moves[0].body["destination_rule"], deny_id);
        assert_eq!(store.moves[0].body["rulebase"], "pre");
    }

    // YAML backup & fail-closed load (--on-conflict error refuses, --on-conflict update succeeds).
    let backup_path = fx.sandbox.cwd().join("rules.yaml");
    let bak = fx.run_opts(
        &[
            "strata",
            "security",
            "rules",
            "backup",
            "--folder",
            "Texas",
            "--position",
            "pre",
            "--file",
            backup_path.to_str().unwrap(),
        ],
        &RunOptions::new().allow_writes_under("cwd"),
    );
    assert_eq!(bak.code, 0, "stderr: {}", bak.stderr);

    let fail_load = fx.run(&[
        "strata",
        "security",
        "rules",
        "load",
        "--folder",
        "Texas",
        "--position",
        "pre",
        "--file",
        backup_path.to_str().unwrap(),
    ]);
    assert_eq!(fail_load.code, 1, "default --on-conflict error must fail");
    assert!(fail_load.stderr.contains("already exists"));

    let dry_load = fx.run(&[
        "strata",
        "security",
        "rules",
        "load",
        "--folder",
        "Texas",
        "--position",
        "pre",
        "--file",
        backup_path.to_str().unwrap(),
        "--on-conflict",
        "update",
        "--dry-run",
        "--output",
        "json",
    ]);
    assert_eq!(dry_load.code, 0, "stderr: {}", dry_load.stderr);
    assert_eq!(dry_load.json()["dryRun"], true);
    assert_eq!(dry_load.json()["updated"], 2);

    // Delete post-fallback with --force.
    let del = fx.run(&[
        "strata",
        "security",
        "rules",
        "delete",
        "post-fallback",
        "--folder",
        "Texas",
        "--position",
        "post",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(del.code, 0, "stderr: {}", del.stderr);
    assert_eq!(del.json()["deleted"], true);
}

#[test]
fn decryption_app_override_and_auth_rulebases_end_to_end() {
    let fx = SecurityFx::start(Some("Texas"));

    // Decryption rule (ssl-forward-proxy + move top).
    let dr = fx.run(&[
        "strata",
        "security",
        "decryption-rules",
        "create",
        "--name",
        "decrypt-outbound",
        "--action",
        "decrypt",
        "--type",
        "ssl-forward-proxy",
        "--profile",
        "strict-tls",
        "--from",
        "trust",
        "--to",
        "untrust",
        "--output",
        "json",
    ]);
    assert_eq!(dr.code, 0, "stderr: {}", dr.stderr);
    assert_eq!(dr.json()["type"]["ssl_forward_proxy"], json!({}));

    let dr_mv = fx.run(&[
        "strata",
        "security",
        "decryption-rules",
        "move",
        "decrypt-outbound",
        "--destination",
        "top",
        "--output",
        "json",
    ]);
    assert_eq!(dr_mv.code, 0, "stderr: {}", dr_mv.stderr);

    // App-override rule.
    let ao = fx.run(&[
        "strata",
        "security",
        "app-override-rules",
        "create",
        "--name",
        "override-custom",
        "--application",
        "custom-app",
        "--port",
        "8443",
        "--protocol",
        "tcp",
        "--from",
        "trust",
        "--to",
        "dmz",
        "--output",
        "json",
    ]);
    assert_eq!(ao.code, 0, "stderr: {}", ao.stderr);
    assert_eq!(ao.json()["protocol"], "tcp");

    let ao_upd = fx.run(&[
        "strata",
        "security",
        "app-override-rules",
        "update",
        "override-custom",
        "--port",
        "9443",
        "--protocol",
        "udp",
        "--output",
        "json",
    ]);
    assert_eq!(ao_upd.code, 0, "stderr: {}", ao_upd.stderr);
    assert_eq!(ao_upd.json()["port"], "9443");
    assert_eq!(ao_upd.json()["protocol"], "udp");

    // Authentication rule (hits /config/identity/v1/authentication-rules).
    let ar = fx.run(&[
        "strata",
        "security",
        "auth-rules",
        "create",
        "--name",
        "require-mfa",
        "--authentication-enforcement",
        "default-web-form",
        "--timeout",
        "60",
        "--from",
        "trust",
        "--to",
        "untrust",
        "--log-authentication-timeout",
        "true",
        "--output",
        "json",
    ]);
    assert_eq!(ar.code, 0, "stderr: {}", ar.stderr);
    assert_eq!(ar.json()["timeout"], 60);

    let ar_mv = fx.run(&[
        "strata",
        "security",
        "auth-rules",
        "move",
        "require-mfa",
        "--destination",
        "bottom",
        "--output",
        "json",
    ]);
    assert_eq!(ar_mv.code, 0, "stderr: {}", ar_mv.stderr);
}

#[test]
fn all_eight_security_profiles_crud_end_to_end() {
    let fx = SecurityFx::start(Some("Texas"));

    // 1. anti-spyware
    let asw = fx.run(&[
        "strata",
        "security",
        "anti-spyware",
        "create",
        "--name",
        "strict-spyware",
        "--cloud-inline-analysis",
        "true",
        "--rule",
        r#"name=block-c2,category=command-and-control,severity=["critical","high"],action=reset-both,packet_capture=single-packet"#,
        "--output",
        "json",
    ]);
    assert_eq!(asw.code, 0, "stderr: {}", asw.stderr);
    assert_eq!(asw.json()["rules"][0]["action"]["reset_both"], json!({}));

    // 2. decryption-profiles
    let dp = fx.run(&[
        "strata",
        "security",
        "decryption-profiles",
        "create",
        "--name",
        "strict-tls",
        "--ssl-forward-proxy",
        "block_expired_certificate=true,block_untrusted_issuer=true",
        "--min-version",
        "tls1-2",
        "--max-version",
        "max",
        "--output",
        "json",
    ]);
    assert_eq!(dp.code, 0, "stderr: {}", dp.stderr);
    assert_eq!(dp.json()["ssl_protocol_settings"]["min_version"], "tls1-2");

    // 3. dns-security
    let dns = fx.run(&[
        "strata",
        "security",
        "dns-security",
        "create",
        "--name",
        "strict-dns",
        "--dns-security-category",
        "name=pan-dns-sec-malware,action=sinkhole,log_level=high",
        "--sinkhole-ipv4",
        "pan-sinkhole-default-ip",
        "--whitelist",
        "name=trusted.example.com,description=allow",
        "--output",
        "json",
    ]);
    assert_eq!(dns.code, 0, "stderr: {}", dns.stderr);
    assert_eq!(
        dns.json()["botnet_domains"]["sinkhole"]["ipv4_address"],
        "pan-sinkhole-default-ip"
    );

    // 4. file-blocking
    let fb = fx.run(&[
        "strata",
        "security",
        "file-blocking",
        "create",
        "--name",
        "block-pe",
        "--rule",
        r#"name=deny-exe,action=block,direction=both,application=["any"],file_type=["pe"]"#,
        "--output",
        "json",
    ]);
    assert_eq!(fb.code, 0, "stderr: {}", fb.stderr);
    assert_eq!(fb.json()["rules"][0]["action"], "block");

    // 5. url-access (with RMW update on block & continue)
    let ua = fx.run(&[
        "strata",
        "security",
        "url-access",
        "create",
        "--name",
        "corp-url",
        "--block",
        "malware,phishing",
        "--continue",
        "unknown",
        "--safe-search-enforcement",
        "true",
        "--output",
        "json",
    ]);
    assert_eq!(ua.code, 0, "stderr: {}", ua.stderr);
    assert_eq!(ua.json()["continue"], json!(["unknown"]));

    let ua_upd = fx.run(&[
        "strata",
        "security",
        "url-access",
        "update",
        "corp-url",
        "--add-block",
        "command-and-control",
        "--remove-block",
        "phishing",
        "--output",
        "json",
    ]);
    assert_eq!(ua_upd.code, 0, "stderr: {}", ua_upd.stderr);
    assert_eq!(
        ua_upd.json()["block"],
        json!(["malware", "command-and-control"])
    );

    // 6. url-categories (alias url-list normalized to "URL List")
    let uc = fx.run(&[
        "strata",
        "security",
        "url-categories",
        "create",
        "--name",
        "blocked-domains",
        "--type",
        "url-list",
        "--entry",
        "bad.example.com,phish.example.org",
        "--output",
        "json",
    ]);
    assert_eq!(uc.code, 0, "stderr: {}", uc.stderr);
    assert_eq!(uc.json()["type"], "URL List");
    assert_eq!(
        uc.json()["list"],
        json!(["bad.example.com", "phish.example.org"])
    );

    // 7. vulnerability-protection
    let vp = fx.run(&[
        "strata",
        "security",
        "vulnerability-protection",
        "create",
        "--name",
        "strict-vp",
        "--rule",
        r#"name=block-crit,host=any,severity=["critical","high"],category=any,action=reset-both"#,
        "--output",
        "json",
    ]);
    assert_eq!(vp.code, 0, "stderr: {}", vp.stderr);
    assert_eq!(vp.json()["rules"][0]["host"], "any");

    // 8. wildfire-antivirus
    let wf = fx.run(&[
        "strata",
        "security",
        "wildfire-antivirus",
        "create",
        "--name",
        "default-wf",
        "--packet-capture",
        "true",
        "--rule",
        r#"name=wf-all,direction=both,analysis=public-cloud,application=["any"],file_type=["any"]"#,
        "--output",
        "json",
    ]);
    assert_eq!(wf.code, 0, "stderr: {}", wf.stderr);
    assert_eq!(wf.json()["packet_capture"], true);

    // Delete one profile with --force.
    let del = fx.run(&[
        "strata",
        "security",
        "wildfire-antivirus",
        "delete",
        "default-wf",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(del.code, 0, "stderr: {}", del.stderr);
    assert_eq!(del.json()["deleted"], true);
}
