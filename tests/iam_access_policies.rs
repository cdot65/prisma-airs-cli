//! End-to-end tests for IAM access policy commands under `airs scopes`:
//! - `airs scopes assign <name> --principal <principal> --role <role>`
//! - `airs scopes access-policies` (alias `policies`): `list|ls`, `get`, `create`, `delete|rm`

use airs_test_harness::fixtures::gateway as fx;
use airs_test_harness::{
    Cli, FixtureServer, Gw, Planned, Route, Run, RunOptions, Sandbox, run, spawn_pty,
};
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

    fn bare() -> Self {
        Self {
            sandbox: Sandbox::new(),
            server: FixtureServer::start(),
        }
    }

    fn run(&self, args: &[&str]) -> Run {
        let out = run(&rust(), &self.sandbox, args, &RunOptions::new());
        self.server.assert_no_unknown_routes();
        out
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
fn scopes_help_lists_assign_and_access_policies_without_affecting_deprecated_gateway_scopes() {
    let f = Fx::bare();
    let top = f.run(&["scopes", "--help"]);
    top.assert_success();
    assert!(top.stdout.contains("access-policies"), "{}", top.stdout);
    assert!(top.stdout.contains("assign"), "{}", top.stdout);
    assert!(top.stdout.contains("[aliases: policies]"), "{}", top.stdout);

    let group_help = f.run(&["scopes", "access-policies"]);
    group_help.assert_code(2);
    assert!(
        group_help
            .stderr
            .contains("Usage: airs scopes access-policies"),
        "{}",
        group_help.stderr
    );

    let alias_help = f.run(&["scope", "policies", "--help"]);
    alias_help.assert_success();
    for sub in ["create", "delete", "get", "list"] {
        assert!(alias_help.stdout.contains(sub), "{}", alias_help.stdout);
    }

    // Legacy deprecated `airs gateway scopes` stays frozen at its original five subcommands.
    let legacy = f.run(&["gateway", "scopes", "--help"]);
    legacy.assert_success();
    assert!(!legacy.stdout.contains("access-policies"));
    assert!(!legacy.stdout.contains("assign"));
}

#[test]
fn scopes_assign_posts_scope_prn_and_supports_all_output_formats() {
    let f = Fx::new();
    let out = f.run(&[
        "scopes",
        "assign",
        "ws_production_bx7qw0",
        "--principal",
        "bob@example.test",
        "--role",
        "superuser",
        "--output",
        "json",
    ]);
    out.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::AccessPolicyCreate)]);
    let reqs = f.server.gw_requests(Gw::AccessPolicyCreate);
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].header("x-tsg-id"), Some(TSG));
    assert_eq!(
        reqs[0].body_json().unwrap(),
        json!({
            "principal": "bob@example.test",
            "role": "superuser",
            "resource": "prn:100::::ws_production_bx7qw0",
        })
    );
    let created = out.json();
    assert_eq!(created["principal"], "bob@example.test");
    assert_eq!(created["role"], "superuser");
    assert_eq!(created["resource"], "prn:100::::ws_production_bx7qw0");
    assert_eq!(created["principalType"], "user");
    assert_eq!(created["principalDisplayName"], "Fixture User");
    assert!(
        out.stderr.contains("IAM access policy created:"),
        "{}",
        out.stderr
    );
    assert!(
        !out.stderr.contains("deprecated"),
        "top-level scopes assign must not warn: {}",
        out.stderr
    );

    // Table and pretty rendering on a second role assignment for the same scope.
    let ro = f.run(&[
        "scope",
        "assign",
        "ws_production_bx7qw0",
        "--principal",
        "bob@example.test",
        "--role",
        "view_only_admin",
        "--output",
        "table",
    ]);
    ro.assert_success();
    assert!(ro.stdout.contains("bob@example.test"), "{}", ro.stdout);
    assert!(ro.stdout.contains("view_only_admin"), "{}", ro.stdout);

    let pretty = f.run(&[
        "scopes",
        "assign",
        "ws_orphan_zzzzzz",
        "--principal",
        "carol@example.test",
        "--role",
        "view_only_admin",
    ]);
    pretty.assert_success();
    assert!(
        pretty.stdout.contains("IAM Access Policy:"),
        "{}",
        pretty.stdout
    );
    assert!(
        pretty.stdout.contains("carol@example.test"),
        "{}",
        pretty.stdout
    );
    assert!(
        pretty.stdout.contains("prn:100::::ws_orphan_zzzzzz"),
        "{}",
        pretty.stdout
    );
}

#[test]
fn scopes_assign_and_create_are_non_replayable_on_duplicate_or_server_error() {
    let f = Fx::new();
    // 409 duplicate rejected without replay.
    let dup = f.run(&[
        "scopes",
        "assign",
        "ws_production_bx7qw0",
        "--principal",
        "automation@100.iam.panserviceaccount.com",
        "--role",
        "superuser",
    ]);
    dup.assert_code(1);
    assert_eq!(f.server.gw_requests(Gw::AccessPolicyCreate).len(), 1);
    assert!(dup.stderr.contains("HTTP 409"), "{}", dup.stderr);

    // 503 failure is never retried and reports outcome unknown.
    f.server.clear_requests();
    f.server.push_once(
        Route::Gateway(Gw::AccessPolicyCreate),
        Planned::json(503, &json!({"message": "upstream unavailable"})),
    );
    let err = f.run(&[
        "scopes",
        "assign",
        "ws_production_bx7qw0",
        "--principal",
        "dave@example.test",
        "--role",
        "superuser",
    ]);
    err.assert_code(1);
    assert_eq!(
        f.server.gw_requests(Gw::AccessPolicyCreate).len(),
        1,
        "POST /access_policies must never replay"
    );
    assert!(err.stderr.contains("Outcome unknown:"), "{}", err.stderr);
}

#[test]
fn access_policies_list_supports_server_and_scope_filters_formats_and_incomplete_warning() {
    let f = Fx::new();
    // Unfiltered JSON list.
    let all = f.run(&["scopes", "access-policies", "list", "--output", "json"]);
    all.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::AccessPolicyList)]);
    let rows = all.json();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["id"], fx::uuid(fx::ACCESS_POLICY_SA));
    assert_eq!(rows[0]["role"], "superuser");
    assert_eq!(rows[0]["resource"], "prn:100::::ws_production_bx7qw0");
    assert_eq!(rows[1]["id"], fx::uuid(fx::ACCESS_POLICY_USER));
    assert_eq!(rows[1]["principal"], "alice@example.test");
    assert_eq!(rows[1]["role"], "view_only_admin");
    assert_eq!(rows[1]["principalDisplayName"], "Alice Example");

    // Table and pretty views (via `policies ls` alias).
    let table = f.run(&["scopes", "policies", "ls", "--output", "table"]);
    table.assert_success();
    assert!(table.stdout.contains("Principal"), "{}", table.stdout);
    assert!(
        table.stdout.contains("alice@example.test"),
        "{}",
        table.stdout
    );
    assert!(table.stdout.contains("view_only_admin"), "{}", table.stdout);

    let pretty = f.run(&["scopes", "access-policies", "list"]);
    pretty.assert_success();
    assert!(
        pretty.stdout.contains("IAM Access Policies:"),
        "{}",
        pretty.stdout
    );
    assert!(pretty.stdout.contains("Alice Example"), "{}", pretty.stdout);

    // Server-side query filters `--role` and `--principal`.
    f.server.clear_requests();
    let filtered = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--role",
        "view_only_admin",
        "--principal",
        "alice@example.test",
        "--output",
        "json",
    ]);
    filtered.assert_success();
    let reqs = f.server.gw_requests(Gw::AccessPolicyList);
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].query_value("role"), Some("view_only_admin"));
    assert_eq!(reqs[0].query_value("principal"), Some("alice@example.test"));
    assert_eq!(filtered.json().as_array().unwrap().len(), 1);
    assert_eq!(filtered.json()[0]["id"], fx::uuid(fx::ACCESS_POLICY_USER));

    // Client-side `--scope` filter matches only `prn:<tsg>::::<scope>`.
    f.server.clear_requests();
    let scoped = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--scope",
        "ws_production_bx7qw0",
        "--output",
        "json",
    ]);
    scoped.assert_success();
    assert_eq!(scoped.json().as_array().unwrap().len(), 1);
    assert_eq!(scoped.json()[0]["id"], fx::uuid(fx::ACCESS_POLICY_SA));

    // Empty result renders `[]` in json, empty stdout in table, empty phrase in pretty.
    let empty_json = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--scope",
        "ws_orphan_zzzzzz",
        "--output",
        "json",
    ]);
    empty_json.assert_success();
    assert_eq!(empty_json.json(), json!([]));

    let empty_table = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--scope",
        "ws_orphan_zzzzzz",
        "--output",
        "table",
    ]);
    empty_table.assert_success();
    assert_eq!(empty_table.stdout, "");

    let empty_pretty = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--scope",
        "ws_orphan_zzzzzz",
    ]);
    empty_pretty.assert_success();
    assert!(
        empty_pretty.stdout.contains("No IAM access policies found"),
        "{}",
        empty_pretty.stdout
    );

    // Incomplete-list warning still fires when server count exceeds returned rows, even with `--scope`.
    f.server.gateway(|data| {
        data.access_policy_count = Some(json!(5));
        data.access_policies[0]
            .as_object_mut()
            .unwrap()
            .insert("future_field".into(), json!("kept"));
    });
    let incomplete = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--scope",
        "ws_production_bx7qw0",
        "--output",
        "json",
    ]);
    incomplete.assert_success();
    assert!(
        incomplete
            .stderr
            .contains("returned 2 of 5 IAM access policies"),
        "{}",
        incomplete.stderr
    );
    assert_eq!(
        incomplete.json()[0]["future_field"],
        "kept",
        "unknown server fields must be preserved losslessly in JSON output"
    );
}

#[test]
fn access_policies_get_and_create_targets_scope_tenant_root_and_raw_resource() {
    let f = Fx::new();
    let user_policy_id = fx::uuid(fx::ACCESS_POLICY_USER);

    // Get by ID.
    let got = f.run(&[
        "scopes",
        "access-policies",
        "get",
        &user_policy_id,
        "--output",
        "json",
    ]);
    got.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::AccessPolicyGet)]);
    assert_eq!(got.json()["id"], user_policy_id);
    assert_eq!(got.json()["principal"], "alice@example.test");
    assert_eq!(got.json()["role"], "view_only_admin");

    // Create targeting `--scope`.
    f.server.clear_requests();
    let by_scope = f.run(&[
        "scopes",
        "access-policies",
        "create",
        "--principal",
        "erin@example.test",
        "--role",
        "superuser",
        "--scope",
        "ws_orphan_zzzzzz",
        "--output",
        "json",
    ]);
    by_scope.assert_success();
    assert_eq!(
        f.server.gw_requests(Gw::AccessPolicyCreate)[0]
            .body_json()
            .unwrap(),
        json!({
            "principal": "erin@example.test",
            "role": "superuser",
            "resource": "prn:100::::ws_orphan_zzzzzz",
        })
    );

    // Create targeting `--tenant-root`.
    f.server.clear_requests();
    let by_tenant = f.run(&[
        "scopes",
        "access-policies",
        "create",
        "--principal",
        "frank@example.test",
        "--role",
        "view_only_admin",
        "--tenant-root",
        "--output",
        "json",
    ]);
    by_tenant.assert_success();
    assert_eq!(
        f.server.gw_requests(Gw::AccessPolicyCreate)[0]
            .body_json()
            .unwrap(),
        json!({
            "principal": "frank@example.test",
            "role": "view_only_admin",
            "resource": "prn:100::::",
        })
    );

    // Create targeting raw `--resource`.
    f.server.clear_requests();
    let by_resource = f.run(&[
        "scopes",
        "access-policies",
        "create",
        "--principal",
        "grace@example.test",
        "--role",
        "custom_role",
        "--resource",
        "prn:100::::custom_scope",
        "--output",
        "json",
    ]);
    by_resource.assert_success();
    assert_eq!(
        f.server.gw_requests(Gw::AccessPolicyCreate)[0]
            .body_json()
            .unwrap(),
        json!({
            "principal": "grace@example.test",
            "role": "custom_role",
            "resource": "prn:100::::custom_scope",
        })
    );

    // 404 on get returns exit 1.
    let missing = f.run(&["scopes", "access-policies", "get", &fx::uuid(9999)]);
    missing.assert_code(1);
    assert!(missing.stderr.contains("HTTP 404"), "{}", missing.stderr);
}

#[test]
fn access_policies_delete_confirms_interactively_and_supports_force() {
    let f = Fx::new();
    let id = fx::uuid(fx::ACCESS_POLICY_USER);

    // Non-interactive delete without `--force` fails with exit 2 before touching tenant.
    let bare = Fx::bare();
    let refused = bare.run(&["scopes", "access-policies", "delete", &id]);
    refused.assert_code(2);
    assert!(
        refused.stderr.contains(&format!(
            "refusing to delete IAM access policy {id} without --force"
        )),
        "{}",
        refused.stderr
    );
    assert_eq!(bare.server.request_count(), 0);

    // Interactive PTY decline aborts without sending DELETE.
    let mut declined = spawn_pty(
        &rust(),
        &f.sandbox,
        &["scopes", "access-policies", "delete", &id],
        &RunOptions::new(),
    );
    declined.expect(&format!(
        "? Delete IAM access policy {id} (alice@example.test as view_only_admin on prn:100::::)? (y/N) "
    ));
    declined.send(b"n\n");
    let out = declined.wait();
    out.run.assert_success();
    assert!(
        out.transcript
            .replace("\r\n", "\n")
            .contains("  ℹ Aborted\n"),
        "{}",
        out.transcript
    );
    assert!(f.server.gw_requests(Gw::AccessPolicyDelete).is_empty());

    // Interactive PTY confirm when GET returns 405 still falls back and deletes cleanly.
    f.server.clear_requests();
    f.server.push_once(
        Route::Gateway(Gw::AccessPolicyGet),
        Planned::json(405, &json!({"message": "Method not allowed"})),
    );
    let mut confirmed = spawn_pty(
        &rust(),
        &f.sandbox,
        &["scopes", "policies", "rm", &id],
        &RunOptions::new(),
    );
    confirmed.expect(&format!("? Delete IAM access policy {id}? (y/N) "));
    confirmed.send(b"y\n");
    let out = confirmed.wait();
    out.run.assert_success();
    assert_eq!(f.server.gw_requests(Gw::AccessPolicyDelete).len(), 1);
    assert!(
        out.transcript
            .replace("\r\n", "\n")
            .contains(&format!("IAM access policy deleted: {id}")),
        "{}",
        out.transcript
    );

    // `--force` skips GET read-back and deletes directly.
    f.server.clear_requests();
    let sa_id = fx::uuid(fx::ACCESS_POLICY_SA);
    let forced = f.run(&["scopes", "access-policies", "delete", &sa_id, "--force"]);
    forced.assert_success();
    assert_eq!(f.routes(), [Route::Gateway(Gw::AccessPolicyDelete)]);
    assert!(
        forced
            .stderr
            .contains(&format!("IAM access policy deleted: {sa_id}")),
        "{}",
        forced.stderr
    );
}

#[test]
fn access_policies_validation_rejects_bad_arguments_before_tenant() {
    let f = Fx::bare();
    let cases: &[(&[&str], &str)] = &[
        (
            &[
                "scopes",
                "assign",
                "bad/scope",
                "--principal",
                "alice@example.test",
                "--role",
                "superuser",
            ],
            "AISEC_USER_REQUEST_PAYLOAD_ERROR:Invalid name: bad/scope",
        ),
        (
            &[
                "scopes",
                "assign",
                "ws_good_123",
                "--principal",
                " alice@example.test ",
                "--role",
                "superuser",
            ],
            "--principal cannot be empty or have leading/trailing whitespace",
        ),
        (
            &[
                "scopes",
                "assign",
                "ws_good_123",
                "--principal",
                "alice@example.test",
                "--role",
                "",
            ],
            "--role cannot be empty or have leading/trailing whitespace",
        ),
        (
            &[
                "scopes",
                "access-policies",
                "create",
                "--principal",
                "alice@example.test",
                "--role",
                "superuser",
            ],
            "Specify exactly one of --scope, --tenant-root, or --resource",
        ),
        (
            &[
                "scopes",
                "access-policies",
                "create",
                "--principal",
                "alice@example.test",
                "--role",
                "superuser",
                "--scope",
                "ws_good_123",
                "--tenant-root",
            ],
            "Specify exactly one of --scope, --tenant-root, or --resource",
        ),
        (
            &["scopes", "access-policies", "get", "--", "-bad"],
            "AISEC_USER_REQUEST_PAYLOAD_ERROR:Invalid id: -bad",
        ),
        (
            &["scopes", "access-policies", "get", "_leading"],
            "AISEC_USER_REQUEST_PAYLOAD_ERROR:Invalid id: _leading",
        ),
        (
            &["scopes", "access-policies", "delete", "a/b", "--force"],
            "AISEC_USER_REQUEST_PAYLOAD_ERROR:Invalid id: a/b",
        ),
        (
            &["scopes", "access-policies", "list", "--scope", "bad/scope"],
            "AISEC_USER_REQUEST_PAYLOAD_ERROR:Invalid name: bad/scope",
        ),
        (
            &["scopes", "access-policies", "list", "--role", "  "],
            "--role cannot be empty or have leading/trailing whitespace",
        ),
    ];
    for (args, expected) in cases {
        let out = f.run(args);
        out.assert_code(2);
        assert_eq!(out.stdout, "", "{args:?}");
        assert!(
            out.stderr.contains(expected),
            "{args:?}: expected {expected:?} in {:?}",
            out.stderr
        );
    }
    assert_eq!(f.server.request_count(), 0);
}

#[test]
fn end_to_end_create_scope_assign_superuser_and_read_only_admin_and_clean_up() {
    let f = Fx::new();
    let scope = "ws_e2e_role_check";
    let user = "alice@example.test";

    let created_scope = f.run(&[
        "scopes",
        "create",
        "--name",
        scope,
        "--description",
        "Temporary role assignment validation scope",
        "--output",
        "json",
    ]);
    created_scope.assert_success();
    assert_eq!(created_scope.json()["name"], scope);

    // Assign superuser, verify, then remove.
    let su = f.run(&[
        "scopes",
        "assign",
        scope,
        "--principal",
        user,
        "--role",
        "superuser",
        "--output",
        "json",
    ]);
    su.assert_success();
    let su_id = su.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(su.json()["resource"], format!("prn:{TSG}::::{scope}"));

    let listed = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--scope",
        scope,
        "--principal",
        user,
        "--output",
        "json",
    ]);
    listed.assert_success();
    assert_eq!(listed.json().as_array().unwrap().len(), 1);
    assert_eq!(listed.json()[0]["id"], su_id);
    assert_eq!(listed.json()[0]["role"], "superuser");

    f.run(&["scopes", "access-policies", "delete", &su_id, "--force"])
        .assert_success();

    // Assign view_only_admin, verify, then remove.
    let ro = f.run(&[
        "scopes",
        "assign",
        scope,
        "--principal",
        user,
        "--role",
        "view_only_admin",
        "--output",
        "json",
    ]);
    ro.assert_success();
    let ro_id = ro.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(ro.json()["role"], "view_only_admin");

    let got = f.run(&[
        "scopes",
        "access-policies",
        "get",
        &ro_id,
        "--output",
        "json",
    ]);
    got.assert_success();
    assert_eq!(got.json()["role"], "view_only_admin");
    assert_eq!(got.json()["resource"], format!("prn:{TSG}::::{scope}"));

    f.run(&["scopes", "access-policies", "delete", &ro_id, "--force"])
        .assert_success();

    // Delete temporary scope.
    f.run(&["scopes", "delete", scope, "--force"])
        .assert_success();

    // Verify clean state.
    let remaining = f.run(&[
        "scopes",
        "access-policies",
        "list",
        "--scope",
        scope,
        "--output",
        "json",
    ]);
    remaining.assert_success();
    assert_eq!(remaining.json(), json!([]));
}
