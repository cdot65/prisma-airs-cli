//! Loopback end-to-end tests for `airs strata network` / `scm strata network`
//! covering all 30 Strata Cloud Manager Network services, 4-mode secret handling
//! (IKE PSK, PPPoE password, BGP auth secret, OSPF password/MD5 key), `--debug`
//! redaction, QoS rule `move`, and NAT rulebase `--position` (`docs/STRATA_CLI_DESIGN.md` §6).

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
const TOKEN: &str = "mock-strata-network-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Debug, Clone)]
struct RecordedQosMove {
    id: String,
    body: Value,
}

#[derive(Default)]
struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    qos_moves: Vec<RecordedQosMove>,
    nat_delete_queries: Vec<HashMap<String, String>>,
    next_id: u32,
}

impl Store {
    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-9500-{:012}", self.next_id)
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

async fn list_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let empty = Vec::new();
    let items = store.collections.get(&resource).unwrap_or(&empty);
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
    Ok(Json(
        json!({"data": filtered, "limit": 200, "offset": 0, "total": total}),
    ))
}

async fn create_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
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

async fn get_network(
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

async fn update_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    map.insert("id".into(), Value::String(id.clone()));
    if let Some(pos) = query.get("position") {
        map.insert("_position".into(), Value::String(pos.clone()));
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
    map.remove("_position");
    Ok(Json(Value::Object(map)))
}

async fn delete_network(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    if resource == "nat-rules" {
        store.nat_delete_queries.push(query);
    }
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

async fn post_qos_move(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(tail): Path<String>,
    Json(body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let Some(id) = tail.strip_suffix(":move") else {
        return Err(StatusCode::NOT_FOUND);
    };
    state.lock().unwrap().qos_moves.push(RecordedQosMove {
        id: id.to_owned(),
        body,
    });
    Ok(StatusCode::OK)
}

struct NetworkFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl NetworkFx {
    fn start() -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route(
                "/config/network/v1/qos-policy-rules/{tail}",
                get(
                    |s: State<Shared>, h: HeaderMap, Path(id): Path<String>| async move {
                        get_network(s, h, Path(("qos-policy-rules".to_owned(), id))).await
                    },
                )
                .put(
                    |s: State<Shared>,
                     h: HeaderMap,
                     Path(id): Path<String>,
                     q: Query<HashMap<String, String>>,
                     b: Json<Value>| async move {
                        update_network(s, h, Path(("qos-policy-rules".to_owned(), id)), q, b).await
                    },
                )
                .delete(
                    |s: State<Shared>,
                     h: HeaderMap,
                     Path(id): Path<String>,
                     q: Query<HashMap<String, String>>| async move {
                        delete_network(s, h, Path(("qos-policy-rules".to_owned(), id)), q).await
                    },
                )
                .post(post_qos_move),
            )
            .route(
                "/config/network/v1/{resource}",
                get(list_network).post(create_network),
            )
            .route(
                "/config/network/v1/{resource}/{id}",
                get(get_network).put(update_network).delete(delete_network),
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
             strataDefaultFolder = \"Texas\"\n"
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
fn network_part1_all_eleven_services_psk_redaction_qos_move_and_nat_rulebase() {
    let fx = NetworkFx::start();

    // 1. ike-crypto-profiles
    let ike_cp = fx.run(&[
        "strata",
        "network",
        "ike-crypto-profiles",
        "create",
        "--name",
        "ike-strong",
        "--dh-group",
        "group14,group19",
        "--encryption",
        "aes-256-cbc",
        "--hash",
        "sha256",
        "--lifetime-hours",
        "8",
        "--output",
        "json",
    ]);
    assert_eq!(ike_cp.code, 0, "stderr: {}", ike_cp.stderr);
    let ike_cp_json: Value = serde_json::from_str(&ike_cp.stdout).unwrap();
    assert_eq!(ike_cp_json["lifetime"]["hours"], 8);

    // 2. ike-gateways with `--pre-shared-key-stdin` + `--debug` redaction check
    let psk = "FAKE-IKE-PSK-44129";
    let gw = fx.run_with_stdin(
        &[
            "strata",
            "network",
            "ike-gateways",
            "create",
            "--name",
            "gw-hq",
            "--peer-ip",
            "198.51.100.1",
            "--ike-version",
            "ikev2",
            "--ikev2-crypto-profile",
            "ike-strong",
            "--pre-shared-key-stdin",
            "--debug",
            "--output",
            "json",
        ],
        &format!("{psk}\n"),
    );
    assert_eq!(gw.code, 0, "stderr: {}", gw.stderr);
    let gw_json: Value = serde_json::from_str(&gw.stdout).unwrap();
    assert_eq!(gw_json["authentication"]["pre_shared_key"]["key"], psk);
    assert!(
        !extract_debug_log(&gw.stderr).contains(psk),
        "IKE PSK must never appear in --debug JSONL"
    );

    // 3. ipsec-crypto-profiles
    let ipsec_cp = fx.run(&[
        "strata",
        "network",
        "ipsec-crypto-profiles",
        "create",
        "--name",
        "ipsec-strong",
        "--esp-encryption",
        "aes-256-gcm",
        "--esp-authentication",
        "none",
        "--dh-group",
        "group14",
        "--lifetime-hours",
        "1",
        "--output",
        "json",
    ]);
    assert_eq!(ipsec_cp.code, 0, "stderr: {}", ipsec_cp.stderr);

    // 4. ipsec-tunnels + RMW proxy-id
    let tun = fx.run(&[
        "strata",
        "network",
        "ipsec-tunnels",
        "create",
        "--name",
        "tun-hq",
        "--ike-gateway",
        "gw-hq",
        "--ipsec-crypto-profile",
        "ipsec-strong",
        "--proxy-id",
        "name=p1,local=10.0.0.0/24,remote=192.168.0.0/24",
        "--output",
        "json",
    ]);
    assert_eq!(tun.code, 0, "stderr: {}", tun.stderr);
    let tun_upd = fx.run(&[
        "strata",
        "net",
        "ipsec-tunnel",
        "update",
        "tun-hq",
        "--add-proxy-id",
        "name=p2,local=10.1.0.0/24,remote=192.168.1.0/24",
        "--output",
        "json",
    ]);
    assert_eq!(tun_upd.code, 0, "stderr: {}", tun_upd.stderr);
    let tun_json: Value = serde_json::from_str(&tun_upd.stdout).unwrap();
    assert_eq!(
        tun_json["auto_key"]["proxy_id"].as_array().unwrap().len(),
        2
    );

    // 5. zones (`/config/network/v1/zones`)
    let zone = fx.run(&[
        "strata",
        "network",
        "zones",
        "create",
        "--name",
        "trust",
        "--layer3",
        "ethernet1/1",
        "--enable-user-identification",
        "true",
        "--output",
        "json",
    ]);
    assert_eq!(zone.code, 0, "stderr: {}", zone.stderr);
    let zone_upd = fx.run(&[
        "strata",
        "network",
        "security-zones",
        "update",
        "trust",
        "--add-layer3",
        "ethernet1/2",
        "--output",
        "json",
    ]);
    assert_eq!(zone_upd.code, 0, "stderr: {}", zone_upd.stderr);
    let zone_json: Value = serde_json::from_str(&zone_upd.stdout).unwrap();
    assert_eq!(
        zone_json["network"]["layer3"],
        json!(["ethernet1/1", "ethernet1/2"])
    );

    // 6. zone-protection-profiles
    let zpp = fx.run(&[
        "strata",
        "network",
        "zone-protection-profiles",
        "create",
        "--name",
        "strict-zpp",
        "--spoofed-ip-discard",
        "true",
        "--strict-ip-check",
        "true",
        "--scan",
        "name=8001,interval=2,threshold=100",
        "--output",
        "json",
    ]);
    assert_eq!(zpp.code, 0, "stderr: {}", zpp.stderr);
    let zpp_json: Value = serde_json::from_str(&zpp.stdout).unwrap();
    assert_eq!(zpp_json["spoofed_ip_discard"], true);

    // 7. qos-profiles
    let qos_p = fx.run(&[
        "strata",
        "network",
        "qos-profiles",
        "create",
        "--name",
        "wan-qos",
        "--aggregate-bandwidth",
        "egress_max=1000,egress_guaranteed=500",
        "--output",
        "json",
    ]);
    assert_eq!(qos_p.code, 0, "stderr: {}", qos_p.stderr);

    // 8. qos-rules + `move`
    let qr1 = fx.run(&[
        "strata",
        "network",
        "qos-rules",
        "create",
        "--name",
        "voice-high",
        "--action-class",
        "1",
        "--output",
        "json",
    ]);
    assert_eq!(qr1.code, 0, "stderr: {}", qr1.stderr);
    let qr1_id = serde_json::from_str::<Value>(&qr1.stdout).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let qr2 = fx.run(&[
        "strata",
        "network",
        "qos-rules",
        "create",
        "--name",
        "bulk-low",
        "--action-class",
        "8",
        "--output",
        "json",
    ]);
    assert_eq!(qr2.code, 0, "stderr: {}", qr2.stderr);
    let qr2_id = serde_json::from_str::<Value>(&qr2.stdout).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let qmove = fx.run(&[
        "strata",
        "network",
        "qos-rules",
        "move",
        "voice-high",
        "--position",
        "pre",
        "--destination",
        "before",
        "--destination-rule",
        "bulk-low",
        "--output",
        "json",
    ]);
    assert_eq!(qmove.code, 0, "stderr: {}", qmove.stderr);
    let moves = fx.state.lock().unwrap().qos_moves.clone();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].id, qr1_id);
    assert_eq!(moves[0].body["destination"], "before");
    assert_eq!(moves[0].body["destination_rule"], qr2_id);
    assert_eq!(moves[0].body["rulebase"], "pre");

    // 9. dns-proxies (verify kebab-case wire keys!)
    let dnsp = fx.run(&[
        "strata",
        "network",
        "dns-proxies",
        "create",
        "--name",
        "corp-dns-proxy",
        "--enabled",
        "true",
        "--interface",
        "ethernet1/1",
        "--default-primary",
        "8.8.8.8",
        "--cache-enabled",
        "true",
        "--cache-edns",
        "true",
        "--cache-max-ttl",
        "3600",
        "--tcp-queries-enabled",
        "true",
        "--tcp-max-pending-requests",
        "64",
        "--domain-server",
        r#"{"name":"corp","primary":"10.0.0.53","domain-name":["corp.local"]}"#,
        "--static-entry",
        r#"{"name":"app","domain":"app.local","address":["10.0.1.10"]}"#,
        "--output",
        "json",
    ]);
    assert_eq!(dnsp.code, 0, "stderr: {}", dnsp.stderr);
    let dnsp_json: Value = serde_json::from_str(&dnsp.stdout).unwrap();
    assert_eq!(dnsp_json["cache"]["cache-edns"], true);
    assert_eq!(dnsp_json["tcp-queries"]["max-pending-requests"], 64);
    assert_eq!(dnsp_json["domain-servers"][0]["name"], "corp");
    assert_eq!(dnsp_json["static-entries"][0]["name"], "app");

    // 10. nat-rules (position pre + delete without ?position= + backup/load)
    let nat = fx.run(&[
        "strata",
        "network",
        "nat-rules",
        "create",
        "--position",
        "pre",
        "--name",
        "snat-inet",
        "--nat-type",
        "ipv4",
        "--from",
        "trust",
        "--to",
        "untrust",
        "--source",
        "10.0.0.0/8",
        "--destination",
        "any",
        "--service",
        "any",
        "--source-translation-type",
        "dynamic-ip-and-port",
        "--source-interface",
        "ethernet1/1",
        "--output",
        "json",
    ]);
    assert_eq!(nat.code, 0, "stderr: {}", nat.stderr);
    let nat_backup_path = fx.sandbox.cwd().join("nat-rules.yaml");
    let nat_bkp = fx.run_write(&[
        "strata",
        "network",
        "nat-rules",
        "backup",
        "--position",
        "pre",
        "--file",
        nat_backup_path.to_str().unwrap(),
    ]);
    assert_eq!(nat_bkp.code, 0, "stderr: {}", nat_bkp.stderr);
    let nat_del = fx.run(&[
        "strata",
        "network",
        "nat-rules",
        "delete",
        "snat-inet",
        "--position",
        "pre",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(nat_del.code, 0, "stderr: {}", nat_del.stderr);
    assert!(
        fx.state.lock().unwrap().nat_delete_queries[0].is_empty(),
        "NAT delete must not send ?position="
    );
    let nat_load = fx.run(&[
        "strata",
        "network",
        "nat-rules",
        "load",
        "--position",
        "pre",
        "--file",
        nat_backup_path.to_str().unwrap(),
        "--output",
        "json",
    ]);
    assert_eq!(nat_load.code, 0, "stderr: {}", nat_load.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&nat_load.stdout).unwrap()["created"],
        1
    );

    // 11. pbf-rules
    let pbf = fx.run(&[
        "strata",
        "network",
        "pbf-rules",
        "create",
        "--name",
        "pbf-wan2",
        "--from-zone",
        "trust",
        "--source",
        "10.20.0.0/16",
        "--destination",
        "any",
        "--action",
        "forward",
        "--egress-interface",
        "ethernet1/2",
        "--nexthop-ip",
        "198.51.100.254",
        "--output",
        "json",
    ]);
    assert_eq!(pbf.code, 0, "stderr: {}", pbf.stderr);
    let pbf_json: Value = serde_json::from_str(&pbf.stdout).unwrap();
    assert_eq!(
        pbf_json["action"]["forward"]["egress_interface"],
        "ethernet1/2"
    );
}

#[test]
fn network_part2a_all_nine_interfaces_and_pppoe_secret_redaction() {
    let fx = NetworkFx::start();

    // 12. aggregate-interfaces
    let agg = fx.run(&[
        "strata",
        "network",
        "aggregate-interfaces",
        "create",
        "--name",
        "ae1",
        "--mode",
        "layer3",
        "--ip",
        "10.10.0.1/24",
        "--mtu",
        "1500",
        "--output",
        "json",
    ]);
    assert_eq!(agg.code, 0, "stderr: {}", agg.stderr);

    // 13. dhcp-interfaces
    let dhcp = fx.run(&[
        "strata",
        "network",
        "dhcp-interfaces",
        "create",
        "--name",
        "ethernet1/1",
        "--server-mode",
        "enabled",
        "--ip-pool",
        "10.1.1.100-10.1.1.200",
        "--reserved",
        "name=10.1.1.50,mac=00:11:22:33:44:55",
        "--output",
        "json",
    ]);
    assert_eq!(dhcp.code, 0, "stderr: {}", dhcp.stderr);

    // 14. ethernet-interfaces with PPPoE password from file + `--debug` redaction check
    let pppoe_pw = "FAKE-PPPOE-PW-71923";
    let pw_file = fx.sandbox.cwd().join("pppoe.secret");
    std::fs::write(&pw_file, format!("{pppoe_pw}\n")).unwrap();
    let eth = fx.run(&[
        "strata",
        "network",
        "ethernet-interfaces",
        "create",
        "--name",
        "ethernet1/1",
        "--mode",
        "layer3",
        "--ip",
        "10.1.1.1/24",
        "--pppoe",
        "username=isp-user,authentication=CHAP,enable=true",
        "--pppoe-password-file",
        pw_file.to_str().unwrap(),
        "--debug",
        "--output",
        "json",
    ]);
    assert_eq!(eth.code, 0, "stderr: {}", eth.stderr);
    let eth_json: Value = serde_json::from_str(&eth.stdout).unwrap();
    assert_eq!(eth_json["layer3"]["pppoe"]["password"], pppoe_pw);
    assert!(
        !extract_debug_log(&eth.stderr).contains(pppoe_pw),
        "PPPoE password must never appear in --debug JSONL"
    );

    // 15. interface-management-profiles (verify exact kebab-case wire keys!)
    let imp = fx.run(&[
        "strata",
        "network",
        "interface-management-profiles",
        "create",
        "--name",
        "mgmt-https",
        "--https",
        "true",
        "--ping",
        "true",
        "--http-ocsp",
        "true",
        "--response-pages",
        "true",
        "--permitted-ip",
        "10.0.0.0/8",
        "--output",
        "json",
    ]);
    assert_eq!(imp.code, 0, "stderr: {}", imp.stderr);
    let imp_upd = fx.run(&[
        "strata",
        "network",
        "interface-management-profiles",
        "update",
        "mgmt-https",
        "--add-permitted-ip",
        "192.168.0.0/16",
        "--output",
        "json",
    ]);
    assert_eq!(imp_upd.code, 0, "stderr: {}", imp_upd.stderr);
    let imp_json: Value = serde_json::from_str(&imp_upd.stdout).unwrap();
    assert_eq!(imp_json["http-ocsp"], true);
    assert_eq!(
        imp_json["permitted-ip"],
        json!(["10.0.0.0/8", "192.168.0.0/16"])
    );

    // 16. layer2-subinterfaces
    let l2 = fx.run(&[
        "strata",
        "network",
        "layer2-subinterfaces",
        "create",
        "--name",
        "ethernet1/2.100",
        "--parent-interface",
        "ethernet1/2",
        "--vlan-tag",
        "100",
        "--output",
        "json",
    ]);
    assert_eq!(l2.code, 0, "stderr: {}", l2.stderr);

    // 17. layer3-subinterfaces
    let l3 = fx.run(&[
        "strata",
        "network",
        "layer3-subinterfaces",
        "create",
        "--name",
        "ethernet1/3.200",
        "--parent-interface",
        "ethernet1/3",
        "--tag",
        "200",
        "--ip",
        "10.200.0.1/24",
        "--output",
        "json",
    ]);
    assert_eq!(l3.code, 0, "stderr: {}", l3.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&l3.stdout).unwrap()["tag"],
        200
    );

    // 18. loopback-interfaces
    let lo = fx.run(&[
        "strata",
        "network",
        "loopback-interfaces",
        "create",
        "--name",
        "loopback.1",
        "--ip",
        "10.255.0.1/32",
        "--ipv6-enabled",
        "true",
        "--ipv6-address",
        "name=2001:db8::1/128,enable_on_interface=true",
        "--output",
        "json",
    ]);
    assert_eq!(lo.code, 0, "stderr: {}", lo.stderr);

    // 19. tunnel-interfaces
    let ti = fx.run(&[
        "strata",
        "network",
        "tunnel-interfaces",
        "create",
        "--name",
        "tunnel.1",
        "--ip",
        "169.254.1.1/30",
        "--mtu",
        "1400",
        "--output",
        "json",
    ]);
    assert_eq!(ti.code, 0, "stderr: {}", ti.stderr);

    // 20. vlan-interfaces
    let vl = fx.run(&[
        "strata",
        "network",
        "vlan-interfaces",
        "create",
        "--name",
        "vlan.100",
        "--vlan-tag",
        "100",
        "--ip",
        "10.100.0.1/24",
        "--arp",
        "name=10.100.0.2,hw_address=aa:bb:cc:dd:ee:ff,interface=ethernet1/2",
        "--output",
        "json",
    ]);
    assert_eq!(vl.code, 0, "stderr: {}", vl.stderr);
}

#[test]
fn network_part2b_all_ten_routing_bgp_ospf_and_secret_redaction() {
    let fx = NetworkFx::start();

    // 21. logical-routers (with `scm` alias verification)
    let lr = fx.run(&[
        "strata",
        "network",
        "logical-routers",
        "create",
        "--name",
        "lr-main",
        "--routing-stack",
        "advanced",
        "--default-vrf-interface",
        "ethernet1/1,loopback.1",
        "--static-route",
        r#"{"name":"default-rt","destination":"0.0.0.0/0","interface":"ethernet1/1","nexthop":{"ip_address":"10.1.1.254"}}"#,
        "--bgp",
        "enable=true,router_id=10.255.0.1,local_as=65001",
        "--output",
        "json",
    ]);
    assert_eq!(lr.code, 0, "stderr: {}", lr.stderr);
    let lr_scm = fx.run_scm(&[
        "strata",
        "network",
        "logical-routers",
        "get",
        "lr-main",
        "--output",
        "json",
    ]);
    assert_eq!(lr_scm.code, 0, "stderr: {}", lr_scm.stderr);
    let lr_json: Value = serde_json::from_str(&lr_scm.stdout).unwrap();
    assert_eq!(lr_json["vrf"][0]["bgp"]["local_as"], "65001");

    // 22. bgp-address-family-profiles (exact uppercase `_AS` wire keys!)
    let af = fx.run(&[
        "strata",
        "network",
        "bgp-address-family-profiles",
        "create",
        "--name",
        "af-ipv4",
        "--enable",
        "true",
        "--next-hop",
        "self",
        "--remove-private-as",
        "replace-as",
        "--send-community",
        "both",
        "--maximum-prefix-num",
        "5000",
        "--output",
        "json",
    ]);
    assert_eq!(af.code, 0, "stderr: {}", af.stderr);
    let af_json: Value = serde_json::from_str(&af.stdout).unwrap();
    assert_eq!(af_json["ipv4"]["unicast"]["next_hop"], json!({"self": {}}));
    assert_eq!(
        af_json["ipv4"]["unicast"]["remove_private_AS"],
        json!({"replace_AS": {}})
    );

    // 23. bgp-auth-profiles (`--secret-stdin` + `--debug` redaction)
    let bgp_secret = "FAKE-BGP-MD5-66301";
    let bauth = fx.run_with_stdin(
        &[
            "strata",
            "network",
            "bgp-auth-profiles",
            "create",
            "--name",
            "bgp-md5",
            "--secret-stdin",
            "--debug",
            "--output",
            "json",
        ],
        &format!("{bgp_secret}\n"),
    );
    assert_eq!(bauth.code, 0, "stderr: {}", bauth.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&bauth.stdout).unwrap()["secret"],
        bgp_secret
    );
    assert!(
        !extract_debug_log(&bauth.stderr).contains(bgp_secret),
        "BGP auth secret must never appear in --debug JSONL"
    );

    // 24. bgp-filtering-profiles
    let bflt = fx.run(&[
        "strata",
        "network",
        "bgp-filtering-profiles",
        "create",
        "--name",
        "flt-edge",
        "--inbound-route-map",
        "rm-in",
        "--outbound-prefix-list",
        "pl-out",
        "--multicast-inherit",
        "true",
        "--output",
        "json",
    ]);
    assert_eq!(bflt.code, 0, "stderr: {}", bflt.stderr);

    // 25. bgp-redistribution-profiles (exact `"static"` wire key)
    let bred = fx.run(&[
        "strata",
        "network",
        "bgp-redistribution-profiles",
        "create",
        "--name",
        "redist-core",
        "--connected",
        "enable=true,metric=10",
        "--static-routes",
        "enable=true,metric=20",
        "--output",
        "json",
    ]);
    assert_eq!(bred.code, 0, "stderr: {}", bred.stderr);
    let bred_json: Value = serde_json::from_str(&bred.stdout).unwrap();
    assert_eq!(bred_json["ipv4"]["unicast"]["static"]["metric"], 20);

    // 26. bgp-route-maps (integer sequence `name: i64` + RMW add/remove)
    let brm = fx.run(&[
        "strata",
        "network",
        "bgp-route-maps",
        "create",
        "--name",
        "rm-in",
        "--entry",
        "name=10,action=permit,description=allow-corp",
        "--output",
        "json",
    ]);
    assert_eq!(brm.code, 0, "stderr: {}", brm.stderr);
    let brm_upd = fx.run(&[
        "strata",
        "network",
        "bgp-route-maps",
        "update",
        "rm-in",
        "--add-entry",
        "name=20,action=deny",
        "--remove-entry",
        "10",
        "--output",
        "json",
    ]);
    assert_eq!(brm_upd.code, 0, "stderr: {}", brm_upd.stderr);
    let brm_json: Value = serde_json::from_str(&brm_upd.stdout).unwrap();
    assert_eq!(brm_json["route_map"].as_array().unwrap().len(), 1);
    assert_eq!(brm_json["route_map"][0]["name"], 20);

    // 27. bgp-route-map-redistributions
    let brmr = fx.run(&[
        "strata",
        "network",
        "bgp-route-map-redistributions",
        "create",
        "--name",
        "rmr-static",
        "--connected-static-to-bgp",
        "name=10,action=permit",
        "--output",
        "json",
    ]);
    assert_eq!(brmr.code, 0, "stderr: {}", brmr.stderr);

    // 28. ospf-auth-profiles (both simple password via stdin AND MD5 key via file, `--debug` redaction!)
    let ospf_pw = "FAKE-OSPF-PW-55109";
    let opw = fx.run_with_stdin(
        &[
            "strata",
            "network",
            "ospf-auth-profiles",
            "create",
            "--name",
            "ospf-simple",
            "--password-stdin",
            "--debug",
            "--output",
            "json",
        ],
        &format!("{ospf_pw}\n"),
    );
    assert_eq!(opw.code, 0, "stderr: {}", opw.stderr);
    assert!(!extract_debug_log(&opw.stderr).contains(ospf_pw));

    let ospf_md5 = "FAKE-OSPF-MD5-88124";
    let md5_file = fx.sandbox.cwd().join("ospf-md5.secret");
    std::fs::write(&md5_file, format!("{ospf_md5}\n")).unwrap();
    let omd5 = fx.run(&[
        "strata",
        "network",
        "ospf-auth-profiles",
        "create",
        "--name",
        "ospf-md5",
        "--md5",
        "name=1,preferred=true",
        "--md5-key-file",
        md5_file.to_str().unwrap(),
        "--debug",
        "--output",
        "json",
    ]);
    assert_eq!(omd5.code, 0, "stderr: {}", omd5.stderr);
    let omd5_json: Value = serde_json::from_str(&omd5.stdout).unwrap();
    assert_eq!(omd5_json["md5"][0]["name"], 1);
    assert_eq!(omd5_json["md5"][0]["key"], ospf_md5);
    assert!(!extract_debug_log(&omd5.stderr).contains(ospf_md5));

    // 29. route-access-lists (`type.ipv4.ipv4_entry`)
    let racl = fx.run(&[
        "strata",
        "network",
        "route-access-lists",
        "create",
        "--name",
        "acl-10",
        "--entry",
        r#"{"name":10,"action":"permit","source_address":{"address":"10.0.0.0","wildcard":"0.255.255.255"}}"#,
        "--output",
        "json",
    ]);
    assert_eq!(racl.code, 0, "stderr: {}", racl.stderr);
    assert_eq!(
        serde_json::from_str::<Value>(&racl.stdout).unwrap()["type"]["ipv4"]["ipv4_entry"][0]["name"],
        10
    );

    // 30. route-prefix-lists (shorthand `network=...,ge=...,le=...`)
    let rpl = fx.run(&[
        "strata",
        "network",
        "route-prefix-lists",
        "create",
        "--name",
        "pl-out",
        "--entry",
        "name=10,action=permit,network=10.0.0.0/8,ge=16,le=24",
        "--output",
        "json",
    ]);
    assert_eq!(rpl.code, 0, "stderr: {}", rpl.stderr);
    let rpl_json: Value = serde_json::from_str(&rpl.stdout).unwrap();
    assert_eq!(
        rpl_json["ipv4"]["ipv4_entry"][0]["prefix"]["entry"]["greater_than_or_equal"],
        16
    );
    assert_eq!(
        rpl_json["ipv4"]["ipv4_entry"][0]["prefix"]["entry"]["less_than_or_equal"],
        24
    );
}

#[test]
fn network_local_usage_validation_exits_2() {
    let fx = NetworkFx::start();

    let bad_l2 = fx.run(&[
        "strata",
        "network",
        "layer2-subinterfaces",
        "create",
        "--name",
        "ethernet1/1.10",
    ]);
    assert_eq!(bad_l2.code, 2, "stderr: {}", bad_l2.stderr);

    let bad_ospf = fx.run(&[
        "strata",
        "network",
        "ospf-auth-profiles",
        "create",
        "--name",
        "both",
        "--password",
        "a",
        "--md5",
        "name=1",
    ]);
    assert_eq!(bad_ospf.code, 2, "stderr: {}", bad_ospf.stderr);

    let bad_qos_move = fx.run(&[
        "strata",
        "network",
        "qos-rules",
        "move",
        "voice-high",
        "--destination",
        "before",
    ]);
    assert_eq!(bad_qos_move.code, 2, "stderr: {}", bad_qos_move.stderr);
}
