# Set up a new Prisma Access tenant

Take an empty Prisma Access tenant (managed by Strata Cloud Manager) to a service connection, a
remote network and Mobile Users. Flags of single commands:
[strata-network-and-sase.md](strata-network-and-sase.md). Guide for people:
https://cdot65.github.io/prisma-airs-cli/getting-started/new-prisma-access-tenant

## Rules for this task

1. **Stop and ask before each change.** Show the exact command, its dry run if there is one, and
   what it affects. Wait for a yes to that command. A yes to the plan or to an earlier step does
   not count. "Change" means every `create`, `update`, `load`, `move`, `enable` and `commit`.
2. **Never invent a value.** Everything below named `acme`, every address, name, region and number
   is an example. Ask the user for the real ones, or read them from the tenant.
3. **Give `--tenant <name>` on every command**, and never switch the selected tenant.
4. **Go in order.** Start a step only when the check of the step before it passed.
5. **Never push twice.** If a wait fails, wait for the job that the error names (see Push).
   After `Outcome unknown` on any write, read the object before you repeat it.
6. **Keep keys out of the conversation.** The user makes the pre-shared key files. Do not open
   them, and never put a key on the command line.
7. **Say what is unproven.** Mobile Users `enablement` and `locations`, `shared-infra` and the
   Prisma Access part of `strata-deploy` are new in 9.8 and not yet tried on a real tenant, and
   neither is this procedure. Tell the user before you start.

Steps that need an extra warning when you ask:

| Step | Warning |
|---|---|
| Infrastructure subnet | Changing it later needs Palo Alto Networks and a maintenance window |
| Bandwidth allocation | Uses licensed bandwidth, at least 50 Mbps per compute location |
| `enablement enable` | Cannot be undone. The web interface offers IP Optimization at this point, which cannot be changed later and which `airs` cannot set |
| `commit` | Changes live traffic, has no dry run, and `--admin all` also pushes other people's pending changes |

## 0. Ask first

- Are the licenses active, and has the tenant been opened once in the web interface? `airs` can do
  neither activation nor the creation of the tenant's defaults.
- Infrastructure subnet (private, at least a /24) and private BGP AS (default 65534).
- For the data center and the branch: public address of the IPSec device, networks, location. For
  the data center also a host that answers ping.
- Bandwidth in Mbps, and whether remote networks are licensed per **compute location** or per
  **site**. `airs` has no command for per-site branches: with that license, still make the service
  connection in step 3, skip its bandwidth and remote network commands, ask the user to add the
  branch in the web interface, and go on with step 4.
- Mobile Users: address pool (at least a /23, about two addresses per device), DNS server, portal
  name, locations, and sign-in method (local, SAML or Cloud Identity Engine).

No range may overlap another one, `169.254.0.0/16` or `100.64.0.0/10`.

## 1. Read only

No approval needed. If the tenant is not registered, the user runs `airs tenant create` in their
own terminal, because it asks for the secret.

```bash
airs --tenant acme-sase doctor --output json
airs --tenant acme-sase subscription licenses list --output json
airs --tenant acme-sase strata setup folders list --output json
airs --tenant acme-sase strata deployment shared-infra get --output json
airs --tenant acme-sase strata deployment service-connections list --output json
airs --tenant acme-sase strata deployment bandwidth-allocations list --output json
airs --tenant acme-sase strata deployment remote-networks list --folder "Remote Networks" --output json
airs --tenant acme-sase strata mobile-agent enablement get --output json
airs --tenant acme-sase strata deployment locations list --output json
airs --tenant acme-sase strata jobs list --limit 20 --output json
```

`doctor` can fail on products that this task does not use; the management credentials and
`Strata API` must pass. Stop and report if the tenant is not empty, a license is missing, or the
folders `Prisma Access`, `Service Connections`, `Remote Networks` or `Mobile Users` do not exist.

From `locations list`, `region` goes to `--region`, and `aggregate_region` is the name for the
bandwidth allocation.

## 2. Shared infrastructure

```bash
airs --tenant acme-sase strata deployment shared-infra backup --file shared-infra-before.yaml
airs --tenant acme-sase strata deployment shared-infra update --infrastructure-subnet 172.16.55.0/24 --infra-bgp-as 65534 --dry-run --output json
# STOP: show `changed` and `request`, then ask
airs --tenant acme-sase strata deployment shared-infra update --infrastructure-subnet 172.16.55.0/24 --infra-bgp-as 65534 --output json
```

Check with `shared-infra get`. If internal names must resolve, ask, then use
`strata deployment internal-dns-servers create`.

## 3. Service connection, then remote network

`create` has no dry run. To preview one, put the object in a file and use `load --file <path>
--dry-run` of the same service.

Make the tunnel objects in this order, all in the folder of the connection. **STOP before each
one:**

```bash
airs --tenant acme-sase strata network ike-crypto-profiles create --folder "Service Connections" --name acme-dc-ike --encryption aes-256-cbc --hash sha256 --dh-group group14 --lifetime-hours 8 --output json
airs --tenant acme-sase strata network ipsec-crypto-profiles create --folder "Service Connections" --name acme-dc-ipsec --esp-encryption aes-256-gcm --esp-authentication sha256 --dh-group group14 --lifetime-hours 1 --output json
airs --tenant acme-sase strata network ike-gateways create --folder "Service Connections" --name acme-dc-gw --peer-ip 203.0.113.10 --ike-version ikev2 --ikev2-crypto-profile acme-dc-ike --pre-shared-key-file ./dc-psk.txt --output json
airs --tenant acme-sase strata network ipsec-tunnels create --folder "Service Connections" --name acme-dc-tunnel --ike-gateway acme-dc-gw --ipsec-crypto-profile acme-dc-ipsec --anti-replay true --monitor-enable true --monitor-destination-ip 10.10.0.10 --output json
airs --tenant acme-sase strata deployment service-connections create --name acme-dc --region us-west-1 --ipsec-tunnel acme-dc-tunnel --subnets 10.10.0.0/16 --output json
```

Check with `service-connections get acme-dc`, then [push](#push). Ask the user to copy the Service
Endpoint Address from the web interface to their device, and to confirm static routes into the tunnel
for the infrastructure subnet, the Mobile Users pool and the branch networks. If `shared-infra get`
shows a `tunnel_monitor_ip_address` outside the infrastructure subnet, it needs a route too. Only
then ask whether the tunnel is up; `airs` does not show the endpoint address or the tunnel state.

**Remote network** (licensed per compute location only). Bandwidth first, from a file:

```yaml
bandwidth_allocations:
  - name: us-southwest
    allocated_bandwidth: 50
```

```bash
airs --tenant acme-sase strata deployment bandwidth-allocations load --file bandwidth.yaml --dry-run --output json
# STOP: this uses licensed bandwidth; ask
airs --tenant acme-sase strata deployment bandwidth-allocations load --file bandwidth.yaml --output json
airs --tenant acme-sase strata deployment bandwidth-allocations get us-southwest --output json
```

Take `--spn-name` from `spn_name_list` in the last answer. If that is empty, push first. Then make
the same four tunnel objects with `--folder "Remote Networks"`, the branch address and another key
file. **STOP before each one**, and before:

```bash
airs --tenant acme-sase strata deployment remote-networks create --folder "Remote Networks" --name acme-branch --region us-west-1 --license-type FWAAS-AGGREGATE --spn-name us-southwest-example --ipsec-tunnel acme-branch-tunnel --subnets 10.20.0.0/24 --output json
```

Check with `remote-networks get acme-branch --folder "Remote Networks"`, then push. Have the user set
the Service Endpoint Address on the branch device, confirm static routes into the tunnel for the
infrastructure subnet, the Mobile Users pool and the data center networks, and then confirm the
tunnel.

## 4. Mobile Users

```bash
airs --tenant acme-sase strata mobile-agent enablement enable --dry-run --output json
```

**STOP.** Say that this cannot be undone, and ask whether the user wants to decide on IP
Optimization in the web interface instead. `enable` asks for confirmation, and without a terminal
it needs `--force`. Let the user run it, or add `--force` only after a clear yes to this command:

```bash
airs --tenant acme-sase strata mobile-agent enablement enable --force --output json
airs --tenant acme-sase strata mobile-agent enablement get --output json
```

**Sign-in.** Local users, certificates and the Cloud Identity Engine are set up in the web
interface. For local users use `--method local-database`. For SAML first make a
`strata identity saml-profiles create`, with the name of the imported certificate, and use
`--method saml-idp --server-profile <name>`. **STOP before each one:**

```bash
airs --tenant acme-sase strata identity auth-profiles create --folder "Mobile Users" --name acme-signin --method local-database --allow-list all --output json
airs --tenant acme-sase strata mobile-agent auth-settings create --name acme-signin-all --authentication-profile acme-signin --os Any --user-credential-or-client-cert-required false --output json
airs --tenant acme-sase strata mobile-agent auth-settings move acme-signin-all --destination top --output json
```

**Portal, DNS and address pool**, from a file. The name `worldwide` and the full portal name are
not confirmed. If the service refuses the file, ask the user to save these settings once in the web
interface.

```yaml
infrastructure_settings:
  - name: acme-mobile-users
    portal_hostname: { default_domain: { hostname: acme-sase.gpcloudservice.com } }
    dns_servers:
      - { name: worldwide, primary_public_dns: { dns_server: 192.0.2.53 } }
    ip_pools:
      - { name: worldwide, ip_pool: [10.60.0.0/16] }
```

```bash
airs --tenant acme-sase strata mobile-agent infrastructure-settings load --file mobile-infra.yaml --dry-run --output json
# STOP: ask
airs --tenant acme-sase strata mobile-agent infrastructure-settings load --file mobile-infra.yaml --output json
```

**Locations.** Use the spelling that `locations get` shows. If it is empty, ask the user to select
one location in the web interface first; do not guess.

```bash
airs --tenant acme-sase strata mobile-agent locations get --output json
airs --tenant acme-sase strata mobile-agent locations update --add-location americas:us-west-1 --dry-run --output json
# STOP: ask
airs --tenant acme-sase strata mobile-agent locations update --add-location americas:us-west-1 --output json
```

**Tunnel settings** are optional: by default all traffic goes to Prisma Access. For exceptions use
`strata mobile-agent tunnel-profiles create`.

**Security rule.** List the rules first, and take the profile group from an existing rule. A rule in
`Prisma Access` applies to all three connection types. Keep it as narrow as the user's need.
**STOP before the create:**

```bash
airs --tenant acme-sase strata security rules list --folder "Prisma Access" --position pre --output json
airs --tenant acme-sase strata security rules create --folder "Prisma Access" --position pre --name acme-users-to-dc --from trust --to trust --source 10.60.0.0/16,10.20.0.0/24 --destination 10.10.0.0/16 --source-user any --category any --application web-browsing,ssl --service application-default --action allow --log-end true --profile-group best-practice --output json
```

Then push. Setting up Mobile Users can take 15 minutes. The user tests with the GlobalProtect app.

## Push

Palo Alto Networks requires a push of everything, with the changes of all administrators, the first
time and when Mobile Users or remote networks are added. **STOP: list what will be pushed and ask.**

```bash
airs --tenant acme-sase strata commit --folder "Service Connections" --folder "Remote Networks" --folder "Mobile Users" --admin all --description "Prisma Access setup" --wait --timeout 1800 --output json
```

- Success needs `status_str` `FIN` **and** `result_str` `OK`. If the job failed, read it with
  `strata jobs get <job-id>` and report it; waiting again does not help.
- If the wait fails, the push still runs. Use the job ID from the error:
  `airs --tenant acme-sase strata jobs wait <job-id> --timeout 1800`.
- If the error says that it is unknown whether the push was accepted, look at `strata jobs list`
  and ask before you push again.
- If the first push is refused, for example because Mobile Users is still off, ask the user to make
  it in the web interface (**Push Config**, all administrators).
- Not confirmed: whether these folders also push the shared infrastructure settings. Ask the user to
  look in the web interface. If they are still pending, offer the same push with `--folder Shared`
  added.

## From files

When the steps have worked, `workflows strata-deploy` can load the same setup again. One run is one
folder, so use one directory per folder. The dry run sends nothing:

```bash
airs --tenant acme-sase workflows strata-deploy --dir ./service-connections --folder "Service Connections" --dry-run --output json
```

- Covered: encryption profiles, IKE gateways, tunnels, SAML profiles, authentication profiles,
  `auth-settings`, `mobile-users-locations`, `shared-infrastructure-settings` and security rules.
- Not covered, use their own `load`: service connections, bandwidth allocations, remote networks,
  internal DNS servers, Mobile Users infrastructure settings and tunnel profiles.
- It never turns on Mobile Users, and stops when a file needs it and it is off.
- It does not order entries. After the load, **STOP and ask**, then repeat `auth-settings move
  acme-signin-all --destination top`. List the security rules and check their order before the push.
- `ike-gateways.yaml` holds the real key. The user fills it in; do not read or print that file.
- Load every directory without `--commit`, then push once. **STOP before each load.**

## Only in the web interface

License activation, the first service account, the tenant's defaults, certificates (also device
certificates), local users, Cloud Identity Engine, IP Optimization, site-based remote networks,
Service Endpoint Addresses, tunnel state, and viewing or discarding pending changes. If one of these
is needed, tell the user what to do there and wait.
