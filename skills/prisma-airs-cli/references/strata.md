# Strata Cloud Manager (`airs strata` / `scm strata`)

`airs strata` (alias `scm strata`) manages Palo Alto Networks Strata Cloud Manager setup,
operations, and configuration objects. It reuses the selected tenant's management OAuth
credentials (`mgmtClientId`, `mgmtClientSecret`, `mgmtTsgId`) or an optional `strataBearerToken`.
Optional tenant settings: `strataEndpoint`, `strataTokenEndpoint`, `strataRegion`,
`strataDefaultFolder`, `strataBearerToken`.

## Guardrails

- **Fail-closed container scoping:** Container-scoped commands require exactly one of `--folder`,
  `--snippet`, or `--device` (or tenant `strataDefaultFolder`). `applications` and
  `application-filters` accept only `--folder` or `--snippet` and reject `--device` locally
  (exit code `2`).
- **Confirm mutations & commits:** Confirm with the user before `create`, `update`, `delete`,
  `load`, `associate`, `disassociate`, or `strata commit` (candidate push affects live policies).
  Use `--dry-run` on `load` before applying bulk changes.
- **Secret channels:** For EDL (`--auth-password-*`), HTTP server profiles
  (`--server-password-*`), LDAP (`--bind-password-*`), RADIUS/TACACS+ (`--server-secret-*`),
  Remote Networks/Service Connections (`--bgp-secret-*`, `--bgp-peer-secret-*`), Mobile Agent
  profiles (`--passcode-*`, `--uninstall-password-*`), IKE gateways (`--pre-shared-key-*`),
  Ethernet PPPoE (`--pppoe-password-*`), BGP auth (`--secret-*`), and OSPF auth (`--password-*`,
  `--md5-key-*`), never pass secrets on the command line in scripts — use `*-stdin` or `*-file`.

## Setup (`airs strata setup`)

```bash
airs strata setup devices list --output json
airs strata setup folders list --output json
airs strata setup folders create --name Texas --parent All --label us-south --output json
airs strata setup snippets associate dns-snip --folder Texas --output json
airs strata setup variables create --folder Texas --name '$dns_primary' --type ip-netmask --value 10.1.0.53 --output json
```

## Operations, commit & jobs (`airs strata commit`, `airs strata jobs`, `airs strata operations`)

```bash
airs strata commit --folder Texas --description "Deploy address changes" --wait --output json
airs strata jobs list --limit 20 --output json
airs strata jobs get 1042 --output json
airs strata jobs wait 1042 --timeout 300 --output json
airs strata operations local-config list --device 001234567890 --output json
airs strata operations local-config download --device 001234567890 --config-version 12 --output-file running.xml
airs strata operations device route-table --device 001234567890 --wait --output json
```

## Objects (`airs strata objects`, all 19 services)

Core network/tagging (`addresses`, `address-groups`, `services`, `service-groups`, `regions`,
`tags`, `schedules`), applications & lists (`applications`, `application-filters`,
`application-groups`, `dynamic-user-groups`, `external-dynamic-lists`), and profiles/HIP/quarantine
(`hip-objects`, `hip-profiles`, `http-profiles`, `syslog-profiles`, `log-forwarding-profiles`,
`auto-tag-actions`, `quarantined-devices`):

```bash
airs strata objects addresses list --folder Texas --output json
airs strata objects addresses create --folder Texas --name web-01 --ip-netmask 10.1.1.10/32 --tag prod,web --output json
airs strata objects addresses update web-01 --folder Texas --add-tag edge --remove-tag web --output json
airs strata objects address-groups create --folder Texas --name web-tier --member web-01,web-02 --output json
airs strata objects services create --folder Texas --name https-alt --protocol tcp --port 8443 --timeout 3600 --output json
airs strata objects syslog-profiles create --folder Texas --name soc-syslog --server name=s1,server=10.1.5.20,transport=TCP,port=514,format=BSD,facility=LOG_USER --output json
airs strata objects quarantined-devices list --output json
```

## Bulk YAML/JSON backup & load

```bash
airs strata objects addresses backup --folder Texas --file addresses.yaml
airs strata objects addresses load --folder Texas --file addresses.yaml --dry-run --on-conflict update --output json
```

## Security (`airs strata security`, all 12 services)

Ordered rulebases (`rules`, `decryption-rules`, `app-override-rules`, `auth-rules` — `--position pre|post`
default `pre`, plus `move --destination top|bottom|before|after [--destination-rule <name-or-id>]`)
and security profiles (`anti-spyware`, `decryption-profiles`, `dns-security`, `file-blocking`,
`url-access`, `url-categories`, `vulnerability-protection`, `wildfire-antivirus`):

```bash
airs strata security rules list --folder Texas --position pre --output json
airs strata security rules create --folder Texas --position pre --name allow-https --from trust --to untrust --source any --destination any --application ssl --service application-default --action allow --output json
airs strata security rules move allow-https --folder Texas --position pre --destination before --destination-rule deny-all --output json
airs strata security url-categories create --folder Texas --name blocked-domains --type url-list --entry bad.example.com --output json
airs strata security url-access update corp-url --folder Texas --add-block command-and-control --output json
```

## Identity (`airs strata identity`, all 6 services)

`auth-profiles`, `kerberos-profiles`, `ldap-profiles`, `radius-profiles`, `saml-profiles`,
`tacacs-profiles` (pass `--bind-password-stdin`/`--bind-password-file` or
`--server-secret-stdin`/`--server-secret-file` so secrets never enter argv or `--debug` logs):

```bash
airs strata identity ldap-profiles list --folder Texas --output json
airs strata identity radius-profiles create --folder Texas --name corp-radius --protocol CHAP --server name=rad1,ip_address=10.0.1.20,port=1812 --server-secret-file ./radius.secret --output json
airs strata identity auth-profiles create --folder Texas --name corp-auth --method ldap --server-profile corp-ldap --allow-list all --output json
```

## Incidents & Insights (`airs strata incidents`, `airs strata insights`)

Both accept `--region <region>` (`X-PANW-Region`) and automatically send `prisma-tenant`:

```bash
airs strata incidents search --region europe --severity Critical,High --status Raised --page-size 25 --output json
airs strata incidents get inc-9001 --region europe --output json
airs strata insights alerts list --severity Critical --start-time 7 --output json
airs strata insights alerts stats --time-range 30 --group-by severity --output json
airs strata insights alerts timeline --time-range 7 --interval day --all-statuses --output json
airs strata insights alerts query --resource prisma_sase_external_alerts_current --count 20 --output json
```

## Deployment (`airs strata deployment`, all 6 services)

`remote-networks` (dual-host SASE `/sse/config/v1/remote-networks`, `folder|snippet|device`),
`service-connections` (fixed `folder="Service Connections"`), `bandwidth-allocations` (unscoped,
query-addressed `delete --name <region> --spn-name <spn>`), `bgp-routing` (singleton `get|update|reset`),
`internal-dns-servers` (unscoped), and `locations` (read-only):

```bash
airs strata deployment locations list --continent "North America" --output json
airs strata deployment remote-networks list --folder "Remote Networks" --output json
airs strata deployment service-connections list --output json
airs strata deployment bandwidth-allocations delete --name us-east-1 --spn-name us-east-spn-1 --force --output json
airs strata deployment bgp-routing update --routing-preference hot-potato-routing --accept-route-over-sc true --output json
airs strata deployment internal-dns-servers create --name corp-dns --primary 10.0.0.53 --domain-name corp.local --output json
```

## Mobile Agent / GlobalProtect (`airs strata mobile-agent`, aliases `mobile`, `gp`, all 11 services)

Folder-scoped services automatically target `folder="Mobile Users"`: `agent-profiles` (name-addressed,
4-mode `--passcode-*`/`--uninstall-password-*`), `agent-versions` (read-only), `auth-settings`
(with `move --destination top|bottom|before|after [--destination-rule <name-or-id>]`),
`forwarding-profiles`, `forwarding-destinations`, `forwarding-proxies`, `forwarding-source-apps`,
`forwarding-user-locations`, `global-settings` (singleton), `infrastructure-settings` (name-addressed,
`list --name <name>`), and `tunnel-profiles` (name-addressed):

```bash
airs strata mobile-agent agent-versions list --output json
airs strata mobile-agent auth-settings move corp-sso --destination before --destination-rule fallback-auth --output json
airs strata mobile-agent global-settings update --agent-version 6.3.0 --output json
airs strata mobile-agent infrastructure-settings list --name default-infra --output json
airs strata mobile-agent tunnel-profiles create --name corp-tunnel --os Windows,Mac --access-route 10.0.0.0/8 --output json
```

## Network (`airs strata network`, alias `net`, all 30 services)

All 30 services are container-scoped (`--folder`/`--snippet`/`--device` or `strataDefaultFolder`):

- **VPN, Zones, QoS, DNS & Policy Rules (11):** `ike-crypto-profiles`, `ike-gateways` (`--pre-shared-key-*`), `ipsec-crypto-profiles`, `ipsec-tunnels`, `zones` (`security-zones`), `zone-protection-profiles`, `qos-profiles`, `qos-rules` (optional `--position` on `list` + `move`), `dns-proxies`, `nat-rules` (`--position pre|post`), `pbf-rules`
- **Interfaces (9):** `aggregate-interfaces`, `dhcp-interfaces`, `ethernet-interfaces` (`--pppoe-password-*`), `interface-management-profiles`, `layer2-subinterfaces`, `layer3-subinterfaces`, `loopback-interfaces`, `tunnel-interfaces`, `vlan-interfaces`
- **Routing & BGP/OSPF (10):** `logical-routers`, `bgp-address-family-profiles`, `bgp-auth-profiles` (`--secret-*`), `bgp-filtering-profiles`, `bgp-redistribution-profiles`, `bgp-route-maps`, `bgp-route-map-redistributions`, `ospf-auth-profiles` (`--password-*`, `--md5-key-*`), `route-access-lists`, `route-prefix-lists`

```bash
airs strata network zones create --folder Texas --name trust --layer3 ethernet1/1 --output json
airs strata network qos-rules move voice-priority --folder Texas --position pre --destination top --output json
airs strata network nat-rules list --folder Texas --position pre --output json
airs strata network logical-routers create --folder Texas --name lr-main --routing-stack advanced --bgp enable=true,router_id=10.255.0.1,local_as=65001 --output json
```

## Multi-step deploy workflow (`airs workflows strata-deploy`)

Loads a bundle directory (`--dir`) and/or `--file <resource>=<path>` across 60 Strata resource types
in deterministic dependency order, with optional `--commit` and `--wait`. Always run `--dry-run`
first (offline schema validation, zero HTTP calls) before applying live changes:

```bash
airs workflows strata-deploy --dir ./strata-bundle --folder Texas --commit --wait --dry-run --output json
airs workflows strata-deploy --dir ./strata-bundle --folder Texas --on-conflict update --commit --description "Deploy bundle" --wait --output json
```
