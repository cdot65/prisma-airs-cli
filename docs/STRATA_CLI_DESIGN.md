# Strata Cloud Manager (`scm strata`) CLI Design Specification (ADR)

- **Status:** Accepted (2026-12-19)
- **Tracking:** Issues `#15` (PR `#16`, pure `scm` alias), `#17` (this ADR), `#18` (`src/cli.rs` modular split), `#19`–`#22` (Waves 1–4)
- **SDK target:** `cdot.io/scm-sdk-rs` (`scm_sdk::prisma_access` + `scm_sdk::strata`, 93 services + Commit/Jobs, 1:1 `pan-scm-sdk 0.15.1` parity, plus `#35` stretch goals)
- **Amended (9.8.0, `scm-sdk` 0.10.0, Forgejo `cdot.io/prisma-airs-cli#5`):** 96 services. Adds `deployment shared-infrastructure-settings`, `mobile-agent locations` and `mobile-agent enablement`, and makes `mobile-agent auth-settings` name-addressed (no `/{id}` routes).
- **Amended (9.8.0, Forgejo `cdot.io/prisma-airs-cli#11`):** `backup`/`load` for the `shared-infrastructure-settings` and `mobile-agent locations` singletons (§4.5), and a Prisma Access tier in `workflows strata-deploy` (§4.6).
- **Amended (9.8.1, Forgejo `cdot.io/prisma-airs-cli#18`):** the singleton `update` checks its request against the SDK model before `--dry-run` and before any prompt, `shared-infrastructure-settings update` sends no `PUT` when nothing changes, `auth-settings` refuses a rename and gates `delete` while planning, a failed `strata-deploy` push resumes with `airs strata commit` (§4.6), and printed URL userinfo is redacted.
- **Amended (9.8.2, Forgejo `cdot.io/prisma-airs-cli#22`, `#23`, `#24`):** a push and the wait for its job are separate steps, so every failure after an accepted push names the job and never pushes again; `strata-deploy` checks the push options first and keeps every option in its resume; `\,` is a comma inside a folder or admin name (§4.6, §4.7).

---

## 1. Context & Goals

`prisma-airs-cli` is a single native Rust CLI built on `scm-sdk`. As `scm-sdk` expands from Prisma AIRS into the full Palo Alto Networks Strata Cloud Manager (SCM) surface — Prisma Access (SASE) and NGFW / Strata configuration, operations, incidents, and insights — we want **one unified binary and repository** that serves both AIRS and broader SCM engineers without splitting into separate CLIs or duplicating authentication, output formatting, secret redaction, or release pipelines.

Key principles:
1. **One repo, one binary, one tenant store.** `scm` is a pure executable alias alongside `airs`, `airs-cli`, and `airs-cli-rs` (identical command tree, exit codes, and output byte-for-byte; tenant config stays in `~/.config/airs-cli/` / `AIRS_CLI_CONFIG_DIR`).
2. **Prisma Access lives under Strata, unified by container.** Security rules, objects, identity profiles, network primitives, and setup are ubiquitous across Prisma Access and NGFW; users select scope via `--folder`, `--snippet`, or `--device` (just as AIRS uses `--workspace`).
3. **Full first-class ad-hoc CLI flags for every config type.** Users must be able to pass every parameter directly on the command line for ad-hoc operational work. Declarative file workflows (`--file`, `backup`, `load`) are additive capabilities for backups and GitOps — never a substitute for real CLI flags.
4. **Unified `airs` operational safety.** Non-replayable writes, local pre-flight validation (exit code `2`), `<name-or-id>` resolution, `--force` confirmation on destructive mutations, redacted debug logs, and strict `stdout` (data) vs. `stderr` (status/warnings/errors) stream separation apply uniformly.

---

## 2. Top-Level Command Hierarchy (12 Commands)

All 11 existing top-level commands remain untouched; Strata Cloud Manager adds **one** top-level umbrella (`strata`):

```text
scm / airs  (pure aliases — identical command tree)
├── Shared SCM control plane (works across AIRS, Prisma Access, and NGFW)
│   ├── tenant       Local tenant config store (~/.config/airs-cli/)
│   ├── doctor       Preflight checks (incl. 10th `Strata API` probe)
│   ├── scopes       SCM IAM scopes & access policies (/iam/v1)
│   ├── workspaces   Prisma AIRS workspaces
│   └── workflows    Guided multi-step operational workflows
│
├── Prisma AIRS (existing, unchanged)
│   ├── runtime
│   ├── gateway
│   ├── redteam
│   ├── model-security
│   ├── supplychain
│   └── mcp
│
└── strata  (single unified umbrella for Strata NGFW + Prisma Access)
    ├── commit          Direct shortcut → `strata operations commit`
    ├── jobs            Direct shortcut → `strata operations jobs`
    ├── objects         19 configuration object services
    ├── security        12 security rulebase & profile services
    ├── identity        6 auth & identity server profile services
    ├── network         30 tunnel, zone, QoS, DNS, NAT, PBF, interface & routing services
    ├── deployment      7 Prisma Access deployment services
    ├── mobile-agent    13 Prisma Access Mobile Users / GlobalProtect services
    ├── setup           5 device, folder, label, snippet & variable services
    ├── operations      commit, jobs, local-config, and `device <op>` (7 live device jobs)
    ├── incidents       Unified Incident Framework (`search`, `get`)
    ├── insights        Prisma Access Insights (`alerts`: `list`, `get`, `stats`, `timeline`, `query`)
    └── (future #35)    ztna, adem
```

**Why one `strata` umbrella (not separate `sase` + `strata`, and not 10 flat top-level commands)?**
- Configuration concepts (objects, security rules, zones, identity profiles) are shared across Prisma Access (`--folder "Prisma Access"`, `--folder "Mobile Users"`, `--folder "Remote Networks"`) and NGFW (`--folder Texas`, `--snippet ...`, `--device ...`).
- Keeping top-level `--help` at 12 commands prevents collisions with existing AIRS domains (`runtime` / `model-security` vs. `security`, `gateway deployments` / `runtime deployment-profiles` vs. `deployment`, `runtime dlp incidents` vs. `incidents`).
- Shared SCM IAM (`/iam/v1`: `scopes`, access policies, and future `#35` service accounts / users / roles) and `workflows` stay at top level because they operate on the same control plane for AIRS, Prisma Access, and NGFW.

---

## 3. Subtree Depth, Naming & Aliases

- **Uniform 4-level config paths:** `scm strata <plane> <resource> <verb>` across all 93 services — zero extra sub-grouping inside `network` (30 resources sit flat under `strata network`) or `mobile-agent`.
- **Operations layout:** `scm strata operations <commit|jobs|local-config|device>` where `device` groups the 7 live device operational dispatches (`route-table`, `fib-table`, `dns-proxy`, `interfaces`, `rules`, `bgp-policy-export`, `logging-service-status`, plus `job-status`). High-frequency `commit` and `jobs` are also exposed directly as `scm strata commit` and `scm strata jobs`.
- **Canonical naming:** **concise anti-stutter plural kebab-case** (dropping redundant plane prefixes like `security-` under `security`, `-server-` under `identity`, or `forwarding-profile-` under `mobile-agent`), while registering **exact REST/SDK endpoint slugs and singular forms as clap aliases** so both work seamlessly.

Examples:
```sh
scm strata security rules create --folder "Prisma Access" --name allow-web \
  --from trust --to untrust --source 10.0.0.0/8 --destination any \
  --application ssl,web-browsing --service application-default --action allow --tag prod

scm strata identity ldap-profiles create --folder Texas --name corp-ldap \
  --server name=dc1,address=10.1.2.10,port=636 --ldap-type active-directory \
  --base "dc=corp,dc=local" --bind-dn "cn=svc,dc=corp,dc=local" --bind-password-stdin --ssl

scm strata mobile-agent auth-settings create --folder "Mobile Users" --name gp-saml \
  --authentication-profile corp-saml --os Any --user-group all
```

---

## 4. Verbs, Ad-Hoc Flags, Partial Updates, Secrets & Bulk Transfer

### 4.1 Action Verbs & Lookup
Every standard config resource exposes unified `airs` verbs:

| Verb | Signature / Behavior |
|---|---|
| `list` | Paginated listing (`--limit`, `--offset`, `--all`, `--name`, `--exact-match`, `--exclude-folder`, `--exclude-snippet`, `--exclude-device`, `--output pretty\|table\|json`). |
| `get` | Positional `<name-or-id>`. UUID calls `GET /{id}`; non-UUID resolves via `fetch(name, container)`. |
| `create` | Named `--name <name>` plus full typed CLI flags for all resource parameters (optionally layered over `--file <path>`). Non-replayable `POST`. |
| `update` | Positional `<name-or-id>`. Read-modify-write preserving untouched fields (see §4.3). Non-replayable `PUT`. |
| `delete` | Positional `<name-or-id>`. Interactive confirmation unless `--force` is passed. Non-replayable `DELETE`. |
| `move` | Ordered rulebases only (`security rules`, `decryption-rules`, `app-override-rules`, `auth-rules`, `network qos-rules`, `mobile-agent auth-settings`). Positional `<name-or-id>` + `--destination <top\|bottom\|before\|after>` + optional `--destination-rule <name-or-id>` (validated locally before any request). `mobile-agent auth-settings` takes names only (from 9.8.0). |
| `backup` | Export matching resources in the container to YAML or JSON (`--file <path>` or stdout). |
| `load` | Declarative bulk import from YAML or JSON (`--file <path>`, `--dry-run`, `--on-conflict <error\|skip\|update>` defaulting to `error`). |

Exceptions strictly mirror the SCM wire contract:
- **Singletons** (`deployment bgp-routing`, `deployment shared-infrastructure-settings`, `mobile-agent global-settings`, `mobile-agent locations`): `get`, `update` (and `reset` on `bgp-routing` where supported). From 9.8.0, `shared-infrastructure-settings update` and `mobile-agent locations update` also take `--dry-run`, which reads the current value and prints `{"dryRun": true, "resource", "changed", "request"}` without writing, and these two singletons also have `backup` and `load` (§4.5). From 9.8.1 both `update`s check the request against the SDK update model before `--dry-run` and before any confirmation, so an invalid `--set`/`--file` value exits `2` in every mode, and both send no `PUT` when nothing changes.
- **One-way actions** (`mobile-agent enablement`): `get` (alias `status`) and `enable`. The SDK has no disable route, so `enable` reads the status first and sends no `POST` when Mobile Users is already enabled (`{"enabled": true, "changed": false}`). Otherwise it asks for confirmation unless `--force`, and when stdin or stdout is not a terminal and `--force` is absent it exits `2` before reading the tenant. `--dry-run` prints `{"dryRun": true, "enabled", "wouldEnable"}`. An empty answer to the `POST` is followed by one status read.
- **Read-only resources** (`deployment locations`, `mobile-agent agent-versions`): `list`, `get`.
- **Device inventory** (`setup devices`): `list`, `get`, `update` (no `create`/`delete`).
- **Query/name-addressed resources** (`deployment bandwidth-allocations`, `objects quarantined-devices`, `mobile-agent agent-profiles|auth-settings|infrastructure-settings|tunnel-profiles`): omit unsupported `GET /{id}` paths and address by name/query parameter per `scm-sdk`.
- **Rulebases** (`security rules`, `decryption-rules`, `app-override-rules`, `auth-rules`, `network qos-rules`, `network nat-rules`): `--position <pre\|post>` **defaults to `pre`** (overridable to `post`).

### 4.2 Full Ad-Hoc CLI Flag Conventions
Every config resource provides full first-class CLI flags for all its fields:
- **Lists (flat string arrays):** repeatable singular flags that accept **both repeated flags and comma-separated values**:
  ```sh
  scm strata objects address-groups create --folder Texas --name web-servers --type static \
    --member web-01 --member web-02 --tag prod,web --description "Production web tier"
  ```
- **Repeated nested sub-objects** (syslog/LDAP/RADIUS/TACACS/Kerberos servers, IPsec proxy IDs, BGP peers, etc.): repeatable structured `k=v,...` specs (and if a value starts with `{`, parsed as inline JSON for deeply nested shapes):
  ```sh
  scm strata objects syslog-profiles create --folder Texas --name siem-syslog \
    --server name=siem1,server=10.1.5.10,transport=TCP,port=514,format=BSD,facility=LOG_USER \
    --server name=siem2,server=10.1.5.11,transport=TCP,port=514,format=BSD,facility=LOG_USER
  ```
- **Additive advanced overrides (matching `airs gateway`):** `--file <path>` (JSON or YAML, `-` for stdin) as an optional base payload overridden by named flags, plus repeatable `--set <path=value>`, `--set-string <path=value>`, and `--clear <path>`.

### 4.3 Read-Modify-Write `update`
`update` fetches the current resource, merges only explicitly supplied changes while preserving untouched fields and unknown wire extensions (`Extensions<JsonValue>`), and submits `PUT`:
- **Replace a list:** `--member a,b,c` or `--tag prod`
- **Incremental list edits:** `--add-member web-06`, `--remove-member web-01`, `--add-tag prod`, `--remove-tag staging`
- **Clear optional fields/lists:** `--clear-tags`, `--clear-description`, `--clear <path>`

```sh
scm strata objects address-groups update web-servers --folder Texas --add-member web-06 --remove-member web-01
scm strata security rules update allow-saas --folder "Prisma Access" --add-application zoom --remove-tag staging --add-tag prod
scm strata objects addresses update web-01 --folder Texas --ip-netmask 10.1.1.20/32 --clear-tags --description "Migrated web server"
```

### 4.4 Secret Inputs
For credentials carried by Strata resources (IKE pre-shared keys, LDAP bind passwords, RADIUS/TACACS shared secrets, BGP/OSPF auth secrets):
1. `--<secret>-stdin` (read one secret line from piped stdin)
2. `--<secret>-file <path>` (read secret from file)
3. Omit when required on a TTY for a hidden interactive prompt
4. Plaintext `--<secret> <value>` in argv is **also accepted** for quick ad-hoc CLI usage, printing a warning to `stderr` recommending `--<secret>-stdin` or `--<secret>-file`.

In all four modes, secret values are **always redacted** in `--debug` JSONL logs, error diagnostics, and CLI output.

### 4.5 Declarative Bulk `backup` & `load`
- Accepts **both YAML and JSON** (auto-detected; compatible with `pan-scm-cli` YAML structures such as `addresses: [...]` as well as flat arrays).
- Supports `--dry-run` (validates and prints planned creates/updates/skips without mutating SCM).
- `--on-conflict <error|skip|update>` **defaults to `error`** (fail-closed, matching `airs runtime profiles restore`), with explicit `skip` and `update` opt-in.
- **Singletons** (`deployment shared-infrastructure-settings`, `mobile-agent locations`; from 9.8.0, Forgejo `#11`):
  - `backup [--file <path>] [--format yaml|json] [--force]` writes **one object**, with no wrapper and no list, so the same file works for `update --file`, `load --file` and `workflows strata-deploy`. A `--file` that exists is refused without `--force`. The file has the same permissions as other Strata backups.
  - The shared infrastructure backup holds only the six writable fields. It never holds `api_key` or a read-only field. `egress_ip_notification_url` is written as read, because a restore needs it. A backup printed to stdout is scrubbed against the invocation's `SecretSet`.
  - The locations backup is `{"region": [...]}`.
  - `load --file <path> [--dry-run]` takes one object, either bare or under its wrapper key (`shared_infrastructure_settings`, `mobile_users_locations`). It has no `--on-conflict`.
  - `load` reads and checks the file before the tenant: it must be one object, it is checked against the SDK update model, and each block list holds at most 100 CIDRs. A failed check exits `2`.
  - Shared infrastructure: file keys outside the six writable fields are named in one stderr warning and dropped, as `update --file` does. The `PUT` carries all six writable fields (the live values with the file's applied), so only the fields that differ change, whether the service treats `PUT` as a full replacement or a partial update.
  - Locations: the file must hold a `region` list, and other keys are named on stderr and dropped.
  - `load` reads the live settings and sends **at most one** non-replayable `PUT`, never retried. When nothing differs, it sends no `PUT`.
  - `load` prints `{"dryRun": false, "resource", "changed", "updated"}`, plus the `settings` the service answered when a `PUT` was sent. `--dry-run` reads but never writes and prints the drift as `{"dryRun": true, "resource", "changed", "request"}`. `api_key` is always `[REDACTED]`.
  - When the locations service answers several entries, one object is ambiguous: `backup` and `load` (including `--dry-run`) exit `1` before any write.
  - A locations file that leaves no location selected (`region: []`, or only regions without locations) gets the `update --clear-regions` gate (Forgejo `#10`). Without a terminal and without `--force`, `load` exits `2` before the tenant is read. On a terminal, it asks for confirmation before the `PUT`, and declining sends nothing (exit `0`). `--dry-run` is never gated. A missing or `null` live `region` reads as no regions.
  - `mobile-agent enablement` has no `backup`/`load`: it is a one-way action.

### 4.6 Prisma Access tier in `workflows strata-deploy` (9.8.0, Forgejo `#11`)
- **Keys and order.** The tier loads right after Tier 3's `auth-profiles`, in this order:
  1. `shared-infrastructure-settings` (`shared-infrastructure`, `shared-infra`)
  2. `auth-settings` (`authentication-settings`, `auth-setting`, `authentication-setting`)
  3. `mobile-users-locations` (`locations`, `location`)

  `strata-deploy` now covers 63 resource types.
- **File shapes.** Each singleton file holds one object, bare or under its wrapper key, as in `load` (§4.5). `auth-settings` takes a list under `auth_settings`. An `auth-settings` item whose `folder` is not `Mobile Users` exits `2`.
- **Offline validation.** `--dry-run` checks each file with the same rules as `load` and against the `scm-sdk` models, and makes zero requests.
- **No location left.** A bundle has no `--force` and no prompt, so a `mobile-users-locations` file that leaves no location selected exits `2` in `--dry-run` and live runs, before any write. The error names `locations load --file <path>`, which asks for confirmation.
- **Loading.**
  - The singletons use the `load` read-modify-write, with no `PUT` when nothing differs. Their receipt detail names the changed fields, or says `unchanged`.
  - `--on-conflict` applies to `auth-settings` only, which reuses the name-matched `auth-settings load`.
- **Containers.** The tier ignores `--folder`/`--snippet`/`--device`, so a bundle that holds only these keys needs no container and does not read `strataDefaultFolder`. A bundle that mixes them with folder-scoped keys keeps the §5.1 rules for those keys.
- **Mobile Users precondition.** When the bundle holds `auth-settings` or `mobile-users-locations`, a live run reads `mobile-agent enablement get` after validation and **before any write** in the run.
  - If Mobile Users is not enabled, the run exits `1` with nothing written and names `airs strata mobile-agent enablement enable`. It never enables Mobile Users itself.
  - An offline `--dry-run` sends nothing and adds a planned `mobile_users_enablement` step to the receipt.
- **Commit folders.** An explicit `--commit-folder` still wins. Otherwise `--commit` pushes:
  - the container folder, which is still required when the bundle has folder-scoped keys;
  - `Mobile Users` for `auth-settings` and `mobile-users-locations`;
  - the `folder` that a live read of the shared infrastructure settings reports (a read-only field), read before any write.

  The list keeps that order and drops duplicates. If no folder can be derived, the run exits `2` before any write and asks for `--commit-folder`. Folder names are never guessed.
- **Resume.** A failed run's `resumeCommands` start at the failed key. When the bundle has Prisma Access keys, they pass the derived commit folders as `--commit-folder`. Every word is POSIX-quoted when it needs to be (for example `'Mobile Users'`). From 9.8.2 they also carry every option that changes what the rest of the run does: `--position` (when `post`), `--description`, `--admin`, `--wait`, and a non-default `--timeout`/`--poll-interval`. `--on-conflict skip` and `update` are kept; `error` resumes as `update`, because the failed file may be partly loaded.
- **Push options (9.8.2).** With `--commit`, `--description`, `--admin` and `--commit-folder` are checked while planning (exit `2`, `--dry-run` too), before the tenant is read.
- **Tenant (9.8.1).** Every recovery or hint command the workflow prints (load and push resumes, the `strata jobs wait` hint, the Mobile Users enablement and locations-load hints) starts `airs --tenant <name>`: the tenant the run loaded, or an explicit `--tenant` on the offline paths. A command pasted later then reaches that tenant whatever `airs tenant switch` has made active.
- **Push failures (9.8.1, changed in 9.8.2).** The receipt's one `resumeCommands` entry depends on what became of the push:
  - **Refused or not sent:** every resource is already written, so it is `airs --tenant <name> strata commit` with the folders the push carried, the `--description`, the `--admin` values the user passed (without one, `strata commit` applies the same `mgmtClientId`-else-`all` default) and, with `--wait`, `--wait` plus any `--timeout`/`--poll-interval` that differs from the 300 s / 5 s defaults. A value that starts with `-` is written `--flag=value`.
  - **Accepted, but the wait failed:** `commitJobId` holds the job, and the entry is `airs --tenant <name> strata jobs wait <id> --timeout <s> --poll-interval <s>` with the values used. It never pushes again.
  - **The job finished without `OK`:** `commitJobId` holds the job, and the entry is `airs --tenant <name> strata jobs get <id>`.
  - **Outcome unknown:** the entry is `airs --tenant <name> strata jobs list`. The step detail and stderr add ``If there is no such job, push with `<strata commit …>`.``

### 4.7 Candidate push: job ID, wait and names (9.8.2)
- `strata commit --wait` and `strata-deploy --commit --wait` push once, then wait for the job. The job ID is known as soon as the push is accepted, and every later failure names it, an interruption included. The texts are in [DESIGN.md](DESIGN.md) §24.
- A finished job is a success only when its result is `OK`; any other result exits `1` (before 9.8.2 it exited `0`). `strata jobs wait` applies the same rule: it prints the finished job and exits `1` when the result is not `OK` (before 9.8.2 it exited `0`). `strata jobs get` prints a job whatever its result and exits `0`.
- An answer with `success: false` or without a job ID exits `1`, with or without `--wait`.
- Folder and admin names separate at a comma; `\,` is a comma inside a name and `\\` a backslash. Printed commands escape both, so they name the same folders and admins.

---

## 5. Scoping, Tenant Config, Endpoints & `doctor`

### 5.1 Fail-Closed Container & Region Scoping
- Container flags `--folder <name>`, `--snippet <name>`, and `--device <name>` are mutually exclusive.
- **Container-scoped commands** require exactly one container (or a configured tenant `strataDefaultFolder`); omitting all three or passing more than one fails locally with **exit code `2`** before any HTTP call.
- **Container-constrained commands** (e.g., `applications` and `application-filters` disallow `--device`; `setup variables` and `mobile-agent` accept `--folder` only; `deployment service-connections` fixes `folder="Service Connections"`) validate locally with exit code `2`.
- **Unscoped commands** (`setup folders|labels|snippets|devices`, `deployment bandwidth-allocations|bgp-routing|internal-dns-servers|locations|shared-infrastructure-settings`, `objects quarantined-devices`, `operations`, `incidents`, `insights`) reject `--folder`/`--snippet`/`--device` with exit code `2` (note: `strata commit` uses `--folder <name>` explicitly to list target commit folders).
- **`--region <name>`** (for `incidents` and `insights` `X-PANW-Region`) defaults to tenant `strataRegion` or `"americas"`.

### 5.2 Tenant Configuration Keys
Reuses existing `mgmtClientId`, `mgmtClientSecret`, and `mgmtTsgId` OAuth credentials. Adds optional keys to `crates/airs-runtime-core/src/tenant/config.rs`:

| Key | Secret? | Default | Purpose |
|---|---|---|---|
| `strataEndpoint` | No | `https://api.strata.paloaltonetworks.com` | Unified Strata Cloud Manager API base. `RemoteNetworksClient`'s `OriginPolicy` (`https://api.sase.paloaltonetworks.com`) is handled automatically internally unless overridden. |
| `strataTokenEndpoint` | No | `https://auth.apps.paloaltonetworks.com/am/oauth2/access_token` | Strata/Prisma Access OAuth2 token URL (separate from AIRS `mgmtTokenEndpoint` default `/oauth2/access_token`). |
| `strataRegion` | No | `"americas"` | Default `X-PANW-Region` header for `incidents` and `insights`. |
| `strataDefaultFolder` | No | *(unset)* | Optional opt-in default container folder when `--folder`/`--snippet`/`--device` is omitted. |
| `strataBearerToken` | Yes (redacted) | *(unset)* | Optional stateless bearer token alternative to OAuth2 client credentials. |

### 5.3 `doctor` 10th Check (`Strata API`)
Add a 10th check to `airs doctor` / `scm doctor`:
- **Probe:** `GET /config/setup/v1/folders?limit=1` reusing `mgmt*` OAuth (or `strataBearerToken`), 5 s budget, single attempt (no retries).
- **Status mapping:** `2xx` → `pass`; `403` / `404` / `429` → **`warn`** (never fails AIRS-only TSGs, matching `Gateway API`); network/5xx/malformed → `fail`.

---

## 6. Full 93-Service (+ Ops & Stretch) Resource Map

### `strata setup` (5 — Wave 1)
| Canonical Command | Aliases | Container | `scm-sdk` Client |
|---|---|---|---|
| `devices` | `device` | none | `strata.devices()` (`list`/`get`/`update`) |
| `folders` | `folder` | none | `strata.folders()` |
| `labels` | `label` | none | `strata.labels()` |
| `snippets` | `snippet` | none | `strata.snippets()` (+ `associate`/`disassociate`) |
| `variables` | `variable` | `folder` | `strata.variables()` |

### `strata operations` + Direct `strata commit` / `strata jobs` (Wave 1)
- `scm strata commit` / `scm strata operations commit` — `--folder <name>` (repeatable), `--description <text>`, `--admin <email>` (repeatable), `--wait`, `--timeout <secs>`, `--poll-interval <secs>` (§4.7)
- `scm strata jobs <list|get|wait>` / `scm strata operations jobs <list|get|wait>`
- `scm strata operations local-config <list|download>` (`--device <serial>`, `--version <n>`, `--output-file <path>`)
- `scm strata operations device <route-table|fib-table|dns-proxy|interfaces|rules|bgp-policy-export|logging-service-status|job-status>` (`--device <serial>` 1–5 serials, `--wait`, `--timeout`)

### `strata objects` (19 — Wave 1)
| Canonical Command | Aliases | Container |
|---|---|---|
| `addresses` | `address` | `folder\|snippet\|device` |
| `address-groups` | `address-group` | `folder\|snippet\|device` |
| `applications` | `application` | `folder\|snippet` |
| `application-filters` | `application-filter` | `folder\|snippet` |
| `application-groups` | `application-group` | `folder\|snippet\|device` |
| `auto-tag-actions` | `auto-tag-action` | `folder\|snippet\|device` |
| `dynamic-user-groups` | `dynamic-user-group` | `folder\|snippet\|device` |
| `external-dynamic-lists` | `external-dynamic-list`, `edls`, `edl` | `folder\|snippet\|device` |
| `hip-objects` | `hip-object` | `folder\|snippet\|device` |
| `hip-profiles` | `hip-profile` | `folder\|snippet\|device` |
| `http-profiles` | `http-server-profiles`, `http-profile`, `http-server-profile` | `folder\|snippet\|device` |
| `log-forwarding-profiles` | `log-forwarding-profile` | `folder\|snippet\|device` |
| `quarantined-devices` | `quarantined-device` | none (query `host_id`) |
| `regions` | `region` | `folder\|snippet\|device` |
| `schedules` | `schedule` | `folder\|snippet\|device` |
| `services` | `service` | `folder\|snippet\|device` |
| `service-groups` | `service-group` | `folder\|snippet\|device` |
| `syslog-profiles` | `syslog-server-profiles`, `syslog-profile`, `syslog-server-profile` | `folder\|snippet\|device` |
| `tags` | `tag` | `folder\|snippet\|device` |

### `strata security` (12 — Wave 2)
| Canonical Command | Aliases | Special Semantics |
|---|---|---|
| `rules` | `security-rules`, `rule`, `security-rule` | Rulebase (`--position pre\|post`, default `pre`) + `move` |
| `decryption-rules` | `decryption-rule` | Rulebase + `move` |
| `app-override-rules` | `app-override-rule` | Rulebase + `move` |
| `auth-rules` | `authentication-rules`, `auth-rule`, `authentication-rule` | Rulebase + `move` |
| `anti-spyware` | `anti-spyware-profiles`, `anti-spyware-profile` | `folder\|snippet\|device` |
| `decryption-profiles` | `decryption-profile` | `folder\|snippet\|device` |
| `dns-security` | `dns-security-profiles`, `dns-security-profile` | `folder\|snippet\|device` |
| `file-blocking` | `file-blocking-profiles`, `file-blocking-profile` | `folder\|snippet\|device` |
| `url-access` | `url-access-profiles`, `url-access-profile` | `folder\|snippet\|device` |
| `url-categories` | `url-category` | `folder\|snippet\|device` |
| `vulnerability-protection` | `vulnerability-protection-profiles`, `vulnerability-protection-profile` | `folder\|snippet\|device` |
| `wildfire-antivirus` | `wildfire-anti-virus-profiles`, `wildfire-antivirus-profiles`, `wildfire-antivirus-profile` | `folder\|snippet\|device` |

### `strata identity` (6 — Wave 2)
| Canonical Command | Aliases |
|---|---|
| `auth-profiles` | `authentication-profiles`, `auth-profile`, `authentication-profile` |
| `kerberos-profiles` | `kerberos-server-profiles`, `kerberos-profile`, `kerberos-server-profile` |
| `ldap-profiles` | `ldap-server-profiles`, `ldap-profile`, `ldap-server-profile` |
| `radius-profiles` | `radius-server-profiles`, `radius-profile`, `radius-server-profile` |
| `saml-profiles` | `saml-server-profiles`, `saml-profile`, `saml-server-profile` |
| `tacacs-profiles` | `tacacs-server-profiles`, `tacacs-profile`, `tacacs-server-profile` |

### `strata incidents` (1) & `strata insights` (1) (Wave 2)
- `scm strata incidents <search|get>` (`--region`)
- `scm strata insights alerts <list|get|stats|timeline|query>` (`--region`)

### `strata deployment` (7 — Wave 3, +1 in 9.8.0)
| Canonical Command | Aliases | Special Semantics |
|---|---|---|
| `remote-networks` | `remote-network` | `folder\|snippet\|device`, dual-host `OriginPolicy` handled internally |
| `service-connections` | `service-connection` | Fixed `folder="Service Connections"` |
| `bandwidth-allocations` | `bandwidth-allocation` | Unscoped; query-addressed `delete` (`--name`, `--spn-name`) |
| `bgp-routing` | `bgp` | Singleton (`get`, `update`, `reset`) |
| `internal-dns-servers` | `internal-dns-server` | Unscoped CRUD |
| `locations` | `network-locations`, `location`, `network-location` | Read-only (`list`, `get`) |
| `shared-infrastructure-settings` | `shared-infrastructure`, `shared-infra`, `shared-infrastructure-setting` | Singleton (`get`, `update [--dry-run]`, `backup`, `load [--dry-run]`, §4.5). Unscoped, so `--folder`/`--snippet`/`--device` exit `2`. `update` is a read-modify-write over the six writable fields only (`infrastructure_subnet`, `infrastructure_subnet_ipv6`, `infra_bgp_as`, `egress_ip_notification_url`, `connector-connector-blocks`, `connector-application-blocks`). Read-only fields, `api_key` and unknown wire fields are never sent back, and `--file` keys outside the six are named in one stderr warning and dropped. `--set`/`--clear` paths outside the six exit `2`. Clearing the IPv6 subnet or egress URL sends `null`; clearing a block list sends `[]`. More than 100 blocks, a blank or control-character value, or conflicting replace/add/remove/clear flags exit `2`. The response's `api_key` is registered as a secret and printed as `[REDACTED]` in every format, and from 9.8.1 a URL's userinfo (`https://user:pass@host`) prints as `https://[REDACTED]@host` and is registered too. The `PUT` is non-replayable. From 9.8.1 an update that changes nothing sends no `PUT`: it prints the current settings and the stderr note `Shared infrastructure settings already match; nothing was sent`. |

### `strata mobile-agent` (13 — Wave 3, +2 in 9.8.0)
| Canonical Command | Aliases | Special Semantics |
|---|---|---|
| `agent-profiles` | `agent-profile` | `folder`, name-addressed |
| `agent-versions` | `agent-version` | Read-only (`list`, `get`) |
| `auth-settings` | `authentication-settings`, `auth-setting`, `authentication-setting` | `folder`, name-addressed, supports `move`. From 9.8.0 (`scm-sdk` 0.10.0) the service returns no `id` and has no `/{id}` routes. `get`/`update`/`delete`/`move` take a name; a UUID-shaped reference is looked up as a name, and a miss exits `1` (`… (authentication settings are addressed by name)`). `update <name>` sends `PUT ?folder=Mobile Users` with the name in the body and has no `--name` (no rename). `delete` sends `DELETE ?name=…&folder=Mobile Users`. `load` matches by name. From 9.8.1 a different `name` in `update --file`, `--set` or `--set-string` exits `2` before any request (`… cannot be renamed to …`), and the `--file` is read while planning; `delete` without `--force` and without a terminal exits `2` while planning, before the tenant is read. |
| `enablement` | `mobile-users-enable` | SASE host `/sse/config/v1/mobile-agent/enable`. One-way action (`get`/`status`, `enable [--force] [--dry-run]`, §4.1). |
| `forwarding-profiles` | `forwarding-profile` | `folder` |
| `forwarding-destinations` | `forwarding-profile-destinations`, `forwarding-destination` | `folder` |
| `forwarding-proxies` | `forwarding-profile-regional-and-custom-proxies`, `forwarding-proxy` | `folder` |
| `forwarding-source-apps` | `forwarding-profile-source-applications`, `forwarding-source-app` | `folder` |
| `forwarding-user-locations` | `forwarding-profile-user-locations`, `forwarding-user-location` | `folder` |
| `global-settings` | `global-setting` | Singleton (`get`, `update`) |
| `infrastructure-settings` | `infrastructure-setting` | `folder`, name-addressed |
| `locations` | `mobile-users-locations`, `location` | SASE host `/sse/config/v1/mobile-agent/locations?folder=Mobile Users`. Singleton (`get`/`list`, `update [--dry-run]`, `backup`, `load [--dry-run]`, §4.5); `--folder` exits `2`. `get` prints the one `{"region": [{"name", "locations"}]}` object, or an array when the service answers several entries; `table`/`pretty` show one row per region. `update` replaces regions (`--region`), adds or replaces them by name (`--add-region`), removes them (`--remove-region`), and adds or removes single locations (`--add-location`/`--remove-location <region>:<location>`). A region a removal empties is dropped. `--region` cannot be combined with location edits, and `--set`/`--clear` may only target `region`. Incremental edits on a multi-entry read exit `1` (replace with `--region` or `--file`). `--clear-regions` sends `{"region": []}` and cannot be combined with any other edit, `--file`, `--set` or `--clear`; `--clear region` and `region=null` also send `[]`. An update that leaves no location selected prompts unless `--force` (no terminal and no `--force`: exit `2`, nothing sent; `--clear-regions` exits before the tenant is read). An update that changes nothing sends no `PUT`. An empty `200` prints the body that was sent. |
| `tunnel-profiles` | `tunnel-profile` | `folder`, name-addressed |

### `strata network` (30 — Wave 4)
- **Tunnels, zones, QoS, DNS, NAT, PBF (11):** `ike-crypto-profiles`, `ike-gateways`, `ipsec-crypto-profiles`, `ipsec-tunnels`, `zones` (`security-zones`, `zone`), `zone-protection-profiles`, `qos-profiles`, `qos-rules` (rulebase + `move`), `dns-proxies`, `nat-rules` (rulebase `--position`), `pbf-rules`.
- **Interfaces (9):** `aggregate-interfaces`, `dhcp-interfaces`, `ethernet-interfaces`, `interface-management-profiles`, `layer2-subinterfaces`, `layer3-subinterfaces`, `loopback-interfaces`, `tunnel-interfaces`, `vlan-interfaces`.
- **Routing & BGP/OSPF (10):** `logical-routers`, `bgp-address-family-profiles`, `bgp-auth-profiles`, `bgp-filtering-profiles`, `bgp-redistribution-profiles`, `bgp-route-maps`, `bgp-route-map-redistributions`, `ospf-auth-profiles`, `route-access-lists`, `route-prefix-lists`.
*(Every plural resource also accepts its singular form as an alias.)*

### Future Stretch Goals (`scm-sdk-rs #35`)
- **Shared IAM (`/iam/v1`):** extend existing top-level `scopes` / IAM control plane uniformly across AIRS, Prisma Access, and NGFW.
- **Prisma Access ZTNA & ADEM:** mount cleanly as `scm strata ztna` and `scm strata adem`.

---

## 7. Phased Wave Rollout

| Wave | Scope | Tracking Issue |
|---|---|---|
| **Phase 1** | Pure `scm` binary alias across Cargo, Homebrew, npm, tarballs, `doctor`, and docs | `#15` / PR `#16` (merged) |
| **Wave 0** | Commit this ADR + split monolithic `src/cli.rs` into domain submodules under `src/cli/` | `#17`, `#18` |
| **Wave 1** | `scm-sdk` upgrade, Strata tenant config & `doctor` 10th probe, shared CRUD/list-edit/secret/`backup`/`load` engine, `setup` (5), `operations` + `strata commit`/`jobs`, `objects` (19) | `#19` |
| **Wave 2** | `security` (12), `identity` (6), `incidents` (1), `insights` (1) | `#20` |
| **Wave 3** | `deployment` (6), `mobile-agent` (11) | `#21` |
| **Wave 4** | `network` (30) + multi-step `workflows` (e.g., `strata-deploy`: load + commit + wait) | `#22` |
| **9.8.0** | `scm-sdk` 0.10.0: `deployment shared-infrastructure-settings`, `mobile-agent locations`, `mobile-agent enablement`, name-addressed `auth-settings`. | Forgejo `cdot.io/prisma-airs-cli#5` |
| **9.8.0** | `backup`/`load` for the `shared-infrastructure-settings` and `mobile-agent locations` singletons (§4.5), and the Prisma Access tier of `workflows strata-deploy` (§4.6). `enablement` stays out: it is a one-way action. | Forgejo `cdot.io/prisma-airs-cli#11` |
| **9.8.1** | Post-release hardening: SDK-model checks before `--dry-run` and prompts, no-op `PUT` skipped, `auth-settings` rename refusal and plan-time `delete` gate, runnable `strata commit` resume for a failed push, tenant-pinned recovery commands, URL userinfo redaction. | Forgejo `cdot.io/prisma-airs-cli#18`, `#20` |
| **9.8.2** | The commit job ID survives a failed wait and nothing is pushed twice, push options checked before any write and kept in the resume, commas in folder and admin names (§4.6, §4.7). | Forgejo `cdot.io/prisma-airs-cli#22`, `#23`, `#24` |
