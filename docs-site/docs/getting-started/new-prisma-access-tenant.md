---
title: Set up a new Prisma Access tenant
sidebar_label: New Prisma Access tenant
sidebar_position: 5
---

# Set up a new Prisma Access tenant

This guide takes a new Prisma Access tenant, managed by Strata Cloud Manager, to a first
working setup with all three connection types: a **service connection** to your data center, a
**remote network** for a branch, and **Mobile Users** with GlobalProtect. It assumes that you
have never done this with `airs`.

:::warning Not yet tried on a real tenant
The Mobile Users `enablement` and `locations` commands, `shared-infrastructure-settings` and
the Prisma Access part of `strata-deploy` are new in 9.8. They are tested against a local test
server only. This guide as a whole has not been run on a real tenant either. It is based on the
CLI's own checks, Palo Alto Networks' API descriptions and the pages listed
[at the end](#sources). Try it on a tenant that carries no traffic, and read
[what is not confirmed](#what-is-not-confirmed) first.
:::

## Before you start

You need:

- An activated Prisma Access license for Mobile Users, remote networks and service
  connections. Activation happens in the web interface; the CLI cannot do it.
- A service account for the tenant (client ID and client secret) that may read and change its
  configuration. The first one is
  [made in the web interface](https://pan.dev/scm/docs/service-accounts/). The secret is shown
  only once.
- The TSG ID of the tenant.
- An IPSec device at the data center and at the branch, and someone who can configure it.
- `airs` 9.8.2 or later (`airs --version`).

Open the tenant in Strata Cloud Manager once before you start. Palo Alto Networks says that
some defaults, such as certificates, are
[normally created by the web interface](https://pan.dev/scm/api/config/sase/deployment/create-application-defaults/).
There is an API call for tenants that never use it, but `airs` has no command for that call.

### Plan the addresses

All ranges must be separate from each other and from every network you already use. Do not use
`169.254.0.0/16` or `100.64.0.0/10`: Prisma Access reserves them.

Every value in this table is invented. **Replace all of them** with your own.

| What | Value in this guide |
|---|---|
| Name for the tenant in `airs` | `acme-sase` |
| TSG ID and client ID | `1234567890`, `acme-client` |
| Infrastructure subnet, private, at least a /24 | `172.16.55.0/24` |
| Infrastructure BGP AS, a private AS number | `65534` (the Prisma Access default) |
| Data center: public address of the IPSec device, network, host that answers ping | `203.0.113.10`, `10.10.0.0/16`, `10.10.0.10` |
| Branch: public address of the IPSec device, network | `198.51.100.20`, `10.20.0.0/24` |
| Address pool for Mobile Users, at least a /23 | `10.60.0.0/16` |
| DNS server for public names | `192.0.2.53` |
| Portal name | `acme-sase.gpcloudservice.com` |
| Locations | `us-west-1`, compute location `us-southwest` |

:::danger Choose the infrastructure subnet carefully
Changing it later needs a request to Palo Alto Networks and a maintenance window. For Mobile
Users, plan about two addresses per device.
:::

### How changes work

- A `create`, `update` or `load` changes the **candidate** configuration. Traffic is not
  affected until you **push** it with `airs strata commit`.
- `airs` cannot show the pending changes or throw them away. Do that in the web interface, or
  delete the objects one by one before you push.
- `--dry-run` exists on `update` of the shared infrastructure settings and the Mobile Users
  locations, on `enablement enable`, on every `load` in this guide, and on
  `workflows strata-deploy`.
  It does **not** exist on `create` or `strata commit`. To preview a `create`, put the
  object in a file and use the `load --dry-run` of the same command, as steps 5 and 6 do.
- If a write ends with `Outcome unknown`, look with `list` or `get` before you repeat it.

## 1. Register the tenant

```sh
airs tenant create acme-sase --tsg-id 1234567890 --client-id acme-client
airs --tenant acme-sase tenant read
```

The first command asks for the client secret without showing it. Give `--tenant acme-sase` on
**every** command after this one, so that nothing can reach another tenant by accident.

## 2. Look before you change anything

These commands only read:

```sh
airs --tenant acme-sase doctor
airs --tenant acme-sase subscription licenses list
airs --tenant acme-sase subscription instances list
airs --tenant acme-sase strata setup folders list --output table
airs --tenant acme-sase strata deployment shared-infrastructure-settings get
airs --tenant acme-sase strata deployment service-connections list
airs --tenant acme-sase strata deployment bandwidth-allocations list
airs --tenant acme-sase strata deployment remote-networks list --folder "Remote Networks"
airs --tenant acme-sase strata mobile-agent enablement get
airs --tenant acme-sase strata deployment locations list --output table
airs --tenant acme-sase strata jobs list --limit 20 --output table
```

`doctor` also checks other products. For this guide, the management credentials and the
`Strata API` line must pass. Check that:

- the licenses are there and not expired;
- the tenant is really new: no service connections, no remote networks, Mobile Users off;
- the folders `Prisma Access`, `Service Connections`, `Remote Networks` and `Mobile Users`
  exist. If yours have other names, use those;
- your locations are in the list. Note `region` (for the service connection and the remote
  network) and `aggregate_region` (the compute location, for the bandwidth).

**Find out how your remote networks are licensed.** Palo Alto Networks
[describes two models](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-remote-networks/planning-checklist-for-remote-networks):
bandwidth per compute location (aggregate), or a site type per branch, which is usual for new
deployments from Prisma Access 6.0. Step 5 works for the **aggregate** model only. `airs` has no
command for site-based branches: add those in the web interface.

## 3. Shared infrastructure

Save the current settings, preview the change, then make it:

```sh
airs --tenant acme-sase strata deployment shared-infrastructure-settings backup --file shared-infra-before.yaml
airs --tenant acme-sase strata deployment shared-infrastructure-settings update --infrastructure-subnet 172.16.55.0/24 --infra-bgp-as 65534 --dry-run --output json
airs --tenant acme-sase strata deployment shared-infrastructure-settings update --infrastructure-subnet 172.16.55.0/24 --infra-bgp-as 65534
airs --tenant acme-sase strata deployment shared-infrastructure-settings get
```

The dry run prints the fields that would change (`changed`) and the exact request.

If Prisma Access must resolve names in your own domains, add your DNS servers. There is no dry
run on `create`:

```sh
airs --tenant acme-sase strata deployment internal-dns-servers create --name acme-dns --primary 10.10.0.53 --domain-name "*.corp.example.com"
```

## 4. Service connection to the data center

Mobile Users also need a service connection to reach the branches, even if you have no data
center.

Everything the tunnel uses goes in the folder `Service Connections`, in this order. First a
pre-shared key, in a file that only you can read:

```sh
(umask 077 && openssl rand -hex 24 > dc-psk.txt)
```

Then the encryption profiles, the IKE gateway (the other end of the tunnel) and the tunnel:

```sh
airs --tenant acme-sase strata network ike-crypto-profiles create --folder "Service Connections" --name acme-dc-ike --encryption aes-256-cbc --hash sha256 --dh-group group14 --lifetime-hours 8
airs --tenant acme-sase strata network ipsec-crypto-profiles create --folder "Service Connections" --name acme-dc-ipsec --esp-encryption aes-256-gcm --esp-authentication sha256 --dh-group group14 --lifetime-hours 1
airs --tenant acme-sase strata network ike-gateways create --folder "Service Connections" --name acme-dc-gw --peer-ip 203.0.113.10 --ike-version ikev2 --ikev2-crypto-profile acme-dc-ike --pre-shared-key-file dc-psk.txt
airs --tenant acme-sase strata network ipsec-tunnels create --folder "Service Connections" --name acme-dc-tunnel --ike-gateway acme-dc-gw --ipsec-crypto-profile acme-dc-ipsec --anti-replay true --monitor-enable true --monitor-destination-ip 10.10.0.10
```

The device at the data center must use the same algorithms, lifetimes and key. The monitored
host must answer ping from the whole infrastructure subnet. If the device has no fixed public
address, use `--peer-dynamic` instead of `--peer-ip`, with `--peer-id-type` and `--peer-id`.

Now the service connection. It always goes in the folder `Service Connections`, so it takes no
`--folder`:

```sh
airs --tenant acme-sase strata deployment service-connections create --name acme-dc --region us-west-1 --ipsec-tunnel acme-dc-tunnel --subnets 10.10.0.0/16
airs --tenant acme-sase strata deployment service-connections get acme-dc
```

This uses static routes. For dynamic routing add, for example,
`--bgp enable=true,peer_as=65010,peer_ip_address=192.0.2.1,local_ip_address=192.0.2.2` and
`--bgp-secret-file`.

### Push, and check the job {#push}

```sh
airs --tenant acme-sase strata commit --folder "Service Connections" --folder "Remote Networks" --folder "Mobile Users" --admin all --description "Prisma Access setup" --wait --timeout 1800
airs --tenant acme-sase strata jobs list --limit 5 --output table
```

- **Why all three folders and `--admin all`?** Palo Alto Networks
  [requires a full push with the changes of all administrators](https://docs.paloaltonetworks.com/strata-cloud-manager/navigation/configuration-scm/operations/push-config)
  the first time, and again when you onboard Mobile Users or remote networks. Use this same
  command in steps 5 and 6. `--admin all` also pushes changes that other people have waiting,
  so ask them first. Without `--admin`, only the changes of your service account are pushed.
- **Later pushes** can name just the folder you changed. A change in `Prisma Access` applies to
  all three folders below it, so push all three.
- **There is no dry run.** If this first push is refused, for example because Mobile Users is
  still off, make the first push in the web interface (**Push Config**, all administrators).
- **A finished job is not always a successful one.** `status_str` is `FIN` when it is finished;
  `result_str` must be `OK`. Read one job with `airs --tenant acme-sase strata jobs get 1042`,
  with your own job ID.
- **If the wait fails** (a timeout, a lost connection), the push still runs. The error names the
  job and suggests the command to go on waiting. Do not push again:

  ```sh
  airs --tenant acme-sase strata jobs wait 1042 --timeout 1800
  ```

  If the error says that it is unknown whether the push was accepted, look at
  `strata jobs list` first.

After the push, Prisma Access assigns a **Service Endpoint Address** to the connection. `airs`
does not show it: copy it from the web interface and set it as the peer address on your device.

### Routes on your device {#routes}

This guide uses static routes, so your device does not learn the way back to Prisma Access. Add a
static route **into the tunnel** for each of these networks:

| Network | Data center device | Branch device (step 5) |
|---|---|---|
| Infrastructure subnet, `172.16.55.0/24` | yes | yes |
| Address pool for Mobile Users, `10.60.0.0/16` | yes | yes |
| Data center, `10.10.0.0/16` | no | yes |
| Branch, `10.20.0.0/24` | yes | no |

Tunnel monitoring also needs a route to the **Tunnel Monitor IP Address**. If
`shared-infrastructure-settings get` shows a `tunnel_monitor_ip_address` outside the
infrastructure subnet, add a route for it too. Firewalls on the way must let these networks
through, and must let the infrastructure subnet ping the monitored host.

Then check in the web interface that the tunnel is up. Go on when it is.

## 5. Remote network for the branch

:::caution This uses licensed bandwidth
An allocation takes bandwidth from your license, at least 50 Mbps per compute location. All
branches in that compute location share it. Agree on the number first.
:::

Bandwidth first, because a remote network needs the termination node that the allocation
creates. Write `bandwidth.yaml`:

```yaml
bandwidth_allocations:
  - name: us-southwest        # aggregate_region from `locations list`
    allocated_bandwidth: 50   # Mbps
```

```sh
airs --tenant acme-sase strata deployment bandwidth-allocations load --file bandwidth.yaml --dry-run
airs --tenant acme-sase strata deployment bandwidth-allocations load --file bandwidth.yaml
airs --tenant acme-sase strata deployment bandwidth-allocations get us-southwest --output json
```

The last command shows `spn_name_list`. Use one of those names, not the invented
`us-southwest-example`, for `--spn-name` below. If the list is empty, push first and read it
again.

The tunnel is made as in step 4, but in the folder `Remote Networks`:

```sh
(umask 077 && openssl rand -hex 24 > branch-psk.txt)
airs --tenant acme-sase strata network ike-crypto-profiles create --folder "Remote Networks" --name acme-branch-ike --encryption aes-256-cbc --hash sha256 --dh-group group14 --lifetime-hours 8
airs --tenant acme-sase strata network ipsec-crypto-profiles create --folder "Remote Networks" --name acme-branch-ipsec --esp-encryption aes-256-gcm --esp-authentication sha256 --dh-group group14 --lifetime-hours 1
airs --tenant acme-sase strata network ike-gateways create --folder "Remote Networks" --name acme-branch-gw --peer-ip 198.51.100.20 --ike-version ikev2 --ikev2-crypto-profile acme-branch-ike --pre-shared-key-file branch-psk.txt
airs --tenant acme-sase strata network ipsec-tunnels create --folder "Remote Networks" --name acme-branch-tunnel --ike-gateway acme-branch-gw --ipsec-crypto-profile acme-branch-ipsec --anti-replay true
airs --tenant acme-sase strata deployment remote-networks create --folder "Remote Networks" --name acme-branch --region us-west-1 --license-type FWAAS-AGGREGATE --spn-name us-southwest-example --ipsec-tunnel acme-branch-tunnel --subnets 10.20.0.0/24
airs --tenant acme-sase strata deployment remote-networks get acme-branch --folder "Remote Networks"
```

[Push and check the job](#push), set the Service Endpoint Address and the
[static routes](#routes) on the branch device, and check in the web interface that the tunnel is
up.

## 6. Mobile Users

### Turn it on

:::danger This cannot be undone
Neither the CLI nor the API can turn Mobile Users off again. The web interface also
asks, the first time only, whether to use **IP Optimization**, and that choice cannot be changed
later. `airs` does not ask and cannot set it. If you want to choose, turn on GlobalProtect in the
web interface instead of with the command below.
:::

```sh
airs --tenant acme-sase strata mobile-agent enablement enable --dry-run
airs --tenant acme-sase strata mobile-agent enablement enable
airs --tenant acme-sase strata mobile-agent enablement get
```

The second command asks for confirmation. When Mobile Users is already on, it sends nothing.

### How users sign in

Make an authentication profile in the folder `Mobile Users`. Choose one:

- **Local users**, good for a first test. Add the users in the web interface; `airs` has no
  command for them.

  ```sh
  airs --tenant acme-sase strata identity auth-profiles create --folder "Mobile Users" --name acme-signin --method local-database --allow-list all
  ```

- **SAML** with your identity provider. First import the provider's certificate in the web
  interface (`airs` cannot import certificates), then use its name:

  ```sh
  airs --tenant acme-sase strata identity saml-profiles create --folder "Mobile Users" --name acme-idp --certificate acme-idp-cert --entity-id https://idp.example.com/entity --sso-url https://idp.example.com/sso --sso-bindings post --validate-idp-certificate true
  airs --tenant acme-sase strata identity auth-profiles create --folder "Mobile Users" --name acme-signin --method saml-idp --server-profile acme-idp --attribute-name-username username --allow-list all
  ```

- **Cloud Identity Engine**, which Palo Alto Networks recommends. Set it up in the web interface,
  and use the name of the profile you made there in the next command.

Then tell GlobalProtect to use the profile, before any other entry in the list:

```sh
airs --tenant acme-sase strata mobile-agent auth-settings list
airs --tenant acme-sase strata mobile-agent auth-settings create --name acme-signin-all --authentication-profile acme-signin --os Any --user-credential-or-client-cert-required false
airs --tenant acme-sase strata mobile-agent auth-settings move acme-signin-all --destination top
```

### Portal name, DNS and address pool

Write `mobile-infra.yaml`:

```yaml
infrastructure_settings:
  - name: acme-mobile-users
    portal_hostname:
      default_domain:
        hostname: acme-sase.gpcloudservice.com
    dns_servers:
      - name: worldwide
        primary_public_dns:
          dns_server: 192.0.2.53
    ip_pools:
      - name: worldwide
        ip_pool:
          - 10.60.0.0/16
```

```sh
airs --tenant acme-sase strata mobile-agent infrastructure-settings load --file mobile-infra.yaml --dry-run
airs --tenant acme-sase strata mobile-agent infrastructure-settings load --file mobile-infra.yaml
airs --tenant acme-sase strata mobile-agent infrastructure-settings list --name acme-mobile-users
```

The field names come from the API description, which does not explain the values. If Prisma
Access refuses this file, save the settings once in the web interface. Start with the default
domain; a portal name in your own domain needs a certificate and a DNS record.

### Locations

```sh
airs --tenant acme-sase strata mobile-agent locations get --output json
airs --tenant acme-sase strata mobile-agent locations update --add-location americas:us-west-1 --dry-run --output json
airs --tenant acme-sase strata mobile-agent locations update --add-location americas:us-west-1
```

A location is written `<region>:<location>`. Use the spelling that `locations get` shows. If it
shows nothing yet, select one location in the web interface and read it back. Every location
needs at least a /23 of the address pool.

### Tunnel settings (optional)

By default GlobalProtect sends all traffic to Prisma Access. Only make a tunnel profile if you
want an exception, such as this one for a domain that goes out directly:

```sh
airs --tenant acme-sase strata mobile-agent tunnel-profiles create --name acme-tunnel --os Windows,Mac --exclude-domain "name=*.updates.example.com"
```

`airs` cannot change the order of tunnel profiles.

### A security rule

Prisma Access comes with best practice rules for internet access. This rule also lets Mobile
Users and the branch use web applications in the data center. Prisma Access already has the
zones `trust` (your users and sites) and `untrust` (the internet). In the folder `Prisma Access`,
the rule applies to all three connection types:

```sh
airs --tenant acme-sase strata security rules list --folder "Prisma Access" --position pre --output json
airs --tenant acme-sase strata security rules create --folder "Prisma Access" --position pre --name acme-users-to-dc --from trust --to trust --source 10.60.0.0/16,10.20.0.0/24 --destination 10.10.0.0/16 --source-user any --category any --application web-browsing,ssl --service application-default --action allow --log-end true --profile-group best-practice
```

The name of the profile group must exist in your tenant: take it from `profile_setting` in the
rules that the first command lists. A new rule may land below a rule that blocks the same
traffic. List the rules again and, if needed, use `strata security rules move`.

### Push

[Push and check the job](#push) once more. Setting up the Mobile Users environment can take up to
15 minutes. Then install the GlobalProtect app on a test device, connect to the portal name and
sign in.

## 7. Check the result

```sh
airs --tenant acme-sase strata jobs list --limit 10 --output table
airs --tenant acme-sase strata deployment service-connections list --output table
airs --tenant acme-sase strata deployment remote-networks list --folder "Remote Networks" --output table
airs --tenant acme-sase strata mobile-agent enablement get
airs --tenant acme-sase strata mobile-agent locations get
airs --tenant acme-sase strata insights alerts list --start-time 1
```

These show the configuration, the jobs and the alerts. Whether a tunnel is up and which gateways
run is shown in the web interface. Finally, open a web page in the data center from the branch
and from the test device. Delete `dc-psk.txt` and `branch-psk.txt` when the devices have the
keys.

## The same setup from files

When the steps work, keep the configuration in files, so that you can review it and use it
again. `airs workflows strata-deploy` loads a directory in the right order. One run works on
**one** folder, so make one directory per folder:

```text
prisma-access/
  service-connections/  ike-crypto-profiles.yaml  ipsec-crypto-profiles.yaml  ike-gateways.yaml  ipsec-tunnels.yaml
  remote-networks/      the same four files
  mobile-users/         saml-profiles.yaml (SAML only)  auth-profiles.yaml  auth-settings.yaml  mobile-users-locations.yaml
  shared/               shared-infrastructure-settings.yaml  security-rules.yaml
```

The `backup` of each command writes a file in this form. For example:

```sh
mkdir -p prisma-access/service-connections prisma-access/remote-networks prisma-access/mobile-users prisma-access/shared
airs --tenant acme-sase strata network ipsec-tunnels backup --folder "Service Connections" --file prisma-access/service-connections/ipsec-tunnels.yaml
airs --tenant acme-sase strata mobile-agent locations backup --file prisma-access/mobile-users/mobile-users-locations.yaml
```

A backup can also hold objects that you did not make, so remove what is not yours. `ike-gateways.yaml` must hold the real key under `authentication.pre_shared_key.key`.
Keep that file readable only by you and out of version control.

Check every directory first. This dry run sends nothing and checks each file:

```sh
airs --tenant acme-sase workflows strata-deploy --dir prisma-access/shared --folder "Prisma Access" --dry-run
airs --tenant acme-sase workflows strata-deploy --dir prisma-access/service-connections --folder "Service Connections" --dry-run
airs --tenant acme-sase workflows strata-deploy --dir prisma-access/remote-networks --folder "Remote Networks" --dry-run
airs --tenant acme-sase workflows strata-deploy --dir prisma-access/mobile-users --folder "Mobile Users" --dry-run
```

Run the same commands without `--dry-run` to load the files. An object that already exists stops
the run unless you add `--on-conflict skip` or `--on-conflict update`.

`strata-deploy` does not cover everything. These have their own `load`, with `--dry-run`, and come
in this order:

| When | Command |
|---|---|
| After `shared/`, if you use your own DNS servers | `strata deployment internal-dns-servers load` |
| After `service-connections/` | `strata deployment service-connections load` |
| Before the remote network | `strata deployment bandwidth-allocations load` |
| After `remote-networks/` | `strata deployment remote-networks load --folder "Remote Networks"` |
| Before `mobile-users/` | `strata mobile-agent enablement enable` (no file; `strata-deploy` stops when Mobile Users is off) |
| After `mobile-users/` | `strata mobile-agent infrastructure-settings load`, `strata mobile-agent tunnel-profiles load` |

`strata-deploy` creates entries but does not put them in order. Before you push, move the sign-in
entry to the top again, and check the order of the security rules as in
[step 6](#a-security-rule):

```sh
airs --tenant acme-sase strata mobile-agent auth-settings move acme-signin-all --destination top
airs --tenant acme-sase strata security rules list --folder "Prisma Access" --position pre --output json
```

Then push once, with the command from [step 4](#push). `strata-deploy` can push too
(`--commit --wait`), but then each directory is a push of its own.

## What the CLI cannot do

Use the web interface to:

- activate licenses, and create the first service account;
- create the tenant's initial defaults;
- import or make certificates, for SAML, your own portal domain or device certificates;
- add local users, or set up the Cloud Identity Engine;
- choose IP Optimization;
- add site-based remote networks;
- see the Service Endpoint Address and the state of a tunnel;
- see, discard or roll back pending changes;
- turn Mobile Users off (not possible with the CLI or the API).

`airs` also does not configure your IPSec devices or install the GlobalProtect app.

## What is not confirmed

We could not confirm these points from public documentation, and have not tried them:

- whether a first push may name `Mobile Users` while Mobile Users is off, and whether the API
  accepts `all` for `--admin` as the web interface does;
- whether pushing the three folders also pushes the shared infrastructure settings.
  `strata-deploy --commit` adds the folder those settings report, normally `Shared`, but
  `Shared` is not in Palo Alto Networks'
  [list of folders to push](https://pan.dev/access/api/prisma-access-config/post-sse-config-v-1-config-versions-candidate-push/).
  If the web interface still shows them as not pushed, add `--folder Shared`;
- what IP Optimization is set to when Mobile Users is turned on through the API;
- the name `worldwide`, the settings name and the full portal name in `mobile-infra.yaml`;
- the region names for Mobile Users locations, such as `americas`;
- whether `region` or `value` from `locations list` is the right one where they differ;
- whether the termination node (`spn_name_list`) is there before the first push;
- what `--user-credential-or-client-cert-required` does exactly. The API requires a value
  but does not explain it.

If you learn the answer on a real tenant, please open an issue.

## Sources

Palo Alto Networks, read in December 2026:

- [Set Up Prisma Access](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-setup/set-up-prisma-access)
- [Configure the Prisma Access Service Infrastructure](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-setup/configure-the-prisma-access-service-infrastructure)
- [Plan a Service Connection](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-service-connections/plan-a-service-connection) and [Configure a Service Connection](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-service-connections/configure-a-service-connection)
- [Planning Checklist for Remote Networks](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-remote-networks/planning-checklist-for-remote-networks), [Allocate Remote Network Bandwidth](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-remote-networks/allocate-remote-network-bandwidth) and [Onboard a Remote Network](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-remote-networks/onboard-a-remote-network)
- [Site-based remote networks](https://docs.paloaltonetworks.com/prisma-access/activation-and-onboarding/onboard-prisma-access/onboard-a-site-based-remote-network)
- [Planning Checklist for GlobalProtect](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-mobile-users/mobile-users-globalprotect/planning-checklist-for-globalprotect-on-prisma-access), [Set Up GlobalProtect Mobile Users](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-mobile-users/mobile-users-globalprotect/set-up-globalprotect-mobile-users) and [Tunnel Settings](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-mobile-users/mobile-users-globalprotect/globalprotect-tunnel-settings)
- [Onboarding Workflow for GlobalProtect Deployments](https://docs.paloaltonetworks.com/prisma-access/activation-and-onboarding/onboard-prisma-access/onboarding-workflow-for-globalprotect-deployments) (sign-in methods)
- [Prisma Access Zones](https://docs.paloaltonetworks.com/prisma-access/administration/prisma-access-setup/prisma-access-zones)
- [Push Config](https://docs.paloaltonetworks.com/strata-cloud-manager/navigation/configuration-scm/operations/push-config)
- [Terraform provider examples](https://github.com/PaloAltoNetworks/terraform-provider-scm/tree/main/examples/resources) (folders, encryption profiles and termination nodes)

Every flag is in the [`airs strata`](../reference/commands/strata.md) reference.
