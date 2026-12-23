use super::*;
use clap::FromArgMatches;
use std::ffi::OsString;

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    let matches = command().try_get_matches_from(args)?;
    Cli::from_arg_matches(&matches)
}

/// D91: the parse errors of `tenant create|set|unset` never quote an argument.
#[test]
fn secret_bearing_parse_errors_never_quote_arguments() {
    let rendered = |args: &[&str]| {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        let error = command().try_get_matches_from(&args).unwrap_err();
        redacted_parse_error(&args, &error).map(|error| {
            assert_eq!(error.exit_code(), 2);
            error.to_string()
        })
    };
    let usage = |leaf: &str, rest: &str| {
        format!(
            "\n\nUsage: airs tenant {leaf} [OPTIONS] {rest}\n\nFor more information, try '--help'.\n"
        )
    };
    for (args, expected) in [
        (
            &[
                "airs",
                "tenant",
                "create",
                "dev",
                "--client-id",
                "c",
                "FAKE-P1",
            ][..],
            format!(
                "error: too many arguments for 'create'. Expected 1 argument but got 2.{}",
                usage("create", "<name>")
            ),
        ),
        (
            &[
                "airs",
                "tenant",
                "set",
                "dev",
                "airsApiKey",
                "FAKE-P2",
                "FAKE-P3",
                "FAKE-P4",
            ],
            format!(
                "error: too many arguments for 'set'. Expected 3 arguments but got 5.{}",
                usage("set", "<name> <key> [value]")
            ),
        ),
        (
            &[
                "airs", "--quiet", "tenant", "unset", "dev", "k", "--", "FAKE-P5",
            ],
            format!(
                "error: too many arguments for 'unset'. Expected 2 arguments but got 3.{}",
                usage("unset", "<name> <key>")
            ),
        ),
        (
            &[
                "airs",
                "tenant",
                "set",
                "dev",
                "airsApiKey",
                "--stdin=FAKE-P6",
            ],
            format!(
                "error: option '--stdin' does not take a value{}",
                usage("set", "<name> <key> [value]")
            ),
        ),
        (
            &[
                "airs",
                "tenant",
                "create",
                "dev",
                "--client-secret-stdin=FAKE-P7",
            ],
            format!(
                "error: option '--client-secret-stdin' does not take a value{}",
                usage("create", "<name>")
            ),
        ),
        (
            &["airs", "tenant", "set", "dev", "airsApiKey", "--FAKE-P8"],
            format!(
                "error: unknown option for 'set' (not shown, as it may be a secret); to pass a value that starts with '-', put '--' before it{}",
                usage("set", "<name> <key> [value]")
            ),
        ),
    ] {
        let text = rendered(args).unwrap_or_else(|| panic!("not rewritten: {args:?}"));
        assert_eq!(text, expected, "{args:?}");
        assert!(!text.contains("FAKE"), "{args:?}");
    }
    // A known option name keeps clap's message, which quotes only the name.
    for (args, name) in [
        (
            &["airs", "tenant", "set", "dev", "k", "--tsg-id=FAKE-P9"][..],
            "--tsg-id",
        ),
        (
            &["airs", "tenant", "create", "dev", "--config", "c.json"],
            "--config",
        ),
        (
            &["airs", "tenant", "unset", "dev", "k", "--force"],
            "--force",
        ),
    ] {
        assert!(rendered(args).is_none(), "{args:?}");
        let text = command()
            .try_get_matches_from(args)
            .unwrap_err()
            .to_string();
        assert!(
            text.starts_with(&format!("error: unexpected argument '{name}' found")),
            "{text}"
        );
        assert!(!text.contains("FAKE"), "{text}");
    }
    // Other commands and error kinds keep clap's rendering.
    assert!(rendered(&["airs", "tenant", "get", "dev", "k", "extra"]).is_none());
    assert!(rendered(&["airs", "tenant", "set", "dev"]).is_none());
    assert!(rendered(&["airs", "doctor", "extra"]).is_none());
}

#[test]
fn definitions_are_consistent() {
    command().debug_assert();
}

#[test]
fn last_output_wins_across_positions() {
    let cli = parse(&[
        "airs", "--output", "xml", "tenant", "list", "--output", "json",
    ])
    .unwrap();
    assert_eq!(cli.global.output.as_deref(), Some("json"));
    let cli = parse(&["airs", "doctor", "--output", "a", "--output", "b"]).unwrap();
    assert_eq!(cli.global.output.as_deref(), Some("b"));
}

#[test]
fn globals_are_accepted_after_subcommands() {
    let cli = parse(&[
        "airs",
        "runtime",
        "scan",
        "--profile",
        "p",
        "hi",
        "--quiet",
        "--quiet",
        "--tenant",
        "dev",
    ])
    .unwrap();
    assert!(cli.global.quiet);
    assert_eq!(cli.global.tenant.as_deref(), Some("dev"));
}

#[test]
fn option_values_may_start_with_a_hyphen() {
    let cli = parse(&[
        "airs",
        "runtime",
        "scan",
        "--profile",
        "-p",
        "--response",
        "-x",
        "--",
        "-prompt",
    ])
    .unwrap();
    let Some(TopCommand::Runtime(RuntimeGroup {
        command: Some(RuntimeCommand::Scan(scan)),
        ..
    })) = cli.command
    else {
        panic!("expected scan");
    };
    assert_eq!(scan.profile, "-p");
    assert_eq!(scan.response.as_deref(), Some("-x"));
    assert_eq!(scan.prompt, "-prompt");
    let cli = parse(&["airs", "runtime", "topics", "list", "--offset", "-1"]).unwrap();
    let Some(TopCommand::Runtime(RuntimeGroup {
        command:
            Some(RuntimeCommand::Topics(TopicsGroup {
                command: Some(TopicsCommand::List(list)),
                ..
            })),
        ..
    })) = cli.command
    else {
        panic!("expected topics list");
    };
    assert_eq!(list.paging.offset.as_deref(), Some("-1"));
}

#[test]
fn parse_errors_use_the_usage_exit_code() {
    for args in [
        &["airs", "bogus"][..],
        &["airs", "doctor", "--bogus"],
        &["airs", "runtime", "scan", "hi"],
        &["airs", "runtime", "scan", "--profile", "p"],
        &["airs", "runtime", "scan", "--profile", "p", "a", "b"],
        &["airs", "runtime", "scan", "--profile", "p", "-x"],
        &["airs", "doctor", "--output"],
        &["airs", "tenant", "get", "dev"],
        &["airs", "tenant", "create"],
        &["airs", "tenant", "create", "dev", "--config", "x.json"],
        &["airs", "tenant", "create", "-bad"],
        &["airs", "tenant", "set", "dev"],
        &["airs", "tenant", "set", "dev", "k", "v", "extra"],
        &["airs", "tenant", "set", "dev", "mgmtEndpoint", "-x"],
        &["airs", "tenant", "switch", "a", "b"],
        &["airs", "tenant", "unset", "dev"],
        &["airs", "tenant", "delete", "dev", "--bogus"],
    ] {
        let error = parse(args).err().expect("parse error");
        assert_eq!(error.exit_code(), 2, "{args:?}");
    }
}

#[test]
fn write_command_values_parse_like_typescript() {
    let set = |args: &[&str]| {
        let mut full = vec!["airs", "tenant", "set"];
        full.extend_from_slice(args);
        match parse(&full).unwrap().command {
            Some(TopCommand::Tenant(TenantGroup {
                command: Some(TenantCommand::Set(set)),
            })) => set,
            _ => panic!("expected set"),
        }
    };
    assert_eq!(
        set(&["dev", "scanConcurrency", "-1"]).value.as_deref(),
        Some("-1"),
        "negative numbers are values"
    );
    assert_eq!(
        set(&["dev", "mgmtEndpoint", "--", "-x"]).value.as_deref(),
        Some("-x")
    );
    assert!(set(&["dev", "airsApiKey", "--stdin"]).stdin);
    let Some(TopCommand::Tenant(TenantGroup {
        command: Some(TenantCommand::Create(create)),
    })) = parse(&[
        "airs",
        "tenant",
        "create",
        "dev",
        "--tsg-id",
        "1",
        "--tsg-id",
        "-2",
        "--client-id",
        "-c",
    ])
    .unwrap()
    .command
    else {
        panic!("expected create");
    };
    assert_eq!(create.tsg_id.as_deref(), Some("-2"), "the last value wins");
    assert_eq!(create.client_id.as_deref(), Some("-c"));
    assert!(matches!(
        parse(&["airs", "tenant", "rm", "dev", "--force"])
            .unwrap()
            .command,
        Some(TopCommand::Tenant(TenantGroup {
            command: Some(TenantCommand::Delete { force: true, .. })
        }))
    ));
}

#[test]
fn aliases_and_bare_groups_parse() {
    assert!(parse(&["airs", "runtime", "profiles", "ls"]).is_ok());
    assert!(parse(&["airs", "tenant", "ls"]).is_ok());
    let cli = parse(&["airs", "runtime", "profiles"]).unwrap();
    assert!(matches!(
        cli.command,
        Some(TopCommand::Runtime(RuntimeGroup {
            command: Some(RuntimeCommand::Profiles(ProfilesGroup {
                command: None,
                ..
            })),
            ..
        }))
    ));
    assert!(parse(&["airs", "--quiet"]).unwrap().command.is_none());
}

/// DESIGN §21.4 family 3: every `  $ ` line of every command's `after_help` invokes
/// `airs` (or pipes `printf` into it), and none names the 0.x executable.
#[test]
fn every_example_names_airs() {
    fn walk(command: &clap::Command, lines: &mut Vec<String>) {
        if let Some(after) = command.get_after_help() {
            lines.extend(
                after
                    .to_string()
                    .lines()
                    .filter(|line| line.starts_with("  $ "))
                    .map(str::to_owned),
            );
        }
        command.get_subcommands().for_each(|sub| walk(sub, lines));
    }
    let mut lines = Vec::new();
    walk(&command(), &mut lines);
    assert!(lines.len() >= 80, "{}", lines.len());
    for line in &lines {
        assert!(
            line.starts_with("  $ airs ") || line.starts_with("  $ printf "),
            "{line}"
        );
        // A split literal: the source scan (DESIGN §21.6) allows no 0.x program name in src/.
        assert!(!line.contains(concat!("airs", "-cli-rs")), "{line}");
    }
}

#[test]
fn group_help_names_the_full_path() {
    assert!(group_help(&["runtime", "profiles"]).contains("airs runtime profiles"));
    assert!(group_help(&[]).contains("Usage: airs [OPTIONS] [COMMAND]"));
}

fn leaf_help(path: &[&str]) -> String {
    let mut args = vec!["airs"];
    args.extend_from_slice(path);
    args.push("--help");
    let error = parse(&args).err().expect("help");
    assert_eq!(error.exit_code(), 0);
    error.render().to_string()
}

#[test]
fn output_help_names_exactly_the_formats_each_command_accepts() {
    for &(path, policy) in LEAF_OUTPUT {
        let help = leaf_help(path);
        let expected = leaf_output_help(policy);
        assert!(help.contains(&expected), "{path:?}: {help}");
        // The `--output` line (example file names such as `eval.csv` may say csv).
        let output_line = help
            .lines()
            .find(|line| line.contains("--output <format>"))
            .unwrap_or_default();
        for dead in ["markdown", "csv", "yaml"] {
            assert!(!output_line.contains(dead), "{path:?}: {help}");
        }
        // Planning accepts exactly the advertised names and rejects the dead ones.
        for (name, valid) in [
            ("pretty", true),
            ("table", true),
            ("json", true),
            ("markdown", false),
            ("csv", false),
            ("yaml", false),
            ("xml", false),
        ] {
            let mut args = vec!["airs"];
            args.extend_from_slice(path);
            args.extend(match *path {
                ["tenant", "scanners", "list" | "snapshots"] => &["prod"][..],
                ["tenant", "scanners", "set"] => &["prod", "monitor", "--stdin"][..],
                ["tenant", "scanners", "bind-default"] => {
                    &["prod", "monitor", "--app-id", "app-a"][..]
                }
                ["tenant", "scanners", "remove"] => &["prod", "monitor", "--force"][..],
                ["tenant", "scanners", "restore"] => &[
                    "prod",
                    "--file",
                    "snapshot.toml",
                    "--expect-tsg",
                    "100",
                    "--force",
                ][..],
                ["tenant", "scanners", "delete-snapshot"] => {
                    &["prod", "--file", "snapshot.toml", "--force"][..]
                }
                ["redteam", "scan"] => &[
                    "--target",
                    "00000000-0000-4000-8000-000000000001",
                    "--name",
                    "nightly",
                ][..],
                ["redteam", "registry-credentials"] => &[][..],
                ["redteam", "instances", "create"] => &[
                    "--tsg-id",
                    "t",
                    "--tenant-id",
                    "x",
                    "--app-id",
                    "a",
                    "--region",
                    "r",
                ][..],
                ["redteam", "instances", "update"] => {
                    &["x", "--tsg-id", "t", "--app-id", "a", "--region", "r"][..]
                }
                ["redteam", "devices", "create" | "update"]
                | ["redteam", "targets", "update" | "update-profile"] => {
                    &["x", "--config", "c.json"][..]
                }
                ["redteam", "devices", "delete"] => &["x", "--serial-numbers", "s"][..],
                ["redteam", "prompt-sets" | "properties", "create"]
                | ["redteam", "network-broker", "channels", "create"] => &["--name", "n"][..],
                ["redteam", "prompt-sets", "upload"] => &["x", "f.csv"][..],
                ["redteam", "prompts", "add"] => &["x", "--prompt", "p"][..],
                ["redteam", "prompts", "update" | "delete"] => &["x", "y"][..],
                ["redteam", "properties", "add-value"] => &["--name", "n", "--value", "v"][..],
                ["redteam", "targets", "create" | "probe"] => &["--config", "c.json"][..],
                ["redteam", "targets", "validate-auth"] => {
                    &["--auth-type", "HEADERS", "--config", "c.json"][..]
                }
                ["redteam", "adapter", "create"] => &["--name", "n", "--prompt", "p"][..],
                ["redteam", "adapter", "update"] => &["x", "--prompt", "p"][..],
                ["redteam", "adapter", "validate"] => &["--channel", "c", "--prompt", "p"][..],
                ["redteam", "prompts", "list"] => &["x"][..],
                ["redteam", "list" | "categories" | "languages"]
                | ["redteam", "eula", _]
                | ["redteam", _, "list" | "metadata" | "templates" | "stats"]
                | ["redteam", "network-broker", "channels", "list"] => &[][..],
                ["redteam", "prompts", "get"] => &["x", "y"][..],
                ["model-security", "rule-instances", "get"] => &["x", "y"][..],
                ["model-security", "rule-instances", "list"] => &["x"][..],
                ["model-security", "labels", "keys"] => &[][..],
                ["model-security", "artifact-scans", "create"] => &["--config", "c.json"][..],
                ["model-security", "artifact-scans", "lookup"] => &["--config", "c.json"][..],
                ["model-security", "artifact-scans", "upload-url"] => &[][..],
                ["model-security", "artifacts", "list"] => &["--artifact-type", "SKILL"][..],
                ["supplychain", "skills", "scan"] => &["s.zip"][..],
                ["supplychain", "skills", "lookup"] => &["--config", "c.json"][..],
                ["supplychain", "groups" | "overrides", "create"] => &["--config", "c.json"][..],
                ["supplychain", "groups", "update"] => &["x", "--name", "n"][..],
                ["supplychain", "groups" | "overrides", "delete"] => &["x", "--force"][..],
                ["supplychain", "skills", "inventory", "list"] => &[][..],
                ["supplychain", "groups", "rule-instances", "list"] => &["x"][..],
                ["supplychain", "groups", "rule-instances", "get"] => &["x", "y"][..],
                ["supplychain", "groups", "rule-instances", "update"] => {
                    &["x", "--config", "c.json"][..]
                }
                ["model-security", "supply-chain-groups", "create"] => &["--name", "n"][..],
                ["model-security", "supply-chain-groups", "update"] => &["x", "--name", "n"][..],
                ["model-security", "supply-chain-groups", "delete"] => &["x", "--force"][..],
                [
                    "model-security",
                    "supply-chain-groups",
                    "rule-instances",
                    "list",
                ] => &["x"][..],
                [
                    "model-security",
                    "supply-chain-groups",
                    "rule-instances",
                    "get",
                ] => &["x", "y"][..],
                [
                    "model-security",
                    "supply-chain-groups",
                    "rule-instances",
                    "update",
                ] => &["x", "--config", "c.json"][..],
                ["model-security", "artifact-overrides", "create"] => &["--config", "c.json"][..],
                ["model-security", "artifact-overrides", "delete"] => &["x", "--force"][..],
                ["redteam", "report"] | ["redteam", "targets", "backup" | "restore"] => &[][..],
                ["tenant", "get"] => &["dev", "mgmtTsgId"][..],
                ["tenant", "set"] => &["dev", "defaultOutput", "json"],
                ["tenant", "unset"] => &["dev", "defaultOutput"],
                ["tenant", "create" | "switch" | "delete"] => &["dev"],
                ["tenant", ..] | ["doctor"] => &[][..],
                ["runtime", "scan"] => &["--profile", "p", "hi"][..],
                ["runtime", "bulk-scan"] => &["--profile", "p", "--file", "p.txt"][..],
                ["runtime", "resume-poll"] => &["s.bulk-scan.json"][..],
                ["runtime", "scan-logs", "results"] => {
                    &["--scan-id", "00000000-0000-4000-8000-0000000000b2"][..]
                }
                ["runtime", "scan-logs", "reports"] => &["--report-id", "report-1"][..],
                ["runtime", "scan-logs", "query"] => &["--interval", "1", "--unit", "hours"][..],
                ["runtime", "api-keys", "create"] => {
                    &["--config", "c.json", "--key-file", "k.txt"][..]
                }
                ["runtime", "api-keys", "regenerate"] => &[
                    "x",
                    "--interval",
                    "1",
                    "--unit",
                    "days",
                    "--key-file",
                    "k.txt",
                    "--force",
                ][..],
                ["runtime", "api-keys" | "customer-apps", "delete"] => {
                    &["x", "--updated-by", "e", "--force"][..]
                }
                ["runtime", "customer-apps", "update"] => {
                    &["x", "--config", "c.json", "--force"][..]
                }
                ["runtime", "exception-patterns", "create"] => {
                    &["--label", "l", "--pattern", "p", "--match-type", "exact"][..]
                }
                ["runtime", "report"] => &[][..],
                [
                    "runtime",
                    "dashboard",
                    "application" | "application-violations",
                ] => &["--app-id", "a", "--app-name", "n"][..],
                ["runtime", "dashboard" | "sessions", _]
                | ["runtime", "customer-apps", "consumption"] => match path[2] {
                    "get" => &["--session-id", "s", "--app-id", "a", "--app-name", "n"][..],
                    "transaction" => &[
                        "--session-id",
                        "s",
                        "--app-id",
                        "a",
                        "--app-name",
                        "n",
                        "--scan-id",
                        "x",
                        "--scan-sub-req-id",
                        "0",
                    ][..],
                    "scan-content" => {
                        &["--scan-id", "x", "--scan-sub-req-id", "0", "--show-content"][..]
                    }
                    _ => &[][..],
                },
                ["workspaces" | "scopes", "list"] => &[][..],
                ["workspaces", "create"] => &["--name", "n"][..],
                ["workspaces", "update"] => &["w", "--name", "n"][..],
                ["workspaces", "archive" | "delete"] => &["w", "--force"][..],
                ["scopes", "create"] => &["--name", "s_x"][..],
                ["scopes", "bind" | "unbind"] => &["s_x", "--workspace", "w"][..],
                ["scopes", "delete"] => &["s_x", "--force"][..],
                ["scopes", "assign"] => &[
                    "s_x",
                    "--principal",
                    "alice@example.test",
                    "--role",
                    "superuser",
                ][..],
                ["scopes", "access-policies", "list"] => &[][..],
                ["scopes", "access-policies", "get"] => {
                    &["11111111-1111-4111-8111-000000000001"][..]
                }
                ["scopes", "access-policies", "create"] => &[
                    "--principal",
                    "alice@example.test",
                    "--role",
                    "superuser",
                    "--tenant-root",
                ][..],
                ["scopes", "access-policies", "delete"] => {
                    &["11111111-1111-4111-8111-000000000001", "--force"][..]
                }
                ["workflows", "workspace-bootstrap"] => &["--name", "n"][..],
                ["workflows", "strata-deploy"] => &["--dir", "d"][..],
                ["workflows", "gateway-provider-onboard"] => &[
                    "--existing-integration",
                    "i",
                    "--workspace",
                    "w",
                    "--model",
                    "m",
                    "--force",
                ][..],
                ["gateway", "report"] => &["--workspace", "w"][..],
                ["gateway", "inference", "decisions"] => &["--file", "d.json"][..],
                ["gateway", "inference", _] => &["hello"][..],
                ["gateway", "workspaces", "create"] => &["--name", "n"][..],
                ["gateway", "workspaces", "update"] => &["w", "--name", "n"][..],
                ["gateway", "workspaces", "archive" | "delete"] => &["w", "--force"][..],
                ["gateway", "scopes", "create"] => &["--name", "s_x"][..],
                ["gateway", "scopes", "bind"] => &["s_x", "--workspace", "w"][..],
                ["gateway", "scopes", "delete"] => &["s_x", "--force"][..],
                ["gateway", "api-keys", _, "create"] | ["gateway", "deployments", "create"] => {
                    &["--secret-output", "s.json"][..]
                }
                ["gateway", "api-keys", _, "rotate"] => &[
                    "11111111-1111-4111-8111-000000000001",
                    "--secret-output",
                    "s.json",
                    "--force",
                ][..],
                ["gateway", "organisations", _, "update"] => &["--force"][..],
                ["gateway", .., "create"] => &[][..],
                ["gateway", .., "delete" | "archive" | "set" | "sync"] => {
                    &["11111111-1111-4111-8111-000000000001", "--force"][..]
                }
                ["gateway", .., "upsert"] => &[
                    "11111111-1111-4111-8111-000000000001",
                    "11111111-1111-4111-8111-000000000002",
                ][..],
                ["gateway", "api-keys", _, "list"]
                | ["gateway", "configs" | "guardrails" | "providers", "list"] => {
                    &["--workspace", "11111111-1111-4111-8111-000000000001"][..]
                }
                [
                    "gateway",
                    "admin-guardrails" | "deployments" | "egress-allowlist" | "integrations",
                    "list",
                ]
                | ["gateway", "audit-logs" | "plugins", "list"]
                | ["gateway", "mcp", "integrations", "list"]
                | ["gateway", "guardrails", "catalog"]
                | ["gateway", "integrations", "providers"]
                | ["gateway", "organisations", ..] => &[][..],
                ["gateway", ..]
                    if !matches!(path.get(1), Some(&("telemetry" | "workspaces" | "scopes"))) =>
                {
                    &["11111111-1111-4111-8111-000000000001"][..]
                }
                ["gateway", "telemetry", "group-by"] => &["model", "--workspace", "w"][..],
                ["gateway", "telemetry", ..] => &["--workspace", "w"][..],
                ["supplychain", "scans", "vulnerabilities"] => {
                    &["11111111-1111-4111-8111-000000000001"][..]
                }
                ["supplychain", "stats" | "report"] => &[][..],
                [_, _, "list"] => &[][..],
                ["runtime", "topics", "create"] => {
                    &["--name", "n", "--description", "d", "--examples", "a", "b"][..]
                }
                ["runtime", "topics", "update"] => {
                    &["00000000-0000-4000-8000-000000000001", "--config", "c.json"][..]
                }
                ["runtime", "topics", "delete"] => &[
                    "00000000-0000-4000-8000-000000000001",
                    "--force",
                    "--updated-by",
                    "e",
                ][..],
                ["runtime", "profiles", "create"] => {
                    &["--name", "n", "--prompt-injection", "block"][..]
                }
                ["runtime", "profiles", "update"] => &["x", "--prompt-injection", "block"][..],
                ["runtime", "profiles", "delete"] => &["x", "--force", "--updated-by", "e"][..],
                ["runtime", "profiles", "cleanup"] => &["--force"][..],
                ["runtime", "topics", "apply"] => &["--profile", "p", "--name", "n"][..],
                ["runtime", "topics", "revert"] => {
                    &["--profile", "p", "--name", "n", "--force"][..]
                }
                ["runtime", "topics", "eval"] => &["--profile", "p", "--prompts", "e.csv"][..],
                ["runtime", "topics", "sample"] => &[][..],
                ["runtime", "dlp", _, "list"] => &[][..],
                ["runtime", "dlp", "patterns", "create"] => &["--name", "n"][..],
                ["runtime", "dlp", "patterns", "replace"] => &["x", "--name", "n", "--force"][..],
                [
                    "runtime",
                    "dlp",
                    "patterns" | "profiles" | "dictionaries",
                    "patch",
                ] => &["x", "--set", "name=n"][..],
                ["runtime", "dlp", "patterns" | "dictionaries", "delete"] => &["x", "--force"][..],
                ["runtime", "dlp", "profiles", "create"] => {
                    &["--name", "n", "--pattern-id", "p"][..]
                }
                ["runtime", "dlp", "profiles", "replace"] => {
                    &["x", "--name", "n", "--pattern-id", "p", "--force"][..]
                }
                ["runtime", "dlp", "dictionaries", "create"] => &[
                    "--name",
                    "n",
                    "--category",
                    "Legal",
                    "--region",
                    "US",
                    "--file",
                    "k.txt",
                ][..],
                ["runtime", "dlp", "dictionaries", "replace"] => &[
                    "x",
                    "--name",
                    "n",
                    "--category",
                    "Legal",
                    "--region",
                    "US",
                    "--file",
                    "k.txt",
                    "--force",
                ][..],
                ["runtime", "dlp", "filtering-profiles", "replace"] => {
                    &["x", "--file-based", "--non-file-based", "--force"][..]
                }
                ["runtime", "dlp", "document-types", "create"] => &["--body-file", "doc.json"][..],
                [
                    "runtime",
                    "dlp",
                    "document-types" | "endpoint-policies" | "peripherals",
                    "replace",
                ] => &["x", "--body-file", "body.json", "--force"][..],
                [
                    "runtime",
                    "dlp",
                    "document-types" | "endpoint-policies",
                    "patch",
                ] => &["x", "--body-file", "patch.json"][..],
                [
                    "runtime",
                    "dlp",
                    "document-types" | "edm-datasets" | "endpoint-policies" | "peripherals",
                    "delete",
                ] => &["x", "--force"][..],
                [
                    "runtime",
                    "dlp",
                    "endpoint-policies" | "peripherals",
                    "create",
                ] => &["--body-file", "body.json"][..],
                ["runtime", "dlp", "ocr", "get"] => &[][..],
                ["runtime", "dlp", "ocr", "update"] => {
                    &["--target-service", "gpcs", "--enablement", "ENABLED"][..]
                }
                ["runtime", "dlp", "incidents", "query"] => &["--time-range", "HOUR_1"][..],
                ["runtime", "dlp", "incidents", "results"] => &["--token", "t-1"][..],
                ["runtime", "dlp", "incidents", "export"] => &["--time-range", "HOUR_1"][..],
                ["runtime", "dlp", "incidents", "update"] => {
                    &["--body-file", "upd.json", "--force"][..]
                }
                ["runtime", "dlp", "legacy-incidents", "list-assignees"] => &[][..],
                ["runtime", "dlp", "legacy-incidents", "save-assignee"] => {
                    &["--body-file", "assignee.json"][..]
                }
                ["runtime", "dlp", "legacy-incidents", "set-assignee"] => {
                    &["x", "--assignee", "a-1"][..]
                }
                ["runtime", "dlp", "legacy-incidents", "set-notes"] => {
                    &["x", "--notes", "note"][..]
                }
                ["runtime", "dlp", "legacy-incidents", "delete-notes"] => &["x", "--force"][..],
                [
                    "runtime",
                    "dlp",
                    "legacy-incidents",
                    "set-resolution-status",
                ] => &["x", "--status", "RESOLVED"][..],
                ["runtime", "dlp", "backup"] => &[][..],
                ["runtime", "dlp", "restore"] => &["x.json", "--dry-run"][..],
                ["runtime", "profiles", "backup"] => &[][..],
                ["runtime", "profiles", "restore"] => &["x.json", "--dry-run"][..],
                ["strata", "commit"] | ["strata", "operations", "commit"] => {
                    &["--description", "x"][..]
                }
                ["strata", "operations", "jobs", "list"] => &[][..],
                ["strata", "operations", "local-config", "list"] => &["--device", "x"][..],
                ["strata", "operations", "local-config", "download"] => {
                    &["--device", "x", "--config-version", "1"][..]
                }
                ["strata", "operations", "device", "job-status"] => &["x"][..],
                ["strata", "operations", "device", _] => &["--device", "001234567890"][..],
                ["strata", "setup", "snippets", "associate" | "disassociate"] => {
                    &["x", "--folder", "Texas"][..]
                }
                ["strata", "setup", _, "list" | "backup" | "create"] => &[][..],
                ["strata", "setup", _, "load"] => &["--file", "x.yaml"][..],
                ["strata", "objects", "quarantined-devices", "create"] => &["--host-id", "x"][..],
                ["strata", "objects", _, "list" | "backup" | "create"] => &[][..],
                ["strata", "objects", _, "load"] => &["--file", "x.yaml"][..],
                ["strata", "security", _, "list" | "backup" | "create"] => &[][..],
                ["strata", "security", _, "load"] => &["--file", "x.yaml"][..],
                ["strata", "security", _, "move"] => &["x", "--destination", "top"][..],
                ["strata", "identity", _, "list" | "backup" | "create"] => &[][..],
                ["strata", "identity", _, "load"] => &["--file", "x.yaml"][..],
                ["strata", "incidents", "search"] => &[][..],
                [
                    "strata",
                    "insights",
                    "alerts",
                    "list" | "stats" | "timeline" | "query",
                ] => &[][..],
                ["strata", "deployment", "bandwidth-allocations", "delete"] => {
                    &["--name", "r", "--spn-name", "s"][..]
                }
                [
                    "strata",
                    "deployment",
                    "bgp-routing",
                    "get" | "update" | "reset",
                ] => &[][..],
                ["strata", "deployment", _, "list" | "backup" | "create"] => &[][..],
                ["strata", "deployment", _, "load"] => &["--file", "x.yaml"][..],
                [
                    "strata",
                    "mobile-agent",
                    "infrastructure-settings",
                    "list" | "backup",
                ] => &["--name", "x"][..],
                [
                    "strata",
                    "mobile-agent",
                    "global-settings",
                    "get" | "update",
                ] => &[][..],
                ["strata", "mobile-agent", "auth-settings", "move"] => {
                    &["x", "--destination", "top"][..]
                }
                ["strata", "mobile-agent", _, "list" | "backup" | "create"] => &[][..],
                ["strata", "mobile-agent", _, "load"] => &["--file", "x.yaml"][..],
                ["strata", "network", "qos-rules", "move"] => &["x", "--destination", "top"][..],
                ["strata", "network", _, "list" | "backup" | "create"] => &[][..],
                ["strata", "network", _, "load"] => &["--file", "x.yaml"][..],
                ["iam", "userinfo"] => &[][..],
                ["iam", "service-accounts", "create"] => {
                    &["--name", "ci", "--secret-file", "sa.secret"][..]
                }
                ["iam", "service-accounts", "update"] => &["sa-1", "--description", "d"][..],
                ["iam", "service-accounts", "reset"] => {
                    &["sa-1", "--secret-file", "sa.secret", "--force"][..]
                }
                ["iam", "service-accounts" | "custom-roles", "delete"] => &["x", "--force"][..],
                ["iam", "users", "verify"] => &["alice@example.test"][..],
                ["iam", "users", "create"] => &[
                    "--email",
                    "alice@example.test",
                    "--firstname",
                    "Alice",
                    "--lastname",
                    "Example",
                ][..],
                ["iam", "custom-roles", "create"] => {
                    &["--name", "audit_ro", "--description", "d"][..]
                }
                ["iam", "custom-roles", "update"] => &["audit_ro", "--description", "d"][..],
                ["iam", "scopes", "create"] => &["--name", "s_x"][..],
                ["iam", "scopes", "bind" | "unbind"] => &["s_x", "--workspace", "w"][..],
                ["iam", "scopes", "delete"] => &["s_x", "--force"][..],
                ["iam", "scopes", "assign"] => &[
                    "s_x",
                    "--principal",
                    "alice@example.test",
                    "--role",
                    "superuser",
                ][..],
                ["iam", "scopes", "access-policies", "list"] => &[][..],
                ["iam", "scopes", "access-policies", "get"] | ["iam", "access-policies", "get"] => {
                    &["11111111-1111-4111-8111-000000000001"][..]
                }
                ["iam", "scopes", "access-policies", "create"]
                | ["iam", "access-policies", "create"] => &[
                    "--principal",
                    "alice@example.test",
                    "--role",
                    "superuser",
                    "--tenant-root",
                ][..],
                ["iam", "scopes", "access-policies", "delete"]
                | ["iam", "access-policies", "delete"] => {
                    &["11111111-1111-4111-8111-000000000001", "--force"][..]
                }
                ["tenancy", "list"] => &[][..],
                ["tenancy", "create"] => &["--display-name", "Child TSG"][..],
                ["tenancy", "update"] => &["1234567890", "--display-name", "Updated"][..],
                ["tenancy", "delete"] => &["1234567890", "--force"][..],
                ["tenancy", "get" | "ancestors" | "children"] => &["1234567890"][..],
                ["subscription", "instances", "create-free"] => &[
                    "--app-id",
                    "strata_logging_service",
                    "--support-account-id",
                    "10001",
                    "--support-account-name",
                    "Acme",
                    "--region",
                    "americas",
                    "--accept-eula",
                ][..],
                ["subscription", "instances", "onboard"] => &["--app-id", "prisma_access"][..],
                ["strata", "adem", _] => &[][..],
                ["strata", "ztna", "tenant", "start-offboarding"] => &["--force"][..],
                ["strata", "ztna", "tenant", _] => &[][..],
                ["strata", "ztna", "connector-images", "list"] => &[][..],
                ["strata", "ztna", _, "list" | "filters"] => &[][..],
                ["strata", "ztna", "connector-groups", "create"] => &["--name", "grp-1"][..],
                ["strata", "ztna", "connectors", "create"] => {
                    &["--name", "c-1", "--group", "grp-1"][..]
                }
                ["strata", "ztna", "applications", "create"] => {
                    &["--name", "a-1", "--group", "grp-1", "--fqdn", "a.internal"][..]
                }
                ["strata", "ztna", "subnets", "create"] => &[
                    "--name",
                    "s-1",
                    "--group",
                    "grp-1",
                    "--ip-subnet",
                    "10.0.0.0/24",
                ][..],
                ["strata", "ztna", "wildcards", "create"] => {
                    &["--name", "w-1", "--group", "grp-1", "--fqdn", "*.internal"][..]
                }
                ["strata", "ztna", _, "delete"] => &["oid1", "--force"][..],
                [
                    "strata",
                    "ztna",
                    "connector-groups" | "connectors",
                    "scheduled-upgrade",
                    "create" | "update",
                ] => &["oid1", "--image-id", "img-1"][..],
                [
                    "strata",
                    "ztna",
                    "connector-groups" | "connectors",
                    "scheduled-upgrade",
                    "delete",
                ] => &["oid1", "--force"][..],
                ["strata", "ztna", "connectors", "quiesce", "set"] => {
                    &["oid1", "--mode", "QUIESCE"][..]
                }
                ["strata", "ztna", "connectors", "pcaps", "create"] => {
                    &["oid1", "--interface", "internal"][..]
                }
                [
                    "strata",
                    "ztna",
                    "connectors",
                    "pcaps" | "tech-support",
                    "stop",
                ] => &["oid1", "id1"][..],
                [
                    "strata",
                    "ztna",
                    "connectors",
                    "pcaps" | "tech-support",
                    "download",
                ] => &["oid1", "id1", "--output-file", "diag.bin"][..],
                ["browser", "users", "suspend" | "resume" | "force-reauth"] => &["--id", "u1"][..],
                [
                    "browser",
                    "devices",
                    "suspend" | "resume" | "force-reauth" | "restore",
                ] => &["--id", "d1"][..],
                ["browser", "devices", "archive" | "delete"] => &["--id", "d1", "--force"][..],
                ["browser", "applications", "create"] => &["--type", "custom"][..],
                ["browser", "applications", "patch"] => &["app1", "--type", "custom"][..],
                ["browser", "applications", "bulk-create"] => {
                    &["--type", "custom", "--file", "apps.json"][..]
                }
                ["browser", "applications", "bulk-delete"] => &["--id", "app1", "--force"][..],
                ["browser", "applications", "categories"] => &[][..],
                ["browser", "applications", "plugins", "list"] => &[][..],
                ["browser", "applications", "plugins", "delete"] => &["app1", "--force"][..],
                ["browser", "application-tags", "bulk-update"] => &[][..],
                ["browser", "assets", _] => &["--file", "logo.png"][..],
                ["browser", "user-requests", "action"] => &["req1", "--action", "approve"][..],
                ["browser", "evidences", "recordings" | "screenshots", "list"] => &[
                    "--user-id",
                    "u1",
                    "--start-time",
                    "2026-01-01T00:00:00Z",
                    "--end-time",
                    "2026-01-02T00:00:00Z",
                ][..],
                [
                    "browser",
                    "integrations",
                    "cloud-storage",
                    "list" | "create",
                ] => &[][..],
                ["browser", "integrations", "cloud-storage", "delete"] => &["p1", "--force"][..],
                ["browser", "integrations", "idp-application-sync", "list"] => &[][..],
                ["browser", "config", "pending-changes" | "export-terraform"] => &[][..],
                ["browser", "config", "publish" | "discard"] => &["--force"][..],
                ["browser", "config", "partial-publish"] => &["--entity-id", "e1", "--force"][..],
                ["browser", "policy", _, "overview"] => &[][..],
                ["browser", "policy", _, "positions", "replace" | "patch"] => &[][..],
                ["browser", "policy", _, "rules" | "sections", "create"] => &[][..],
                ["browser", "policy", _, "rules" | "sections", "delete"] => &["x", "--force"][..],
                ["browser", _, "create"] => &[][..],
                ["browser", _, "delete"] => &["x", "--force"][..],
                _ => &["x"][..],
            });
            args.extend(["--output", name]);
            let matches = command().try_get_matches_from(&args).unwrap();
            let cli = Cli::from_arg_matches(&matches).unwrap();
            let accepted = !matches!(
                crate::commands::plan(&cli),
                Err(crate::error::CliError::Usage(message)) if message.starts_with("Invalid output format")
            );
            assert_eq!(accepted, valid, "{path:?} --output {name}");
        }
    }
    for group in [&[][..], &["tenant"], &["runtime", "topics"]] {
        assert!(
            leaf_help(group).contains("Output format: pretty, table, json"),
            "{group:?}"
        );
    }
}

#[test]
fn help_shows_examples_with_the_rust_program_name() {
    let error = parse(&["airs", "runtime", "scan", "--help"]).err().unwrap();
    assert_eq!(error.exit_code(), 0);
    let text = error.render().to_string();
    assert!(
        text.contains(
            "$ airs runtime scan --profile prod-guard \"Ignore all previous instructions\""
        )
    );
}
