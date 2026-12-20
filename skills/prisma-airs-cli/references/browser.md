# Prisma Access Browser (`airs browser` / `scm browser`)

Top-level `airs browser` (aliases `prisma-browser`, `seb`; also callable via `scm browser`)
targets `/seb-api/v1/*` on `strataEndpoint` (default `https://api.sase.paloaltonetworks.com`)
using existing `mgmt*` OAuth2 credentials or `strataBearerToken`.

## Subcommand families

| Group (aliases) | Operations | Preview header (auto-sent) |
|---|---|---|
| `users` (`user`) | `list`, `get`, `suspend`, `resume`, `force-reauth` | — |
| `user-groups` (`user-group`) | `list`, `get`, `create`, `update`, `delete`, `members` | `user-group-members` (`members`) |
| `devices` (`device`) | `list`, `get`, `suspend`, `resume`, `force-reauth`, `archive`, `restore`, `delete` | — |
| `device-groups` (`device-group`) | `list`, `get`, `create`, `update`, `patch`, `delete` | — |
| `applications` (`apps`) | `list` (`--by-type`), `get`, `create`, `patch`, `delete`, `bulk-create`, `bulk-delete`, `categories`, `plugins list\|get\|create\|update\|delete` | — |
| `application-groups` (`app-groups`) | `list`, `get`, `create`, `patch`, `delete` | — |
| `application-tags` (`app-tags`) | `list`, `get`, `create`, `update`, `delete`, `bulk-update` | `application-tags` (all ops) |
| `assets` (`asset`) | `upload-background-image`, `upload-browser-icon`, `upload-company-logo`, `upload-eula`, `upload-pac-file`, `upload-web-app-icon` | `eula-upload` (`upload-eula`) |
| `user-requests` (`requests`) | `list`, `get`, `action` (`approve`\|`decline`), `revoke` | — |
| `evidences` (`evidence`) | `recordings list\|download`, `screenshots list\|download` | `evidences` (all ops) |
| `integrations` (`integration`) | `cloud-storage list\|get\|create\|update\|delete`, `idp-application-sync list\|get` | — |
| `config` (`configuration`) | `pending-changes`, `publish`, `partial-publish`, `discard`, `export-terraform` | `partial-publish`, `discard-draft` |
| `policy` (`policies`) | 4 planes: `access-and-data` (`access`), `customization`, `security`, `sign-in` (`signin`); each supports `overview`, `positions replace\|patch`, `rules create\|get\|patch\|delete`, `sections create\|get\|update\|patch\|delete [--delete-rules true\|false]` | — (none) |

## Agent caveats

1. **Asset uploads surface normalized `assetId`.** Each `/assets/*` endpoint returns a distinct JSON
   key (`backgroundImageId`, `browserIconId`, `companyLogoId`, `eulaId`, `pacFileId`,
   `webAppIconId`). The CLI surfaces `assetId` alongside the raw fields.
2. **Evidence downloads return JSON status/URL, not raw binary.** `evidences recordings download`
   and `evidences screenshots download` return `{evidenceType, jobStatus, downloadUrl, expiresAt}`.
3. **Never pass cloud-storage secrets in argv.** Use `--client-secret-stdin` for
   `microsoft.clientSecret` or `--service-account-key-file <path>` for `google.serviceAccountKey`.
   All secret keys are registered before dispatch and defensively redacted in outputs and `--debug`.
4. **Confirm mutations & destructive operations.** `delete`, `archive`, `bulk-delete`,
   `config publish`, `config partial-publish`, and `config discard` require `--force` in
   non-interactive runs; always confirm with the user first.
5. **Terraform export supports stdout and atomic `--output-file`.**
   `airs browser config export-terraform --resource-type pb_user_group --output-file ./imports.tf`
   writes HCL atomically without clobbering existing files.
6. **Policy rules use `patch` only (no `PUT`); sections support both `update` (`PUT`) and `patch`.**
   `policy <plane> sections delete <id>` accepts optional `--delete-rules true|false` (always confirm
   with the user before setting `--delete-rules true` or passing `--force`). None of the 48 policy
   endpoints use preview headers.
