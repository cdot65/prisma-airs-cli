# Changelog

Release notes for each version are in [docs/RELEASE-NOTES/](docs/RELEASE-NOTES/). This
file records the changes to the repository itself.

## 9.11.0 (2026-12-29)

Release notes: [9.11.0](docs/RELEASE-NOTES/9.11.0.md).

- **The command name `scm` is deprecated and will be removed in 10.0.** Use `airs`, which runs the same commands.
  - The new [`scm`](https://github.com/cdot65/scm-cli-rs) is another program. If both are installed, the first one on `PATH` runs.
  - A command started as `scm` says so on stderr, also with `--quiet` and before a parse error. Help and version do not. Stdout and exit codes do not change. If pnpm installed the CLI, there is no warning, because the name does not get through.
  - `airs doctor` no longer reports another `scm` on `PATH` as a problem.

## 9.10.0 (2026-12-23)

Release notes: [9.10.0](docs/RELEASE-NOTES/9.10.0.md).

- **Agent skill: fixes from the Snyk audit.** No CLI change.
  - The skill no longer tells agents to run `redteam registry-credentials --output json`, which prints a live registry token. Only the user runs it.
  - `pypi-auth` is shown with `--url-file` only, and the skill says that its output withholds the credential.
  - The Signal Brief agent review, which reads text from outside users, starts only when the user asks for it.
  - The preflight script links to the install guide instead of listing install commands.
- **`redteam registry-credentials --secret-output <new file>`** (Forgejo issue #37). The token and its expiry go to a new private file (mode 0600, never overwritten), and every output format shows only the expiry and the path.
  - Without the option nothing breaks: `--output json` still prints the token, now with a warning on stderr. The pretty and table hint names `--secret-output`.
  - **10.0 will withhold the token from JSON too.**
- **The first Ctrl-C now always ends a command that waits for piped stdin.**
  - `tenant scanners set --stdin`, `browser … --client-secret-stdin` and `--file -` (Strata, IAM, subscription, browser) ignored it for as long as they waited, until a second Ctrl-C.
  - `tenant set --stdin` and the other `--*-stdin` options missed it when it came just before they started reading.
- **`workflows strata-deploy --file <resource>=-` is refused at once.** Each file is read twice, so reading from stdin failed only after earlier files had been applied.

## 9.9.0 (2026-12-23)

- **Skill scanning moves to `airs supplychain`, with `--workspace`** (Forgejo issue #32). `scm-sdk` stays pinned at `=0.10.0`.
  - **New commands.** `supplychain skills list|get|evaluations|violations|lookup`, `skills inventory list|get`, `supplychain groups …` (with `rule-instances`) and `supplychain overrides …` replace `model-security artifact-scans`, `artifacts`, `supply-chain-groups` (`scsg`) and `artifact-overrides`. The old commands work unchanged through 9.x, are hidden from help, and go away in 10.0.
  - **`supplychain skills scan <zip>`** uploads a skill archive, starts the scan and waits for the verdict, which it always prints. A failed, timed-out or unknown scan exits 1. `--fail-on-block` exits 1 for `BLOCKED` too. `--dry-run` sends nothing. The signed upload URL is never printed or logged, and an unclear answer never leads to a second scan.
  - **`supplychain --workspace <scopeName>`** sends `x-workspace-id` on every request of these commands. `supplychain scans|stats|rules|report` have no workspaces and refuse it (exit 2). Checked against the live service: `skills list` and `groups list` return only the chosen workspace's entries. A scan started in a non-default workspace has not been tried.
  - **Fixed: `lookup --channel`.** The help and the agent skill suggested `CLI`, which is not a channel of the API. The values are `UI`, `SDK`, `CI_CD` and `API`.

## 9.8.2 (2026-12-22)

- **A failed wait never leads to a second push, and a guide for new Prisma Access tenants.** Release notes: [9.8.2](docs/RELEASE-NOTES/9.8.2.md). `scm-sdk` stays pinned at `=0.10.0`.
  - **Commit job ID kept (#22).** `strata commit` and `strata-deploy --commit` share `src/commands/strata/push.rs`, which pushes once and waits as a separate call. Every later failure names the job, and no recovery command pushes again. A finished job whose result is not `OK` exits 1, in `strata jobs wait` too.
  - **`strata-deploy` checks and resume (#23).** `--description`, `--admin` and `--commit-folder` are checked while planning. The load resume keeps every option.
  - **Commas in folder and admin names (#24).** Only `\,` and `\\` are escapes now: quotes and brackets no longer hide a comma, and other backslashes are kept. Printed commands escape both.
  - **`gateway-provider-onboard` keeps global workspace access (#25)** of a reused integration, limits included. `--global-access` changes only on or off. The stored setting is read before any write, and the run stops if it cannot be read or sent back whole.
  - **New-tenant guide (#26)** on the docs site and in the agent skill (`min-cli-version: "9.8.2"`).
  - **npm publishing from GitHub Actions (#27).** `.github/workflows/publish.yml` and `scripts/npm-publish.mjs`; `repository.url` names the GitHub mirror.

## 9.8.1 (2026-12-21)

- **Post-release hardening of the 9.8.0 commands.** Release notes: [9.8.1](docs/RELEASE-NOTES/9.8.1.md). Forgejo issues #18 and #20. `scm-sdk` stays pinned at `=0.10.0`.
  - **Payload checks before `--dry-run` and prompts.** `strata deployment shared-infrastructure-settings update` and `strata mobile-agent locations update` check the request against the SDK model first, so an invalid `--set`/`--file` value exits 2 under `--dry-run` too, and `locations update` refuses it before the clear-every-location gate or prompt.
  - **No no-op `PUT`.** A `shared-infrastructure-settings update` that changes nothing sends no `PUT`. It prints the current settings and `Shared infrastructure settings already match; nothing was sent`, as `load` and `locations update` already do. `locations update`, `backup` and `load` now share one `live_region` rule for a live entry without regions; this is defensive only (9.8.0 already read a missing region as an empty list, and scm-sdk 0.10.0 refuses an explicit `null`), so nothing observable changes.
  - **`auth-settings`.** `update` exits 2 before any request when `--file`, `--set` or `--set-string` names a different `name` (authentication settings cannot be renamed), and its `--file` is now read while planning. `delete` without `--force` and without a terminal exits 2 while planning, before the tenant is read or a token is minted.
  - **Runnable `strata-deploy` push resume.** When `--commit` fails, every resource is already written, so `resumeCommands` now holds `airs --tenant <name> strata commit --folder … --description … [--admin …] [--wait [--timeout …] [--poll-interval …]]`, each word POSIX-quoted. 9.8.0 printed a `strata-deploy` without `--file`/`--dir` (exit 2) when the push failed, and Rust debug quoting when the wait failed.
  - **`strata-deploy` recovery commands name the tenant** (Forgejo #20). Every resume and hint the workflow prints (load and push resumes, `strata jobs wait`, the Mobile Users enablement and locations-load hints) starts `airs --tenant <name>`: the tenant the run loaded, or an explicit `--tenant` offline. 9.8.0 printed a bare `airs`, so a command pasted after `airs --tenant production …` could commit whichever tenant was active. The remaining `gateway-provider-onboard` hints (including the `--skip-egress-allowlist` one, which suggests an `egress-allowlist create`) name an explicit `--tenant` too, as its resume commands already did.
  - **`gateway-provider-onboard` verification.** Step 6 accepts only a provider row with the slug, the created or reused integration's `integration_id` (required: a live row without one makes the step `unknown`, never verified; Forgejo #20) and a status other than `archived`. A truncated provider list without the row makes the step `unknown` ("could not be confirmed … returned N of M providers") instead of claiming the provider is missing.
  - **`gateway-provider-onboard --dry-run` without key flags.** Off a terminal, a `--dry-run` no longer needs `--key-file`/`--key-stdin` (it reads no credential); the planned `create_integration` detail says a live run does.
  - **URL credentials.** Strata output replaces URL userinfo (`https://user:pass@host`) with `[REDACTED]` and registers it as a secret.
  - **Refactor.** `src/commands/workflows/gateway_provider_onboard.rs` (2,219 lines) is split into `gateway_provider_onboard/{mod,plan,exec,render,tests}.rs` with no behaviour change.
  - **Docs & agent skill.** `STRATA_CLI_DESIGN.md` (9.8.1 amendment), DESIGN §23, COMPATIBILITY §14/§15 rows for every new test, the docs-site `strata` and `gateway` guides, a regenerated CLI reference, and `skills/prisma-airs-cli` (`min-cli-version: "9.8.1"`).

## 9.8.0 (2026-12-21)

- **Adopt `scm-sdk = "=0.10.0"`: Prisma Access shared infrastructure settings, Mobile Users locations and enablement, and name-addressed GlobalProtect authentication settings.**
  Release notes: [9.8.0](docs/RELEASE-NOTES/9.8.0.md). Forgejo issue #5.
  - **SDK bump.** All workspace crates now pin `scm-sdk = "=0.10.0"`, which sends the user agent `PAN-AIRS/0.10.0-rust-sdk`.
  - **`airs strata deployment shared-infrastructure-settings`** (aliases `shared-infrastructure`, `shared-infra`). A singleton with `get` and `update [--dry-run]`. `update` is a read-modify-write over the six writable fields only. The egress notification `api_key` is redacted in every format.
  - **`airs strata mobile-agent locations`** (aliases `mobile-users-locations`, `location`). `get` and `update [--dry-run]`, which can replace, add or remove regions and add or remove single locations. Served from the SASE host.
  - **`locations update --clear-regions [--force]`** (Forgejo issue #10). Deselects every region (`{"region": []}`). Any update that leaves no location selected asks for confirmation unless `--force`, and exits 2 without a terminal. `--clear region` and `region=null` now send an empty list, and an update that changes nothing sends no `PUT`.
  - **`airs strata mobile-agent enablement`** (alias `mobile-users-enable`). `get` (alias `status`) and `enable [--force] [--dry-run]`. Enabling cannot be undone: the command sends nothing when Mobile Users is already enabled, prompts for confirmation, and exits 2 when there is no terminal and `--force` is absent.
  - **Breaking: `airs strata mobile-agent auth-settings` is addressed by name only.** The service returns no `id` and has no `/{id}` routes. A UUID is now looked up as a name. `update` takes the name positionally and its `--name` (rename) flag is removed. `delete` and `load` match by name.
  - **Shared redaction.** The ZTNA secret-field redaction moved to `crate::strata::render` (`redact_secret_fields`, `scrub_strings`) and is reused for the shared infrastructure `api_key`.
  - **Singleton `backup`/`load` (Forgejo #11).** `shared-infrastructure-settings` and `mobile-agent locations` gain `backup` (one YAML/JSON object; the shared infrastructure backup holds the six writable fields and never `api_key`) and `load --file [--dry-run]`. `load` reads the live settings and sends at most one non-replayable `PUT`, none when nothing differs. `--dry-run` prints the drift as `{dryRun, resource, changed, request}`. A multi-entry locations read makes both exit 1. A locations file that leaves no location selected gets the `--clear-regions` gate (`load --force`, or a confirmation; exit 2 without a terminal).
  - **Prisma Access tier in `airs workflows strata-deploy` (Forgejo #11).** `shared-infrastructure-settings`, `auth-settings` and `mobile-users-locations` load after `auth-profiles` (63 resource types). A bundle holding only these keys needs no `--folder`. A live run with `auth-settings` or `mobile-users-locations` checks Mobile Users enablement before any write and exits 1 when it is off; it never enables it. `--commit` adds `Mobile Users` and the folder the shared infrastructure settings report, and exits 2 asking for `--commit-folder` when none can be derived. A locations file that leaves no location selected exits 2. Resume commands now quote words that need it (such as `'Mobile Users'`) and carry the derived commit folders.
  - **Docs & agent skill.** Updated `docs/STRATA_CLI_DESIGN.md`, added a COMPATIBILITY §14 test map, updated the docs-site `strata` guide and overview, regenerated the CLI reference, and updated `skills/prisma-airs-cli` (`min-cli-version: "9.8.0"`).

- **New `airs workflows gateway-provider-onboard` (visible alias `gateway-model-onboard`): onboard an AI Gateway provider integration and expose models in workspaces with one command.**
  Release notes: [9.8.0](docs/RELEASE-NOTES/9.8.0.md#new-airs-workflows-gateway-provider-onboard). Forgejo issue #8 (supersedes the docs-only PR #9, whose onboarding guide is included).
  - **Steps.** Resolves `--workspace` (UUID, slug or unique name, repeatable) and the provider catalog entry (`--ai-provider` slug or name, `openai` also matching `open-ai`, or `--ai-provider-id`). Then it adds the bare `--base-url` hostname to the egress allowlist when absent, creates the integration (or reuses `--existing-integration`), and enables the raw `--model` ids. Unless `--keep-catalog-models`, it also disables every other enabled model and sets `allow_all_models: false`. Finally it binds the workspaces with other bindings preserved, a default provider and global access explicitly `false` (unless `--global-access true`), and checks that each workspace lists the provider.
  - **Safety.** Every check that needs no tenant exits 2 before any request: `@<slug>/<model>` ids, IP-literal hosts, missing creation flags, and no `--force` without a terminal. The credential comes only from `--key-file`, `--key-stdin` or a hidden prompt, and is never printed. An existing `--slug` stops before any write. One confirmation lists every change. `--dry-run` sends reads only. Writes are never retried; a partial failure prints the receipt with `resumeCommands` and exits 1.
  - **Output.** `pretty`, `table` and `json` receipts with per-step statuses and `testCommands` (`airs gateway inference chat --model @<slug>/<model> -- "Say hello"`), plus a stderr warning when `gatewayInferenceEndpoint` lacks `/v1`. It makes no inference call.
  - **Docs & agent skill.** The gateway guide and skill reference now lead with the workflow (the manual steps remain as "under the hood"); new DESIGN §23 and COMPATIBILITY §15; regenerated `workflows` reference.

## 9.7.0 (2026-12-20)

- **Adopt `scm-sdk = "=0.9.1"`, adding SCM IAM, Tenancy, Subscription, Prisma Access ZTNA Connector v2.0, ADEM Telemetry v2, and complete Prisma Access Browser parity (126/126 ops).**
  Release notes: [9.7.0](docs/RELEASE-NOTES/9.7.0.md).
  - **SDK bump & platform client wiring.** Updated all workspace crates to `scm-sdk = "=0.9.1"` (`PAN-AIRS/0.9.1-rust-sdk`) with `iam`, `tenancy`, `subscription`, `prisma-access`, and `prisma-browser` features; raised `StrataClients` response cap to 64 MiB (ZTNA diagnostic archives) and `PlatformClients` to 32 MiB (Prisma Browser Terraform exports).
  - **Shared SCM Platform services (`airs iam`, `airs tenancy`, `airs subscription`):**
    - `airs iam`: complete `/iam/v1/*` (`service-accounts` with `0600` `--secret-file`, `users`, `roles`, `custom-roles`, `permissions`, `permission-sets`, `scopes`, `access-policies`) plus OAuth `userinfo` (`/auth/v1/oauth2/userinfo`).
    - `airs tenancy` (aliases `tsgs`, `tsg`): Tenant Service Groups CRUD plus `ancestors` and `children` hierarchy queries.
    - `airs subscription` (alias `subscriptions`): `instances` (`list` with automatic `auth_code`/`wildfire_api_key` redaction, `create-free`, `onboard`) and `licenses list`.
  - **Prisma Access ZTNA & ADEM (`airs strata ztna`, `airs strata adem`):**
    - `airs strata ztna`: all 8 subclients / 61 operations across 37 OpenAPI paths (`tenant`, `connector-groups`, `connectors`, `connector-images`, `applications`, `subnets`, `wildcards`, `discovered-applications`), `token_secret`/`token_active` redaction while preserving `token_state`, and atomic bounded pcap & tech-support downloads.
    - `airs strata adem`: all 13 read-only ADEM Telemetry v2 endpoints with `--tenant-id` (`Prisma-Tenant`), `--sub-tenant` (`Prisma-SubTenant`), and `--request-id` (`Prisma-Client-RequestId`) header forwarding.
  - **Prisma Access Browser (`airs browser`, aliases `prisma-browser`, `seb`, 126/126 ops):**
    - 12 core & operations subclients (78 ops): `users`, `user-groups` (incl. preview `members`), `devices`, `device-groups`, `applications` + `plugins`, `application-groups`, `application-tags` (preview), multipart binary `assets` (6 types surfacing normalized `assetId`, incl. preview `upload-eula`), `user-requests`, `evidences` (preview `recordings` & `screenshots`), `integrations` (`cloud-storage` with `--client-secret-stdin` / `--service-account-key-file` secret scrubbing + `idp-application-sync`), and `config` (`pending-changes`, `publish`, preview `partial-publish` & `discard`, `export-terraform`).
    - Complete `policy` engine across all 4 planes (`access-and-data`, `customization`, `security`, `sign-in`, 12 ops each = 48 ops): `overview`, `positions replace|patch`, `rules create|get|patch|delete`, and `sections create|get|update|patch|delete [--delete-rules true|false]`.
  - **Docs & agent skill.** Added Docusaurus guides for `platform` and `browser`, expanded `strata`, regenerated all CLI reference pages, added `skills/prisma-airs-cli/references/browser.md`, updated `SKILL.md` (`min-cli-version: "9.7.0"`), and bumped `scripts/airs-preflight.sh` minimum version to `9.7.0`.

## 9.6.0 (2026-12-19)

- **Adopt `scm-sdk = "=0.8.0"`, `scm` binary alias, full Strata Cloud Manager & Prisma Access CLI (93/93 services), and `airs workflows strata-deploy`.**
  Release notes: [9.6.0](docs/RELEASE-NOTES/9.6.0.md).
  - **Pure `scm` binary alias.** Shipped `scm` alongside `airs`, `airs-cli`, and `airs-cli-rs` across Cargo bins, Homebrew formula symlinks, npm launcher, release tarballs, and `airs doctor`.
  - **SDK bump & tenant configuration.** Updated all workspace crates to `scm-sdk = "=0.8.0"` (`PAN-AIRS/0.8.0-rust-sdk`) with full Strata + Prisma Access feature flags; added optional tenant keys `strataEndpoint`, `strataTokenEndpoint`, `strataRegion`, `strataDefaultFolder`, and secret `strataBearerToken`, plus the `Strata API` probe in `airs doctor`.
  - **Strata Cloud Manager & Prisma Access (`airs strata` / `scm strata`, 93/93 services):**
    - `setup` (5): `devices`, `folders`, `labels`, `snippets` (`associate`/`disassociate`), `variables`.
    - `operations` (+ top-level `commit` & `jobs` shortcuts): candidate push, job polling (`jobs wait`), local config XML download, and 8 live device operational queries.
    - `objects` (19): network/tagging, applications/filters/groups, DUG, EDL, HIP, HTTP/syslog/log-forwarding profiles, auto-tag actions, and quarantined devices.
    - `security` (12): 4 ordered rulebases (`rules`, `decryption-rules`, `app-override-rules`, `auth-rules` with `--position pre|post` and `move`) and 8 security profiles.
    - `identity` (6): `auth-profiles`, `kerberos-profiles`, `ldap-profiles`, `radius-profiles`, `saml-profiles`, `tacacs-profiles` with 4-mode redacted secrets.
    - `incidents` & `insights alerts`: regional `X-PANW-Region` + `prisma-tenant` search, stats, timeline, and custom resource queries.
    - `deployment` (6): `remote-networks` (dual-host SASE routing + 4-mode BGP secrets), `service-connections`, `bandwidth-allocations`, `bgp-routing`, `internal-dns-servers`, `locations`.
    - `mobile-agent` (aliases `mobile`, `gp`, 11): `agent-profiles` (4-mode passcode/uninstall secrets), `agent-versions`, `auth-settings` (with `move`), 5 forwarding services, `global-settings`, `infrastructure-settings`, `tunnel-profiles`.
    - `network` (alias `net`, 30): VPN/IKE/IPsec (4-mode PSK), zones & zone protection, QoS profiles/rules (with `move`), DNS proxies, NAT (`--position pre|post`) & PBF rules, all 9 interface types (4-mode PPPoE password), logical routers, and all 9 BGP/OSPF/routing policy services (4-mode BGP/OSPF auth secrets).
    - Full first-class ad-hoc CLI flags, RMW list edits (`--add-*`/`--remove-*`/`--clear-*`), `--file`/`--set`/`--set-string`/`--clear` overrides, and YAML/JSON `backup`/`load` (`--dry-run`, fail-closed `--on-conflict error|skip|update`).
  - **Declarative Strata deployment workflow (`airs workflows strata-deploy`).** Loads `--dir` bundles and/or `--file <resource>=<path>` across 60 Strata resource types in strict 8-tier dependency order (Objects → Identity → Network → Security) with offline `--dry-run` `scm-sdk` schema validation (zero HTTP calls), optional `--commit` and `--wait`, structured `pretty|table|json` receipts, and partial-failure `resumeCommands`.
  - **Agent skill hardening & Strata coverage.** Hardened `skills/prisma-airs-cli` security boundaries, added `min-cli-version: "9.6.0"` enforcement in `airs-preflight.sh`, documented Forgejo `.git` skill URLs, and added `references/strata.md`.

## 9.5.0 (2026-12-16)

- **Adopt `scm-sdk = "=0.7.0"` (`airs_workspace` UUID binding, `scopes unbind`, and `airs workflows workspace-bootstrap`).**
  Release notes: [9.5.0](docs/RELEASE-NOTES/9.5.0.md).
  - **SDK bump.** Updated workspace crates to `scm-sdk = "=0.7.0"` (`PAN-AIRS/0.7.0-rust-sdk`),
    matching live SCM's verified `PUT /iam/v1/scopes/{name}` contract (`resource_type:
    "airs_workspace"` + workspace UUID, omitting unset `metadata`).
  - **Guided workflows (`airs workflows`, alias `workflow`).** Added top-level `airs workflows`
    starting with `airs workflows workspace-bootstrap`: one declarative easy-button command
    running IAM scope → Workspace Service workspace → `airs_workspace` binding → principal
    assignments (automatically assigning the active tenant's `mgmtClientId` service account as
    `--self-role`, default `superuser`, plus repeatable `--assign <principal>:<role>`). Supports
    offline `--dry-run` (zero network calls), per-step toggles (`--existing-scope`,
    `--workspace <ref>`, `--skip-bind`, `--no-assign-self`, `--self-role`), safe Step 2 scope
    rollback, `409` duplicate tolerance, and structured `pretty|table|json` receipts with
    actionable `resumeCommands` on mid-flight failures.
  - **Fixed `airs scopes bind` & added `airs scopes unbind`.** `airs scopes bind`, `airs workspaces
    create`, and `gateway_provision` now bind `airs_workspace:<uuid>` and verify the returned
    binding receipt; added `airs scopes unbind <name> --workspace <ref>` (accepting a UUID
    directly or resolving by workspace name/slug).

## 9.4.0 (2026-12-15)

- **Adopt `scm-sdk = "=0.6.0"` (canonical SCM IAM access policies & scope role assignment).**
  Release notes: [9.4.0](docs/RELEASE-NOTES/9.4.0.md).
  - **SDK bump.** Updated workspace crates to `scm-sdk = "=0.6.0"` (`PAN-AIRS/0.6.0-rust-sdk`),
    picking up `shared::iam::IamAccessPoliciesClient` and `AIGatewayClient::iam_access_policies()`.
  - **Scope role assignment (`airs scopes assign`).** Added `airs scopes assign <name> --principal
    <principal> --role <role>` to assign users or service accounts roles (such as `superuser`,
    `view_only_admin`, or custom role IDs) to an IAM scope (`prn:<tsg>::::<name>`), using
    single-attempt non-replayable `POST /iam/v1/access_policies`.
  - **IAM access policies CRUD (`airs scopes access-policies`, alias `policies`).** Added `list`
    (`ls`, with server-side `--role`/`--principal` and scope-PRN `--scope` filters), `get <id>`,
    `create` (targeting `--scope <name>`, `--tenant-root`, or explicit `--resource <prn>`), and
    `delete` (`rm <id> [--force]` with interactive confirmation and 405 read-back fallback).
    Responses withhold credentials and preserve unknown server fields losslessly. Legacy
    `airs gateway scopes` stays frozen for backwards compatibility.

## 9.3.0 (2026-12-14)

- **Adopt `scm-sdk = "=0.5.0"` (AIRS Management workspaces & exception patterns).**
  Release notes: [9.3.0](docs/RELEASE-NOTES/9.3.0.md).
  - **SDK bump.** Updated workspace crates to `scm-sdk = "=0.5.0"` (`PAN-AIRS/0.5.0-rust-sdk`);
    workspace-scoped AIRS management requests now always send `x-workspace-id`, defaulting to
    `workspace_default` when `--workspace` is omitted, and `x-workspace-id` remains masked in
    `--debug` JSONL logs.
  - **Runtime `--workspace <id>` scoping.** Added optional `--workspace <id>` (1–256 printable
    ASCII bytes, accepted on `runtime`, the scoped subgroup, or the leaf subcommand) across all
    workspace-scoped runtime management commands: `profiles` (`list`, `get`, `create`, `update`,
    `delete`, `cleanup`, `backup`, `restore`), `topics` (`list`, `get`, `create`, `update`,
    `delete`, `apply`, `revert`), `api-keys` (`list`, `create`, `regenerate`, `delete`),
    `customer-apps` (`list`, `get`, `update`, `delete`), `exception-patterns create`, and live
    `runtime report` configuration reads (`profiles` and `customer-apps`). Unscoped commands
    (`dashboard`, `sessions`, `deployment-profiles`, `dlp`, `scan`, `bulk-scan`, `resume-poll`,
    `scan-logs`, `customer-apps consumption`, `topics eval|sample`, MCP history commands, and
    offline/MCP `report`) reject `--workspace` locally with exit code `2` and never emit
    `x-workspace-id`.
  - **Exception patterns.** Added `airs runtime exception-patterns create` backed by
    `ExceptionPatternsClient` (`POST /v1/mgmt/exceptionpattern`), supporting inline flags
    (`--label`, `--pattern`, `--match-type`, optional `--description` / `--performed-by`) or
    `--config <file>` JSON input (preserving extensions), pre-auth exit-2 validation, and
    non-retried `RemoteOutcome::Unknown` error guidance.

## 9.2.0 (2026-12-13)

- **Adopt `scm-sdk = "=0.4.0"` across the workspace (full Tier 1–3 coverage).**
  Release notes: [9.2.0](docs/RELEASE-NOTES/9.2.0.md).
  - **SDK & core hygiene.** Bumped `scm-sdk` to `=0.4.0` (`PAN-AIRS/0.4.0-rust-sdk`,
    picking up per-family split generated models and the December 2026 spec adoption),
    chained `AI_GATEWAY_OFFICIAL_SECRET_FIELDS` and `oauth_client_secret` into Gateway
    secret withholding, and surfaced SDK `ValidationDiagnostic` metadata in runtime error
    facts and `--debug` logs.
  - **Top-level `airs workspaces` and `airs scopes`.** Promoted workspace and IAM scope
    management out of `airs gateway` to top-level `airs workspaces` (`workspace`) and
    `airs scopes` (`scope`), using `WorkspaceServiceClient` (`/airs/workspace/v1`,
    configurable via `workspaceServiceEndpoint`) as the primary backend with 3-step IAM
    scope → workspace → bind provisioning and rollback, while keeping `airs gateway
    workspaces` and `airs gateway scopes` as backwards-compatible aliases with deprecation
    warnings.
  - **Workspace scoping & 403 scope hints.** Added `--workspace <uuid>` control-plane
    scoping on Gateway `configs`, `guardrails`, and `providers`, added `--workspace <id>`
    on `airs redteam`, and added actionable hints for `WorkspaceScopeError` 403 responses.
  - **AI Gateway 0.3.0 surfaces.** Added `airs gateway egress-allowlist` CRUD, `--tag` /
    `--clear-tags` and filtered `list` on `gateway integrations` and `gateway mcp
    integrations`, and `airs gateway inference` `messages`, `count-tokens`, and
    `decisions`.
  - **Model Security supply chain.** Added 4 new command groups under `airs model-security`
    covering 21 operations (`artifact-scans`, `artifacts`, `supply-chain-groups` / `scsg`,
    and `artifact-overrides`), plus `--model-uuid` / `--supply-chain-group` on `scans list`
    and `--artifact-type` on `rules list`.
  - **Enterprise DLP 0.3.0 surfaces.** Added 8 new command families under `airs runtime
    dlp` covering 37 operations: `peripherals`, `ocr`, `endpoint-policies`,
    `document-types` (including multipart upload), `edm-datasets`, `reports`,
    `incidents` (`/v4/api/incidents`), and deprecated `legacy-incidents` (with deprecation
    warning).

- **Gateway reliability, 9.1.0 candidate.** Shared typed request preparation,
  deployment-update and service-key-create dry runs, privacy-protected local
  validation lifecycle logging, and updated Docusaurus guidance/reference.
  Release notes: [9.1.0](docs/RELEASE-NOTES/9.1.0.md).

- **Performance documentation.** docs/BENCHMARKS.md is re-measured for 8.0.0 against the
  TypeScript CLI 7.3.0 (2026-10-23), with the executables' sizes per platform, their growth
  from 0.1.0 and what that growth costs. README gains "Why Rust: performance", the docs site
  a Performance page, and the 8.0.0 release notes a Performance section.

## 8.0.0 (2026-10-22)

### The Rust CLI replaces the TypeScript CLI in this repository

- **Source.** The Rust CLI (crate `airs-cli`, command `airs`, version 1.0.0) was copied
  from `cdot/prisma-airs-cli-rs`
  (`ssh://git@git-ssh.cdot.io/cdot/prisma-airs-cli-rs.git`) at
  `a9d7864f037cc3bf0d2ef6de2c8ac6341ce3842a` with `git archive`, without its history.
  Its release notes up to 1.0.0 are in `docs/RELEASE-NOTES/`.
- **Removed from the tree.** The TypeScript CLI (`@cdot65/prisma-airs-cli` through
  7.2.1-forgejo.0 on `main` at `5711012`): its sources, tests, build and release tooling,
  configs, lockfiles, TypeScript-only workflows (`docker-publish.yml.disabled` included)
  and assessment notes. They stay in the git history and in every `v7.*` tag (7.3.0 is
  `v7.3.0`, `7a54e46`); the parity tests build the TypeScript reference from that history.
- **Added.** The `airs-cli` name for the Rust CLI (D330), the doctor's `Executable` check
  (D331), the npm launcher package and `scripts/npm-package.sh`, the Rust docs site in
  `docs-site/` with a command reference generated from `--help`, and `NOTICE` in the
  crate, the release tarballs and the npm packages.
- **Release.** One 8.0.0 release on crates.io, npm, Homebrew, the Forgejo release and the
  docs site, after the live run of the 7.3.0 port and its review. There is no 1.0.1 or
  1.1.0 release. Notes: `docs/RELEASE-NOTES/8.0.0.md`.

### The TypeScript CLI 7.3.0 port

- **Reference.** The parity reference moves to tag `v7.3.0` (`7a54e46eee4f`, TS SDK
  0.35.0), the final TypeScript release (docs/TESTING.md §3.4).
- **SDK.** `scm-sdk = "=0.2.4"` from crates.io, the TypeScript SDK 0.35.0 overlay (DESIGN
  §15.25). The port was first built on its exact Forgejo commit `4825616` as a temporary
  git dependency; the published crate's sources are that commit's, with the version
  bumped. Requests carry `PAN-AIRS/0.2.4-rust-sdk`. `Cargo.lock` also moves
  `rustls-webpki` to 0.103.16 and `webpki-root-certs` to 1.0.10 (RUSTSEC-2026-0382,
  -0383); `cargo audit` and `cargo deny check advisories sources` pass.
- **The 0.2.4 fields.** A profile answer whose new fields hold an unexpected value (an
  explicit `null`, a wrong type) is printed and backed up as sent (D334); every new
  request field is checked before the tenant; omitted settings stay omitted and an explicit
  `false` stays `false`.
- **Response defaults on every profile read** (no output change, DESIGN §15.25): `profiles
  list|get`, the `--all` and lookup walks, `profiles update|delete` lookups, the `topics
  apply|revert` profile reads, `profiles cleanup` and the `profiles create|update` and topic
  PUT answers are validated without the SDK's response defaults, like the backup, restore
  and report already were; a restore re-checks each mapped body with the 0.35.0 request
  root. New regressions pin multi-page lossless reads and backups, the update's debug
  operation names, `targets error-logs --skip` as a usage error, the 0.2.3 profiling
  statuses, closed target unions, the `api.apps` endpoint defaults and `serde_json`
  without `preserve_order`.
- **Directional security profiles** (DESIGN §13.17): `--direction` and
  `--ai-profile-index` on `runtime profiles create|update` and `runtime topics
  apply|revert`; `--[no-]enable-full-conversation-inspection`, `--no-mask-data-inline`,
  `--no-mask-data-in-storage`; `create --config` names the profile from the file;
  `--config` is exclusive with every write flag; the recursive merge; the layout refusals
  (exit 2); the profile views, the runtime report and profile backup and restore read every
  direction. Accepted by a live run against a tenant (2026-10-22) for each of the four
  directions. A flag create with `--direction` writes the other three directions as empty
  objects, because the service refuses a directional profile without all four (D335;
  TypeScript 7.3.0's one-direction body is refused with HTTP 400). A directional flag create
  whose flags fill no direction (none, or shared settings only) is refused before OAuth
  (exit 2) with a text naming the service rule (D336; TypeScript 7.3.0 sends a shared-only
  create, which the service refuses, and its text for a flagless one points at `--config`,
  whose empty policy the service refuses too).
- **Known limitations of directional profiles.**
  Directional profiles are **supported, for single-entry profiles**: a live run (2026-10-22)
  accepted every direction for creates, edits, topics, backup and restore.

  - **Not verified live:** profiles with several AI entries (`--ai-profile-index`), DLP blocks
    inside a direction (`--dlp-action`, `--dlp-profiles`), and the runtime report's
    `Protection configurations` column. The offline tests cover them.
  - **Service rules are not checked before sending, except one.** Every directional entry needs
    all four direction keys (`prompt`, `response`, `tool-call`, `tool-response`; a flag create
    writes the ones it does not fill as `{}`, and a `--config` body must list all four); the
    `response` direction refuses `prompt-injection`; and `toxic-content` takes only `block` or
    `allow` for each level. A write that breaks one fails with HTTP 400 (exit 1), and no
    response body is shown. The exception (D336): a directional flag create with no protection
    flag (none, or shared settings only) is refused before anything is sent (exit 2), because
    the service refuses a policy with no protection in any direction. A `--config` body with
    four empty directions is still sent, and refused.
  - **`dlp_tenant_id` on writes.** These writes do not send `dlp_tenant_id`: a flag
    `profiles update`, `topics apply` and `revert`, `profiles restore` (create and overwrite),
    and `profiles update --config` when the file leaves the key out. The service's answer then
    reports `dlpTenantId: "none"`; the effect on the profile's stored DLP tenant binding is
    unknown. No `get` or `list` returns the field, so the CLI cannot carry it over. This
    matches the TypeScript CLI 7.3.0 and affects legacy profiles too. A `--config` file that
    holds `dlp_tenant_id` sends it.
- **The rest of 7.3.0.** Highest-revision profile lookups in `topics apply|revert`; ref and
  group metadata kept; every profile body validated with the 0.35.0 request schema;
  `profiles create|update` print a status line and the banner-less detail and honour the
  tenant's `defaultOutput`; `--active` only when given; the `malicious-code` name on the
  update merge path; `--dlp-profiles` and `--[no-]mask-data-inline` without `--dlp-action`
  on update; `revert` refuses a topic the profile does not reference.
- **§12 rows.** New: D332–D336. Retired: D117. Reworded: D26, D50, D93, D94, D96,
  D98–D103, D106, D115, D116.
