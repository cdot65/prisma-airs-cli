---
title: browser (Prisma Access Browser)
sidebar_position: 13
---

# `airs browser` (aliases `prisma-browser`, `seb`)

Manage Palo Alto Networks Prisma Access Browser (`/seb-api/v1/*`) through `scm-sdk 0.10.0`.
All commands reuse the active tenant's `mgmt*` OAuth2 credentials (or optional `strataBearerToken`)
and target `strataEndpoint` (default `https://api.sase.paloaltonetworks.com`).

## Core & Operations

- **`users`**: `list`, `get`, `suspend`, `resume`, `force-reauth`
- **`user-groups`**: `list`, `get`, `create`, `update`, `delete`, `members` (preview)
- **`devices`**: `list`, `get`, `suspend`, `resume`, `force-reauth`, `archive`, `restore`, `delete`
- **`device-groups`**: `list`, `get`, `create`, `update`, `patch`, `delete`
- **`applications`** (alias `apps`): `list` (or `--by-type <type>`), `get`, `create`, `patch`, `delete`,
  `bulk-create`, `bulk-delete`, `categories`, and `plugins list|get|create|update|delete`
- **`application-groups`** (alias `app-groups`): `list`, `get`, `create`, `patch`, `delete`
- **`application-tags`** (alias `app-tags`, preview): `list`, `get`, `create`, `update`, `delete`, `bulk-update`
- **`assets`**: multipart uploads for `upload-background-image`, `upload-browser-icon`,
  `upload-company-logo`, `upload-eula` (preview), `upload-pac-file`, and `upload-web-app-icon`
- **`user-requests`** (alias `requests`): `list`, `get`, `action` (`approve` / `decline`), `revoke`
- **`evidences`** (preview): `recordings list|download` and `screenshots list|download`
  (download returns JSON `jobStatus` and presigned `downloadUrl`)
- **`integrations`**: `cloud-storage list|get|create|update|delete` and
  `idp-application-sync list|get`
- **`config`** (alias `configuration`): `pending-changes`, `publish`, `partial-publish` (preview),
  `discard` (preview), and `export-terraform`
- **`policy`** (alias `policies`): all 4 policy planes (`access-and-data`, `customization`,
  `security`, `sign-in`), each providing 12 operations (`overview`, `positions replace|patch`,
  `rules create|get|patch|delete`, `sections create|get|update|patch|delete [--delete-rules true|false]`)
  for full 126/126 Prisma Access Browser API parity

## Examples

```sh
# Policy planes (access-and-data, customization, security, sign-in)
airs browser policy security overview --mode enforce --control dlp --output table
airs browser policy access-and-data rules get <rule-id> --config-version draft --output json
airs browser policy customization rules patch <rule-id> --description "Updated banner" --output json
airs browser policy sign-in sections delete <section-id> --delete-rules false --force --output json
airs browser policy security positions patch --set 'moves=[{"id":"r-1","position":0}]' --output json

# Users, groups, and devices
airs browser users list --email alice@example.com --output table
airs browser user-groups members <group-id> --output json
airs browser devices list --os-type macOS --output table
airs browser devices suspend --id dev-1 --id dev-2 --output json

# Applications, tags, and binary asset uploads
airs browser applications list --by-type custom --output table
airs browser applications create --type custom --name "Internal Portal" --set 'urls=["https://portal.internal"]' --output json
airs browser application-tags list --output table
airs browser assets upload-company-logo --file ./logo.png --output json

# Evidences and integrations (pass secrets via stdin or file, never argv)
airs browser evidences recordings download <session-id> --output json
printf '%s' "$MS_CLIENT_SECRET" | airs browser integrations cloud-storage create \
  --set-string microsoft.tenantId=00000000-0000-0000-0000-000000000001 \
  --client-secret-stdin --output json

# Draft configuration lifecycle and Terraform export
airs browser config pending-changes --output table
airs browser config partial-publish --entity-id <entity-id> --description "Targeted rollout" --force --output json
airs browser config export-terraform --resource-type pb_user_group --output-file ./imports.tf
```

## Security & Preview Notes

- **Secret hygiene:** `integrations cloud-storage create|update` accepts write-only provider
  credentials via `--client-secret-stdin` (`microsoft.clientSecret`) or
  `--service-account-key-file` (`google.serviceAccountKey`). Inbound secrets are registered
  before dispatch and defensively redacted in all responses and `--debug` logs.
- **Preview headers:** The CLI and SDK automatically send the required `x-prisma-browser-preview`
  header on preview endpoints (`user-groups members`, `application-tags`, `assets upload-eula`,
  `evidences`, `config partial-publish`, and `config discard`).
- **Destructive actions:** `delete`, `archive`, `bulk-delete`, `config publish`,
  `config partial-publish`, and `config discard` require interactive confirmation or `--force`.

See the generated [browser command reference](../reference/commands/browser.md) for every flag.
