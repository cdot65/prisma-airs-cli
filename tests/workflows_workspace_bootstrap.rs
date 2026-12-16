//! End-to-end tests for `airs workflows workspace-bootstrap` (alias `workflow`):
//! guided 4-step workspace provisioning (IAM scope -> Workspace Service -> bind -> assign principals).

use airs_test_harness::fixtures::gateway as fx;
use airs_test_harness::{Cli, FixtureServer, Gw, Planned, Route, Run, RunOptions, Sandbox, run};
use serde_json::json;

const TSG: &str = "100";
const SELF_SA: &str = "prisma-airs-cli@100.iam.panserviceaccount.com";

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
        let tenant = sandbox.add_fixture_tenant_with(&server, "dev", TSG, |cfg| {
            cfg.set("mgmtClientId", SELF_SA);
        });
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
fn workflows_help_and_validation_reject_bad_arguments_before_tenant() {
    let f = Fx::bare();

    let top = f.run(&["workflows", "--help"]);
    top.assert_success();
    assert!(top.stdout.contains("workspace-bootstrap"), "{}", top.stdout);

    let alias = f.run(&["workflow", "--help"]);
    alias.assert_success();
    assert!(
        alias.stdout.contains("workspace-bootstrap"),
        "{}",
        alias.stdout
    );

    let group_help = f.run(&["workflows"]);
    group_help.assert_code(2);
    assert!(
        group_help.stderr.contains("Usage: airs workflows"),
        "{}",
        group_help.stderr
    );

    let bad_cases: &[(&[&str], &str)] = &[
        (&["workflows", "workspace-bootstrap"], "--name"),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--workspace",
                "Production",
            ],
            "not both",
        ),
        (
            &["workflows", "workspace-bootstrap", "--name", "   "],
            "--name cannot be empty",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--existing-scope",
            ],
            "--existing-scope requires --scope-name",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--workspace",
                "Production",
                "--existing-scope",
                "--description",
                "Not allowed",
            ],
            "--description",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--no-assign-self",
                "--self-role",
                "view_only_admin",
            ],
            "--self-role",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--self-role",
                "   ",
            ],
            "--self-role",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--scope-name",
                "bad scope!",
            ],
            "scope",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--assign",
                "alice@example.test",
            ],
            "<principal>:<role>",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--assign",
                ":superuser",
            ],
            "<principal>:<role>",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--assign",
                "alice@example.test:",
            ],
            "<principal>:<role>",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--assign",
                "alice@example.test:superuser:extra",
            ],
            "<principal>:<role>",
        ),
        (
            &[
                "workflows",
                "workspace-bootstrap",
                "--name",
                "Billing",
                "--output",
                "yaml",
            ],
            "Invalid output format",
        ),
    ];

    for &(args, expected) in bad_cases {
        let out = f.run(args);
        out.assert_code(2);
        assert!(
            out.stderr
                .to_ascii_lowercase()
                .contains(&expected.to_ascii_lowercase()),
            "args={args:?}, expected {expected:?} in stderr:\n{}",
            out.stderr
        );
    }
    assert!(
        f.server.requests().is_empty(),
        "validation must happen before any network request"
    );
}

#[test]
fn workspace_bootstrap_dry_run_plans_all_four_steps_without_network() {
    let f = Fx::new();
    let out = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--name",
        "Billing",
        "--description",
        "Billing workloads",
        "--scope-name",
        "ws_billing_abc123",
        "--assign",
        "alice@example.test:view_only_admin",
        "--dry-run",
        "--output",
        "json",
    ]);
    out.assert_success();
    assert!(
        f.server.requests().is_empty(),
        "dry-run must send zero network requests (including OAuth token)"
    );

    let receipt = out.json();
    assert_eq!(receipt["workflow"], "workspace-bootstrap");
    assert_eq!(receipt["status"], "planned");
    assert_eq!(receipt["dryRun"], true);
    assert_eq!(receipt["tsgId"], TSG);
    assert_eq!(receipt["scopeName"], "ws_billing_abc123");
    assert_eq!(receipt["resourcePrn"], "prn:100::::ws_billing_abc123");
    assert_eq!(receipt["workspaceName"], "Billing");
    assert!(receipt.get("workspaceId").is_none());

    let steps = receipt["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 5);
    assert_eq!(steps[0]["step"], "create_scope");
    assert_eq!(steps[0]["status"], "planned");
    assert_eq!(steps[1]["step"], "create_workspace");
    assert_eq!(steps[1]["status"], "planned");
    assert_eq!(steps[2]["step"], "bind_scope");
    assert_eq!(steps[2]["status"], "planned");
    assert_eq!(steps[3]["step"], "assign_principal");
    assert_eq!(steps[3]["status"], "planned");
    assert_eq!(steps[4]["step"], "assign_principal");
    assert_eq!(steps[4]["status"], "planned");

    let assignments = receipt["assignments"].as_array().unwrap();
    assert_eq!(assignments.len(), 2);
    assert_eq!(assignments[0]["principal"], SELF_SA);
    assert_eq!(assignments[0]["role"], "superuser");
    assert_eq!(assignments[0]["source"], "self");
    assert_eq!(assignments[0]["status"], "planned");
    assert_eq!(assignments[1]["principal"], "alice@example.test");
    assert_eq!(assignments[1]["role"], "view_only_admin");
    assert_eq!(assignments[1]["source"], "explicit");
    assert_eq!(assignments[1]["status"], "planned");
    assert_eq!(receipt["resumeCommands"], json!([]));

    // Table and pretty views render cleanly offline too.
    let table = f.run(&[
        "workflow",
        "workspace-bootstrap",
        "--name",
        "Billing",
        "--scope-name",
        "ws_billing_abc123",
        "--skip-bind",
        "--no-assign-self",
        "--dry-run",
        "--output",
        "table",
    ]);
    table.assert_success();
    assert!(table.stdout.contains("create_scope"), "{}", table.stdout);
    assert!(table.stdout.contains("skipped"), "{}", table.stdout);

    let pretty = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--name",
        "Billing",
        "--scope-name",
        "ws_billing_abc123",
        "--dry-run",
    ]);
    pretty.assert_success();
    assert!(
        pretty.stdout.contains("Prisma AIRS — Workflows"),
        "{}",
        pretty.stdout
    );
    assert!(
        pretty.stdout.contains("ws_billing_abc123"),
        "{}",
        pretty.stdout
    );
    assert!(pretty.stdout.contains(SELF_SA), "{}", pretty.stdout);
    assert!(f.server.requests().is_empty());
}

#[test]
fn workspace_bootstrap_full_four_step_easy_button_happy_path() {
    let f = Fx::new();
    let out = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--name",
        "Billing",
        "--description",
        "Billing workloads",
        "--scope-name",
        "ws_billing_abc123",
        "--assign",
        "alice@example.test:view_only_admin",
        "--output",
        "json",
    ]);
    out.assert_success();

    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeCreate),
            Route::Gateway(Gw::WorkspaceServiceCreate),
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::ScopeUpdate),
            Route::Gateway(Gw::AccessPolicyCreate),
            Route::Gateway(Gw::AccessPolicyCreate),
        ]
    );

    // Step 1: scope create sends x-tsg-id.
    let scope_reqs = f.server.gw_requests(Gw::ScopeCreate);
    assert_eq!(scope_reqs.len(), 1);
    assert_eq!(scope_reqs[0].header("x-tsg-id"), Some(TSG));
    assert_eq!(
        scope_reqs[0].body_json().unwrap(),
        json!({
            "name": "ws_billing_abc123",
            "description": "Billing workloads",
            "resources": [],
        })
    );

    // Step 2: Workspace Service create omits x-tsg-id.
    let ws_reqs = f.server.gw_requests(Gw::WorkspaceServiceCreate);
    assert_eq!(ws_reqs.len(), 1);
    assert_eq!(ws_reqs[0].header("x-tsg-id"), None);
    assert_eq!(
        ws_reqs[0].body_json().unwrap(),
        json!({
            "name": "Billing",
            "description": "Billing workloads",
            "scope_name": "ws_billing_abc123",
        })
    );

    // Step 4: both self service account and explicit user assigned on prn:100::::ws_billing_abc123.
    let policy_reqs = f.server.gw_requests(Gw::AccessPolicyCreate);
    assert_eq!(policy_reqs.len(), 2);
    assert_eq!(
        policy_reqs[0].body_json().unwrap(),
        json!({
            "principal": SELF_SA,
            "role": "superuser",
            "resource": "prn:100::::ws_billing_abc123",
        })
    );
    assert_eq!(
        policy_reqs[1].body_json().unwrap(),
        json!({
            "principal": "alice@example.test",
            "role": "view_only_admin",
            "resource": "prn:100::::ws_billing_abc123",
        })
    );

    let receipt = out.json();
    assert_eq!(receipt["workflow"], "workspace-bootstrap");
    assert_eq!(receipt["status"], "succeeded");
    assert_eq!(receipt["dryRun"], false);
    assert_eq!(receipt["scopeName"], "ws_billing_abc123");
    assert_eq!(receipt["resourcePrn"], "prn:100::::ws_billing_abc123");
    assert_eq!(receipt["workspaceName"], "Billing");
    let ws_id = receipt["workspaceId"].as_str().unwrap();
    assert!(!ws_id.is_empty(), "{receipt}");

    // Step 3: ScopeUpdate binds airs_workspace:<uuid> with unset metadata omitted (scm-sdk 0.7.0).
    let bind_reqs = f.server.gw_requests(Gw::ScopeUpdate);
    assert_eq!(bind_reqs.len(), 1);
    assert_eq!(
        bind_reqs[0].body_json().unwrap(),
        json!({
            "name": "ws_billing_abc123",
            "description": "Billing workloads",
            "resources": [
                {
                    "resource_type": "airs_workspace",
                    "resource_id": ws_id,
                }
            ],
        })
    );
    let steps = receipt["steps"].as_array().unwrap();
    assert_eq!(steps[0]["status"], "created");
    assert_eq!(steps[1]["status"], "created");
    assert_eq!(steps[2]["status"], "bound");
    assert_eq!(steps[3]["status"], "assigned");
    assert_eq!(steps[4]["status"], "assigned");

    let assignments = receipt["assignments"].as_array().unwrap();
    assert_eq!(assignments.len(), 2);
    assert_eq!(assignments[0]["status"], "assigned");
    assert!(assignments[0]["policyId"].as_str().is_some());
    assert_eq!(assignments[1]["status"], "assigned");
    assert!(assignments[1]["policyId"].as_str().is_some());
    assert_eq!(receipt["resumeCommands"], json!([]));

    // Pretty output with auto-generated scope name works cleanly too.
    f.server.clear_requests();
    let pretty = f.run(&["workflows", "workspace-bootstrap", "--name", "Analytics"]);
    pretty.assert_success();
    assert!(
        pretty.stdout.contains("Prisma AIRS — Workflows"),
        "{}",
        pretty.stdout
    );
    assert!(pretty.stdout.contains("Analytics"), "{}", pretty.stdout);
    assert!(pretty.stdout.contains("ws_analytics_"), "{}", pretty.stdout);
}

#[test]
fn workspace_bootstrap_toggles_existing_resources_skip_bind_self_role_and_dedup() {
    let f = Fx::new();
    // Reuse existing workspace "Production" (scope: ws_production_bx7qw0) and its scope,
    // skip binding, change self-role to view_only_admin, and pass duplicate self assignment.
    let out = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--workspace",
        "Production",
        "--existing-scope",
        "--skip-bind",
        "--self-role",
        "view_only_admin",
        "--assign",
        &format!("{SELF_SA}:view_only_admin"),
        "--assign",
        "bob@example.test:superuser",
        "--output",
        "json",
    ]);
    out.assert_success();

    // Workspace resolved via WorkspaceServiceList, scope verified via ScopeGet,
    // no create/bind writes, and deduplicated assignments (2 instead of 3).
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::WorkspaceServiceList),
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::AccessPolicyCreate),
            Route::Gateway(Gw::AccessPolicyCreate),
        ]
    );
    let receipt = out.json();
    assert_eq!(receipt["status"], "succeeded");
    assert_eq!(receipt["workspaceId"], fx::uuid(2));
    assert_eq!(receipt["workspaceName"], "Production");
    assert_eq!(receipt["scopeName"], "ws_production_bx7qw0");
    let steps = receipt["steps"].as_array().unwrap();
    assert_eq!(steps[0]["step"], "create_scope");
    assert_eq!(steps[0]["status"], "reused");
    assert_eq!(steps[1]["step"], "create_workspace");
    assert_eq!(steps[1]["status"], "reused");
    assert_eq!(steps[2]["step"], "bind_scope");
    assert_eq!(steps[2]["status"], "skipped");
    assert_eq!(receipt["assignments"].as_array().unwrap().len(), 2);
    assert_eq!(receipt["assignments"][0]["principal"], SELF_SA);
    assert_eq!(receipt["assignments"][0]["role"], "view_only_admin");
    assert_eq!(receipt["assignments"][0]["source"], "self");
    assert_eq!(receipt["assignments"][1]["principal"], "bob@example.test");
    assert_eq!(receipt["assignments"][1]["role"], "superuser");

    // --no-assign-self with no --assign skips Step 4 completely.
    f.server.clear_requests();
    let no_assign = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--name",
        "NoAssign",
        "--scope-name",
        "ws_noassign_111111",
        "--skip-bind",
        "--no-assign-self",
        "--output",
        "json",
    ]);
    no_assign.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeCreate),
            Route::Gateway(Gw::WorkspaceServiceCreate),
        ]
    );
    let no_assign_json = no_assign.json();
    assert_eq!(no_assign_json["status"], "succeeded");
    assert_eq!(no_assign_json["assignments"], json!([]));
    assert_eq!(no_assign_json["steps"][3]["step"], "assign_principal");
    assert_eq!(no_assign_json["steps"][3]["status"], "skipped");
}

#[test]
fn workspace_bootstrap_treats_duplicate_409_assignment_as_already_present() {
    let f = Fx::new();
    f.server.push_once(
        Route::Gateway(Gw::AccessPolicyCreate),
        Planned::json(409, &json!({"message": "access policy already exists"})),
    );
    let out = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--workspace",
        "Production",
        "--existing-scope",
        "--skip-bind",
        "--assign",
        "bob@example.test:view_only_admin",
        "--output",
        "json",
    ]);
    out.assert_success();

    let policy_reqs = f.server.gw_requests(Gw::AccessPolicyCreate);
    assert_eq!(policy_reqs.len(), 2, "409 must not be retried");

    let receipt = out.json();
    assert_eq!(receipt["status"], "succeeded");
    let assignments = receipt["assignments"].as_array().unwrap();
    assert_eq!(assignments[0]["principal"], SELF_SA);
    assert_eq!(assignments[0]["status"], "already_present");
    assert!(assignments[0].get("policyId").is_none());
    assert_eq!(assignments[1]["principal"], "bob@example.test");
    assert_eq!(assignments[1]["status"], "assigned");
    assert!(assignments[1]["policyId"].as_str().is_some());
}

#[test]
fn workspace_bootstrap_rolls_back_new_scope_when_workspace_create_is_rejected() {
    let f = Fx::new();
    f.server.push_once(
        Route::Gateway(Gw::WorkspaceServiceCreate),
        Planned::json(400, &json!({"error": "duplicate workspace name"})),
    );
    let out = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--name",
        "Duplicate",
        "--scope-name",
        "ws_dup_rollback",
        "--output",
        "json",
    ]);
    out.assert_code(1);
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeCreate),
            Route::Gateway(Gw::WorkspaceServiceCreate),
            Route::Gateway(Gw::ScopeDelete),
        ]
    );
    assert!(
        out.stderr.contains("ws_dup_rollback") && out.stderr.contains("deleted"),
        "{}",
        out.stderr
    );

    // When --existing-scope is passed, a rejected workspace create must NOT delete the scope.
    f.server.clear_requests();
    f.server.push_once(
        Route::Gateway(Gw::WorkspaceServiceCreate),
        Planned::json(400, &json!({"error": "duplicate workspace name"})),
    );
    let reused = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--name",
        "Duplicate",
        "--scope-name",
        "ws_production_bx7qw0",
        "--existing-scope",
        "--output",
        "json",
    ]);
    reused.assert_code(1);
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::WorkspaceServiceCreate),
        ]
    );
}

#[test]
fn workspace_bootstrap_emits_partial_receipt_and_resume_commands_on_bind_or_assign_failure() {
    let f = Fx::new();
    // Case A: Step 3 (ScopeUpdate) fails with 400 (matching the live SCM mismatch).
    f.server.push_once(
        Route::Gateway(Gw::ScopeUpdate),
        Planned::json(400, &json!({"error": "invalid resource type"})),
    );
    let bind_fail = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--name",
        "Payments",
        "--scope-name",
        "ws_payments_abc123",
        "--assign",
        "alice@example.test:view_only_admin",
        "--output",
        "json",
    ]);
    bind_fail.assert_code(1);
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::ScopeCreate),
            Route::Gateway(Gw::WorkspaceServiceCreate),
            Route::Gateway(Gw::ScopeGet),
            Route::Gateway(Gw::ScopeUpdate),
        ]
    );
    let receipt = bind_fail.json();
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["scopeName"], "ws_payments_abc123");
    let ws_id = receipt["workspaceId"].as_str().unwrap();
    assert!(!ws_id.is_empty());
    assert_eq!(receipt["steps"][0]["status"], "created");
    assert_eq!(receipt["steps"][1]["status"], "created");
    assert_eq!(receipt["steps"][2]["status"], "failed");
    assert_eq!(receipt["steps"][3]["status"], "skipped");
    assert_eq!(receipt["steps"][4]["status"], "skipped");
    let resume: Vec<String> = receipt["resumeCommands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        resume,
        vec![
            format!("airs scopes bind ws_payments_abc123 --workspace {ws_id}"),
            format!("airs scopes assign ws_payments_abc123 --principal {SELF_SA} --role superuser"),
            "airs scopes assign ws_payments_abc123 --principal alice@example.test --role view_only_admin"
                .to_owned(),
        ]
    );

    // Case B: Step 3 skipped, first assignment succeeds, second assignment fails (500, non-replayable).
    f.server.clear_requests();
    f.server.push_once(
        Route::Gateway(Gw::AccessPolicyCreate),
        Planned::json(
            201,
            &json!({
                "id": "11111111-1111-4111-8111-000000000777",
                "principal": SELF_SA,
                "role": "superuser",
                "resource": "prn:100::::ws_production_bx7qw0",
            }),
        ),
    );
    f.server.push_once(
        Route::Gateway(Gw::AccessPolicyCreate),
        Planned::json(500, &json!({"error": "upstream unavailable"})),
    );
    let assign_fail = f.run(&[
        "workflows",
        "workspace-bootstrap",
        "--workspace",
        "Production",
        "--existing-scope",
        "--skip-bind",
        "--assign",
        "bob@example.test:view_only_admin",
        "--output",
        "json",
    ]);
    assign_fail.assert_code(1);
    assert_eq!(
        f.server.gw_requests(Gw::AccessPolicyCreate).len(),
        2,
        "failed assignment must not be retried"
    );
    let receipt = assign_fail.json();
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["assignments"][0]["status"], "assigned");
    assert_eq!(
        receipt["assignments"][0]["policyId"],
        "11111111-1111-4111-8111-000000000777"
    );
    assert_eq!(receipt["assignments"][1]["status"], "unknown");
    assert_eq!(
        receipt["resumeCommands"],
        json!([
            "airs scopes assign ws_production_bx7qw0 --principal bob@example.test --role view_only_admin"
        ])
    );
}
