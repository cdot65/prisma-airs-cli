//! Integration tests for scm-sdk 0.3.0 Model Security supply chain commands (21 ops)
//! plus new `scans list` (`--model-uuid`, `--supply-chain-group`) and `rules list` (`--artifact-type`) filters.

use airs_test_harness::fixtures::modelsec as fx;
use airs_test_harness::{Cli, FixtureServer, Ms, Route, RunOptions, Sandbox, run};
use serde_json::json;

const TSG: &str = "100";
const FP: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn rust() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn setup() -> (FixtureServer, Sandbox) {
    let server = FixtureServer::start();
    server.seed_modelsec();
    let sandbox = Sandbox::new();
    sandbox.single_tenant(&server, "prod", TSG);
    (server, sandbox)
}

#[test]
fn existing_scans_and_rules_accept_030_filters() {
    let (server, sandbox) = setup();
    let model_id = fx::uuid(201);
    let scsg_id = fx::uuid(701);

    let scans = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "scans",
            "list",
            "--model-uuid",
            &model_id,
            "--supply-chain-group",
            &scsg_id,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    scans.assert_success();
    let scan_reqs = server.requests_for(Route::ModelSecurity(Ms::ScanList));
    assert_eq!(scan_reqs.len(), 1);
    assert_eq!(
        scan_reqs[0].query_value("model_uuid"),
        Some(model_id.as_str())
    );
    assert_eq!(
        scan_reqs[0].query_value("supply_chain_security_group_uuid"),
        Some(scsg_id.as_str())
    );

    let rules = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "rules",
            "list",
            "--artifact-type",
            "SKILL",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    rules.assert_success();
    let rule_reqs = server.requests_for(Route::ModelSecurity(Ms::RuleList));
    assert_eq!(rule_reqs.len(), 1);
    assert_eq!(rule_reqs[0].query_value("artifact_type"), Some("SKILL"));
}

#[test]
fn artifact_scans_and_artifacts_end_to_end() {
    let (server, sandbox) = setup();
    let id = fx::uuid(701);

    // 1. artifact-scans list
    let list = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-scans",
            "ls",
            "--artifact-type",
            "SKILL",
            "--status",
            "CLASSIFYING",
            "--fingerprint",
            FP,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    list.assert_success();
    assert_eq!(list.json()[0]["name"], "skill-scan-1");
    let req = &server.requests_for(Route::ModelSecurity(Ms::ArtifactScanList))[0];
    assert_eq!(req.query_value("artifact_types"), Some("SKILL"));
    assert_eq!(req.query_value("statuses"), Some("CLASSIFYING"));

    // 2. artifact-scans get
    let get = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-scans",
            "get",
            &id,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    get.assert_success();
    assert_eq!(get.json()["uuid"], id);

    // 3. artifact-scans create
    let scan_cfg = sandbox.cwd().join("artifact-scan.json");
    std::fs::write(
        &scan_cfg,
        json!({
            "name": "skill-scan-1",
            "artifact_type": "SKILL",
            "channel": "UI",
            "scsg_uuid": id,
            "upload": {
                "checksum_crc32c": "AAAAAA==",
                "scan_uuid": id
            }
        })
        .to_string(),
    )
    .unwrap();
    let created = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-scans",
            "create",
            "--config",
            scan_cfg.to_str().unwrap(),
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    created.assert_success();
    assert_eq!(created.json()["uuid"], id);

    // 4. artifact-scans lookup
    let lookup = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-scans",
            "lookup",
            "--fingerprint",
            FP,
            "--scsg-uuid",
            &id,
            "--channel",
            "UI",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    lookup.assert_success();
    assert_eq!(
        server
            .requests_for(Route::ModelSecurity(Ms::ArtifactScanLookup))
            .len(),
        1
    );

    // 5. artifact-scans upload-url
    let upload = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-scans",
            "upload-url",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    upload.assert_success();
    assert_eq!(
        upload.json()["upload_url"],
        "https://uploads.example.test/signed-slot"
    );

    // 6. artifact-scans evaluations
    let evals = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-scans",
            "evaluations",
            &id,
            "--result",
            "PASSED",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    evals.assert_success();
    assert_eq!(evals.json()[0]["result"], "PASSED");

    // 7. artifact-scans violations
    let viols = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-scans",
            "violations",
            &id,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    viols.assert_success();
    assert_eq!(viols.json()[0]["threat"], "PAIT-ARV-100");

    // 8. artifacts list (requires --artifact-type)
    let arts = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifacts",
            "list",
            "--artifact-type",
            "SKILL",
            "--outcome",
            "ALLOWED",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    arts.assert_success();
    assert_eq!(arts.json()[0]["name"], "helper-skill");

    // 9. artifacts get
    let art_get = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifacts",
            "get",
            &id,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    art_get.assert_success();
    assert_eq!(art_get.json()["uuid"], id);
}

#[test]
fn supply_chain_groups_and_artifact_overrides_end_to_end() {
    let (server, sandbox) = setup();
    let id = fx::uuid(701);
    let inst_id = fx::uuid(702);

    // supply-chain-groups (also via `scsg` alias) list, get, create, update, delete
    let list = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "scsg",
            "ls",
            "--source-type",
            "LOCAL",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    list.assert_success();
    assert_eq!(list.json()[0]["name"], "prod-scsg");

    let get = run(
        &rust(),
        &sandbox,
        &["model-security", "scsg", "get", &id, "--output", "json"],
        &RunOptions::new(),
    );
    get.assert_success();
    assert_eq!(get.json()["uuid"], id);

    let created = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "supply-chain-groups",
            "create",
            "--name",
            "ci-scsg",
            "--description",
            "CI group",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    created.assert_success();
    assert_eq!(created.json()["name"], "ci-scsg");

    let updated = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "supply-chain-groups",
            "update",
            &id,
            "--name",
            "renamed-scsg",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    updated.assert_success();
    assert_eq!(updated.json()["name"], "renamed-scsg");

    // rule-instances list, get, update
    let ri_list = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "scsg",
            "rule-instances",
            "list",
            &id,
            "--artifact-type",
            "MODEL",
            "--is-custom",
            "false",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    ri_list.assert_success();
    assert_eq!(ri_list.json()[0]["uuid"], inst_id);
    let ri_req = &server.requests_for(Route::ModelSecurity(Ms::ScsgRuleInstanceList))[0];
    assert_eq!(ri_req.query_value("is_custom"), Some("false"));

    let ri_get = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "scsg",
            "rule-instances",
            "get",
            &id,
            &inst_id,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    ri_get.assert_success();
    assert_eq!(ri_get.json()["uuid"], inst_id);

    let ri_patch = sandbox.cwd().join("scsg-ri.json");
    std::fs::write(
        &ri_patch,
        json!({
            "rule_instances": {
                &inst_id: {"state": "DISABLED", "field_values": {}}
            }
        })
        .to_string(),
    )
    .unwrap();
    let ri_upd = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "scsg",
            "rule-instances",
            "update",
            &id,
            "--config",
            ri_patch.to_str().unwrap(),
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    ri_upd.assert_success();
    assert_eq!(
        server
            .requests_for(Route::ModelSecurity(Ms::ScsgRuleInstanceUpdate))
            .len(),
        1
    );

    // Non-interactive delete refuses without --force, succeeds with --force.
    let del_refused = run(
        &rust(),
        &sandbox,
        &["model-security", "scsg", "delete", &id],
        &RunOptions::new(),
    );
    del_refused.assert_code(2);
    let del_ok = run(
        &rust(),
        &sandbox,
        &["model-security", "scsg", "rm", &id, "--force"],
        &RunOptions::new(),
    );
    del_ok.assert_success();
    assert!(del_ok.stdout.is_empty());

    // artifact-overrides list, get, create, delete
    let ov_list = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-overrides",
            "ls",
            "--artifact-type",
            "SKILL",
            "--query",
            "helper",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    ov_list.assert_success();
    assert_eq!(ov_list.json()[0]["decision"], "ALLOW");

    let ov_get = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-overrides",
            "get",
            &id,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    ov_get.assert_success();
    assert_eq!(ov_get.json()["uuid"], id);

    let ov_create = run(
        &rust(),
        &sandbox,
        &[
            "model-security",
            "artifact-overrides",
            "create",
            "--artifact-name",
            "helper-skill",
            "--artifact-type",
            "SKILL",
            "--decision",
            "ALLOW",
            "--fingerprint",
            FP,
            "--trusted-by",
            "secops@example.test",
            "--reason",
            "Reviewed",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    ov_create.assert_success();
    assert_eq!(ov_create.json()["decision"], "ALLOW");

    let ov_del_refused = run(
        &rust(),
        &sandbox,
        &["model-security", "artifact-overrides", "delete", &id],
        &RunOptions::new(),
    );
    ov_del_refused.assert_code(2);
    let ov_del_ok = run(
        &rust(),
        &sandbox,
        &["model-security", "artifact-overrides", "rm", &id, "--force"],
        &RunOptions::new(),
    );
    ov_del_ok.assert_success();
    assert!(ov_del_ok.stdout.is_empty());
}
