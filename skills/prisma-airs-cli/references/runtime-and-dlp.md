# Runtime Security, Enterprise DLP & Optional MCP

## 1. Prompt scanning (`airs runtime scan`, `bulk-scan`, `resume-poll`)

Uses the **runtime scan credential plane** (`airsApiKey` / `airsApiToken`, or named
`--scanner <name>`). Always scan by **profile name**, never by UUID, so scans resolve to
the latest profile revision.

```bash
# Single prompt scan (always put flags before `--`)
airs runtime scan --profile "My Profile" --output json -- "prompt text"
airs runtime scan --profile "My Profile" --response "model reply" --output json -- "prompt text"
airs runtime scan --scanner app-prod --profile "My Profile" --output json -- "prompt text"

# Async bulk scan (.csv with `prompt` column, or .txt one prompt per line)
airs runtime bulk-scan --profile "My Profile" --file prompts.csv --output-file results.csv --output json
airs runtime bulk-scan --profile "My Profile" --file prompts.txt --batch-size 25 --session-id s-1 --output json

# Resume interrupted bulk scan polling
airs runtime resume-poll <checkpointFile> --output-file results.csv --output json
```

> **Fail closed:** Never treat unknown, failed, or timed-out scan results as `allow`.

## 2. Security profiles (`airs runtime profiles`)

```bash
airs runtime profiles list --output json
airs runtime profiles get "<name-or-uuid>" --output json

# Create a profile
airs runtime profiles create \
  --name "Strict Guard" \
  --prompt-injection block \
  --toxic-content "high:block, moderate:alert" \
  --malicious-code block \
  --agent-security block \
  --output json

# Read-modify-write update (only specified flags change)
airs runtime profiles update "Strict Guard" --agent-security alert --output json

# Backup, restore & revision cleanup
airs runtime profiles backup --all --output-file profiles-backup.json --output json
airs runtime profiles restore profiles-backup.json --output json
airs runtime profiles cleanup --force
airs runtime profiles delete "<name-or-uuid>" --force
```

## 3. Custom topics (`airs runtime topics`)

```bash
airs runtime topics list --output json
airs runtime topics get "<name-or-uuid>" --output json

# Create (requires 2–5 example prompts)
airs runtime topics create \
  --name "Financial Advice" \
  --description "Requests for personal investment advice" \
  --examples "Should I buy TSLA stock?" "How should I invest my savings?" \
  --output json

# Assign to a profile (additive) and evaluate against a CSV prompt set
airs runtime topics apply --profile "Strict Guard" --name "Financial Advice" --intent block --output json
airs runtime topics sample > eval.csv
airs runtime topics eval --profile "Strict Guard" --prompts eval.csv --topic "Financial Advice" --output json

# Update, revert (detach + delete), or delete
airs runtime topics update <topicId> --description "Updated description" --output json
airs runtime topics revert --profile "Strict Guard" --name "Financial Advice" --force
airs runtime topics delete <topicId> --force
```

> Topics cannot be deleted while referenced by any profile revision; detach or use `revert` first.

## 4. Runtime tenant assets, logs & telemetry

```bash
# API keys (`--key-file` writes a new 0600 file; keys are never printed)
airs runtime api-keys list --output json
airs runtime api-keys create --config apikey.json --key-file ./new-key.txt --output json
airs runtime api-keys regenerate <apiKeyId> --interval 90 --unit days --output json
airs runtime api-keys delete <apiKeyName> --updated-by user@example.com --force

# Customer apps & deployment profiles
airs runtime customer-apps list --output json
airs runtime customer-apps get <appName> --output json
airs runtime deployment-profiles list --output json

# Scan logs, SCM dashboard, sessions & Signal Brief report
airs runtime scan-logs query --output json
airs runtime scan-logs results <scanId> --output json
airs runtime scan-logs reports <reportId> --output json
airs runtime dashboard applications --output json
airs runtime dashboard violations-trend --output json
airs runtime sessions list --output json
airs runtime sessions get <sessionId> --output json
airs runtime report --output json
```

## 5. Enterprise DLP (`airs runtime dlp`)

Requires management OAuth (`mgmt*`). All 14 subcommand families:

| Family | Operations & critical rules |
|--------|-----------------------------|
| `filtering-profiles` | `list`, `get`, `replace` only — API has no create, patch, or delete. |
| `patterns` | Full CRUD (`list`, `get`, `create`, `replace`, `patch`, `delete`). |
| `profiles` | `list`, `get`, `create`, `replace`, `patch` — no `DELETE` route exists in the DLP API. |
| `dictionaries` | Multipart file upload (`--file <keywords.txt>`) for `create` and `replace`, plus `list`, `get`, `patch`, `delete`. |
| `document-types` | Multipart upload for fingerprint/trainable classifiers (`list`, `get`, `create`, `replace`, `patch`, `delete`). |
| `peripherals` | Endpoint peripheral devices (`list`, `get`, `create`, `replace`, `delete`). |
| `ocr` | OCR enablement per target service (`get`, `update`). |
| `endpoint-policies` | Full CRUD (`list`, `get`, `create`, `replace`, `patch`, `delete`). |
| `edm-datasets` | Exact Data Matching datasets (`list`, `get`, `delete`). |
| `reports` | DLP scan reports (`get <reportId>`). |
| `incidents` | `/v4/api/incidents`: `query`, `results`, `get`, `export`, `update`. |
| `legacy-incidents` | Deprecated legacy incident routes — prefer `incidents`. |
| `backup` / `restore` | Back up custom dictionaries/patterns/profiles; restore staged `dictionaries -> patterns -> profiles`. |

```bash
# DLP common commands
airs runtime dlp patterns list --output json
airs runtime dlp patterns patch <id> --set description="Updated" --clear unused_field --output json
airs runtime dlp dictionaries create --name "Internal Terms" --category custom --region us --file terms.txt --output json
airs runtime dlp incidents query --time-range HOUR_24 --output json
airs runtime dlp incidents results <queryToken> --output json
airs runtime dlp backup --output-file dlp-backup.json --output json
airs runtime dlp restore dlp-backup.json --output json
```

> **DLP merge-patch rules:** `--set k=v` and `--clear key` are mutually exclusive with
> `--body-file`. Never pass `--set k=null` — use `--clear key` instead.

## 6. Optional runtime MCP service (`airs mcp` & `runtime history|jobs|receipts|schedules|sync`)

```bash
airs mcp connections list --output json
airs mcp status --output json
airs mcp login <connection>            # interactive PKCE loopback sign-in
airs mcp logout <connection>
airs runtime history status --mcp <connection> --output json
airs runtime jobs list --mcp <connection> --output json
airs runtime receipts upload <checkpointFile> --mcp <connection> --output json
airs runtime schedules list --mcp <connection> --output json
airs runtime sync --mcp <connection> --output json
```
