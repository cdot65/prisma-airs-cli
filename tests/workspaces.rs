//! End-to-end tests for top-level `airs workspaces` (alias `workspace`, Workspace Service
//! primary + Gateway planes via `--plane`) and `airs scopes` (alias `scope`), plus the
//! backwards-compatible deprecated `airs gateway workspaces` / `airs gateway scopes` paths.

use airs_test_harness::fixtures::gateway as fx;
use airs_test_harness::{Cli, FixtureServer, Gw, Planned, Route, Run, RunOptions, Sandbox, run};
use serde_json::json;

const TSG: &str = "100";

fn rust() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

struct Fx {
    sandbox: Sandbox,
    server: FixtureServer,
}

impl Fx {
    fn new() -> Self {
        let server = FixtureServer::start();
        server.seed_gateway();
        let sandbox = Sandbox::new();
        let tenant = sandbox.add_fixture_tenant(&server, "dev", TSG);
        sandbox.register(&[&tenant], Some("dev"));
        Self { sandbox, server }
    }

    fn run(&self, args: &[&str]) -> Run {
        run(&rust(), &self.sandbox, args, &RunOptions::new())
    }

    fn routes(&self) -> Vec<Route> {
        self.server
            .requests()
            .into_iter()
            .map(|r| r.route)
            .filter(|r| *r != Route::Token)
            .collect()
    }
}

#[test]
fn workspaces_list_uses_workspace_service_without_tsg_header_and_supports_filters() {
    let f = Fx::new();
    let out = f.run(&["workspaces", "list", "--output", "json"]);
    out.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::WorkspaceServiceList)]);
    let reqs = f
        .server
        .requests_for(Route::Gateway(Gw::WorkspaceServiceList));
    assert_eq!(reqs.len(), 1);
    assert_eq!(
        reqs[0].header("x-tsg-id"),
        None,
        "Workspace Service must not send x-tsg-id"
    );
    let rows = out.json();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["id"], fx::uuid(1));
    assert_eq!(rows[0]["name"], "Main A");
    assert_eq!(rows[0]["scopeName"], "main_airs_workspace_1852583913");
    assert!(rows[0].get("slug").is_none());

    // Table and pretty render cleanly without a Slug column.
    let table = f.run(&["workspace", "ls", "--output", "table"]);
    table.assert_success();
    assert!(table.stdout.contains("Name"));
    assert!(!table.stdout.contains("Slug"));
    assert!(table.stdout.contains("Production"));

    let pretty = f.run(&["workspaces", "list"]);
    pretty.assert_success();
    assert!(pretty.stdout.contains("Workspaces:"));
    assert!(!pretty.stdout.contains("undefined"));

    // Filters: --name, --exact-name, --limit, --offset.
    f.server.clear_requests();
    let filtered = f.run(&[
        "workspaces",
        "list",
        "--exact-name",
        "Production",
        "--limit",
        "10",
        "--offset",
        "0",
        "--output",
        "json",
    ]);
    filtered.assert_success();
    assert_eq!(filtered.json().as_array().unwrap().len(), 1);
    assert_eq!(filtered.json()[0]["id"], fx::uuid(2));

    // Paging status note when total_count > returned rows.
    let paged = f.run(&["workspaces", "list", "--limit", "1", "--output", "json"]);
    paged.assert_success();
    assert_eq!(paged.json().as_array().unwrap().len(), 1);
    assert!(
        paged.stderr.contains("Showing 1 of 2 workspaces"),
        "{}",
        paged.stderr
    );
}

#[test]
fn workspaces_get_supports_uuid_exact_name_and_gateway_planes() {
    let f = Fx::new();
    // By UUID via Workspace Service.
    let by_id = f.run(&["workspaces", "get", &fx::uuid(1), "--output", "json"]);
    by_id.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::WorkspaceServiceGet)]);
    assert_eq!(by_id.json()["name"], "Main A");
    assert_eq!(by_id.json()["updatedAt"], "2026-10-01T00:00:00Z");

    // By exact name via Workspace Service list lookup.
    f.server.clear_requests();
    let by_name = f.run(&["workspace", "get", "Production", "--output", "json"]);
    by_name.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::WorkspaceServiceList)]);
    assert_eq!(by_name.json()["id"], fx::uuid(2));

    // Pretty output omits Slug row when absent.
    let pretty = f.run(&["workspaces", "get", &fx::uuid(2)]);
    pretty.assert_success();
    assert!(!pretty.stdout.contains("Slug"));
    assert!(pretty.stdout.contains("Production"));

    // Gateway admin plane via --plane admin returns Gateway settings blocks.
    f.server.clear_requests();
    let admin = f.run(&[
        "workspaces",
        "get",
        "ws-produc-985697",
        "--plane",
        "admin",
        "--output",
        "json",
    ]);
    admin.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::AdminWorkspaceGet)]);
    assert_eq!(admin.json()["slug"], "ws-produc-985697");
}

#[test]
fn workspaces_create_runs_three_step_iam_scope_workspace_service_and_bind() {
    let f = Fx::new();
    let out = f.run(&[
        "workspaces",
        "create",
        "--name",
        "Analytics",
        "--description",
        "Analytics team workspace",
        "--scope-name",
        "ws_analytics_123456",
        "--output",
        "json",
    ]);
    out.assert_success();
    // Step 1: POST /iam/scopes (with x-tsg-id)
    // Step 2: POST /airs/workspace/v1/workspaces (without x-tsg-id)
    // Step 3: GET /iam/scopes/<name> + PUT /iam/scopes/<name> (binding workspace id)
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeCreate),
            Route::Gateway(Gw::WorkspaceServiceCreate),
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::ScopeUpdate),
        ]
    );
    let created = out.json();
    let new_id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(created["name"], "Analytics");
    assert_eq!(created["scopeName"], "ws_analytics_123456");
    assert_eq!(created["status"], "pending");
    assert!(out.stderr.contains("Workspace created:"), "{}", out.stderr);
    assert!(
        out.stderr.contains("Provisioning status: pending"),
        "{}",
        out.stderr
    );

    // Verify IAM scope now binds the created workspace id.
    let scope = f.run(&["scopes", "get", "ws_analytics_123456", "--output", "json"]);
    scope.assert_success();
    assert_eq!(
        scope.json()["resources"][0]["resourceType"],
        "airs_workspace"
    );
    assert_eq!(scope.json()["resources"][0]["resourceId"], new_id);
}

#[test]
fn workspaces_create_rolls_back_iam_scope_when_workspace_service_rejects() {
    let f = Fx::new();
    f.server.push_once(
        Route::Gateway(Gw::WorkspaceServiceCreate),
        Planned::json(400, &json!({"message": "duplicate workspace name"})),
    );
    let out = f.run(&[
        "workspaces",
        "create",
        "--name",
        "Analytics",
        "--scope-name",
        "ws_analytics_rollback",
    ]);
    assert_eq!(out.code, 1);
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeCreate),
            Route::Gateway(Gw::WorkspaceServiceCreate),
            Route::Gateway(Gw::ScopeDelete),
        ]
    );
    assert!(
        out.stderr
            .contains("IAM scope ws_analytics_rollback was deleted again"),
        "{}",
        out.stderr
    );
}

#[test]
fn workspaces_create_existing_scope_and_gateway_admin_settings() {
    let f = Fx::new();
    // --existing-scope skips Step 1.
    let out = f.run(&[
        "workspaces",
        "create",
        "--name",
        "Orphan Reuse",
        "--existing-scope",
        "--scope-name",
        "ws_orphan_zzzzzz",
        "--output",
        "json",
    ]);
    out.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::WorkspaceServiceCreate),
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::ScopeUpdate),
        ]
    );

    // Gateway-specific flags (--users, --defaults) route to Gateway admin plane.
    f.server.clear_requests();
    let gw = f.run(&[
        "workspaces",
        "create",
        "--name",
        "Gateway Team",
        "--scope-name",
        "ws_gatewayteam_111111",
        "--users",
        "alice@example.test",
        "--defaults",
        "{}",
        "--output",
        "json",
    ]);
    gw.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeCreate),
            Route::Gateway(Gw::WorkspaceCreate),
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::ScopeUpdate),
            Route::Gateway(Gw::AdminWorkspaceGet),
        ]
    );
}

#[test]
fn workspaces_update_preserves_omitted_fields_and_clears_description() {
    let f = Fx::new();
    // Updating only --name preserves existing description ("Default tenant workspace").
    let out = f.run(&[
        "workspaces",
        "update",
        &fx::uuid(1),
        "--name",
        "Main Renamed",
        "--output",
        "json",
    ]);
    out.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::WorkspaceServiceGet),
            Route::Gateway(Gw::WorkspaceServiceUpdate),
        ]
    );
    assert_eq!(out.json()["name"], "Main Renamed");
    assert_eq!(out.json()["description"], "Default tenant workspace");

    // --clear-description sets description to null while keeping the updated name.
    f.server.clear_requests();
    let cleared = f.run(&[
        "workspaces",
        "update",
        "Main Renamed",
        "--clear-description",
        "--output",
        "json",
    ]);
    cleared.assert_success();
    assert_eq!(cleared.json()["name"], "Main Renamed");
    assert!(cleared.json()["description"].is_null());
}

#[test]
fn workspaces_archive_and_top_level_scopes_work() {
    let f = Fx::new();
    let archived = f.run(&["workspaces", "archive", "ws-produc-985697", "--force"]);
    archived.assert_success();
    assert!(archived.stderr.contains("Workspace archived:"));

    f.server.clear_requests();
    let scopes = f.run(&["scopes", "list", "--output", "json"]);
    scopes.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::ScopeList)]);
    assert_eq!(scopes.json().as_array().unwrap().len(), 3);

    let created = f.run(&[
        "scope",
        "create",
        "--name",
        "ws_top_scope_123",
        "--output",
        "json",
    ]);
    created.assert_success();
    assert_eq!(created.json()["name"], "ws_top_scope_123");

    // Bind by workspace display name -> resolves UUID and binds airs_workspace:<uuid>.
    f.server.clear_requests();
    let bound = f.run(&[
        "scopes",
        "bind",
        "ws_top_scope_123",
        "--workspace",
        "Main A",
        "--output",
        "json",
    ]);
    bound.assert_success();
    assert_eq!(
        bound.json()["resources"],
        json!([{"resourceType": "airs_workspace", "resourceId": fx::uuid(1)}])
    );
    let put = f.server.gw_requests(Gw::ScopeUpdate);
    assert_eq!(put.len(), 1);
    assert_eq!(
        put[0].body_json().unwrap()["resources"],
        json!([{"resource_type": "airs_workspace", "resource_id": fx::uuid(1)}])
    );

    // Unbind directly by UUID (no admin-plane list required) removes the binding.
    f.server.clear_requests();
    let unbound = f.run(&[
        "scopes",
        "unbind",
        "ws_top_scope_123",
        "--workspace",
        &fx::uuid(1),
        "--output",
        "json",
    ]);
    unbound.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::ScopeUpdate),
            Route::Gateway(Gw::ScopeGet),
        ]
    );
    assert_eq!(unbound.json()["resources"], json!([]));
}

#[test]
fn legacy_gateway_workspaces_and_scopes_emit_deprecation_warning() {
    let f = Fx::new();
    let ws = f.run(&["gateway", "workspaces", "list", "--output", "json"]);
    ws.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::DataWorkspaces)]);
    assert!(
        ws.stderr
            .contains("'airs gateway workspaces' is deprecated — use 'airs workspaces'"),
        "{}",
        ws.stderr
    );

    let quiet = f.run(&[
        "--quiet",
        "gateway",
        "workspaces",
        "list",
        "--output",
        "json",
    ]);
    quiet.assert_success();
    assert!(
        quiet
            .stderr
            .contains("'airs gateway workspaces' is deprecated — use 'airs workspaces'"),
        "warnings survive --quiet: {}",
        quiet.stderr
    );
    assert!(
        !quiet.stderr.contains("Data-plane list shows only"),
        "--quiet suppresses status notes: {}",
        quiet.stderr
    );

    let sc = f.run(&["gateway", "scopes", "list", "--output", "json"]);
    sc.assert_success();
    assert!(
        sc.stderr
            .contains("'airs gateway scopes' is deprecated — use 'airs scopes'"),
        "{}",
        sc.stderr
    );
}
