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

## IAM Scopes

```sh
airs scopes list
airs scopes get ws_production_bx7qw0 --output json
airs scopes create --name ws_production_bx7qw0
airs scopes bind ws_production_bx7qw0 --workspace ws-produc-985697
airs scopes delete ws_production_bx7qw0 --force
```

## Every flag

Every command and flag is in the command reference for
[`airs workspaces`](../reference/commands/workspaces.md) and
[`airs scopes`](../reference/commands/scopes.md).
