# AI Red Team, Model Security & AI Supply Chain

## 1. AI Red Team (`airs redteam`)

Uses management OAuth (`mgmt*`). Pass `--workspace <id>` (sent as `x-workspace-id`) on any
workspace-scoped Red Team command.

### Scans & reports

```bash
# Execute scans (STATIC, DYNAMIC, or CUSTOM)
airs redteam --workspace <id> scan --name "q1-static" --target <uuid> --type STATIC --output json
airs redteam --workspace <id> scan --name "q1-dynamic" --target <uuid> --type DYNAMIC --goals goals.json --output json
airs redteam --workspace <id> scan --name "q1-custom" --target <uuid> --type CUSTOM --prompt-sets <uuid1>,<uuid2> --output json

# Monitor, inspect, report & abort
airs redteam --workspace <id> list --output json
airs redteam --workspace <id> status <jobId> --output json
airs redteam --workspace <id> report <jobId> --output json      # individual scan report
airs redteam --workspace <id> report --output json              # environment report (alias: dashboard)
airs redteam --workspace <id> abort <jobId> --force
```

### Targets, custom adapters & network broker

```bash
airs redteam --workspace <id> targets list --output json
airs redteam --workspace <id> targets get <uuid> --output json
airs redteam --workspace <id> targets probe --config target.json --output json
airs redteam --workspace <id> targets create --config target.json --output json
airs redteam --workspace <id> targets update <uuid> --config target.json --output json
airs redteam --workspace <id> targets backup --output json
airs redteam --workspace <id> targets restore <backupFile> --output json
airs redteam --workspace <id> targets delete <uuid> --force

# Custom scripted adapters & broker channels
airs redteam --workspace <id> adapter list --output json
airs redteam --workspace <id> adapter validate --config adapter.json --output json
airs redteam --workspace <id> adapter create --config adapter.json --output json
airs redteam --workspace <id> network-broker channels list --output json
airs redteam --workspace <id> network-broker stats --output json
```

### Prompt sets, prompts, properties & tenant setup

```bash
airs redteam --workspace <id> prompt-sets list --output json
airs redteam --workspace <id> prompt-sets create --config promptset.json --output json
airs redteam --workspace <id> prompt-sets upload <setUuid> prompts.csv --output json
airs redteam --workspace <id> prompt-sets download <setUuid> --output-file template.csv
airs redteam --workspace <id> prompts list <setUuid> --output json
airs redteam --workspace <id> prompts add <setUuid> --config prompt.json --output json
airs redteam --workspace <id> properties list --output json

# Tenant-level metadata & setup
airs redteam categories --output json
airs redteam languages --output json
airs redteam instances get --output json
airs redteam eula status --output json
airs redteam registry-credentials --output json
```

## 2. Model Security (`airs model-security`)

Uses management OAuth (`mgmt*`). Covers both ML model security and supply chain security.

### Model security groups, rules, scans & catalog

```bash
airs model-security groups list --output json
airs model-security groups get <uuid> --output json
airs model-security groups create --config group.json --output json
airs model-security rules list --output json
airs model-security rule-instances list <groupUuid> --output json

airs model-security scans list --output json
airs model-security scans get <scanUuid> --output json
airs model-security scans create --config scan.json --output json
airs model-security scans evaluations <scanUuid> --output json
airs model-security scans violations <scanUuid> --output json
airs model-security scans files <scanUuid> --output json

airs model-security labels keys --output json
airs model-security models list --output json
airs model-security pypi-auth --output json
airs model-security install --dry-run
```

### Supply chain security (`scsg`, `artifact-scans`, `artifacts`, `artifact-overrides`)

```bash
# Supply chain security groups (alias: scsg) & rule instances
airs model-security scsg list --output json
airs model-security scsg get <groupUuid> --output json
airs model-security scsg create --name "Skill Policy" --description "Agent skills" --output json
airs model-security scsg update <groupUuid> --description "Updated" --output json
airs model-security scsg rule-instances list <groupUuid> --output json
airs model-security scsg rule-instances update <groupUuid> --config rules.json --output json
airs model-security scsg delete <groupUuid> --force

# Artifact scans & inventory
airs model-security artifact-scans list --output json
airs model-security artifact-scans get <scanUuid> --output json
airs model-security artifact-scans create --config artifact-scan.json --output json
airs model-security artifact-scans lookup --fingerprint <sha256> --scsg-uuid <uuid> --channel CLI --output json
airs model-security artifact-scans upload-url --output json
airs model-security artifact-scans evaluations <scanUuid> --output json
airs model-security artifact-scans violations <scanUuid> --output json
airs model-security artifacts list --output json
airs model-security artifacts get <artifactUuid> --output json

# Artifact trust overrides
airs model-security artifact-overrides list --output json
airs model-security artifact-overrides get <uuid> --output json
airs model-security artifact-overrides create \
  --artifact-name "my-skill" --artifact-type SKILL \
  --fingerprint <sha256> --decision ALLOW --trusted-by secops@example.com \
  --reason "Reviewed" --output json
airs model-security artifact-overrides delete <uuid> --force
```

## 3. Experimental AI Supply Chain telemetry (`airs supplychain`)

Read-only OAuth telemetry for agent and skill scans:

```bash
airs supplychain scans list --output json
airs supplychain rules list --output json
airs supplychain stats --output json

# HTML report (do NOT pass --output; supplychain report rejects --output)
airs supplychain report --output-file supplychain-report.html
```
