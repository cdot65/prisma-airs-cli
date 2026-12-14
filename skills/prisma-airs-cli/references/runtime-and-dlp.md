# Runtime Security, Enterprise DLP & Optional MCP

## 1. Prompt scanning (`airs runtime scan`, `bulk-scan`, `resume-poll`)

Uses the **runtime scan credential plane** (`airsApiKey` / `airsApiToken`, or named
`--scanner <name>`). Always scan by **profile name**, never by UUID, so scans resolve to
the latest profile revision.

> **Fail-closed warning:** `airs runtime scan` exits `0` for **both** `allow` and `block`
> (only `failed`/error exits `1`). For automated gating, use `scripts/airs-scan-gate.sh`
> (exits `0` only on explicit `allow`, `3` on `block`, `1` fail-closed) or strictly check
> `.action == "allow"` on `--output json`.

```bash
# Recommended fail-closed gate wrapper (rejects UUID profiles by default)
scripts/airs-scan-gate.sh --profile "My Profile" --prompt "prompt text" --output json
scripts/airs-scan-gate.sh --profile "My Profile" --prompt-file prompt.txt --fail-on-triggered

# Direct single prompt scan (always put flags before `--`)
airs runtime scan --profile "My Profile" --output json -- "prompt text"
airs runtime scan --profile "My Profile" --response "model reply" --output json -- "prompt text"
airs runtime scan --scanner app-prod --profile "My Profile" --output json -- "prompt text"

# Async bulk scan (.csv with `prompt` column, or .txt one prompt per line; max 16 MiB / 10,000 rows)
airs runtime bulk-scan --profile "My Profile" --file prompts.csv --output-file results.csv --output json
airs runtime bulk-scan --profile "My Profile" --file prompts.txt --batch-size 25 --session-id s-1 --output json

# Resume interrupted bulk scan polling (state files live in $XDG_STATE_HOME/airs-cli/bulk-scans/)
airs runtime resume-poll <checkpointFile> --output-file results-2.csv --output json
```

## 2. Workspace scoping & security profiles (`airs runtime profiles`)

Workspace-scoped AIRS management commands (`profiles`, `topics` except `eval`/`sample`,
`api-keys`, `customer-apps` except `consumption`, `exception-patterns create`, and live
`report` configuration reads) accept `--workspace <id>` (before or after the subcommand)
and default to `workspace_default` when omitted. Unscoped commands (`dashboard`,
`sessions`, `deployment-profiles`, `dlp`, `scan`, `bulk-scan`, `resume-poll`, `scan-logs`,
`customer-apps consumption`, `topics eval|sample`, MCP history, offline/MCP `report`)
reject `--workspace` with exit `2` and never send `x-workspace-id`.

Supports both **legacy** and **directional** (`--direction prompt|response|tool-call|tool-response`)
profiles. See [workflows.md](workflows.md#2-directional-security-profiles) for directional rules.

```bash
airs runtime profiles list --all --output json
airs runtime profiles list --workspace ws_example_abc123 --all --output json
airs runtime profiles get "<name-or-uuid>" --output json
airs runtime profiles get "<name-or-uuid>" --all-versions --output json

# Create a legacy profile
airs runtime profiles create \
  --name "Strict Guard" \
  --prompt-injection block \
  --toxic-content "high:block, moderate:alert" \
  --malicious-code block \
  --agent-security block \
  --output json

# Create a directional profile (requires at least one protection flag)
airs runtime profiles create --name "Directional Guard" --direction response \
  --toxic-content "high:block, moderate:allow" --no-enable-full-conversation-inspection \
  --output json

# Read-modify-write update (only specified flags change; directional edits need --direction)
airs runtime profiles update "Strict Guard" --agent-security alert --output json
airs runtime profiles update "Directional Guard" --direction response --no-mask-data-inline --output json

# Backup, dry-run restore, revision cleanup & delete
airs runtime profiles backup --all --output-file profiles-backup.json --output json
airs runtime profiles restore profiles-backup.json --dry-run --output json
airs runtime profiles restore profiles-backup.json --expect-tsg <tsg> --force --output json
airs runtime profiles cleanup --dry-run --output json
airs runtime profiles cleanup --force --updated-by secops@example.com --output json
airs runtime profiles delete "<name-or-uuid>" --force --updated-by secops@example.com
```

## 3. Custom topics (`airs runtime topics`)

```bash
airs runtime topics list --all --output json
airs runtime topics get "<name-or-uuid>" --output json

# Create (requires 2–5 example prompts; UTF-8 byte caps: name 100, desc 250, examples 250 each / 1000 total)
airs runtime topics create \
  --name "Financial Advice" \
  --description "Requests for personal investment advice" \
  --examples "Should I buy TSLA stock?" "How should I invest my savings?" \
  --output json

# Assign to a profile (pass --direction <dir> for directional profiles) & evaluate against CSV
airs runtime topics apply --profile "Strict Guard" --name "Financial Advice" --intent block --output json
airs runtime topics sample --output-file eval.csv
airs runtime topics eval --profile "Strict Guard" --prompts eval.csv --topic "Financial Advice" --output json

# Update, revert (detach + plain delete), or delete
airs runtime topics update <topicId> --config topic.json --output json
airs runtime topics revert --profile "Strict Guard" --name "Financial Advice" --force
airs runtime topics delete <topicId> --force --updated-by secops@example.com
```

> Topics cannot be deleted while referenced by any profile revision (including older revisions).
> Detach or run `airs runtime profiles cleanup` before `topics delete`.

## 4. Exception patterns (`airs runtime exception-patterns`)

Workspace-scoped (`--workspace <id>`, default `workspace_default`). Supply either inline
flags (`--label`, `--pattern`, `--match-type`, plus optional `--description` /
`--performed-by`) or `--config <path>`, never both. Non-retried `POST` — ambiguous failures
exit `1` with `Outcome unknown`.

```bash
airs runtime exception-patterns create \
  --label "Internal Jira" --pattern "PROJ-" --match-type exact --output json
airs runtime exception-patterns create --workspace ws_example_abc123 \
  --label "Allowlist" --pattern "safe-token" --match-type exact \
  --description "Known safe token" --performed-by secops@example.com --output json
airs runtime exception-patterns create --config exception-pattern.json --output json
```

## 5. Runtime assets, logs, sessions & Signal Brief report

```bash
# API keys (`--key-file` writes a new 0600 file and never overwrites; keys never print)
airs runtime api-keys list --all --output json
airs runtime api-keys create --config apikey.json --key-file ./new-key.txt --output json
airs runtime api-keys regenerate <apiKeyId> --interval 90 --unit days --key-file ./rotated-key.txt --output json
airs runtime api-keys delete <apiKeyName> --updated-by secops@example.com --force

# Customer apps & deployment profiles
airs runtime customer-apps list --output json
airs runtime customer-apps get <appName> --output json
airs runtime customer-apps consumption --time-interval 7 --output json
airs runtime deployment-profiles list --output json

# Scan logs (`query` uses mgmt OAuth; `results`/`reports` use scanner credentials only)
airs runtime scan-logs query --interval 24 --unit hours --filter threat --output json
airs runtime scan-logs results --scan-id <scanUuid> --output json
airs runtime scan-logs reports --report-id <reportId> --output json

# Dashboard & sessions (`scan-content` needs --show-content or new 0600 --output-file)
airs runtime dashboard applications --interval 7 --unit days --output json
airs runtime dashboard violations-trend --output json
airs runtime sessions list --interval 1 --unit day --all --output json
airs runtime sessions get --session-id <sessionId> --app-id <appId> --app-name <appName> --output json
airs runtime sessions scan-content --scan-id <scanUuid> --scan-sub-req-id 0 --output-file scan.json

# Signal Brief report (HTML-only: REFUSES --output and --debug!; optional --workspace for live reads)
airs runtime report --interval 24 --unit hours --output-file ./airs-daily.html
airs runtime report --workspace ws_example_abc123 --interval 24 --unit hours --output-file ./ws-daily.html
airs runtime report --bundle-dir ./brief-review       # emits report.html, evidence.json, review.md
```

See [workflows.md](workflows.md#1-signal-brief-coding-agent-review-loop) for the full offline
Signal Brief agent-review round trip (`--bundle-dir` → annotate `review.md` → `--from-evidence` + `--review-file`).

## 6. Enterprise DLP (`airs runtime dlp`)

Requires management OAuth (`mgmt*`). Custom records only by default (`--include-predefined`
shows PANW-shipped rows; predefined/parent-managed records cannot be modified or deleted).

| Family | Operations & critical rules |
|--------|-----------------------------|
| `filtering-profiles` | `list`, `get`, `replace` only — API has no create, patch, or delete. |
| `patterns` | Full CRUD (`list`, `get`, `create`, `replace`, `patch`, `delete`). |
| `profiles` | `list`, `get`, `create`, `replace`, `patch` — API has no `DELETE` route. |
| `dictionaries` | Multipart `--file <keywords.txt>` for `create`/`replace`; `--keywords` fetches keyword content. |
| `document-types` | Multipart `--file` for fingerprint/trainable classifiers (`list`, `get`, `create`, `replace`, `patch`, `delete`). |
| `peripherals` | Endpoint peripheral devices (`list`, `get`, `create`, `replace`, `delete`). |
| `ocr` | OCR enablement per target service (`get`, `update`). |
| `endpoint-policies` | Full CRUD (`list`, `get`, `create`, `replace`, `patch`, `delete`). |
| `edm-datasets` | Exact Data Matching datasets (`list`, `get`, `delete`). |
| `reports` | DLP scan reports (`get <reportId> [--fetch-snippets]`). |
| `incidents` | `/v4/api/incidents`: `query`, `results --token`, `get`, `export`, `update`. |
| `legacy-incidents` | Deprecated legacy v1/v2 routes — prefer `incidents`. |
| `backup` / `restore` | Custom dictionaries/patterns/profiles; restore creates only, staged `dictionaries -> patterns -> profiles`. |

```bash
airs runtime dlp patterns list --output json
airs runtime dlp patterns patch <id> --set description="Updated" --clear unused_field --output json
airs runtime dlp dictionaries create --name "Internal Terms" --category custom --region us --file terms.txt --output json
airs runtime dlp ocr get --target-service gpcs --output json
airs runtime dlp incidents query --time-range HOUR_24 --include-data-profiles --output json
airs runtime dlp incidents results --token <queryToken> --offset 0 --page-size 50 --output json
airs runtime dlp incidents get <incidentId> --include-snippets --output json
airs runtime dlp backup --output-file dlp-backup.json --output json
airs runtime dlp restore dlp-backup.json --dry-run --output json
airs runtime dlp restore dlp-backup.json --expect-tsg <tsg> --on-conflict reconcile --force --output json
```

> **DLP merge-patch rules:** `--set k=v` and `--clear key` are mutually exclusive with
> `--body-file`. Never pass `--set k=null` — use `--clear key`.

## 7. Optional runtime MCP service (`airs mcp` & `runtime history|jobs|receipts|schedules|sync`)

```bash
airs mcp connections list --output json
airs mcp status --output json
airs mcp login <connection>            # interactive PKCE loopback sign-in
airs mcp logout <connection>
airs runtime history status --mcp <connection> --output json
airs runtime jobs list --mcp <connection> --output json
airs runtime receipts upload --from-bulk-state <checkpointFile> --mcp <connection> --output json
airs runtime schedules list --mcp <connection> --output json
airs runtime sync --mcp <connection> --output json
```
