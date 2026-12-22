---
title: strata
sidebar_position: 10
---

# `airs strata`

`airs strata` (equivalently `scm strata`) manages Palo Alto Networks Strata Cloud Manager
configuration and operations on top of `scm-sdk` 0.10.0. It reuses the active tenant's management
OAuth credentials (`mgmtClientId`, `mgmtClientSecret`, `mgmtTsgId`) or an optional stateless
`strataBearerToken`, and supports full first-class ad-hoc CLI flags alongside optional YAML/JSON
`backup` and `load`.

## Configuration keys

Optional tenant keys in `~/.config/airs-cli/tenants/<name>.toml` (set via `airs tenant set`):

| Key | Purpose |
|---|---|
| `strataEndpoint` | Strata API base URL (default `https://api.strata.paloaltonetworks.com`) |
| `strataTokenEndpoint` | OAuth2 token URL (defaults to `mgmtTokenEndpoint` or Palo Alto Networks auth) |
| `strataRegion` | Default `X-PANW-Region` routing header (default `americas`) |
| `strataDefaultFolder` | Optional default `--folder` fallback when `--folder`/`--snippet`/`--device` is omitted |
| `strataBearerToken` | Optional stateless bearer token (secret; mutually exclusive with OAuth refresh) |

Run `airs doctor` to check the `Strata API` probe alongside the AIRS probes.

Starting with an empty Prisma Access tenant? Follow
[Set up a new Prisma Access tenant](../getting-started/new-prisma-access-tenant.md).

## Container scoping (fail-closed)

Container-scoped resources require exactly one of `--folder <name>`, `--snippet <name>`, or
`--device <name>` (or `strataDefaultFolder` on the tenant). `applications` and
`application-filters` accept only `--folder` or `--snippet` and reject `--device` locally with
exit code `2`. Passing more than one container flag or omitting all of them without
`strataDefaultFolder` fails locally before reading credentials or sending HTTP requests.

## Command families

### Setup (`airs strata setup`)

Manage tenant-wide setup objects: `devices`, `folders`, `labels`, `snippets` (including folder
`associate` and `disassociate`), and `variables`.

```sh
airs strata setup folders list --output json
airs strata setup folders create --name Texas --parent All --label us-south
airs strata setup snippets associate dns-snip --folder Texas
airs strata setup variables create --folder Texas --name '$dns_primary' --type ip-netmask --value 10.1.0.53
```

### Operations (`airs strata operations`, plus `airs strata commit` and `airs strata jobs`)

Push candidate configurations, watch jobs, download local configuration XML, and run live device
operational queries (`route-table`, `fib-table`, `dns-proxy`, `interfaces`, `rules`,
`bgp-policy-export`, `logging-service-status`, `job-status`).

```sh
airs strata commit --folder Texas --description "Deploy web tier" --wait
airs strata jobs list --limit 20 --output table
airs strata jobs wait 1042 --timeout 300
airs strata operations local-config list --device 001234567890 --output json
airs strata operations local-config download --device 001234567890 --config-version 12 --output-file running.xml
airs strata operations device route-table --device 001234567890 --wait --output json
```

`commit --wait` pushes once and then waits for the job. If the wait fails or is interrupted, the
push is not lost: the error names the job and the `airs --tenant <name> strata jobs wait <job-id>`
command that continues the wait, so do not push again. A job that finishes with a result other than
`OK` exits `1`, in `commit --wait` and in `jobs wait`, which prints the job first (`jobs get` only shows
a job and exits `0`). If it is unknown whether the push was accepted, the error names
`airs --tenant <name> strata jobs list`: look there before you push again.

`--folder` and `--admin` separate names at a comma. Write `\,` for a comma inside a name and `\\` for
a backslash: `--folder 'Austin\, TX,Dallas'` names two folders.

### Objects (`airs strata objects`)

Manage all 19 Strata Cloud Manager object types with full ad-hoc flags, read-modify-write list
edits (`--add-*`, `--remove-*`, `--clear-*`), structured `k=v,...` specs for nested servers/rules,
and safe secret channels (`--*-stdin`, `--*-file`) for EDL and HTTP server passwords:

- Core network & tagging: `addresses`, `address-groups`, `services`, `service-groups`, `regions`, `tags`, `schedules`
- Applications & dynamic lists: `applications`, `application-filters`, `application-groups`, `dynamic-user-groups`, `external-dynamic-lists` (alias `edl`)
- Profiles, HIP & quarantine: `hip-objects`, `hip-profiles`, `http-profiles`, `syslog-profiles`, `log-forwarding-profiles`, `auto-tag-actions`, `quarantined-devices`

```sh
airs strata objects addresses create --folder Texas --name web-01 --ip-netmask 10.1.1.10/32 --tag prod,web
airs strata objects addresses update web-01 --folder Texas --add-tag edge --remove-tag web
airs strata objects address-groups create --folder Texas --name web-tier --member web-01,web-02
airs strata objects syslog-profiles create --folder Texas --name soc-syslog --server name=s1,server=10.1.5.20,transport=TCP,port=514,format=BSD,facility=LOG_USER
printf '%s\n' "$EDL_PASS" | airs strata objects external-dynamic-lists create --folder Texas --name threat-ips --type ip --url https://feeds.example.com/ips.txt --recurring daily --at 03 --auth-username reader --auth-password-stdin
```

### Additive overrides and bulk YAML/JSON (`backup` / `load`)

Every `create` and `update` command also accepts `--file <path>` (JSON or YAML base payload),
`--set path=value`, `--set-string path=value`, and `--clear path`. Every collection supports
`backup` (YAML default, or `--format json`) and `load` with `--dry-run` and fail-closed
`--on-conflict error` default (`skip` or `update` opt-in).

```sh
airs strata objects addresses backup --folder Texas --file addresses.yaml
airs strata objects addresses load --folder Texas --file addresses.yaml --dry-run --on-conflict update
```

### Security (`airs strata security`)

Manage all 12 Strata Cloud Manager security services — **4 ordered policy rulebases** (`rules`,
`decryption-rules`, `app-override-rules`, `auth-rules`) with `--position pre|post` (default `pre`)
and `move` (`--destination top|bottom|before|after`, resolving `<name-or-id>` for both the rule
and `--destination-rule`), plus **8 security profiles** (`anti-spyware`, `decryption-profiles`,
`dns-security`, `file-blocking`, `url-access`, `url-categories`, `vulnerability-protection`,
`wildfire-antivirus`):

```sh
airs strata security rules create --folder Texas --position pre --name allow-https --from trust --to untrust --source 10.0.0.0/8 --destination any --application ssl --service application-default --action allow --profile-group best-practice
airs strata security rules move allow-https --folder Texas --position pre --destination before --destination-rule deny-all
airs strata security decryption-profiles create --folder Texas --name strict-tls --min-version tls1-2 --max-version max
airs strata security url-categories create --folder Texas --name blocked-domains --type url-list --entry bad.example.com,phish.example.org
airs strata security url-access update corp-url --folder Texas --add-block command-and-control --remove-block phishing
```

### Identity (`airs strata identity`)

Manage all 6 Strata Cloud Manager identity and authentication server profiles (`auth-profiles`,
`kerberos-profiles`, `ldap-profiles`, `radius-profiles`, `saml-profiles`, `tacacs-profiles`).
Secret-bearing profiles (`ldap-profiles` `bind_password`, `radius-profiles` / `tacacs-profiles`
server `secret`) support all 4 secret input modes (`--*-stdin`, `--*-file`, `--*-prompt`, or
plaintext `--*` with stderr warning) and register every secret for `--debug` JSONL and error
redaction:

```sh
printf '%s\n' "$LDAP_BIND_PW" | airs strata identity ldap-profiles create --folder Texas --name corp-ldap --ldap-type active-directory --base "dc=corp,dc=local" --bind-dn "cn=svc,dc=corp,dc=local" --bind-password-stdin --server name=dc1,address=10.0.1.10,port=389 --ssl true
airs strata identity radius-profiles create --folder Texas --name corp-radius --protocol CHAP --server name=rad1,ip_address=10.0.1.20,port=1812 --server-secret-file ./radius.secret
airs strata identity auth-profiles create --folder Texas --name corp-auth --method ldap --server-profile corp-ldap --allow-list all --failed-attempts 5 --lockout-time 15
```

### Incidents & Insights (`airs strata incidents`, `airs strata insights`)

Search unified Strata Cloud Manager incidents (`/incidents/v1`) and query Prisma Access Insights
v3.0 alerts and custom resources (`/insights/v3.0`). Both attach `X-PANW-Region` (default from
tenant `strataRegion` or `americas`, overridable per command via `--region`) and `prisma-tenant`:

```sh
airs strata incidents search --region europe --severity Critical,High --status Raised --page-size 25 --output json
airs strata incidents get inc-9001 --region europe --output json
airs strata insights alerts list --severity Critical --start-time 7 --max-results 50 --output json
airs strata insights alerts stats --time-range 30 --group-by severity --output table
airs strata insights alerts timeline --time-range 7 --interval day --all-statuses --output json
airs strata insights alerts query --resource prisma_sase_external_alerts_current --property property=alert_id --count 20 --output json
```

### Deployment (`airs strata deployment`, alias `dep`)

Manage all 7 Prisma Access Deployment services:

- **`remote-networks`** (`remote-network`): container-scoped (`--folder`/`--snippet`/`--device`) via dual-host SASE routing (`/sse/config/v1/remote-networks` against `https://api.sase.paloaltonetworks.com` by default, or `strataEndpoint` when explicitly overridden), with 4-mode BGP/BGP-peer secret channels (`--bgp-secret-*`, `--bgp-peer-secret-*`)
- **`service-connections`** (`service-connection`): fixed `folder="Service Connections"`, with 4-mode BGP/BGP-peer secret channels
- **`bandwidth-allocations`** (`bandwidth-allocation`): unscoped; name-addressed `get`/`update` and query-addressed `delete --name <region> --spn-name <spn,...>`
- **`bgp-routing`** (`bgp`): singleton (`get`, `update`, `reset`)
- **`internal-dns-servers`** (`internal-dns-server`): unscoped CRUD + YAML/JSON `backup`/`load`
- **`locations`** (`network-locations`): read-only (`list` with `--continent`/`--region`/`--aggregate-region`, case-insensitive `get <value>`)
- **`shared-infrastructure-settings`** (`shared-infrastructure`, `shared-infra`): tenant singleton (`get`, `update`, `backup`, `load`). `update` is a read-modify-write over the six writable fields only (`infrastructure_subnet`, `infrastructure_subnet_ipv6`, `infra_bgp_as`, `egress_ip_notification_url`, `connector-connector-blocks`, `connector-application-blocks`); read-only fields and the `api_key` are never sent back. The `api_key` is redacted as `[REDACTED]` in every format. `--clear-infrastructure-subnet-ipv6` and `--clear-egress-ip-notification-url` send `null`; `--clear-connector-blocks` and `--clear-application-blocks` send `[]`; each block list holds at most 100 CIDRs. The request is checked against the SDK model before anything else, so an invalid `--set`/`--file` value exits `2` under `--dry-run` too. `--dry-run` prints `{dryRun, resource, changed, request}` without writing. An update that changes nothing sends no `PUT`: it prints the current settings and the note `Shared infrastructure settings already match; nothing was sent`. The `PUT` is not retried. Credentials embedded in a URL (`https://user:pass@host`) print as `https://[REDACTED]@host`. `backup` writes the six writable fields as one YAML (default) or JSON object (`--file`, refusing an existing file without `--force`); it never writes `api_key` or a read-only field, and keeps `egress_ip_notification_url` as read because a restore needs it. `load --file` applies a backup's writable fields with the same read-modify-write: one `PUT` when they differ from the live settings, none when they match. Read-only keys in the file are named on stderr and dropped. `load --dry-run` reads the live settings and prints the drift as `{dryRun, resource, changed, request}`.

```sh
airs strata deployment locations list --continent "North America" --output table
printf '%s\n' "$BGP_SECRET" | airs strata deployment remote-networks create --folder "Remote Networks" --name branch-nyc --region us-east-1 --ipsec-tunnel tun-nyc --spn-name us-east-spn --subnets 10.10.0.0/16 --bgp enable=true,peer_as=65001 --bgp-secret-stdin
airs strata deployment service-connections create --name dc-primary --region us-west-1 --ipsec-tunnel tun-dc1 --subnets 172.16.0.0/16 --source-nat true
airs strata deployment bandwidth-allocations delete --name us-east-1 --spn-name us-east-spn-1,us-east-spn-2 --force
airs strata deployment bgp-routing update --routing-preference hot-potato-routing --accept-route-over-sc true
airs strata deployment internal-dns-servers create --name corp-dns --primary 10.0.0.53 --secondary 10.0.0.54 --domain-name corp.local
airs strata deployment shared-infrastructure-settings get --output json
airs strata deployment shared-infra update --add-connector-block 10.202.0.0/24 --infra-bgp-as 65535 --dry-run --output json
airs strata deployment shared-infra backup --file shared-infra.yaml
airs strata deployment shared-infra load --file shared-infra.yaml --dry-run --output json
```

### Mobile Agent / GlobalProtect (`airs strata mobile-agent`, aliases `mobile`, `gp`)

Manage all 13 Prisma Access Mobile Agent services (folder-scoped resources automatically target
`folder="Mobile Users"`):

- **`agent-profiles`** (`agent-profile`): name-addressed CRUD + `backup`/`load`, with 4-mode secret channels for `agent_ui.passcode` (`--passcode-*`) and `agent_ui.uninstall_password` (`--uninstall-password-*`)
- **`agent-versions`** (`agent-version`): read-only (`list`, case-insensitive `get <version>`)
- **`auth-settings`** (`authentication-settings`): name-addressed CRUD + `move` (`--destination top|bottom|before|after` and `--destination-rule <name>`) + `backup`/`load`. From 9.8.0 (`scm-sdk` 0.10.0) the service has no `id` routes: `get`, `update`, `delete` and `move` take the name, a UUID is looked up as a name, and `update` cannot rename: a different `name` in `--file`, `--set` or `--set-string` exits `2` before any request (create the new name and delete the old one instead). `delete` asks for confirmation unless `--force`; without a terminal and without `--force` it exits `2` before the tenant is read.
- **`enablement`** (`mobile-users-enable`): `get` (alias `status`) shows whether GlobalProtect Mobile Users is enabled; `enable` turns it on. There is no disable, so `enable` reads the status first, sends nothing when already enabled, prompts unless `--force` (exit 2 without `--force` when not on a terminal), and supports `--dry-run`. SASE host.
- **`locations`** (`mobile-users-locations`, `location`): `get` (alias `list`) shows the selected Mobile Users locations by region; `update` replaces regions (`--region`), adds or replaces them (`--add-region`), removes them (`--remove-region`), or edits single locations (`--add-location <region>:<location>`, `--remove-location <region>:<location>`), with `--dry-run`. `--clear-regions` deselects every region; any update that leaves no location selected asks for confirmation unless `--force` (without a terminal it exits 2). The request is checked against the SDK model before `--dry-run` and before that confirmation, so an invalid value exits `2` without a prompt. An update that changes nothing sends no `PUT`; a live entry without regions counts as an empty list. `backup` writes the one `{"region": [...]}` object; `load --file` replaces the regions with the file's `region` list in one `PUT` when they differ (none when they match), and `load --dry-run` prints `{dryRun, resource, changed, request}`. A `load` file that leaves no location selected gets the same gate as `--clear-regions` (`load --force`, or a confirmation). When the service answers several locations entries, `backup` and `load` exit `1`. SASE host.
- **Forwarding profiles & objects**: `forwarding-profiles`, `forwarding-destinations`, `forwarding-proxies`, `forwarding-source-apps`, `forwarding-user-locations` (ID+name CRUD + RMW list edits + `backup`/`load`)
- **`global-settings`**: singleton (`get`, `update`)
- **`infrastructure-settings`**: name-addressed CRUD (`list --name <name>`, `backup --name <name>`)
- **`tunnel-profiles`**: name-addressed CRUD + RMW split-tunneling + `backup`/`load`

```sh
airs strata mobile-agent agent-versions list --output table
airs strata mobile-agent auth-settings create --name corp-sso --authentication-profile okta-auth --os Any
airs strata mobile-agent auth-settings move corp-sso --destination before --destination-rule fallback-auth
airs strata mobile-agent global-settings update --agent-version 6.3.0
airs strata mobile-agent locations update --add-location americas:us-central-1 --dry-run --output json
airs strata mobile-agent locations update --clear-regions --dry-run --output json
airs strata mobile-agent locations backup --file locations.yaml
airs strata mobile-agent locations load --file locations.yaml --dry-run --output json
airs strata mobile-agent enablement enable --dry-run --output json
airs strata mobile-agent tunnel-profiles create --name corp-tunnel --os Windows,Mac --access-route 10.0.0.0/8 --include-domain name=*.corp.local
```

### Network (`airs strata network`, alias `net`)

Manage all 30 Strata Cloud Manager Network services (all container-scoped via `--folder`,
`--snippet`, `--device`, or tenant `strataDefaultFolder`), with full ad-hoc flags, read-modify-write
updates, YAML/JSON `backup`/`load`, and 4-mode secrets with `--debug` JSONL redaction:

- **VPN, Zones, QoS, DNS & Policy Rules (11):** `ike-crypto-profiles`, `ike-gateways` (4-mode `--pre-shared-key-*`), `ipsec-crypto-profiles`, `ipsec-tunnels`, `zones` (`security-zones`), `zone-protection-profiles`, `qos-profiles`, `qos-rules` (optional `--position` on `list` + `move`), `dns-proxies`, `nat-rules` (`--position pre|post` rulebase), `pbf-rules`
- **Interfaces (9):** `aggregate-interfaces`, `dhcp-interfaces`, `ethernet-interfaces` (4-mode `--pppoe-password-*`), `interface-management-profiles`, `layer2-subinterfaces`, `layer3-subinterfaces`, `loopback-interfaces`, `tunnel-interfaces`, `vlan-interfaces`
- **Routing & BGP/OSPF (10):** `logical-routers`, `bgp-address-family-profiles`, `bgp-auth-profiles` (4-mode `--secret-*`), `bgp-filtering-profiles`, `bgp-redistribution-profiles`, `bgp-route-maps`, `bgp-route-map-redistributions`, `ospf-auth-profiles` (4-mode `--password-*` & `--md5-key-*`), `route-access-lists`, `route-prefix-lists`

```sh
printf '%s\n' "$IKE_PSK" | airs strata network ike-gateways create --folder Texas --name gw-branch --peer-ip 203.0.113.10 --ikev2-crypto-profile ike-aes256 --pre-shared-key-stdin
airs strata network zones create --folder Texas --name trust --layer3 ethernet1/1
airs strata network ethernet-interfaces create --folder Texas --name ethernet1/1 --mode layer3 --ip 10.1.1.1/24 --management-profile mgmt-https
airs strata network logical-routers create --folder Texas --name lr-main --routing-stack advanced --default-vrf-interface ethernet1/1,loopback.1 --bgp enable=true,router_id=10.255.0.1,local_as=65001
airs strata network qos-rules move voice-priority --folder Texas --position pre --destination top
airs strata network nat-rules create --folder Texas --position pre --name outbound-nat --from trust --to untrust --source 10.0.0.0/8 --destination any --source-translation-type dynamic-ip-and-port --source-interface ethernet1/1
```

### Multi-step deployment workflow (`airs workflows strata-deploy`)

Load a directory (`--dir`) and/or explicit resource files (`--file <resource>=<path>`) across 63
Strata Cloud Manager resource types in deterministic dependency order (Objects → Identity → Prisma
Access → Network → Security), with optional candidate push (`--commit`) and job wait (`--wait`).
`--dry-run` validates every YAML/JSON payload locally against the exact `scm-sdk` schema with zero
HTTP requests, and partial failures emit structured receipts with actionable `resumeCommands`:

```sh
airs workflows strata-deploy --dir ./strata-bundle --folder Texas --commit --wait --dry-run --output json
scm workflows strata-deploy --dir ./strata-bundle --folder Texas --on-conflict update --commit --description "Deploy branch bundle" --wait
```

The Prisma Access tier loads right after `auth-profiles`, in this order:

| File key (aliases) | File shape | Load |
| --- | --- | --- |
| `shared-infrastructure-settings` (`shared-infrastructure`, `shared-infra`) | One object, bare or under `shared_infrastructure_settings` | Read-modify-write of the six writable fields, as `load`. No `PUT` when nothing differs. |
| `auth-settings` (`authentication-settings`) | A list under `auth_settings` | Name-addressed in `folder="Mobile Users"`. `--on-conflict` applies. |
| `mobile-users-locations` (`locations`) | One `{"region": [...]}` object, bare or under `mobile_users_locations` | Replaces the regions, as `load`. No `PUT` when they match. |

These keys ignore `--folder`/`--snippet`/`--device`, so a bundle holding only them needs no
container. A bundle that mixes them with folder-scoped keys keeps the container rules for those
keys. `--on-conflict` applies to `auth-settings` only. A `mobile-users-locations` file that
leaves no location selected exits `2`, because a bundle cannot ask for confirmation: use
`airs strata mobile-agent locations load` for that.

Before any write, a live run that deploys `auth-settings` or `mobile-users-locations` reads the
Mobile Users enablement status. If Mobile Users is not enabled, it exits `1` without writing
anything and names `airs strata mobile-agent enablement enable`. It never enables Mobile Users
itself, because enabling cannot be undone. An offline `--dry-run` notes this check in the receipt
(`mobile_users_enablement`) and makes no request.

With `--commit`, the tier adds folders to the commit: `Mobile Users` for `auth-settings` and
`mobile-users-locations`, and the folder the live shared infrastructure settings report (a
read-only field). These join the `--folder` folder without duplicates. An explicit
`--commit-folder` still replaces the derived list. If no folder can be derived, the run exits `2`
before any write and asks for `--commit-folder`. A failed run's `resumeCommands` start at the
failed key and pass the derived folders as `--commit-folder`. Every recovery command names the run's
tenant (`airs --tenant <name> …`), so it reaches that tenant even after `airs tenant switch`.
It also keeps `--position`, `--description`, `--admin`, `--wait` and the timeouts of the failed run.
When Strata refuses the push, every resource is already written, so the resume command is
`airs --tenant <name> strata commit` with the same folders and description, the `--admin` values you
passed, and with `--wait` any non-default `--timeout`/`--poll-interval`, each word quoted for a POSIX
shell. When the push was accepted but the wait failed, `commitJobId` holds the job and the resume
command is `airs --tenant <name> strata jobs wait <job-id>`. When the outcome of the push is unknown,
it is `airs --tenant <name> strata jobs list`:

```sh
airs workflows strata-deploy --dir ./prisma-access --commit --wait --output json
airs workflows strata-deploy --file shared-infra=shared-infra.yaml --file locations=locations.yaml --dry-run --output json
# resume printed when Strata refused the push (tenant prod):
airs --tenant prod strata commit --folder Shared --folder 'Mobile Users' --description 'Deploy Prisma Access' --wait
```

### Prisma Access ZTNA Connector (`airs strata ztna`)

Manage Prisma Access ZTNA Connector v2.0 (`/sse/connector/v2.0/api`) across all 8 subclients
(61 operations): `tenant` (`license`, `status`, `start-onboarding`, `start-offboarding`),
`connector-groups` (CRUD + `filters` + `connectors`/`applications`/`subnets`/`wildcards` +
`scheduled-upgrade`), `connectors` (CRUD + `filters` + `quiesce` + `scheduled-upgrade` + `pcaps` +
`tech-support`), `connector-images`, `applications`, `subnets`, `wildcards`, and
`discovered-applications`. Pass `--region <region>` to override `x-panw-region`. `token_secret` and
`token_active` are automatically redacted from output; `pcaps download` and `tech-support download`
write bounded raw bytes atomically to a new `--output-file`.

```sh
airs strata ztna tenant status --output json
airs strata ztna connector-groups list --output table
airs strata ztna connectors list --output table
airs strata ztna connectors pcaps download <oid> <id> --output-file ./capture.pcap
airs strata ztna applications create --name intranet --group <group-oid> --fqdn intranet.local --tcp-port 443
airs strata ztna discovered-applications list --output table
```

### Prisma Access ADEM Telemetry (`airs strata adem`)

Query all 13 read-only Autonomous Digital Experience Management (ADEM) Telemetry v2 endpoints
(`/adem/telemetry/v2`): `agent-properties`, `agent-metric`, `agent-score`, `application-metric`,
`application-score`, `internet-metric`, `nav-traffic`, `route-hops`, `rum-metric`, `rum-score`,
`zoom-participant`, `zoom-participant-score`, and `zoom-qos`. Supports `--sub-tenant <tsg-id>`
(`Prisma-SubTenant`), `--request-id <id>` (`Prisma-Client-RequestId`), `--timerange`, `--start`,
`--end`, `--endpoint-type`, `--response-type`, `--filter`, `--include`, `--group`, and `--pagination`.

```sh
airs strata adem agent-properties --timerange last_7_days --output json
airs strata adem agent-score --endpoint-type muAgent --response-type summary --output json
airs strata adem application-metric --timerange last_24_hours --sub-tenant 2000000001 --request-id trace-1 --output json
airs strata adem zoom-qos --timerange last_24_hours --output json
```
