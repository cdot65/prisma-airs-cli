//! Loopback end-to-end integration tests for `scm-sdk 0.9.1` Wave B:
//! - `airs strata ztna` / `scm strata ztna` (all 8 subclients, 61 ops, `token_secret` and
//!   `token_active` redaction while preserving `token_state`, atomic bounded pcap and
//!   tech-support downloads)
//! - `airs strata adem` / `scm strata adem` (all 13 read-only telemetry endpoints,
//!   `Prisma-Tenant`, `Prisma-SubTenant`, and `Prisma-Client-RequestId` headers)
//! - Local exit-2 validation without reading any tenant.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const TSG: &str = "1880179153";
const TOKEN: &str = "mock-wave-b-token";
const TOKEN_SECRET: &str = "FAKE-ZTNA-TOKEN-SECRET-12345";
const TOKEN_ACTIVE: &str = "FAKE-ZTNA-TOKEN-ACTIVE-67890";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct StateData {
    hits: Vec<(String, String)>,
    last_adem_headers: HashMap<String, String>,
    last_adem_query: HashMap<String, String>,
    last_region_header: Option<String>,
}

type Shared = Arc<Mutex<StateData>>;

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

fn record(state: &Shared, method: &str, path: &str, headers: &HeaderMap) {
    let mut g = state.lock().unwrap();
    g.hits.push((method.to_owned(), path.to_owned()));
    g.last_region_header = headers
        .get("x-panw-region")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
}

async fn token_handler() -> Json<Value> {
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

async fn ztna_license(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "license", &headers);
    Ok(Json(
        json!({"license_name": "ZTNA Pro", "max_connectors": 50, "connectors": 4}),
    ))
}

async fn ztna_status(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "tenant:status", &headers);
    Ok(Json(json!({"status": "ok"})))
}

async fn ztna_onboard(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "tenant:start-onboarding", &headers);
    Ok(StatusCode::ACCEPTED)
}

async fn ztna_offboard(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "tenant:start-offboarding", &headers);
    Ok(Json(json!({"msg": "offboarding started"})))
}

async fn groups_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "connector-groups", &headers);
    Ok(Json(json!({
        "data": [{
            "oid": "grp-1",
            "name": "us-east-group",
            "description": "Primary group",
            "is_autoscale": true,
            "token_secret": TOKEN_SECRET,
            "token_active": TOKEN_ACTIVE,
            "flags": {"token_state": "active"}
        }],
        "total": 1
    })))
}

async fn groups_create(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "connector-groups", &headers);
    Ok(StatusCode::CREATED)
}

async fn groups_get(
    headers: HeaderMap,
    Path(oid): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "connector-groups/{oid}", &headers);
    Ok(Json(json!({
        "oid": oid,
        "name": "us-east-group",
        "description": "Primary group",
        "status": {"token_secret": TOKEN_SECRET, "token_active": TOKEN_ACTIVE}
    })))
}

async fn groups_update(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", "connector-groups/{oid}", &headers);
    Ok(StatusCode::OK)
}

async fn groups_delete(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "connector-groups/{oid}", &headers);
    Ok(StatusCode::ACCEPTED)
}

async fn generic_filters(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "filters", &headers);
    Ok(Json(json!([{"name": "us-east-group"}])))
}

async fn group_sub_connectors(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "group/connectors", &headers);
    Ok(Json(
        json!({"connectors": {"data": [{"oid": "conn-1", "token_secret": TOKEN_SECRET}]}}),
    ))
}

async fn group_sub_resource(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "group/sub", &headers);
    Ok(Json(json!({"data": []})))
}

async fn upgrade_get(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "scheduled-upgrade", &headers);
    Ok(Json(
        json!({"image_id": "img-2.0", "rolling_upgrade": true}),
    ))
}

async fn upgrade_write(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "WRITE", "scheduled-upgrade", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn upgrade_delete(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", "scheduled-upgrade", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn upgrade_status(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "scheduled-upgrade-status", &headers);
    Ok(Json(json!({"state": "upgrade_scheduled"})))
}

async fn connectors_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "connectors", &headers);
    Ok(Json(json!({
        "data": [{
            "oid": "conn-1",
            "name": "conn-east-1",
            "group": "grp-1",
            "token_secret": TOKEN_SECRET,
            "token_active": TOKEN_ACTIVE,
            "token_state": "active"
        }],
        "total": 1
    })))
}

async fn connectors_get(
    headers: HeaderMap,
    Path(oid): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "connectors/{oid}", &headers);
    Ok(Json(json!({
        "oid": oid,
        "name": "conn-east-1",
        "group": "grp-1",
        "description": "Primary connector",
        "token_secret": TOKEN_SECRET
    })))
}

async fn quiesce_get(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "quiesce", &headers);
    Ok(Json(json!({"mode": "ACTIVE"})))
}

async fn quiesce_set(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", "quiesce", &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn diag_list(headers: HeaderMap, State(s): State<Shared>) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "diag-list", &headers);
    Ok(Json(
        json!({"data": [{"id": "diag-1", "state": "complete", "filename": "cap.pcap", "filesize": 12}]}),
    ))
}

async fn pcap_create(
    headers: HeaderMap,
    State(s): State<Shared>,
    Json(_body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "pcaps", &headers);
    Ok(Json(json!({"id": "pcap-1", "status": "CDBG_OK"})))
}

async fn pcap_stop(headers: HeaderMap, State(s): State<Shared>) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "pcaps:stop", &headers);
    Ok(Json(json!({"id": "pcap-1", "status": "CDBG_OK"})))
}

async fn pcap_download(headers: HeaderMap, State(s): State<Shared>) -> Result<Bytes, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "pcaps:download", &headers);
    Ok(Bytes::from_static(b"PCAP-RAW-BYTES-0123"))
}

async fn tech_empty(headers: HeaderMap, State(s): State<Shared>) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", "tech-support", &headers);
    Ok(StatusCode::ACCEPTED)
}

async fn tech_download(headers: HeaderMap, State(s): State<Shared>) -> Result<Bytes, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "tech-support:download", &headers);
    Ok(Bytes::from_static(b"TGZ-TECH-SUPPORT-99"))
}

async fn images_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "connector-images", &headers);
    Ok(Json(json!(["img-2.0", "img-2.1"])))
}

async fn apps_list(headers: HeaderMap, State(s): State<Shared>) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications", &headers);
    Ok(Json(
        json!({"data": [{"oid": "app-1", "name": "intranet", "group": "grp-1", "app_enabled": true}]}),
    ))
}

async fn apps_get(
    headers: HeaderMap,
    Path(oid): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "applications/{oid}", &headers);
    Ok(Json(
        json!({"oid": oid, "name": "intranet", "group": "grp-1", "spec": [{"fqdn": "int.local"}]}),
    ))
}

async fn subnets_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "subnets", &headers);
    Ok(Json(
        json!({"data": [{"oid": "sub-1", "name": "corp-net", "group": "grp-1", "ip_subnets": ["10.0.0.0/24"]}]}),
    ))
}

async fn subnets_get(
    headers: HeaderMap,
    Path(oid): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "subnets/{oid}", &headers);
    Ok(Json(
        json!({"oid": oid, "name": "corp-net", "group": "grp-1", "ip_subnets": ["10.0.0.0/24"]}),
    ))
}

async fn wildcards_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "wildcards", &headers);
    Ok(Json(
        json!({"data": [{"id": "wc-1", "name": "corp-wc", "group": "grp-1", "fqdn": "*.corp.local"}]}),
    ))
}

async fn wildcards_get(
    headers: HeaderMap,
    Path(oid): Path<String>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "wildcards/{oid}", &headers);
    Ok(Json(
        json!({"id": oid, "name": "corp-wc", "group": "grp-1", "fqdn": "*.corp.local"}),
    ))
}

async fn discovered_list(
    headers: HeaderMap,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", "discovered-applications", &headers);
    Ok(Json(
        json!({"data": [{"name": "jira.internal", "count": 12, "tenant_id": TSG}]}),
    ))
}

async fn adem_handler(
    headers: HeaderMap,
    Path(rest): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut g = s.lock().unwrap();
    g.hits.push(("GET".into(), format!("adem/{rest}")));
    g.last_adem_headers = headers
        .iter()
        .filter_map(|(k, v)| Some((k.as_str().to_owned(), v.to_str().ok()?.to_owned())))
        .collect();
    g.last_adem_query = query;
    Ok(Json(json!({"endpoint": rest, "score": 92, "status": "ok"})))
}

struct WaveBFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl WaveBFx {
    fn start() -> Self {
        let state = Arc::new(Mutex::new(StateData::default()));
        let app = Router::new()
            .route("/oauth/token", post(token_handler))
            // ZTNA Tenant
            .route("/sse/connector/v2.0/api/license", get(ztna_license))
            .route("/sse/connector/v2.0/api/tenant:status", get(ztna_status))
            .route(
                "/sse/connector/v2.0/api/tenant:start-onboarding",
                post(ztna_onboard),
            )
            .route(
                "/sse/connector/v2.0/api/tenant:start-offboarding",
                post(ztna_offboard),
            )
            // Connector Groups
            .route(
                "/sse/connector/v2.0/api/connector-groups",
                get(groups_list).post(groups_create),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/filters",
                get(generic_filters),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/{oid}",
                get(groups_get).put(groups_update).delete(groups_delete),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/{oid}/connectors",
                get(group_sub_connectors),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/{oid}/applications",
                get(group_sub_resource),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/{oid}/subnets",
                get(group_sub_resource),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/{oid}/wildcards",
                get(group_sub_resource),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/{oid}/scheduled-upgrade",
                get(upgrade_get)
                    .post(upgrade_write)
                    .put(upgrade_write)
                    .delete(upgrade_delete),
            )
            .route(
                "/sse/connector/v2.0/api/connector-groups/{oid}/scheduled-upgrade-status",
                get(upgrade_status),
            )
            // Connectors
            .route(
                "/sse/connector/v2.0/api/connectors",
                get(connectors_list).post(groups_create),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/filters",
                get(generic_filters),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}",
                get(connectors_get).put(groups_update).delete(groups_delete),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}/quiesce",
                get(quiesce_get).put(quiesce_set),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}/scheduled-upgrade",
                get(upgrade_get)
                    .post(upgrade_write)
                    .put(upgrade_write)
                    .delete(upgrade_delete),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}/scheduled-upgrade-status",
                get(upgrade_status),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}/pcaps",
                get(diag_list).post(pcap_create),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}/pcaps/{id_action}",
                get(pcap_download).post(pcap_stop),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}/tech-support-files",
                get(diag_list).post(tech_empty),
            )
            .route(
                "/sse/connector/v2.0/api/connectors/{oid}/tech-support-files/{id_action}",
                get(tech_download).post(tech_empty),
            )
            // Images, Apps, Subnets, Wildcards, Discovered
            .route("/sse/connector/v2.0/api/connector-images", get(images_list))
            .route(
                "/sse/connector/v2.0/api/applications",
                get(apps_list).post(groups_create),
            )
            .route(
                "/sse/connector/v2.0/api/applications/filters",
                get(generic_filters),
            )
            .route(
                "/sse/connector/v2.0/api/applications/{oid}",
                get(apps_get).put(groups_update).delete(groups_delete),
            )
            .route(
                "/sse/connector/v2.0/api/subnets",
                get(subnets_list).post(groups_create),
            )
            .route(
                "/sse/connector/v2.0/api/subnets/filters",
                get(generic_filters),
            )
            .route(
                "/sse/connector/v2.0/api/subnets/{oid}",
                get(subnets_get).put(groups_update).delete(groups_delete),
            )
            .route(
                "/sse/connector/v2.0/api/wildcards",
                get(wildcards_list).post(groups_create),
            )
            .route(
                "/sse/connector/v2.0/api/wildcards/filters",
                get(generic_filters),
            )
            .route(
                "/sse/connector/v2.0/api/wildcards/{oid}",
                get(wildcards_get).put(groups_update).delete(groups_delete),
            )
            .route(
                "/sse/connector/v2.0/api/discovered-applications",
                get(discovered_list),
            )
            .route(
                "/sse/connector/v2.0/api/discovered-applications/filters",
                get(generic_filters),
            )
            // ADEM Telemetry v2 (all 13 routes)
            .route("/adem/telemetry/v2/{*rest}", get(adem_handler))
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
             mgmtClientSecret = \"FAKE-WAVE-B-SECRET\"\n\
             mgmtTsgId = \"{TSG}\"\n"
        );
        for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
            let url = match key {
                "strataEndpoint" => base.clone(),
                "strataTokenEndpoint" | "mgmtTokenEndpoint" => format!("{base}/oauth/token"),
                _ => format!("{base}/unused/{key}"),
            };
            toml.push_str(&format!("{key} = \"{url}\"\n"));
        }
        let index = airs_test_harness::store::index_toml(&[("prod", TSG)], Some("prod"));
        sandbox.write_store_raw(index.as_bytes(), 0o600);
        sandbox.write_tenant_file_raw("prod", toml.as_bytes(), 0o600);
        sandbox.add_secret("wave-b secret", "FAKE-WAVE-B-SECRET");
        sandbox.add_secret("wave-b token", TOKEN);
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
        let opts = RunOptions::new().allow_writes_under("cwd");
        run(&airs(), &self.sandbox, args, &opts)
    }

    fn cwd(&self) -> std::path::PathBuf {
        self.sandbox.root().join("cwd")
    }
}

#[test]
fn ztna_end_to_end_secret_redaction_and_diagnostic_downloads() {
    let fx = WaveBFx::start();

    // 1. Tenant operations + --region override
    let lic = fx.run_scm(&[
        "strata", "ztna", "--region", "europe", "tenant", "license", "--output", "json",
    ]);
    assert_eq!(lic.code, 0, "stderr: {}", lic.stderr);
    assert_eq!(
        fx.state.lock().unwrap().last_region_header.as_deref(),
        Some("europe")
    );
    assert_eq!(
        fx.run(&["strata", "ztna", "tenant", "status", "--output", "json"])
            .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "tenant",
            "start-onboarding",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "tenant",
            "start-offboarding",
            "--force",
            "--output",
            "json"
        ])
        .code,
        0
    );

    // 2. Connector groups: token_secret & token_active REDACTED, token_state PRESERVED
    let grps = fx.run(&[
        "strata",
        "ztna",
        "connector-groups",
        "list",
        "--output",
        "json",
    ]);
    assert_eq!(grps.code, 0, "stderr: {}", grps.stderr);
    assert!(!grps.stdout.contains(TOKEN_SECRET), "token_secret leaked!");
    assert!(!grps.stdout.contains(TOKEN_ACTIVE), "token_active leaked!");
    let gj: Value = serde_json::from_str(&grps.stdout).unwrap();
    assert_eq!(gj[0]["token_secret"], "[REDACTED]");
    assert_eq!(gj[0]["token_active"], "[REDACTED]");
    assert_eq!(gj[0]["flags"]["token_state"], "active");

    let gget = fx.run(&[
        "strata",
        "ztna",
        "connector-groups",
        "get",
        "grp-1",
        "--output",
        "json",
    ]);
    assert_eq!(gget.code, 0, "stderr: {}", gget.stderr);
    assert!(!gget.stdout.contains(TOKEN_SECRET));
    assert!(!gget.stdout.contains(TOKEN_ACTIVE));

    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "create",
            "--name",
            "g2",
            "--autoscale",
            "true",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "update",
            "grp-1",
            "--description",
            "upd",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "filters",
            "--field",
            "name",
            "--output",
            "json"
        ])
        .code,
        0
    );
    let gconns = fx.run(&[
        "strata",
        "ztna",
        "connector-groups",
        "connectors",
        "grp-1",
        "--output",
        "json",
    ]);
    assert_eq!(gconns.code, 0, "stderr: {}", gconns.stderr);
    assert!(!gconns.stdout.contains(TOKEN_SECRET));
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "applications",
            "grp-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "subnets",
            "grp-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "wildcards",
            "grp-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "create",
            "grp-1",
            "--image-id",
            "img-2.0",
            "--rolling-upgrade",
            "true",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "get",
            "grp-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "update",
            "grp-1",
            "--image-id",
            "img-2.1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "status",
            "grp-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "delete",
            "grp-1",
            "--force",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-groups",
            "delete",
            "grp-1",
            "--force",
            "--output",
            "json"
        ])
        .code,
        0
    );

    // 3. Connectors + quiesce + upgrades + pcaps & tech-support atomic downloads
    let conns = fx.run(&["strata", "ztna", "connectors", "list", "--output", "json"]);
    assert_eq!(conns.code, 0, "stderr: {}", conns.stderr);
    assert!(!conns.stdout.contains(TOKEN_SECRET));
    assert!(!conns.stdout.contains(TOKEN_ACTIVE));
    let cj: Value = serde_json::from_str(&conns.stdout).unwrap();
    assert_eq!(cj[0]["token_state"], "active");

    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "create",
            "--name",
            "c2",
            "--group",
            "grp-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "update",
            "conn-1",
            "--description",
            "u",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "filters",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "quiesce",
            "get",
            "conn-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "quiesce",
            "set",
            "conn-1",
            "--mode",
            "QUIESCE",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "create",
            "conn-1",
            "--image-id",
            "img-2.0",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "get",
            "conn-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "update",
            "conn-1",
            "--image-id",
            "img-2.1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "status",
            "conn-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "delete",
            "conn-1",
            "--force",
            "--output",
            "json"
        ])
        .code,
        0
    );

    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "pcaps",
            "list",
            "conn-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "pcaps",
            "create",
            "conn-1",
            "--interface",
            "internal",
            "--port",
            "443",
            "--protocol",
            "TCP",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "pcaps",
            "stop",
            "conn-1",
            "pcap-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    let dl_pcap = fx.run_writable(&[
        "strata",
        "ztna",
        "connectors",
        "pcaps",
        "download",
        "conn-1",
        "pcap-1",
        "--output-file",
        "cap.pcap",
        "--output",
        "json",
    ]);
    assert_eq!(dl_pcap.code, 0, "stderr: {}", dl_pcap.stderr);
    assert_eq!(
        std::fs::read(fx.cwd().join("cap.pcap")).unwrap(),
        b"PCAP-RAW-BYTES-0123"
    );

    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "tech-support",
            "list",
            "conn-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "tech-support",
            "create",
            "conn-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "tech-support",
            "stop",
            "conn-1",
            "ts-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    let dl_ts = fx.run_writable(&[
        "strata",
        "ztna",
        "connectors",
        "tech-support",
        "download",
        "conn-1",
        "ts-1",
        "--output-file",
        "tech.tgz",
        "--output",
        "json",
    ]);
    assert_eq!(dl_ts.code, 0, "stderr: {}", dl_ts.stderr);
    assert_eq!(
        std::fs::read(fx.cwd().join("tech.tgz")).unwrap(),
        b"TGZ-TECH-SUPPORT-99"
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connectors",
            "delete",
            "conn-1",
            "--force",
            "--output",
            "json"
        ])
        .code,
        0
    );

    // 4. Images, Applications, Subnets, Wildcards, Discovered Applications
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "connector-images",
            "list",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&["strata", "ztna", "applications", "list", "--output", "json"])
            .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "applications",
            "get",
            "app-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "applications",
            "create",
            "--name",
            "app-2",
            "--group",
            "grp-1",
            "--fqdn",
            "app2.local",
            "--tcp-port",
            "443",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "applications",
            "update",
            "app-1",
            "--app-enabled",
            "false",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "applications",
            "filters",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "applications",
            "delete",
            "app-1",
            "--force",
            "--output",
            "json"
        ])
        .code,
        0
    );

    assert_eq!(
        fx.run(&["strata", "ztna", "subnets", "list", "--output", "json"])
            .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata", "ztna", "subnets", "get", "sub-1", "--output", "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "subnets",
            "create",
            "--name",
            "sub-2",
            "--group",
            "grp-1",
            "--ip-subnet",
            "10.1.0.0/16",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "subnets",
            "update",
            "sub-1",
            "--description",
            "upd",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&["strata", "ztna", "subnets", "filters", "--output", "json"])
            .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata", "ztna", "subnets", "delete", "sub-1", "--force", "--output", "json"
        ])
        .code,
        0
    );

    assert_eq!(
        fx.run(&["strata", "ztna", "wildcards", "list", "--output", "json"])
            .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "wildcards",
            "get",
            "wc-1",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "wildcards",
            "create",
            "--name",
            "wc-2",
            "--group",
            "grp-1",
            "--fqdn",
            "*.dev.local",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "wildcards",
            "update",
            "wc-1",
            "--enable-policy",
            "true",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&["strata", "ztna", "wildcards", "filters", "--output", "json"])
            .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "wildcards",
            "delete",
            "wc-1",
            "--force",
            "--output",
            "json"
        ])
        .code,
        0
    );

    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "discovered-applications",
            "list",
            "--output",
            "json"
        ])
        .code,
        0
    );
    assert_eq!(
        fx.run(&[
            "strata",
            "ztna",
            "discovered-applications",
            "filters",
            "--output",
            "json"
        ])
        .code,
        0
    );
}

#[test]
fn adem_all_13_endpoints_and_headers() {
    let fx = WaveBFx::start();
    let endpoints = [
        ("agent-properties", "agent/properties"),
        ("agent-metric", "measure/agent/metric"),
        ("agent-score", "measure/agent/score"),
        ("application-metric", "measure/application/metric"),
        ("application-score", "measure/application/score"),
        ("internet-metric", "measure/internet/metric"),
        ("nav-traffic", "measure/nav/traffic"),
        ("route-hops", "measure/route/hops"),
        ("rum-metric", "measure/rum/metric"),
        ("rum-score", "measure/rum/score"),
        ("zoom-participant", "measure/zoom/participant"),
        ("zoom-participant-score", "measure/zoom/participant-score"),
        ("zoom-qos", "measure/zoom/qos"),
    ];
    for (sub, expected_path) in endpoints {
        let out = fx.run_scm(&[
            "strata",
            "adem",
            sub,
            "--timerange",
            "last_7_days",
            "--endpoint-type",
            "muAgent",
            "--response-type",
            "summary",
            "--sub-tenant",
            "2000000001",
            "--request-id",
            "req-trace-42",
            "--output",
            "json",
        ]);
        assert_eq!(out.code, 0, "{sub} stderr: {}", out.stderr);
        let body: Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(body["endpoint"], expected_path);
        let g = fx.state.lock().unwrap();
        assert_eq!(
            g.last_adem_headers.get("prisma-tenant").map(String::as_str),
            Some(TSG)
        );
        assert_eq!(
            g.last_adem_headers
                .get("prisma-subtenant")
                .map(String::as_str),
            Some("2000000001")
        );
        assert_eq!(
            g.last_adem_headers
                .get("prisma-client-requestid")
                .map(String::as_str),
            Some("req-trace-42")
        );
        assert_eq!(
            g.last_adem_query.get("endpoint-type").map(String::as_str),
            Some("muAgent")
        );
        assert_eq!(
            g.last_adem_query.get("response-type").map(String::as_str),
            Some("summary")
        );
    }
}

#[test]
fn ztna_and_adem_local_validation_exits_2() {
    let sb = Sandbox::new();
    for args in [
        &["strata", "adem", "agent-score", "--sub-tenant", "abc"][..],
        &[
            "strata",
            "adem",
            "agent-score",
            "--truncate-timerange",
            "maybe",
        ],
        &[
            "strata",
            "ztna",
            "--region",
            "bad region!",
            "tenant",
            "status",
        ],
        &["strata", "ztna", "tenant", "start-offboarding"], // missing --force non-interactive
        &["strata", "ztna", "connector-groups", "create"],
        &[
            "strata",
            "ztna",
            "connectors",
            "pcaps",
            "create",
            "c1",
            "--interface",
            "internal",
            "--port",
            "0",
        ],
        &[
            "strata",
            "ztna",
            "applications",
            "create",
            "--name",
            "a",
            "--group",
            "g",
            "--spec",
            "[]",
            "--fqdn",
            "x",
        ],
        &[
            "strata", "ztna", "subnets", "create", "--name", "s", "--group", "g",
        ],
    ] {
        let out = run(&airs(), &sb, args, &RunOptions::new());
        assert_eq!(
            out.code, 2,
            "expected exit 2 for {args:?}, got {} (stderr: {})",
            out.code, out.stderr
        );
    }
}
