# Original publisher follow-up source review

Claude Code independently reviewed the original publisher follow-ups at
`52cf2a92551a589cf942c952f84414b704c7ee49` and scored source correctness **9/10**, with no required
source changes remaining. This is a source review, not a claim that Claude ran checks.
The original publisher is `cdot/prisma-airs-cli`; its final exact-commit CI and
publication remain separate gates until their receipts are recorded.

This Goshawks follow-up carries the same initial-collection watchdog and neutral
release metadata, in addition to the separately reviewed Clippy test helper.
The active Zig-download workflow and its tests belong to the original publisher;
Goshawks' retained historical workflows remain unchanged.

The prior failed runs and the 8/10 and 8.5/10 iterations are retained in the operator's
release evidence. Both 9.0.0 and 9.1.0 passed the 1,000-event differential fixture;
the initial collections measured 32.12s and 24.75s, and all revisit assertions stayed
intact. All 11 CI-script tests passed on macOS, including ten synthetic download
cases (five modes on each CPU architecture).

## Claude Code result

**Source correctness: 9/10.** Release acceptance is pending. This is a source review only. I ran nothing, and no CI result is assumed.

**Required source changes for 9:** none.

**What I checked**

- **Workflow step** (`.forgejo/workflows/ci.yml:179-211`)
  - The SHA-256 pins stay in the workflow and nothing is fetched from the mirror. The toolchain version is unchanged.
  - Every transfer is HTTPS-only, including redirects, with TLS 1.2 or newer, `-q` so no curl config file is read, a 15s connect timeout and a 600s total timeout. Worst case is about 20 minutes across the two candidates, which fits the 90-minute job budget.
  - Each candidate downloads to `$file.part` and must pass `sha256sum -c` before `mv`. Extraction and the `GITHUB_PATH` append only happen after a verified promotion.
  - Because the verification is part of the `if` condition, `set -e` does not abort on a bad candidate. A bad or failed first candidate falls through to the origin. A later `-o` overwrites a stale `.part`. If every candidate fails, the `.part` is removed and the step exits 1.
  - The mirror is only an availability dependency. A malicious or corrupt mirror can cause a fallback, not a bad install.
- **Synthetic regression test** (`tests/ci_scripts.rs`)
  - It runs the real workflow step text, and the pin replacement is derived from the step itself.
  - It covers five modes on two architectures. Each case asserts request count and order, exact URLs, and the curl flags (via the mock exiting 99 on any mismatch).
  - Each case also asserts that no `.part` is left behind. On success it asserts the promoted bytes, a single extraction, the exact tar arguments and the `GITHUB_PATH` write. On failure it asserts no archive, no extraction and no path entry.
  - The test uses real SHA-256. It resolves the verifier before the mock shadows `PATH`, so the mock does not recurse, and it handles both `sha256sum` and `shasum`.
  - The failed-transfer mock writes a partial file and exits 28, so a half-written file cannot pass.
- **Watchdog change** (`runtime_sync.rs`): only the initial collection gets a 120s timeout. Fixtures, assertions and the shared default are unchanged. The evidence shows 24–32s initial collection for both 9.0.0 and 9.1.0, so 120s gives about 4x headroom. The 9.1.0 driver was no slower than 9.0.0.
- **Docs and pin:** the `scm-sdk` pin in `AGENTS.md` (`=0.2.6`) matches the prior reviewed SDK pin. The README and release-note wording is now neutral about publication status.

**Non-blocking observations**

1. The test depends on the workflow's formatting: the `x86_64) arch=…; sum=` and `aarch64 | arm64) arch=…; sum=` literals, the `run: |` marker and 10-space indentation. A reformat fails loudly through `unwrap()`, so it fails safe, but it is brittle.
2. The test has no case where a mirror stalls, so the 600s cap itself is not exercised. The timeout is only checked as a flag value, which is reasonable.
3. The README now links to Forgejo releases and says release availability is recorded there. Merge it together with publication, or the link will point at nothing.
4. The 120s watchdog was measured under contention that does not isolate a complete cause. The stress-probe refusal is kept as a failed probe, which is the right way to handle it.

**Release status:** acceptance is pending. The final exact-commit CI on `52cf2a9` (musl, Rustfmt/Clippy/MSRV, the full Linux suite and docs) must all pass, and publication stays withheld until then. The earlier 7c2d859 passes and the 89d8a31 musl failure do not count for this commit.
