# AI Gateway (`airs gateway`)

`airs gateway` covers the AI Gateway control plane (management OAuth), telemetry/audit logs,
environment reports, and runtime inference (separate inference API key — no SCM OAuth).

> For workspaces and IAM scopes, use top-level `airs workspaces` and `airs scopes`
> (see [tenants-and-workspaces.md](tenants-and-workspaces.md)); `gateway workspaces` and
> `gateway scopes` are deprecated aliases.

## 1. Workspace-scoped data-plane resources

`configs`, `guardrails`, and `providers` require `--workspace <uuid>`:

```bash
# Routing configs
airs gateway configs list --workspace <uuid> --output json
airs gateway configs get <id> --workspace <uuid> --output json
airs gateway configs create --workspace <uuid> --file config.json --output json
airs gateway configs update <id> --workspace <uuid> --file config.json --output json
airs gateway configs delete <id> --workspace <uuid> --force

# Workspace guardrails
airs gateway guardrails list --workspace <uuid> --output json
airs gateway guardrails get <id> --workspace <uuid> --output json
airs gateway guardrails create --workspace <uuid> --file guardrail.json --output json
airs gateway guardrails delete <id> --workspace <uuid> --force

# Workspace provider bindings
airs gateway providers list --workspace <uuid> --output json
airs gateway providers get <id> --workspace <uuid> --output json
```

If any of these return `403`, inspect workspace scope bindings with
`airs workspaces list --output json` and `airs scopes list --output json`.

## 2. Organisation & admin-plane control plane

```bash
# Organisation guardrails (admin plane)
airs gateway admin-guardrails list --output json
airs gateway admin-guardrails get <uuid> --output json
airs gateway admin-guardrails create --name "Org Guard" --target llm --file body.json --output json
airs gateway admin-guardrails delete <uuid> --force

# Provider integrations (supports repeatable --tag, --clear-tags, and tag-filtered list)
airs gateway integrations list --output json
airs gateway integrations list --tag prod --output json
airs gateway integrations get <id> --output json
airs gateway integrations update <id> --tag prod --tag eu --output json
airs gateway integrations update <id> --clear-tags --output json
airs gateway integrations models <id> --output json
airs gateway integrations workspaces <id> --output json

# MCP integrations & servers (supports --tag / --clear-tags)
airs gateway mcp integrations list --output json
airs gateway mcp integrations list --tag internal --output json

# Organisation egress allowlist domains (admin plane)
airs gateway egress-allowlist list --output json
airs gateway egress-allowlist get <id> --output json
airs gateway egress-allowlist create --domain api.example.com --description "Partner API" --output json
airs gateway egress-allowlist update <id> --description "Updated" --output json
airs gateway egress-allowlist delete <id> --force

# Gateway API keys, deployments, organisations, plugins
airs gateway api-keys list --output json
airs gateway deployments list --output json
airs gateway organisations info --output json
airs gateway plugins list --output json
```

Many gateway create/update commands accept `--file <path>` as a JSON request base plus
repeatable `--set <path=value>` (typed JSON) and `--set-string <path=value>` (literal string)
overrides. Run `airs gateway <group> <op> --help` to confirm supported flags.

## 3. Telemetry, audit logs & environment report

```bash
# Audit logs & read-only environment report (alias: dashboard)
airs gateway audit-logs list --output json
airs gateway report --output json

# Data-plane runtime telemetry
airs gateway telemetry requests --output json
airs gateway telemetry tokens --output json
airs gateway telemetry cost --output json
airs gateway telemetry latency --output json
airs gateway telemetry errors --output json
airs gateway telemetry logs --output json
airs gateway telemetry cache --output json
airs gateway telemetry users --output json
airs gateway telemetry feedback --output json
```

## 4. Runtime inference (`airs gateway inference`)

Uses the separate Gateway inference API key (no SCM OAuth required). Supports OpenAI-compatible,
Anthropic-compatible, and typed decision calls:

```bash
# OpenAI-compatible endpoints
airs gateway inference chat --model <provider/model> --output json -- "Summarize this"
airs gateway inference responses --model <provider/model> --output json -- "Summarize this"
airs gateway inference embeddings --model <provider/embed-model> --output json -- "text to embed"

# Anthropic-compatible endpoints
airs gateway inference messages --model <provider/claude-model> --max-tokens 1024 --output json -- "Hello"
airs gateway inference count-tokens --model <provider/claude-model> --output json -- "Count these tokens"

# Typed decision questions
airs gateway inference decisions --model <provider/model> \
  --state "User requested refund for order 42" \
  --questions '{"approve":{"type":"boolean","description":"Should refund be approved?"}}' \
  --output json
```

Pass `--endpoint <url>` to override the configured runtime base URL (including `/v1`), or
`--file <path>` for a full JSON request payload (mutually exclusive with positional prompt /
`--state`).
