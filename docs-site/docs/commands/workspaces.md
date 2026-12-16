---
title: workspaces and scopes
sidebar_position: 8
---

# `airs workspaces` and `airs scopes`

`airs workspaces` (alias `workspace`) and `airs scopes` (alias `scope`) manage Prisma AIRS
workspaces and IAM scopes as top-level resources shared across AIRS products (Runtime
Security, AI Gateway, Red Team, and Workspace Service).

The legacy paths `airs gateway workspaces` and `airs gateway scopes` remain available as
backwards-compatible aliases and emit a deprecation warning pointing to the top-level
commands.

## Workspaces

```sh
airs workspaces list
airs workspaces get <id-or-slug> --output json
airs workspaces create --name Production --scope-name ws_production_bx7qw0
airs workspaces update <id-or-slug> --description "Production workloads"
airs workspaces archive <id-or-slug> --force
airs workspaces users list <id-or-slug>
airs workspaces defaults set <id-or-slug> --file defaults.json --force
```

By default, `airs workspaces` talks to the AIRS Workspace Service (`/airs/workspace/v1`,
configurable via the tenant setting `workspaceServiceEndpoint`). Pass `--plane data` or
`--plane admin` when you explicitly need the legacy AI Gateway data-plane or admin-plane
workspace endpoints.

`airs workspaces create` performs the full 3-step workspace provisioning workflow:
1. Creates the IAM scope (`airs scopes`) so a workspace slug is assigned.
2. Creates the workspace bound to that slug.
3. Binds the IAM scope to the workspace and verifies the resulting record, rolling back the
   created IAM scope if workspace creation is rejected.

## IAM Scopes & Access Policies

```sh
airs scopes list
airs scopes get ws_production_bx7qw0 --output json
airs scopes create --name ws_production_bx7qw0
airs scopes bind ws_production_bx7qw0 --workspace 35fb1b16-e94a-48ce-861e-55eb136b6069
airs scopes unbind ws_production_bx7qw0 --workspace 35fb1b16-e94a-48ce-861e-55eb136b6069
airs scopes assign ws_production_bx7qw0 --principal alice@example.com --role superuser --output json
airs scopes assign ws_production_bx7qw0 --principal alice@example.com --role view_only_admin --output json
airs scopes delete ws_production_bx7qw0 --force
```

Manage full IAM access policies (`/iam/v1/access_policies`, alias `policies`) across scopes or
tenant roots:

```sh
airs scopes access-policies list --output json
airs scopes access-policies list --scope ws_production_bx7qw0 --output json
airs scopes access-policies list --principal alice@example.com --role view_only_admin --output json
airs scopes access-policies get <policy-id> --output json
airs scopes access-policies create --principal alice@example.com --role superuser --scope ws_production_bx7qw0 --output json
airs scopes access-policies create --principal alice@example.com --role view_only_admin --tenant-root --output json
airs scopes access-policies create --principal alice@example.com --role superuser --resource prn:<tsg>::::<scope> --output json
airs scopes access-policies delete <policy-id> --force
```

Common built-in SCM IAM role slugs include `superuser` (full admin) and `view_only_admin`
(read-only admin); custom role identifiers are also accepted verbatim.

## Guided 4-Step Bootstrap (`airs workflows workspace-bootstrap`)

To run all four onboarding steps in one declarative command — **IAM scope → Workspace Service
workspace → bind workspace to scope → assign the CLI service account (`mgmtClientId`) and any
additional users/service accounts** — use `airs workflows workspace-bootstrap` (alias
`workflow`):

```sh
# Preview every step offline without calling any API
airs workflows workspace-bootstrap --name Billing --description "Billing workloads" --dry-run

# Easy-button 4-step run (assigns the active tenant's mgmtClientId as superuser by default)
airs workflows workspace-bootstrap --name Billing --description "Billing workloads" \
  --assign alice@example.com:view_only_admin --output json

# Customize or toggle individual steps (--existing-scope, --workspace, --skip-bind, --no-assign-self, --self-role)
airs workflows workspace-bootstrap --workspace Billing --existing-scope --skip-bind \
  --self-role view_only_admin --assign bob@example.com:superuser --output json
```

Duplicate role assignments (`HTTP 409`) are recorded as `already_present` rather than failing
the workflow. If binding or a later assignment fails mid-flight, the structured receipt is
still emitted to stdout with the created resource IDs and exact `resumeCommands` to finish.

## Every flag

Every command and flag is in the command reference for
[`airs workspaces`](../reference/commands/workspaces.md),
[`airs scopes`](../reference/commands/scopes.md), and
[`airs workflows`](../reference/commands/workflows.md).
