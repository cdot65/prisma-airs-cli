# Tenants, Diagnostics, Workspaces & IAM Scopes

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

`airs doctor` runs 9 checks (`Executable`, `Tenant`, `Config file`, `Environment`,
`Scanner credentials`, `Management credentials`, `Scanner API`, `Management OAuth`,
`Gateway API`). It exits `1` when any check has `status: "fail"` while still printing the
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

> Legacy `airs gateway workspaces` and `airs gateway scopes` are deprecated aliases that
> forward here with a deprecation warning. Always prefer top-level `airs workspaces` and
> `airs scopes`.

```bash
# List and read workspaces
airs workspaces list --output json
airs workspaces list --name prod --limit 50 --output json        # Workspace Service filters
airs workspaces list --plane admin --all --output json           # Gateway active + archived
airs workspaces get <uuid-or-name> --output json                 # Workspace Service (UUID or exact name)
airs workspaces get <uuid-or-slug> --plane data --output json    # Gateway data plane
airs workspaces get <uuid-or-slug> --plane admin --output json   # Gateway admin plane

# Update a workspace (Workspace Service default; --plane admin for Gateway settings)
airs workspaces update <uuid-or-name> --description "Production workloads" --output json
airs workspaces update <uuid-or-name> --clear-description --output json
airs workspaces update <uuid-or-slug> --plane admin --metadata '{"env":"prod"}' --output json

# Archive (soft delete on Gateway admin plane — no hard delete exists)
airs workspaces archive <uuid-or-slug> --force
```

### Three-step workspace provisioning workflow

`airs workspaces create --name <name>` automatically orchestrates the required 3-step flow
and rolls back the created IAM scope if workspace creation fails:

1. Creates the IAM scope (`ws_<name>_<suffix>` or `--scope-name <scope>`).
2. Creates the workspace bound to that scope.
3. Binds the IAM scope to the workspace and verifies the record.

```bash
# Automatic 3-step creation (recommended)
airs workspaces create --name Production --description "Production apps" --output json

# Automatic 3-step creation with an explicit scope name
airs workspaces create --name Production --scope-name ws_production_bx7qw0 --output json

# Bind a pre-existing IAM scope instead of creating one
airs workspaces create --name Staging --scope-name ws_staging_q1x8mz --existing-scope --output json

# Create with Gateway admin-plane settings (users, defaults, rate/usage limits)
airs workspaces create --name Production --plane admin \
  --metadata '{"env":"prod"}' \
  --rate-limits '[{"type":"requests","unit":"rpm","value":100}]' --output json
```

### Guided 4-step easy button (`airs workflows workspace-bootstrap`, alias `workflow`)

Orchestrate **IAM scope → Workspace Service workspace → bind → assign CLI service account
(`mgmtClientId`) and additional principals** in one declarative command, with offline
`--dry-run` planning, per-step toggles, idempotent `409` duplicate handling, and structured
partial-failure receipts with exact `resumeCommands`:

```bash
# Preview the 4-step plan offline (zero API calls)
airs workflows workspace-bootstrap --name Billing --description "Billing workloads" --dry-run --output json

# Run all 4 steps (assigns active tenant mgmtClientId as superuser by default) + extra user
airs workflows workspace-bootstrap --name Billing --description "Billing workloads" \
  --assign alice@example.com:view_only_admin --output json

# Reuse an existing workspace/scope, skip bind, customize self-role, or opt out of self-assignment
airs workflows workspace-bootstrap --workspace Billing --existing-scope --skip-bind \
  --self-role view_only_admin --assign bob@example.com:superuser --output json
airs workflows workspace-bootstrap --name Staging --skip-bind --no-assign-self --output json
```

## 4. IAM scopes & access policies (`airs scopes`, alias `scope`)

Manage SCM IAM scopes (`/iam/v1/scopes`) and IAM access policies (`/iam/v1/access_policies`,
alias `policies`) directly when inspecting permissions, assigning users or service accounts
to scopes, or executing the 3-step provisioning flow manually:

```bash
airs scopes list --output json
airs scopes get ws_production_bx7qw0 --output json
airs scopes create --name ws_production_bx7qw0 --description "Production scope" --output json
airs scopes bind ws_production_bx7qw0 --workspace 35fb1b16-e94a-48ce-861e-55eb136b6069 --output json
airs scopes unbind ws_production_bx7qw0 --workspace 35fb1b16-e94a-48ce-861e-55eb136b6069 --output json
airs scopes assign ws_production_bx7qw0 --principal alice@example.com --role superuser --output json
airs scopes assign ws_production_bx7qw0 --principal alice@example.com --role view_only_admin --output json
airs scopes delete ws_production_bx7qw0 --force

# IAM access policies CRUD (scope, tenant root, or explicit PRN)
airs scopes access-policies list --output json
airs scopes access-policies list --scope ws_production_bx7qw0 --output json
airs scopes access-policies list --principal alice@example.com --role view_only_admin --output json
airs scopes access-policies get <policyId> --output json
airs scopes access-policies create --principal alice@example.com --role superuser --scope ws_production_bx7qw0 --output json
airs scopes access-policies create --principal alice@example.com --role view_only_admin --tenant-root --output json
airs scopes access-policies create --principal alice@example.com --role superuser --resource prn:123456789::::ws_production_bx7qw0 --output json
airs scopes access-policies delete <policyId> --force
```

> Built-in SCM IAM role slugs include `superuser` (full admin) and `view_only_admin`
> (read-only admin); custom role identifiers are also accepted. Access-policy `create`,
> `assign`, and `delete` are non-replayable single-attempt mutations.

### Troubleshooting `403` workspace permission errors

Run the bundled cross-plane diagnostic script first:

```bash
scripts/airs-workspace-diagnose.sh <workspace-name-slug-or-uuid> --output text
```

Or inspect manually:
1. Run `airs workspaces get <ref> --plane admin --output json` (check `status` and `scopeName`).
2. Run `airs scopes get <scopeName> --output json` and verify the workspace `slug`/`id` appears in `resources`.
3. If missing from `resources`, bind with `airs scopes bind <scopeName> --workspace <slug-or-id>`.
4. If already bound yet `--plane data` returns `403`, inspect assignments with `airs scopes access-policies list --scope <scopeName> --output json` and grant access with `airs scopes assign <scopeName> --principal <principal> --role <role>`.
