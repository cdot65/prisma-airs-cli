---
name: prisma-airs-cli
description: >
  Operate Palo Alto Networks Prisma AIRS with the native Rust `airs` CLI (also `airs-cli`,
  `airs-cli-rs`, or `scm`) and bundled preflight, fail-closed scan gate, debug log, and workspace
  diagnostic scripts: manage tenants, workspaces and IAM scopes, runtime prompt scanning,
  workspace-scoped runtime profiles, custom topics, exception patterns, Signal Brief agent
  reviews, Enterprise DLP, AI Gateway control plane/inference, AI Red Team, Model Security
  supply chain, and AI Supply Chain telemetry. Use when the user asks to run `airs`, gate
  prompts fail-closed, review a Signal Brief bundle, manage AIRS tenants/workspaces/scopes,
  create exception patterns, edit directional profiles or DLP/Gateway/Red Team/Model Security
  resources, or diagnose Prisma AIRS CLI errors or 403s.
metadata:
  min-cli-version: "9.6.0"
---

# Prisma AIRS CLI (`airs`)

`airs` is the native Rust CLI for Prisma AIRS (built on `scm-sdk`). Load only the domain
reference you need from the table below, prefer the bundled helper scripts for repeatable
preflight/gating/triage tasks, and run `airs <command> --help` for exact JSON schemas.

## Quick start (always preflight first)

Requires `airs >= 9.6.0` (verified automatically by `scripts/airs-preflight.sh`).

```bash
# Recommended: one-shot binary, tenant, doctor, and 3-credential-plane readiness check
scripts/airs-preflight.sh --output json

# Or run the underlying CLI checks directly
airs --version
airs tenant list --output json
airs doctor --output json
```

Pass `--tenant <name>` for one-off invocations instead of mutating the selected tenant.

## Core operating rules

1. **Tenant TOML store only.** Config lives exclusively in `~/.config/airs-cli/`
   (`AIRS_CLI_CONFIG_DIR` or `XDG_CONFIG_HOME`). `PANW_*` env vars are ignored.
2. **Use `--output json` for parsing — except HTML-only reports.** Valid formats are `pretty`,
   `table`, `json` (no `yaml`/`csv`/`markdown`). `stdout` carries data; `stderr` carries
   status lines (silenced by `--quiet`) and errors. **HTML-only reports** (`runtime report`,
   `gateway report`, `redteam report` without `<jobId>`, `supplychain report`) **refuse both
   `--output` and `--debug`**.
3. **Respect the three credential planes:**
   - **Management OAuth (`mgmt*`)**: workspaces, scopes, profiles, topics, exception patterns,
     assets, DLP, Gateway control plane/telemetry, Red Team, Model Security, Supply Chain.
   - **Runtime scan (`airsApiKey`/`airsApiToken` or `--scanner <name>`)**: `runtime scan`,
     `bulk-scan`, `resume-poll`, `topics eval`, `scan-logs results|reports`.
   - **Gateway inference (`gatewayInferenceApiKey`)**: `gateway inference` (no SCM OAuth).
4. **Fail closed on scans.** `airs runtime scan` exits `0` for **both** `allow` and `block`.
   Always inspect the JSON `action` field — or call `scripts/airs-scan-gate.sh` (exits `0`
   only on `allow`, `3` on `block`, `1` on failed/timeout/unknown). Always scan by **profile
   name**, never by UUID.
5. **Confirm control-plane mutations & pass secrets safely.** Prefer read-only inspection or
   `--dry-run` first, and confirm with the user before any state-mutating write (`create`,
   `update`, `bind`, `assign`, `apply`, `workflows`) or passing `--force` (`delete`, `archive`,
   `abort`, `cleanup`, `restore`, `rotate`, `replace`). Never read raw tenant TOML files
   (`airs tenant read` redacts secrets), never print secret-bearing `--include-content` output
   into agent context, and never pass secrets in argv — use `--stdin`, `--client-secret-stdin`,
   `--key-stdin`, `--key-file`, `--secret-output`, `--url-file`, or `--variables-file`.
6. **Exit codes & non-retried writes:** `0` success (including scan `block`), `1` operational/API
   failure (or `Outcome unknown` on a non-retried write), `2` usage/validation error (checked
   before touching the tenant), `130`/`143` interrupted.

## Bundled helper scripts (`scripts/`)

Portable stdlib-only scripts (Linux & macOS; support `--tenant`, `--output json|text`, `--airs-bin`):

| Script | Purpose |
|--------|---------|
| [airs-preflight.sh](scripts/airs-preflight.sh) | Checks binary/minimum version (`>= 9.6.0`)/PATH shadowing, `tenant list`, `doctor`, and 3-plane readiness (including `gatewayInferenceApiKey`). |
| [airs-scan-gate.sh](scripts/airs-scan-gate.sh) | Fail-closed scan gate (`0`=allow, `3`=block, `1`=fail-closed, `2`=usage/UUID guard; optional `--fail-on-triggered`). |
| [airs-debug-summary.py](scripts/airs-debug-summary.py) | Parses latest `$XDG_STATE_HOME/airs-cli/debug/debug-api-*.jsonl` (HTTP attempts, `x-request-id`, `validation_failure`/`validation_diagnostic`). |
| [airs-workspace-diagnose.sh](scripts/airs-workspace-diagnose.sh) | Cross-checks a workspace across Workspace Service, Gateway data/admin planes, and IAM scopes to pinpoint `403` mismatches. |

## Domain references

Load only the reference matching the task:

| Domain | Commands & topics covered | Reference |
|--------|---------------------------|-----------|
| Tenants, Diagnostics, Workspaces & Scopes | `tenant`, `tenant scanners`, `doctor`, `workspaces` (3-step create & planes), `scopes` (`bind`, `unbind`, `assign`, `access-policies`), `workflows` (`workspace-bootstrap`, `strata-deploy`) | [tenants-and-workspaces.md](references/tenants-and-workspaces.md) |
| Runtime Security, DLP & Optional MCP | `runtime scan\|bulk-scan\|resume-poll`, workspace-scoped `profiles`, `topics`, `exception-patterns`, `api-keys`, `customer-apps`, `report`, plus `scan-logs`, `dashboard`, `sessions`, `runtime dlp` (14 families), `mcp` | [runtime-and-dlp.md](references/runtime-and-dlp.md) |
| AI Gateway | `gateway configs\|guardrails\|providers`, `admin-guardrails`, `integrations`, `mcp`, `egress-allowlist`, `api-keys service\|user`, `deployments`, `organisations`, `plugins`, `telemetry`, `audit-logs`, `report`, `inference` | [gateway.md](references/gateway.md) |
| Red Team, Model Security & Supply Chain | `redteam` (`--workspace`, scans, targets, adapters, prompt sets), `model-security` (groups, rules, scans, `scsg`, `artifact-scans`, `artifacts`, `artifact-overrides`, `pypi-auth`, `install`), `supplychain` | [redteam-and-modelsec.md](references/redteam-and-modelsec.md) |
| Strata Cloud Manager | `strata` (`setup`, `operations`, `commit`, `jobs`, `objects` 19, `security` 12 + rulebase `move`, `identity` 6, `incidents`, `insights alerts`, `deployment` 6, `mobile-agent` 11, `network` 30) & `workflows strata-deploy` | [strata.md](references/strata.md) |
| Playbooks & Triage Workflows | Signal Brief coding-agent review loop, directional profiles, dry-run/cross-tenant backup & restore, Gateway `--dry-run`, error triage & secret hygiene | [workflows.md](references/workflows.md) |
