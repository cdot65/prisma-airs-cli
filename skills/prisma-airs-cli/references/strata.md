# Strata Cloud Manager — Core, Policy, Objects & Identity (`airs strata` / `scm strata`)

`airs strata` (equivalently `scm strata`) provides full Palo Alto Networks Strata Cloud Manager
and Prisma Access configuration and operations (96+ services plus ZTNA and ADEM). This reference
covers **Setup**, **Operations / Commit / Jobs**, **Objects (19)**, **Security Policy & Profiles (12)**,
**Identity (6)**, **Incidents & Insights**, **YAML/JSON Backup & Load**, and **Declarative
Workflows**.

> For **Interfaces (9)**, **Zones**, **VPN / IKE / IPsec**, **NAT / PBF**, **QoS**, **Logical
> Routers & BGP/OSPF**, **Prisma Access SASE Deployment (Remote Networks, Service Connections,
> Bandwidth, Shared Infrastructure)**, **GlobalProtect / Mobile Agent (13)**, **ZTNA Connector v2.0 (61 ops)**, and
> **ADEM Telemetry v2 (13)**, load [strata-network-and-sase.md](strata-network-and-sase.md).

## Authentication & Configuration Guardrails

- **Credentials:** Reuses the active tenant's management OAuth (`mgmtClientId`,
  `mgmtClientSecret`, `mgmtTsgId`) or optional `strataBearerToken`. Optional tenant keys:
  `strataEndpoint`, `strataTokenEndpoint`, `strataRegion`, `strataDefaultFolder`,
  `strataBearerToken`.
- **Fail-closed container scoping:** Container-scoped commands require **exactly one** of
  `--folder`, `--snippet`, or `--device` (or tenant `strataDefaultFolder`). `applications` and
  `application-filters` accept only `--folder` or `--snippet` and reject `--device` locally
  (exit code `2`).
- **Additive overrides & RMW updates:** Every `create`/`update` supports first-class typed flags
  alongside `--file <yaml-or-json>`, `--set k=v` (JSON typed), `--set-string k=v`, and
  `--clear k`. Updates perform read-modify-write so omitted fields are preserved; list fields
  support `--add-*`, `--remove-*`, and `--clear-*`.
- **Confirm mutations & commits:** Always confirm with the user before `create`, `update`,
  `delete`, `move`, `load`, `associate`, `disassociate`, or `strata commit` (candidate push
  affects live firewalls and SASE infrastructure). Always run `--dry-run` on `load` first.
- **Secret channels:** For EDL (`--auth-password-*`), HTTP server profiles (`--server-password-*`),
  LDAP (`--bind-password-*`), and RADIUS/TACACS+ (`--server-secret-*`), pass secrets via
  `*-stdin` or `*-file` — never on the command line in scripts.

## 1. Setup (`airs strata setup`, 5 services)

Manage NGFW/SASE inventory, folder hierarchy, labels, config snippets, and template variables:

| Service | Operations | Notes |
|---|---|---|
| `devices` | `list`, `get`, `backup` | Read-only managed firewall / SASE device inventory |
| `folders` | `list`, `get`, `create`, `update`, `delete`, `backup`, `load` | Hierarchical container folders (`--parent`, `--label`) |
| `labels` | `list`, `get`, `create`, `update`, `delete`, `backup`, `load` | Organizational labels attached to folders/snippets |
| `snippets` | `list`, `get`, `create`, `update`, `delete`, `associate`, `disassociate`, `backup`, `load` | Reusable config snippets associated with folders |
| `variables` | `list`, `get`, `create`, `update`, `delete`, `backup`, `load` | Container-scoped `$var` values (`ip-netmask`, `fqdn`, `port`, etc.) |

```bash
airs strata setup devices list --output json
airs strata setup folders list --output json
airs strata setup folders create --name Texas --parent All --label us-south --output json
airs strata setup snippets list --output json
airs strata setup snippets associate dns-snip --folder Texas --output json
airs strata setup variables create --folder Texas --name '$dns_primary' --type ip-netmask --value 10.1.0.53 --output json
```

## 2. Operations, Candidate Commits, Jobs & Live Device Queries

Top-level shortcuts `airs strata commit` and `airs strata jobs` mirror `airs strata operations`:

```bash
# Push candidate configuration to a folder and wait for completion
airs strata commit --folder Texas --description "Deploy security policy and interface changes" --wait --output json

# Inspect and poll SCM jobs
airs strata jobs list --limit 20 --output json
airs strata jobs get 1042 --output json
airs strata jobs wait 1042 --timeout 300 --output json

# List and download device local running/candidate XML configs
airs strata operations local-config list --device 001234567890 --output json
airs strata operations local-config download --device 001234567890 --config-version 12 --output-file running.xml

# Live operational device queries (route-table, fib-table, dns-proxy, interfaces, rules,
# bgp-policy-export, logging-service-status, job-status)
airs strata operations device route-table --device 001234567890 --wait --output json
airs strata operations device fib-table --device 001234567890 --wait --output json
airs strata operations device interfaces --device 001234567890 --wait --output json
airs strata operations device rules --device 001234567890 --wait --output json
airs strata operations device bgp-policy-export --device 001234567890 --wait --output json
```

A failed or interrupted `strata commit --wait` names the job when the push was accepted: continue with
the printed `strata jobs wait` command and never push again. `strata jobs wait` prints the finished
job and exits `1` when its result is not `OK`; `strata jobs get` only shows a job, so check
`result_str` in its output. Write `\,` for a comma inside a `--folder` or `--admin` name.

## 3. Configuration Objects (`airs strata objects`, all 19 services)

| Category | Services |
|---|---|
| **Addressing & Services (7)** | `addresses`, `address-groups`, `services`, `service-groups`, `regions`, `tags`, `schedules` |
| **Applications & Dynamic Lists (5)** | `applications`, `application-filters`, `application-groups`, `dynamic-user-groups`, `external-dynamic-lists` (`edl`) |
| **HIP, Log Forwarding & Quarantine (7)** | `hip-objects`, `hip-profiles`, `http-profiles`, `syslog-profiles`, `log-forwarding-profiles`, `auto-tag-actions`, `quarantined-devices` |

```bash
# Addresses, address groups, services, service groups, tags
airs strata objects addresses list --folder Texas --output json
airs strata objects addresses create --folder Texas --name web-01 --ip-netmask 10.1.1.10/32 --tag prod,web --output json
airs strata objects addresses update web-01 --folder Texas --add-tag edge --remove-tag web --output json
airs strata objects address-groups create --folder Texas --name web-tier --member web-01,web-02 --output json
airs strata objects services create --folder Texas --name https-alt --protocol tcp --port 8443 --timeout 3600 --output json
airs strata objects service-groups create --folder Texas --name web-svcs --member https-alt --output json
airs strata objects tags create --folder Texas --name prod --color Red --output json

# External Dynamic Lists (use --auth-password-file or --auth-password-stdin if authenticated)
airs strata objects external-dynamic-lists list --folder Texas --output json

# Syslog, HTTP, log forwarding, HIP, and quarantined devices
airs strata objects syslog-profiles create --folder Texas --name soc-syslog \
  --server name=s1,server=10.1.5.20,transport=TCP,port=514,format=BSD,facility=LOG_USER --output json
airs strata objects log-forwarding-profiles list --folder Texas --output json
airs strata objects hip-profiles list --folder Texas --output json
airs strata objects quarantined-devices list --output json
```

## 4. Security Policy Rulebases & Security Profiles (`airs strata security`, all 12 services)

### Ordered Policy Rulebases (4)

All 4 rulebases support `--position pre|post` (default `pre`), full CRUD, YAML/JSON `backup`/`load`,
and deterministic rule reordering via `move --destination top|bottom|before|after [--destination-rule <name-or-id>]`:

- **`rules`**: Security policy rules (`--from`, `--to`, `--source`, `--destination`, `--application`, `--service`, `--action allow|deny|drop|reset-client|reset-server|reset-both`, `--category`, `--source-user`, `--profile-group`, `--log-setting`, `--tag`, `--disabled`)
- **`decryption-rules`**: TLS/SSL decryption policy (`--action decrypt|no-decrypt`, `--type ssl-forward-proxy|ssl-inbound-inspection`, `--profile`, `--from`, `--to`, `--category`)
- **`app-override-rules`**: Application Override policy (`--application`, `--port`, `--protocol tcp|udp`, `--from`, `--to`)
- **`auth-rules`**: Authentication policy (`--authentication-enforcement`, `--timeout`, `--from`, `--to`)

```bash
# Security policy rules: inspect, create, update (RMW), and reorder
airs strata security rules list --folder Texas --position pre --output json
airs strata security rules create --folder Texas --position pre --name allow-corp-https \
  --from trust --to untrust --source web-tier --destination any \
  --application ssl,web-browsing --service application-default \
  --action allow --profile-group strict-sec --tag prod --output json
airs strata security rules update allow-corp-https --folder Texas --position pre \
  --add-application github-base --output json
airs strata security rules move allow-corp-https --folder Texas --position pre \
  --destination before --destination-rule deny-all --output json

# Decryption, App Override, and Authentication rulebases
airs strata security decryption-rules create --folder Texas --position pre --name decrypt-outbound \
  --action decrypt --type ssl-forward-proxy --from trust --to untrust --source any --destination any --output json
airs strata security decryption-rules move decrypt-outbound --folder Texas --position pre --destination top --output json
airs strata security app-override-rules create --folder Texas --position pre --name custom-rpc \
  --application custom-grpc --protocol tcp --port 50051 --from trust --to dmz --source any --destination any --output json
airs strata security auth-rules create --folder Texas --position pre --name mfa-admin \
  --authentication-enforcement corp-mfa --timeout 60 --from trust --to dmz --source any --destination any --output json
```

### Security Profiles (8)

Manage threat, URL, DNS, file, decryption, and WildFire profiles (`list`, `get`, `create`, `update`, `delete`, `backup`, `load`):

`anti-spyware`, `decryption-profiles`, `dns-security`, `file-blocking`, `url-access`,
`url-categories`, `vulnerability-protection`, `wildfire-antivirus`.

```bash
airs strata security url-categories create --folder Texas --name blocked-domains \
  --type url-list --entry bad.example.com --output json
airs strata security url-access update corp-url --folder Texas --add-block command-and-control --output json
airs strata security anti-spyware list --folder Texas --output json
airs strata security vulnerability-protection list --folder Texas --output json
airs strata security dns-security list --folder Texas --output json
airs strata security file-blocking list --folder Texas --output json
airs strata security wildfire-antivirus list --folder Texas --output json
airs strata security decryption-profiles list --folder Texas --output json
```

## 5. Identity Profiles (`airs strata identity`, all 6 services)

`auth-profiles`, `kerberos-profiles`, `ldap-profiles`, `radius-profiles`, `saml-profiles`, and
`tacacs-profiles`. Always supply bind passwords or shared secrets via `*-stdin` or `*-file` so
credentials never enter argv or `--debug` logs:

```bash
airs strata identity ldap-profiles list --folder Texas --output json
airs strata identity radius-profiles create --folder Texas --name corp-radius \
  --protocol CHAP --server name=rad1,ip_address=10.0.1.20,port=1812 \
  --server-secret-file ./radius.secret --output json
airs strata identity auth-profiles create --folder Texas --name corp-auth \
  --method ldap --server-profile corp-ldap --allow-list all --output json
airs strata identity saml-profiles list --folder Texas --output json
airs strata identity kerberos-profiles list --folder Texas --output json
airs strata identity tacacs-profiles list --folder Texas --output json
```

## 6. Incidents & Insights Alerts (`airs strata incidents`, `airs strata insights`)

Both accept `--region <region>` (`X-PANW-Region`) and automatically forward `prisma-tenant`:

```bash
airs strata incidents search --region europe --severity Critical,High --status Raised --page-size 25 --output json
airs strata incidents get inc-9001 --region europe --output json
airs strata insights alerts list --severity Critical --start-time 7 --output json
airs strata insights alerts stats --time-range 30 --group-by severity --output json
airs strata insights alerts timeline --time-range 7 --interval day --all-statuses --output json
airs strata insights alerts query --resource prisma_sase_external_alerts_current --count 20 --output json
```

## 7. Bulk YAML/JSON Backup, Load & Multi-Step Deployment Workflows

Every mutable Strata resource supports `backup --file <path>` and `load --file <path>` with
`--dry-run` and fail-closed `--on-conflict error|skip|update`:

```bash
airs strata objects addresses backup --folder Texas --file addresses.yaml
airs strata objects addresses load --folder Texas --file addresses.yaml --dry-run --on-conflict update --output json
airs strata security rules backup --folder Texas --position pre --file security-rules.yaml
```

The `shared-infrastructure-settings` and `mobile-agent locations` singletons take `backup` (one
object, never a list) and `load --file [--dry-run]` with no `--on-conflict`: `load` sends one `PUT`
only when the file differs from the live settings, and `--dry-run` prints the drift (`changed`,
`request`).

For multi-resource, dependency-ordered bundle deployments across 63 Strata resource types
(Objects → Identity → Prisma Access → Network → Security) with optional commit and job wait, use the
`airs workflows` command — run `airs workflows --help` and `airs workflows strata-deploy --help`
to inspect its exact options and offline `--dry-run` validation flow before executing.

The Prisma Access keys (`shared-infrastructure-settings`, `auth-settings`, `mobile-users-locations`)
load after `auth-profiles` and need no `--folder` when the bundle holds only them:

- A `mobile-users-locations` file that leaves no location selected exits `2`; that change needs
  `airs strata mobile-agent locations load` and the user's confirmation.
- A live run with `auth-settings` or `mobile-users-locations` exits `1` before any write when
  Mobile Users is not enabled. Enabling cannot be undone: confirm with the user before running
  `airs strata mobile-agent enablement enable`.
- `--commit` adds `Mobile Users` and the folder the shared infrastructure settings report. When
  no folder can be derived, the run exits `2`; pass `--commit-folder <name>`.
- After a failed push or wait, run the receipt's `resumeCommands` entry as printed (every recovery
  command names the tenant the run used). It is `strata commit …` only when the push was refused.
  When `commitJobId` is set the push was accepted: never push again; the entry waits for that job, or
  shows it when it failed. When it is `strata jobs list`, look for the job before pushing again.

```bash
airs strata deployment shared-infra backup --file shared-infra.yaml
airs strata mobile-agent locations load --file locations.yaml --dry-run --output json
airs workflows strata-deploy --dir ./prisma-access --commit --dry-run --output json
```
