# AI Gateway (`airs gateway`)

`airs gateway` covers the AI Gateway control plane (management OAuth), runtime telemetry,
audit logs, environment reports, and runtime inference (separate `gatewayInferenceApiKey` —
no SCM OAuth required).

> For workspaces, use top-level `airs workspaces`
> (see [tenants-and-workspaces.md](tenants-and-workspaces.md)); `gateway workspaces` is a
> deprecated alias.

## 1. Workspace-scoped data-plane resources

`configs`, `guardrails`, `providers`, and `api-keys service` require `--workspace <uuid>`:

```bash
# Routing configs
airs gateway configs list --workspace <uuid> --output json
airs gateway configs get <id> --workspace <uuid> --output json
airs gateway configs create --name routing --workspace <uuid> --file config.json --set config.retry.attempts=3 --output json
airs gateway configs update <id> --workspace <uuid> --file config.json --output json
airs gateway configs delete <id> --workspace <uuid> --force

# Workspace guardrails
airs gateway guardrails list --workspace <uuid> --output json
airs gateway guardrails get <id> --workspace <uuid> --output json
airs gateway guardrails create --name "WS Guard" --workspace <uuid> --file guardrail.json --output json
airs gateway guardrails delete <id> --workspace <uuid> --force

# Workspace provider bindings
airs gateway providers list --workspace <uuid> --output json
airs gateway providers get <id> --workspace <uuid> --output json

# Service & user API keys (new/rotated secrets write ONLY to a new 0600 --secret-output file)
airs gateway api-keys service list --workspace <uuid> --output json
airs gateway api-keys service create --name ci --workspace <uuid> --scopes completions.write --type service --dry-run --output json
airs gateway api-keys service create --name ci --workspace <uuid> --scopes completions.write --type service --secret-output ./ci-key.json --output json
airs gateway api-keys service rotate <id> --secret-output ./rotated-key.json --force --output json
airs gateway api-keys user list --workspace <uuid> --output json
```

If any data-plane call returns `403`, run `scripts/airs-workspace-diagnose.sh <workspace>`.

## 2. Organisation & admin-plane control plane

```bash
# Organisation guardrails & MCP mappings (admin plane)
airs gateway admin-guardrails list --output json
airs gateway admin-guardrails get <uuid> --output json
airs gateway admin-guardrails create --name "Org Guard" --target llm --file body.json --output json
airs gateway admin-guardrails mcp-servers list <guardrailId> --output json
airs gateway admin-guardrails mcp-servers sync <guardrailId> --file mappings.json --force --output json
airs gateway admin-guardrails delete <uuid> --force

# Provider integrations (repeatable --tag, --clear-tags, tag-filtered list; key via --key-stdin/--key-file)
airs gateway integrations list --output json
airs gateway integrations list --tag env=prod --output json
airs gateway integrations providers --output json
airs gateway integrations get <id> --output json
airs gateway integrations create --ai-provider openai --name openai-prod --slug openai-prod --tag env=prod --key-stdin < provider.key
airs gateway integrations update <id> --tag env=prod --tag region=eu --output json
airs gateway integrations update <id> --clear-tags --output json
airs gateway integrations models list <id> --output json
airs gateway integrations workspaces list <id> --output json
airs gateway integrations workspaces set <id> --workspace-binding <slug>=true --preserve-existing --output json

# MCP integrations & servers (supports --tag / --clear-tags)
airs gateway mcp integrations list --output json
airs gateway mcp integrations list --tag team=secops --output json

# Organisation egress allowlist domains (admin plane; flag is --domain)
airs gateway egress-allowlist list --output json
airs gateway egress-allowlist get <id> --output json
airs gateway egress-allowlist create --domain api.openai.com --description "OpenAI API" --output json
airs gateway egress-allowlist update <id> --description "Updated" --output json
airs gateway egress-allowlist update <id> --clear-description --output json
airs gateway egress-allowlist delete <id> --force

# Deployments (supports --dry-run preview), organisations & plugins
airs gateway deployments list --output json
airs gateway deployments update <id> --set auth_settings.allow_all_workspaces=true --dry-run --output json
airs gateway deployments update <id> --rotate-auth true --secret-output ./edge-creds.json --force --output json
airs gateway organisations info --output json
airs gateway organisations auth-settings get --output json
airs gateway plugins list --output json
```

Request bodies merge in precedence order: `--file <json>` < named flags < `--set <path=value>`
(typed JSON) / `--set-string <path=value>` (literal string). YAML files are refused.

### Onboarding a provider integration & model into a workspace

Prefer the guided workflow: it runs the whole sequence below, asks one confirmation (needs
`--force` without a terminal), and prints a receipt with `testCommands` and, after a partial
failure, `resumeCommands` (exit 1):

```bash
# Plan first: reads only, nothing changed
airs workflows gateway-provider-onboard --workspace <ws-uuid|slug|name> \
  --ai-provider openai --name "<Display Name>" --slug <provider-slug> \
  --base-url "https://<host>/v1" --key-file /path/to/api-key \
  --model <raw-model-id> --dry-run --output json
# Apply (repeat --workspace / --model as needed)
airs workflows gateway-provider-onboard --workspace <ws> --ai-provider openai \
  --name "<Display Name>" --slug <provider-slug> --base-url "https://<host>/v1" \
  --key-stdin --model <raw-model-id> --force --output json < /path/to/api-key
# Reuse an existing integration (resume, or add models/workspaces)
airs workflows gateway-provider-onboard --existing-integration <id-or-slug> \
  --skip-egress-allowlist --workspace <ws> --model <raw-model-id> --force --output json
```

- `--ai-provider` matches the catalog slug or name case-insensitively (`openai` finds `open-ai`); `--ai-provider-id <uuid>` skips the lookup.
- `--model` takes raw upstream ids only; `@<slug>/<model>` is refused (exit 2). Every other enabled model is disabled and `allow_all_models` set false unless `--keep-catalog-models`.
- Global access enables the integration for every workspace created in the future. It is off for a new integration unless `--global-access true`; `--existing-integration` keeps the current setting and its limits unless `--global-access` changes it (named in the plan and receipt), and stops before any write if it cannot be read or sent back (the message names the manual commands). Other workspace bindings are preserved.
- An existing `--slug` stops before any write: rerun with `--existing-integration <slug>`.
- `--dry-run` reads no credential, so it needs no `--key-file`/`--key-stdin`; the live run does (or a terminal prompt).
- Verification accepts only a provider row whose `integration_id` is this integration and that is not archived (a row without one is `unknown`). A step `unknown` with "could not be confirmed … returned N of M providers" means the list was truncated, not that the provider is missing: check with `airs gateway providers list --workspace <id>`.
- It warns when `gatewayInferenceEndpoint` lacks `/v1` and makes no inference call; run the printed `testCommands` yourself.

Manual sequence (what the workflow runs; use it for a single step):

1. **Discover IDs & allowlist first:**
   - `airs workspaces list --output json` (get target `<workspace-uuid>`)
   - `airs gateway integrations providers --output json` (get exact catalog UUID for `--ai-provider-id`; note some tenants use slug `open-ai` rather than `openai`)
   - `airs gateway egress-allowlist list --output json` — for custom `--base-url` hosts, ensure the **bare hostname** (no scheme/port) is allowlisted via `airs gateway egress-allowlist create --domain <host> --output json` **before** creating the integration, or creation fails with `AB01`.
2. **Create (or reuse) the org integration** using `--key-file` / `--key-stdin` (include `/v1` in `--base-url` for OpenAI-compatible hosts):
   ```bash
   airs gateway integrations create \
     --ai-provider-id <catalog-uuid> \
     --name "<Display Name>" \
     --slug <provider-slug> \
     --base-url "https://<host>/v1" \
     --key-file /path/to/api-key \
     --output json
   ```
3. **Enable model(s) & disable default catalog models** — OpenAI-catalog integrations default to `allow_all_models: true` with all built-in OpenAI models enabled, and `integrations models set` only updates slugs explicitly listed. Always use raw model IDs (from upstream `/v1/models`, **never** `@<provider-slug>/<model-id>`), set `--allow-all-models false`, and disable unwanted default catalog entries:
   ```bash
   airs gateway integrations models list <integration-id> --output json \
     | jq '{allow_all_models: false, models: ([.[] | {slug, enabled: (.slug == "<raw-model-id>")}] + [{slug: "<raw-model-id>", enabled: true}] | unique_by(.slug))}' \
     > /tmp/integration-models.json
   airs gateway integrations models set <integration-id> --file /tmp/integration-models.json --output json
   ```
4. **Bind the integration to the workspace** — for a new integration pass `--global-access false` (keeps `global_workspace_access` explicit so `workspaces list` validates cleanly); for an existing one leave the flag out unless you mean to change whether workspaces created in the future get the integration (it sends no stored limits). Pass `--preserve-existing`, and `--create-default-provider true --default-provider-slug <provider-slug>`:
   ```bash
   airs gateway integrations workspaces set <integration-id> \
     --global-access false \
     --workspace-binding <workspace-uuid>=true \
     --preserve-existing \
     --create-default-provider true \
     --default-provider-slug <provider-slug> \
     --output json
   ```
5. **Verify & test inference** — ensure `gatewayInferenceEndpoint` includes `/v1` (missing `/v1` causes HTTP `404` on `/chat/completions`), and pass `@<provider-slug>/<raw-model-id>`:
   ```bash
   airs gateway providers list --workspace <workspace-uuid> --output json
   airs tenant set <tenant-name> gatewayInferenceEndpoint https://<gateway-host>/v1
   airs gateway inference chat --model @<provider-slug>/<raw-model-id> --output json -- "Say hello"
   ```

## 3. Telemetry, audit logs & environment report

Every `gateway telemetry` subcommand requires `--workspace <ref>` (slug, UUID, or unique display
name; display names require the admin-plane grant too — prefer slug/UUID if you only hold a
data-plane grant). `--days` cannot be combined with `--start`/`--end` (zoned ISO-8601).

```bash
# Data-plane runtime telemetry
airs gateway telemetry requests --workspace <ref> --days 7 --output json
airs gateway telemetry tokens --workspace <ref> --days 7 --output json
airs gateway telemetry cost --workspace <ref> --days 30 --output json
airs gateway telemetry latency --workspace <ref> --days 7 --output json
airs gateway telemetry errors --workspace <ref> --days 7 --output json
airs gateway telemetry cache summary --workspace <ref> --days 7 --output json
airs gateway telemetry users --workspace <ref> --days 7 --output json
airs gateway telemetry feedback distribution --workspace <ref> --days 7 --output json
airs gateway telemetry group-by model --workspace <ref> --columns cost,total_tokens --output json
airs gateway telemetry logs list --workspace <ref> --page-size 20 --current-page 0 --output json

# Organisation audit logs (`--reveal-sensitive` shows bodies/headers with credentials still withheld)
airs gateway audit-logs list --days 1 --output json
airs gateway audit-logs list --days 1 --reveal-sensitive --output json

# Environment report (alias: dashboard; HTML-only: REFUSES --output and --debug!)
airs gateway report --workspace <ref> --days 7 --output-file ./gateway-weekly.html
```

## 4. Runtime inference (`airs gateway inference`)

Uses `gatewayInferenceApiKey` (`x-portkey-api-key`, no SCM OAuth). Each call is sent once
(model calls are billed; never auto-retried). Pass `--endpoint <url>` to override the base URL
(including `/v1`), or `--file <path>` for a full JSON payload (mutually exclusive with prompt /
`--state`).

```bash
# OpenAI-compatible endpoints (flags before `--`)
airs gateway inference chat --model <provider/model> --output json -- "Summarize this"
airs gateway inference responses --model <provider/model> --stream --output json -- "Summarize this"
airs gateway inference embeddings --model <provider/embed-model> --dimensions 256 --output json -- "text to embed"

# Anthropic-compatible endpoints
airs gateway inference messages --model <provider/claude-model> --max-tokens 1024 --output json -- "Hello"
airs gateway inference count-tokens --model <provider/claude-model> --output json -- "Count these tokens"

# Typed decision questions
airs gateway inference decisions --model <provider/model> \
  --state "User requested refund for order 42" \
  --questions '{"approve":{"type":"boolean","description":"Should refund be approved?"}}' \
  --output json
```
