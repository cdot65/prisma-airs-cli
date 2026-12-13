---
name: prisma-airs-cli
description: >
  Operate Palo Alto Networks Prisma AIRS with the native Rust `airs` CLI (also invoked as
  `airs-cli` or `airs-cli-rs`): manage tenants, preflight diagnostics, top-level workspaces
  and IAM scopes, runtime prompt scanning, security profiles, custom topics, Enterprise DLP,
  AI Gateway control plane and inference, AI Red Team, Model Security supply chain, AI Supply
  Chain telemetry, and optional runtime MCP sessions. Use when the user asks to run `airs`,
  scan prompts, manage AIRS tenants or workspaces/scopes, configure AI Gateway or Red Team,
  manage runtime profiles/topics/DLP, audit Model Security or supply chain artifacts, or
  diagnose Prisma AIRS CLI errors.
---

# Prisma AIRS CLI (`airs`)

`airs` is the native Rust CLI for Prisma AIRS (built on `scm-sdk`). Read only the domain
reference you need from the routing table below; run `airs <command> --help` when exact flags
or JSON schemas are needed.

## Quick start (always run preflight first)

```bash
airs --version
airs tenant list --output json
airs doctor --output json
```

Use `--tenant <name>` on one-off commands instead of mutating the globally selected tenant.

## Core operating rules

1. **Tenant TOML store only.** Configuration lives exclusively in `~/.config/airs-cli/`
   (`config.toml` and `tenants/<name>.toml`, movable via `AIRS_CLI_CONFIG_DIR` or
   `XDG_CONFIG_HOME`). Never export or rely on legacy `PANW_*` env vars — `airs` ignores them.
2. **Always pass `--output json` for parsing.** Valid values are `pretty`, `table`, `json`
   (there is no `yaml` or `csv` output flag). `stdout` carries data only; `stderr` carries
   status lines (silenced with `--quiet`) and errors.
3. **Respect the three credential planes:**
   - **Management OAuth (`mgmt*`)**: workspaces, scopes, runtime profiles/topics/assets/DLP,
     Gateway control plane & telemetry, Red Team, Model Security, Supply Chain.
   - **Runtime scan (`airsApiKey`/`airsApiToken` or `--scanner <name>`)**: `runtime scan`,
     `bulk-scan`, `resume-poll`.
   - **Gateway inference key**: `gateway inference` (no SCM OAuth required).
4. **Confirm destructive mutations.** Commands like `delete`, `archive`, `abort`, `cleanup`,
   and `restore` prompt unless `--force` is passed. Always confirm with the user before using
   `--force`, and back up first (`runtime profiles backup`, `runtime dlp backup`,
   `redteam targets backup`) when changing policy.
5. **Fail closed and protect secrets.** Never inspect raw tenant TOML files for secrets —
   use `airs tenant read` (redacted). Never treat unknown, failed, or timed-out scan results
   as `allow`. Use `--debug` to write redacted JSONL API traces for troubleshooting.
6. **Exit codes:** `0` success, `1` operational/API error, `2` usage/validation error
   (checked before reading the tenant), `130`/`143` interrupted.

## Global flags (accepted on every subcommand)

| Flag | Purpose |
|------|---------|
| `--output <pretty\|table\|json>` | Output format (`json` for automation; rejected by HTML-only `supplychain report`) |
| `--quiet` | Suppress status/progress lines on stderr |
| `--debug` | Write redacted API request/response diagnostics to a private JSONL file |
| `--tenant <name>` | Target a registered tenant for one invocation without switching |

## Domain references

Load only the reference matching the task:

| Domain | Commands covered | Reference |
|--------|------------------|-----------|
| Tenants, Diagnostics, Workspaces & Scopes | `tenant`, `tenant scanners`, `doctor`, `workspaces`, `scopes` | [tenants-and-workspaces.md](references/tenants-and-workspaces.md) |
| Runtime Security, DLP & Optional MCP | `runtime scan\|bulk-scan\|resume-poll`, `profiles`, `topics`, `api-keys`, `customer-apps`, `scan-logs`, `dashboard`, `sessions`, `report`, `runtime dlp` (14 families), `mcp` | [runtime-and-dlp.md](references/runtime-and-dlp.md) |
| AI Gateway | `gateway configs\|guardrails\|providers`, `admin-guardrails`, `integrations`, `mcp`, `egress-allowlist`, `api-keys`, `deployments`, `organisations`, `plugins`, `telemetry`, `audit-logs`, `report`, `inference` | [gateway.md](references/gateway.md) |
| Red Team, Model Security & Supply Chain | `redteam` (`--workspace`, scans, targets, adapters, prompt sets), `model-security` (groups, rules, scans, supply chain `scsg`/`artifact-scans`/`artifacts`/`artifact-overrides`), `supplychain` | [redteam-and-modelsec.md](references/redteam-and-modelsec.md) |
