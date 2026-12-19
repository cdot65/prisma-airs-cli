//! Loopback end-to-end tests for `airs strata incidents` (`/incidents/v1`) and
//! `airs strata insights alerts` (`/insights/v3.0`), verifying `X-PANW-Region` overrides,
//! `prisma-tenant` headers, raw file search, and custom Insights resource paths.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-incidents-insights-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Debug, Clone)]
struct CapturedReq {
    path: String,
    region: Option<String>,
    tenant: Option<String>,
    body: Option<Value>,
}

#[derive(Default)]
struct StateStore {
    requests: Vec<CapturedReq>,
}

type Shared = Arc<Mutex<StateStore>>;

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

fn hdr(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

async fn token_handler() -> Json<Value> {
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

async fn incidents_search(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state.lock().unwrap().requests.push(CapturedReq {
        path: "/incidents/v1/search".into(),
        region: hdr(&headers, "x-panw-region"),
        tenant: hdr(&headers, "prisma-tenant"),
        body: Some(body),
    });
    Ok(Json(json!({
        "header": {
            "createdAt": "2026-12-19T00:00:00Z",
            "dataCount": 1,
            "requestId": "req-inc-1",
            "status": { "success": true }
        },
        "data": [
            {
                "incident_id": "inc-9001",
                "title": "BGP peer down",
                "severity": "Critical",
                "status": "Raised",
                "product": "PrismaAccess"
            }
        ]
    })))
}

async fn incidents_detail(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(incident_id): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state.lock().unwrap().requests.push(CapturedReq {
        path: format!("/incidents/v1/details/{incident_id}"),
        region: hdr(&headers, "x-panw-region"),
        tenant: hdr(&headers, "prisma-tenant"),
        body: None,
    });
    Ok(Json(json!({
        "incident_id": incident_id,
        "title": "BGP peer down",
        "severity": "Critical",
        "status": "Raised",
        "product": "PrismaAccess",
        "detail": "Peer 10.255.0.1 timed out",
        "alerts": [
            { "alert_id": "al-1", "severity": "Critical", "state": "Raised" }
        ]
    })))
}

async fn insights_query(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    state.lock().unwrap().requests.push(CapturedReq {
        path: format!("/insights/v3.0/resource/query/{resource}"),
        region: hdr(&headers, "x-panw-region"),
        tenant: hdr(&headers, "prisma-tenant"),
        body: Some(body.clone()),
    });

    // Distinguish list/get vs stats/timeline by inspecting `properties` / `histogram`.
    let is_histogram = body.get("histogram").is_some();
    let is_stats = body
        .get("properties")
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|p| p.get("function").and_then(Value::as_str) == Some("distinct_count"))
        });

    let rows = if is_histogram {
        json!([
            { "count": 4, "severity": "Critical", "state": "Raised" }
        ])
    } else if is_stats {
        json!([
            { "severity": "Critical", "count": 7 },
            { "severity": "High", "count": 12 }
        ])
    } else {
        json!([
            {
                "alert_id": "al-777",
                "severity": "Critical",
                "state": "Raised",
                "category": "Tunnel",
                "updated_time": "2026-12-19T12:00:00Z"
            }
        ])
    };

    Ok(Json(json!({
        "header": {
            "createdAt": "2026-12-19T00:00:00Z",
            "dataCount": rows.as_array().unwrap().len(),
            "fieldList": [],
            "isResourceDataOverridden": false,
            "name": resource,
            "requestId": "req-ins-1",
            "status": { "success": true }
        },
        "data": rows
    })))
}

struct TelemetryFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl TelemetryFx {
    fn start() -> Self {
        let state: Shared = Arc::new(Mutex::new(StateStore::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route("/incidents/v1/search", post(incidents_search))
            .route("/incidents/v1/details/{id}", get(incidents_detail))
            .route(
                "/insights/v3.0/resource/query/{*resource}",
                post(insights_query),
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

#[test]
fn incidents_search_raw_file_and_get_attach_region_and_tenant_headers() {
    let fx = TelemetryFx::start();

    // Local exit-2 checks.
    let bad_ps = fx.run(&["strata", "incidents", "search", "--page-size", "0"]);
    assert_eq!(bad_ps.code, 2);

    let bad_id = fx.run(&["strata", "incidents", "get", "../escape"]);
    assert_eq!(bad_id.code, 2);

    // Search with `--region europe` + filters.
    let search = fx.run_scm(&[
        "strata",
        "incidents",
        "search",
        "--region",
        "europe",
        "--severity",
        "Critical,High",
        "--status",
        "Raised",
        "--page-size",
        "25",
        "--page-number",
        "2",
        "--output",
        "json",
    ]);
    assert_eq!(search.code, 0, "stderr: {}", search.stderr);
    assert_eq!(search.json()["data"][0]["incident_id"], "inc-9001");

    // Raw `--file` search.
    let raw_file = fx.sandbox.cwd().join("search.json");
    std::fs::write(
        &raw_file,
        r#"{"pagination":{"page_size":10,"page_number":1}}"#,
    )
    .unwrap();
    let raw = fx.run(&[
        "strata",
        "incidents",
        "search",
        "--file",
        raw_file.to_str().unwrap(),
        "--output",
        "json",
    ]);
    assert_eq!(raw.code, 0, "stderr: {}", raw.stderr);

    // Get details.
    let det = fx.run(&[
        "strata",
        "incidents",
        "get",
        "inc-9001",
        "--region",
        "americas",
        "--output",
        "json",
    ]);
    assert_eq!(det.code, 0, "stderr: {}", det.stderr);
    assert_eq!(det.json()["incident_id"], "inc-9001");

    let reqs = fx.state.lock().unwrap().requests.clone();
    assert_eq!(reqs.len(), 3);
    assert_eq!(reqs[0].region.as_deref(), Some("europe"));
    assert_eq!(reqs[0].tenant.as_deref(), Some(TSG));
    assert_eq!(
        reqs[0].body.as_ref().unwrap()["pagination"]["page_size"],
        25
    );
    assert_eq!(reqs[1].region.as_deref(), Some("americas"));
    assert_eq!(reqs[2].path, "/incidents/v1/details/inc-9001");
    assert_eq!(reqs[2].tenant.as_deref(), Some(TSG));
}

#[test]
fn insights_alerts_list_get_stats_timeline_and_custom_resource_query() {
    let fx = TelemetryFx::start();

    // Local exit-2 checks.
    let bad_tl = fx.run(&[
        "strata",
        "insights",
        "alerts",
        "timeline",
        "--status",
        "Raised",
        "--all-statuses",
    ]);
    assert_eq!(bad_tl.code, 2);

    let bad_res = fx.run(&[
        "strata",
        "insights",
        "alerts",
        "query",
        "--resource",
        "../secret",
    ]);
    assert_eq!(bad_res.code, 2);

    // 1. list
    let list = fx.run(&[
        "strata",
        "insights",
        "alerts",
        "list",
        "--severity",
        "Critical",
        "--start-time",
        "7",
        "--max-results",
        "50",
        "--output",
        "json",
    ]);
    assert_eq!(list.code, 0, "stderr: {}", list.stderr);
    assert_eq!(list.json()[0]["alert_id"], "al-777");

    // 2. get
    let get_one = fx.run(&[
        "strata", "insights", "alerts", "get", "al-777", "--output", "json",
    ]);
    assert_eq!(get_one.code, 0, "stderr: {}", get_one.stderr);
    assert_eq!(get_one.json()["alert_id"], "al-777");

    // 3. stats
    let stats = fx.run(&[
        "strata",
        "insights",
        "alerts",
        "stats",
        "--time-range",
        "30",
        "--group-by",
        "severity",
        "--output",
        "json",
    ]);
    assert_eq!(stats.code, 0, "stderr: {}", stats.stderr);
    assert_eq!(stats.json()[0]["count"], 7);

    // 4. timeline with `--region europe`
    let tl = fx.run(&[
        "strata",
        "insights",
        "alerts",
        "timeline",
        "--region",
        "europe",
        "--time-range",
        "7",
        "--interval",
        "day",
        "--all-statuses",
        "--output",
        "json",
    ]);
    assert_eq!(tl.code, 0, "stderr: {}", tl.stderr);
    assert_eq!(tl.json()[0]["count"], 4);

    // 5. custom `--resource` query via `scm` alias
    let qry = fx.run_scm(&[
        "strata",
        "insights",
        "alerts",
        "query",
        "--region",
        "apac",
        "--resource",
        "prisma_sase_custom_metric",
        "--property",
        "property=alert_id",
        "--count",
        "10",
        "--output",
        "json",
    ]);
    assert_eq!(qry.code, 0, "stderr: {}", qry.stderr);
    assert_eq!(qry.json()["header"]["name"], "prisma_sase_custom_metric");

    let reqs = fx.state.lock().unwrap().requests.clone();
    assert_eq!(reqs.len(), 5);
    assert_eq!(
        reqs[0].path,
        "/insights/v3.0/resource/query/prisma_sase_external_alerts_current"
    );
    assert_eq!(reqs[3].region.as_deref(), Some("europe"));
    assert_eq!(
        reqs[4].path,
        "/insights/v3.0/resource/query/prisma_sase_custom_metric"
    );
    assert_eq!(reqs[4].region.as_deref(), Some("apac"));
    assert_eq!(reqs[4].tenant.as_deref(), Some(TSG));
}
