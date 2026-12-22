//! Loopback end-to-end tests for `airs strata operations` (and top-level shortcuts
//! `airs strata commit` / `airs strata jobs`): candidate push commits, job status/wait,
//! local-config XML downloads, and live device operational queries.

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run, spawn};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-ops-token-100";
const SERIAL_1: &str = "001234567890123";
const SERIAL_2: &str = "001234567890124";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

/// A failure planned for the push or for its job.
#[derive(Clone, Copy, Default, PartialEq)]
enum Fault {
    #[default]
    None,
    PushStatus(u16),
    PushDropped,
    PushNotAccepted,
    PushWithoutJobId,
    /// 200 without the required fields.
    PushUnreadable,
    /// Never answered.
    PushHangs,
    /// Accepted, with a message larger than a pipe buffer.
    PushLongMessage,
    JobRuns,
    JobDropped,
    JobFails,
}

#[derive(Default)]
struct OpsState {
    fault: Fault,
    pushes: usize,
    job_polls: HashMap<String, u32>,
    device_job_polls: HashMap<String, u32>,
    last_commit: Option<Value>,
    dispatched_ops: Vec<(String, Value)>,
}

type Shared = Arc<Mutex<OpsState>>;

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

async fn commit_handler(
    headers: HeaderMap,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let fault = {
        let mut s = state.lock().unwrap();
        s.last_commit = Some(body);
        s.pushes += 1;
        s.fault
    };
    match fault {
        Fault::PushStatus(code) => return Err(StatusCode::from_u16(code).unwrap()),
        Fault::PushDropped => panic!("planned: the push connection drops"),
        Fault::PushUnreadable => return Ok(Json(json!({"message": "Commit job enqueued"}))),
        Fault::PushHangs => std::future::pending::<()>().await,
        _ => {}
    }
    Ok(Json(json!({
        "success": fault != Fault::PushNotAccepted,
        "job_id": if fault == Fault::PushWithoutJobId { "" } else { "9001" },
        "message": if fault == Fault::PushLongMessage { "m".repeat(300_000) } else { "Commit job enqueued".to_owned() }
    })))
}

async fn jobs_list_handler(
    headers: HeaderMap,
    Query(_query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    Ok(Json(json!({
        "data": [
            {
                "id": "9001",
                "parent_id": "0",
                "job_type": "53",
                "type_str": "CommitAndPush",
                "job_status": "2",
                "status_str": "FIN",
                "job_result": "2",
                "result_str": "OK",
                "percent": "100",
                "uname": "ops@example.com",
                "start_ts": "2026-12-19 10:00:00"
            },
            {
                "id": "9002",
                "parent_id": "9001",
                "job_type": "53",
                "type_str": "Push",
                "job_status": "2",
                "status_str": "FIN",
                "job_result": "2",
                "result_str": "OK",
                "percent": "100",
                "uname": "ops@example.com",
                "start_ts": "2026-12-19 10:00:05"
            }
        ],
        "total": 2,
        "limit": 100,
        "offset": 0
    })))
}

async fn job_get_handler(
    headers: HeaderMap,
    Path(job_id): Path<String>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut s = state.lock().unwrap();
    let count = s.job_polls.entry(job_id.clone()).or_insert(0);
    *count += 1;
    let count = *count;
    let fault = s.fault;
    drop(s);
    assert!(
        fault != Fault::JobDropped,
        "planned: the job connection drops"
    );
    let status_str = if fault != Fault::JobRuns && (count >= 2 || job_id == "9001-done") {
        "FIN"
    } else {
        "ACT"
    };
    let percent = if status_str == "FIN" { "100" } else { "50" };
    Ok(Json(json!({
        "data": [{
            "id": job_id,
            "parent_id": "0",
            "details": "{\"description\":\"ok\"}",
            "insert_ts": "2026-12-19 10:00:00",
            "last_update": "2026-12-19 10:00:02",
            "owner": "ops@example.com",
            "job_type": "53",
            "type_i": "53",
            "type_str": "CommitAndPush",
            "job_status": if status_str == "FIN" { "2" } else { "1" },
            "status_i": if status_str == "FIN" { "2" } else { "1" },
            "status_str": status_str,
            "job_result": "2",
            "result_i": "2",
            "result_str": if fault == Fault::JobFails { "FAIL" } else { "OK" },
            "percent": percent,
            "uname": "ops@example.com",
            "start_ts": "2026-12-19 10:00:00"
        }]
    })))
}

async fn local_config_versions(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let device = query.get("device").cloned().unwrap_or_default();
    Ok(Json(json!([{
        "id": 1,
        "serial": device,
        "local_version": "42",
        "xfmed_version": "42",
        "timestamp": "2026-12-19T10:00:00Z",
        "md5": "d41d8cd98f00b204e9800998ecf8427e"
    }])))
}

async fn local_config_download(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<(StatusCode, String), StatusCode> {
    check_auth(&headers)?;
    let device = query.get("device").cloned().unwrap_or_default();
    let version = query.get("version").cloned().unwrap_or_default();
    Ok((
        StatusCode::OK,
        format!("<config device=\"{device}\" version=\"{version}\"/>\n"),
    ))
}

async fn device_op_dispatch(
    headers: HeaderMap,
    Path(op): Path<String>,
    State(state): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut s = state.lock().unwrap();
    s.dispatched_ops.push((op.clone(), body));
    Ok(Json(json!({"job_id": format!("dev-{op}-77")})))
}

async fn device_job_status(
    headers: HeaderMap,
    Path(job_id): Path<String>,
    State(state): State<Shared>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut s = state.lock().unwrap();
    let count = s.device_job_polls.entry(job_id.clone()).or_insert(0);
    *count += 1;
    let state_str = if *count >= 2 {
        "complete"
    } else {
        "in_progress"
    };
    Ok(Json(json!({
        "jobId": job_id,
        "state": state_str,
        "progress": if state_str == "complete" { 100 } else { 50 },
        "request": {
            "command": "route-table",
            "devices": [SERIAL_1]
        },
        "results": [{
            "device": SERIAL_1,
            "state": state_str,
            "created_ts": "2026-12-19T10:00:00Z",
            "updated_ts": "2026-12-19T10:00:02Z",
            "details": {
                "msg": "done",
                "result": {"routes": 3}
            }
        }]
    })))
}

struct OpsFx {
    state: Shared,
    sandbox: Sandbox,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl OpsFx {
    fn start() -> Self {
        let state = Arc::new(Mutex::new(OpsState::default()));
        let app = Router::new()
            .route("/oauth/token", post(token_handler))
            .route(
                "/config/operations/v1/config-versions/candidate:push",
                post(commit_handler),
            )
            .route("/config/operations/v1/jobs", get(jobs_list_handler))
            .route("/config/operations/v1/jobs/{job_id}", get(job_get_handler))
            .route(
                "/operations/v1/local-config/versions",
                get(local_config_versions),
            )
            .route(
                "/operations/v1/local-config/download",
                get(local_config_download),
            )
            .route("/operations/v1/jobs/{op}", post(device_op_dispatch))
            .route(
                "/operations/v1/device/jobs/{job_id}",
                get(device_job_status),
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
        let index = airs_test_harness::store::index_toml(&[("prod", TSG)], Some("prod"));
        sandbox.write_store_raw(index.as_bytes(), 0o600);
        sandbox.write_tenant_file_raw("prod", toml.as_bytes(), 0o600);
        sandbox.add_secret("strata secret", &format!("FAKE-SECRET-{TSG}"));
        sandbox.add_secret("strata token", TOKEN);
        Self {
            state,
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
fn commit_and_jobs_shortcuts_and_polling() {
    let fx = OpsFx::start();

    // Missing --folder fails locally with exit 2.
    let no_folder = fx.run(&["strata", "commit", "--description", "oops"]);
    no_folder.assert_code(2);

    // Enqueue commit via top-level `scm strata commit` shortcut (defaults admin to mgmtClientId).
    let enqueued = fx.run_scm(&[
        "strata",
        "commit",
        "--folder",
        "Texas,Prisma Access",
        "--description",
        "Deploy baseline",
        "--output",
        "json",
    ]);
    enqueued.assert_success();
    assert_eq!(enqueued.json()["job_id"], "9001");
    assert_eq!(enqueued.json()["success"], true);
    let last = fx.state.lock().unwrap().last_commit.clone().unwrap();
    assert_eq!(last["folders"], json!(["Texas", "Prisma Access"]));
    assert_eq!(last["admin"], json!(["client-100"]));

    // Commit + --wait polls until status_str == FIN.
    let waited = fx.run(&[
        "strata",
        "operations",
        "commit",
        "--folder",
        "Texas",
        "--admin",
        "ops@example.com",
        "--description",
        "Deploy and wait",
        "--wait",
        "--poll-interval",
        "1",
        "--timeout",
        "10",
        "--output",
        "json",
    ]);
    waited.assert_success();
    assert_eq!(waited.json()["commit"]["job_id"], "9001");
    assert_eq!(waited.json()["job"]["data"][0]["status_str"], "FIN");

    // Jobs list + parent-id filter + get + wait.
    let jobs = fx.run(&[
        "strata",
        "jobs",
        "list",
        "--parent-id",
        "9001",
        "--output",
        "json",
    ]);
    jobs.assert_success();
    assert_eq!(jobs.json().as_array().unwrap().len(), 1);
    assert_eq!(jobs.json()[0]["id"], "9002");

    let job_get = fx.run(&["strata", "jobs", "get", "9001-done", "--output", "json"]);
    job_get.assert_success();
    assert_eq!(job_get.json()["data"][0]["status_str"], "FIN");

    let job_wait = fx.run(&[
        "strata",
        "jobs",
        "wait",
        "9002",
        "--poll-interval",
        "1",
        "--timeout",
        "10",
        "--output",
        "json",
    ]);
    job_wait.assert_success();
    assert_eq!(job_wait.json()["data"][0]["status_str"], "FIN");
}

/// `strata commit … --wait` in `Texas`, bounded by `timeout` seconds.
fn commit_wait(timeout: &str) -> Vec<&str> {
    vec![
        "strata",
        "commit",
        "--folder",
        "Texas",
        "--description",
        "Deploy",
        "--wait",
        "--timeout",
        timeout,
        "--poll-interval",
        "1",
    ]
}

#[test]
fn commit_wait_failures_name_the_job_and_push_once() {
    let wait = "airs --tenant prod strata jobs wait 9001 --timeout 2 --poll-interval 1";
    for fault in [Fault::JobRuns, Fault::JobDropped] {
        let fx = OpsFx::start();
        fx.state.lock().unwrap().fault = fault;
        let failed = fx.run(&commit_wait("2"));
        failed.assert_code(1);
        assert_eq!(failed.stdout, "");
        assert!(
            failed.stderr.contains(&format!(
                "    The push was accepted as commit job 9001; do not push again. Wait for it with `{wait}`.\n"
            )),
            "{}",
            failed.stderr
        );
        // The printed command runs, and does not push.
        fx.state.lock().unwrap().fault = Fault::None;
        let words: Vec<&str> = wait.split(' ').skip(1).collect();
        fx.run(&words).assert_success();
        assert_eq!(fx.state.lock().unwrap().pushes, 1);
    }
}

#[test]
fn commit_wait_reports_a_failed_job() {
    let fx = OpsFx::start();
    fx.state.lock().unwrap().fault = Fault::JobFails;
    let failed = fx.run(&commit_wait("10"));
    failed.assert_code(1);
    assert_eq!(failed.stdout, "");
    assert_eq!(
        failed.stderr,
        "\n  ✗ Error: Commit job 9001 finished with result 'FAIL'\n    The push was accepted, but its job did not succeed; waiting again does not help. See the job with `airs --tenant prod strata jobs get 9001`, and correct the cause before pushing again.\n\n"
    );
    assert_eq!(fx.state.lock().unwrap().pushes, 1);
}

#[test]
fn commit_with_an_unclear_outcome_names_the_job_list() {
    let look = "Look for its job with `airs --tenant prod strata jobs list` before pushing again.";
    for (fault, outcome) in [
        (
            Fault::PushStatus(500),
            "The push may have been accepted (outcome unknown).",
        ),
        (
            Fault::PushDropped,
            "The push may have been accepted (outcome unknown).",
        ),
        (
            Fault::PushNotAccepted,
            "The push was answered with success=false.",
        ),
        (Fault::PushWithoutJobId, "The push was accepted."),
        (
            Fault::PushUnreadable,
            "The push was accepted, but its job ID could not be read.",
        ),
    ] {
        for wait in [false, true] {
            let fx = OpsFx::start();
            fx.state.lock().unwrap().fault = fault;
            let mut args = commit_wait("2");
            if !wait {
                args.truncate(6);
            }
            let failed = fx.run(&args);
            failed.assert_code(1);
            assert_eq!(failed.stdout, "");
            assert!(
                failed.stderr.contains(&format!("{outcome} {look}")),
                "{}",
                failed.stderr
            );
            // Running the same command again would push again.
            assert!(!failed.stderr.contains("Re-run"), "{}", failed.stderr);
            assert_eq!(
                failed.stderr.contains("\n    HTTP 500\n"),
                fault == Fault::PushStatus(500),
                "{}",
                failed.stderr
            );
            assert_eq!(fx.state.lock().unwrap().pushes, 1);
        }
    }

    // A refused push changed nothing: no job to look for.
    let fx = OpsFx::start();
    fx.state.lock().unwrap().fault = Fault::PushStatus(400);
    let refused = fx.run(&commit_wait("2"));
    refused.assert_code(1);
    assert!(!refused.stderr.contains("The push"), "{}", refused.stderr);
    assert!(
        refused.stderr.contains("Re-run with --debug"),
        "{}",
        refused.stderr
    );
}

/// The exit code of a script that continues a timed-out wait must show a failed job.
#[test]
fn jobs_wait_prints_a_failed_job_and_exits_1() {
    let fx = OpsFx::start();
    let wait = [
        "strata",
        "jobs",
        "wait",
        "9001",
        "--timeout",
        "10",
        "--poll-interval",
        "1",
        "--output",
        "json",
    ];
    fx.state.lock().unwrap().fault = Fault::JobFails;
    let failed = fx.run(&wait);
    failed.assert_code(1);
    assert_eq!(failed.json()["data"][0]["result_str"], "FAIL");
    assert_eq!(
        failed.stderr,
        "\n  ✗ Error: Job 9001 finished with result 'FAIL'\n\n"
    );
    // `jobs get` only reads the job.
    fx.run(&["strata", "jobs", "get", "9001"]).assert_success();
}

/// Waits until `ready` holds for the fixture state.
fn wait_until(fx: &OpsFx, ready: impl Fn(&OpsState) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !ready(&fx.state.lock().unwrap()) {
        assert!(Instant::now() < deadline, "the run never got there");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_signal_during_the_push_names_the_job_list() {
    for (signal, code) in [("INT", 130), ("TERM", 143)] {
        let fx = OpsFx::start();
        fx.state.lock().unwrap().fault = Fault::PushHangs;
        let running = spawn(
            &airs(),
            &fx.sandbox,
            &commit_wait("60"),
            &RunOptions::new().expect_signal(),
        );
        wait_until(&fx, |state| state.pushes == 1);
        running.send_signal(signal);
        let out = running.wait();
        out.assert_code(code);
        assert_eq!(out.stdout, "");
        assert_eq!(
            out.stderr,
            "\n  ✗ Error: Interrupted; the push may have been accepted (outcome unknown). Look for its job with `airs --tenant prod strata jobs list` before pushing again.\n\n"
        );
        assert_eq!(fx.state.lock().unwrap().pushes, 1);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_commit_whose_output_is_lost_still_names_the_job() {
    for (wait, bounds) in [(true, " --timeout 10 --poll-interval 1"), (false, "")] {
        let fx = OpsFx::start();
        let mut args = commit_wait("10");
        if !wait {
            args.truncate(6);
        }
        let lost = run(
            &airs(),
            &fx.sandbox,
            &args,
            &RunOptions::new().full_stdout(),
        );
        lost.assert_code(1);
        assert_eq!(
            lost.stderr,
            format!(
                "\n  ✗ Error: AISEC_SDK_ERROR:Output could not be written to stdout\n    The push was accepted as commit job 9001; do not push again. Wait for it with `airs --tenant prod strata jobs wait 9001{bounds}`.\n\n"
            )
        );
        assert_eq!(fx.state.lock().unwrap().pushes, 1);
    }
}

#[test]
fn a_signal_while_the_commit_output_is_written_names_the_job() {
    let fx = OpsFx::start();
    fx.state.lock().unwrap().fault = Fault::PushLongMessage;
    let mut args = commit_wait("10");
    args.truncate(6);
    let running = spawn(
        &airs(),
        &fx.sandbox,
        &args,
        &RunOptions::new().stall_stdout(),
    );
    wait_until(&fx, |state| state.pushes == 1);
    // The answer is printed within milliseconds, into a pipe that nobody reads.
    std::thread::sleep(Duration::from_millis(1500));
    running.send_signal("TERM");
    let out = running.wait();
    out.assert_code(143);
    assert_eq!(
        out.stderr,
        "\n  ✗ Error: Interrupted; the output was not completely written; the push was accepted as commit job 9001; do not push again. Wait for it with `airs --tenant prod strata jobs wait 9001`.\n\n"
    );
}

#[test]
fn a_signal_during_the_commit_wait_names_the_job() {
    for (signal, code) in [("INT", 130), ("TERM", 143)] {
        let fx = OpsFx::start();
        fx.state.lock().unwrap().fault = Fault::JobRuns;
        let running = spawn(
            &airs(),
            &fx.sandbox,
            &commit_wait("60"),
            &RunOptions::new().expect_signal(),
        );
        let deadline = Instant::now() + Duration::from_secs(20);
        while fx.state.lock().unwrap().job_polls.is_empty() {
            assert!(Instant::now() < deadline, "the wait never started");
            std::thread::sleep(Duration::from_millis(20));
        }
        running.send_signal(signal);
        let out = running.wait();
        out.assert_code(code);
        assert_eq!(out.stdout, "");
        assert_eq!(
            out.stderr,
            "\n  ✗ Error: Interrupted; the push was accepted as commit job 9001; do not push again. Wait for it with `airs --tenant prod strata jobs wait 9001 --timeout 60 --poll-interval 1`.\n\n"
        );
        assert_eq!(fx.state.lock().unwrap().pushes, 1);
    }
}

#[test]
fn commit_names_may_hold_an_escaped_comma() {
    let fx = OpsFx::start();
    let pushed = fx.run(&[
        "strata",
        "commit",
        "--folder",
        r"Austin\, TX,Dallas",
        "--admin",
        r"Ops\, Sec,CORP\ops",
        "--description",
        "Deploy",
    ]);
    pushed.assert_success();
    let last = fx.state.lock().unwrap().last_commit.clone().unwrap();
    assert_eq!(last["folders"], json!(["Austin, TX", "Dallas"]));
    assert_eq!(last["admin"], json!(["Ops, Sec", r"CORP\ops"]));
}

#[test]
fn local_config_list_and_xml_download() {
    let fx = OpsFx::start();

    // Non-14-15-digit serial fails locally with exit 2.
    let bad = fx.run(&[
        "strata",
        "operations",
        "local-config",
        "list",
        "--device",
        "not-a-serial",
    ]);
    bad.assert_code(2);

    let list = fx.run(&[
        "strata",
        "operations",
        "local-config",
        "list",
        "--device",
        SERIAL_1,
        "--output",
        "json",
    ]);
    list.assert_success();
    assert_eq!(list.json()[0]["local_version"], "42");

    let dl_stdout = fx.run(&[
        "strata",
        "operations",
        "local-config",
        "download",
        "--device",
        SERIAL_1,
        "--config-version",
        "42",
    ]);
    dl_stdout.assert_success();
    assert_eq!(
        dl_stdout.stdout,
        format!("<config device=\"{SERIAL_1}\" version=\"42\"/>\n")
    );

    let dl_file = fx.run_writable(&[
        "strata",
        "operations",
        "local-config",
        "download",
        "--device",
        SERIAL_1,
        "--config-version",
        "42",
        "--output-file",
        "fw.xml",
    ]);
    dl_file.assert_success();
    assert_eq!(
        std::fs::read_to_string(fx.sandbox.cwd().join("fw.xml")).unwrap(),
        format!("<config device=\"{SERIAL_1}\" version=\"42\"/>\n")
    );
}

#[test]
fn device_operations_validate_serials_dispatch_and_wait() {
    let fx = OpsFx::start();

    // >5 serials rejected locally with exit 2.
    let too_many = fx.run(&[
        "strata",
        "operations",
        "device",
        "route-table",
        "--device",
        "000000000000001,000000000000002,000000000000003,000000000000004,000000000000005,000000000000006",
    ]);
    too_many.assert_code(2);

    // Enqueue without --wait.
    let enq = fx.run(&[
        "strata",
        "operations",
        "device",
        "fib-table",
        "--device",
        SERIAL_1,
        "--device",
        SERIAL_2,
        "--output",
        "json",
    ]);
    enq.assert_success();
    assert_eq!(enq.json()["job_id"], "dev-fib-table-77");

    // Dispatch + --wait polls until `complete`.
    let waited = fx.run(&[
        "strata",
        "operations",
        "device",
        "route-table",
        "--device",
        SERIAL_1,
        "--wait",
        "--poll-interval",
        "1",
        "--timeout",
        "10",
        "--output",
        "json",
    ]);
    waited.assert_success();
    assert_eq!(waited.json()["state"], "complete");

    // Verify all other live query routes dispatch cleanly.
    for (subcmd, expected_path) in [
        ("dns-proxy", "dns-proxy"),
        ("interfaces", "device-interfaces"),
        ("rules", "device-rules"),
        ("bgp-policy-export", "bgp-policy-export"),
        (
            "logging-service-status",
            "logging-service-forwarding-status",
        ),
    ] {
        let out = fx.run(&[
            "strata",
            "operations",
            "device",
            subcmd,
            "--device",
            SERIAL_1,
            "--output",
            "json",
        ]);
        out.assert_success();
        assert_eq!(out.json()["job_id"], format!("dev-{expected_path}-77"));
    }

    // job-status --wait
    let status = fx.run(&[
        "strata",
        "operations",
        "device",
        "job-status",
        "dev-fib-table-77",
        "--wait",
        "--poll-interval",
        "1",
        "--timeout",
        "10",
        "--output",
        "json",
    ]);
    status.assert_success();
    assert_eq!(status.json()["state"], "complete");
}
