//! Integration tests for workspace scoping across:
//! - AI Gateway control-plane resources (`AIGatewayClient::with_workspace(uuid)`)
//! - Red Team data/management/broker planes (`RedTeamClient::with_workspace(id)`)
//! - Red Team & Runtime 403 `WorkspaceScopeError` actionable operator hints
//! - AIRS Runtime management (`ManagementClient::with_workspace(id)` & `workspace_default` in `scm-sdk 0.5.0`)

use airs_test_harness::fixtures::{self, gateway as gw_fx};
use airs_test_harness::{
    Cli, Collection, Dl, FixtureServer, Gw, Planned, Route, Rt, RunOptions, Rx, Sandbox, debug_log,
    run,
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

fn setup_runtime() -> (FixtureServer, Sandbox) {
    let server = FixtureServer::start();
    server.set_profiles(
        TSG,
        vec![
            fixtures::profile(1, "Alpha", 1),
            fixtures::profile(2, "Beta", 1),
            fixtures::profile(3, "Gamma", 1),
        ],
    );
    server.set_topics(
        TSG,
        vec![
            fixtures::topic(1, "Finance", 1, "Financial advice"),
            fixtures::topic(2, "Medical", 1, "Medical advice"),
        ],
    );
    server.seed_runtime();
    server.seed_dlp();
    let sandbox = Sandbox::new();
    sandbox.single_tenant(&server, "prod", TSG);
    (server, sandbox)
}

#[test]
fn runtime_scoped_commands_default_to_workspace_default() {
    // Profiles list, get, create.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &["runtime", "profiles", "list", "--output", "json"],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Profiles);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
    }
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &["runtime", "profiles", "get", "Alpha", "--output", "json"],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Profiles);
        assert!(!reqs.is_empty());
        assert!(
            reqs.iter()
                .all(|r| r.header("x-workspace-id") == Some("workspace_default"))
        );
    }
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "profiles",
                "create",
                "--name",
                "ScopedDefault",
                "--prompt-injection",
                "block",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::ProfileCreate);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
    }

    // Topics list, get, create.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &["runtime", "topics", "list", "--output", "json"],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Topics);
        assert!(!reqs.is_empty());
        assert!(
            reqs.iter()
                .all(|r| r.header("x-workspace-id") == Some("workspace_default"))
        );
    }
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "topics",
                "create",
                "--name",
                "NewTopic",
                "--description",
                "Desc",
                "--examples",
                "example one",
                "example two",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let creates = server.requests_for(Route::TopicCreate);
        assert_eq!(creates.len(), 1);
        assert_eq!(
            creates[0].header("x-workspace-id"),
            Some("workspace_default")
        );
    }

    // API keys list, create, regenerate, delete.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &["runtime", "api-keys", "list", "--output", "json"],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::ApiKeys));
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
    }
    {
        let (server, sandbox) = setup_runtime();
        let cfg = sandbox.write_file(
            "tmp/apikey.json",
            json!({
                "api_key_name": "new-key",
                "cust_app": "chatbot",
                "revoked": false,
                "rotation_time_interval": 30,
                "rotation_time_unit": "days",
                "created_by": "ops@example.test",
                "auth_code": "AUTH-1"
            })
            .to_string()
            .as_bytes(),
            0o600,
        );
        let key_out = sandbox.tmp().join("created-key.txt");
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "api-keys",
                "create",
                "--config",
                cfg.to_str().unwrap(),
                "--key-file",
                key_out.to_str().unwrap(),
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::ApiKeyCreate));
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
    }
    {
        let (server, sandbox) = setup_runtime();
        let key_out = sandbox.tmp().join("rotated-key.txt");
        let mut existing_id = String::new();
        server.runtime(|d| {
            existing_id = d.api_keys[0]["api_key_id"].as_str().unwrap().to_owned();
        });
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "api-keys",
                "regenerate",
                &existing_id,
                "--interval",
                "30",
                "--unit",
                "days",
                "--key-file",
                key_out.to_str().unwrap(),
                "--force",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::ApiKeyRegenerate));
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
    }
    {
        let (server, sandbox) = setup_runtime();
        let mut existing_name = String::new();
        server.runtime(|d| {
            existing_name = d.api_keys[0]["api_key_name"].as_str().unwrap().to_owned();
        });
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "api-keys",
                "delete",
                &existing_name,
                "--updated-by",
                "ops@example.test",
                "--force",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::ApiKeyDelete));
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
    }

    // Customer apps list, get, update, delete.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &["runtime", "customer-apps", "list", "--output", "json"],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::CustomerApps));
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));

        let mut app_name = String::new();
        server.runtime(|d| {
            app_name = d.customer_apps[0]["app_name"].as_str().unwrap().to_owned();
        });
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "customer-apps",
                "get",
                &app_name,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let get_reqs = server.requests_for(Route::Runtime(Rx::CustomerApp));
        assert_eq!(get_reqs.len(), 1);
        assert_eq!(
            get_reqs[0].header("x-workspace-id"),
            Some("workspace_default")
        );

        let mut app_id = String::new();
        server.runtime(|d| {
            app_id = d.customer_apps[0]["customer_appId"]
                .as_str()
                .unwrap()
                .to_owned();
        });
        let app_cfg = sandbox.write_file(
            "tmp/app-update.json",
            json!({
                "app_name": app_name,
                "cloud_provider": "aws",
                "environment": "prod"
            })
            .to_string()
            .as_bytes(),
            0o600,
        );
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "customer-apps",
                "update",
                &app_id,
                "--config",
                app_cfg.to_str().unwrap(),
                "--force",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let upd_reqs = server.requests_for(Route::Runtime(Rx::CustomerAppUpdate));
        assert_eq!(upd_reqs.len(), 1);
        assert_eq!(
            upd_reqs[0].header("x-workspace-id"),
            Some("workspace_default")
        );

        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "customer-apps",
                "delete",
                &app_name,
                "--updated-by",
                "ops@example.test",
                "--force",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let del_reqs = server.requests_for(Route::Runtime(Rx::CustomerAppDelete));
        assert_eq!(del_reqs.len(), 1);
        assert_eq!(
            del_reqs[0].header("x-workspace-id"),
            Some("workspace_default")
        );
    }

    // Exception patterns create.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "exception-patterns",
                "create",
                "--label",
                "Default WS",
                "--pattern",
                "SAFE-1",
                "--match-type",
                "exact",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Runtime(Rx::ExceptionPatternCreate));
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some("workspace_default"));
    }

    // Live Signal Brief report sends workspace_default on profiles & customer-apps and omits it on dashboard.
    {
        let (server, sandbox) = setup_runtime();
        let report_out = sandbox.tmp().join("brief-default.html");
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "report",
                "--interval",
                "24",
                "--unit",
                "hours",
                "--output-file",
                report_out.to_str().unwrap(),
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let profiles = server.requests_for(Route::Profiles);
        assert!(!profiles.is_empty());
        assert!(
            profiles
                .iter()
                .all(|r| r.header("x-workspace-id") == Some("workspace_default"))
        );
        let apps = server.requests_for(Route::Runtime(Rx::CustomerApps));
        assert!(!apps.is_empty());
        assert!(
            apps.iter()
                .all(|r| r.header("x-workspace-id") == Some("workspace_default"))
        );
        let dash = server.requests_for(Route::Runtime(Rx::SessionsOverview));
        assert!(!dash.is_empty());
        assert!(dash.iter().all(|r| r.header("x-workspace-id").is_none()));
    }
}

#[test]
fn runtime_workspace_flag_propagates_across_placements_pagination_and_composite_commands() {
    const WS: &str = "ws_example_abc123";

    // Accepted on runtime group, subgroup, and leaf.
    for args in [
        vec!["runtime", "--workspace", WS, "profiles", "list"],
        vec!["runtime", "profiles", "--workspace", WS, "list"],
        vec!["runtime", "profiles", "list", "--workspace", WS],
    ] {
        let (server, sandbox) = setup_runtime();
        run(&rust(), &sandbox, &args, &RunOptions::new()).assert_success();
        let reqs = server.requests_for(Route::Profiles);
        assert_eq!(reqs.len(), 1, "{args:?}");
        assert_eq!(reqs[0].header("x-workspace-id"), Some(WS), "{args:?}");
    }

    // Paginated --all walk sends x-workspace-id on every page.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "profiles",
                "list",
                "--all",
                "--limit",
                "1",
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Profiles);
        assert!(
            reqs.len() >= 3,
            "expected multi-page walk, got {}",
            reqs.len()
        );
        assert!(
            reqs.iter().all(|r| r.header("x-workspace-id") == Some(WS)),
            "every page must carry x-workspace-id"
        );
    }

    // Paginated api-keys --all walk + create + regenerate send x-workspace-id.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "api-keys",
                "list",
                "--all",
                "--limit",
                "1",
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let list_reqs = server.requests_for(Route::Runtime(Rx::ApiKeys));
        assert!(list_reqs.len() >= 2);
        assert!(
            list_reqs
                .iter()
                .all(|r| r.header("x-workspace-id") == Some(WS))
        );

        let cfg = sandbox.write_file(
            "tmp/apikey-scoped.json",
            json!({
                "api_key_name": "scoped-key",
                "cust_app": "chatbot",
                "revoked": false,
                "rotation_time_interval": 30,
                "rotation_time_unit": "days",
                "created_by": "ops@example.test",
                "auth_code": "AUTH-2"
            })
            .to_string()
            .as_bytes(),
            0o600,
        );
        let key_out = sandbox.tmp().join("scoped-key.txt");
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "api-keys",
                "create",
                "--config",
                cfg.to_str().unwrap(),
                "--key-file",
                key_out.to_str().unwrap(),
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let create_reqs = server.requests_for(Route::Runtime(Rx::ApiKeyCreate));
        assert_eq!(create_reqs.len(), 1);
        assert_eq!(create_reqs[0].header("x-workspace-id"), Some(WS));

        let mut existing_id = String::new();
        server.runtime(|d| {
            existing_id = d.api_keys[0]["api_key_id"].as_str().unwrap().to_owned();
        });
        let regen_out = sandbox.tmp().join("scoped-regen.txt");
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "api-keys",
                "regenerate",
                &existing_id,
                "--interval",
                "30",
                "--unit",
                "days",
                "--key-file",
                regen_out.to_str().unwrap(),
                "--force",
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let regen_reqs = server.requests_for(Route::Runtime(Rx::ApiKeyRegenerate));
        assert_eq!(regen_reqs.len(), 1);
        assert_eq!(regen_reqs[0].header("x-workspace-id"), Some(WS));
    }

    // Composite commands: topics apply & topics revert share one scoped ManagementClient across TopicsClient and ProfilesClient.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "topics",
                "apply",
                "--profile",
                "Alpha",
                "--name",
                "Finance",
                "--intent",
                "block",
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        for route in [Route::Topics, Route::Profiles, Route::ProfileUpdate] {
            let reqs = server.requests_for(route);
            assert!(!reqs.is_empty(), "expected {route:?} during topics apply");
            assert!(
                reqs.iter().all(|r| r.header("x-workspace-id") == Some(WS)),
                "expected {WS} on {route:?}"
            );
        }

        server.clear_requests();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "topics",
                "revert",
                "--profile",
                "Alpha",
                "--name",
                "Finance",
                "--force",
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        for route in [
            Route::Topics,
            Route::Profiles,
            Route::ProfileUpdate,
            Route::TopicDelete,
        ] {
            let reqs = server.requests_for(route);
            assert!(!reqs.is_empty(), "expected {route:?} during topics revert");
            assert!(
                reqs.iter().all(|r| r.header("x-workspace-id") == Some(WS)),
                "expected {WS} on {route:?}"
            );
        }
    }

    // Composite commands: profiles backup & dry-run restore propagate --workspace.
    {
        let (server, sandbox) = setup_runtime();
        let backup_file = sandbox.tmp().join("scoped-backup.json");
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "profiles",
                "backup",
                "--all",
                "--output-file",
                backup_file.to_str().unwrap(),
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let backup_profiles = server.requests_for(Route::Profiles);
        assert!(!backup_profiles.is_empty());
        assert!(
            backup_profiles
                .iter()
                .all(|r| r.header("x-workspace-id") == Some(WS))
        );

        server.clear_requests();
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "profiles",
                "restore",
                backup_file.to_str().unwrap(),
                "--dry-run",
                "--on-conflict",
                "verify",
                "--workspace",
                WS,
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        let restore_profiles = server.requests_for(Route::Profiles);
        assert!(!restore_profiles.is_empty());
        assert!(
            restore_profiles
                .iter()
                .all(|r| r.header("x-workspace-id") == Some(WS))
        );
    }

    // Live runtime report propagates --workspace to profiles & customer-apps, never to dashboard.
    {
        let (server, sandbox) = setup_runtime();
        let report_out = sandbox.tmp().join("brief-scoped.html");
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "report",
                "--workspace",
                WS,
                "--interval",
                "24",
                "--unit",
                "hours",
                "--output-file",
                report_out.to_str().unwrap(),
            ],
            &RunOptions::new(),
        )
        .assert_success();
        assert!(
            server
                .requests_for(Route::Profiles)
                .iter()
                .all(|r| r.header("x-workspace-id") == Some(WS))
        );
        assert!(
            server
                .requests_for(Route::Runtime(Rx::CustomerApps))
                .iter()
                .all(|r| r.header("x-workspace-id") == Some(WS))
        );
        assert!(
            server
                .requests_for(Route::Runtime(Rx::SessionsOverview))
                .iter()
                .all(|r| r.header("x-workspace-id").is_none())
        );
    }

    // Debug logs mask x-workspace-id on runtime management requests.
    {
        let (_server, sandbox) = setup_runtime();
        let state = debug_log::xdg_state_home(&sandbox).display().to_string();
        run(
            &rust(),
            &sandbox,
            &[
                "--debug",
                "runtime",
                "profiles",
                "list",
                "--workspace",
                "ws-runtime-secret-marker-99",
            ],
            &RunOptions::new().env("XDG_STATE_HOME", &state),
        )
        .assert_success();
        let (log_path, records) = debug_log::only_log(&sandbox);
        let text = std::fs::read_to_string(&log_path).unwrap();
        assert!(
            !text.contains("ws-runtime-secret-marker-99"),
            "debug log leaked runtime workspace header value:\n{text}"
        );
        let page = records
            .iter()
            .find(|r| r["operation"] == "airs.management.profiles.list")
            .expect("profiles.list record");
        assert_eq!(page["request"]["headers"]["x-workspace-id"], "***");
    }

    // 403 workspace refusal on runtime management prints actionable hint.
    {
        let (server, sandbox) = setup_runtime();
        let refusal = json!({
            "code": "missing_scope_access",
            "message": "caller lacks access to workspace"
        });
        server.push_once(Route::Profiles, Planned::json(403, &refusal));
        server.push_once(Route::Profiles, Planned::json(403, &refusal));
        let out = run(
            &rust(),
            &sandbox,
            &["runtime", "profiles", "list", "--workspace", "ws-denied"],
            &RunOptions::new(),
        );
        out.assert_code(1);
        assert!(
            out.stderr
                .contains("Workspace access denied: verify --workspace <id>"),
            "{}",
            out.stderr
        );
    }
}

#[test]
fn runtime_invalid_and_duplicate_workspace_flags_fail_locally_with_exit_2() {
    let too_long = "w".repeat(257);
    let max_valid = "w".repeat(256);

    for bad in [
        "",
        "ws with space",
        "ws\ttab",
        "ws\nnewline",
        "ws\x1fctrl",
        too_long.as_str(),
    ] {
        let (server, sandbox) = setup_runtime();
        let out = run(
            &rust(),
            &sandbox,
            &["runtime", "profiles", "list", "--workspace", bad],
            &RunOptions::new(),
        );
        out.assert_code(2);
        assert!(out.stderr.contains("Invalid --workspace"), "{}", out.stderr);
        assert!(
            server.requests().is_empty(),
            "invalid workspace {bad:?} must fail before any HTTP call"
        );
    }

    // Duplicate --workspace across parent/group/leaf positions fails locally.
    for args in [
        vec![
            "runtime",
            "--workspace",
            "ws_a",
            "profiles",
            "list",
            "--workspace",
            "ws_b",
        ],
        vec![
            "runtime",
            "profiles",
            "--workspace",
            "ws_a",
            "list",
            "--workspace",
            "ws_b",
        ],
        vec![
            "runtime",
            "--workspace",
            "ws_a",
            "api-keys",
            "--workspace",
            "ws_b",
            "list",
        ],
    ] {
        let (server, sandbox) = setup_runtime();
        let out = run(&rust(), &sandbox, &args, &RunOptions::new());
        out.assert_code(2);
        assert!(
            out.stderr
                .contains("--workspace cannot be specified more than once"),
            "{args:?}: {}",
            out.stderr
        );
        assert!(server.requests().is_empty(), "{args:?}");
    }

    // Boundary-valid 256-byte printable ASCII token succeeds.
    {
        let (server, sandbox) = setup_runtime();
        run(
            &rust(),
            &sandbox,
            &["runtime", "profiles", "list", "--workspace", &max_valid],
            &RunOptions::new(),
        )
        .assert_success();
        let reqs = server.requests_for(Route::Profiles);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].header("x-workspace-id"), Some(max_valid.as_str()));
    }
}

#[test]
fn runtime_unscoped_commands_reject_workspace_and_never_emit_header() {
    // Reject --workspace both on the leaf/group and on `runtime --workspace ...` with exit 2 and 0 requests.
    let rejected: &[&[&str]] = &[
        &[
            "runtime",
            "dashboard",
            "applications",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "dashboard",
            "applications",
        ],
        &["runtime", "sessions", "list", "--workspace", "ws_x"],
        &["runtime", "--workspace", "ws_x", "sessions", "list"],
        &[
            "runtime",
            "deployment-profiles",
            "list",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "deployment-profiles",
            "list",
        ],
        &["runtime", "dlp", "patterns", "list", "--workspace", "ws_x"],
        &["runtime", "--workspace", "ws_x", "dlp", "patterns", "list"],
        &[
            "runtime",
            "scan",
            "--profile",
            "p",
            "--workspace",
            "ws_x",
            "hi",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "scan",
            "--profile",
            "p",
            "hi",
        ],
        &[
            "runtime",
            "bulk-scan",
            "--profile",
            "p",
            "--file",
            "p.txt",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "bulk-scan",
            "--profile",
            "p",
            "--file",
            "p.txt",
        ],
        &[
            "runtime",
            "resume-poll",
            "s.bulk-scan.json",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "resume-poll",
            "s.bulk-scan.json",
        ],
        &[
            "runtime",
            "scan-logs",
            "query",
            "--interval",
            "1",
            "--unit",
            "hours",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "scan-logs",
            "query",
            "--interval",
            "1",
            "--unit",
            "hours",
        ],
        &[
            "runtime",
            "scan-logs",
            "results",
            "--scan-id",
            "00000000-0000-4000-8000-0000000000b2",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "scan-logs",
            "results",
            "--scan-id",
            "00000000-0000-4000-8000-0000000000b2",
        ],
        &[
            "runtime",
            "scan-logs",
            "reports",
            "--report-id",
            "report-1",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "scan-logs",
            "reports",
            "--report-id",
            "report-1",
        ],
        &[
            "runtime",
            "customer-apps",
            "consumption",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "customer-apps",
            "--workspace",
            "ws_x",
            "consumption",
        ],
        &[
            "runtime",
            "--workspace",
            "ws_x",
            "customer-apps",
            "consumption",
        ],
        &[
            "runtime",
            "topics",
            "eval",
            "--profile",
            "p",
            "--prompts",
            "e.csv",
            "--workspace",
            "ws_x",
        ],
        &[
            "runtime",
            "topics",
            "--workspace",
            "ws_x",
            "eval",
            "--profile",
            "p",
            "--prompts",
            "e.csv",
        ],
        &["runtime", "topics", "sample", "--workspace", "ws_x"],
        &["runtime", "topics", "--workspace", "ws_x", "sample"],
        &[
            "runtime",
            "report",
            "--from-evidence",
            "ev.json",
            "--workspace",
            "ws_x",
        ],
        &["runtime", "report", "--mcp", "conn", "--workspace", "ws_x"],
    ];

    for args in rejected {
        let (server, sandbox) = setup_runtime();
        let out = run(&rust(), &sandbox, args, &RunOptions::new());
        out.assert_code(2);
        assert!(
            server.requests().is_empty(),
            "unscoped command {args:?} sent HTTP requests on --workspace refusal"
        );
    }

    // Running unscoped commands normally never sends x-workspace-id on any request.
    let unscoped_runs: &[(&[&str], Route)] = &[
        (
            &["runtime", "dashboard", "applications", "--output", "json"],
            Route::Runtime(Rx::AppsOverview),
        ),
        (
            &["runtime", "sessions", "list", "--output", "json"],
            Route::Runtime(Rx::SessionsOverview),
        ),
        (
            &["runtime", "deployment-profiles", "list", "--output", "json"],
            Route::Runtime(Rx::DeploymentProfiles),
        ),
        (
            &["runtime", "dlp", "patterns", "list", "--output", "json"],
            Route::Dlp(Dl::List(Collection::Patterns)),
        ),
        (
            &[
                "runtime",
                "scan",
                "--profile",
                "Alpha",
                "--output",
                "json",
                "--",
                "hello",
            ],
            Route::ScanSync,
        ),
        (
            &[
                "runtime",
                "customer-apps",
                "consumption",
                "--output",
                "json",
            ],
            Route::Runtime(Rx::AppsOverview),
        ),
    ];

    for &(args, route) in unscoped_runs {
        let (server, sandbox) = setup_runtime();
        run(&rust(), &sandbox, args, &RunOptions::new()).assert_success();
        let reqs = server.requests_for(route);
        assert!(!reqs.is_empty(), "expected {route:?} for {args:?}");
        assert!(
            server
                .requests()
                .iter()
                .all(|r| r.header("x-workspace-id").is_none()),
            "unscoped command {args:?} emitted x-workspace-id"
        );
    }

    // scan-logs query uses tenant-scoped dashboard sessions (never ScanLogsClient) and emits no x-workspace-id.
    {
        let (server, sandbox) = setup_runtime();
        server.runtime(|d| d.sessions.clear());
        run(
            &rust(),
            &sandbox,
            &[
                "runtime",
                "scan-logs",
                "query",
                "--interval",
                "24",
                "--unit",
                "hours",
                "--output",
                "json",
            ],
            &RunOptions::new(),
        )
        .assert_success();
        assert!(
            !server
                .requests_for(Route::Runtime(Rx::SessionsOverview))
                .is_empty()
        );
        assert!(server.requests_for(Route::Runtime(Rx::ScanLogs)).is_empty());
        assert!(
            server
                .requests()
                .iter()
                .all(|r| r.header("x-workspace-id").is_none()),
            "scan-logs query must never emit x-workspace-id"
        );
    }
}
