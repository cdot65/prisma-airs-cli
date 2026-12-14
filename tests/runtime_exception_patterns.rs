//! Integration tests for `airs runtime exception-patterns create` (`scm-sdk 0.5.0`,
//! `POST /v1/mgmt/exceptionpattern`).

use airs_test_harness::{
    Cli, FixtureServer, Planned, Route, RunOptions, Rx, Sandbox, debug_log, run,
};
use serde_json::{Value, json};

const TSG: &str = "100";

fn rust() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn setup() -> (FixtureServer, Sandbox) {
    let server = FixtureServer::start();
    server.seed_runtime();
    let sandbox = Sandbox::new();
    sandbox.single_tenant(&server, "prod", TSG);
    (server, sandbox)
}

#[test]
fn create_with_inline_flags_serializes_payload_respects_workspace_and_renders_formats() {
    // Minimal required flags omit optional fields and default to workspace_default.
    {
        let (server, sandbox) = setup();
        let out = run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "exception-patterns",
                "create",
                "--label",
                "Internal Ticket",
                "--pattern",
                "PROJ-",
                "--match-type",
                "exact",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        );
        out.assert_success();
        assert!(
            out.stderr
                .contains("Exception pattern created: Internal Ticket"),
            "{}",
            out.stderr
        );

        let reqs = server.requests_for(Route::Runtime(Rx::ExceptionPatternCreate));
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
        assert_eq!(
            reqs[0].body_json().unwrap(),
            json!({
                "label": "Internal Ticket",
                "pattern": "PROJ-",
                "match_type": "exact"
            })
        );

        let body: Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(body["label"], "Internal Ticket");
        assert_eq!(body["pattern"], "PROJ-");
        assert_eq!(body["match_type"], "exact");
        assert!(body["pattern_id"].is_string());
    }

    // All inline flags + explicit --workspace in every position + table & pretty formats.
    for (args, format) in [
        (
            vec![
                "runtime",
                "--workspace",
                "ws_example_abc123",
                "exception-patterns",
                "create",
                "--label",
                "Safe Token",
                "--pattern",
                "safe-token-1",
                "--match-type",
                "exact",
                "--description",
                "Approved token prefix",
                "--performed-by",
                "secops@example.test",
                "--output",
                "json",
            ],
            "json",
        ),
        (
            vec![
                "runtime",
                "exception-patterns",
                "--workspace",
                "ws_example_abc123",
                "create",
                "--label",
                "Safe Token",
                "--pattern",
                "safe-token-1",
                "--match-type",
                "exact",
                "--description",
                "Approved token prefix",
                "--performed-by",
                "secops@example.test",
                "--output",
                "table",
            ],
            "table",
        ),
        (
            vec![
                "runtime",
                "exception-patterns",
                "create",
                "--workspace",
                "ws_example_abc123",
                "--label",
                "Safe Token",
                "--pattern",
                "safe-token-1",
                "--match-type",
                "exact",
                "--description",
                "Approved token prefix",
                "--performed-by",
                "secops@example.test",
                "--output",
                "pretty",
            ],
            "pretty",
        ),
    ] {
        let (server, sandbox) = setup();
        let out = run(&rust(), &sandbox, &args, &RunOptions::new());
        out.assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::ExceptionPatternCreate));
        assert_eq!(reqs.len(), 1, "{format}");
        assert_eq!(
            reqs[0].header("x-workspace-id"),
            Some("ws_example_abc123"),
            "{format}"
        );
        assert_eq!(
            reqs[0].body_json().unwrap(),
            json!({
                "label": "Safe Token",
                "pattern": "safe-token-1",
                "description": "Approved token prefix",
                "match_type": "exact",
                "performed_by": "secops@example.test"
            }),
            "{format}"
        );
        match format {
            "json" => {
                let doc: Value = serde_json::from_str(&out.stdout).unwrap();
                assert_eq!(doc["description"], "Approved token prefix");
                assert_eq!(doc["created_by"], "secops@example.test");
            }
            "table" => {
                assert!(out.stdout.contains("pattern_id"), "{}", out.stdout);
                assert!(out.stdout.contains("Safe Token"), "{}", out.stdout);
            }
            "pretty" => {
                assert!(out.stdout.contains("Exception Pattern:"), "{}", out.stdout);
                assert!(out.stdout.contains("Safe Token"), "{}", out.stdout);
                assert!(
                    out.stdout.contains("Approved token prefix"),
                    "{}",
                    out.stdout
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn create_with_config_file_preserves_extensions_and_respects_workspace() {
    let (server, sandbox) = setup();
    let cfg = sandbox.write_file(
        "tmp/exception-pattern.json",
        json!({
            "label": "Config Pattern",
            "pattern": "ALLOW-.*",
            "match_type": "regex",
            "description": "From config file",
            "performed_by": "ci@example.test",
            "future_ext": {"tier": 2}
        })
        .to_string()
        .as_bytes(),
        0o600,
    );
    let out = run(
        &rust(),
        &sandbox,
        &[
            "runtime",
            "exception-patterns",
            "create",
            "--config",
            cfg.to_str().unwrap(),
            "--workspace",
            "ws_cfg_01",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    out.assert_success();
    let reqs = server.requests_for(Route::Runtime(Rx::ExceptionPatternCreate));
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].header("x-workspace-id"), Some("ws_cfg_01"));
    assert_eq!(
        reqs[0].body_json().unwrap(),
        json!({
            "label": "Config Pattern",
            "pattern": "ALLOW-.*",
            "description": "From config file",
            "match_type": "regex",
            "performed_by": "ci@example.test",
            "future_ext": {"tier": 2}
        })
    );
    let doc: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(doc["future_ext"], json!({"tier": 2}));
}

#[test]
fn pre_auth_validation_failures_exit_2_with_zero_http_calls() {
    let (server, sandbox) = setup();
    let bad_cfg_missing = sandbox.write_file(
        "tmp/bad-missing.json",
        json!({"label": "L", "pattern": "P"}).to_string().as_bytes(),
        0o600,
    );
    let bad_cfg_blank = sandbox.write_file(
        "tmp/bad-blank.json",
        json!({"label": "   ", "pattern": "P", "match_type": "exact"})
            .to_string()
            .as_bytes(),
        0o600,
    );
    let bad_cfg_actor = sandbox.write_file(
        "tmp/bad-actor.json",
        json!({"label": "L", "pattern": "P", "match_type": "exact", "performed_by": " "})
            .to_string()
            .as_bytes(),
        0o600,
    );
    let bad_cfg_desc = sandbox.write_file(
        "tmp/bad-desc.json",
        json!({"label": "L", "pattern": "P", "match_type": "exact", "description": null})
            .to_string()
            .as_bytes(),
        0o600,
    );
    let good_cfg = sandbox.write_file(
        "tmp/good.json",
        json!({"label": "L", "pattern": "P", "match_type": "exact"})
            .to_string()
            .as_bytes(),
        0o600,
    );

    let cases: Vec<Vec<&str>> = vec![
        vec!["runtime", "exception-patterns"],
        vec!["runtime", "exception-patterns", "create"],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--label",
            "L",
            "--pattern",
            "P",
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--label",
            "   ",
            "--pattern",
            "P",
            "--match-type",
            "exact",
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--label",
            "L",
            "--pattern",
            "",
            "--match-type",
            "exact",
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--label",
            "L",
            "--pattern",
            "P",
            "--match-type",
            "\t",
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--label",
            "L",
            "--pattern",
            "P",
            "--match-type",
            "exact",
            "--performed-by",
            " ",
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--config",
            good_cfg.to_str().unwrap(),
            "--label",
            "L",
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--config",
            bad_cfg_missing.to_str().unwrap(),
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--config",
            bad_cfg_blank.to_str().unwrap(),
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--config",
            bad_cfg_actor.to_str().unwrap(),
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--config",
            bad_cfg_desc.to_str().unwrap(),
        ],
        vec![
            "runtime",
            "exception-patterns",
            "create",
            "--label",
            "L",
            "--pattern",
            "P",
            "--match-type",
            "exact",
            "--workspace",
            "bad ws",
        ],
    ];

    for args in cases {
        let out = run(&rust(), &sandbox, &args, &RunOptions::new());
        out.assert_code(2);
    }
    assert!(
        server.requests().is_empty(),
        "pre-auth validation failures must make zero HTTP requests"
    );
}

#[test]
fn unknown_outcome_is_not_retried_and_reports_standard_guidance() {
    // Transport drop after send -> RemoteOutcome::Unknown, no retry, exit 1 with "Outcome unknown".
    {
        let (server, sandbox) = setup();
        server.push_once(
            Route::Runtime(Rx::ExceptionPatternCreate),
            Planned::disconnect(),
        );
        let out = run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "exception-patterns",
                "create",
                "--label",
                "DropTest",
                "--pattern",
                "DROP-1",
                "--match-type",
                "exact",
            ],
            &RunOptions::new(),
        );
        out.assert_code(1);
        assert_eq!(
            server
                .requests_for(Route::Runtime(Rx::ExceptionPatternCreate))
                .len(),
            1,
            "POST /v1/mgmt/exceptionpattern must never be retried after ambiguous transport failure"
        );
        assert!(
            out.stderr
                .contains("Outcome unknown: the exception pattern may have been created."),
            "{}",
            out.stderr
        );
    }

    // 500 server error -> RemoteOutcome::Unknown, no retry, exit 1 with "Outcome unknown".
    {
        let (server, sandbox) = setup();
        server.push_once(
            Route::Runtime(Rx::ExceptionPatternCreate),
            Planned::json(500, &json!({"message": "internal error"})),
        );
        let out = run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "exception-patterns",
                "create",
                "--label",
                "Err500",
                "--pattern",
                "ERR-500",
                "--match-type",
                "exact",
            ],
            &RunOptions::new(),
        );
        out.assert_code(1);
        assert_eq!(
            server
                .requests_for(Route::Runtime(Rx::ExceptionPatternCreate))
                .len(),
            1
        );
        assert!(
            out.stderr
                .contains("Outcome unknown: the exception pattern may have been created."),
            "{}",
            out.stderr
        );
    }

    // Malformed 200 JSON -> unreadable outcome, no retry, exit 1.
    {
        let (server, sandbox) = setup();
        server.push_once(
            Route::Runtime(Rx::ExceptionPatternCreate),
            Planned::raw(200, "application/json", b"{not-json".to_vec()),
        );
        let out = run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "exception-patterns",
                "create",
                "--label",
                "BadBody",
                "--pattern",
                "BAD-200",
                "--match-type",
                "exact",
            ],
            &RunOptions::new(),
        );
        out.assert_code(1);
        assert_eq!(
            server
                .requests_for(Route::Runtime(Rx::ExceptionPatternCreate))
                .len(),
            1
        );
        assert!(
            out.stderr.contains(
                "Outcome: the exception pattern was created, but the response could not be read."
            ),
            "{}",
            out.stderr
        );
    }

    // Plain 401 rejection (RemoteOutcome::Rejected) replays once with a fresh token.
    {
        let (server, sandbox) = setup();
        server.set_rotating_tokens(true);
        server.push_once(
            Route::Runtime(Rx::ExceptionPatternCreate),
            Planned::empty_json(401),
        );
        let out = run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "exception-patterns",
                "create",
                "--label",
                "Replay401",
                "--pattern",
                "REPLAY-1",
                "--match-type",
                "exact",
                "--workspace",
                "ws_replay",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        );
        out.assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::ExceptionPatternCreate));
        assert_eq!(reqs.len(), 2);
        assert!(
            reqs.iter()
                .all(|r| r.header("x-workspace-id") == Some("ws_replay"))
        );
    }
}

#[test]
fn debug_log_masks_workspace_and_omits_pattern_body() {
    let (_server, sandbox) = setup();
    let state = debug_log::xdg_state_home(&sandbox).display().to_string();
    run(
        &rust(),
        &sandbox,
        &[
            "--debug",
            "runtime",
            "exception-patterns",
            "create",
            "--workspace",
            "ws-ep-secret-marker-77",
            "--label",
            "My Secret Label",
            "--pattern",
            "SENSITIVE-PATTERN-VALUE",
            "--match-type",
            "exact",
            "--output",
            "json",
        ],
        &RunOptions::new().env("XDG_STATE_HOME", &state),
    )
    .assert_success();
    let (log_path, records) = debug_log::only_log(&sandbox);
    let text = std::fs::read_to_string(&log_path).unwrap();
    assert!(!text.contains("ws-ep-secret-marker-77"), "{text}");
    assert!(!text.contains("SENSITIVE-PATTERN-VALUE"), "{text}");
    let rec = records
        .iter()
        .find(|r| r["operation"] == "airs.management.exception_patterns.create")
        .expect("exception_patterns.create debug record");
    assert_eq!(rec["request"]["headers"]["x-workspace-id"], "***");
}
