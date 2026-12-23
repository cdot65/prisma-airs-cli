# CLAUDE.md

Follow [AGENTS.md](AGENTS.md). It holds the invariants and the required checks.
[docs/DESIGN.md](docs/DESIGN.md) is the behavioural contract. Its §12 lists every
intentional difference from the TypeScript CLI. Issues are tracked in Forgejo: see the
`## Issue tracking` section of AGENTS.md.

This repository, `cdot.io/prisma-airs-cli`, is the canonical development home for the
Rust CLI (crate `airs-cli`, command `airs`; moved from `cdot/prisma-airs-cli`, which held
the TypeScript CLI through 7.x and the Rust CLI from 8.0). Nothing is compared against the
TypeScript CLI any more (parity tests and the reference build were removed 2026-11-08).

Quick commands (prefix with `export PATH="$HOME/.cargo/bin:$PATH";`):

```sh
cargo build --release                                   # target/release/airs (and the airs-cli, airs-cli-rs copies; native arm64 on Apple Silicon)
cargo test --workspace                                  # unit + loopback executable tests
scripts/cli-reference.sh                                # regenerate the docs site's command reference
```

Layout:
- `src/`: the CLI. See DESIGN §11 for the module map.
- `crates/airs-test-harness`: the loopback fixture server, tenant sandbox and dual-CLI runner.
- `tests/`: executable-level tests.
- `npm/`: the npm launcher package (`@cdot65/prisma-airs-cli`); `scripts/npm-package.sh` stages it from the release tarballs.
- `docs-site/`: the Docusaurus site published at https://cdot65.github.io/prisma-airs-cli/.
- `docs/research/`: the subsystem specs the design was derived from.

## Using the `airs` CLI (quick reference)

Full usage rules and caveats live in [AGENTS.md](AGENTS.md#using-the-airs-cli).
Generated clap help for every command lives in
[docs-site/docs/reference/commands/](docs-site/docs/reference/commands/) and at
https://cdot65.github.io/prisma-airs-cli/.

### Essentials

- **Config source**: tenant TOML files only (`~/.config/airs-cli/`, or
  `AIRS_CLI_CONFIG_DIR` / `$XDG_CONFIG_HOME/airs-cli`). Never use `PANW_*` env vars.
- **Global flags**: `--output pretty|table|json` (always use `--output json` for
  parsing), `--quiet`, `--debug` (redacted JSONL trace), `--tenant <name>`.
- **Exit codes**: `0` ok, `1` operational error, `2` usage/arg error, `130`/`143` signal.
- **Safety**: inspect with `airs tenant read` (redacted), never read raw secret files;
  confirm with the user before `--force` on deletes/archives/cleanups/restores.

### Common recipes

```sh
# Preflight & tenant inspection
airs tenant list --output json
airs doctor --output json
airs --tenant <name> doctor --output json

# Guided 4-step workspace bootstrap (IAM scope -> workspace -> bind -> assign CLI SA & users)
airs workflows workspace-bootstrap --name Billing --description "Billing workloads" --dry-run --output json
airs workflows workspace-bootstrap --name Billing --assign alice@example.com:view_only_admin --output json

# Workspaces & IAM scopes (Workspace Service default; 3-step IAM scope -> workspace -> bind)
airs workspaces list --output json
airs workspaces create --name Production --description "Production workloads" --output json
airs workspaces get <id-or-slug> --plane admin --output json
airs scopes list --output json
airs scopes assign ws_production_bx7qw0 --principal alice@example.com --role view_only_admin --output json
airs scopes access-policies list --scope ws_production_bx7qw0 --output json

# Runtime scanning, workspace-scoped profiles/topics/exception patterns & Enterprise DLP
airs runtime profiles list --output json
airs runtime profiles list --workspace ws_example_abc123 --output json
airs runtime exception-patterns create --label "Internal Ticket" --pattern "PROJ-" --match-type exact --output json
airs runtime scan --profile "My Profile" --output json -- "prompt text"
airs runtime topics eval --profile "My Profile" --prompts eval.csv --topic "<name>" --output json
airs runtime dlp incidents query --time-range HOUR_24 --output json

# AI Gateway (workspace-scoped data plane + admin plane + inference)
airs gateway configs list --workspace <uuid> --output json
airs gateway guardrails list --workspace <uuid> --output json
airs gateway egress-allowlist list --output json
airs gateway inference messages --model <model> --output json -- "hello"
airs workflows gateway-provider-onboard --workspace <ws> --ai-provider openai --name "My LLM" --slug my-llm --base-url https://llm.example.com/v1 --key-file ./provider.key --model <raw-model-id> --dry-run --output json

# AI Red Team (workspace-scoped via --workspace)
airs redteam --workspace <id> targets list --output json
airs redteam --workspace <id> scan --name "audit" --target <uuid> --type STATIC --output json

# Model Security
airs model-security scans list --output json

# Skill scanning & supply chain security (workspace-scoped via --workspace <scopeName>), telemetry & optional MCP client
airs supplychain skills scan ./my-skill.zip --fail-on-block --output json
airs supplychain --workspace workspace_default skills list --output json
airs supplychain groups list --output json
airs supplychain overrides list --output json
airs supplychain scans list --output json
airs mcp status --output json

# Strata Cloud Manager (`airs strata` / `scm strata`) & declarative deploy workflow
scm strata setup folders list --output json
scm strata objects addresses list --folder Texas --output json
scm strata security rules list --folder Texas --position pre --output json
scm strata network zones list --folder Texas --output json
scm strata ztna connector-groups list --output json
scm strata adem agent-score --output json
scm strata deployment shared-infrastructure-settings get --output json
scm strata mobile-agent locations get --output json
scm strata commit --folder Texas --description "Deploy changes" --wait --output json
scm workflows strata-deploy --dir ./strata-bundle --folder Texas --commit --wait --dry-run --output json

# SCM Platform (`airs iam`, `airs tenancy`, `airs subscription`) & Prisma Access Browser (`airs browser`)
airs iam roles list --output table
airs tenancy list --hierarchy --output json
airs subscription instances list --output table
airs browser users list --output table
airs browser policy security overview --output table
```

For exact flags on any subcommand, run `airs <group> <subcommand> --help`.
