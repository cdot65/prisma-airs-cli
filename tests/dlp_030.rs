//! Executable acceptance tests for the 8 DLP command families added with `scm-sdk 0.3.0`:
//! - `runtime dlp peripherals` (5 ops)
//! - `runtime dlp ocr` (2 ops)
//! - `runtime dlp reports` (1 op)
//! - `runtime dlp endpoint-policies` (6 ops)
//! - `runtime dlp document-types` (6 ops, including multipart upload)
//! - `runtime dlp edm-datasets` (3 ops)
//! - `runtime dlp incidents` (5 ops, `/v4/api/incidents`)
//! - `runtime dlp legacy-incidents` (9 ops, deprecated `/v1` & `/v2` routes)

use airs_test_harness::{
    Cli, Dl, FixtureServer, RecordedRequest, Route, Run, RunOptions, Sandbox, multipart, run,
};
use serde_json::json;

const TSG: &str = "100";

fn rust() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

struct Fx {
    server: FixtureServer,
    sandbox: Sandbox,
}

fn fx() -> Fx {
    let server = FixtureServer::start();
    server.seed_dlp();
    let sandbox = Sandbox::new();
    let tenant = sandbox.add_fixture_tenant(&server, "prod", TSG);
    sandbox.register(&[&tenant], Some("prod"));
    Fx { server, sandbox }
}

impl Fx {
    fn dlp(&self, args: &[&str]) -> Run {
        let mut full = vec!["runtime", "dlp"];
        full.extend_from_slice(args);
        let out = run(&rust(), &self.sandbox, &full, &RunOptions::new());
        self.server.assert_no_unknown_routes();
        out
    }

    fn api(&self) -> Vec<String> {
        self.server
            .requests()
            .iter()
            .filter(|request| request.route != Route::Token)
            .map(RecordedRequest::line)
            .collect()
    }

    fn clear(&self) {
        self.server.clear_requests();
    }
}

#[test]
fn peripherals_ocr_and_reports_cover_all_operations() {
    let f = fx();

    // Peripherals: list, get, create, replace, delete
    let list = f.dlp(&[
        "peripherals",
        "list",
        "--peripheral-type",
        "usb",
        "--with-groups",
        "true",
        "--output",
        "json",
    ]);
    list.assert_success();
    assert_eq!(list.json()[0]["id"], "per-1");
    assert_eq!(
        f.api(),
        ["GET /dlp/v2/api/peripherals?peripheral-type=usb&with-groups=true"]
    );

    f.clear();
    let get = f.dlp(&["peripherals", "get", "per-1", "--output", "json"]);
    get.assert_success();
    assert_eq!(get.json()["id"], "per-1");
    assert_eq!(f.api(), ["GET /dlp/v2/api/peripherals/per-1"]);

    f.clear();
    let body = json!({"type": "usb", "name": "Corp USB"}).to_string();
    let created = f.dlp(&["peripherals", "create", "--body", &body, "--output", "json"]);
    created.assert_success();
    assert_eq!(created.json()["id"], "per-new-1");
    assert_eq!(f.api(), ["POST /dlp/v2/api/peripherals"]);

    f.clear();
    let replaced = f.dlp(&[
        "peripherals",
        "replace",
        "per-1",
        "--body",
        &body,
        "--force",
        "--output",
        "json",
    ]);
    replaced.assert_success();
    assert_eq!(replaced.json()["id"], "per-1");
    assert_eq!(f.api(), ["PUT /dlp/v2/api/peripherals/per-1"]);

    f.clear();
    let deleted = f.dlp(&["peripherals", "delete", "per-1", "--force"]);
    deleted.assert_success();
    assert!(
        deleted.stderr.contains("deleted per-1"),
        "{}",
        deleted.stderr
    );
    assert_eq!(f.api(), ["DELETE /dlp/v2/api/peripherals/per-1"]);

    // OCR: get, update
    f.clear();
    let ocr_get = f.dlp(&["ocr", "get", "--target-service", "gpcs", "--output", "json"]);
    ocr_get.assert_success();
    assert_eq!(ocr_get.json()["ocr_enablement"], "ENABLED");
    assert_eq!(ocr_get.json()["service_name"], "gpcs");
    assert_eq!(f.api(), ["GET /dlp/v2/api/ocr?target-service-name=gpcs"]);

    f.clear();
    let ocr_upd = f.dlp(&[
        "ocr",
        "update",
        "--target-service",
        "gpcs",
        "--enablement",
        "REQUESTED",
    ]);
    ocr_upd.assert_success();
    assert!(
        ocr_upd.stderr.contains("updated OCR enablement"),
        "{}",
        ocr_upd.stderr
    );
    assert_eq!(f.api(), ["PUT /dlp/v2/api/ocr"]);
    let sent = f.server.dl_requests(Dl::OcrUpdate)[0].body_json().unwrap();
    assert_eq!(sent["target_service_name"], "gpcs");
    assert_eq!(sent["ocr_enablement"], "REQUESTED");

    // Reports: get
    f.clear();
    let report = f.dlp(&[
        "reports",
        "get",
        "rep-42",
        "--fetch-snippets",
        "--output",
        "json",
    ]);
    report.assert_success();
    assert_eq!(report.json()["report_id"], "rep-42");
    assert_eq!(
        f.api(),
        ["GET /dlp/v1/public/report/rep-42?fetchSnippets=true"]
    );
}

#[test]
fn endpoint_policies_document_types_and_edm_datasets_cover_all_operations() {
    let f = fx();

    // Endpoint policies: list, get, create, replace, patch, delete
    let list = f.dlp(&[
        "endpoint-policies",
        "list",
        "--enabled",
        "true",
        "--output",
        "json",
    ]);
    list.assert_success();
    assert_eq!(list.json()[0]["id"], "ep-1");
    assert_eq!(f.api(), ["GET /dlp/v2/api/endpoint-policies?enabled=true"]);

    f.clear();
    let get = f.dlp(&["endpoint-policies", "get", "ep-1", "--output", "json"]);
    get.assert_success();
    assert_eq!(get.json()["id"], "ep-1");
    assert_eq!(f.api(), ["GET /dlp/v2/api/endpoint-policies/ep-1"]);

    let ep_body = json!({
        "name": "Block USB",
        "type": "endpoint_peripheral_control",
        "severity": "informational",
        "enabled": true,
        "scope": {},
        "response": {}
    })
    .to_string();

    f.clear();
    let created = f.dlp(&[
        "endpoint-policies",
        "create",
        "--body",
        &ep_body,
        "--output",
        "json",
    ]);
    created.assert_success();
    assert_eq!(created.json()["id"], "ep-new-1");
    assert_eq!(f.api(), ["POST /dlp/v2/api/endpoint-policies"]);

    f.clear();
    let replaced = f.dlp(&[
        "endpoint-policies",
        "replace",
        "ep-1",
        "--body",
        &ep_body,
        "--force",
        "--output",
        "json",
    ]);
    replaced.assert_success();
    assert_eq!(replaced.json()["id"], "ep-1");
    assert_eq!(f.api(), ["PUT /dlp/v2/api/endpoint-policies/ep-1"]);

    f.clear();
    let patched = f.dlp(&[
        "endpoint-policies",
        "patch",
        "ep-1",
        "--body",
        &ep_body,
        "--output",
        "json",
    ]);
    patched.assert_success();
    assert_eq!(patched.json()["id"], "ep-1");
    assert_eq!(f.api(), ["PATCH /dlp/v2/api/endpoint-policies/ep-1"]);
    let patch_req = &f.server.dl_requests(Dl::EndpointPoliciesPatch)[0];
    assert!(
        patch_req
            .header("content-type")
            .unwrap_or_default()
            .starts_with("application/merge-patch+json")
    );

    f.clear();
    let deleted = f.dlp(&["endpoint-policies", "delete", "ep-1", "--force"]);
    deleted.assert_success();
    assert_eq!(f.api(), ["DELETE /dlp/v2/api/endpoint-policies/ep-1"]);

    // Document types: list, get, create (multipart), replace, patch, delete
    f.clear();
    let dt_list = f.dlp(&["document-types", "list", "--all", "--output", "json"]);
    dt_list.assert_success();
    assert_eq!(dt_list.json()[0]["id"], "dt-1");
    assert_eq!(f.api(), ["GET /dlp/v2/api/document-types?page=0&size=50"]);

    f.clear();
    let dt_get = f.dlp(&["document-types", "get", "dt-1", "--output", "json"]);
    dt_get.assert_success();
    assert_eq!(dt_get.json()["id"], "dt-1");

    let sample_file = f.sandbox.tmp().join("sample.txt");
    let pos_file = f.sandbox.tmp().join("pos.txt");
    let neg_file = f.sandbox.tmp().join("neg.txt");
    std::fs::write(&sample_file, b"synthetic primary doc").unwrap();
    std::fs::write(&pos_file, b"synthetic positive").unwrap();
    std::fs::write(&neg_file, b"synthetic negative").unwrap();
    let dt_body = json!({
        "name": "Board Deck",
        "category": "Confidential",
        "original_file_name": "board.txt",
        "detection_technique": "document_fingerprint"
    })
    .to_string();

    f.clear();
    let dt_create = f.dlp(&[
        "document-types",
        "create",
        "--body",
        &dt_body,
        "--file",
        &sample_file.display().to_string(),
        "--positive",
        &pos_file.display().to_string(),
        "--negative",
        &neg_file.display().to_string(),
        "--output",
        "json",
    ]);
    dt_create.assert_success();
    assert_eq!(dt_create.json()["id"], "dt-new-1");
    let create_req = &f.server.dl_requests(Dl::DocumentTypesCreate)[0];
    let parsed = multipart(create_req).expect("valid multipart upload");
    let names: Vec<&str> = parsed.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["json", "file", "positive", "negative"]);
    assert_eq!(parsed.parts[1].filename.as_deref(), Some("board.txt"));

    f.clear();
    let dt_replace = f.dlp(&[
        "document-types",
        "replace",
        "dt-1",
        "--body",
        &dt_body,
        "--force",
        "--output",
        "json",
    ]);
    dt_replace.assert_success();
    assert_eq!(dt_replace.json()["id"], "dt-1");
    assert_eq!(f.api(), ["PUT /dlp/v2/api/document-types/dt-1"]);

    f.clear();
    let dt_patch = f.dlp(&[
        "document-types",
        "patch",
        "dt-1",
        "--body",
        &dt_body,
        "--output",
        "json",
    ]);
    dt_patch.assert_success();
    assert_eq!(dt_patch.json()["id"], "dt-1");
    assert_eq!(f.api(), ["PATCH /dlp/v2/api/document-types/dt-1"]);

    f.clear();
    let dt_delete = f.dlp(&["document-types", "delete", "dt-1", "--force"]);
    dt_delete.assert_success();
    assert_eq!(f.api(), ["DELETE /dlp/v2/api/document-types/dt-1"]);

    // EDM datasets: list, get, delete
    f.clear();
    let edm_list = f.dlp(&["edm-datasets", "list", "--output", "json"]);
    edm_list.assert_success();
    assert_eq!(edm_list.json()[0]["id"], "edm-1");
    assert_eq!(f.api(), ["GET /dlp/v2/api/edm-datasets"]);

    f.clear();
    let edm_get = f.dlp(&["edm-datasets", "get", "edm-1", "--output", "json"]);
    edm_get.assert_success();
    assert_eq!(edm_get.json()["id"], "edm-1");
    assert_eq!(f.api(), ["GET /dlp/v2/api/edm-datasets/edm-1"]);

    f.clear();
    let edm_delete = f.dlp(&["edm-datasets", "delete", "edm-1", "--force"]);
    edm_delete.assert_success();
    assert_eq!(f.api(), ["DELETE /dlp/v2/api/edm-datasets/edm-1"]);
}

#[test]
fn incidents_and_legacy_incidents_cover_all_operations_and_deprecation() {
    let f = fx();

    // Incidents v4: query, results, get, export, update
    let query = f.dlp(&[
        "incidents",
        "query",
        "--time-range",
        "HOUR_1",
        "--include-data-profiles",
        "--output",
        "json",
    ]);
    query.assert_success();
    assert_eq!(query.json()["query_token"], "qtok-1");
    assert_eq!(
        f.api(),
        ["POST /dlp/v4/api/incidents?include_data_profiles=true"]
    );

    f.clear();
    let results = f.dlp(&[
        "incidents",
        "results",
        "--token",
        "qtok-1",
        "--offset",
        "0",
        "--page-size",
        "25",
        "--include-data-profiles",
        "--output",
        "json",
    ]);
    results.assert_success();
    assert_eq!(results.json()["rows"][0]["incident_id"], "inc-1");
    assert_eq!(
        f.api(),
        ["GET /dlp/v4/api/incidents?token=qtok-1&offset=0&pageSize=25&include_data_profiles=true"]
    );

    f.clear();
    let get = f.dlp(&[
        "incidents",
        "get",
        "inc-1",
        "--include-snippets",
        "--output",
        "json",
    ]);
    get.assert_success();
    assert_eq!(get.json()["rows"][0]["id"], "inc-1");
    assert_eq!(
        f.api(),
        ["GET /dlp/v4/api/incidents/inc-1?includeSnippets=true"]
    );

    f.clear();
    let export = f.dlp(&[
        "incidents",
        "export",
        "--time-range",
        "HOUR_1",
        "--output",
        "json",
    ]);
    export.assert_success();
    assert_eq!(
        export.json()["download_url"],
        "https://downloads.example.test/incidents-export.csv?sig=synthetic"
    );
    assert_eq!(f.api(), ["POST /dlp/v4/api/incidents/download"]);

    f.clear();
    let upd_body = json!({
        "incident_ids": ["550e8400-e29b-41d4-a716-000000000007"],
        "update_details": {"notes": "triaged"}
    })
    .to_string();
    let updated = f.dlp(&[
        "incidents",
        "update",
        "--body",
        &upd_body,
        "--force",
        "--output",
        "json",
    ]);
    updated.assert_success();
    assert_eq!(updated.json()["success"], 1);
    assert_eq!(f.api(), ["POST /dlp/v4/api/incidents/management"]);

    // Legacy incidents (9 ops + deprecation warning even with --quiet)
    f.clear();
    let leg_list = run(
        &rust(),
        &f.sandbox,
        &[
            "--quiet",
            "runtime",
            "dlp",
            "legacy-incidents",
            "list",
            "--channel",
            "ngfw",
            "--region",
            "us",
            "--ascending",
            "false",
            "--page-number",
            "0",
            "--page-size",
            "10",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    leg_list.assert_success();
    assert!(
        leg_list.stderr.contains("legacy-incidents")
            && leg_list
                .stderr
                .contains("prefer 'airs runtime dlp incidents'"),
        "{}",
        leg_list.stderr
    );
    assert_eq!(
        leg_list.json()["resources"][0]["incident_id"],
        "550e8400-e29b-41d4-a716-000000000007"
    );
    assert_eq!(
        f.api(),
        [
            "GET /dlp/v2/api/incidents?ascending=false&channel=ngfw&page_number=0&page_size=10&region=us"
        ]
    );

    f.clear();
    let leg_get = f.dlp(&[
        "legacy-incidents",
        "get",
        "inc-leg-1",
        "--region",
        "us",
        "--output",
        "json",
    ]);
    leg_get.assert_success();
    assert_eq!(leg_get.json()["incident_id"], "inc-leg-1");
    assert_eq!(f.api(), ["GET /dlp/v2/api/incidents/inc-leg-1?region=us"]);

    f.clear();
    let set_assignee = f.dlp(&[
        "legacy-incidents",
        "set-assignee",
        "inc-leg-1",
        "--assignee",
        "analyst-1",
        "--region",
        "us",
    ]);
    set_assignee.assert_success();
    assert_eq!(
        f.api(),
        ["PUT /dlp/v1/api/incidents/inc-leg-1/assignee?region=us"]
    );

    f.clear();
    let set_notes = f.dlp(&[
        "legacy-incidents",
        "set-notes",
        "inc-leg-1",
        "--notes",
        "investigating",
        "--region",
        "us",
    ]);
    set_notes.assert_success();
    assert_eq!(
        f.api(),
        ["PUT /dlp/v1/api/incidents/inc-leg-1/notes?region=us"]
    );

    f.clear();
    let del_notes = f.dlp(&[
        "legacy-incidents",
        "delete-notes",
        "inc-leg-1",
        "--region",
        "us",
        "--force",
    ]);
    del_notes.assert_success();
    assert_eq!(
        f.api(),
        ["DELETE /dlp/v1/api/incidents/inc-leg-1/notes?region=us"]
    );

    f.clear();
    let set_status = f.dlp(&[
        "legacy-incidents",
        "set-resolution-status",
        "inc-leg-1",
        "--status",
        "RESOLVED",
        "--region",
        "us",
    ]);
    set_status.assert_success();
    assert_eq!(
        f.api(),
        ["PUT /dlp/v1/api/incidents/inc-leg-1/resolution-status?region=us"]
    );

    f.clear();
    let assignees = f.dlp(&["legacy-incidents", "list-assignees", "--output", "json"]);
    assignees.assert_success();
    assert_eq!(assignees.json()[0]["emailAddress"], "analyst@example.test");
    assert_eq!(f.api(), ["GET /dlp/v1/api/incidents/assignee"]);

    f.clear();
    let assignee_body = json!({
        "emailAddress": "analyst@example.test",
        "firstName": "Ada",
        "lastName": "Lovelace",
        "status": "ACTIVE"
    })
    .to_string();
    let save_assignee = f.dlp(&[
        "legacy-incidents",
        "save-assignee",
        "--body",
        &assignee_body,
    ]);
    save_assignee.assert_success();
    assert_eq!(f.api(), ["PUT /dlp/v1/api/incidents/assignee"]);

    f.clear();
    let get_assignee = f.dlp(&[
        "legacy-incidents",
        "get-assignee",
        "asg-1",
        "--output",
        "json",
    ]);
    get_assignee.assert_success();
    assert_eq!(get_assignee.json()["id"], "asg-1");
    assert_eq!(f.api(), ["GET /dlp/v1/api/incidents/assignee/asg-1"]);
}

#[test]
fn local_validation_and_confirmation_gates_refuse_before_network() {
    let f = fx();

    let ep_body = json!({
        "name": "Block USB",
        "type": "endpoint_peripheral_control",
        "severity": "informational",
        "enabled": true,
        "scope": {},
        "response": {}
    })
    .to_string();
    let per_body = json!({"type": "usb", "name": "Corp USB"}).to_string();
    let upd_body = json!({
        "incident_ids": ["550e8400-e29b-41d4-a716-000000000007"],
        "update_details": {}
    })
    .to_string();

    for args in [
        vec!["peripherals", "delete", "per-1"],
        vec!["peripherals", "replace", "per-1", "--body", &per_body],
        vec!["endpoint-policies", "delete", "ep-1"],
        vec!["endpoint-policies", "replace", "ep-1", "--body", &ep_body],
        vec!["document-types", "delete", "dt-1"],
        vec!["edm-datasets", "delete", "edm-1"],
        vec!["incidents", "update", "--body", &upd_body],
        vec!["legacy-incidents", "delete-notes", "inc-1"],
        vec!["incidents", "get", "download"],
        vec!["incidents", "get", "management"],
        vec!["incidents", "results", "--token", "t", "--page-size", "0"],
        vec![
            "legacy-incidents",
            "set-assignee",
            "assignee",
            "--assignee",
            "a",
        ],
        vec!["endpoint-policies", "list", "--enabled", "maybe"],
        vec!["peripherals", "list", "--with-groups", "nope"],
        vec!["ocr", "update"],
    ] {
        let out = f.dlp(&args);
        out.assert_code(2);
    }

    assert!(
        f.server.requests().is_empty(),
        "no network requests on local usage failures: {:?}",
        f.server.requests()
    );
}
