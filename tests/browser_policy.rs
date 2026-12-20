//! Loopback end-to-end integration tests for `scm-sdk 0.9.1` Wave D:
//! - `airs browser policy {access-and-data|customization|security|sign-in}`
//!   (all 4 planes × 12 operations = 48 operations under `/seb-api/v1/policy/*`)
//! - Verifies query filters (`configurationVersion`, `deleteRules`, repeatable `control`,
//!   `name`, `id`, `mode`, `user`, `userGroup`, `deviceGroup`, `application`, `applicationGroup`)
//! - Verifies zero `x-prisma-browser-preview` headers on all 48 policy operations
//! - Verifies command aliases (`policies`, `access`, `signin`, `scm browser policy`)
//! - Verifies local exit-2 validation without reading any tenant.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const TSG: &str = "1880179153";
const TOKEN: &str = "mock-wave-d-policy-token";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct StateData {
    hits: Vec<(String, String)>,
    saw_preview_header: bool,
    last_raw_query: Vec<(String, String)>,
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

fn record(state: &Shared, method: &str, key: &str, headers: &HeaderMap) {
    let mut g = state.lock().unwrap();
    g.hits.push((method.to_owned(), key.to_owned()));
    if headers.contains_key("x-prisma-browser-preview") {
        g.saw_preview_header = true;
    }
}

async fn token_handler() -> Json<Value> {
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

async fn policy_overview(
    headers: HeaderMap,
    Path(plane): Path<String>,
    Query(q): Query<Vec<(String, String)>>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", &format!("{plane}.overview"), &headers);
    s.lock().unwrap().last_raw_query = q;
    Ok(Json(json!({
        "data": [{
            "id": format!("rule-{plane}-1"),
            "name": format!("Baseline {plane}"),
            "type": "rule",
            "mode": "enforce",
            "position": 1,
            "evaluationOrder": 1,
            "isBaseline": false
        }]
    })))
}

async fn positions_replace(
    headers: HeaderMap,
    Path(plane): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", &format!("{plane}.positions.replace"), &headers);
    Ok(Json(json!({"plane": plane, "replaced": body})))
}

async fn positions_patch(
    headers: HeaderMap,
    Path(plane): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PATCH", &format!("{plane}.positions.patch"), &headers);
    Ok(Json(json!({"plane": plane, "patched": body})))
}

async fn rule_create(
    headers: HeaderMap,
    Path(plane): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", &format!("{plane}.rules.create"), &headers);
    Ok(Json(
        json!({"id": format!("rule-{plane}-new"), "name": body["name"]}),
    ))
}

async fn rule_get(
    headers: HeaderMap,
    Path((plane, id)): Path<(String, String)>,
    Query(q): Query<Vec<(String, String)>>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", &format!("{plane}.rules.get"), &headers);
    s.lock().unwrap().last_raw_query = q;
    Ok(Json(json!({"id": id, "plane": plane, "mode": "enforce"})))
}

async fn rule_patch(
    headers: HeaderMap,
    Path((plane, id)): Path<(String, String)>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PATCH", &format!("{plane}.rules.patch"), &headers);
    Ok(Json(json!({"id": id, "plane": plane, "patched": body})))
}

async fn rule_delete(
    headers: HeaderMap,
    Path((plane, _id)): Path<(String, String)>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", &format!("{plane}.rules.delete"), &headers);
    Ok(StatusCode::NO_CONTENT)
}

async fn section_create(
    headers: HeaderMap,
    Path(plane): Path<String>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "POST", &format!("{plane}.sections.create"), &headers);
    Ok(Json(
        json!({"id": format!("sec-{plane}-new"), "name": body["name"]}),
    ))
}

async fn section_get(
    headers: HeaderMap,
    Path((plane, id)): Path<(String, String)>,
    Query(q): Query<Vec<(String, String)>>,
    State(s): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "GET", &format!("{plane}.sections.get"), &headers);
    s.lock().unwrap().last_raw_query = q;
    Ok(Json(json!({"id": id, "plane": plane, "type": "section"})))
}

async fn section_update(
    headers: HeaderMap,
    Path((plane, id)): Path<(String, String)>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PUT", &format!("{plane}.sections.update"), &headers);
    Ok(Json(json!({"id": id, "plane": plane, "updated": body})))
}

async fn section_patch(
    headers: HeaderMap,
    Path((plane, id)): Path<(String, String)>,
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    record(&s, "PATCH", &format!("{plane}.sections.patch"), &headers);
    Ok(Json(json!({"id": id, "plane": plane, "patched": body})))
}

async fn section_delete(
    headers: HeaderMap,
    Path((plane, _id)): Path<(String, String)>,
    Query(q): Query<Vec<(String, String)>>,
    State(s): State<Shared>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    record(&s, "DELETE", &format!("{plane}.sections.delete"), &headers);
    s.lock().unwrap().last_raw_query = q;
    Ok(StatusCode::NO_CONTENT)
}

async fn spawn_server() -> (String, Shared) {
    let state: Shared = Arc::new(Mutex::new(StateData::default()));
    let app = Router::new()
        .route("/oauth2/access_token", post(token_handler))
        .route("/seb-api/v1/policy/{plane}", get(policy_overview))
        .route(
            "/seb-api/v1/policy/{plane}/positions",
            put(positions_replace).patch(positions_patch),
        )
        .route("/seb-api/v1/policy/{plane}/rules", post(rule_create))
        .route(
            "/seb-api/v1/policy/{plane}/rules/{id}",
            get(rule_get).patch(rule_patch).delete(rule_delete),
        )
        .route("/seb-api/v1/policy/{plane}/sections", post(section_create))
        .route(
            "/seb-api/v1/policy/{plane}/sections/{id}",
            get(section_get)
                .put(section_update)
                .patch(section_patch)
                .delete(section_delete),
        )
        .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), state)
}

fn setup_sandbox(base_url: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let index = airs_test_harness::store::index_toml(&[("dev", TSG)], Some("dev"));
    sandbox.write_store_raw(index.as_bytes(), 0o600);
    let mut tenant = format!(
        "mgmtClientId = \"cid-policy\"\nmgmtClientSecret = \"csec-policy\"\nmgmtTsgId = \"{TSG}\"\n"
    );
    for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
        if key == "mgmtTokenEndpoint" || key == "strataTokenEndpoint" {
            tenant.push_str(&format!("{key} = \"{base_url}/oauth2/access_token\"\n"));
        } else {
            tenant.push_str(&format!("{key} = \"{base_url}\"\n"));
        }
    }
    sandbox.write_tenant_file_raw("dev", tenant.as_bytes(), 0o600);
    sandbox
}

fn ok_json(sandbox: &Sandbox, cli: &Cli, args: &[&str]) -> Value {
    let r: Run = run(cli, sandbox, args, &RunOptions::new());
    assert_eq!(
        r.code, 0,
        "command {:?} failed (exit {}):\nstdout: {}\nstderr: {}",
        args, r.code, r.stdout, r.stderr
    );
    serde_json::from_str(&r.stdout).unwrap_or_else(|e| {
        panic!(
            "command {:?} did not emit valid JSON ({e}):\nstdout: {}\nstderr: {}",
            args, r.stdout, r.stderr
        )
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn browser_policy_covers_all_48_ops_filters_and_no_preview_headers() {
    let (base, state) = spawn_server().await;
    let sandbox = setup_sandbox(&base);
    let cli = airs();
    let scm = scm_bin();

    // Exercise all 4 planes × 12 ops = 48 ops, including command aliases on select planes.
    for (idx, (group_alias, plane_arg, expected_plane)) in [
        ("policy", "access-and-data", "access-and-data"),
        ("policies", "customization", "customization"),
        ("policy", "security", "security"),
        ("policy", "signin", "sign-in"),
    ]
    .into_iter()
    .enumerate()
    {
        let bin = if idx == 2 { &scm } else { &cli };

        // 1. overview (with all query filters incl. repeatable --control)
        let ov = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "overview",
                "--name",
                "Baseline",
                "--id",
                "r-1",
                "--mode",
                "enforce",
                "--control",
                "dlp",
                "--control",
                "watermark",
                "--user",
                "u-1",
                "--user-group",
                "ug-1",
                "--device-group",
                "dg-1",
                "--application",
                "app-1",
                "--application-group",
                "ag-1",
                "--config-version",
                "draft",
                "--order",
                "asc",
                "--output",
                "json",
            ],
        );
        assert_eq!(ov[0]["id"], format!("rule-{expected_plane}-1"));
        {
            let q = state.lock().unwrap().last_raw_query.clone();
            assert!(q.contains(&("name".into(), "Baseline".into())), "{q:?}");
            assert!(q.contains(&("id".into(), "r-1".into())), "{q:?}");
            assert!(q.contains(&("mode".into(), "enforce".into())), "{q:?}");
            assert!(q.contains(&("control".into(), "dlp".into())), "{q:?}");
            assert!(q.contains(&("control".into(), "watermark".into())), "{q:?}");
            assert!(q.contains(&("user".into(), "u-1".into())), "{q:?}");
            assert!(q.contains(&("userGroup".into(), "ug-1".into())), "{q:?}");
            assert!(q.contains(&("deviceGroup".into(), "dg-1".into())), "{q:?}");
            assert!(q.contains(&("application".into(), "app-1".into())), "{q:?}");
            assert!(
                q.contains(&("applicationGroup".into(), "ag-1".into())),
                "{q:?}"
            );
            assert!(
                q.contains(&("configurationVersion".into(), "draft".into())),
                "{q:?}"
            );
        }

        // 2 & 3. positions replace / patch
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "positions",
                "replace",
                "--set",
                "items=[\"r-1\"]",
                "--output",
                "json",
            ],
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "positions",
                "patch",
                "--set",
                "moves=[{\"id\":\"r-1\",\"position\":0}]",
                "--output",
                "json",
            ],
        );

        // 4-7. rules create / get / patch / delete
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "rules",
                "create",
                "--name",
                "Block GenAI Upload",
                "--description",
                "DLP block",
                "--output",
                "json",
            ],
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "rules",
                "get",
                "rule-1",
                "--config-version",
                "active",
                "--output",
                "json",
            ],
        );
        assert!(
            state
                .lock()
                .unwrap()
                .last_raw_query
                .contains(&("configurationVersion".into(), "active".into()))
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "rules",
                "patch",
                "rule-1",
                "--description",
                "Updated",
                "--output",
                "json",
            ],
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "rules",
                "delete",
                "rule-1",
                "--force",
                "--output",
                "json",
            ],
        );

        // 8-12. sections create / get / update / patch / delete (--delete-rules true)
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "sections",
                "create",
                "--name",
                "Core Section",
                "--output",
                "json",
            ],
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "sections",
                "get",
                "sec-1",
                "--config-version",
                "draft",
                "--output",
                "json",
            ],
        );
        assert!(
            state
                .lock()
                .unwrap()
                .last_raw_query
                .contains(&("configurationVersion".into(), "draft".into()))
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "sections",
                "update",
                "sec-1",
                "--name",
                "Core Section v2",
                "--output",
                "json",
            ],
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "sections",
                "patch",
                "sec-1",
                "--description",
                "Patched",
                "--output",
                "json",
            ],
        );
        let _ = ok_json(
            &sandbox,
            bin,
            &[
                "browser",
                group_alias,
                plane_arg,
                "sections",
                "delete",
                "sec-1",
                "--delete-rules",
                "true",
                "--force",
                "--output",
                "json",
            ],
        );
        assert!(
            state
                .lock()
                .unwrap()
                .last_raw_query
                .contains(&("deleteRules".into(), "true".into()))
        );
    }

    let g = state.lock().unwrap();
    let distinct: BTreeSet<(String, String)> = g.hits.iter().cloned().collect();
    assert_eq!(
        distinct.len(),
        48,
        "expected all 48 browser policy ops hit, got {}: {:?}",
        distinct.len(),
        distinct
    );
    assert!(
        !g.saw_preview_header,
        "policy endpoints must never send x-prisma-browser-preview"
    );
}

#[test]
fn browser_policy_local_validation_exits_2_without_tenant() {
    let sandbox = Sandbox::new();
    let cli = airs();
    for args in [
        &[
            "browser", "policy", "security", "overview", "--output", "yaml",
        ][..],
        &["browser", "policy", "security", "overview", "--order", "up"],
        &["browser", "policy", "access", "rules", "get", "../bad"],
        &[
            "browser",
            "policy",
            "customization",
            "rules",
            "delete",
            "r-1",
        ],
        &[
            "browser",
            "policy",
            "sign-in",
            "sections",
            "delete",
            "s-1",
            "--delete-rules",
            "maybe",
            "--force",
        ],
        &["browser", "policy", "sign-in", "sections", "delete", "s-1"],
    ] {
        let r = run(&cli, &sandbox, args, &RunOptions::new());
        assert_eq!(
            r.code, 2,
            "expected exit 2 for {args:?}, got {} (stderr: {})",
            r.code, r.stderr
        );
    }
}
