# Strata Network, Interfaces & Prisma Access SASE (`airs strata` / `scm strata`)

This reference covers **Network & Interface Configurations (`airs strata network`, 30 services)**,
**Prisma Access SASE Deployment (`airs strata deployment`, 7 services)**, **GlobalProtect / Mobile
Agent (`airs strata mobile-agent`, 13 services)**, **ZTNA Connector v2.0 (`airs strata ztna`,
61 ops)**, and **ADEM Telemetry v2 (`airs strata adem`, 13 endpoints)**.

> For **Setup**, **Commit / Jobs / Live Device Queries**, **Objects (19)**, **Security Policy
> Rulebases & Profiles (12)**, **Identity (6)**, and **Incidents & Insights**, load
> [strata.md](strata.md).

## Guardrails

- **Container scoping:** All 30 `strata network` services require `--folder`, `--snippet`, or
  `--device` (or tenant `strataDefaultFolder`). SASE `deployment remote-networks` is container-scoped
  (typically `--folder "Remote Networks"`); `deployment service-connections` targets
  `"Service Connections"` automatically; `mobile-agent` folder-scoped services target
  `"Mobile Users"` automatically.
- **Secret channels:** Never pass secrets on argv in scripts — use `*-stdin` or `*-file` for
  IKE pre-shared keys (`--pre-shared-key-*`), Ethernet PPPoE (`--pppoe-password-*`), BGP auth
  (`--secret-*`), OSPF auth (`--password-*`, `--md5-key-*`), Remote Network/Service Connection
  BGP secrets (`--bgp-secret-*`, `--bgp-peer-secret-*`), and Mobile Agent passcodes
  (`--passcode-*`, `--uninstall-password-*`).
- **Confirm before writes & commits:** Prefer `list`/`get`/`backup` or `--dry-run` first, confirm
  with the user before mutating live interfaces/routing/SASE tunnels, and remember Strata config
  edits require `airs strata commit` to push candidate changes.

## 1. Interface Configuration (`airs strata network`, 9 interface services)

All 9 firewall/router interface types support `list`, `get`, `create`, `update`, `delete`,
`backup`, and `load` under `airs strata network` (alias `net`):

| Subcommand | Purpose & key flags |
|---|---|
| `ethernet-interfaces` | Physical L3/L2/tap interfaces (`--mode layer3\|layer2\|tap`, `--ip`, `--mtu`, `--management-profile`, `--vlan-tag`, `--link-speed`, `--link-duplex`, `--dhcp-client`, `--pppoe`, `--pppoe-password-file`, `--arp`, `--ipv6`) |
| `layer3-subinterfaces` | 802.1Q Layer 3 subinterfaces (`--parent-interface`, `--tag`, `--ip`, `--mtu`, `--management-profile`, `--dhcp-client`) |
| `layer2-subinterfaces` | 802.1Q Layer 2 subinterfaces (`--parent-interface`, `--vlan-tag`, `--comment`) |
| `vlan-interfaces` | SVI / VLAN interfaces (`--vlan-tag`, `--ip`, `--mtu`, `--management-profile`, `--arp`, `--dhcp-client`) |
| `loopback-interfaces` | Loopback interfaces for BGP router IDs / GlobalProtect portals (`--ip`, `--mtu`, `--management-profile`, `--ipv6-enabled`, `--ipv6-address`) |
| `tunnel-interfaces` | IPsec / GRE / SD-WAN tunnel endpoints (`--ip`, `--mtu`, `--management-profile`) |
| `aggregate-interfaces` | LACP / AE bundles (`--mode`, `--ip`, `--mtu`, `--management-profile`, LACP settings) |
| `dhcp-interfaces` | DHCP server & relay interface bindings |
| `interface-management-profiles` | Host management access controls (`--https`, `--ssh`, `--ping`, `--snmp`, `--response-pages`, `--permitted-ip`) |

```bash
# Interface management profile (restrict mgmt access to admin subnets)
airs strata network interface-management-profiles create --folder Texas --name mgmt-ping-ssh \
  --ping true --ssh true --https true --permitted-ip 10.0.0.0/8 --output json

# Layer 3 Ethernet interface with static IP, MTU, and management profile
airs strata network ethernet-interfaces create --folder Texas --name ethernet1/1 \
  --mode layer3 --ip 10.10.1.1/24 --mtu 1500 --management-profile mgmt-ping-ssh \
  --link-speed auto --link-duplex auto --output json

# 802.1Q Layer 3 subinterface on ethernet1/2
airs strata network layer3-subinterfaces create --folder Texas --name ethernet1/2.100 \
  --parent-interface ethernet1/2 --tag 100 --ip 10.100.0.1/24 --management-profile mgmt-ping-ssh --output json

# Loopback, tunnel, and VLAN interfaces
airs strata network loopback-interfaces create --folder Texas --name loopback.1 \
  --ip 10.255.0.1/32 --management-profile mgmt-ping-ssh --output json
airs strata network tunnel-interfaces create --folder Texas --name tunnel.10 \
  --ip 169.254.10.1/30 --mtu 1420 --output json
airs strata network vlan-interfaces create --folder Texas --name vlan.20 \
  --vlan-tag 20 --ip 10.20.0.1/24 --output json

# Inspect aggregate & DHCP interfaces
airs strata network aggregate-interfaces list --folder Texas --output json
airs strata network dhcp-interfaces list --folder Texas --output json
```

## 2. Zones, NAT, PBF, QoS, DNS Proxies & IPsec VPN (11 services)

| Area | Subcommands | Key capabilities |
|---|---|---|
| **Zones** | `zones` (`security-zones`), `zone-protection-profiles` | Bind interfaces to L2/L3/tap/tunnel zones; flood/reconnaissance protection |
| **NAT & PBF** | `nat-rules`, `pbf-rules` | `--position pre\|post`, dynamic-ip-and-port / static-ip / nat64 / nptv6, policy-based forwarding |
| **QoS & DNS** | `qos-profiles`, `qos-rules`, `dns-proxies` | Traffic shaping classes, ordered QoS rules with `move`, split DNS proxies |
| **VPN / IPsec** | `ike-crypto-profiles`, `ike-gateways`, `ipsec-crypto-profiles`, `ipsec-tunnels` | IKEv1/IKEv2 gateways (`--pre-shared-key-file`/`--pre-shared-key-stdin`), IPsec auto-key tunnels & proxy IDs |

```bash
# Security zones and zone protection
airs strata network zones create --folder Texas --name trust --layer3 ethernet1/1,ethernet1/2.100 --output json
airs strata network zone-protection-profiles list --folder Texas --output json

# NAT rules (pre/post rulebase) & PBF rules
airs strata network nat-rules list --folder Texas --position pre --output json
airs strata network nat-rules create --folder Texas --position pre --name outbound-pat \
  --nat-type ipv4 --from trust --to untrust --source 10.0.0.0/8 --destination any \
  --source-translation-type dynamic-ip-and-port --source-interface ethernet1/1 --output json
airs strata network pbf-rules list --folder Texas --output json

# QoS rules (with move) & DNS proxies
airs strata network qos-profiles list --folder Texas --output json
airs strata network qos-rules move voice-priority --folder Texas --position pre --destination top --output json
airs strata network dns-proxies list --folder Texas --output json

# IKE gateway & IPsec tunnel (pass PSK via file or stdin, never argv)
airs strata network ike-crypto-profiles list --folder Texas --output json
airs strata network ike-gateways create --folder Texas --name branch-ike \
  --peer-ip 198.51.100.10 --ike-version ikev2 --ikev2-crypto-profile default \
  --pre-shared-key-file ./ike-psk.secret --output json
airs strata network ipsec-tunnels create --folder Texas --name branch-tunnel \
  --ike-gateway branch-ike --ipsec-crypto-profile default \
  --proxy-id name=corp,local=10.10.0.0/16,remote=10.20.0.0/16 --output json
```

## 3. Logical Routers & BGP / OSPF Routing Policies (10 services)

- **Routers:** `logical-routers` (classic or advanced routing stack, VRFs, ECMP, static routes, BGP, OSPF, RIP)
- **BGP profiles (6):** `bgp-address-family-profiles`, `bgp-auth-profiles` (`--secret-file`/`--secret-stdin`), `bgp-filtering-profiles`, `bgp-redistribution-profiles`, `bgp-route-maps`, `bgp-route-map-redistributions`
- **OSPF & Route Lists (3):** `ospf-auth-profiles` (`--password-file`, `--md5-key-file`), `route-access-lists`, `route-prefix-lists`

```bash
airs strata network logical-routers create --folder Texas --name lr-main \
  --routing-stack advanced --bgp enable=true,router_id=10.255.0.1,local_as=65001 --output json
airs strata network bgp-route-maps list --folder Texas --output json
airs strata network route-prefix-lists list --folder Texas --output json
airs strata network bgp-auth-profiles list --folder Texas --output json
airs strata network ospf-auth-profiles list --folder Texas --output json
```

## 4. Prisma Access SASE Deployment (`airs strata deployment`, alias `dep`, 7 services)

| Service | Scope & purpose |
|---|---|
| `remote-networks` | Dual-host SASE `/sse/config/v1/remote-networks` (`--folder "Remote Networks"`, `--region`, `--license-type`, `--spn-name`, `--ipsec-tunnel`, `--bgp-secret-file`) |
| `service-connections` | Fixed `folder="Service Connections"` corporate DC/cloud interconnect tunnels & BGP |
| `bandwidth-allocations` | Unscoped SPN bandwidth pools (`delete --name <region> --spn-name <spn>`) |
| `bgp-routing` | Tenant-wide SASE BGP routing singleton (`get`, `update`, `reset`) |
| `internal-dns-servers` | Split internal DNS resolution for Prisma Access users & branches |
| `locations` | Read-only Prisma Access compute regions & continents |
| `shared-infrastructure-settings` | Tenant singleton (`get`, `update`, `backup`, `load`; aliases `shared-infra`, `shared-infrastructure`). `update` sends only the six writable fields (subnets, `--infra-bgp-as`, egress URL, connector/application CIDR blocks, at most 100 each); `api_key` is always `[REDACTED]` and never in a backup; `--dry-run` shows `changed` and the `request` body, and an invalid value exits `2` even under `--dry-run`. An `update` or `load` that changes nothing sends no `PUT` |

```bash
airs strata deployment locations list --continent "North America" --output json
airs strata deployment remote-networks list --folder "Remote Networks" --output json
airs strata deployment remote-networks create --folder "Remote Networks" --name austin-branch \
  --region us-south --license-type FWAAS-AGGREGATE --spn-name us-south-spn-1 \
  --ipsec-tunnel branch-tunnel --output json
airs strata deployment service-connections list --output json
airs strata deployment bandwidth-allocations list --output json
airs strata deployment bandwidth-allocations delete --name us-east-1 --spn-name us-east-spn-1 --force --output json
airs strata deployment bgp-routing get --output json
airs strata deployment bgp-routing update --routing-preference hot-potato-routing --accept-route-over-sc true --output json
airs strata deployment internal-dns-servers create --name corp-dns --primary 10.0.0.53 --domain-name corp.local --output json
airs strata deployment shared-infrastructure-settings get --output json
airs strata deployment shared-infra update --add-application-block 10.211.0.0/24 --dry-run --output json
airs strata deployment shared-infra backup --file shared-infra.yaml
airs strata deployment shared-infra load --file shared-infra.yaml --dry-run --output json
```

## 5. GlobalProtect / Mobile Agent (`airs strata mobile-agent`, aliases `mobile`, `gp`, 13 services)

Folder-scoped services automatically target `folder="Mobile Users"`:
- **Profiles & Settings:** `agent-profiles` (name-addressed; 4-mode `--passcode-*`/`--uninstall-password-*`), `agent-versions` (read-only), `global-settings` (singleton), `infrastructure-settings` (name-addressed; `list --name <name>`), `tunnel-profiles` (name-addressed)
- **Authentication:** `auth-settings` (name-addressed only: no `id` routes, a UUID is looked up as a name, `update <name>` cannot rename and exits `2` on a different `name` in `--file`/`--set`; `delete` needs `--force` without a terminal; ordered with `move <name> --destination top|bottom|before|after [--destination-rule <name>]`)
- **Mobile Users (SASE host):** `locations` (`get`, `update` with `--region`/`--add-region`/`--remove-region`/`--add-location <region>:<location>`/`--remove-location`/`--clear-regions`, `--dry-run`; leaving no location selected needs confirmation or `--force`; `backup` and `load --file [--dry-run] [--force]`, which replaces the regions in one `PUT` only when they differ and gets the same no-location gate) and `enablement` (`get`; `enable` cannot be undone, sends nothing when already enabled, and needs confirmation or `--force`; preview with `--dry-run`)
- **Forwarding (5):** `forwarding-profiles`, `forwarding-destinations`, `forwarding-proxies`, `forwarding-source-apps`, `forwarding-user-locations`

```bash
airs strata mobile-agent agent-versions list --output json
airs strata mobile-agent agent-profiles list --output json
airs strata mobile-agent auth-settings move corp-sso --destination before --destination-rule fallback-auth --output json
airs strata mobile-agent global-settings update --agent-version 6.3.0 --output json
airs strata mobile-agent locations get --output json
airs strata mobile-agent locations update --add-location americas:us-central-1 --dry-run --output json
airs strata mobile-agent locations backup --file locations.yaml
airs strata mobile-agent enablement get --output json
airs strata mobile-agent infrastructure-settings list --name default-infra --output json
airs strata mobile-agent tunnel-profiles create --name corp-tunnel --os Windows,Mac --access-route 10.0.0.0/8 --output json
airs strata mobile-agent forwarding-profiles list --output json
```

## 6. Prisma Access ZTNA Connector v2.0 (`airs strata ztna`, 8 subclients / 61 ops)

All 8 subclients under `/sse/connector/v2.0/api`: `tenant` (`license`, `status`,
`start-onboarding`, `start-offboarding`), `connector-groups` (CRUD + `filters` + nested
`connectors`/`applications`/`subnets`/`wildcards` + `scheduled-upgrade`), `connectors` (CRUD +
`filters` + `quiesce` + `scheduled-upgrade` + `pcaps` + `tech-support`), `connector-images`,
`applications`, `subnets`, `wildcards`, and `discovered-applications`. Automatically redacts
`token_secret` and `token_active` (preserving `token_state`); pcap and tech-support downloads
write raw bounded bytes atomically to a new `--output-file`.

```bash
airs strata ztna tenant status --output json
airs strata ztna connector-groups list --output json
airs strata ztna connectors list --output json
airs strata ztna connectors quiesce set <oid> --mode QUIESCE --output json
airs strata ztna connectors pcaps create <oid> --interface tunnel --port 443 --protocol TCP --output json
airs strata ztna connectors pcaps download <oid> <pcap-id> --output-file ./capture.pcap --output json
airs strata ztna applications create --name intranet --group <oid> --fqdn intranet.local --tcp-port 443 --output json
airs strata ztna subnets list --output json
airs strata ztna wildcards list --output json
airs strata ztna discovered-applications list --output json
```

## 7. Prisma Access ADEM Telemetry v2 (`airs strata adem`, 13 read-only endpoints)

Query digital experience metrics and scores across `agent-properties`, `agent-metric`,
`agent-score`, `application-metric`, `application-score`, `internet-metric`, `nav-traffic`,
`route-hops`, `rum-metric`, `rum-score`, `zoom-participant`, `zoom-participant-score`, and
`zoom-qos` (optional `--tenant-id`, `--sub-tenant`, `--request-id` headers):

```bash
airs strata adem agent-properties --timerange last_7_days --output json
airs strata adem agent-score --endpoint-type muAgent --response-type summary --output json
airs strata adem application-metric --timerange last_24_hours --sub-tenant 2000000001 --output json
airs strata adem internet-metric --timerange last_24_hours --output json
airs strata adem zoom-qos --timerange last_24_hours --output json
```
