---
name: prisma-airs-cli
description: >
  Operate Palo Alto Networks Strata Cloud Manager, Prisma Access (SASE), Prisma Access Browser, and
  Prisma AIRS with the native Rust `airs` CLI (also `airs-cli`, `airs-cli-rs`) and bundled
  preflight, scan-gate and diagnostic scripts: configure NGFW and
  SASE security policy rulebases, NAT, PBF, zones, interfaces (Ethernet, VLAN, loopback, tunnel,
  aggregate, DHCP, subinterfaces), logical routers, BGP/OSPF routing, IKE/IPsec VPN, QoS, objects,
  identity profiles, GlobalProtect Mobile Agent, Remote Networks, Service Connections, ZTNA
  Connectors, ADEM telemetry, commits/jobs, Prisma Access Browser (`browser`), tenants,
  TSGs, subscriptions, workspaces, multi-step `workflows`, runtime prompt scanning, Enterprise DLP,
  AI Gateway, AI Red Team, Model Security, and Supply Chain. Use when the user asks to run `airs`,
  configure Strata Cloud Manager / Prisma Access / SASE / firewall policy or interfaces,
  gate prompts fail-closed, manage AIRS or Prisma Access Browser resources, or diagnose CLI errors.
metadata:
  min-cli-version: "9.11.0"
---

# Prisma AIRS & Strata Cloud Manager CLI (`airs`)

`airs` (also `airs-cli`, `airs-cli-rs`, and the deprecated alias `scm`, which another program has too: always call `airs`) is the native Rust CLI for Palo Alto
Networks Strata Cloud Manager, Prisma Access (SASE), Prisma Access Browser, and Prisma AIRS (built
on `scm-sdk`). Load only the domain reference you need below, prefer the bundled helper scripts for
repeatable tasks, and run `airs <command> --help` (especially `airs workflows --help`) to inspect
exact subcommands, flags, and schemas.

## Quick start (always preflight first)

Requires `airs >= 9.11.0` (verified automatically by `scripts/airs-preflight.sh`).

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
   - **Management OAuth (`mgmt*`, or `strataBearerToken` for Strata/Browser)**: Strata Cloud
     Manager, Prisma Access (SASE), Prisma Access Browser, Tenancy, Subscriptions, workspaces,
     profiles, topics, exception patterns, DLP, Gateway control plane/telemetry, Red Team, Model
     Security, Supply Chain.
   - **Runtime scan (`airsApiKey`/`airsApiToken` or `--scanner <name>`)**: `runtime scan`,
     `bulk-scan`, `resume-poll`, `topics eval`, `scan-logs results|reports`.
   - **Gateway inference (`gatewayInferenceApiKey`)**: `gateway inference` (no SCM OAuth).
4. **Fail closed on scans.** `airs runtime scan` exits `0` for **both** `allow` and `block`.
   Always inspect the JSON `action` field — or call `scripts/airs-scan-gate.sh` (exits `0`
   only on `allow`, `3` on `block`, `1` on failed/timeout/unknown). Always scan by **profile
   name**, never by UUID.
5. **Confirm control-plane mutations & pass secrets safely.** Prefer read-only inspection or
   `--dry-run` first, and confirm with the user before any state-mutating write (`create`,
   `update`, `patch`, `move`, `load`, `commit`, `apply`, `workflows`) or passing `--force`
   (`delete`, `archive`, `abort`, `cleanup`, `restore`, `rotate`, `replace`, `publish`, `discard`).
   Never read raw tenant TOML files (`airs tenant read` redacts secrets), never print
   secret-bearing `--include-content` output into agent context, and never pass secrets in argv —
   use `*-stdin`, `*-file`, `--key-file`, `--secret-output`, `--url-file`, or `--variables-file`.
6. **Exit codes & non-retried writes:** `0` success (including scan `block`), `1` operational/API
   failure (or `Outcome unknown` on a non-retried write), `2` usage/validation error (checked
   before touching the tenant), `130`/`143` interrupted.

## Bundled helper scripts (`scripts/`)

Portable stdlib-only scripts (Linux & macOS; support `--tenant`, `--output json|text`, `--airs-bin`):

| Script | Purpose |
|--------|---------|
| [airs-preflight.sh](scripts/airs-preflight.sh) | Checks binary/minimum version (`>= 9.11.0`)/PATH shadowing, `tenant list`, `doctor`, and 3-plane readiness (including `gatewayInferenceApiKey`). |
| [airs-scan-gate.sh](scripts/airs-scan-gate.sh) | Fail-closed scan gate (`0`=allow, `3`=block, `1`=fail-closed, `2`=usage/UUID guard; optional `--fail-on-triggered`). |
| [airs-debug-summary.py](scripts/airs-debug-summary.py) | Parses latest `$XDG_STATE_HOME/airs-cli/debug/debug-api-*.jsonl` (HTTP attempts, `x-request-id`, `validation_failure`/`validation_diagnostic`). |
| [airs-workspace-diagnose.sh](scripts/airs-workspace-diagnose.sh) | Cross-checks workspace status across Workspace Service and Gateway planes to pinpoint `403` mismatches. |

## Domain references

Load only the reference matching the task:

| Domain | Commands & topics covered | Reference |
|--------|---------------------------|-----------|
| Strata Cloud Manager — Core, Policy, Objects & Identity | `strata` (`setup` 5, `operations`/`commit`/`jobs`, `objects` 19, `security` 12 incl. ordered rulebases & `move`, `identity` 6, `incidents`, `insights alerts`, YAML/JSON `backup`/`load`) & `workflows` | [strata.md](references/strata.md) |
| Strata Network, Interfaces & Prisma Access SASE | `strata network` (30: 9 interface types, zones, VPN/IKE/IPsec, NAT, PBF, QoS, logical routers, BGP/OSPF), `deployment` (7: Remote Networks, Service Connections, bandwidth, BGP, shared infra), `mobile-agent` (13: incl. Mobile Users locations & enablement), `ztna` (61 ops), `adem` (13) | [strata-network-and-sase.md](references/strata-network-and-sase.md) |
| New Prisma Access tenant, step by step | Shared infrastructure, service connections, remote networks and Mobile Users from an empty tenant: order, checks, and where to stop and ask | [new-prisma-access-tenant.md](references/new-prisma-access-tenant.md) |
| Prisma Access Browser | `browser` (`prisma-browser`, `seb`): `users`, `user-groups`, `devices`, `device-groups`, `applications` & `plugins`, `application-groups`, `application-tags`, `assets`, `user-requests`, `evidences`, `integrations`, `config`, `policy` (4 planes) | [browser.md](references/browser.md) |
| Tenants, Diagnostics, Workspaces & Platform | `tenant`, `doctor`, `workspaces`, `tenancy` (`tsgs`), `subscription` (`instances`, `licenses`), `workflows` (run `airs workflows --help`) | [tenants-and-workspaces.md](references/tenants-and-workspaces.md) |
| Runtime Security, DLP & Optional MCP | `runtime scan\|bulk-scan\|resume-poll`, workspace-scoped `profiles`, `topics`, `exception-patterns`, `api-keys`, `customer-apps`, `report`, plus `scan-logs`, `dashboard`, `sessions`, `runtime dlp` (14 families), `mcp` | [runtime-and-dlp.md](references/runtime-and-dlp.md) |
| AI Gateway | `gateway configs\|guardrails\|providers`, `admin-guardrails`, `integrations`, `mcp`, `egress-allowlist`, `api-keys service\|user`, `deployments`, `organisations`, `plugins`, `telemetry`, `audit-logs`, `report`, `inference`, guided `workflows gateway-provider-onboard` | [gateway.md](references/gateway.md) |
| Red Team, Model Security & Supply Chain | `redteam` (`--workspace`, scans, targets, adapters, prompt sets), `model-security` (groups, rules, scans, `pypi-auth`, `install`), `supplychain` (`--workspace`, `skills scan`, `skills inventory`, `groups`, `overrides`, telemetry) | [redteam-and-modelsec.md](references/redteam-and-modelsec.md) |
| Playbooks & Triage Workflows | Signal Brief coding-agent review loop, directional profiles, dry-run/cross-tenant backup & restore, Gateway `--dry-run`, error triage & secret hygiene | [workflows.md](references/workflows.md) |
