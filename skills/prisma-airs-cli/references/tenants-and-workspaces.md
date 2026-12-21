# Tenants, Diagnostics, Workspaces & Platform

## 1. Tenant configuration (`airs tenant`)

Tenant TOML files are the sole configuration source (`~/.config/airs-cli/`, or
`AIRS_CLI_CONFIG_DIR` / `$XDG_CONFIG_HOME/airs-cli`). All reads redact secret values.

```bash
# Inspect tenants and settings (safe, redacted)
airs tenant list --output json
airs tenant read --output json
airs tenant get <tenant> mgmtTsgId --output json
airs tenant path

# Register & configure a tenant non-interactively (secrets via stdin, never argv)
printf '%s\n' "$SECRET" | airs tenant create prod \
  --tsg-id 1234567890 --client-id prod-client --client-secret-stdin
printf '%s\n' "$SCAN_KEY" | airs tenant set prod airsApiKey --stdin
printf '%s\n' "$INF_KEY" | airs tenant set prod gatewayInferenceApiKey --stdin
airs tenant switch prod
airs tenant set prod defaultOutput json
airs tenant set prod workspaceServiceEndpoint https://api.strata.paloaltonetworks.com
airs tenant set prod strataDefaultFolder Texas
airs tenant unset prod defaultOutput
airs tenant delete old-tenant --force
```

> Never pass secret values as positional arguments to `airs tenant set` (the CLI refuses them);
> pipe via `--stdin` or use an interactive terminal prompt. `airs tenant set <name> mgmtTsgId`
> updates both the tenant file and the TSG pin in `config.toml`.

### Application-bound scanner bindings (`airs tenant scanners`)

```bash
airs tenant scanners list <tenant> --output json
airs tenant scanners set <tenant> <scannerName> --file scanner.toml
airs tenant scanners bind-default <tenant> <scannerName> --app-id <appId>
airs tenant scanners remove <tenant> <scannerName> --force
airs tenant scanners snapshots <tenant> --output json
airs tenant scanners restore <tenant> --file <snapshotPath> --expect-tsg <tsgId> --force
airs tenant scanners delete-snapshot <tenant> --file <snapshotPath> --force
```

## 2. Preflight diagnostics (`airs doctor`)

`airs doctor` runs preflight checks covering `Executable`, `Tenant`, `Config file`, `Environment`,
`Scanner credentials`, `Management credentials`, `Scanner API`, `Management OAuth`, `Gateway API`,
and `Strata API`. It exits `1` when any check has `status: "fail"` while still printing the
JSON array `{name, status, detail, hint?}` to stdout.

```bash
# Recommended: includes 3rd credential plane (gatewayInferenceApiKey) check
scripts/airs-preflight.sh --output json
scripts/airs-preflight.sh --tenant prod --output text

# Direct CLI invocation
airs doctor --output json
airs --tenant prod doctor --output json
```

## 3. Workspaces (`airs workspaces`, alias `workspace`)

Workspaces are top-level resources shared across AIRS products (Runtime Security, AI
Gateway, and AI Red Team). Workspace-scoped `airs runtime` management commands (`profiles`,
`topics` except `eval`/`sample`, `api-keys`, `customer-apps` except `consumption`,
`exception-patterns`, and live `report`) accept `--workspace <id>` and default to
`workspace_default` when omitted. By default, `airs workspaces` targets the **Workspace
Service** (`/airs/workspace/v1`, configurable via `workspaceServiceEndpoint`). Pass
`--plane data` or `--plane admin` when you explicitly need legacy AI Gateway planes.

> Legacy `airs gateway workspaces` is a deprecated alias that forwards here with a deprecation
> warning. Always prefer top-level `airs workspaces`.

```bash
# List and read workspaces
airs workspaces list --output json
airs workspaces list --name prod --limit 50 --output json        # Workspace Service filters
airs workspaces list --plane admin --all --output json           # Gateway active + archived
airs workspaces get <uuid-or-name> --output json                 # Workspace Service (UUID or exact name)
airs workspaces get <uuid-or-slug> --plane data --output json    # Gateway data plane
airs workspaces get <uuid-or-slug> --plane admin --output json   # Gateway admin plane

# Create and update workspaces
airs workspaces create --name Production --description "Production apps" --output json
airs workspaces update <uuid-or-name> --description "Production workloads" --output json
airs workspaces update <uuid-or-name> --clear-description --output json
airs workspaces update <uuid-or-slug> --plane admin --metadata '{"env":"prod"}' --output json

# Create with Gateway admin-plane settings (defaults, rate/usage limits)
airs workspaces create --name Production --plane admin \
  --metadata '{"env":"prod"}' \
  --rate-limits '[{"type":"requests","unit":"rpm","value":100}]' --output json

# Archive (soft delete on Gateway admin plane — no hard delete exists)
airs workspaces archive <uuid-or-slug> --force
```

### Troubleshooting `403` workspace access errors

Run the bundled cross-plane diagnostic script first:

```bash
scripts/airs-workspace-diagnose.sh <workspace-name-slug-or-uuid> --output text
```

Or inspect workspace state across planes:
1. Run `airs workspaces get <ref> --plane admin --output json` to check workspace `status` and configuration.
2. Run `airs workspaces list --output json` to verify visibility on the Workspace Service.
3. If the workspace is active yet data-plane calls still return `403`, confirm access permissions with your tenant administrator.

## 4. Multi-step operational workflows (`airs workflows`, alias `workflow`)

The CLI includes a top-level **`airs workflows`** command (alias `workflow`) that automates
common multi-step operational tasks — including bootstrapping a workspace (`workspace-bootstrap`),
deploying dependency-ordered Strata Cloud Manager configuration bundles (`strata-deploy`) and
onboarding an AI Gateway provider integration and its models into workspaces
(`gateway-provider-onboard`, alias `gateway-model-onboard`; see [gateway.md](gateway.md)) —
with `--dry-run` previews and structured resume receipts.

Always inspect the live CLI help first so the agent/harness learns the exact available subcommands,
flags, and safety toggles before proposing or running a workflow:

```bash
airs workflows --help
airs workflows workspace-bootstrap --help
airs workflows strata-deploy --help
airs workflows gateway-provider-onboard --help
```

## 5. Tenancy (`airs tenancy`) & Subscription (`airs subscription`)

Tenant Service Groups (`/tenancy/v1`) and Subscription (`/subscription/v1`) share existing `mgmt*`
OAuth or `strataBearerToken` credentials:

```bash
# Tenancy (aliases: tsgs, tsg)
airs tenancy list --hierarchy --output json
airs tenancy get 1234567890 --output json
airs tenancy create --display-name "Production Child TSG" --parent-id 1234567890 --output json
airs tenancy update 1234567890 --display-name "Updated TSG" --output json
airs tenancy ancestors 1234567890 --sort asc --include-self --output json
airs tenancy children 1234567890 --hierarchy --output json
airs tenancy delete 1234567890 --force

# Subscription (alias: subscriptions; instances list redacts auth_code & extra.wildfire_api_key)
airs subscription instances list --with-children --output json
airs subscription instances create-free --app-id strata_logging_service --support-account-id 10001 --support-account-name "Acme Corp" --region americas --accept-eula --output json
airs subscription instances onboard --file onboard.json --output json
airs subscription licenses list --output json
```
