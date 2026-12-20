# CLI9.1.0 publication through the original publisher

The owner explicitly authorized SDK-first publication, CLI adoption, versioned
merges and the existing original-repository publishing pipeline. These actions
are separate from the earlier source-preparation handoff and do not establish a
new Goshawks publishing identity. All dates below are UTC, 2026-11-14.

## Source and release bindings

- SDK `scm-sdk`0.2.6 was published first; the CLI uses its exact registry pin.
  SDK archive SHA256:
  `382715ffd429bf4c4b02364131c6bd183775d29e127cc2f3049c56043ee203e6`.
- Goshawks CLI PR3 merged at `080a062bb6acc5d60b75b5f560575b0ae2d306ff`.
  [Runtime source equivalence](release-9.1.0/publication/goshawks-publisher-source-equivalence.json)
  records Git blobs and modes against the original publisher.
- Original publisher PR42 merged as
  `c054ed5b56bfdbd6b6570dc387449d15e6414b8f`. Annotated `v9.1.0` and
  [release1082](https://git.cdot.io/cdot/prisma-airs-cli/releases/tag/v9.1.0)
  bind this commit. Its complete tree equals qualified source parent
  `c15d97b3bbdf6f8ec3647e7a0bcffba8766c31e0`:
  `ca374c322a4b41888deea3783f9f1b473517125c`.
- Claude Code's final scoped SDK and CLI reviews scored9/10. Publisher source
  follow-ups also scored9/10; earlier lower scores and findings remain in
  [the review history](PUBLISHER_REVIEW_ITERATIONS.md).

## Published channels and consumer checks

The three public crates were published in dependency order:
`airs-runtime-core`, `airs-mcp-client`, then `airs-cli`, all9.1.0. Each registry
archive matches its local package and clean `.cargo_vcs_info.json` source SHA.
The CLI archive SHA256 is
`9a91cfc25d4449b9defc61631150070fcaccbdc8a5913db290224c6fe6d7004f`.

The existing npm package `@cdot65/prisma-airs-cli` now has launcher9.1.0 and
the three corresponding platform versions. Both `latest` and `next` point to
9.1.0; `forgejo-preview` retains7.2.1-forgejo.0. All four published integrity
values match the staged tarballs in
[the registry receipt](release-9.1.0/publication/npm-9.1.0-registry-verification.json).
The existing macOS global package was upgraded and both aliases report9.1.0.
Fresh Linux x64 registry installation passes both alias/version checks and an
empty synthetic tenant listing. The ARM64 optional package was installed with
explicit platform selection; its payload matches the qualified raw binary and
passes version/empty-store checks under explicit QEMU user emulation. This is
not a claim of native ARM64 execution.

The existing Homebrew tap update is commit
`231997d` in `cdot65/homebrew-prisma-airs-cli`. The rendered formula uses the
verified crates.io checksum. A local source build, all three alias checks,
synthetic tenant listing and `brew audit --strict` pass. Homebrew emitted an
upstream RuboCop configuration warning without failing the audit.

The macOS distribution binary is Developer ID signed with hardened runtime and
timestamp, strict signature verification passes, and Apple notarization
`8c01e441-4f01-4b39-a7b4-3afd8a07ad6b` is Accepted. Both Linux musl payloads
come from qualified original push run401. The three release archives and
SHA256SUMS were downloaded through the authenticated Forgejo browser and match
[their staged sizes and SHA256 values](release-9.1.0/publication/forgejo-release-download-verification.json).
Anonymous requests returned login HTML; those responses were not accepted as
artifacts and repository access controls were not changed.

## CI evidence and documentation deployment

Original push401 and PR402 pass all six required Linux, musl and docs contexts
on source `c15d97b3bbdf6f8ec3647e7a0bcffba8766c31e0`.
[The original status receipt](release-9.1.0/publication/final-ci-status.json)
and [artifact receipt](release-9.1.0/publication/final-linux-artifact-receipts.json)
retain those bindings. The existing release gate accepts this identical-tree
source parent. These are original publisher runner results, not new Goshawks CI.

Merged-main push403 initially failed only the1000-event fixture's revisit
watchdog; its docs and musl jobs passed. A genuine rerun on the unchanged release
commit passes all three push contexts: Linux17m0s, musl21m56s, docs50s.
[Main status evidence](release-9.1.0/publication/merged-main-ci-status.json)
retains the result. No release tag or published bytes were moved for this retry.
The existing docs-release workflow404 then passed its exact-main CI gate and
created the `airs-docs-c054ed5b56bfdbd6b6570dc387449d15e6414b8f` tag.
The existing push mirror triggered
[GitHub Pages run43563902363](https://github.com/cdot65/prisma-airs-cli/actions/runs/43563902363).
Its build and deploy jobs both pass. The deployed
[gateway guide](https://cdot65.github.io/prisma-airs-cli/commands/gateway) returns
HTTP200 and contains the new dry-run, execution-requirements and secret-output
guidance. [Deployment](release-9.1.0/publication/github-pages-deployment.json) and
[page verification](release-9.1.0/publication/deployed-guide-verification.json)
retain the source/run and retrieved-content bindings.

The separate controlled half-CPU comparison reproduces the old prune-fixture
setup deadline failure and passes with the reviewed setup-only budget change.
[Its receipt](release-9.1.0/publication/prune-setup-cpu-half-comparison.json)
describes the induced constraint; it does not prove the complete cause of shared
CI timing variability. Production deadlines and storage admission are unchanged.

## Preserved limits

The earlier macOS MCP storage-admission failures remain historical failures.
Original Linux CI qualifies its synthetic tests; this release does not deploy
the MCP service, update frozen DesktopCLI8.0 inputs, or resolve live gateway
contract questions. The release notes retain those limits. Test commands use
synthetic private stores; no real tenant registration is needed for these
consumer checks.
