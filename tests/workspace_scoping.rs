//! Integration tests for scm-sdk 0.3.0 workspace scoping across:
//! - AI Gateway control-plane resources (`AIGatewayClient::with_workspace(uuid)`)
//! - Red Team data/management/broker planes (`RedTeamClient::with_workspace(id)`)
//! - Red Team 403 `WorkspaceScopeError` actionable operator hints

use airs_test_harness::fixtures::gateway as gw_fx;
use airs_test_harness::{
    Cli, FixtureServer, Gw, Planned, Route, Rt, RunOptions, Sandbox, debug_log, run,
};
use serde_json::json;

const TSG: &str = "100";

fn rust() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn setup_gateway() -> (FixtureServer, Sandbox) {
    let server = FixtureServer::start();
    server.seed_gateway();
    let sandbox = Sandbox::new();
    sandbox.single_tenant(&server, "prod", TSG);
    (server, sandbox)
}

fn setup_redteam() -> (FixtureServer, Sandbox) {
    let server = FixtureServer::start();
    server.seed_redteam();
    let sandbox = Sandbox::new();
    sandbox.single_tenant(&server, "prod", TSG);
    (server, sandbox)
}

#[test]
fn gateway_control_plane_reads_and_writes_send_workspace_id_when_scoped() {
    let ws = gw_fx::uuid(1);
    let config_id = gw_fx::uuid(gw_fx::CONFIG);
    let guardrail_id = gw_fx::uuid(gw_fx::GUARDRAIL);
    let provider_id = gw_fx::uuid(gw_fx::PROVIDER);

    // Reads with --workspace carry ?workspace_id=<uuid>.
    for (args, route) in [
        (
            vec!["gateway", "configs", "get", &config_id, "--workspace", &ws],
            Gw::ConfigGet,
        ),
        (
            vec![
                "gateway",
                "configs",
                "versions",
                &config_id,
                "--workspace",
                &ws,
            ],
            Gw::ConfigVersions,
        ),
        (
            vec![
                "gateway",
                "guardrails",
                "get",
                &guardrail_id,
                "--workspace",
                &ws,
            ],
            Gw::GuardrailGet,
        ),
        (
            vec![
                "gateway",
                "providers",
                "get",
                &provider_id,
                "--workspace",
                &ws,
            ],
            Gw::ProviderGet,
        ),
    ] {
        let (server, sandbox) = setup_gateway();
        let out = run(&rust(), &sandbox, &args, &RunOptions::new());
        out.assert_success();
        let reqs = server.gw_requests(route);
        assert_eq!(reqs.len(), 1, "{args:?}");
        assert_eq!(reqs[0].query_value("workspace_id"), Some(ws.as_str()));
    }

    // Without --workspace, no workspace_id query parameter is added (backwards-compatible).
    {
        let (server, sandbox) = setup_gateway();
        let out = run(
            &rust(),
            &sandbox,
            &["gateway", "configs", "get", &config_id],
            &RunOptions::new(),
        );
        out.assert_success();
        let reqs = server.gw_requests(Gw::ConfigGet);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].query_value("workspace_id"), None);
    }

    // Writes with --workspace carry ?workspace_id=<uuid>.
    for (args, route) in [
        (
            vec![
                "gateway",
                "configs",
                "delete",
                &config_id,
                "--workspace",
                &ws,
                "--force",
            ],
            Gw::ConfigDelete,
        ),
        (
            vec![
                "gateway",
                "guardrails",
                "update",
                &guardrail_id,
                "--workspace",
                &ws,
                "--name",
                "renamed",
            ],
            Gw::GuardrailUpdate,
        ),
        (
            vec![
                "gateway",
                "guardrails",
                "delete",
                &guardrail_id,
                "--workspace",
                &ws,
                "--force",
            ],
            Gw::GuardrailDelete,
        ),
        (
            vec![
                "gateway",
                "providers",
                "update",
                &provider_id,
                "--workspace",
                &ws,
                "--name",
                "renamed",
            ],
            Gw::ProviderUpdate,
        ),
        (
            vec![
                "gateway",
                "providers",
                "delete",
                &provider_id,
                "--workspace",
                &ws,
                "--force",
            ],
            Gw::ProviderDelete,
        ),
    ] {
        let (server, sandbox) = setup_gateway();
        let out = run(&rust(), &sandbox, &args, &RunOptions::new());
        out.assert_success();
        let reqs = server.gw_requests(route);
        assert_eq!(reqs.len(), 1, "{args:?}");
        assert_eq!(reqs[0].query_value("workspace_id"), Some(ws.as_str()));
    }

    // Invalid --workspace is rejected locally before any HTTP call.
    {
        let (server, sandbox) = setup_gateway();
        let out = run(
            &rust(),
            &sandbox,
            &[
                "gateway",
                "guardrails",
                "get",
                &guardrail_id,
                "--workspace",
                "not-a-uuid",
            ],
            &RunOptions::new(),
        );
        out.assert_code(2);
        assert!(out.stderr.contains("Invalid workspaceId"), "{}", out.stderr);
        assert!(server.requests().is_empty());
    }
}

#[test]
fn redteam_workspace_flag_sends_header_on_reads_and_writes_and_masks_in_debug() {
    // Global flag placed either before or after the subcommand sends x-workspace-id.
    for args in [
        vec!["redteam", "--workspace", "ws-alpha", "list"],
        vec!["redteam", "list", "--workspace", "ws-alpha"],
    ] {
        let (server, sandbox) = setup_redteam();
        let out = run(&rust(), &sandbox, &args, &RunOptions::new());
        out.assert_success();
        let reqs: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|r| r.route == Route::RedTeam(Rt::ScanList))
            .collect();
        assert_eq!(reqs.len(), 1, "{args:?}");
        assert_eq!(reqs[0].header("x-workspace-id"), Some("ws-alpha"));
    }

    // Management plane write also inherits x-workspace-id via red_team_unauthenticated.
    {
        let (server, sandbox) = setup_redteam();
        let out = run(
            &rust(),
            &sandbox,
            &[
                "redteam",
                "prompt-sets",
                "create",
                "--name",
                "Scoped Set",
                "--workspace",
                "ws-beta",
            ],
            &RunOptions::new(),
        );
        out.assert_success();
        let reqs: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|r| r.route == Route::RedTeam(Rt::PromptSetCreate))
            .collect();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("ws-beta"));
    }

    // Without --workspace, no x-workspace-id header is sent.
    {
        let (server, sandbox) = setup_redteam();
        let out = run(&rust(), &sandbox, &["redteam", "list"], &RunOptions::new());
        out.assert_success();
        let reqs: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|r| r.route == Route::RedTeam(Rt::ScanList))
            .collect();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), None);
    }

    // Invalid --workspace is rejected locally with zero network requests.
    for bad in ["", "ws with spaces"] {
        let (server, sandbox) = setup_redteam();
        let out = run(
            &rust(),
            &sandbox,
            &["redteam", "list", "--workspace", bad],
            &RunOptions::new(),
        );
        out.assert_code(2);
        assert!(out.stderr.contains("Invalid --workspace"), "{}", out.stderr);
        assert!(server.requests().is_empty());
    }

    // Debug logs must mask x-workspace-id (it is not in the public header allowlist).
    {
        let (_server, sandbox) = setup_redteam();
        let state = debug_log::xdg_state_home(&sandbox).display().to_string();
        let out = run(
            &rust(),
            &sandbox,
            &[
                "--debug",
                "redteam",
                "targets",
                "list",
                "--workspace",
                "ws-secret-marker-42",
            ],
            &RunOptions::new().env("XDG_STATE_HOME", &state),
        );
        out.assert_success();
        let (log_path, _) = debug_log::only_log(&sandbox);
        let text = std::fs::read_to_string(&log_path).unwrap();
        assert!(
            !text.contains("ws-secret-marker-42"),
            "debug log leaked workspace header value:\n{text}"
        );
    }
}

#[test]
fn redteam_403_workspace_scope_refusals_emit_actionable_hints() {
    // Missing x-workspace-id header (no default workspace).
    // OAuth refreshes and replays a 403 once on reads, so push two 403 replies.
    {
        let (server, sandbox) = setup_redteam();
        let refusal = json!({
            "code": "missing_scope_header",
            "message": "x-workspace-id header is required"
        });
        server.push_once(Route::RedTeam(Rt::ScanList), Planned::json(403, &refusal));
        server.push_once(Route::RedTeam(Rt::ScanList), Planned::json(403, &refusal));
        let out = run(&rust(), &sandbox, &["redteam", "list"], &RunOptions::new());
        out.assert_code(1);
        assert!(
            out.stderr
                .contains("Workspace scope required: re-run with --workspace <id>"),
            "{}",
            out.stderr
        );
        assert!(
            out.stderr.contains("airs workspaces list"),
            "{}",
            out.stderr
        );
    }

    // Caller lacks IAM scope grant for the requested workspace.
    {
        let (server, sandbox) = setup_redteam();
        let refusal = json!({
            "code": "missing_scope_access",
            "message": "caller lacks access to workspace"
        });
        server.push_once(Route::RedTeam(Rt::TargetList), Planned::json(403, &refusal));
        server.push_once(Route::RedTeam(Rt::TargetList), Planned::json(403, &refusal));
        let out = run(
            &rust(),
            &sandbox,
            &["redteam", "targets", "list", "--workspace", "ws-denied"],
            &RunOptions::new(),
        );
        out.assert_code(1);
        assert!(
            out.stderr
                .contains("Workspace access denied: verify --workspace <id>"),
            "{}",
            out.stderr
        );
        assert!(out.stderr.contains("airs scopes list"), "{}", out.stderr);
    }
}
