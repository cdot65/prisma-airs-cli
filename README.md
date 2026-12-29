# airs-cli

[![Docs](https://img.shields.io/badge/docs-prisma--airs--cli-blue)](https://cdot65.github.io/prisma-airs-cli/)
[![airs-cli](https://img.shields.io/crates/v/airs-cli.svg?label=airs-cli)](https://crates.io/crates/airs-cli)
[![airs-runtime-core](https://img.shields.io/crates/v/airs-runtime-core.svg?label=airs-runtime-core)](https://crates.io/crates/airs-runtime-core)
[![airs-mcp-client](https://img.shields.io/crates/v/airs-mcp-client.svg?label=airs-mcp-client)](https://crates.io/crates/airs-mcp-client)

`airs` (also invoked as `airs-cli` or `airs-cli-rs`) is one native command line to manage, scan and report on Palo Alto Networks Prisma AIRS and Strata Cloud Manager.
Version 9.11.0 covers a warning that the command name `scm` goes away in 10.0, private storage of the Red Team registry token (`airs redteam registry-credentials --secret-output`), agent skill scanning with a workspace choice (`airs supplychain skills scan`), Prisma Access shared infrastructure settings (`airs strata deployment shared-infrastructure-settings`), Mobile Users locations and enablement (`airs strata mobile-agent locations|enablement`), `backup`/`load` and `workflows strata-deploy` support for those settings, name-addressed GlobalProtect authentication settings, complete SCM IAM (`airs iam`), Tenancy (`airs tenancy`), Subscription (`airs subscription`), Prisma Access ZTNA Connector v2.0 (`airs strata ztna`), ADEM Telemetry v2 (`airs strata adem`), and full Prisma Access Browser parity (126/126 ops under `airs browser` / `prisma-browser` / `seb`) alongside full Strata Cloud Manager management (96/96 services), `airs workflows strata-deploy`, the `scm` binary alias, runtime security, AI red teaming, model security, DLP, the AI gateway (with `workflows gateway-provider-onboard`), workspaces & scopes, `workflows workspace-bootstrap`, and supply chain (built on `scm-sdk` 0.10.0), and an [optional MCP service](https://cdot65.github.io/prisma-airs-cli/mcp-server/introduction) adds retained history, scheduled collection and reports for you and your AI agents.

Release availability is recorded on [Forgejo](https://git.cdot.io/cdot.io/prisma-airs-cli/releases)
and in the [release notes](docs/RELEASE-NOTES/9.11.0.md).

## Install

Pick one, then see the [full install guide](https://cdot65.github.io/prisma-airs-cli/getting-started/install) for other channels.

**[Cargo](https://crates.io/crates/airs-cli)** (Rust 1.89 or newer):

```sh
cargo install --locked airs-cli
```

**[npm](https://www.npmjs.com/package/@cdot65/prisma-airs-cli)** (prebuilt binaries for Apple Silicon macOS and Linux x64 and arm64; Node 18 or newer):

```sh
npm install -g @cdot65/prisma-airs-cli
```

Then check it and register a tenant (`airs-cli` runs the exact same program; so does `scm`, which is deprecated and will be removed in 10.0, because [another program](https://github.com/cdot65/scm-cli-rs) has that name now):

```sh
airs --version     # prints the version, e.g. 9.11.0
airs tenant create <name>
airs doctor
```

### Agent skill

Install the bundled [`prisma-airs-cli`](skills/prisma-airs-cli/SKILL.md) skill (domain references plus preflight, fail-closed scan gate, debug log, and workspace diagnostic scripts) into Claude Code, Codex, Antigravity, Cursor, OpenCode, Gemini CLI, and other compatible coding agents:

```sh
npx skills add cdot65/prisma-airs-cli
```

The skill declares its minimum CLI version (`airs >= 9.11.0`) and verifies it automatically in `scripts/airs-preflight.sh`.

## How it works

With just the CLI:

```mermaid
flowchart LR
  User(["You"]) --> CLI["airs CLI"]
  CLI --> Tenants[("Tenant store on your machine")]
  CLI -->|"API calls with your tenant"| AIRS["Prisma AIRS"]
  CLI --> Output["Tables, JSON and HTML reports"]
```

With the optional MCP service added:

```mermaid
flowchart LR
  User(["You"]) --> CLI["airs CLI"]
  Agent(["AI agent, such as Claude Code"]) --> Gateway
  CLI --> Tenants[("Tenant store on your machine")]
  CLI -->|"everyday commands"| AIRS["Prisma AIRS"]
  CLI -->|"airs --mcp"| Gateway["MCP gateway"]
  Gateway -->|"sign-in"| IdP["Identity provider"]
  Gateway -->|"authorized requests"| Service["airs-mcp service"]
  Service -->|"scheduled collection"| AIRS
  Service --> Archive[("Encrypted history archive")]
  Service --> Reports["Signal Brief reports"]
```
