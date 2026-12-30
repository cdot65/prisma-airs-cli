# Releasing airs-cli

Releases are cut by the maintainer on an Apple Silicon Mac, from `cdot.io/prisma-airs-cli`
(consolidated from `cdot/prisma-airs-cli` and `goshawks.io/prisma-airs-cli`; previously moved from `cdot/prisma-airs-cli-rs` for 8.0). From 8.0.0 one version
is used everywhere: the crate, `airs --version`, the tag, the Forgejo release, the Homebrew
formula and npm. A release has four parts, in this order:

1. **The Forgejo release** (`scripts/release.sh`): builds the `airs` executable for
   three targets, signs and notarises the macOS one, packages each with the `airs-cli`
   and `airs-cli-rs` links and `NOTICE` (`scripts/package-release.sh`), uploads everything
   to a draft Forgejo release, pushes the tag and publishes the draft.
2. **The crates.io publish** (§2 step 7), from the tagged commit, in dependency order:
   `airs-runtime-core`, then `airs-mcp-client`, then `airs-cli` (the CLI pins both at
   its exact version). A published version can only be yanked, so it follows a release
   that succeeded.
3. **The GitHub release** (§7) for the mirrored tag, with the same tarballs and
   `SHA256SUMS`. Publishing it starts `.github/workflows/publish.yml`, which publishes
   the npm packages from those tarballs without a stored token.
4. **The Homebrew formula** (§6): rendered from the published crate and committed to
   the tap. It builds from the crates.io crate and needs its checksum.

Part 1 runs on the release Mac, `jadzia`, started from the maintainer's Linux host (§0).
The maintainer's own Mac, `worf`, is the fallback, where the script is run by hand:

```sh
release-mac prisma-airs-cli <version> [--dry-run]          # on jadzia, from the Linux host
scripts/release.sh <version> [--dry-run] [--skip-notarize]    # on worf
```

`<version>` is the version in `Cargo.toml`, without the leading `v`. The tag is
`v<version>`.

**Every release needs the maintainer's explicit OK for that version.** An agent that can
sign has no permission to release by that. An OK for one version does not cover the next,
and neither a passed dry run nor a merged version bump is an OK. Dry runs and
`release-mac --self-test` need none.

## 0. The release Mac

No CI runner signs. `release-mac` connects over ssh to a macOS user that only makes
releases: a standard user, with a home folder nobody else can open, let in with one ssh
key, and never used by a runner. It has its own keychain with the Developer ID
certificate, the `airs-cli-notary` profile, the `airs-cli-forgejo` token and the ssh key
for `origin`. The keychain's password is not stored on that Mac.

A run unlocks the keychain, clones `main` afresh, takes the Rust version from `RUST` in
`.forgejo/workflows/ci.yml`, sets `AIRS_SIGN_IDENTITY` and `AIRS_NOTARY_PROFILE`, runs
`scripts/release.sh`, and locks the keychain however the run ends. While it runs, the
build scripts of the dependencies run as that user with the keychain open, as on any Mac
that builds and signs. `--skip-notarize` is not available there; use worf for it.

| Command | Use |
|---|---|
| `release-mac --status` | The last run, and every failed or interrupted real run nobody has looked at (then it exits 1) |
| `release-mac --follow` | Watch a run again; it goes on when the connection is lost |
| `release-mac --log <run>` | Print the log of a run |
| `release-mac --stop` | End the run |
| `release-mac --acknowledge <run>` | After cleaning up a failed real run (§5); until then no other real run of this project starts |
| `release-mac --self-test` | Sign and notarise a small test program; releases nothing |

`release-mac` and the setup scripts live in the maintainer's private `release-host`
repository, whose README names the paths and secrets. Commands below are relative to it.
Follow each change with `release-mac --self-test` and a dry run.

- **Renew the certificate** before it expires; the one installed on 2026-12-30 expires on
  2028-01-29. `setup/renew-certificate.sh request` makes a signing request, the account
  holder uploads it to Apple, and `setup/renew-certificate.sh finish <file.cer>` installs
  the result. Never revoke the old one: that breaks released binaries.
- **Renew the notary login** when Apple refuses it. It is an App Store Connect API key,
  which does not expire. Make a team key with the Developer role, store it, and run
  `bin/load-credentials.py notary`.
- **Replace the Forgejo token** with `setup/setup.sh --token`, then
  `bin/load-credentials.py forgejo-token`.
- **A new Rust version** in `ci.yml` needs `bin/deploy.sh <version>`.
- **Remove it all** with `setup/setup.sh --uninstall`, which removes the user, its home
  folder with the keychain, and its ssh rule. Then delete its deploy key and token in
  Forgejo and the stored keychain password. The certificate stays valid; do not revoke it.

## 1. Prerequisites

The release Mac has all of this for part 1. It has no crates.io, GitHub, npm or Homebrew
login, so those steps run elsewhere. One-time setup on the fallback Mac:

| What | How to check | How to set up |
|---|---|---|
| Apple Silicon macOS | `uname -sm` prints `Darwin arm64` | |
| Rust and the targets | `rustup target list --installed` lists `aarch64-apple-darwin`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, and `which rustc` is `~/.cargo/bin/rustc` (not Homebrew's) | `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl` |
| zig and cargo-zigbuild | `zig version`, `cargo-zigbuild --version` | `brew install zig`, `cargo install --locked cargo-zigbuild` |
| `jq` | `jq --version` | `brew install jq` (macOS 15 and later ship `/usr/bin/jq`) |
| `python3` | `python3 --version` | `brew install python` (the release's CI check runs `scripts/ci/ci-status-ok.py`) |
| bsdtar | `tar --version` starts `bsdtar` | the macOS `/usr/bin/tar`; the packaging stores the `airs-cli` and `airs-cli-rs` links and drops macOS metadata with them |
| Developer ID certificate | `security find-identity -v -p codesigning` lists `Developer ID Application: Calvin Remsburg (G5QLZ5A8TA)` | Install the certificate and its private key in the login keychain. `AIRS_SIGN_IDENTITY` overrides the identity. |
| Notary credentials | `xcrun notarytool history --keychain-profile airs-cli-notary` | `xcrun notarytool store-credentials airs-cli-notary --apple-id <id> --team-id G5QLZ5A8TA` (it prompts for an app-specific password). `AIRS_NOTARY_PROFILE` overrides the profile name. |
| Forgejo token | `security find-generic-password -s airs-cli-forgejo >/dev/null` (without `-w`, so the token is not shown) | Create a token with the `write:repository` scope, then `security add-generic-password -s airs-cli-forgejo -a <user> -w` (it prompts for the token). A token without write scope fails at the draft release, before the tag is pushed. |
| ssh push access to `origin` | `git ls-remote origin` | |
| crates.io login | `cargo publish --dry-run -p airs-cli` gets past the upload check | `cargo login` |
| GitHub login (§7) | `gh auth status` shows an account that can write to `cdot65/prisma-airs-cli` | `gh auth login` |
| npm trusted publisher (§7) | on npmjs.com, §7 "The trusted publisher" | the same section |
| npm login, only for the manual fallback (§7) | `npm whoami` prints the publishing user (without printing a token) | the publishing token is held at Conjur `data/airs-release-bot/npmjs/token` (FORGEJO.md); put it in a private npm user config (`npm_config_userconfig` pointing at a 0600 file), never on a command line or in the repository |
| Homebrew and the tap (§6) | `brew --repository cdot65/prisma-airs-cli` prints a path | `brew tap cdot65/prisma-airs-cli`, `brew trust cdot65/prisma-airs-cli` and `gh auth setup-git` (push access to the GitHub tap repository) |

Never pass the token or the app-specific password on a command line, and never run the
script under `set -x` or `bash -x`.

## 2. Cutting a release

1. Bump `version` in `Cargo.toml`, run `cargo build` so `Cargo.lock` follows, and
   update the two version numbers in `README.md`.
2. Write `docs/RELEASE-NOTES/<version>.md`. List the new DESIGN §12 rows and any
   change to the command surface. Without the file the release gets a short default
   body.
3. Commit and push to `main`. Wait for the CI `linux` and `musl` jobs to pass
   ([TESTING.md](TESTING.md) §10). The release script checks that CI passed on the
   exact tree it releases and does not re-run the tests on the Mac.
4. Run `release-mac prisma-airs-cli <version> --dry-run` (on worf:
   `scripts/release.sh <version> --dry-run`) and read the output. It must end with
   `dry run finished: every check passed and every build succeeded`.
5. With the maintainer's OK for this version, run the same without `--dry-run`. Notarisation usually takes a few minutes.
6. Check the release page and download one tarball to verify it
   (§4).
7. Publish the crates from the tagged commit, on a clean tree, in dependency order:
   `cargo publish -p airs-runtime-core`, then `cargo publish -p airs-mcp-client`, then
   `cargo publish --dry-run -p airs-cli` and `cargo publish -p airs-cli`. Each must be
   visible on crates.io before the next resolves it. It needs a
   crates.io login (`cargo login`). A published version can only be yanked, never
   replaced, so publish after the Forgejo release succeeded. If publishing fails after
   the tag exists, fix the cause and release the next patch version. The script's last
   line names this step and the next.
8. Create the GitHub release with the same tarballs (after a run on jadzia, downloaded
   from the Forgejo release), which publishes the npm packages,
   and watch the run (§7).
9. Render the Homebrew formula from the published crate, check it and commit it to the
   tap (§6). A pre-release (`1.1.0-rc.1`) gets no formula: the tap carries stable
   releases only.

## 3. What the script does

Each step is printed before it runs. The script stops at the first error.

| Step | Real run | `--dry-run` |
|---|---|---|
| Tools: macOS arm64, the tools above (`tar` must be bsdtar), the three rust targets | runs | runs |
| Repository state: on `main`, clean tree with no untracked files, `HEAD` equal to `origin/main`, `Cargo.toml` version equal to `<version>`, no `v<version>` tag locally or on `origin`, no Forgejo release or draft release for the tag, the token's user can push to the repository, codesign identity present | stops at the first failure | runs every check, reports each failure, exits 1 at the end |
| Checks: CI passed on a commit with HEAD's tree (HEAD, or the merged pull request head, which branch protection keeps identical), meaning `linux`, `musl` and `docs-site` each reported success (`scripts/ci/ci-status-ok.py`); fmt, clippy and the tests are not re-run on the Mac | runs | runs |
| Builds: `cargo build --release --bin airs` for `aarch64-apple-darwin`, `cargo zigbuild --release --bin airs` for both musl targets (only `airs` is built: the compatibility name is a link in the tarball); checks the file type of each `target/<target>/release/airs` and the macOS `--version` | runs | runs |
| Sign `airs`: `codesign --force --options runtime --timestamp --sign <identity>`, then `codesign --verify --strict` and a check for the Developer ID authority, the secure timestamp, the hardened runtime and `Identifier=airs` | runs | printed only |
| Notarise: `ditto -c -k --keepParent` of `airs` into a zip, `xcrun notarytool submit --keychain-profile airs-cli-notary --wait`; a non-zero exit or anything but `Accepted` prints the submission id and the notary log (when notarytool returned an id) and stops | runs (skipped by `--skip-notarize`) | printed only |
| Package (`scripts/package-release.sh`): `target/dist/<version>/airs-cli-<version>-<target>.tar.gz`, each holding exactly `airs` (0755), `airs-cli`, `airs-cli-rs` and `scm` (relative symlinks to `airs`), `README.md`, `LICENSE` and `NOTICE` (0644), root-owned, and `SHA256SUMS` of the three tarballs. Each tarball is then listed and extracted into `.verify/` to check the entries and their order, the link targets, the modes, the owner and that the files equal their sources; the macOS `./airs --version`, `./airs-cli --version`, `./airs-cli-rs --version` and `./scm --version` must print the version | runs; then `codesign --verify --strict` on the extracted macOS `airs` (the signature survived packaging) | runs, without the signature check (printed); the directory gets a `DRY-RUN` marker because its macOS binary is unsigned |
| Draft release: create a draft release on Forgejo with the notes (a draft creates no tag and is not public), upload the three tarballs and `SHA256SUMS` (up to three attempts each; an asset already on the draft with the local size counts as uploaded, so a retry never duplicates it), check the asset count | runs | printed only |
| Tag: `git tag -a v<version>` and `git push origin refs/tags/v<version>` | runs | printed only |
| Publish: `PATCH` the draft to `draft: false`; the release is named `airs-cli <version>` (so is the tag message), and the last line names the next steps (the crates.io publish, the GitHub release, then `scripts/homebrew-formula.sh <version>`) | runs | printed only |

Notes:

- A bare Mach-O binary cannot be stapled. Gatekeeper looks the notarisation ticket up
  online the first time the binary runs. `spctl --assess --type execute` assesses apps,
  so for a command-line tool it prints `does not seem to be an app` even when the
  binary is signed and notarised. The script shows its verdict but does not act on it;
  `codesign --verify --strict` and the `Accepted` notary status are the checks that
  count.
- `--skip-notarize` signs the binary and publishes it without notarisation. The release
  notes then say so. Use it only when Apple's service is down and the release cannot
  wait.
- The release is created as a draft and every asset is uploaded before the tag is
  pushed, so a token without write scope or a failed upload stops the run with no tag
  and no public release. The draft is published only after the tag is pushed.
- Every failure prints `release: stopped (exit N) during: <step>` or a `release:` line
  naming the cause (the script runs under `set -E`, so the trap also covers commands
  run inside its helper functions).
- Every API call uses HTTP/1.1. Multi-megabyte uploads over HTTP/2 to this Forgejo
  instance stalled until they timed out during the 0.3.0 release.
- A version with a pre-release suffix (`0.2.0-rc.1`) is published as a Forgejo
  pre-release.
- `scripts/package-release.sh` can be run on its own (`--help` prints its usage). It
  refuses an empty argument, a dist directory that exists and is not empty, a missing
  or non-executable binary and a tar that is not bsdtar before writing anything, and a
  failed check removes everything it wrote. `tests/release_packaging.rs` runs it on
  stub binaries (and, for `--verify-signature`, on a copy of the Apple-signed
  `/usr/bin/true`).
- release.sh takes the asset names from the `SHA256SUMS` that package-release.sh wrote,
  so the tarball naming rule is in package-release.sh alone.
- The script never renders, commits or pushes the Homebrew formula: when it runs, the
  crate is not on crates.io yet.

## 4. Verifying a release

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
tar -tvzf airs-cli-<version>-aarch64-apple-darwin.tar.gz   # airs, airs-cli -> airs, airs-cli-rs -> airs, scm -> airs, README.md, LICENSE, NOTICE
tar -xzf airs-cli-<version>-aarch64-apple-darwin.tar.gz
codesign --verify --strict --verbose=2 airs
codesign -dvv airs 2>&1 | grep -E '^(Identifier|Authority|TeamIdentifier|Timestamp)='
./airs --version
./airs-cli --version
./airs-cli-rs --version
./scm --version
```

All four print the bare version. `Identifier=airs` is the signed file's name.

## 5. Recovery

The script never moves, deletes or re-creates an existing tag. Where it stopped decides
what to do.

On jadzia, `release-mac --status` names the failed run and `release-mac --log <run>` shows
where it stopped. Its checkout stays in the run's folder until the next run of this
project. The keychain commands below work only on worf; from another host use `tea api` with
the same paths. After cleaning up, run `release-mac --acknowledge <run>`.

**A check or a build failed.** Nothing was signed, tagged or published. Fix the cause,
commit and push to `main` if code changed, and run the script again.

**Signing failed.** Usually the certificate or its private key is missing, or the
keychain is locked. Check `security find-identity -v -p codesigning`, unlock the login
keychain, and run again. Nothing was tagged or published.

**Notarisation failed.** Nothing was tagged or published. When notarytool returned a
submission id, the script prints it, the notary log and the `notarytool info` command,
whatever notarytool's exit code. Without an id (authentication failed before
submitting, for example) it prints notarytool's output instead.

- `Invalid`: the log names the problem (most often a missing hardened runtime or secure
  timestamp, which the script sets, or a binary signed with another identity). Fix it
  and run again; the next run rebuilds and re-signs from scratch.
- Authentication errors: the `airs-cli-notary` profile is missing or its app-specific
  password was revoked. Store it again with `xcrun notarytool store-credentials`.
- The service is down or `--wait` timed out: look the submission up with
  `xcrun notarytool info <id> --keychain-profile airs-cli-notary`. When it is
  `Accepted` later, run the script again (it re-submits the rebuilt binary). If the
  release cannot wait, run with `--skip-notarize` and say so in the notes.

**Creating the draft or uploading an asset failed.** Nothing was tagged or published.
Most often the token lacks the `write:repository` scope (HTTP 403) or has expired
(HTTP 401); replace it in the keychain (§1). A draft the script created is left
unpublished, and the next run refuses to start while it exists ("no Forgejo draft
release"): delete it (below), then run again.

**Pushing the tag failed.** The script removes the local tag it just made (it was never
published), so the next run starts clean once the draft is deleted.

**The tag is pushed but publishing failed.** The tag now exists, so the script refuses
to run for this version again. The draft holds every asset; publish it by hand (below),
or bump to the next patch version and release that.

The commands below hand the token to curl through a config on stdin, as the script
does: `printf` is a shell builtin, so the token never appears in a process's arguments
and is never printed.

```sh
api=https://git.cdot.io/api/v1/repos/cdot.io/prisma-airs-cli
fj() {
  printf 'header = "Authorization: token %s"\n' \
    "$(security find-generic-password -s airs-cli-forgejo -w)" | curl -sS -K - "$@"
}
# The draft release, if the script created one:
fj "$api/releases?draft=true" | jq '.[] | select(.draft) | {id, tag_name, draft}'
# Upload a missing asset (repeat per file):
fj -o /dev/null -w '%{http_code}\n' \
  -F "attachment=@target/dist/<version>/SHA256SUMS" "$api/releases/<id>/assets?name=SHA256SUMS"
# Publish the draft (only once the tag is pushed):
fj -o /dev/null -w '%{http_code}\n' -X PATCH -H 'Content-Type: application/json' \
  --data '{"draft": false}' "$api/releases/<id>"
# Delete an unpublished draft before re-running the script:
fj -o /dev/null -w '%{http_code}\n' -X DELETE "$api/releases/<id>"
```

If the tag is pushed and no draft exists, create one with `fj -X POST -H
'Content-Type: application/json' --data @payload.json "$api/releases"`, where
`payload.json` holds `{"tag_name": "v<version>", "name": "airs-cli <version>",
"body": "...", "draft": true}`, upload the assets and publish it.

**The crates.io publish failed.** The Forgejo release stands. Fix the cause (a missing
login, a network failure) and publish again from the tagged commit; if the cause is in
the crate itself, release the next patch version. Do not render a formula until the
crate is published: the formula script refuses a version crates.io does not have.

**The formula is wrong or does not build.** The tap is separate from the release: fix
the template or the script on `main`, render again and commit to the tap. A yanked
version is refused by the script; render the newest version that is not yanked.

## 6. The Homebrew tap

The Forgejo repository and its release assets need a login, so the formula builds from
the public crates.io crate (DESIGN §21.8). The tap is a separate public GitHub repository,
`cdot65/homebrew-prisma-airs-cli`, holding `Formula/airs-cli.rb` and a README. Homebrew
maps `brew tap cdot65/prisma-airs-cli` to a repository named `homebrew-prisma-airs-cli`.
It replaced the Forgejo `cdot/homebrew-tap`, which needed ssh access to tap.

**One-time setup.** The repository exists. Tap and trust it on the release Mac, and let
git push to GitHub with the `gh` login:

```sh
brew tap cdot65/prisma-airs-cli
brew trust cdot65/prisma-airs-cli
gh auth setup-git
```

The tap's clone, `$(brew --repository cdot65/prisma-airs-cli)`, is the checkout the
formula is committed from.

**For each stable release**, after `cargo publish -p airs-cli` succeeded:

```sh
scripts/homebrew-formula.sh <version>
tap="$(brew --repository cdot65/prisma-airs-cli)"
git -C "$tap" pull --ff-only
cp target/homebrew/Formula/airs-cli.rb "$tap/Formula/airs-cli.rb"
# Until the commit below the formula is an uncommitted change in the tap, and Homebrew's
# auto-update (run by brew install and brew upgrade) stashes such changes.
export HOMEBREW_NO_AUTO_UPDATE=1
brew install --build-from-source cdot65/prisma-airs-cli/airs-cli    # or: brew upgrade --build-from-source airs-cli
brew test cdot65/prisma-airs-cli/airs-cli
brew audit --strict cdot65/prisma-airs-cli/airs-cli
git -C "$tap" diff --stat                              # Formula/airs-cli.rb, and nothing else
git -C "$tap" add Formula/airs-cli.rb
git -C "$tap" commit -m "airs-cli <version>"
git -C "$tap" push
unset HOMEBREW_NO_AUTO_UPDATE
```

- `scripts/homebrew-formula.sh <version>` asks crates.io's public API for the version
  (no credential; `curl -q`, so no `.curlrc` is read, with https only and the user agent
  `airs-cli-homebrew-formula (+https://git.cdot.io/cdot.io/prisma-airs-cli)`), refuses
  a version that is missing, yanked or has no checksum, downloads the `.crate` file and
  requires its SHA-256 to equal the API's, then renders
  `packaging/homebrew/airs-cli.rb.in` into `target/homebrew/Formula/airs-cli.rb`
  (replacing an earlier render whole). It refuses a pre-release. `--checksum <sha256>`
  or `--metadata-file <saved answer>` render without the network, and `--output <path>`
  or `--output -` write elsewhere; `--help` prints the usage.
- `brew test` runs the formula's `test do` block: `airs --version` and the `airs-cli`,
  `airs-cli-rs` and `scm` links' `--version` print the version, and `airs tenant list --output
  json` on an empty store prints `[]` (no request is sent).
- `brew audit --strict` must report nothing.
- `HOMEBREW_NO_AUTO_UPDATE=1` keeps `brew install` and `brew upgrade` from updating the
  taps first: an update would stash the uncommitted formula (and could pull a newer
  tap commit), so the build would test the formula already in the tap, not the new
  render. If the formula was stashed anyway, `git -C "$tap" stash list` shows it; drop
  the stash and copy the render again.
- The formula builds from source on every install (there are no bottles: there is
  nowhere public to host them). The build downloads only the public crate and its
  public dependencies; tapping needs no login.

Users install and upgrade with:

```sh
brew tap cdot65/prisma-airs-cli
brew trust cdot65/prisma-airs-cli
brew install airs-cli
brew upgrade airs-cli
```

## 7. npm

From 8.0.0, `@cdot65/prisma-airs-cli` on npm is a binary-distribution channel in the
layout of `@openai/codex` (DESIGN §21.16): the launcher version `<version>` (the `airs`,
`airs-cli` and `scm` commands) and one platform version per target, `<version>-darwin-arm64`,
`<version>-linux-x64` and `<version>-linux-arm64`, which the launcher depends on as
aliased optional dependencies. Each platform version holds exactly the released binary:
the signed, notarised macOS build and the static musl Linux builds from the Forgejo
release.

`.github/workflows/publish.yml` publishes them from GitHub Actions on the mirror,
`cdot65/prisma-airs-cli`, with npm trusted publishing (OIDC): no npm token is stored, and
the binaries are never rebuilt. The runner cannot read the Forgejo release and holds no
Forgejo credential, so the archives reach it as assets of a GitHub release.

### Publishing

A release runs the workflow and scripts of its own tag, so this works only for tags made
after `publish.yml` was merged. Never create a GitHub release for a `v7.*` tag: those tags
hold the TypeScript CLI's own `publish.yml`. After the Forgejo release and crates.io:

```sh
version=<version>
gh api "repos/cdot65/prisma-airs-cli/git/ref/tags/v$version" --jq .ref    # the mirror has the tag
gh release create "v$version" --verify-tag --repo cdot65/prisma-airs-cli \
  --title "airs-cli $version" --notes-file "docs/RELEASE-NOTES/$version.md" \
  "target/dist/$version/SHA256SUMS" "target/dist/$version/"airs-cli-*.tar.gz
gh run list --repo cdot65/prisma-airs-cli --workflow publish.yml --limit 1
gh run watch <run id> --repo cdot65/prisma-airs-cli --exit-status
```

- Add `--prerelease` for a pre-release (`1.1.0-rc.1`). The workflow stops when the flag
  and the version disagree.
- `--verify-tag` makes `gh` stop when the mirror does not have the tag yet; without it
  `gh` would create a tag on GitHub. Use the files `scripts/release.sh` wrote in
  `target/dist/<version>/`, or the assets downloaded from the Forgejo release.
- `gh` uploads the assets to a draft and publishes it last, so the workflow starts with
  every asset in place. In the web interface, do the same: upload first, then publish.

To rehearse the publish step without publishing, before creating the release (it reads
the registry and needs no login):

```sh
scripts/npm-package.sh --verify-signature <version>     # writes target/npm/<version>/
scripts/npm-publish.mjs publish --dry-run --staged target/npm/<version> v<version>
```

The workflow stops at the first problem:

1. `scripts/npm-publish.mjs check`: the tag is `v<semver>`, equals the version in
   `Cargo.toml` at that tag, and is not older than `latest` (a pre-release: nor than `next`).
2. `scripts/npm-package.sh`: `SHA256SUMS` lists exactly the three archives and each
   matches; the four packages are staged and their contents checked.
3. `scripts/npm-publish.mjs publish`: the three platform versions, then, once the registry
   shows them, the launcher.
4. A second job, without the publishing identity, installs the version from npm on Linux
   x64 and runs `airs`, `airs-cli` and `scm` with `--version`.

**What the runner does not check.** `--verify-signature` needs macOS `codesign`, so on the
Linux runner nothing checks the signature or notarisation of the macOS binary;
`scripts/release.sh` checked the signature when it packaged the archive. `SHA256SUMS`
comes from the same GitHub release as the archives: it finds a damaged or incomplete
upload, not a deliberate replacement by someone who can write to the GitHub repository.
Anyone with that access can also start this workflow. To narrow it, give the GitHub
environment `npm` a required reviewer and allow only `v*` tags to deploy to it.

### Dist-tags

| Dist-tag | Names |
|---|---|
| `latest` | the newest stable launcher; a pre-release never gets it |
| `next` | the newest pre-release launcher, or the stable one when that is newer |
| `platform` | the platform version published last. npm needs a tag for each publish; this one keeps `latest` and `next` from ever naming a version that holds only a binary. Do not install from it |
| `forgejo-preview` | 7.2.1-forgejo.0; leave it alone |

After a stable release the workflow also moves `next`. Trusted publishing allows
`npm dist-tag` only when the trusted publisher has **Allow npm dist-tag** selected, which
is off by default (and needs npm 11.21, which the workflow has). Without it the run still
succeeds, with a warning; move `next` by hand with an npm login:
`npm dist-tag add @cdot65/prisma-airs-cli@<version> next`.

### The trusted publisher

npm accepts the workflow only while the package has a matching trusted publisher entry.
One existed through 7.3.0. **Whether it still exists cannot be checked from the repository
or the public registry.** Before the first release with this workflow, sign in to npmjs.com
as a maintainer of `@cdot65/prisma-airs-cli` and open the package's **Settings**, section
**Trusted publishing**. It must list GitHub Actions with exactly:

| Field | Value |
|---|---|
| Organization or user | `cdot65` |
| Repository | `prisma-airs-cli` |
| Workflow filename | `publish.yml` |
| Environment name | `npm` |
| Allowed actions | `npm publish`; also `npm dist-tag` if the workflow should move `next` |

- npm does not check an entry when it is saved; a mistake shows only at the first publish,
  as `ENEEDAUTH` in the publish step.
- An entry cannot be changed: delete it and add a new one. A new entry expires unless a
  publish succeeds within 2 days, so add it just before a release.
- npm also compares `repository.url` in each package with the GitHub repository, so
  `npm/package.json` names `github.com/cdot65/prisma-airs-cli`, not Forgejo.
- Renaming the workflow file or the environment breaks the match.

Publishes from the workflow carry npm provenance. It proves which GitHub workflow, commit
and tag published the package, not that the binaries were built there: they come from the
release Mac.

### After a failure

A published version can never be replaced, and never unpublish one. Nothing changes for
users until the launcher is published, which is the last publish.

- **Any step failed, and its cause is gone:** run the failed jobs again with
  `gh run rerun <run id> --failed --repo cdot65/prisma-airs-cli`. Versions already published
  with the same integrity are skipped and the rest are published.
- **An asset is missing or damaged:** correct it with
  `gh release upload v<version> <file> --clobber --repo cdot65/prisma-airs-cli`, then run the
  failed jobs again.
- **The run is too old to repeat:** start a new one with
  `gh workflow run publish.yml --repo cdot65/prisma-airs-cli --ref v<version> -f tag=v<version>`.
  With `--ref` the provenance names the release's tag.
- **`ENEEDAUTH`:** the trusted publisher entry is missing or does not match (above). Correct
  it and run the failed jobs again, or publish by hand.
- **"already published with other contents or packed by another Node or platform":** npm's
  integrity covers the compressed bytes, and Node on macOS arm64 compresses the same files
  to other bytes than Node on Linux x64. So finish a version where it was started: a version
  started by the workflow is finished by the workflow, or by hand on Linux x64 with the Node
  version in `publish.yml`. Otherwise release the next patch version.
- **A newer version is already `latest`:** the older one is refused. Leave it.

### Publishing by hand

The fallback when GitHub Actions or the trusted publisher is not available. It uses the
npm user configuration of §1 and runs the same checks and order as the workflow:

```sh
git switch --detach v<version>
scripts/npm-package.sh --verify-signature <version>
export npm_config_userconfig=<the 0600 npm user configuration>
scripts/npm-publish.mjs publish --dry-run --staged target/npm/<version> v<version>
scripts/npm-publish.mjs publish --staged target/npm/<version> v<version>
scripts/npm-publish.mjs install v<version>
```

It can be repeated after a failure on the same machine. If the package's publishing access
disallows tokens, npm refuses the token of §1. A GitHub release created afterwards starts
the workflow, which then stops on the different integrity without changing anything.

### Verifying

The workflow's install job covers Linux x64. Also check with
`npm install -g @cdot65/prisma-airs-cli` on this Mac and in a Linux arm64 container:
`airs --version`, `airs-cli --version` and `scm --version` print `<version>`.
`npm view @cdot65/prisma-airs-cli dist-tags` shows the tags. `tests/npm_package.rs` runs the
staging, the publishing and the install against a loopback registry.

## 8. Possible next step: crates.io trusted publishing (not built)

crates.io has trusted publishing too, so step 7 of §2 could run in GitHub Actions without
a stored crates.io token. Nothing in this repository does that today. It would need:

- on crates.io, a GitHub trusted publisher in the settings of each of the three crates
  (`airs-runtime-core`, `airs-mcp-client`, `airs-cli`): repository `cdot65/prisma-airs-cli`,
  the workflow's file name and, preferably, an environment of its own;
- a workflow with `id-token: write` that checks out the tag, gets a short-lived token from
  `rust-lang/crates-io-auth-action` (pinned to a commit) and runs `cargo publish` for the
  three crates in the order of §2, skipping a version that is already published;
- a decision on the trigger: the GitHub release now follows the crates.io publish, so
  either crates.io moves after it or the workflow is started by hand.
