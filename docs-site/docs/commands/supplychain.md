---
title: supplychain
sidebar_position: 8
---

# `airs supplychain`

`airs supplychain` scans agent skills and manages what decides their verdict: security
groups, rules and trust overrides. It also reads agent and skill scan telemetry.

## Scan a skill

```sh
airs supplychain skills scan ./my-skill.zip --dry-run        # check file type and size, print the plan
airs supplychain skills scan ./my-skill.zip                  # upload, scan, wait for the verdict
airs supplychain skills scan ./my-skill.zip --fail-on-block --output json   # for CI
```

The archive is a ZIP of at most 100 MB, with `SKILL.md` at its root or one directory per
skill. `--dry-run` does not look inside it. The command uses the only active security group that
has skill rules. With several, it lists them and you choose one with `--group <uuid>`.

The scan is printed with a `verdict` field, also with `--quiet`:

| `verdict` | Meaning | Exit |
|-----------|---------|------|
| `ALLOWED` | Every rule that can block passed, or an override allowed it | 0 |
| `BLOCKED` | The group's rules block the skill | 0, or 1 with `--fail-on-block` |
| `PENDING` | No verdict yet: `--timeout` passed, reads kept failing, or `--no-wait` | 1, or 0 with `--no-wait` |
| `NONE` | The scan ended without a verdict | 1 |

An archive with several skills is `ALLOWED` only when every skill is.

`--timeout <seconds>` sets how long to wait for the verdict once the scan is started
(default 600). The scan goes on without the command: [read it later](#read-a-verdict-later)
with `airs supplychain skills get <scanUuid>`. The scan ID is on stderr
before anything is uploaded. If the answer to the scan request is lost, the command looks that
ID up and never starts a second scan. The upload URL is a secret and is never printed.

### Read a verdict later

Only `skills scan` prints `verdict`. `skills get` prints the fields it is made from:

- While `status` is `CLASSIFYING` or `ANALYZING`, there is no verdict yet.
- When `status` is `PARTIALLY_COMPLETED` or `COMPLETED`, `eval_outcome` is the verdict:
  `ALLOWED` or `BLOCKED`. Anything else is not a pass. At `PARTIALLY_COMPLETED` it can still
  change to one of the two, so read again.
- `FAILED` is never a pass, whatever `eval_outcome` says.
- For an archive with several skills, wait for the same two statuses but read `batch_summary`
  instead of `eval_outcome`. It is a pass only when `blocked` and `failed` are 0 and `allowed` equals a `total` above 0.

## Read scans, groups and overrides

```sh
airs supplychain skills list --status COMPLETED --all --output json
airs supplychain skills get <scanUuid>
airs supplychain skills evaluations <scanUuid>
airs supplychain skills violations <scanUuid>
airs supplychain skills lookup --fingerprint <sha256> --scsg-uuid <groupUuid> --channel CI_CD
airs supplychain skills inventory list                       # the skills that were scanned

airs supplychain groups list
airs supplychain groups create --config group.json
airs supplychain groups rule-instances list <groupUuid>
airs supplychain groups rule-instances update <groupUuid> --config bulk-patch.json

airs supplychain overrides list
airs supplychain overrides create --config override.json
airs supplychain overrides delete <overrideUuid> --force
```

A new group needs a child group for the artifacts it judges, which only `--config` can give.
For skills, `group.json` is:

```json
{"name": "Agent skills", "skill_security_groups": [{"source_type": "LOCAL"}]}
```

An override's only decision is `ALLOW`, and its only artifact type is `SKILL`.

`--channel` labels how a scan was started: `UI`, `SDK`, `CI_CD` or `API`. Lists take
`--limit`, `--offset`, `--all` and `--max`. A delete asks first, and needs `--force` without a
terminal.

These commands replace `airs model-security artifact-scans`, `artifacts`,
`supply-chain-groups` and `artifact-overrides`, which work through 9.x and are removed in 10.0.

## Choose a workspace

```sh
airs supplychain --workspace workspace_default skills scan ./my-skill.zip
airs supplychain skills list --workspace workspace_default
```

`--workspace` takes the workspace's **scope name**, such as `workspace_default`, not its UUID.
It is sent as the `x-workspace-id` header on every request. Without it no header is sent, and
scans land in `workspace_default`. Each workspace has its own security groups. We have checked
against the live service that lists return only the chosen workspace's entries, but have not yet
started a scan outside the default workspace, so check that yours appears where you expect it.

`scans`, `stats`, `rules` and `report` below have no workspaces and refuse the flag (exit 2).

## Telemetry: scans, statistics, rules and the report

```sh
airs supplychain scans list                                  # one page of 10 scans
airs supplychain scans ls --all --max 0 --output json        # every scan
airs supplychain scans list --start 2026-10-01T00:00:00Z --end 2026-10-20T00:00:00Z
airs supplychain scans vulnerabilities <scanUuid>            # finding metadata only
airs supplychain scans vulnerabilities <scanUuid> --include-content --output json > findings.json
airs supplychain stats
airs supplychain rules list --all
airs supplychain report                                      # new 0600 HTML file in the working directory
airs supplychain report --strict --max-pages 20 --output-file - > supplychain.html
```

These telemetry commands (the TypeScript CLI's `agentguard`) use the tenant's `supplychainDataEndpoint`
and `supplychainMgmtEndpoint` (else the SDK defaults) with the management OAuth identity and the
`x-tsg-id` header. Every request is a read, sent once (a 401 or 403 is re-read once with a fresh
token). `scans list` prints nine fields of each scan and never its name, git URL, fingerprint,
device metadata or error text. `scans vulnerabilities` prints four fields of each finding;
`--include-content` prints each finding whole (titles, file paths, code and remediation text,
which can contain secrets from the scanned artifacts) on stdout only, with a notice on stderr; it never reaches stderr or the debug log. The service cannot page findings: when it
reports more findings than it returned, the rows are printed and the command fails with exit 1. `stats` is always a `Field │ Value` table. `pretty` is the table; the status line
says when a list is truncated and names the next `--offset`. `--limit`, `--offset` and
`--max` take decimal digits only, `--start` and `--end` ISO-8601 times with a zone, and every
argument check runs before the tenant is read (exit 2). A failure prints one line
with at most the HTTP status and no server text; a missing credential or a bad endpoint keeps
its own message. Answers are bounded at 32 MiB and 1,000,000 JSON values.

The service sends `null` in scan fields the published API contract requires (for example a
scan's `fingerprint`), which makes the TypeScript CLI refuse the whole scan list. `airs`
reads the scan list itself : a `null` field prints as `null` in JSON and an empty cell in
the tables, and every other row prints exactly as before. A scan list it still cannot
read, such as a scan without an id, fails with `The AgentGuard answer does not match the API
contract; nothing was printed.` (exit 1). The report counts such rows too: a missing
creation time excludes the row, a row marked as a batch or listing child scans is a parent
either way, and a row whose batch membership neither field decides is left out of the outcome
counts with a note. An empty answer to a scan list prints the request failure line, as
TypeScript does.

`supplychain report` writes an aggregate-only HTML report of the last 30 days: scan outcomes by
artifact type (parent and batch rows excluded), the server's 30-day skill statistics and the rule
catalog's default states, with an evidence table that marks every source `complete`, `partial` or
`unavailable`. No scan name, id, URL, fingerprint, device metadata, rule text or finding text is in
it. The default file is `airs-supplychain-report-<time>-<8 hex>.html`, created new at 0600
and never overwriting; `--output-file -` writes to stdout. HTML is the only format and
`--debug` is refused; `--max-pages` (1–100, default 40) bounds each paged source. Creation
times must carry a zone (a date alone is UTC midnight). Exit 1 when no source could be read,
or with `--strict` when one is incomplete; the document is written either way. Any other failure
prints one line, `Supply chain report failed …`.

## Every flag

Every command and flag is in the [command reference](../reference/commands/supplychain.md).
