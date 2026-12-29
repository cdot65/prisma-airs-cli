---
title: Overview
sidebar_position: 1
---

# Prisma AIRS CLI

`airs` is a native command line for Palo Alto Networks Prisma AIRS and Strata Cloud Manager. It is a single
self-contained executable, written in Rust on the published
[`scm-sdk` 0.10.0](https://cdot65.github.io/scm-sdk-rs/) crate, and it replaces the TypeScript
Prisma AIRS CLI (7.x). From 8.0.0 it is published from this repository on every channel:
Homebrew, npm, crates.io and prebuilt release tarballs.

It starts in about 6 ms where the TypeScript CLI took 81 ms, spends 5.5x less time of its own
on a scan, and installs as one 31 MiB executable instead of 220 MiB of Node.js and npm
packages (see [Performance](./performance.md)).

It covers:

| Area | Commands |
|---|---|
| Tenants and diagnostics | [`airs tenant`](./commands/tenant.md), [`airs doctor`](./commands/doctor.md) |
| Runtime security | [`airs runtime`](./commands/runtime.md): workspace-scoped security profiles, custom topics, exception patterns, API keys and customer applications, plus prompt scans, bulk scans, dashboards, sessions, the environment report, and profile backup and restore |
| Data loss prevention | [`airs runtime dlp`](./commands/runtime-dlp.md): patterns, data profiles, dictionaries, filtering profiles, peripherals, OCR, endpoint policies, document types, EDM datasets, reports, incidents, backup and restore |
| AI Red Teaming | [`airs redteam`](./commands/redteam.md): workspace-scoped scans, targets, prompt sets, adapters, the network broker, reports, target backup and restore |
| AI Model Security | [`airs model-security`](./commands/model-security.md): security groups, rules, scans, models, labels, the PyPI index and `install` |
| AI Gateway | [`airs gateway`](./commands/gateway.md): telemetry, inventory, egress allowlists, integration/MCP tags, writes, inference (`chat`, `responses`, `embeddings`, `messages`, `count-tokens`, `decisions`) and the report |
| Workspaces and scopes | [`airs workspaces` and `airs scopes`](./commands/workspaces.md): Workspace Service (`/airs/workspace/v1`) lifecycle, 3-step IAM scope provisioning, IAM access policies (`scopes assign`, `scopes access-policies`), users, defaults and legacy Gateway plane fallback |
| IAM, Tenancy & Subscription | [`airs iam`, `airs tenancy`, and `airs subscription`](./commands/platform.md): SCM IAM (`service-accounts`, `users`, `roles`, `custom-roles`, `permissions`, `permission-sets`, `userinfo`, `scopes`, `access-policies`), Tenant Service Groups (`list`/`get`/`create`/`update`/`delete`/`ancestors`/`children`), and Subscription (`instances`, `licenses`) |
| Guided workflows | [`airs workflows`](./reference/commands/workflows.md): multi-step operational workflows including `workspace-bootstrap` (scope → workspace → bind → principal/service-account assignment), `strata-deploy` (dependency-ordered YAML/JSON Strata deploy, including Prisma Access shared infrastructure settings, Mobile Users locations and authentication settings, + `--commit` + `--wait`), and [`gateway-provider-onboard`](./commands/gateway.md#onboarding-a-provider-integration-and-model) (egress allowlist → AI Gateway integration → models → workspace binding → verify), each with `--dry-run` and structured resume receipts |
| AI Supply Chain | [`airs supplychain`](./commands/supplychain.md): skill scanning, security groups and overrides per workspace; scan telemetry, statistics, rules and the report |
| Strata Cloud Manager | [`airs strata`](./commands/strata.md): Setup (5), Operations (`commit`, `jobs`, `local-config`, live `device` queries), Objects (19), Security (12, incl. 4 ordered rulebases with `move`), Identity (6, 4-mode secrets), Incidents, Insights alerts, Deployment (7, dual-host SASE routing, shared infrastructure settings), Mobile Agent / GlobalProtect (13, incl. Mobile Users locations & enablement), Network (30, VPN/zones/QoS/NAT/interfaces/routing/BGP/OSPF), ZTNA Connector v2.0 (8 subclients / 61 ops, diagnostic downloads & token redaction), and ADEM Telemetry v2 (13 read-only endpoints) with full ad-hoc flags plus YAML/JSON `backup` & `load` |
| Prisma Access Browser | [`airs browser`](./commands/browser.md) (aliases `prisma-browser`, `seb`): Complete 126/126 `/seb-api/v1/*` parity — users, user groups (incl. preview `members`), devices, device groups, applications & plugins, application groups, application tags (preview), multipart binary assets (`background-image`, `browser-icon`, `company-logo`, `eula`, `pac-file`, `web-app-icon`), user requests, evidences (`recordings`, `screenshots`), cloud-storage & IdP integrations (with stdin/file secret hygiene), draft configuration (`pending-changes`, `publish`, `partial-publish`, `discard`, `export-terraform`), and `policy` across all 4 planes (`access-and-data`, `customization`, `security`, `sign-in`: `overview`, `positions`, `rules`, `sections`) |

## Want history, schedules and reports?

The optional [MCP server](./mcp-server/introduction.md) collects your scan activity on a schedule,
keeps it in an encrypted archive and answers questions about it from the CLI or an AI agent.

## Names

The command is `airs`. Three more names run the same program:

- `airs-cli`, the TypeScript CLI's command name, so scripts written for 7.x keep finding a
  command;
- `airs-cli-rs`, the name of the Rust CLI before 1.0;
- `scm`, the Strata Cloud Manager CLI alias. **It is deprecated, warns on stderr after 9.10.0, and will be removed in
  10.0.** The new [`scm`](https://github.com/cdot65/scm-cli-rs) is another program with other commands.

Help texts, hints and examples always say `airs`. See [Install](./getting-started/install.md)
for how each channel provides the names.

## Principles

- **Tenants are the only configuration.** Credentials and endpoints come from the selected
  tenant's file in the `airs` store, never from environment variables
  ([Configuration and tenants](./getting-started/configuration.md)).
- **stdout is data.** Status lines and errors go to stderr; `--quiet` hides the status
  lines ([Output, exit codes and the debug log](./getting-started/output-and-exit-codes.md)).
- **Fail closed.** A scan that fails, times out or returns an unknown verdict is never shown
  as allowed, and an incomplete listing is never reported as complete.
- **Secrets stay secret.** No output prints a credential, token, raw response body or URL
  query; writes that return a one-time credential put it only in a new private file.
- **Writes are sent once.** A write whose outcome is unknown is reported as unknown, never
  re-sent.

## Where to go next

1. [Install `airs`](./getting-started/install.md).
2. Coming from the TypeScript CLI? Read
   [Upgrading from the TypeScript CLI (7.x)](./getting-started/upgrading-from-typescript.md).
3. [Create or import a tenant](./getting-started/configuration.md), then run `airs doctor`.
4. Install the bundled coding-agent skill with `npx skills add cdot65/prisma-airs-cli` ([Agent skill](./getting-started/install.md#agent-skill)).
5. Look up any command in the [command reference](./reference/commands/index.md).
