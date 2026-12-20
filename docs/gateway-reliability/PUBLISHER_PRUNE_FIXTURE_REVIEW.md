# Large prune fixture follow-up review

Original publisher source: `c15d97b3bbdf6f8ec3647e7a0bcffba8766c31e0`.
Claude Code source correctness: **9/10**, no required changes.
The full exact-commit original CI remains required before publication.

The change preserves all 20,000 fixture events, every assertion, the final writer
check, and the prune preview/execution budgets. It increases only the fixture
population block's per-call writer budget from 60 to 300 seconds.
Both earlier full Linux runs completed the transaction and then expired this
setup budget. Isolated prior-release probes passed with both budgets; they do
not independently reproduce the loaded-CI failure. The actual SDK 0.2.6 case
passed on admitted macOS (1 passed, 0 failed, 18.35 seconds).

## Claude Code result

**Source correctness: 9/10. Required changes for 9: none.**

**What the diff does.** It changes one argument, `Duration::from_secs(60)` to `from_secs(300)`, plus a two-line comment. The argument goes to `Writer::open` for the fixture-population block in `repository_tests.rs:758-765`.

**Why it fits the failure.** `Writer::check` (`database.rs:821-825`) compares `Instant::now()` against the `until` deadline fixed when the writer opened. That is the "archive write deadline exceeded" error from CI. In the test, `w.check()` runs after the `COMMIT`, so the 60s deadline covered the whole 20,000-row insert loop. CI reported that all 20,000 inserts and the commit had succeeded before the check failed. That matches the check at line 778, which was line 776 on `52cf2a9`. Widening this one budget addresses the observed failure mode.

**Property preserved.**
- The row count (`n = 20_000`), the fixture contents and the `BEGIN IMMEDIATE`/`COMMIT` transaction are unchanged.
- The prune preview (`:786`, 120s) and execute (`:803`, 600s) budgets are untouched, so the operations under test keep their own limits.
- All assertions are unchanged: preview `events`/`examples == n`, `done` tombstones `>= n`, and the final `(0, 0)` check.
- The SQL-limit property (selection done in SQL, rows processed a page at a time) is exercised only by the prune calls. Their budgets and the test body are as before.

**Production limits retained.**
- The change is inside the test file, and the `Duration` is a per-call argument.
- It does not touch the production budgets I saw: the 120s defaults in `repository.rs:341-343` and `sync.rs:101-102`, `READ_BUDGET` and `REPORT_READ_BUDGET`.
- No default, guard or `#[ignore]` was changed.

**Residual points that keep it from 10 (none block merging).**
- The CI failure was not reproduced in isolation. The isolated Linux probes passed at both 60s and 300s, with fixture setup at about 21.5s. So the claim is that the 60s setup deadline was exceeded under CI contention, not that the cause is proven.
- The 300s figure has headroom over the roughly 21s isolated setup, but it is empirical. It could in principle be exceeded on an even slower runner. That would be a loud, bounded failure rather than a hang.
- The comment says "during concurrent release builds". That is a plausible explanation but not demonstrated. Something like "under loaded CI" would be more faithful to the evidence. This is cosmetic.
- The writer's `until` also covers the later `w.check()` call, so 300s bounds the whole fixture block, not just the inserts. That is the intended behaviour.

The remaining gate is the full exact-commit CI run on `c15d97b`. A pass there would confirm the fix. A repeat failure at `w.check()` would show the 300s budget is not the cause.
