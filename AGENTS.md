# airs-cli-rs contributor contract

`airs-cli-rs` is the Rust CLI (crate `airs-cli`, command `airs`) in the canonical
`cdot.io/prisma-airs-cli` repository. It replaced the
TypeScript `airs-cli`, which `prisma-airs-cli` held until 7.x; from 8.0 the repository holds
only the Rust CLI, and nothing is compared against the TypeScript CLI any more (the
TypeScript parity tests and reference build were removed on 2026-11-08). It is built on
the `scm-sdk` crate, imported as `scm`, at the exact pin `=0.9.1` from crates.io
(DESIGN §15.25). The scope and the milestone order are recorded in
[docs/MILESTONES.md](docs/MILESTONES.md).

Read [docs/DESIGN.md](docs/DESIGN.md) before changing behaviour. It is the binding
contract: exact strings, exit codes and request shapes; §12 is the historical record of
where the Rust CLI deliberately differs from the TypeScript CLI it replaced. If a change
alters observable behaviour, update DESIGN.md in the same change and pin the behaviour
with an executable test. Then update [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md), the
checklist that maps each behaviour to the tests that pin it; `tests/docs_consistency.rs`
fails when a cited test is missing.

## Invariants

- **Tenants live in the TOML store (M4t, DESIGN §3).** Commands read only
  `D/config.toml` and `D/tenants/<name>.toml` (`AIRS_CLI_CONFIG_DIR`, else
  `$XDG_CONFIG_HOME/airs-cli`, else `~/.config/airs-cli`) with the §3.8 safety checks.
  Readers never write, create, lock, rename or chmod anything. Writes go only through
  `store::atomic::Transaction` (the `flock` on `D/config.lock`, temp + fsync + rename +
  directory fsync, 0600/0700). Hints that ask users to change tenants name `airs` (`store::PROGRAM`,
  D73).
- **Tenant files are the only configuration source.** Never read credentials or
  endpoints from the environment. Never call `EnvironmentSnapshot::capture`,
  `init_from_environment`, or `resolve_oauth_config` with a captured snapshot.
- **Two credential planes.** Management commands use the shared `mgmt*` OAuth client
  credentials; scanning uses `airsApiKey`/`airsApiToken`. Neither plane may send the
  other's credentials.
- **Streams.** stdout carries data only. stderr carries status lines (suppressed by
  `--quiet`) and errors.
- **Exit codes.**
  - 0: success.
  - 1: operational failure.
  - 2: usage error, including every argument-parse error. Usage validation runs
    before the tenant is read.
  - 130 / 143: interrupted.
- **Secret safety.** No output path may print secrets, tokens, raw response bodies or
  URL queries. Build error text from SDK error metadata only (DESIGN §6). Server text
  that is printed (scan reasons, IDs, categories, `result`) is checked against the
  invocation's `SecretSet`, which records every OAuth lease the SDK obtains. Printed
  server or file text never carries control characters (`output::terminal_safe`).
  Never format SDK models with `{:?}` for users.
- **Fail closed.** Unknown, failed or timed-out scan outcomes are never shown as allow.
  Incomplete traversals are never reported as complete or as not-found.
- Project code forbids `unsafe`.

## Working in this repository

- **Current acceptance threshold (user instruction, 2026-11-06): 9.0/10 or higher.** (Was 9.1 from 2026-11-04.)
  Apply this threshold to outstanding implementation and requalification reviews,
  including runtime-history phases B3–B6. Preserve historical review scores as
  recorded; acceptance at the new threshold requires a fresh independent review
  of the actual source and verification evidence. Required checks must pass, and
  unresolved findings must be corrected before the work is reported complete.
  [Independent B4/B5 review notes](docs/RUNTIME_HISTORY_B4_B5_PRE_REVIEW.md)
  record source-grounded acceptance probes and B6 preparation requirements;
  they do not certify unimplemented phases.

- Rust tools live in `~/.cargo/bin`; prefix shell commands with
  `export PATH="$HOME/.cargo/bin:$PATH";` when it is not on PATH.
- Checks before finishing a change:

  ```sh
  cargo fmt --all --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

  The npm launcher tests need node on `PATH` (or `AIRS_TEST_NODE`).
- Tests never contact a non-loopback host. Fixture tenants point every endpoint at the
  in-process server from `crates/airs-test-harness`, and planned redirects must stay on
  loopback. The runner fails any run that changes a sandbox file outside `tmp/` (the
  Rust store under `store/` included), and refuses to start a run whose path variables,
  absolute-path arguments or path-flag values (every occurrence) point outside the
  sandbox. Every sandbox provisions each
  TypeScript tenant into the Rust store too (DESIGN §10), so tests never touch the
  real `~/.config/airs-cli`. `tenant` commands build no API client, so the runner
  skips the loopback endpoint checks for them (a created tenant holds only
  credentials), never the path guards. Prompts are tested on a pty
  (`airs_test_harness::spawn_pty`) and the store lock with `airs_test_harness::lock_holder`.
- Do not delete a `v7.*` tag (the TypeScript releases' history) or modify the SDK
  checkout.

## Issue tracking: BonBon

This project tracks work as Cards on its own BonBon Board, **Prisma AIRS CLI**
(`01a1ab75-35eb-751c-8d38-45f09771aa3b`). Every Card carries the Label `prisma-airs-cli`,
one triage Label and at least one kind Label (see `docs/agents/triage-labels.md`), and its
title starts with `[Prisma AIRS CLI] `. Never put this project's work on any other Board.

- **Claude Code is the only BonBon interface** (the `bonbon` skill and MCP server; the
  `bonbon-owner-api` skill as a fallback). Other agents never connect to BonBon. They write
  the Card changes they need into their handoff, and a Claude Code session applies them.
- In Claude Code: `whoami` first, then search this Board before creating anything. Read a
  Card fully before working it. Claim before executing, heartbeat at least every 20 minutes,
  and finish with `complete_card` and a Result.
- Only the Owner validates: never mark work DONE or VALIDATED, and preserve other agents'
  Claims.
- Keep secrets, device identifiers and personal or household data out of Cards.
- Board activity alone authorizes no implementation, deploy, commit, push or message.

Details: `docs/agents/issue-tracker.md`.

---

# Using the `airs` CLI

`airs` (also invoked as `airs-cli`, `airs-cli-rs`, or `scm`) is the native Rust CLI for
Palo Alto Networks Prisma AIRS and Strata Cloud Manager, built on `scm-sdk` (`=0.9.1`). Full generated
flag documentation lives in [docs-site/docs/reference/commands/](docs-site/docs/reference/commands/)
and at https://cdot65.github.io/prisma-airs-cli/.

## Agentic operating rules

1. **Tenant files are the only configuration source.** Credentials and endpoints
   live exclusively in `config.toml` and `tenants/<name>.toml` under
   `AIRS_CLI_CONFIG_DIR`, `$XDG_CONFIG_HOME/airs-cli`, or `~/.config/airs-cli`.
   Never export or rely on legacy `PANW_*` environment variables — the CLI ignores them.
2. **Always check setup first.** Run `airs tenant list --output json` and
   `airs doctor --output json` before live API calls. Use `--tenant <name>` for
   one-off invocations instead of mutating the globally selected tenant.
3. **Always request JSON for parsing.** Pass `--output json` (valid values are
   `pretty`, `table`, `json` — there is no `yaml` or `csv` output flag).
   `stdout` carries data only; `stderr` carries status lines (silenced by
   `--quiet`) and errors.
4. **Respect exit codes:** `0` = success, `1` = operational/API failure,
   `2` = usage/argument validation error (checked before touching the tenant),
   `130` / `143` = interrupted.
5. **Observe the three credential planes:**
   - **Management OAuth (`mgmt*`)**: profiles, topics, API keys, customer apps,
     DLP, workspaces, scopes, Gateway control plane, Red Team, Model Security,
     and Supply Chain.
   - **Runtime scan (`airsApiKey` / `airsApiToken`, or named `--scanner <name>`)**:
     `airs runtime scan`, `bulk-scan`, `resume-poll`.
   - **Gateway inference key**: `airs gateway inference` (no SCM OAuth required).
6. **Confirm destructive operations.** Destructive mutations (`delete`, `archive`,
   `abort`, `cleanup`, `restore`) prompt interactively unless `--force` is passed.
   Get explicit user confirmation before passing `--force`, and prefer read-only
   inspection or `backup` commands first.
7. **Handle secrets and scan verdicts fail-closed.** Never inspect raw tenant
   TOML files for secret values; use `airs tenant read` (always redacted).
   `airs runtime api-keys create` writes keys only to a new `0600` `--key-file`
   and never prints them. Never treat unknown, failed, or timed-out scan results
   as `allow`. Use `--debug` to capture redacted JSONL API traces when diagnosing errors.

## Global flags

Every subcommand accepts:

- `--output <pretty|table|json>` — output format (default from tenant `defaultOutput` or `pretty`)
- `--quiet` — suppress status/progress lines on stderr (data and errors still print)
- `--debug` — write redacted API diagnostics to a private JSONL file
- `--tenant <name>` — target a registered tenant for one invocation without switching

## Top-level command map

| Command | Purpose & key subcommands |
|---|---|
| `airs tenant` | Manage local tenant registrations (`list`, `read`, `get`, `path`, `create`, `set`, `unset`, `switch`, `delete`) and application-bound scanner bindings (`tenant scanners list\|set\|bind-default\|remove\|snapshots\|restore\|delete-snapshot`). |
| `airs doctor` | Preflight check of selected tenant config, credentials, and API connectivity (`airs doctor --output json`). |
| `airs workspaces` (alias `workspace`) | Top-level workspace management (`list`, `get`, `create`, `update`, `archive`). Talks to Workspace Service (`/airs/workspace/v1`, tenant setting `workspaceServiceEndpoint`) by default; pass `--plane data\|admin` for legacy Gateway workspace planes (`--all` merges active + archived on admin plane). |
| `airs scopes` (alias `scope`) | Top-level SCM IAM scope and access-policy management under `/iam/v1` (`list`, `get`, `create`, `bind`, `unbind`, `assign`, `delete`, plus `access-policies` / `policies` `list`, `get`, `create`, `delete`). |
| `airs iam` | Complete SCM IAM management (`/iam/v1/*`: `service-accounts` with `0600` `--secret-file`, `users`, `roles`, `custom-roles`, `permissions`, `permission-sets`, `scopes`, `access-policies`) plus OAuth `userinfo` (`/auth/v1/oauth2/userinfo`). |
| `airs tenancy` (aliases `tsgs`, `tsg`) | SCM Tenant Service Groups (`/tenancy/v1/tenant_service_groups`: `list`, `get`, `create`, `update`, `delete`, `ancestors`, `children`). |
| `airs subscription` (alias `subscriptions`) | SCM Subscription instances (`/subscription/v1/instances`: `list` with secret redaction, `create-free`, `onboard`) and claimed licenses (`licenses list`). |
| `airs workflows` (alias `workflow`) | Guided multi-step operational workflows: `workspace-bootstrap` (IAM scope → workspace → bind → assign CLI service account + extra principals) and `strata-deploy` (dependency-ordered YAML/JSON Strata load across 60 resource types + optional `--commit` and `--wait`), both with offline `--dry-run` and structured resume receipts. |
| `airs gateway` | AI Gateway control plane, telemetry, and runtime inference: `configs`, `guardrails`, `providers`, `admin-guardrails`, `integrations`, `mcp`, `egress-allowlist`, `api-keys`, `deployments`, `organisations`, `plugins`, `telemetry`, `audit-logs`, `report`, and `inference` (`chat`, `responses`, `embeddings`, `messages`, `count-tokens`, `decisions`). Legacy `gateway workspaces` / `gateway scopes` are deprecated aliases of top-level `workspaces` / `scopes`. |
| `airs runtime` | Runtime scanning (`scan`, `bulk-scan`, `resume-poll`), workspace-scoped policy & asset management (`profiles` CRUD + `backup`/`restore`/`cleanup`, `topics` CRUD + `apply`/`revert`/`eval`/`sample`, `exception-patterns create`, `api-keys`, `customer-apps`), tenant-scoped inventory & telemetry (`deployment-profiles`, `scan-logs`, `dashboard`, `sessions`, `report`), optional MCP history (`history`, `jobs`, `receipts`, `schedules`, `sync`), and Enterprise DLP (`runtime dlp`). |
| `airs redteam` | Adversarial scanning (`scan` with `STATIC`/`DYNAMIC`/`CUSTOM`, `list`, `status`, `report`, `abort`), targets & custom adapters (`targets`, `adapter`, `network-broker`), prompt sets (`prompt-sets`, `prompts`, `properties`), tenant setup (`categories`, `devices`, `eula`, `instances`, `languages`, `registry-credentials`). Accepts `--workspace <id>` (`x-workspace-id`). |
| `airs model-security` | Model security (`groups`, `rules`, `rule-instances`, `scans`, `labels`, `models`, `install`, `pypi-auth`) and supply chain security (`artifact-scans`, `artifacts`, `supply-chain-groups` / `scsg`, `artifact-overrides`). |
| `airs supplychain` | Experimental OAuth agent/skill scan telemetry (`scans`, `rules`, `stats`, `report`). Note: `supplychain report` writes HTML (`--output-file`) and rejects `--output`. |
| `airs strata` | Strata Cloud Manager configuration and operations (`setup` 5, `operations` + `commit`/`jobs`, `objects` 19, `security` 12 incl. 4 ordered rulebases with `move`, `identity` 6 with 4-mode secrets, `incidents`, `insights alerts`, `deployment` 6 incl. dual-host SASE routing, `mobile-agent` 11, `network` 30 incl. VPN/zones/QoS/NAT/interfaces/routing/BGP/OSPF, `ztna` 8 subclients / 61 ops with diagnostic downloads & token redaction, `adem` 13 read-only endpoints; full ad-hoc flags and YAML/JSON `backup`/`load`). Reuses `mgmt*` OAuth or optional `strataBearerToken`. |
| `airs browser` (aliases `prisma-browser`, `seb`) | Complete Prisma Access Browser (`/seb-api/v1/*`, 126/126 ops): `users`, `user-groups`, `devices`, `device-groups`, `applications` + `plugins`, `application-groups`, `application-tags`, multipart `assets`, `user-requests`, `evidences`, `integrations` with stdin/file secret hygiene, `config` (`pending-changes`, `publish`, `partial-publish`, `discard`, `export-terraform`), and `policy` across all 4 planes (`access-and-data`, `customization`, `security`, `sign-in`: `overview`, `positions`, `rules`, `sections`). Reuses `mgmt*` OAuth or `strataBearerToken`. |
| `airs mcp` | Optional runtime MCP service client (`connections`, `login`, `logout`, `status`, `confirm`). |

## Key workflows & caveats

### 1. Workspace provisioning (3-step flow)

`airs workspaces create --name <name>` automatically orchestrates the required
3-step sequence and rolls back the IAM scope if workspace creation fails:

1. Creates an IAM scope (`ws_<name>_<suffix>` or `--scope-name <scope>`).
2. Creates the workspace bound to that scope.
3. Binds the IAM scope to the created workspace and verifies the record.

To bind a pre-existing scope instead of creating one, pass `--scope-name <scope> --existing-scope`.
For manual step-by-step control, use `airs scopes create`, `airs workspaces create --existing-scope`,
`airs scopes bind <scope> --workspace <ref>`, and `airs scopes assign <scope> --principal <p> --role <r>`.
For a single declarative 4-step easy button (including assigning the active tenant's `mgmtClientId`
service account and optional extra principals, with `--dry-run` and `--existing-scope` / `--workspace` /
`--skip-bind` / `--no-assign-self` / `--self-role` toggles), use `airs workflows workspace-bootstrap`.
Archiving is a soft delete on the Gateway admin plane: `airs workspaces archive <ref> --force`.

### 2. Workspace scoping on Gateway, Red Team & Runtime

- Gateway workspace resources (`airs gateway configs`, `guardrails`, `providers`)
  require `--workspace <uuid>` on data-plane operations.
- Red Team commands accept `airs redteam --workspace <id> ...` (sent as `x-workspace-id`).
- Workspace-scoped Runtime management commands (`profiles`, `topics` except `eval`/`sample`,
  `api-keys`, `customer-apps` except `consumption`, `exception-patterns create`, and live
  `report`) accept `--workspace <id>` (before or after the subcommand) and default to
  `workspace_default` when omitted. Unscoped commands (`dashboard`, `sessions`,
  `deployment-profiles`, `dlp`, `scan`, `bulk-scan`, `resume-poll`, `scan-logs`,
  `customer-apps consumption`, `topics eval|sample`, `report --from-evidence|--mcp`)
  reject `--workspace` with exit code `2` and never send `x-workspace-id`.
- If a call returns `403` due to missing workspace permissions, inspect scopes and
  role assignments with `airs scopes list --output json`,
  `airs scopes access-policies list --scope <scope> --output json`, and
  `airs workspaces list --output json`. Assign a user or service account to a scope
  with `airs scopes assign <scope> --principal <principal> --role <superuser|view_only_admin>`.

### 3. Runtime scanning, profiles & topics

- **Always scan by profile name, never by UUID**, so scans resolve to the latest
  profile revision: `airs runtime scan --profile "<name>" --output json -- "prompt text"`.
  Use `--` before prompts starting with `-`.
- `airs runtime profiles update` performs read-modify-write (only changed flags
  are modified). Back up before bulk edits with `airs runtime profiles backup`.
- Custom topics cannot be deleted while referenced by any profile revision; use
  `airs runtime topics revert` or remove the reference first.

### 4. Enterprise DLP (`airs runtime dlp`)

14 subcommands: `filtering-profiles`, `patterns`, `profiles`, `dictionaries`,
`peripherals`, `ocr`, `endpoint-policies`, `document-types`, `edm-datasets`,
`reports`, `incidents` (`/v4/api/incidents`), `legacy-incidents` (deprecated),
`backup`, and `restore` (staged `dictionaries -> patterns -> profiles`).

- `filtering-profiles`: read and full `replace` only (no create, patch, or delete).
- `profiles`: no `DELETE` route exists in the DLP API.
- `dictionaries` and `document-types`: use multipart file upload (`--file`).
- Merge-patch commands (`patch`): `--set k=v` and `--clear key` are mutually
  exclusive with `--body-file`; never pass `--set k=null` (use `--clear key`).

### 5. Gateway integrations, MCP tags & egress allowlist

- `airs gateway integrations` and `airs gateway mcp` support repeatable
  `--tag <tag>`, `--clear-tags`, and tag-filtered `list`.
- `airs gateway egress-allowlist` manages organisation egress domains on the admin plane.
- `airs gateway inference` supports OpenAI-compatible (`chat`, `responses`, `embeddings`),
  Anthropic-compatible (`messages`, `count-tokens`), and typed `decisions` calls using
  the separate inference key.

### 6. Model Security supply chain

- Manage supply-chain security groups with `airs model-security supply-chain-groups`
  (alias `scsg`), scan artifacts with `artifact-scans`, inspect scanned inventory
  with `artifacts`, and record trust decisions with `artifact-overrides`.
- Run `airs <command> <subcommand> --help` whenever exact flag names or JSON
  payload schemas are needed.
