# Publisher review iterations

These are source review scores, not claims that Claude executed checks or that
publication was accepted. All scores remain recorded as given. The later
[final publisher source review](PUBLISHER_FINAL_REVIEW.md) records 52cf2a9 at 9/10;
the [prune fixture follow-up](PUBLISHER_PRUNE_FIXTURE_REVIEW.md) records the additional
four-line change at 9/10. Exact-commit CI and publication have separate receipts.

## Working tree that became7c2d859 — 8/10

**Score: 8/10 for source correctness.** Full CI acceptance is still pending, and I can't score it yet.

I only read files. I ran nothing and did not re-derive the diff against cd4c792, so "no production changes" and "no instrumentation" rest partly on your evidence, plus the greps below.

**What I checked**
- `runtime_sync.rs:1181-1187`: only the initial 1,000-event `runtime sync` gets `RunOptions::new().timeout(120s)`. The comment states why, and the watchdog is scoped to this one call.
- `RunOptions::timeout` already exists in `crates/airs-test-harness/src/runner.rs:143`. The shared default is untouched.
- All fixture parameters are intact: 40 sessions × 25 events, the binding step, and the 30-iteration revisit loop. The assertions are the same:
  - all 1,000 events archived
  - no `ScanResults` requests while unbound
  - zero `missing` scan IDs after rebinding
- A grep of the test file for `eprintln` and timing code found none. The remaining `Instant` use at line 757 is an older, unrelated assertion.
- The release notes, README and AGENTS.md contain nothing that claims publication or acceptance. The notes say publication status is established by the Forgejo release and registry records.

**Does the evidence support a watchdog change rather than hiding a failure?**
Mostly yes.
- Two CI runs failed identically at the first sync, at the 30s default. The isolated run, with the instrumented diagnostic source, took 31.2s for that collection.
- That is just over the limit, which matches a slow-but-correct run. A hang or a logic fault would not land that close to 30s.
- The same isolated run passed with every retained-work revisit assertion unchanged, so the functional behaviour is exercised end to end.
- The 120s limit is about 4× the measured time and still bounded, so a real hang still fails.

**Findings**
1. **Thin margin on shared CI.** The isolated run was 31.2s, and CI runners were slower than the default allowed. 120s is reasonable, but nothing shows CI runtime under the new limit yet.
2. **Whole-case time is 117.4s.** Most of it is the 30-iteration revisit loop, which uses the default 30s per run. Those runs passed in isolation, but the evidence doesn't show the individual run times. A slow CI runner could hit the same watchdog there.
3. **The cause of the slowness is unexplained.** 1,000 events in 31s is slow, about 31ms per event. The evidence supports "slow but correct" but doesn't rule out a performance regression in 9.1.0. If the pre-9.1.0 baseline was well under 30s, this adjustment hides a regression that belongs in a follow-up issue. Nothing here shows a baseline.
4. **The diagnostic source's CI run** is not the final source. Acceptance has to come from CI on the final commit.

**required_changes_for_9**
- Get a green full CI run on the final cleaned commit, which is the only run that counts. Don't accept the diagnostic commit's result.
- Add the baseline: how long the same collection took on the previous release or on main. If it was similar, note that. If it was much faster, file a tracked performance issue and mention it in the release notes or the commit message.
- Record the per-run times of the revisit loop in the isolated run, or confirm they sit well under 30s, to settle finding 2.
- Make sure the final commit's diff against cd4c792 touches only the test, the three metadata files, and nothing under `src/`.

## 89d8a31 — 8.5/10

# Scoped source review: 9.1.0 follow-ups after cd4c792

I read the source and the diff only. I ran nothing, and the executed-test results below are your reported evidence, not mine.

## Source correctness score: 8.5/10

The watchdog change and the Zig failover are both correct. The remaining deductions are small hardening and test-fidelity gaps, plus one disclosure issue.

**Not conflated with CI:** release acceptance is pending until all CI checks for 89d8a31 are green. This is a source review and says nothing about executed CI or publication.

## Watchdog and metadata

- **Scope is correct.** `runtime_sync.rs:1181-1187` raises only the initial 1000-event collection to 120s. The 30s default stays on the per-revisit runs (`:1212-1226`), and no fixture or assertion changed.
- **Headroom is adequate on your evidence.**

  | Run | Measured | Limit | Margin |
  |---|---|---|---|
  | Initial collection | 24.8–32.1s | 120s | about 3.7× |
  | Revisits (9.0.0 and 9.1.0 drivers) | 7.6–9.8s | 30s | about 3× |

  The 9.0.0 and 9.1.0 numbers are comparable, so the 9.1.0 SDK 0.2.6 pin did not cause the slowdown. That supports your reading that the failure was a runner-load or fixture-size watchdog problem, not a regression.
- **The one weak point is the revisit margin.** It is only about 3× on a runner you have shown can hit I/O pressure. The stress probe shows the archive-write deadline refusing under contention. I did not see that guard changed, which is correct. If a revisit flakes later, raise its timeout rather than touching the database guard.
- **Metadata is honest.** The README, release notes and AGENTS.md pin text no longer claim "not yet published". They point to Forgejo releases and registry records instead.
  - One caution: these edits already assert availability. If publication is withheld and CI turns red, the README link would point at a release that does not exist yet.
  - Fix: merge these doc changes only together with the publication step, or confirm the wording is neutral enough to stay true while withheld. It is neutral today ("records"), so this is minor.

## CI Zig stabilization (`ci.yml:188-211`)

Sound:
- **Trust anchor is unchanged.** The digest is pinned in the repo, nothing is fetched from the mirror, and no version or digest changed.
- **Verification is before promotion.** Verification runs against `$file.part`, and `mv` happens only on a match, so corrupt bytes never reach `tar` or `GITHUB_PATH`.
- **Flags are right.**
  - `--proto =https` and `--proto-redir =https` block downgrades.
  - `--connect-timeout 15` and `--max-time 180` bound each candidate to at most 195s per attempt.
  - `-q` ignores `.curlrc`.
  - `-f` fails on HTTP errors.
- **Control flow works under `set -euo pipefail`.** A failure inside the `if` condition does not abort the loop, and a failed or corrupt candidate falls through to the next URL.
- **No `.part` file survives.** The next candidate's `-o` truncates it, `mv` consumes it on success, and `rm -f` runs on total failure.
- **Residual risk is low.** The mirror is untrusted for content but not for availability. Its only power is to deny service, and the origin fallback covers that.

Findings:
1. **Project identifier sent to a third party (disclosure).**
   - The mirror URL carries `?source=prisma-airs-cli`, which tells an external host which project is downloading.
   - If the mirror's policy asks for a source tag, use a generic value (for example `ci`). Otherwise drop the parameter.
   - This is not a correctness defect, but it is a needless disclosure.
2. **A timeout on one 57MB download can burn most of the budget.**
   - With the mirror taking about 37s, the 180s cap is fine. A slow mirror followed by a slow origin could still cost about 6 minutes, which is acceptable.
   - The mirror-first order is the right call given the origin measurement (about 12.7 KB/s).
3. **Smaller observation.** There is no retry within a candidate. That is acceptable given the two-source failover.

## Synthetic regression test (`tests/ci_scripts.rs`)

What it does well:
- It runs the real workflow step text, extracted from the YAML and with the pinned digest substituted, so it tests the shipped script and not a copy.
- It uses real SHA-256 verification.
- It covers all five cases: good, corrupt-first, failed-first, all-corrupt and all-failed.
- It asserts the request count, that no `.part` file remains, that the final bytes are correct, and that extraction and `GITHUB_PATH` are touched only on success.
- It checks the timeouts through the mock's exit-99 trap.
- Your old-workflow-red and fixed-workflow-green evidence is the right proof that the test can fail.

Gaps and fragilities:
1. **The `sha256sum` mock delegates to `shasum -a 256`.**
   - A minimal Linux container may not have `shasum`. It ships with Perl packaging, not coreutils.
   - Other tests in this repo already guard for it (`homebrew_formula.rs:531` picks `shasum` or `sha256sum`, and `release_packaging.rs:447` hardcodes `/usr/bin/shasum`).
   - Make the mock prefer a real `sha256sum` on PATH and fall back to `shasum`. Your report says 11 passed, but it does not say on which platform.
2. **Mirror-first order is not asserted.**
   - The test asserts only the count (1 or 2).
   - Record the URLs and assert `requests.lines().next()` contains `zig.linus.dev`, and that the second line is the `ziglang.org` URL.
   - Otherwise a swap of the two candidates would pass.
3. **Several hardening flags are not asserted.** These are `--proto =https`, `--proto-redir =https`, `--tlsv1.2`, `-f` and `-q`. The mock also swallows `--proto` values as a transient `url`.
   - Assert that the final URL begins with `https://` and that `--proto-redir` is present.
4. **The failure mocks are cleaner than real curl.** A real timeout leaves a truncated `.part`. The mock `failed-first` leaves none, so the truncation-then-overwrite path is never exercised.
   - Have the failing mock write partial bytes before exiting 28.
5. **Only x86_64 is exercised.** The aarch64 digest and branch have no synthetic test.

## required_source_changes_for_9

Required:
1. Replace `?source=prisma-airs-cli` with a generic tag, or remove it. This is the disclosure issue above.
2. Make the `sha256sum` mock prefer a real `sha256sum` and fall back to `shasum`, so it does not depend on Perl's `shasum` in the Linux container.
3. Assert mirror-first ordering and the `https://` and `--proto-redir` flags in the curl mock.

Recommended, not blocking:
4. Make the failure mock leave a partial `.part` file to exercise real-curl cleanup.
5. Add an aarch64 case.
6. Keep the doc availability wording tied to the actual publication step.

No changes are required to the production source, the SDK pin or the watchdog logic.

## Release acceptance

**Pending.** Full CI for 89d8a31 is still running and publication is withheld. The musl jobs on 7c2d859 were canceled before compiling, so they have never run. The first successful musl compile is the real proof of this Zig stabilization. Accept the release only when every final CI check is green, including musl.

## 25f22dd — 9/10

## Source review: CLI 9.1.0 original-publisher follow-ups after cd4c792 (cd4c792..25f22dd)

**Source correctness score: 9/10.** I found no blocking defects. This review covers source only. Release acceptance is pending, because final CI on 25f22dd has not run and publication is withheld.

I read `.forgejo/workflows/ci.yml:179-211`, the new test in `tests/ci_scripts.rs`, `repo()`, and the `scm-sdk` pins. I did not run anything, so every pass and timing figure below comes from your evidence, not from me.

### What I checked

**Zig failover (`ci.yml`)**
- The pinned SHA stays in the workflow, and no digest is fetched from a mirror.
- Each candidate downloads to `$file.part`, and `curl … && sha256sum -c` runs inside an `if`, so `set -e` does not abort the loop early.
- Only a verified candidate is promoted with `mv`. Extraction, `GITHUB_PATH` and `zig version` all come after the check.
- A corrupt or truncated first candidate is overwritten by the next `-o`.
- If every candidate fails, the `.part` file is removed and the step exits 1.
- `-q` is the first argument to curl, so curl does not read a `.curlrc`. The step is HTTPS-only for the initial request and redirects, with TLS 1.2 or higher and 15s connect and 180s total timeouts.
- The toolchain version and digests are unchanged.

**Synthetic test**
- It runs the real workflow step, extracted from `ci.yml`, in a fresh directory per case. `repo()` removes the directory before use.
- The mocked `uname` selects the architecture, and the real SHA-256 tool is resolved before `PATH` is shadowed. That avoids recursion and works with either `sha256sum` or `shasum -a 256`.
- The mock curl returns exit 99 unless every required flag and value matches, so weakening a flag fails the test.
- Across 5 modes on 2 architectures it asserts the request order and count, HTTPS URLs, no leftover `.part`, and the exact archive bytes on success.
- On failure it asserts no archive, no extraction and no `GITHUB_PATH` file. This covers the corrupt-first, failed-first, all-corrupt and all-failed cases, including a partial-bytes timeout (curl exit 28).
- `sha2` is a normal workspace dependency, so the integration test can use it.

**Other changes**
- The 120s timeout applies to the first sync only, and the fixtures and assertions are unchanged.
- Your evidence shows a 31s collection against the 30s default, and 24–32s in the differential runs, so 120s leaves roughly 4x headroom.
- The `scm-sdk` pin is consistently `=0.2.6` in the root and all three crates.
- The README and release-note wording drops the claim that the release is unpublished, which fits the withheld-publication state. Confirm those docs are only released together with the publish step, so they never assert availability early.

### Remaining findings (all minor)
1. The mock does not assert that `-q` is the first curl argument. Real curl only honours `-q` in that position, and the workflow does put it first. Adding that assertion would lock it in.
2. The mock does not assert that `-o` points at `*.part`. Neither does it check the `tar` arguments. The no-final-archive and no-extraction assertions cover the safety property indirectly.
3. The 180s total cap leaves the origin fallback with little practical use. At the observed origin rate of about 12.7 KB/s it cannot finish, so the step effectively relies on the mirror. A slow mirror run (36.8s observed for x86_64) would still fail the job cleanly instead of hanging. The aarch64 mirror path is only tested with mocks, with no real probe.
4. The test substitutes both pins with a synthetic digest, so it cannot catch a wrong pin in the workflow. That is pre-existing, since the pins are unchanged.
5. The `?source=ci` query is harmless and leaks nothing, but it is unnecessary.
6. The step parser depends on exact workflow layout (a 10-space indent, `run: |`). A reformat fails the test loudly, not silently.

### required_source_changes_for_9
None. The score is 9 because of the small fidelity gaps in findings 1–2 and the unprobed aarch64 mirror. Closing finding 1 and the `.part` check in finding 2 would be cheap and would move it toward 9.5.

### Release status
Release acceptance is **pending**. It needs green final CI on 25f22dd, including the musl jobs that were previously canceled, which have never compiled with this step. Prior 7c2d859 passes do not cover the new workflow step. Publication stays withheld until then.

