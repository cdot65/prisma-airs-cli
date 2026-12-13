//! Integration tests for scm-sdk 0.3.0 / 0.2.5 AI Gateway command surfaces:
//! - Egress allowlist CRUD (`airs gateway egress-allowlist`)
//! - Integration & MCP integration tags and filtered listing (`list_with_options`, `mcp_tags_filter`)
//! - Runtime inference `messages`, `count-tokens`, and `decisions`

use airs_test_harness::fixtures::gateway as fx;
use airs_test_harness::{Cli, FixtureServer, Gw, RunOptions, Sandbox, run};
use serde_json::json;

const TSG: &str = "100";

fn rust() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn setup() -> (FixtureServer, Sandbox) {
    let server = FixtureServer::start();
    server.seed_gateway();
    let sandbox = Sandbox::new();
    let tenant = sandbox.add_fixture_tenant_with(&server, "prod", TSG, |config| {
        config
            .set("aiGwInferenceApiKey", fx::INFERENCE_KEY)
            .set("aiGwInferenceModel", fx::INFERENCE_MODEL)
            .set("aiGwEmbeddingModel", fx::EMBEDDING_MODEL);
    });
    sandbox.register(&[&tenant], Some("prod"));
    (server, sandbox)
}

#[test]
fn egress_allowlist_crud_lifecycle() {
    let (server, sandbox) = setup();
    let seeded_id = fx::uuid(70);

    // List with search and paging parameters.
    let list = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "egress-allowlist",
            "ls",
            "--search",
            "example",
            "--current-page",
            "0",
            "--page-size",
            "10",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    list.assert_success();
    assert_eq!(list.json()[0]["domain"], "api.example.com");
    let list_reqs = server.gw_requests(Gw::EgressAllowlistList);
    assert_eq!(list_reqs.len(), 1);
    assert_eq!(list_reqs[0].query_value("search"), Some("example"));
    assert_eq!(list_reqs[0].query_value("current_page"), Some("0"));
    assert_eq!(list_reqs[0].query_value("page_size"), Some("10"));

    // Get seeded entry.
    let get = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "egress-allowlist",
            "get",
            &seeded_id,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    get.assert_success();
    assert_eq!(get.json()["domain"], "api.example.com");

    // Create a new entry.
    let created = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "egress-allowlist",
            "create",
            "--domain",
            "partner.example.org",
            "--description",
            "Partner API",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    created.assert_success();
    let new_id = created.json()["id"].as_str().unwrap().to_owned();
    let create_reqs = server.gw_requests(Gw::EgressAllowlistCreate);
    assert_eq!(create_reqs.len(), 1);
    assert_eq!(
        create_reqs[0].body_json().unwrap(),
        json!({"domain": "partner.example.org", "description": "Partner API"})
    );

    // Update domain and clear description to null.
    let updated = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "egress-allowlist",
            "update",
            &new_id,
            "--domain",
            "updated.example.org",
            "--clear-description",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    updated.assert_success();
    let update_reqs = server.gw_requests(Gw::EgressAllowlistUpdate);
    assert_eq!(update_reqs.len(), 1);
    assert_eq!(
        update_reqs[0].body_json().unwrap(),
        json!({"domain": "updated.example.org", "description": null})
    );

    // Non-interactive delete refuses without --force.
    let refused = run(
        &rust(),
        &sandbox,
        &["gateway", "egress-allowlist", "delete", &new_id],
        &RunOptions::new(),
    );
    refused.assert_code(2);
    assert!(refused.stderr.contains("--force"), "{}", refused.stderr);

    // Delete with --force removes it.
    let deleted = run(
        &rust(),
        &sandbox,
        &["gateway", "egress-allowlist", "rm", &new_id, "--force"],
        &RunOptions::new(),
    );
    deleted.assert_success();
    assert!(deleted.stdout.is_empty());
    assert_eq!(server.gw_requests(Gw::EgressAllowlistDelete).len(), 1);

    // Conflicting --description and --clear-description fails locally.
    let conflict = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "egress-allowlist",
            "update",
            &seeded_id,
            "--description",
            "x",
            "--clear-description",
        ],
        &RunOptions::new(),
    );
    conflict.assert_code(2);
}

#[test]
fn integrations_and_mcp_tags_and_filtered_lists() {
    let (server, sandbox) = setup();
    let ws = fx::uuid(1);
    let org_uuid = fx::uuid(fx::ORGANISATION);
    let integration_id = fx::uuid(fx::INTEGRATION);
    let mcp_id = fx::uuid(fx::MCP_INTEGRATION);

    // Filtered integrations list sends list_with_options query including sorted JSON tags.
    let int_list = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "integrations",
            "list",
            "--current-page",
            "0",
            "--page-size",
            "10",
            "--workspace",
            &ws,
            "--type",
            "organisation",
            "--tag",
            "team=sec",
            "--tag",
            "env=prod",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    int_list.assert_success();
    let reqs = server.gw_requests(Gw::Integrations);
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].query_value("current_page"), Some("0"));
    assert_eq!(reqs[0].query_value("page_size"), Some("10"));
    assert_eq!(reqs[0].query_value("workspace_id"), Some(ws.as_str()));
    assert_eq!(reqs[0].query_value("type"), Some("organisation"));
    assert_eq!(
        reqs[0].query_value("tags"),
        Some(r#"{"env":"prod","team":"sec"}"#)
    );

    // Integration create with --tag and update with --clear-tags.
    let int_create = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "integrations",
            "create",
            "--ai-provider-id",
            &fx::uuid(fx::CATALOG_PROVIDER),
            "--name",
            "Tagged OpenAI",
            "--slug",
            "tagged-openai",
            "--key",
            "FAKE-TEST-PROVIDER-KEY",
            "--tag",
            "env=prod",
            "--tag",
            "owner=platform",
        ],
        &RunOptions::new(),
    );
    int_create.assert_success();
    let create_reqs = server.gw_requests(Gw::IntegrationCreate);
    assert_eq!(create_reqs.len(), 1);
    assert_eq!(
        create_reqs[0].body_json().unwrap()["tags"],
        json!({"env": "prod", "owner": "platform"})
    );

    let int_clear = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "integrations",
            "update",
            &integration_id,
            "--clear-tags",
        ],
        &RunOptions::new(),
    );
    int_clear.assert_success();
    let update_reqs = server.gw_requests(Gw::IntegrationUpdate);
    assert_eq!(update_reqs.len(), 1);
    assert_eq!(update_reqs[0].body_json().unwrap(), json!({"tags": null}));

    // Filtered MCP integrations list.
    let mcp_list = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "mcp",
            "integrations",
            "list",
            "--organisation-id",
            &org_uuid,
            "--type",
            "workspace",
            "--workspace",
            &ws,
            "--page-size",
            "25",
            "--current-page",
            "0",
            "--search",
            "docs",
            "--tag",
            "tier=gold",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    mcp_list.assert_success();
    let mcp_reqs = server.gw_requests(Gw::McpIntegrations);
    assert_eq!(mcp_reqs.len(), 1);
    assert_eq!(
        mcp_reqs[0].query_value("organisation_id"),
        Some(org_uuid.as_str())
    );
    assert_eq!(mcp_reqs[0].query_value("type"), Some("workspace"));
    assert_eq!(mcp_reqs[0].query_value("workspace_id"), Some(ws.as_str()));
    assert_eq!(mcp_reqs[0].query_value("page_size"), Some("25"));
    assert_eq!(mcp_reqs[0].query_value("current_page"), Some("0"));
    assert_eq!(mcp_reqs[0].query_value("search"), Some("docs"));
    assert_eq!(mcp_reqs[0].query_value("tags"), Some(r#"{"tier":"gold"}"#));

    // MCP integration create with --tag and update with --clear-tags.
    let mcp_create = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "mcp",
            "integrations",
            "create",
            "--name",
            "Tagged MCP",
            "--slug",
            "tagged-mcp",
            "--url",
            "https://mcp.example.test/mcp",
            "--auth-type",
            "none",
            "--transport",
            "http",
            "--tag",
            "tier=gold",
        ],
        &RunOptions::new(),
    );
    mcp_create.assert_success();
    let mcp_create_reqs = server.gw_requests(Gw::McpCreate);
    assert_eq!(mcp_create_reqs.len(), 1);
    assert_eq!(
        mcp_create_reqs[0].body_json().unwrap()["tags"],
        json!({"tier": "gold"})
    );

    let mcp_clear = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "mcp",
            "integrations",
            "update",
            &mcp_id,
            "--clear-tags",
        ],
        &RunOptions::new(),
    );
    mcp_clear.assert_success();
    let mcp_update_reqs = server.gw_requests(Gw::McpUpdate);
    assert_eq!(mcp_update_reqs.len(), 1);
    assert_eq!(
        mcp_update_reqs[0].body_json().unwrap(),
        json!({"tags": null})
    );

    // Local validation rejects invalid tag keys and --tag/--clear-tags conflict.
    let bad_tag = run(
        &rust(),
        &sandbox,
        &["gateway", "integrations", "list", "--tag", "bad key=1"],
        &RunOptions::new(),
    );
    bad_tag.assert_code(2);
    let conflict = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "integrations",
            "update",
            &integration_id,
            "--tag",
            "a=b",
            "--clear-tags",
        ],
        &RunOptions::new(),
    );
    conflict.assert_code(2);
}

#[test]
fn gateway_inference_messages_count_tokens_and_decisions() {
    let (server, sandbox) = setup();

    // Anthropic Messages with positional prompt (defaults max_tokens to 1024).
    let msg = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "inference",
            "messages",
            "Hello Claude",
            "--system",
            "Be concise",
        ],
        &RunOptions::new(),
    );
    msg.assert_success();
    assert_eq!(msg.stdout, "Hello from Anthropic Messages\n");
    let msg_reqs = server.gw_requests(Gw::InferenceMessages);
    assert_eq!(msg_reqs.len(), 1);
    assert_eq!(
        msg_reqs[0].body_json().unwrap(),
        json!({
            "model": fx::INFERENCE_MODEL,
            "messages": [{"role": "user", "content": "Hello Claude"}],
            "max_tokens": 1024,
            "system": "Be concise"
        })
    );

    // Streaming in a messages file is refused locally before sending.
    let stream_file = sandbox.cwd().join("stream-msg.json");
    std::fs::write(
        &stream_file,
        json!({
            "model": fx::INFERENCE_MODEL,
            "messages": [{"role": "user", "content": "hi"}],
            "max_tokens": 64,
            "stream": true
        })
        .to_string(),
    )
    .unwrap();
    let refused = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "inference",
            "messages",
            "--file",
            stream_file.to_str().unwrap(),
        ],
        &RunOptions::new(),
    );
    refused.assert_code(2);
    assert!(
        refused.stderr.contains("Streaming is not supported"),
        "{}",
        refused.stderr
    );
    assert_eq!(server.gw_requests(Gw::InferenceMessages).len(), 1);

    // Count tokens.
    let tokens = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "inference",
            "count-tokens",
            "How many tokens?",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    tokens.assert_success();
    assert_eq!(tokens.json(), json!({"input_tokens": 17}));
    assert_eq!(server.gw_requests(Gw::InferenceCountTokens).len(), 1);

    // Decisions via --state and --questions.
    let decisions = run(
        &rust(),
        &sandbox,
        &[
            "gateway",
            "inference",
            "decisions",
            "--state",
            "User asked for password reset",
            "--questions",
            r#"{"safe":{"type":"noul","instructions":"Check safety","criteria":{}}}"#,
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    decisions.assert_success();
    assert_eq!(decisions.json()["answers"]["safe"]["noul"], 1);
    let dec_reqs = server.gw_requests(Gw::InferenceDecisions);
    assert_eq!(dec_reqs.len(), 1);
    assert_eq!(
        dec_reqs[0].body_json().unwrap()["state"],
        "User asked for password reset"
    );
}
