---
title: iam, tenancy and subscription
sidebar_position: 11
---

# `airs iam`, `airs tenancy` and `airs subscription`

Shared Palo Alto Networks Strata Cloud Manager platform services backed by `scm-sdk 0.10.0`:

- **`airs iam`**: Complete `/iam/v1/*` management (`service-accounts`, `users`, `roles`,
  `custom-roles`, `permissions`, `permission-sets`, `scopes`, `access-policies`) plus OAuth2
  principal inspection (`userinfo` against `/auth/v1/oauth2/userinfo`).
- **`airs tenancy`** (aliases `tsgs`, `tsg`): Tenant Service Groups (`/tenancy/v1/tenant_service_groups`)
  CRUD plus `ancestors` and `children` hierarchy queries.
- **`airs subscription`** (alias `subscriptions`): Provisioned application instances
  (`/subscription/v1/instances`) and claimed licenses (`/subscription/v1/licenses`).

All three command groups reuse existing tenant OAuth2 (`mgmt*`) or `strataBearerToken` credentials
with zero new tenant TOML keys.

## IAM (`airs iam`)

```sh
# Service accounts (client_secret is written exclusively to a new 0600 --secret-file)
airs iam service-accounts list --output table
airs iam service-accounts get <id> --output json
airs iam service-accounts create --name ci-deployer --contact-email ops@example.com --secret-file ./ci-deployer.secret --output json
airs iam service-accounts update <id> --description "CI automation" --output json
airs iam service-accounts reset <id> --secret-file ./ci-deployer-rotated.secret --force --output json
airs iam service-accounts delete <id> --force

# SSO user accounts
airs iam users verify alice@example.com --output json
airs iam users create --email alice@example.com --firstname Alice --lastname Example --output json

# Built-in roles, custom roles (read-modify-write update), permissions, permission sets
airs iam roles list --output table
airs iam roles get superuser --output json
airs iam custom-roles list --output json
airs iam custom-roles create --name audit_reader --description "Read-only IAM audit" --permission iam.role.list --output json
airs iam custom-roles update audit_reader --description "Updated audit description" --output json
airs iam custom-roles delete audit_reader --force
airs iam permissions list --service iam --resource role --action list --output table
airs iam permissions get iam.role.list --output json
airs iam permission-sets list --output table
airs iam permission-sets get iam_admin --output json

# Authenticated principal claims (OAuth userinfo)
airs iam userinfo --output json

# Scopes and access policies (same handlers as top-level `airs scopes`)
airs iam scopes list --output json
airs iam access-policies list --output json
```

## Tenancy (`airs tenancy`, aliases `tsgs`, `tsg`)

```sh
airs tenancy list --output table
airs tenancy list --hierarchy --output json
airs tenancy get 1234567890 --output json
airs tenancy create --display-name "Production Child TSG" --parent-id 1234567890 --support-contact ops@example.com --output json
airs tenancy update 1234567890 --display-name "Updated Child TSG" --output json
airs tenancy ancestors 1234567890 --sort asc --include-self --output json
airs tenancy children 1234567890 --hierarchy --include-self --output json
airs tenancy delete 1234567890 --force
```

## Subscription (`airs subscription`, alias `subscriptions`)

`airs subscription instances list` automatically redacts sensitive fields such as `auth_code` and
`extra.wildfire_api_key` before writing output in any format.

```sh
airs subscription instances list --output table
airs subscription instances list --with-children --output json
airs subscription instances create-free \
  --app-id strata_logging_service \
  --support-account-id 10001 \
  --support-account-name "Acme Corp" \
  --region americas \
  --accept-eula --output json
airs subscription instances onboard --file onboard-batch.json --output json
airs subscription licenses list --output table
airs subscription licenses list --license-id LIC-12345 --output json
```

## Every flag

Every command and flag is in the command reference for
[`airs iam`](../reference/commands/iam.md),
[`airs tenancy`](../reference/commands/tenancy.md), and
[`airs subscription`](../reference/commands/subscription.md).
