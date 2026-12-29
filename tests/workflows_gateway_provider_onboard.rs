//! End-to-end tests for `airs workflows gateway-provider-onboard` (visible alias
//! `gateway-model-onboard`): resolve -> egress allowlist -> integration -> models ->
//! workspace binding -> verify, against the loopback gateway fixture only.

use airs_test_harness::fixtures::gateway as fx;
use airs_test_harness::{
    Cli, FixtureServer, Gw, Planned, Route, Run, RunOptions, Sandbox, debug_log, run, spawn_pty,
};
use serde_json::{Value, json};

const TSG: &str = "100";
/// The provider credential: registered as a sandbox secret, so the runner fails any run
/// that prints it on stdout, stderr or the `--debug` log.
const KEY: &str = "FAKE-GW-PROVIDER-KEY-ONBOARD-41";
const SLUG: &str = "my-llm";
const NAME: &str = "My LLM";
const HOST: &str = "llm.example.test";
const BASE_URL: &str = "https://llm.example.test/v1";
const MODEL: &str = "qwen3-32b";
const CMD: &str = "gateway-provider-onboard";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

fn u(n: u64) -> String {
    fx::uuid(n)
}

/// One model row shaped like the fixture's `GatewayIntegrationModelsResponseSchema` item.
fn model_row(slug: &str, enabled: bool) -> Value {
    let mut row = fx::integration_models()["models"][0].clone();
    row["slug"] = json!(slug);
    row["enabled"] = json!(enabled);
    row
}

/// A new OpenAI-catalog integration's models: `allow_all_models: true` and the default
/// catalog models enabled (issue #8 comment).
fn default_catalog_models() -> Value {
    json!({
        "allow_all_models": true,
        "models": [
            model_row("gpt-4o", true),
            model_row("gpt-4o-mini", true),
            model_row("davinci-002", false),
        ],
        "object": "list",
        "total": 3,
    })
}

/// The data-plane provider list of `U(1)` with a workspace provider for each slug.
fn providers_with(slugs: &[&str]) -> Value {
    let mut list = fx::providers();
    let template = list["data"][0].clone();
    let rows = list["data"].as_array_mut().unwrap();
    for (i, slug) in slugs.iter().enumerate() {
        let mut row = template.clone();
        row["id"] = json!(u(1050 + i as u64));
        row["slug"] = json!(slug);
        row["name"] = json!(slug);
        rows.push(row);
    }
    list["total"] = json!(rows.len());
    list
}

/// One data-plane provider row of `U(1)`: `slug`, `status` and, unless `None`, the
/// `integration_id` it belongs to (the key is left out otherwise).
fn provider_row(slug: &str, integration: Option<&str>, status: &str) -> Value {
    let mut row = fx::providers()["data"][0].clone();
    row["id"] = json!(u(1060));
    row["slug"] = json!(slug);
    row["name"] = json!(slug);
    row["status"] = json!(status);
    let object = row.as_object_mut().unwrap();
    match integration {
        Some(id) => object.insert("integration_id".into(), json!(id)),
        None => object.remove("integration_id"),
    };
    row
}

/// A provider list answer: `total` defaults to the number of rows.
fn provider_list(rows: Vec<Value>, total: Option<usize>, has_more: bool) -> Value {
    let mut list = json!({"object": "list", "total": total.unwrap_or(rows.len()), "data": rows});
    if has_more {
        list["has_more"] = json!(true);
    }
    list
}

/// Reuse `openai-prod` (the fixture integration `U(INTEGRATION)`) in `Main A` while the
/// workspace's provider list answers `providers`.
fn reuse_with_providers(providers: Value) -> Run {
    let f = Fx::new();
    f.server.gateway(|data| {
        data.inventory.insert(Gw::Providers, providers);
    });
    let out = f.run(&[
        "workflows",
        CMD,
        "--existing-integration",
        "openai-prod",
        "--workspace",
        "Main A",
        "--model",
        MODEL,
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(
        f.server.gw_requests(Gw::IntegrationWorkspacesSet).len(),
        1,
        "the verification runs after the binding was saved"
    );
    out
}

struct Fx {
    sandbox: Sandbox,
    server: FixtureServer,
}

impl Fx {
    fn new() -> Self {
        let server = FixtureServer::start();
        server.seed_gateway();
        server.gateway(|data| {
            // A create answers with the id the fixture's models/workspaces routes accept.
            data.write_answers.insert(
                Gw::IntegrationCreate,
                json!({"id": u(fx::INTEGRATION), "slug": SLUG}),
            );
            data.inventory
                .insert(Gw::IntegrationModels, default_catalog_models());
            data.inventory
                .insert(Gw::Providers, providers_with(&[SLUG, "openai-prod"]));
        });
        let sandbox = Sandbox::new();
        sandbox.add_secret("provider credential", KEY);
        let tenant = sandbox.add_fixture_tenant(&server, "dev", TSG);
        sandbox.register(&[&tenant], Some("dev"));
        Self { sandbox, server }
    }

    fn key_file(&self) -> String {
        let path = self.sandbox.tmp().join("provider.key");
        std::fs::write(&path, format!("{KEY}\n")).unwrap();
        path.display().to_string()
    }

    fn run_with(&self, cli: &Cli, args: &[&str], options: &RunOptions) -> Run {
        let out = run(cli, &self.sandbox, args, options);
        self.server.assert_no_unknown_routes();
        out
    }

    fn run(&self, args: &[&str]) -> Run {
        self.run_with(&airs(), args, &RunOptions::new())
    }

    /// `--debug` options: the log goes under the sandbox's writable `tmp/`.
    fn debug(&self) -> RunOptions {
        let state = debug_log::xdg_state_home(&self.sandbox);
        RunOptions::new().env("XDG_STATE_HOME", state.display().to_string())
    }

    /// The `--debug` logs carry neither the credential nor any other sandbox secret.
    fn assert_logs_clean(&self) {
        let dir = debug_log::log_dir(&self.sandbox);
        assert!(
            !debug_log::log_files(&dir).is_empty(),
            "--debug wrote a log"
        );
        debug_log::assert_logs_clean(&self.sandbox, &self.server, &[dir], &[KEY]);
    }

    fn routes(&self) -> Vec<Route> {
        self.server
            .requests()
            .into_iter()
            .map(|r| r.route)
            .filter(|r| *r != Route::Token)
            .collect()
    }

    fn writes(&self) -> Vec<Gw> {
        self.routes()
            .into_iter()
            .filter_map(|route| match route {
                Route::Gateway(gw) if gw.is_write() || is_egress_write(gw) => Some(gw),
                _ => None,
            })
            .collect()
    }

    fn body(&self, gw: Gw) -> Value {
        let requests = self.server.gw_requests(gw);
        assert_eq!(requests.len(), 1, "{gw:?} must be sent exactly once");
        requests[0].body_json().unwrap()
    }
}

fn is_egress_write(gw: Gw) -> bool {
    matches!(
        gw,
        Gw::EgressAllowlistCreate | Gw::EgressAllowlistUpdate | Gw::EgressAllowlistDelete
    )
}

/// The creating command: one workspace, one model, a custom host and a key file.
fn create_args<'a>(key_file: &'a str, extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "workflows",
        CMD,
        "--workspace",
        "Main A",
        "--ai-provider",
        "openai",
        "--name",
        NAME,
        "--slug",
        SLUG,
        "--base-url",
        BASE_URL,
        "--key-file",
        key_file,
        "--model",
        MODEL,
    ];
    args.extend_from_slice(extra);
    args
}

fn step<'a>(receipt: &'a Value, name: &str) -> Vec<&'a Value> {
    receipt["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["step"] == name)
        .collect()
}

fn statuses(receipt: &Value) -> Vec<(String, String)> {
    receipt["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| {
            (
                step["step"].as_str().unwrap().to_owned(),
                step["status"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

#[test]
fn gateway_provider_onboard_validation_rejects_bad_arguments_before_any_request() {
    let f = Fx::new();
    let key = f.key_file();
    let help = f.run(&["workflows", "--help"]);
    help.assert_success();
    assert!(help.stdout.contains(CMD), "{}", help.stdout);
    assert!(
        help.stdout.contains("gateway-model-onboard"),
        "the visible alias is listed: {}",
        help.stdout
    );

    let existing = |extra: &[&'static str]| -> Vec<String> {
        let mut args: Vec<String> = [
            "workflows",
            CMD,
            "--existing-integration",
            "openai-prod",
            "--workspace",
            "Main A",
            "--model",
            MODEL,
            "--force",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        args.extend(extra.iter().map(|s| (*s).to_owned()));
        args
    };
    let creating = |extra: &[&str], drop: &[&str]| -> Vec<String> {
        let mut args: Vec<String> = Vec::new();
        let base = create_args(&key, &[]);
        let mut skip = false;
        for arg in base {
            if skip {
                skip = false;
                continue;
            }
            if drop.contains(&arg) {
                skip = true;
                continue;
            }
            args.push(arg.to_owned());
        }
        args.push("--force".to_owned());
        args.extend(extra.iter().map(|s| (*s).to_owned()));
        args
    };

    let cases: Vec<(Vec<String>, &str)> = vec![
        (
            vec![
                "workflows".into(),
                CMD.into(),
                "--existing-integration".into(),
                "openai-prod".into(),
                "--model".into(),
                MODEL.into(),
                "--force".into(),
            ],
            "--workspace",
        ),
        (
            {
                let mut args = existing(&[]);
                args.retain(|arg| arg != MODEL && arg != "--model");
                args
            },
            "--model",
        ),
        (
            existing(&["--model", "@my-llm/qwen3-32b"]),
            "raw upstream model id",
        ),
        (
            existing(&["--model", "@qwen3-32b"]),
            "raw upstream model id",
        ),
        (existing(&["--model", "qwen 3"]), "--model"),
        (
            existing(&["--workspace", "   "]),
            "--workspace cannot be empty",
        ),
        (
            existing(&["--ai-provider", "openai"]),
            "applies only when creating",
        ),
        (
            existing(&["--key-file", "provider.key"]),
            "applies only when creating",
        ),
        (existing(&["--slug", SLUG]), "applies only when creating"),
        (
            existing(&["--global-access", "maybe"]),
            "Expected true or false",
        ),
        (existing(&["--output", "yaml"]), "Invalid output format"),
        (
            creating(&["--ai-provider-id", &u(fx::CATALOG_PROVIDER)], &[]),
            "not both",
        ),
        (creating(&[], &["--ai-provider"]), "--ai-provider"),
        (
            creating(&["--ai-provider-id", "not-a-uuid"], &["--ai-provider"]),
            "Invalid aiProviderId",
        ),
        (creating(&[], &["--slug"]), "--slug is required"),
        (creating(&[], &["--name"]), "--name is required"),
        (
            creating(&["--base-url", "http://10.1.2.3/v1"], &["--base-url"]),
            "IP address",
        ),
        (
            creating(&["--base-url", "https://[::1]:8443/v1"], &["--base-url"]),
            "IP address",
        ),
        (
            creating(
                &["--base-url", "ftp://llm.example.test/v1"],
                &["--base-url"],
            ),
            "http or https",
        ),
        (
            creating(&["--base-url", "not a url"], &["--base-url"]),
            "absolute",
        ),
        (
            creating(
                &["--base-url", "https://bad_host.example.test/v1"],
                &["--base-url"],
            ),
            "hostname",
        ),
        (creating(&["--key-stdin"], &[]), "only one of"),
        (
            creating(&[], &["--key-file"]),
            "A provider credential is required",
        ),
        (
            // No --force without a terminal: refused before the tenant is read.
            existing(&[])
                .into_iter()
                .filter(|arg| arg != "--force")
                .collect(),
            "refusing to onboard an AI Gateway provider integration without --force in non-interactive mode",
        ),
    ];
    for (args, expected) in &cases {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = f.run(&refs);
        out.assert_code(2);
        assert!(
            out.stderr.contains(expected),
            "args={args:?}, expected {expected:?} in stderr:\n{}",
            out.stderr
        );
        assert!(out.stdout.is_empty(), "{args:?}: {}", out.stdout);
    }
    assert!(
        f.server.requests().is_empty(),
        "validation must happen before any network request"
    );
}

#[test]
fn gateway_provider_onboard_refuses_integration_prefixed_model_ids() {
    let f = Fx::new();
    let key = f.key_file();
    for model in ["@my-llm/qwen3-32b", "@qwen3-32b"] {
        let mut args = create_args(&key, &["--force"]);
        let at = args.iter().position(|arg| *arg == MODEL).unwrap();
        args[at] = model;
        let out = f.run(&args);
        out.assert_code(2);
        assert!(
            out.stderr.contains("pass the raw upstream model id"),
            "{}",
            out.stderr
        );
        assert!(
            out.stderr.contains("@<provider-slug>/<model>"),
            "the hint names the inference form: {}",
            out.stderr
        );
    }
    assert!(f.server.requests().is_empty());
}

#[test]
fn gateway_provider_onboard_dry_run_needs_no_credential_off_a_terminal() {
    // No key flag and no terminal: a dry run reads and plans, and says what a live run
    // needs; no credential is read or sent.
    let f = Fx::new();
    let without_key = |extra: &[&'static str]| -> Vec<&'static str> {
        create_args("unused", extra)
            .into_iter()
            .filter(|arg| *arg != "--key-file" && *arg != "unused")
            .collect()
    };
    let out = f.run(&without_key(&["--dry-run", "--output", "json"]));
    out.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::CatalogProviders),
            Route::Gateway(Gw::Integrations),
            Route::Gateway(Gw::EgressAllowlistList),
        ]
    );
    assert!(f.writes().is_empty());
    let receipt = out.json();
    assert_eq!(receipt["status"], "planned");
    let create = step(&receipt, "create_integration");
    assert_eq!(create[0]["status"], "planned");
    assert_eq!(
        create[0]["detail"],
        format!(
            "Create integration '{NAME}' ({SLUG}) on provider openai with custom host {HOST}; no credential was read: a live run needs --key-file <path> or --key-stdin (piped), or a terminal to prompt for it"
        )
    );

    // With a key file, the plan does not carry that note.
    let key = f.key_file();
    let out = f.run(&create_args(&key, &["--dry-run", "--output", "json"]));
    out.assert_success();
    let detail = step(&out.json(), "create_integration")[0]["detail"].clone();
    assert_eq!(
        detail,
        format!("Create integration '{NAME}' ({SLUG}) on provider openai with custom host {HOST}")
    );

    // A live run without a key flag off a terminal still stops before any request.
    let f = Fx::new();
    let out = f.run(&without_key(&["--force", "--output", "json"]));
    out.assert_code(2);
    assert!(
        out.stderr.contains("A provider credential is required to create an integration: run in a terminal to be prompted, or pass --key-file <path> or --key-stdin (piped)"),
        "{}",
        out.stderr
    );
    assert!(out.stdout.is_empty(), "{}", out.stdout);
    assert!(f.server.requests().is_empty());
}

#[test]
fn gateway_provider_onboard_dry_run_reads_only_and_plans_every_step() {
    let f = Fx::new();
    let key = f.key_file();
    let out = f.run(&create_args(&key, &["--dry-run", "--output", "json"]));
    out.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::CatalogProviders),
            Route::Gateway(Gw::Integrations),
            Route::Gateway(Gw::EgressAllowlistList),
        ],
        "a dry run reads and never writes"
    );
    assert!(f.writes().is_empty());
    assert!(
        out.stderr.contains("Dry run: nothing was changed."),
        "{}",
        out.stderr
    );

    let receipt = out.json();
    assert_eq!(receipt["workflow"], CMD);
    assert_eq!(receipt["status"], "planned");
    assert_eq!(receipt["dryRun"], true);
    assert_eq!(receipt["tsgId"], TSG);
    assert_eq!(receipt["providerId"], u(fx::CATALOG_PROVIDER));
    assert_eq!(receipt["providerSlug"], "openai");
    assert_eq!(receipt["integrationSlug"], SLUG);
    assert!(receipt.get("integrationId").is_none(), "{receipt}");
    assert_eq!(receipt["egressDomain"], HOST);
    assert_eq!(
        receipt["workspaces"],
        json!([{"id": u(1), "slug": "ws-main-a-349e0e", "name": "Main A"}])
    );
    assert_eq!(receipt["models"], json!([MODEL]));
    assert!(
        receipt.get("disabledModels").is_none(),
        "a new integration's models are read after it is created: {receipt}"
    );
    assert_eq!(receipt["globalAccess"], false);
    assert_eq!(
        statuses(&receipt),
        pairs(&[
            ("resolve_workspace", "resolved"),
            ("resolve_provider", "resolved"),
            ("egress_allowlist", "planned"),
            ("create_integration", "planned"),
            ("set_models", "planned"),
            ("bind_workspaces", "planned"),
            ("verify_provider", "planned"),
        ])
    );
    assert_eq!(
        receipt["testCommands"],
        json!([format!(
            "airs gateway inference chat --model @{SLUG}/{MODEL} -- \"Say hello\""
        )])
    );
    assert_eq!(receipt["resumeCommands"], json!([]));

    // Table and pretty render the same plan, still without a write.
    let table = f.run(&create_args(&key, &["--dry-run", "--output", "table"]));
    table.assert_success();
    assert!(
        table.stdout.contains("egress_allowlist"),
        "{}",
        table.stdout
    );
    assert!(table.stdout.contains("planned"), "{}", table.stdout);
    let pretty = f.run(&create_args(&key, &["--dry-run"]));
    pretty.assert_success();
    assert!(
        pretty.stdout.contains("Prisma AIRS — Workflows"),
        "{}",
        pretty.stdout
    );
    assert!(pretty.stdout.contains(HOST), "{}", pretty.stdout);
    assert!(
        pretty.stdout.contains(&format!("@{SLUG}/{MODEL}")),
        "{}",
        pretty.stdout
    );
    assert!(f.writes().is_empty());
}

#[test]
fn gateway_provider_onboard_happy_path_allowlists_creates_enables_binds_and_verifies() {
    let f = Fx::new();
    let key = f.key_file();
    let out = f.run(&create_args(&key, &["--force", "--output", "json"]));
    out.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::CatalogProviders),
            Route::Gateway(Gw::Integrations),
            Route::Gateway(Gw::EgressAllowlistList),
            Route::Gateway(Gw::EgressAllowlistCreate),
            Route::Gateway(Gw::IntegrationCreate),
            Route::Gateway(Gw::IntegrationModels),
            Route::Gateway(Gw::ModelsSet),
            Route::Gateway(Gw::IntegrationWorkspacesSet),
            Route::Gateway(Gw::Providers),
        ]
    );

    // Step 2: the bare hostname, before the integration that needs it.
    let egress = f.body(Gw::EgressAllowlistCreate);
    assert_eq!(egress["domain"], HOST);
    assert!(egress["description"].as_str().unwrap().contains(SLUG));
    let search = f.server.gw_requests(Gw::EgressAllowlistList);
    assert_eq!(search[0].query_value("search"), Some(HOST));

    // Step 3: the credential travels only in the request body.
    assert_eq!(
        f.body(Gw::IntegrationCreate),
        json!({
            "organisation_id": TSG,
            "ai_provider_id": u(fx::CATALOG_PROVIDER),
            "name": NAME,
            "slug": SLUG,
            "configurations": {"provider_auth_type": "apiKey", "custom_host": BASE_URL},
            "key": KEY,
        })
    );

    // Step 4: allow_all_models false, the target enabled, every other enabled model off.
    assert_eq!(
        f.body(Gw::ModelsSet),
        json!({
            "allow_all_models": false,
            "models": [
                {"slug": MODEL, "enabled": true},
                {"slug": "gpt-4o", "enabled": false},
                {"slug": "gpt-4o-mini", "enabled": false},
            ],
        })
    );

    // Step 5: preserve other bindings, explicit global access false, default provider.
    assert_eq!(
        f.body(Gw::IntegrationWorkspacesSet),
        json!({
            "workspaces": [{"id": u(1), "enabled": true}],
            "global_workspace_access": {"enabled": false},
            "override_existing_workspace_access": false,
            "create_default_provider": true,
            "default_provider_slug": SLUG,
        })
    );

    // Step 6: the provider is listed on the workspace's data plane.
    let providers = f.server.gw_requests(Gw::Providers);
    assert_eq!(
        providers[0].query_value("workspace_id"),
        Some(u(1).as_str())
    );

    let receipt = out.json();
    assert_eq!(receipt["status"], "succeeded");
    assert_eq!(receipt["dryRun"], false);
    assert_eq!(receipt["integrationId"], u(fx::INTEGRATION));
    assert_eq!(receipt["integrationSlug"], SLUG);
    assert_eq!(receipt["models"], json!([MODEL]));
    assert_eq!(receipt["disabledModels"], json!(["gpt-4o", "gpt-4o-mini"]));
    assert_eq!(
        statuses(&receipt),
        pairs(&[
            ("resolve_workspace", "resolved"),
            ("resolve_provider", "resolved"),
            ("egress_allowlist", "created"),
            ("create_integration", "created"),
            ("set_models", "enabled"),
            ("bind_workspaces", "bound"),
            ("verify_provider", "verified"),
        ])
    );
    assert_eq!(receipt["resumeCommands"], json!([]));
    assert_eq!(
        receipt["testCommands"],
        json!([format!(
            "airs gateway inference chat --model @{SLUG}/{MODEL} -- \"Say hello\""
        )])
    );
    // The fixture tenant's inference endpoint lacks /v1: a warning, not a failure.
    assert!(
        out.stderr.contains("gatewayInferenceEndpoint") && out.stderr.contains("/v1"),
        "{}",
        out.stderr
    );
    assert!(
        out.stderr.contains("Gateway provider onboarding complete"),
        "{}",
        out.stderr
    );
}

#[test]
fn gateway_provider_onboard_skips_the_inference_endpoint_warning_when_it_has_v1() {
    let server = FixtureServer::start();
    server.seed_gateway();
    server.gateway(|data| {
        data.inventory
            .insert(Gw::Providers, providers_with(&["openai-prod"]));
    });
    let sandbox = Sandbox::new();
    let config = Sandbox::fixture_config(&server, TSG);
    let inference = format!("{}/v1", config.get_str("aiGwInferenceEndpoint").unwrap());
    let tenant = sandbox.add_fixture_tenant_with(&server, "dev", TSG, |cfg| {
        cfg.set("aiGwInferenceEndpoint", inference.as_str());
    });
    sandbox.register(&[&tenant], Some("dev"));
    let out = run(
        &airs(),
        &sandbox,
        &[
            "workflows",
            CMD,
            "--existing-integration",
            "openai-prod",
            "--workspace",
            "Main A",
            "--model",
            MODEL,
            "--force",
            "--output",
            "json",
        ],
        &RunOptions::new(),
    );
    out.assert_success();
    assert!(
        !out.stderr.contains("gatewayInferenceEndpoint"),
        "{}",
        out.stderr
    );
}

#[test]
fn gateway_provider_onboard_reuses_an_existing_integration_and_disables_or_keeps_catalog_models() {
    // Without --keep-catalog-models: every other enabled model is disabled.
    let f = Fx::new();
    let out = f.run(&[
        "workflows",
        CMD,
        "--existing-integration",
        "openai-prod",
        "--workspace",
        "ws-main-a-349e0e",
        "--model",
        MODEL,
        "--model",
        "gpt-4o",
        "--force",
        "--output",
        "json",
    ]);
    out.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::Integrations),
            Route::Gateway(Gw::IntegrationModels),
            Route::Gateway(Gw::IntegrationWorkspaces),
            Route::Gateway(Gw::ModelsSet),
            Route::Gateway(Gw::IntegrationWorkspacesSet),
            Route::Gateway(Gw::Providers),
        ],
        "no catalog read, no egress step, no create"
    );
    assert_eq!(
        f.body(Gw::ModelsSet),
        json!({
            "allow_all_models": false,
            "models": [
                {"slug": MODEL, "enabled": true},
                {"slug": "gpt-4o", "enabled": true},
                {"slug": "gpt-4o-mini", "enabled": false},
            ],
        })
    );
    assert_eq!(
        f.body(Gw::IntegrationWorkspacesSet)["default_provider_slug"],
        "openai-prod"
    );
    let receipt = out.json();
    assert_eq!(receipt["status"], "succeeded");
    assert_eq!(receipt["integrationId"], u(fx::INTEGRATION));
    assert_eq!(receipt["integrationSlug"], "openai-prod");
    assert!(receipt.get("providerId").is_none(), "{receipt}");
    assert_eq!(receipt["disabledModels"], json!(["gpt-4o-mini"]));
    assert_eq!(
        statuses(&receipt),
        pairs(&[
            ("resolve_workspace", "resolved"),
            ("resolve_provider", "skipped"),
            ("egress_allowlist", "skipped"),
            ("create_integration", "reused"),
            ("set_models", "enabled"),
            ("bind_workspaces", "bound"),
            ("verify_provider", "verified"),
        ])
    );

    // With --keep-catalog-models (and the integration UUID): only the target is sent and
    // allow_all_models is left as it is.
    let f = Fx::new();
    let out = f.run(&[
        "workflows",
        "gateway-model-onboard",
        "--existing-integration",
        &u(fx::INTEGRATION),
        "--workspace",
        &u(1),
        "--model",
        MODEL,
        "--keep-catalog-models",
        "--force",
        "--output",
        "json",
    ]);
    out.assert_success();
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::IntegrationGet),
            Route::Gateway(Gw::IntegrationModels),
            Route::Gateway(Gw::IntegrationWorkspaces),
            Route::Gateway(Gw::ModelsSet),
            Route::Gateway(Gw::IntegrationWorkspacesSet),
            Route::Gateway(Gw::Providers),
        ]
    );
    assert_eq!(
        f.body(Gw::ModelsSet),
        json!({"models": [{"slug": MODEL, "enabled": true}]})
    );
    let receipt = out.json();
    assert_eq!(receipt["disabledModels"], json!([]));
    assert_eq!(receipt["keepCatalogModels"], true);

    // A --slug that already exists stops before any write with the resume hint.
    let f = Fx::new();
    let key = f.key_file();
    let mut args = create_args(&key, &["--force", "--output", "json"]);
    let at = args.iter().position(|arg| *arg == SLUG).unwrap();
    args[at] = "openai-prod";
    let out = f.run(&args);
    out.assert_code(1);
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::CatalogProviders),
            Route::Gateway(Gw::Integrations),
        ]
    );
    assert!(f.writes().is_empty());
    assert!(
        out.stderr.contains("--existing-integration openai-prod"),
        "{}",
        out.stderr
    );
}

#[test]
fn gateway_provider_onboard_skips_an_already_allowlisted_host_and_skip_egress_allowlist() {
    let f = Fx::new();
    let key = f.key_file();
    let mut args = create_args(&key, &["--force", "--output", "json"]);
    let at = args.iter().position(|arg| *arg == BASE_URL).unwrap();
    args[at] = "https://API.example.com:8443/v1";
    let out = f.run(&args);
    out.assert_success();
    let routes = f.routes();
    assert!(routes.contains(&Route::Gateway(Gw::EgressAllowlistList)));
    assert!(
        !routes.contains(&Route::Gateway(Gw::EgressAllowlistCreate)),
        "{routes:?}"
    );
    let receipt = out.json();
    assert_eq!(receipt["egressDomain"], "api.example.com");
    let egress = step(&receipt, "egress_allowlist");
    assert_eq!(egress[0]["status"], "already_present");
    assert!(
        egress[0]["detail"]
            .as_str()
            .unwrap()
            .contains("already on the egress allowlist"),
        "{receipt}"
    );

    // --skip-egress-allowlist reads and writes nothing for the allowlist.
    let f = Fx::new();
    let key = f.key_file();
    let out = f.run(&create_args(
        &key,
        &["--skip-egress-allowlist", "--force", "--output", "json"],
    ));
    out.assert_success();
    let routes = f.routes();
    assert!(
        !routes.contains(&Route::Gateway(Gw::EgressAllowlistList))
            && !routes.contains(&Route::Gateway(Gw::EgressAllowlistCreate)),
        "{routes:?}"
    );
    let receipt = out.json();
    let egress = step(&receipt, "egress_allowlist");
    assert_eq!(egress[0]["status"], "skipped");
    assert!(
        egress[0]["detail"]
            .as_str()
            .unwrap()
            .contains("--skip-egress-allowlist"),
        "{receipt}"
    );

    // The hint to allowlist the host by hand names an explicit --tenant (the write must
    // reach the tenant this run used).
    let f = Fx::new();
    let key = f.key_file();
    let mut args = vec!["--tenant", "dev"];
    let rest = create_args(
        &key,
        &["--skip-egress-allowlist", "--dry-run", "--output", "json"],
    );
    args.extend(rest);
    let out = f.run(&args);
    out.assert_success();
    let receipt = out.json();
    let egress = step(&receipt, "egress_allowlist");
    assert!(
        egress[0]["detail"]
            .as_str()
            .unwrap()
            .contains("with 'airs --tenant dev gateway egress-allowlist create --domain <host>'"),
        "{receipt}"
    );
}

#[test]
fn gateway_provider_onboard_resolves_references_and_refuses_unknown_or_ambiguous_ones() {
    let f = Fx::new();
    let key = f.key_file();
    f.server.gateway(|data| {
        data.inventory.insert(
            Gw::CatalogProviders,
            json!({
                "data": [
                    {"id": u(fx::CATALOG_PROVIDER), "name": "OpenAI", "slug": "open-ai", "status": "active"},
                    {"id": u(1202), "name": "Azure OpenAI", "slug": "azure-openai", "status": "active"},
                ],
                "success": true,
            }),
        );
    });
    // `openai` tolerates the tenant's `open-ai` slug; a workspace by slug and by name.
    let out = f.run(&create_args(
        &key,
        &[
            "--workspace",
            "ws-produc-985697",
            "--workspace",
            "Main A",
            "--dry-run",
            "--output",
            "json",
        ],
    ));
    out.assert_success();
    let receipt = out.json();
    assert_eq!(receipt["providerId"], u(fx::CATALOG_PROVIDER));
    assert_eq!(receipt["providerSlug"], "open-ai");
    assert_eq!(
        receipt["workspaces"],
        json!([
            {"id": u(1), "slug": "ws-main-a-349e0e", "name": "Main A"},
            {"id": u(2), "slug": "ws-produc-985697", "name": "Production"},
        ]),
        "duplicates are dropped and the order kept"
    );
    assert_eq!(step(&receipt, "resolve_workspace").len(), 2);
    assert_eq!(step(&receipt, "verify_provider").len(), 2);

    // Ambiguous: two catalog rows fold to `openai`; the candidates are listed.
    f.server.clear_requests();
    f.server.gateway(|data| {
        data.inventory.insert(
            Gw::CatalogProviders,
            json!({
                "data": [
                    {"id": u(fx::CATALOG_PROVIDER), "name": "Open AI", "slug": "open-ai", "status": "active"},
                    {"id": u(1203), "name": "Open AI (legacy)", "slug": "open_ai", "status": "active"},
                ],
                "success": true,
            }),
        );
    });
    let out = f.run(&create_args(&key, &["--dry-run"]));
    out.assert_code(1);
    assert!(out.stderr.contains("ambiguous"), "{}", out.stderr);
    assert!(
        out.stderr.contains("open-ai") && out.stderr.contains("open_ai"),
        "{}",
        out.stderr
    );
    assert!(out.stderr.contains(&u(1203)), "{}", out.stderr);
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::CatalogProviders),
        ]
    );

    // Missing provider.
    let mut args = create_args(&key, &["--dry-run"]);
    let at = args.iter().position(|arg| *arg == "openai").unwrap();
    args[at] = "anthropic";
    let out = f.run(&args);
    out.assert_code(1);
    assert!(out.stderr.contains("Unknown provider"), "{}", out.stderr);
    assert!(
        out.stderr.contains("airs gateway integrations providers"),
        "{}",
        out.stderr
    );

    // Unknown workspace.
    let mut args = create_args(&key, &["--dry-run"]);
    let at = args.iter().position(|arg| *arg == "Main A").unwrap();
    args[at] = "Nope";
    let out = f.run(&args);
    out.assert_code(1);
    assert!(
        out.stderr.contains("'Nope' was not found"),
        "{}",
        out.stderr
    );
    assert!(f.writes().is_empty());
}

#[test]
fn gateway_provider_onboard_partial_failure_prints_the_resume_receipt() {
    // Case A: the models write fails after the allowlist entry and integration exist.
    let f = Fx::new();
    let key = f.key_file();
    f.server.push_once(
        Route::Gateway(Gw::ModelsSet),
        Planned::json(500, &json!({"error": "upstream unavailable"})),
    );
    let out = f.run(&create_args(&key, &["--force", "--output", "json"]));
    out.assert_code(1);
    assert_eq!(
        f.server.gw_requests(Gw::ModelsSet).len(),
        1,
        "a failed write is never retried"
    );
    let routes = f.routes();
    assert!(
        !routes.contains(&Route::Gateway(Gw::IntegrationWorkspacesSet))
            && !routes.contains(&Route::Gateway(Gw::Providers)),
        "{routes:?}"
    );
    let receipt = out.json();
    assert_eq!(receipt["status"], "failed");
    assert_eq!(receipt["integrationId"], u(fx::INTEGRATION));
    assert_eq!(
        statuses(&receipt),
        pairs(&[
            ("resolve_workspace", "resolved"),
            ("resolve_provider", "resolved"),
            ("egress_allowlist", "created"),
            ("create_integration", "created"),
            ("set_models", "unknown"),
            ("bind_workspaces", "skipped"),
            ("verify_provider", "skipped"),
        ])
    );
    assert_eq!(
        receipt["resumeCommands"],
        json!([format!(
            "airs workflows gateway-provider-onboard --existing-integration {} --skip-egress-allowlist --workspace {} --model {MODEL} --global-access false",
            u(fx::INTEGRATION),
            u(1)
        )])
    );
    assert!(receipt.get("testCommands").is_none(), "{receipt}");

    // Case B: everything is written but the provider is not listed on the workspace.
    let f = Fx::new();
    f.server.gateway(|data| {
        data.inventory.insert(Gw::Providers, fx::providers());
    });
    let out = f.run(&[
        "workflows",
        CMD,
        "--existing-integration",
        "openai-prod",
        "--workspace",
        "Main A",
        "--model",
        MODEL,
        "--force",
        "--output",
        "json",
    ]);
    out.assert_code(1);
    let receipt = out.json();
    assert_eq!(receipt["status"], "failed");
    let verify = step(&receipt, "verify_provider");
    assert_eq!(verify[0]["status"], "failed");
    assert_eq!(
        receipt["resumeCommands"],
        json!([format!("airs gateway providers list --workspace {}", u(1))])
    );
    assert!(
        out.stderr.contains("not listed on workspace"),
        "{}",
        out.stderr
    );
}

#[test]
fn gateway_provider_onboard_verifies_only_a_live_provider_of_this_integration() {
    let integration = u(fx::INTEGRATION);
    let other = u(702);
    let check = format!("airs gateway providers list --workspace {}", u(1));

    // Verified: the slug of this integration, not archived; a clashing row, or one that
    // names no integration, next to it does not matter.
    for rows in [
        vec![provider_row("openai-prod", Some(&integration), "active")],
        vec![
            provider_row("openai-prod", Some(&other), "active"),
            provider_row("openai-prod", Some(&integration), "active"),
        ],
        vec![
            provider_row("openai-prod", None, "active"),
            provider_row("openai-prod", Some(&integration), "active"),
        ],
    ] {
        let out = reuse_with_providers(provider_list(rows.clone(), None, false));
        out.assert_success();
        let receipt = out.json();
        assert_eq!(receipt["status"], "succeeded", "{rows:?}: {receipt}");
        let verify = step(&receipt, "verify_provider");
        assert_eq!(verify[0]["status"], "verified", "{rows:?}: {receipt}");
        assert_eq!(receipt["resumeCommands"], json!([]));
    }

    // The slug belongs to another integration: not this run's provider.
    let out = reuse_with_providers(provider_list(
        vec![provider_row("openai-prod", Some(&other), "active")],
        None,
        false,
    ));
    out.assert_code(1);
    let receipt = out.json();
    assert_eq!(receipt["status"], "failed");
    let verify = step(&receipt, "verify_provider");
    assert_eq!(verify[0]["status"], "failed");
    assert_eq!(
        verify[0]["detail"],
        format!(
            "Provider 'openai-prod' on workspace 'Main A' belongs to integration {other}, not {integration}"
        )
    );
    assert_eq!(receipt["resumeCommands"], json!([check]));
    assert!(
        out.stderr.contains(&format!(
            "Provider 'openai-prod' on workspace 'Main A' ({}) belongs to integration {other}, not {integration}; the integration and its bindings were saved. Check it with '{check}'",
            u(1)
        )),
        "{}",
        out.stderr
    );
    assert!(!out.stderr.contains("not listed"), "{}", out.stderr);

    // This integration's provider is archived.
    let out = reuse_with_providers(provider_list(
        vec![provider_row("openai-prod", Some(&integration), "archived")],
        None,
        false,
    ));
    out.assert_code(1);
    let receipt = out.json();
    assert_eq!(receipt["status"], "failed");
    let verify = step(&receipt, "verify_provider");
    assert_eq!(verify[0]["status"], "failed");
    assert_eq!(
        verify[0]["detail"],
        "Provider 'openai-prod' on workspace 'Main A' is archived"
    );
    assert_eq!(receipt["resumeCommands"], json!([check]));
    assert!(
        out.stderr.contains(&format!(
            "Provider 'openai-prod' on workspace 'Main A' ({}) is archived; the integration and its bindings were saved. Check it with '{check}'",
            u(1)
        )),
        "{}",
        out.stderr
    );
    assert!(!out.stderr.contains("not listed"), "{}", out.stderr);

    // A live row with the slug that names no integration (the optional `integration_id`
    // left out) cannot prove it is this integration's provider: never verified, and not
    // "missing" either.
    let out = reuse_with_providers(provider_list(
        vec![provider_row("openai-prod", None, "active")],
        None,
        false,
    ));
    out.assert_code(1);
    let receipt = out.json();
    assert_eq!(receipt["status"], "failed");
    let verify = step(&receipt, "verify_provider");
    assert_eq!(verify[0]["status"], "unknown", "{receipt}");
    assert_eq!(
        verify[0]["detail"],
        format!(
            "Provider 'openai-prod' could not be confirmed on workspace 'Main A': its row names no integration_id, so it cannot be matched to integration {integration}"
        )
    );
    assert_eq!(receipt["resumeCommands"], json!([check]));
    assert!(
        out.stderr.contains(&format!(
            "Provider 'openai-prod' could not be confirmed on workspace 'Main A' ({}): its row names no integration_id, so it cannot be matched to integration {integration}; the integration and its bindings were saved. Check it with '{check}'",
            u(1)
        )),
        "{}",
        out.stderr
    );
    assert!(!out.stderr.contains("not listed"), "{}", out.stderr);

    // An explicit `null` is refused while decoding the list (scm-sdk 0.10.0): the step is
    // `unknown` as for any unreadable answer, and never verified.
    let mut null_owner = provider_row("openai-prod", None, "active");
    null_owner["integration_id"] = Value::Null;
    let out = reuse_with_providers(provider_list(vec![null_owner], None, false));
    out.assert_code(1);
    let receipt = out.json();
    assert_eq!(receipt["status"], "failed");
    let verify = step(&receipt, "verify_provider");
    assert_eq!(verify[0]["status"], "unknown", "{receipt}");
    assert_eq!(
        verify[0]["detail"],
        "Listing the providers of workspace 'Main A' failed"
    );
    assert_eq!(receipt["resumeCommands"], json!([check]));
}

#[test]
fn gateway_provider_onboard_never_calls_a_provider_missing_from_a_truncated_list() {
    let check = format!("airs gateway providers list --workspace {}", u(1));
    let unrelated = || {
        vec![provider_row(
            "openai-ws",
            Some(&u(fx::INTEGRATION)),
            "active",
        )]
    };

    // `total` above the rows, or `has_more`: the provider may sit beyond the answer, so
    // the step is not verified, and not reported as missing either.
    for (answer, of) in [
        (provider_list(unrelated(), Some(250), false), "1 of 250"),
        (provider_list(unrelated(), None, true), "1 of more than 1"),
    ] {
        let out = reuse_with_providers(answer);
        out.assert_code(1);
        let receipt = out.json();
        assert_eq!(receipt["status"], "failed");
        let verify = step(&receipt, "verify_provider");
        assert_eq!(verify[0]["status"], "unknown", "{receipt}");
        assert_eq!(
            verify[0]["detail"],
            format!(
                "Provider 'openai-prod' could not be confirmed on workspace 'Main A': the service returned {of} providers (the API offers no continuation)"
            )
        );
        assert_eq!(receipt["resumeCommands"], json!([check]));
        assert!(
            out.stderr.contains(&format!(
                "Provider 'openai-prod' could not be confirmed on workspace 'Main A' ({}): the service returned {of} providers and the API offers no continuation; the integration and its bindings were saved. Check it with '{check}'",
                u(1)
            )),
            "{}",
            out.stderr
        );
        assert!(!out.stderr.contains("not listed"), "{}", out.stderr);
    }

    // A truncated list that does carry the provider verifies it.
    let mut rows = unrelated();
    rows.push(provider_row(
        "openai-prod",
        Some(&u(fx::INTEGRATION)),
        "active",
    ));
    let out = reuse_with_providers(provider_list(rows, Some(250), true));
    out.assert_success();
    let verify = step(&out.json(), "verify_provider")[0].clone();
    assert_eq!(verify["status"], "verified");
}

#[test]
fn gateway_provider_onboard_prompts_once_and_a_decline_sends_nothing() {
    // A decline: one prompt after the reads, `Aborted`, exit 0, no write.
    let f = Fx::new();
    let key = f.key_file();
    let args = create_args(&key, &[]);
    let mut session = spawn_pty(&airs(), &f.sandbox, &args, &RunOptions::new());
    session.expect("? Onboard AI Gateway provider integration 'my-llm'?");
    session.expect("(y/N) ");
    session.send(b"n\n");
    let out = session.wait();
    out.run.assert_success();
    assert!(out.transcript.contains("Aborted"), "{}", out.transcript);
    assert!(f.writes().is_empty(), "{:?}", f.routes());
    assert_eq!(
        f.routes(),
        [
            Route::Gateway(Gw::AdminWorkspaces),
            Route::Gateway(Gw::CatalogProviders),
            Route::Gateway(Gw::Integrations),
            Route::Gateway(Gw::EgressAllowlistList),
        ]
    );

    // The hidden credential prompt, then one confirmation, then the writes.
    let f = Fx::new();
    let args: Vec<&str> = create_args("unused", &[])
        .into_iter()
        .filter(|arg| *arg != "--key-file" && *arg != "unused")
        .collect();
    let mut session = spawn_pty(&airs(), &f.sandbox, &args, &RunOptions::new());
    session.expect("? Provider API key:");
    session.send(format!("{KEY}\n").as_bytes());
    session.expect("? Onboard AI Gateway provider integration 'my-llm'?");
    session.expect("(y/N) ");
    session.send(b"y\n");
    let out = session.wait();
    out.run.assert_success();
    assert_eq!(f.body(Gw::IntegrationCreate)["key"], KEY);
    assert_eq!(
        f.writes(),
        [
            Gw::EgressAllowlistCreate,
            Gw::IntegrationCreate,
            Gw::ModelsSet,
            Gw::IntegrationWorkspacesSet,
        ]
    );
}

#[test]
fn gateway_provider_onboard_never_prints_the_provider_credential() {
    // The runner fails any run whose stdout, stderr or --debug log carries KEY.
    for format in ["json", "pretty", "table"] {
        let f = Fx::new();
        let key = f.key_file();
        f.run_with(
            &airs(),
            &create_args(&key, &["--debug", "--dry-run", "--output", format]),
            &f.debug(),
        )
        .assert_success();
        f.assert_logs_clean();
        let f = Fx::new();
        let out = f.run_with(
            &airs(),
            &[
                "--debug",
                "workflows",
                CMD,
                "--workspace",
                "Main A",
                "--ai-provider",
                "openai",
                "--name",
                NAME,
                "--slug",
                SLUG,
                "--base-url",
                BASE_URL,
                "--key-stdin",
                "--model",
                MODEL,
                "--force",
                "--output",
                format,
            ],
            &f.debug().stdin(format!("{KEY}\n")),
        );
        out.assert_success();
        assert_eq!(f.body(Gw::IntegrationCreate)["key"], KEY);
        f.assert_logs_clean();
    }

    // A rejected create whose answer echoes the credential: the error never prints it.
    let f = Fx::new();
    let key = f.key_file();
    f.server.push_once(
        Route::Gateway(Gw::IntegrationCreate),
        Planned::json(
            400,
            &json!({"message": format!("invalid key {KEY}"), "errorCode": "AB01"}),
        ),
    );
    let out = f.run_with(
        &airs(),
        &create_args(&key, &["--debug", "--force", "--output", "json"]),
        &f.debug(),
    );
    out.assert_code(1);
    f.assert_logs_clean();
    let receipt = out.json();
    assert_eq!(receipt["status"], "failed");
    let create = step(&receipt, "create_integration");
    assert_eq!(create[0]["status"], "failed");
    // The resume command reruns the create without the egress step, never with the key.
    let resume = receipt["resumeCommands"].as_array().unwrap();
    assert_eq!(resume.len(), 1, "{receipt}");
    let resume = resume[0].as_str().unwrap();
    assert!(resume.contains("--skip-egress-allowlist"), "{resume}");
    assert!(resume.contains(&format!("--key-file {key}")), "{resume}");
}

#[test]
fn gateway_provider_onboard_scm_alias_prints_the_same_receipt() {
    let f = Fx::new();
    let key = f.key_file();
    let args = create_args(&key, &["--dry-run", "--output", "json"]);
    let airs_out = f.run(&args);
    airs_out.assert_success();
    let mut alias = args.clone();
    alias[1] = "gateway-model-onboard";
    let scm_out = f.run_with(&scm(), &alias, &RunOptions::new());
    scm_out.assert_success();
    assert_eq!(airs_out.json(), scm_out.json());
    // `scm` warns first that the name goes away (D362).
    let (warning, rest) = scm_out.stderr.split_once('\n').unwrap();
    assert!(warning.contains("will be removed in 10.0"), "{warning}");
    assert_eq!(airs_out.stderr, rest);
    let help = f.run_with(&scm(), &["workflows", "--help"], &RunOptions::new());
    help.assert_success();
    assert!(help.stdout.contains(CMD), "{}", help.stdout);
}

/// Reuse `openai-prod` in `Main A`, with `extra` flags.
fn reuse_args<'a>(extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "workflows",
        CMD,
        "--existing-integration",
        "openai-prod",
        "--workspace",
        "Main A",
        "--model",
        MODEL,
    ];
    args.extend_from_slice(extra);
    args
}

/// A fixture whose reused integration stores `setting` as its global workspace access.
fn with_global_access(setting: Value) -> Fx {
    let f = Fx::new();
    f.server.gateway(|data| {
        data.inventory.get_mut(&Gw::IntegrationWorkspaces).unwrap()["global_workspace_access"] =
            setting;
    });
    f
}

fn bind_step(receipt: &Value) -> String {
    step(receipt, "bind_workspaces")[0]["detail"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Limits as the service answers them: the writable fields plus some it only reports.
fn stored_limits() -> (Value, Value) {
    let read = json!({
        "enabled": true,
        "usage_limits": [{"type": "cost", "credit_limit": 25.5, "periodic_reset": "monthly", "periodic_reset_days": null, "current_usage": 3}],
        "rate_limits": [{"type": "requests", "unit": "rpm", "value": 60, "id": "rl-1"}],
        "last_updated_at": "2026-01-01T00:00:00Z",
    });
    let written = json!({
        "enabled": true,
        "usage_limits": [{"type": "cost", "credit_limit": 25.5, "periodic_reset": "monthly", "periodic_reset_days": null}],
        "rate_limits": [{"type": "requests", "unit": "rpm", "value": 60}],
    });
    (read, written)
}

#[test]
fn gateway_provider_onboard_keeps_an_existing_integrations_global_access() {
    let (read, written) = stored_limits();
    let cases = [
        (
            json!({"enabled": false}),
            json!({"enabled": false}),
            "global access kept off",
        ),
        (
            json!({"enabled": true, "usage_limits": null, "rate_limits": {}}),
            json!({"enabled": true, "usage_limits": null}),
            "global access kept on",
        ),
        (read, written, "global access kept on with its limits"),
    ];
    for (stored, sent, phrase) in cases {
        // The flag naming the stored value changes nothing either.
        let same = stored["enabled"].to_string();
        for flags in [&[][..], &["--global-access", same.as_str()][..]] {
            let f = with_global_access(stored.clone());
            let mut args = reuse_args(&["--force", "--output", "json"]);
            args.extend_from_slice(flags);
            let out = f.run(&args);
            out.assert_success();
            assert_eq!(
                f.body(Gw::IntegrationWorkspacesSet)["global_workspace_access"],
                sent
            );
            let receipt = out.json();
            assert_eq!(receipt["globalAccess"], stored["enabled"]);
            assert_eq!(receipt["previousGlobalAccess"], stored["enabled"]);
            let detail = bind_step(&receipt);
            assert!(detail.ends_with(phrase), "{detail}");
        }
    }
}

#[test]
fn gateway_provider_onboard_names_a_global_access_change() {
    let (read, mut written) = stored_limits();
    written["enabled"] = json!(false);
    for (stored, flag, sent, from, to, limits) in [
        (
            json!({"enabled": false}),
            "true",
            json!({"enabled": true}),
            "off",
            "on",
            "",
        ),
        (read, "false", written, "on", "off", ", its limits kept"),
    ] {
        // Dry run: reads only.
        let f = with_global_access(stored.clone());
        let out = f.run(&reuse_args(&[
            "--global-access",
            flag,
            "--dry-run",
            "--output",
            "json",
        ]));
        out.assert_success();
        assert!(f.writes().is_empty());
        let receipt = out.json();
        assert_eq!(receipt["globalAccess"].to_string(), flag);
        assert_eq!(receipt["previousGlobalAccess"], stored["enabled"]);
        let detail = bind_step(&receipt);
        let change = format!("change global access from {from} to {to}{limits}");
        assert!(detail.ends_with(&change), "{detail}");

        let out = f.run(&reuse_args(&["--global-access", flag, "--dry-run"]));
        out.assert_success();
        assert!(
            out.stdout
                .contains(&format!("{flag} (was {})", stored["enabled"])),
            "{}",
            out.stdout
        );

        // The confirmation, then the write and its receipt.
        let args = reuse_args(&["--global-access", flag, "--output", "json"]);
        let mut session = spawn_pty(&airs(), &f.sandbox, &args, &RunOptions::new());
        session.expect(&change);
        session.expect("(y/N) ");
        session.send(b"y\n");
        session.wait().run.assert_success();
        assert_eq!(
            f.body(Gw::IntegrationWorkspacesSet)["global_workspace_access"],
            sent
        );

        let f = with_global_access(stored.clone());
        let out = f.run(&reuse_args(&[
            "--global-access",
            flag,
            "--force",
            "--output",
            "json",
        ]));
        out.assert_success();
        let detail = bind_step(&out.json());
        assert!(
            detail.ends_with(&format!(
                "global access changed from {from} to {to}{limits}"
            )),
            "{detail}"
        );
    }
}

#[test]
fn gateway_provider_onboard_stops_when_global_access_cannot_be_read_or_kept() {
    for flags in [&[][..], &["--global-access", "false"][..]] {
        let mut args = reuse_args(&["--force", "--output", "json"]);
        args.extend_from_slice(flags);

        // The read is refused.
        let f = Fx::new();
        f.server.set_default(
            Route::Gateway(Gw::IntegrationWorkspaces),
            Planned::json(403, &json!({"error": "forbidden"})),
        );
        let out = f.run(&args);
        out.assert_code(1);
        assert!(out.stdout.is_empty(), "{}", out.stdout);
        assert!(f.writes().is_empty(), "{:?}", f.writes());

        // The answer carries no setting, and the detail does not say it is unset.
        let f = with_global_access(json!(null));
        let out = f.run(&args);
        out.assert_code(1);
        assert!(
            out.stderr
                .contains("global workspace access of integration 'openai-prod' could not be read"),
            "{}",
            out.stderr
        );
        assert!(f.writes().is_empty(), "{:?}", f.writes());

        // Limits the write request cannot carry.
        for limits in [
            json!({"enabled": true, "rate_limits": {"requests": 60}}),
            json!({"enabled": true, "usage_limits": [{"type": "requests", "credit_limit": 1}]}),
            json!({"enabled": true, "rate_limits": [
                {"type": "requests", "unit": "rpm", "value": 1},
                {"type": "tokens", "unit": "rpm", "value": 2},
            ]}),
        ] {
            let f = with_global_access(limits);
            let out = f.run(&args);
            out.assert_code(1);
            assert!(
                out.stderr.contains("limits this command cannot send back"),
                "{}",
                out.stderr
            );
            assert!(f.writes().is_empty(), "{:?}", f.writes());
        }
    }
}

/// Only a `null` setting falls back to the detail: another undecodable part of the answer
/// must not let a `null` detail turn a stored `on` off.
#[test]
fn gateway_provider_onboard_never_reads_another_decode_failure_as_off() {
    let f = with_global_access(json!({"enabled": true}));
    f.server.gateway(|data| {
        data.inventory.get_mut(&Gw::IntegrationWorkspaces).unwrap()["workspaces"][0]["created_at"] =
            json!(null);
        data.inventory.get_mut(&Gw::IntegrationGet).unwrap()["global_workspace_access"] =
            json!(null);
    });
    let out = f.run(&reuse_args(&["--force", "--output", "json"]));
    out.assert_code(1);
    assert!(
        out.stderr
            .contains("could not be read (unexpected value at workspaces.0.created_at)"),
        "{}",
        out.stderr
    );
    assert!(f.writes().is_empty(), "{:?}", f.writes());
}

#[test]
fn gateway_provider_onboard_stops_on_global_access_fields_it_does_not_know() {
    for (setting, name) in [
        (
            json!({"enabled": true, "usage_limits": [
                {"type": "cost", "credit_limit": 5, "periodic_reset": "monthly", "hard_stop": true},
            ]}),
            "(usage_limits.hard_stop)",
        ),
        (
            json!({"enabled": true, "token_limits": [{"value": 5}]}),
            "(token_limits)",
        ),
    ] {
        for flags in [&["--force"][..], &["--dry-run"][..]] {
            let f = with_global_access(setting.clone());
            let out = f.run(&reuse_args(flags));
            out.assert_code(1);
            assert!(out.stderr.contains(name), "{}", out.stderr);
            assert!(f.writes().is_empty(), "{:?}", f.writes());
        }
    }
    // An unknown field without a value drops nothing.
    let f = with_global_access(json!({"enabled": true, "token_limits": null}));
    f.run(&reuse_args(&["--force"])).assert_success();
}

/// The SDK refuses a `null` alert threshold: the message names the place and a way on.
#[test]
fn gateway_provider_onboard_names_the_unreadable_limit_and_the_manual_way() {
    let setting = json!({"enabled": true, "usage_limits": [
        {"type": "cost", "credit_limit": 5, "alert_threshold": null},
    ]});
    let f = with_global_access(setting.clone());
    f.server.gateway(|data| {
        data.inventory.get_mut(&Gw::IntegrationGet).unwrap()["global_workspace_access"] = setting;
    });
    let out = f.run(&reuse_args(&["--force"]));
    out.assert_code(1);
    let id = u(fx::INTEGRATION);
    for part in [
        "(unexpected value at global_workspace_access.usage_limits)".to_owned(),
        format!("airs gateway integrations get {id}"),
        format!("airs gateway integrations models set {id}"),
        format!("airs gateway integrations workspaces set {id} --preserve-existing"),
    ] {
        assert!(out.stderr.contains(&part), "{part}: {}", out.stderr);
    }
    assert!(f.writes().is_empty(), "{:?}", f.writes());

    // Both commands named for this case work on such an integration.
    f.run(&["gateway", "integrations", "get", &id, "--output", "json"])
        .assert_success();
    let binding = format!("{}=true", u(1));
    f.run(&[
        "gateway",
        "integrations",
        "workspaces",
        "set",
        &id,
        "--preserve-existing",
        "--create-default-provider",
        "true",
        "--default-provider-slug",
        "openai-prod",
        "--workspace-binding",
        &binding,
        "--force",
    ])
    .assert_success();
    assert!(
        f.body(Gw::IntegrationWorkspacesSet)
            .get("global_workspace_access")
            .is_none()
    );
}

/// The rerun after a create keeps the promised `false`, whatever the service stored.
#[test]
fn gateway_provider_onboard_resume_after_a_create_keeps_the_promised_global_access() {
    for route in [
        Gw::IntegrationCreate,
        Gw::ModelsSet,
        Gw::IntegrationWorkspacesSet,
    ] {
        for value in ["false", "true"] {
            let f = Fx::new();
            let key = f.key_file();
            f.server.push_once(
                Route::Gateway(route),
                Planned::json(500, &json!({"error": "upstream unavailable"})),
            );
            let mut args = create_args(&key, &["--force", "--output", "json"]);
            if value == "true" {
                args.extend(["--global-access", "true"]);
            }
            let out = f.run(&args);
            out.assert_code(1);
            let receipt = out.json();
            let command = receipt["resumeCommands"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .as_str()
                .unwrap();
            assert!(command.contains(" --existing-integration "), "{command}");
            assert!(
                command.ends_with(&format!(" --global-access {value}")),
                "{command}"
            );
        }
    }
}

#[test]
fn gateway_provider_onboard_reads_an_explicit_null_global_access_as_off() {
    // The service answers `null` until the setting is first written, which the workspaces
    // answer's schema refuses; the integration detail says so explicitly.
    for key in [
        "global_workspace_access",
        "global_workspace_access_settings",
    ] {
        let f = with_global_access(json!(null));
        f.server.gateway(|data| {
            data.inventory.get_mut(&Gw::IntegrationGet).unwrap()[key] = json!(null);
        });
        let out = f.run(&reuse_args(&["--force", "--output", "json"]));
        out.assert_success();
        assert_eq!(
            f.body(Gw::IntegrationWorkspacesSet)["global_workspace_access"],
            json!({"enabled": false})
        );
        assert!(bind_step(&out.json()).ends_with("global access kept off"));
    }
}

#[test]
fn gateway_provider_onboard_resume_commands_keep_the_global_access_behaviour() {
    let resume = |flags: &[&'static str]| -> String {
        let f = with_global_access(json!({"enabled": true}));
        f.server.push_once(
            Route::Gateway(Gw::IntegrationWorkspacesSet),
            Planned::json(500, &json!({"error": "upstream unavailable"})),
        );
        let mut args = reuse_args(&["--force", "--output", "json"]);
        args.extend_from_slice(flags);
        let out = f.run(&args);
        out.assert_code(1);
        out.json()["resumeCommands"][0].as_str().unwrap().to_owned()
    };
    let kept = resume(&[]);
    assert!(!kept.contains("--global-access"), "{kept}");
    for value in ["true", "false"] {
        let command = resume(if value == "true" {
            &["--global-access", "true"]
        } else {
            &["--global-access", "false"]
        });
        assert!(
            command.ends_with(&format!(" --global-access {value}")),
            "{command}"
        );
    }
}
