# Repository authority and delivery

The canonical repository is https://git.cdot.io/cdot.io/prisma-airs-cli.
Open new issues and pull requests there. GitHub (`cdot65/prisma-airs-cli`) is a
read-only push mirror that runs GitHub Pages deployment and npm OIDC trusted
publishing. Historical GitHub pull requests remain available, and their open heads
were preserved as `archive/github-pr-N` branches in Forgejo.

From 8.0 this repository holds the Rust CLI (crate `airs-cli`, command `airs`), which
replaced the TypeScript CLI; the TypeScript sources stay in the history and the `v7.*`
tags, which must never be deleted. `cdot/prisma-airs-cli-rs`, `cdot/prisma-airs-cli`,
and `goshawks.io/prisma-airs-cli` are retired after consolidation into
`cdot.io/prisma-airs-cli`.

Forgejo owns development, branch protection, and CI (`.forgejo/workflows/ci.yml`,
`docs/TESTING.md` §10; releases: `docs/RELEASING.md`). No Forgejo Actions secrets are
required:
- **GitHub Pages** deploys directly on the GitHub mirror (`cdot65/prisma-airs-cli`) via
  `.github/workflows/deploy-docs.yml` whenever mirrored `main` changes `docs-site/**`
  (or via manual `workflow_dispatch`).
- **npm publishing** (`@cdot65/prisma-airs-cli`) uses GitHub Actions OIDC trusted
  publishing on `cdot65/prisma-airs-cli`: `.github/workflows/publish.yml`, started by a
  GitHub release with the release archives (or manual authenticated maintainer publishing;
  both in `docs/RELEASING.md` §7). Do not configure long-lived `NPM_TOKEN` secrets in Forgejo.
- **No Docker image is built or pushed** for the CLI in CI (no Harbor secrets required).

Package destinations: crates.io (`airs-cli`), npmjs.org (`@cdot65/prisma-airs-cli`, from
8.0 a launcher for prebuilt binaries), the Homebrew tap `cdot65/homebrew-prisma-airs-cli`
on GitHub, and Forgejo releases. The npm dist-tags `latest` and `next` move to each stable
release, `platform` holds the platform versions and `forgejo-preview` is left alone (`docs/RELEASING.md` §7).

Clone the canonical source:

```sh
git clone ssh://git@git-ssh.cdot.io/cdot.io/prisma-airs-cli.git
```

Do not force-update a mirror until all destination-only commits and refs are
preserved. Stop mirroring before any emergency GitHub-authority rollback, then
reconcile both histories before resuming. Existing package versions are immutable.

## Release operations

Use Forgejo pull requests and wait for required checks (`CI / linux`, `CI / musl`,
`CI / docs-site`) before merging into `main`. Once merged, the push mirror syncs `main`
and release tags to `cdot65/prisma-airs-cli`, which triggers `.github/workflows/deploy-docs.yml`
for documentation updates.

npm may process an accepted upload asynchronously. A verification timeout does
not authorize replacing a version: inspect registry state and install the exact
version before retrying.
