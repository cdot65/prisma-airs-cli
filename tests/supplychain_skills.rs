//! `supplychain skills|groups|overrides` (DESIGN §25, issue #32): the workspace header on
//! every request, one output with the old `model-security` commands, and `skills scan`.

use airs_test_harness::fixtures::modelsec as fx;
use airs_test_harness::{
    Cli, FixtureServer, Ms, Planned, RecordedRequest, Route, Run, RunOptions, Sandbox, run, spawn,
};
use serde_json::{Value, json};
use std::time::Duration;

const TSG: &str = "100";
const FP: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
/// The signature of the signed upload URL: it must never leave the process.
const SIGNATURE: &str = "9f1c5e77d0a94b3288c4f6e1a2b3c4d59f1c5e77d0a94b3288c4f6e1a2b3c4d5";
const WORKSPACE: &str = "workspace_example_abc123";
/// A local file header, then filler: the CLI checks only the first bytes of the archive.
const ZIP: &[u8] = b"PK\x03\x04 synthetic skill archive";
/// base64 of the big-endian CRC32C of [`ZIP`] (computed with an independent script).
const ZIP_CRC32C: &str = "p9OssA==";

const UPLOAD_URL: Route = Route::ModelSecurity(Ms::ArtifactScanUploadUrl);
const CREATE: Route = Route::ModelSecurity(Ms::ArtifactScanCreate);
const GET: Route = Route::ModelSecurity(Ms::ArtifactScanGet);
const GROUPS: Route = Route::ModelSecurity(Ms::ScsgList);

struct Setup {
    server: FixtureServer,
    sandbox: Sandbox,
}

fn group(n: u64, name: &str, state: &str, tombstone: bool) -> Value {
    json!({
        "uuid": fx::uuid(n), "name": name, "description": "", "artifact_sg_count": 1,
        "enabled_model_rule_count": 1, "enabled_skill_rule_count": 1,
        "total_model_rule_count": 1, "total_skill_rule_count": 1, "is_tombstone": tombstone,
        "model_source_types": ["LOCAL"], "state": state, "tsg_id": TSG, "version": 1,
        "created_at": "2026-12-12T00:00:00Z", "updated_at": "2026-12-12T00:00:00Z",
    })
}

fn groups(rows: &[Value]) -> Planned {
    Planned::json(
        200,
        &json!({"supply_chain_security_groups": rows, "pagination": {"total_items": rows.len()}}),
    )
}

/// The scan record of the uploaded archive.
fn record(status: &str, outcome: Value) -> Value {
    json!({
        "uuid": scan_id(), "name": "my-skill", "artifact_type": "SKILL", "channel": "API",
        "source_type": "LOCAL", "status": status, "eval_outcome": outcome, "fingerprint": FP,
        "scsg_uuid": fx::uuid(801), "tsg_id": TSG,
        "created_at": "2026-12-12T00:00:00Z", "updated_at": "2026-12-12T00:00:00Z",
    })
}

fn answer(status: &str, outcome: Value) -> Planned {
    Planned::json(200, &record(status, outcome))
}

fn batch(status: &str, counts: [u64; 5]) -> Planned {
    let mut doc = record(status, Value::Null);
    let [total, completed, failed, blocked, allowed] = counts;
    doc["batch_summary"] = json!({
        "total": total, "completed": completed, "failed": failed, "blocked": blocked,
        "allowed": allowed,
    });
    Planned::json(200, &doc)
}

fn scan_id() -> String {
    fx::uuid(790)
}

/// The header names are those the live service answered (2026-12-22), `Host` included.
fn upload_slot(url: &str) -> Planned {
    let host = url.split('/').nth(2).unwrap_or_default();
    Planned::json(
        200,
        &json!({
            "scan_uuid": scan_id(), "upload_url": url,
            "upload_expires_at": "2026-12-12T01:00:00Z",
            "upload_headers": {
                "Content-Type": "application/zip",
                "Host": host,
                "x-goog-content-length-range": "0,104857600",
                "x-goog-if-generation-match": "0",
            },
        }),
    )
}

impl Setup {
    /// One active group, an upload slot on the fixture server, a running created scan and
    /// an `ALLOWED` verdict at the first poll.
    fn new() -> Self {
        let server = FixtureServer::start();
        server.seed_modelsec();
        let sandbox = Sandbox::new();
        sandbox.single_tenant(&server, "prod", TSG);
        server.set_default(
            GROUPS,
            groups(&[
                group(801, "active-group", "ACTIVE", false),
                group(802, "pending-group", "PENDING", false),
                group(803, "deleted-group", "ACTIVE", true),
            ]),
        );
        server.set_default(
            UPLOAD_URL,
            upload_slot(&server.url(&format!("/skill-upload/slot?X-Goog-Signature={SIGNATURE}"))),
        );
        server.set_default(CREATE, answer("ANALYZING", Value::Null));
        server.set_default(GET, answer("PARTIALLY_COMPLETED", json!("ALLOWED")));
        std::fs::write(sandbox.cwd().join("my-skill.zip"), ZIP).unwrap();
        Self { server, sandbox }
    }

    fn run(&self, args: &[&str]) -> Run {
        let run = run(
            &Cli::rust(env!("CARGO_BIN_EXE_airs")),
            &self.sandbox,
            args,
            &RunOptions::new().secret(SIGNATURE),
        );
        self.server.assert_no_unknown_routes();
        run
    }

    fn scan(&self, extra: &[&str]) -> Run {
        let mut args = vec!["supplychain", "skills", "scan", "my-skill.zip"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--output", "json"]);
        self.run(&args)
    }

    fn api_requests(&self) -> Vec<RecordedRequest> {
        self.server
            .requests()
            .into_iter()
            .filter(|request| !matches!(request.route, Route::Token | Route::SkillUpload))
            .collect()
    }

    fn count(&self, route: Route) -> usize {
        self.server.requests_for(route).len()
    }

    /// A command as the hints print it.
    fn hint(&self, args: &str) -> String {
        format!("airs --tenant prod supplychain {args}")
    }
}

/// Every shared command, new and old, with the input files they need.
fn shared_commands(setup: &Setup) -> Vec<(Vec<String>, Vec<String>)> {
    let id = fx::uuid(701);
    let write = |name: &str, body: Value| {
        std::fs::write(setup.sandbox.cwd().join(name), body.to_string()).unwrap();
    };
    write(
        "rules.json",
        json!({"rule_instances": {id.clone(): {"state": "DISABLED", "field_values": {}}}}),
    );
    let table: &[(&str, &str, &str)] = &[
        ("skills list", "artifact-scans list", "--search skill"),
        ("skills list", "artifact-scans list", "--all"),
        ("skills get", "artifact-scans get", "ID"),
        ("skills evaluations", "artifact-scans evaluations", "ID"),
        ("skills violations", "artifact-scans violations", "ID"),
        (
            "skills lookup",
            "artifact-scans lookup",
            "--fingerprint FP --scsg-uuid ID --channel CI_CD",
        ),
        (
            "skills inventory list",
            "artifacts list",
            "--artifact-type SKILL",
        ),
        ("skills inventory get", "artifacts get", "ID"),
        ("groups list", "supply-chain-groups list", ""),
        ("groups get", "supply-chain-groups get", "ID"),
        ("groups create", "supply-chain-groups create", "--name g"),
        ("groups update", "supply-chain-groups update", "ID --name g"),
        ("groups delete", "supply-chain-groups delete", "ID --force"),
        (
            "groups rule-instances list",
            "supply-chain-groups rule-instances list",
            "ID",
        ),
        (
            "groups rule-instances get",
            "supply-chain-groups rule-instances get",
            "ID ID",
        ),
        (
            "groups rule-instances update",
            "supply-chain-groups rule-instances update",
            "ID --config rules.json",
        ),
        ("overrides list", "artifact-overrides list", ""),
        ("overrides get", "artifact-overrides get", "ID"),
        (
            "overrides create",
            "artifact-overrides create",
            "--artifact-name s --artifact-type SKILL --decision ALLOW --fingerprint FP --trusted-by me",
        ),
        (
            "overrides delete",
            "artifact-overrides delete",
            "ID --force",
        ),
    ];
    let words = |text: &str| -> Vec<String> {
        text.split_whitespace()
            .map(|word| match word {
                "ID" => id.clone(),
                "FP" => FP.to_owned(),
                other => other.to_owned(),
            })
            .collect()
    };
    table
        .iter()
        .map(|(new, old, args)| {
            (
                [words(new), words(args)].concat(),
                [words(old), words(args)].concat(),
            )
        })
        .collect()
}

/// Every shared command sends the same request, plus the header on every API request (never
/// the token request), and prints the same bytes as the `model-security` command, which
/// sends no header.
fn the_shared_commands_differ_from_the_old_ones_only_in_the_header(format: &str) {
    let setup = Setup::new();
    for (new, old) in shared_commands(&setup) {
        let no_data = new.iter().any(|word| word == "delete");
        let line = |prefix: &[&str], words: &[String]| -> Vec<String> {
            let mut line: Vec<String> = prefix.iter().map(|&word| word.to_owned()).collect();
            line.extend(words.iter().cloned());
            if !no_data {
                line.extend(["--output".to_owned(), format.to_owned()]);
            }
            line
        };
        let run = |line: Vec<String>| {
            setup.server.clear_requests();
            let args: Vec<&str> = line.iter().map(String::as_str).collect();
            let run = setup.run(&args);
            run.assert_success();
            (run.stdout, run.stderr, setup.server.requests())
        };
        let scoped = run(line(&["supplychain", "--workspace", WORKSPACE], &new));
        let unscoped = run(line(&["supplychain"], &new));
        let legacy = run(line(&["model-security"], &old));
        assert_eq!(scoped.0, legacy.0, "{new:?} {format}: stdout");
        assert_eq!(scoped.1, legacy.1, "{new:?} {format}: stderr");
        assert_eq!(unscoped.0, legacy.0, "{new:?} {format}: stdout");
        let shape = |requests: &[RecordedRequest]| -> Vec<(String, String, String)> {
            requests
                .iter()
                .map(|r| (r.method.clone(), r.line(), r.body_text()))
                .collect()
        };
        assert_eq!(shape(&scoped.2), shape(&legacy.2), "{new:?}: requests");
        let mut api = 0;
        for request in &scoped.2 {
            let expected = (request.route != Route::Token).then_some(WORKSPACE);
            assert_eq!(request.header("x-workspace-id"), expected, "{new:?}");
            api += usize::from(request.route != Route::Token);
        }
        assert!(api > 0, "{new:?}: no API request");
        for request in unscoped.2.iter().chain(&legacy.2) {
            assert_eq!(request.header("x-workspace-id"), None, "{new:?}");
        }
    }
}

#[test]
fn the_shared_commands_match_the_old_ones_in_json() {
    the_shared_commands_differ_from_the_old_ones_only_in_the_header("json");
}

#[test]
fn the_shared_commands_match_the_old_ones_in_pretty() {
    the_shared_commands_differ_from_the_old_ones_only_in_the_header("pretty");
}

#[test]
fn the_shared_commands_match_the_old_ones_in_table() {
    the_shared_commands_differ_from_the_old_ones_only_in_the_header("table");
}

/// The header goes on every page of a walk and on the replay after a 401.
#[test]
fn every_page_and_every_replay_carries_the_workspace() {
    let setup = Setup::new();
    let row = |n: u64| {
        let mut row = record("COMPLETED", json!("ALLOWED"));
        row["uuid"] = json!(fx::uuid(n));
        row
    };
    let page = |n: u64| {
        Planned::json(
            200,
            &json!({"scans": [row(n)], "count_capped": false, "pagination": {"total_items": 2}}),
        )
    };
    let list = Route::ModelSecurity(Ms::ArtifactScanList);
    setup.server.push_once(list, page(1));
    setup.server.push_once(list, Planned::empty_json(401));
    setup.server.push_once(list, page(2));
    let run = setup.run(&[
        "supplychain",
        "skills",
        "list",
        "--workspace",
        WORKSPACE,
        "--all",
        "--output",
        "json",
    ]);
    run.assert_success();
    assert_eq!(run.json().as_array().unwrap().len(), 2);
    let requests = setup.server.requests_for(list);
    assert_eq!(requests.len(), 3);
    for request in &requests {
        assert_eq!(request.header("x-workspace-id"), Some(WORKSPACE));
    }
}

/// `skills inventory list` lists skills without `--artifact-type`.
#[test]
fn the_inventory_defaults_to_skills() {
    let setup = Setup::new();
    let run = setup.run(&[
        "supplychain",
        "skills",
        "inventory",
        "ls",
        "--output",
        "json",
    ]);
    run.assert_success();
    let requests = setup
        .server
        .requests_for(Route::ModelSecurity(Ms::ArtifactList));
    assert_eq!(requests[0].query_value("artifact_type"), Some("SKILL"));
}

/// A failed write names the command, the tenant and the workspace to check with.
#[test]
fn hints_name_the_surface_the_command_was_typed_on() {
    let setup = Setup::new();
    let id = fx::uuid(701);
    let update = Route::ModelSecurity(Ms::ScsgUpdate);
    setup.server.set_default(update, Planned::empty_json(502));
    let new = setup.run(&[
        "supplychain",
        "--workspace",
        WORKSPACE,
        "groups",
        "update",
        &id,
        "--name",
        "g",
    ]);
    new.assert_code(1);
    let command = setup.hint(&format!("--workspace {WORKSPACE} groups get {id}"));
    assert!(
        new.stderr.contains(&format!("Check '{command}'.")),
        "{}",
        new.stderr
    );
    let old = setup.run(&["model-security", "scsg", "update", &id, "--name", "g"]);
    old.assert_code(1);
    assert!(
        old.stderr.contains(&format!(
            "Check 'airs model-security supply-chain-groups get {id}'."
        )),
        "{}",
        old.stderr
    );
}

/// `--workspace` is refused (exit 2) where the API has no workspaces, and when malformed;
/// nothing is sent. The old commands do not know the flag.
#[test]
fn the_workspace_is_never_silently_ignored() {
    let setup = Setup::new();
    for args in [
        &["scans", "list"][..],
        &["scans"],
        &["scans", "vulnerabilities", "x"],
        &["stats"],
        &["rules", "list"],
        &["report"],
    ] {
        for position in ["before", "after"] {
            let mut line = vec!["supplychain"];
            if position == "before" {
                line.extend_from_slice(&["--workspace", WORKSPACE]);
                line.extend_from_slice(args);
            } else {
                line.extend_from_slice(args);
                line.extend_from_slice(&["--workspace", WORKSPACE]);
            }
            let run = setup.run(&line);
            run.assert_code(2);
            assert!(
                run.stderr.contains(&format!(
                    "--workspace is not supported by 'supplychain {}'",
                    args[0]
                )),
                "{line:?}: {}",
                run.stderr
            );
        }
    }
    for bad in ["", "two words", "tab\tbed", "é"] {
        let run = setup.run(&["supplychain", "--workspace", bad, "skills", "list"]);
        run.assert_code(2);
        assert!(run.stderr.contains("Invalid --workspace"), "{}", run.stderr);
    }
    let old = setup.run(&[
        "model-security",
        "artifact-scans",
        "list",
        "--workspace",
        WORKSPACE,
    ]);
    old.assert_code(2);
    assert!(setup.server.requests().is_empty());
}

/// Help shows the flag only where it works, and no longer lists the moved groups.
#[test]
fn help_shows_the_new_home() {
    let setup = Setup::new();
    let help = |args: &[&str]| setup.run(args).assert_success().stdout.clone();
    assert!(help(&["supplychain", "skills", "list", "--help"]).contains("--workspace"));
    assert!(!help(&["supplychain", "scans", "list", "--help"]).contains("--workspace"));
    let old = help(&["model-security", "--help"]);
    for name in [
        "artifact-scans",
        "artifacts",
        "supply-chain-groups",
        "artifact-overrides",
    ] {
        assert!(!old.contains(name), "{name}: {old}");
    }
    assert!(old.contains("airs supplychain"), "{old}");
    for (group, new) in [
        ("artifact-scans", "airs supplychain skills"),
        ("artifacts", "airs supplychain skills inventory"),
        ("scsg", "airs supplychain groups"),
        ("artifact-overrides", "airs supplychain overrides"),
    ] {
        let text = help(&["model-security", group, "--help"]);
        assert!(
            text.contains(new) && text.contains("10.0"),
            "{group}: {text}"
        );
    }
    let create = help(&["supplychain", "overrides", "create", "--help"]);
    assert!(
        !create.contains("BLOCK") && !create.contains("MODEL"),
        "{create}"
    );
    let lookup = help(&["supplychain", "skills", "lookup", "--help"]);
    assert!(lookup.contains("UI, SDK, CI_CD, API"), "{lookup}");
}

// ---------------------------------------------------------------------------
// skills scan
// ---------------------------------------------------------------------------

/// The whole flow: group, slot, one PUT without the token, create, poll, verdict.
#[test]
fn a_scan_uploads_creates_and_prints_the_verdict() {
    let setup = Setup::new();
    let run = setup.scan(&["--workspace", WORKSPACE]);
    run.assert_success();
    let doc = run.json();
    assert_eq!(doc["uuid"], scan_id());
    assert_eq!(doc["verdict"], "ALLOWED");
    assert_eq!(doc["status"], "PARTIALLY_COMPLETED");

    let routes: Vec<Route> = setup.server.requests().iter().map(|r| r.route).collect();
    assert_eq!(
        routes,
        [
            Route::Token,
            GROUPS,
            UPLOAD_URL,
            Route::SkillUpload,
            CREATE,
            GET
        ]
    );
    for request in setup.api_requests() {
        assert_eq!(request.header("x-workspace-id"), Some(WORKSPACE));
    }
    let put = &setup.server.requests_for(Route::SkillUpload)[0];
    assert_eq!(put.body, ZIP);
    assert_eq!(put.header("authorization"), None);
    assert_eq!(put.header("x-workspace-id"), None);
    assert_eq!(put.header("content-type"), Some("application/zip"));
    assert_eq!(
        put.header("x-goog-content-length-range"),
        Some("0,104857600")
    );
    assert_eq!(put.header("x-goog-if-generation-match"), Some("0"));
    let sent = put.headers.iter();
    let hosts: Vec<_> = sent
        .filter(|(name, _)| name.eq_ignore_ascii_case("host"))
        .collect();
    assert_eq!(hosts.len(), 1, "{hosts:?}");
    assert_eq!(
        setup.server.requests_for(CREATE)[0].body_json().unwrap(),
        json!({
            "name": "my-skill", "artifact_type": "SKILL", "channel": "API",
            "scsg_uuid": fx::uuid(801),
            "upload": {"scan_uuid": scan_id(), "checksum_crc32c": ZIP_CRC32C},
        })
    );
}

/// The scan ID is on stderr before the archive is sent.
#[test]
fn the_scan_id_is_printed_before_anything_is_submitted() {
    let setup = Setup::new();
    setup.server.push_once(Route::SkillUpload, Planned::held());
    let mut running = spawn(
        &Cli::rust(env!("CARGO_BIN_EXE_airs")),
        &setup.sandbox,
        &["supplychain", "skills", "scan", "my-skill.zip"],
        &RunOptions::new().secret(SIGNATURE),
    );
    assert!(
        setup
            .server
            .wait_for_route(Route::SkillUpload, 1, Duration::from_secs(20))
    );
    assert!(running.wait_for_stderr(&format!("Scan ID: {}", scan_id()), Duration::from_secs(5)));
    setup.server.release_held();
    running.wait().assert_success();
}

#[test]
fn a_given_group_and_name_are_used_without_listing_groups() {
    let setup = Setup::new();
    let id = fx::uuid(810);
    setup
        .scan(&["--group", &id, "--name", "Release 1"])
        .assert_success();
    assert_eq!(setup.count(GROUPS), 0);
    let body = setup.server.requests_for(CREATE)[0].body_json().unwrap();
    assert_eq!(body["scsg_uuid"], id);
    assert_eq!(body["name"], "Release 1");
    assert!(
        setup
            .api_requests()
            .iter()
            .all(|r| r.header("x-workspace-id").is_none())
    );
}

/// No group is guessed: none or several active groups stop before the upload slot.
#[test]
fn an_ambiguous_group_is_an_error_that_lists_them() {
    let setup = Setup::new();
    setup.server.set_default(
        GROUPS,
        groups(&[
            group(801, "first", "ACTIVE", false),
            group(802, "second", "ACTIVE", false),
        ]),
    );
    let run = setup.scan(&[]);
    run.assert_code(1);
    for text in [
        &fx::uuid(801),
        "first",
        &fx::uuid(802),
        "second",
        "--group <uuid>",
    ] {
        assert!(run.stderr.contains(text), "{text}: {}", run.stderr);
    }
    setup
        .server
        .set_default(GROUPS, groups(&[group(802, "pending", "PENDING", false)]));
    let run = setup.scan(&[]);
    run.assert_code(1);
    assert!(run.stderr.contains("No active"), "{}", run.stderr);
    assert_eq!(setup.count(UPLOAD_URL), 0);
}

/// A group without skill rules (model rules only) cannot judge a skill, so it is no choice.
#[test]
fn a_group_without_skill_rules_is_not_a_default() {
    let setup = Setup::new();
    let mut models = group(801, "models", "ACTIVE", false);
    models["total_skill_rule_count"] = json!(0);
    models["enabled_skill_rule_count"] = json!(0);
    setup.server.set_default(
        GROUPS,
        groups(&[models.clone(), group(802, "skills", "ACTIVE", false)]),
    );
    setup.scan(&[]).assert_success();
    let body = setup.server.requests_for(CREATE)[0].body_json().unwrap();
    assert_eq!(body["scsg_uuid"], fx::uuid(802));

    setup.server.clear_requests();
    setup.server.set_default(GROUPS, groups(&[models]));
    let run = setup.scan(&[]);
    run.assert_code(1);
    assert!(run.stderr.contains("has skill rules"), "{}", run.stderr);
    assert_eq!(setup.count(UPLOAD_URL), 0);
}

/// The API wants a child group in every new group, which only `--config` can give; the
/// documented file is sent as it is.
#[test]
fn a_skill_group_is_created_from_a_config() {
    let setup = Setup::new();
    let config = json!({
        "name": "Agent skills",
        "skill_security_groups": [{"source_type": "LOCAL"}],
    });
    std::fs::write(setup.sandbox.cwd().join("group.json"), config.to_string()).unwrap();
    setup
        .run(&["supplychain", "groups", "create", "--config", "group.json"])
        .assert_success();
    let requests = setup
        .server
        .requests_for(Route::ModelSecurity(Ms::ScsgCreate));
    assert_eq!(requests[0].body_json().unwrap(), config);
    let help = setup.run(&["supplychain", "groups", "create", "--help"]);
    assert!(
        help.stdout.contains("skill_security_groups"),
        "{}",
        help.stdout
    );
}

#[test]
fn a_dry_run_sends_nothing() {
    let setup = Setup::new();
    let run = setup.scan(&["--dry-run", "--workspace", WORKSPACE]);
    run.assert_success();
    let doc = run.json();
    assert_eq!(doc["checksum_crc32c"], ZIP_CRC32C);
    assert_eq!(doc["bytes"], ZIP.len());
    assert_eq!(doc["name"], "my-skill");
    assert_eq!(doc["workspace"], WORKSPACE);
    assert_eq!(doc["scsg_uuid"], Value::Null);
    assert!(setup.server.requests().is_empty());
}

#[test]
fn usage_and_file_errors_send_nothing() {
    let setup = Setup::new();
    let long = "n".repeat(257);
    for args in [
        &["--group", "nope"][..],
        &["--timeout", "0"],
        &["--timeout", "3601"],
        &["--timeout", "1m"],
        &["--name", ""],
        &["--name", &long],
        &["--no-wait", "--timeout", "5"],
        &["--no-wait", "--fail-on-block"],
    ] {
        setup.scan(args).assert_code(2);
    }
    std::fs::write(setup.sandbox.cwd().join("text.zip"), "not a zip").unwrap();
    std::fs::write(setup.sandbox.cwd().join("empty.zip"), "").unwrap();
    for file in ["text.zip", "empty.zip", "missing.zip", "."] {
        let run = setup.run(&["supplychain", "skills", "scan", file]);
        run.assert_code(1);
        assert!(run.stderr.contains(file), "{file}: {}", run.stderr);
        assert_eq!(run.stdout, "");
    }
    assert!(setup.server.requests().is_empty());
}

/// Each upload failure is an error that names its class, prints neither the URL nor the
/// storage answer, is not retried, and starts no scan.
#[test]
fn a_failed_upload_starts_no_scan() {
    let setup = Setup::new();
    let elsewhere = setup.server.url("/skill-upload/elsewhere");
    for (planned, expected) in [
        (
            Planned::raw(403, "text/xml", "<Error>storage detail</Error>"),
            "HTTP 403",
        ),
        (
            Planned::raw(500, "text/plain", "storage detail"),
            "HTTP 500",
        ),
        (Planned::redirect(307, &elsewhere), "HTTP 307"),
        (Planned::disconnect(), "connection"),
    ] {
        setup.server.clear_requests();
        setup.server.push_once(Route::SkillUpload, planned);
        let run = setup.scan(&["--quiet"]);
        run.assert_code(1);
        assert_eq!(run.stdout, "", "{expected}");
        assert!(run.stderr.contains(expected), "{expected}: {}", run.stderr);
        assert!(
            run.stderr.contains("No scan was started."),
            "{}",
            run.stderr
        );
        assert!(run.stderr.contains(&scan_id()), "{}", run.stderr);
        for leak in ["storage detail", "/skill-upload/", "X-Goog"] {
            assert!(!run.stderr.contains(leak), "{leak}: {}", run.stderr);
        }
        assert_eq!(
            setup.count(Route::SkillUpload),
            1,
            "{expected}: one attempt"
        );
        assert_eq!(setup.count(CREATE), 0);
    }
}

/// Only an https URL (or, for a loopback tenant, a loopback one) is uploaded to, and only
/// with headers that cannot carry a credential.
#[test]
fn an_unsafe_upload_slot_is_refused() {
    let setup = Setup::new();
    for url in [
        "http://uploads.example.test/slot?sig=x",
        "ftp://127.0.0.1/slot",
        "https://user:pw@uploads.example.test/slot",
        "not a url",
    ] {
        setup.server.set_default(UPLOAD_URL, upload_slot(url));
        let run = setup.scan(&[]);
        run.assert_code(1);
        assert!(
            run.stderr.contains("No scan was started."),
            "{}",
            run.stderr
        );
        assert!(!run.stderr.contains(url), "{}", run.stderr);
    }
    // The run's own token in the URL.
    for path in ["up?token=", "up?token=x%20", "up/x%2F"] {
        let url = setup
            .server
            .url(&format!("/skill-upload/{path}{}", Planned::BEARER));
        setup
            .server
            .set_default(UPLOAD_URL, upload_slot(&url).echoing_bearer());
        let run = setup.scan(&[]);
        run.assert_code(1);
        assert!(run.stderr.contains("upload URL"), "{}", run.stderr);
    }
    let good = setup.server.url("/skill-upload/slot");
    // "x" is not the URL's host.
    for name in [
        "Authorization",
        "cookie",
        "Transfer-Encoding",
        "Host",
        "bad name",
    ] {
        let mut slot: Value = serde_json::from_slice(&upload_slot(&good).body).unwrap();
        slot["upload_headers"][name] = json!("x");
        setup
            .server
            .set_default(UPLOAD_URL, Planned::json(200, &slot));
        setup.scan(&[]).assert_code(1);
    }
    assert_eq!(setup.count(Route::SkillUpload), 0);
    assert_eq!(setup.count(CREATE), 0);
}

/// A create whose outcome is unknown is settled by reading the scan ID; it is never sent
/// again and no second slot is used.
#[test]
fn an_unknown_create_outcome_is_resolved_by_reading_the_scan() {
    for planned in [
        Planned::empty_json(502),
        Planned::disconnect(),
        Planned::raw(201, "application/json", "{not json"),
    ] {
        let setup = Setup::new();
        setup.server.push_once(CREATE, planned);
        let run = setup.scan(&["--workspace", WORKSPACE]);
        run.assert_success();
        assert_eq!(run.json()["verdict"], "ALLOWED");
        assert_eq!(setup.count(CREATE), 1);
        assert_eq!(setup.count(UPLOAD_URL), 1);
        for request in setup.api_requests() {
            assert_eq!(request.header("x-workspace-id"), Some(WORKSPACE));
        }
    }
}

#[test]
fn an_unresolved_create_outcome_is_a_failure_that_names_the_scan() {
    let setup = Setup::new();
    setup.server.push_once(CREATE, Planned::empty_json(502));
    setup.server.set_default(GET, Planned::empty_json(404));
    let run = setup.scan(&["--workspace", WORKSPACE]);
    run.assert_code(1);
    assert_eq!(run.stdout, "");
    let command = setup.hint(&format!("--workspace {WORKSPACE} skills get {}", scan_id()));
    assert!(run.stderr.contains("Outcome unknown"), "{}", run.stderr);
    // The same command would scan again.
    assert!(!run.stderr.contains("Re-run"), "{}", run.stderr);
    assert!(run.stderr.contains(&command), "{}", run.stderr);
    assert_eq!(setup.count(CREATE), 1);
    assert!(setup.count(GET) > 1, "an eventually visible scan gets time");
}

/// A definite rejection is not looked up.
#[test]
fn a_rejected_create_is_an_error() {
    let setup = Setup::new();
    setup.server.push_once(CREATE, Planned::empty_json(422));
    let run = setup.scan(&["--quiet"]);
    run.assert_code(1);
    for text in ["No scan was started.", &scan_id()] {
        assert!(run.stderr.contains(text), "{text}: {}", run.stderr);
    }
    assert_eq!(setup.count(GET), 0);
    assert_eq!(setup.count(CREATE), 1);
}

/// The answer must be about the uploaded archive.
#[test]
fn another_scans_answer_is_not_this_scans_verdict() {
    let setup = Setup::new();
    let mut other = record("COMPLETED", json!("ALLOWED"));
    other["uuid"] = json!(fx::uuid(999));
    setup.server.set_default(GET, Planned::json(200, &other));
    let run = setup.scan(&[]);
    run.assert_code(1);
    assert!(!run.stdout.contains("ALLOWED"), "{}", run.stdout);
}

#[test]
fn a_blocked_verdict_is_printed_and_fails_only_when_asked() {
    let setup = Setup::new();
    setup
        .server
        .set_default(GET, answer("COMPLETED", json!("BLOCKED")));
    let run = setup.scan(&[]);
    run.assert_success();
    assert_eq!(run.json()["verdict"], "BLOCKED");
    let run = setup.scan(&["--fail-on-block"]);
    run.assert_code(1);
    assert_eq!(run.json()["verdict"], "BLOCKED", "still printed");
    assert!(run.stderr.contains("BLOCKED"), "{}", run.stderr);
    let quiet = setup.scan(&["--fail-on-block", "--quiet"]);
    quiet.assert_code(1);
    assert_eq!(quiet.json()["verdict"], "BLOCKED");
    let next = setup.hint(&format!("skills violations {}", scan_id()));
    assert!(quiet.stderr.contains(&next), "{}", quiet.stderr);
}

/// A create answer that already holds the verdict needs no read.
#[test]
fn a_verdict_in_the_create_answer_is_used() {
    let setup = Setup::new();
    setup
        .server
        .set_default(CREATE, answer("COMPLETED", json!("BLOCKED")));
    setup.server.set_default(GET, Planned::empty_json(500));
    let run = setup.scan(&["--fail-on-block"]);
    run.assert_code(1);
    assert_eq!(run.json()["verdict"], "BLOCKED");
    assert_eq!(setup.count(GET), 0);
}

/// A scan that ended without a usable verdict is printed and fails, with or without
/// `--fail-on-block`.
#[test]
fn no_verdict_never_looks_like_a_pass() {
    let setup = Setup::new();
    for planned in [
        answer("FAILED", Value::Null),
        answer("FAILED", json!("ALLOWED")),
        answer("COMPLETED", Value::Null),
        answer("COMPLETED", json!("ERROR")),
        answer("COMPLETED", json!("SOMETHING_NEW")),
        batch("COMPLETED", [2, 1, 1, 0, 1]),
        batch("COMPLETED", [2, 1, 0, 0, 1]),
        batch("COMPLETED", [0, 0, 0, 0, 0]),
    ] {
        setup.server.set_default(GET, planned.clone());
        let run = setup.scan(&[]);
        run.assert_code(1);
        assert_eq!(run.json()["verdict"], "NONE", "{planned:?}");
        assert!(run.stderr.contains(&scan_id()), "{}", run.stderr);
    }
}

/// A batch passes only when every skill in it does.
#[test]
fn a_batch_takes_the_worst_verdict() {
    let setup = Setup::new();
    for (counts, verdict, code) in [
        ([2, 2, 0, 0, 2], "ALLOWED", 0),
        ([3, 3, 0, 1, 2], "BLOCKED", 0),
        ([3, 2, 1, 1, 1], "BLOCKED", 1),
    ] {
        setup.server.set_default(GET, batch("COMPLETED", counts));
        let run = setup.scan(&[]);
        run.assert_code(code);
        assert_eq!(run.json()["verdict"], verdict, "{counts:?}");
        if code == 0 && verdict == "BLOCKED" {
            let next = setup.hint(&format!("skills list --parent-uuid {}", scan_id()));
            assert!(run.stderr.contains(&next), "{}", run.stderr);
        }
    }
}

#[test]
fn a_timeout_prints_the_running_scan_and_fails() {
    let setup = Setup::new();
    setup
        .server
        .set_default(GET, answer("ANALYZING", Value::Null));
    let run = setup.scan(&["--timeout", "1"]);
    run.assert_code(1);
    assert_eq!(run.json()["verdict"], "PENDING");
    assert!(run.stderr.contains("within 1 second"), "{}", run.stderr);
    assert!(
        run.stderr
            .contains(&setup.hint(&format!("skills get {}", scan_id()))),
        "{}",
        run.stderr
    );
}

/// `--timeout` also ends a read that is in progress, and the SDK's retries of one.
#[test]
fn the_timeout_bounds_every_read() {
    for (planned, detail) in [
        (Planned::hang(), "Check it with"),
        (Planned::empty_json(503), "Check it with"),
        (
            Planned::empty_json(429).with_retry_after(30),
            "Check it with",
        ),
        (Planned::empty_json(500), "The last read failed: "),
    ] {
        let setup = Setup::new();
        setup.server.set_default(GET, planned);
        let run = setup.scan(&["--timeout", "1"]);
        run.assert_code(1);
        assert_eq!(run.json()["verdict"], "PENDING");
        for text in ["has no verdict within 1 second", detail] {
            assert!(run.stderr.contains(text), "{text}: {}", run.stderr);
        }
        assert!(
            run.elapsed < Duration::from_secs(30),
            "{detail}: {:?}",
            run.elapsed
        );
    }
}

/// The wait goes on until the verdict is final, past a scan that is not visible yet and a
/// read that failed.
#[test]
fn the_wait_polls_until_the_verdict() {
    for planned in [
        answer("ANALYZING", json!("PENDING")),
        answer("PARTIALLY_COMPLETED", json!("ERROR")),
        Planned::empty_json(404),
        Planned::empty_json(500),
    ] {
        let setup = Setup::new();
        setup.server.push_once(GET, planned.clone());
        let run = setup.scan(&[]);
        run.assert_success();
        assert_eq!(run.json()["verdict"], "ALLOWED", "{planned:?}");
        assert_eq!(setup.count(GET), 2, "{planned:?}");
    }
}

/// Reads that keep failing end the wait before the timeout.
#[test]
fn a_fourth_failed_poll_in_a_row_is_a_failure() {
    let setup = Setup::new();
    setup.server.set_default(GET, Planned::empty_json(500));
    let run = setup.scan(&[]);
    run.assert_code(1);
    assert_eq!(run.json()["verdict"], "PENDING");
    assert_eq!(setup.count(GET), 4);
    assert!(run.stderr.contains("HTTP 500"), "{}", run.stderr);
    assert!(
        run.stderr.contains(&setup.hint("skills get")),
        "{}",
        run.stderr
    );
}

/// A refused read ends the wait at once and is not a verdict; the last known record is
/// printed.
#[test]
fn a_failed_poll_is_a_failure() {
    let setup = Setup::new();
    setup.server.set_default(GET, Planned::empty_json(403));
    let run = setup.scan(&[]);
    run.assert_code(1);
    assert_eq!(run.json()["verdict"], "PENDING");
    assert!(run.stderr.contains("HTTP 403"), "{}", run.stderr);
    assert!(
        run.stderr.contains(&setup.hint("skills get")),
        "{}",
        run.stderr
    );
}

#[test]
fn no_wait_prints_the_submitted_scan() {
    let setup = Setup::new();
    let run = setup.scan(&["--no-wait"]);
    run.assert_success();
    assert_eq!(run.json()["verdict"], "PENDING");
    assert_eq!(setup.count(GET), 0);
    assert!(
        run.stderr.contains(&setup.hint("skills get")),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("eval_outcome"), "{}", run.stderr);
    setup
        .server
        .set_default(CREATE, answer("PARTIALLY_COMPLETED", json!("ALLOWED")));
    let run = setup.scan(&["--no-wait"]);
    run.assert_success();
    assert_eq!(run.json()["verdict"], "ALLOWED");
    assert!(!run.stderr.contains("skills get"), "{}", run.stderr);
    setup
        .server
        .set_default(CREATE, answer("FAILED", Value::Null));
    setup.scan(&["--no-wait"]).assert_code(1);
}

/// The API log has the workspace header's name, and neither its value nor the signed URL.
#[test]
fn the_debug_log_holds_no_signed_url() {
    let setup = Setup::new();
    run(
        &Cli::rust(env!("CARGO_BIN_EXE_airs")),
        &setup.sandbox,
        &[
            "--debug",
            "supplychain",
            "--workspace",
            WORKSPACE,
            "skills",
            "scan",
            "my-skill.zip",
        ],
        &RunOptions::new()
            .secret(SIGNATURE)
            .allow_writes_under("home/.local"),
    )
    .assert_success();
    let mut logs = String::new();
    let mut dirs = vec![setup.sandbox.root().to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "jsonl") {
                logs.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }
    assert!(logs.contains("x-workspace-id"), "{logs}");
    for leak in [WORKSPACE, SIGNATURE, "skill-upload"] {
        assert!(!logs.contains(leak), "{leak}");
    }
}

/// An interruption says whether a scan exists.
#[test]
fn an_interruption_says_whether_a_scan_was_started() {
    for (held, expected) in [
        (Route::SkillUpload, "no scan was started".to_owned()),
        (CREATE, format!("scan {} may have been started", scan_id())),
        (GET, format!("scan {} was started", scan_id())),
    ] {
        let setup = Setup::new();
        setup.server.push_once(held, Planned::held());
        let running = spawn(
            &Cli::rust(env!("CARGO_BIN_EXE_airs")),
            &setup.sandbox,
            &["supplychain", "skills", "scan", "my-skill.zip"],
            &RunOptions::new().secret(SIGNATURE).expect_signal(),
        );
        assert!(
            setup
                .server
                .wait_for_route(held, 1, Duration::from_secs(20))
        );
        running.send_signal("INT");
        let run = running.wait();
        run.assert_code(130);
        assert!(run.stderr.contains(&expected), "{held}: {}", run.stderr);
        assert_eq!(run.stdout, "");
        setup.server.release_held();
    }
}

/// A verdict that could not be written is not lost: the failure names the scan.
#[test]
fn lost_output_names_the_scan() {
    let setup = Setup::new();
    let run = run(
        &Cli::rust(env!("CARGO_BIN_EXE_airs")),
        &setup.sandbox,
        &["supplychain", "skills", "scan", "my-skill.zip"],
        &RunOptions::new().secret(SIGNATURE).full_stdout(),
    );
    run.assert_code(1);
    assert!(
        run.stderr
            .contains(&setup.hint(&format!("skills get {}", scan_id()))),
        "{}",
        run.stderr
    );
}
