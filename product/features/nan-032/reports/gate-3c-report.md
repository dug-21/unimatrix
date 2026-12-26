# Gate 3c Report: nan-032

> Gate: 3c (Risk Validation)
> Date: 2026-12-26
> HEAD: de4210a782490fff983c8ea4d02b0bbb72273d52 (merge base 37413850)
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Behavioral outcomes (scope lens) | WARN | 11 of 12 shown from the user's entry point; fork PR is an accepted gap (D-032) |
| Risk mitigation | PASS | R-01 to R-30 have evidence; open parts are post-merge, AC-12 or accepted |
| Test coverage | PASS | Canaries, dry run and selftests present; no test lost |
| Specification compliance | PASS | 25 AC PASS; AC-12, AC-20, AC-28 pending by plan |
| CI evidence | PASS | `ci-pr` exit 0, `t1-evidence` exit 0 |
| Architecture compliance | PASS | Since Gate 3b (42ac974d) only two test files and one fixture changed outside `product/` |
| Stewardship (tester) | PASS | Queried and nothing-novel with reason |
| Delivery evidence accuracy | WARN | Stale "purge ids not recorded" statements |

## CI evidence

`just ci-pr` (run here, x64, Node 18.20.8, `py-deps` in a scratch venv): **exit 0**.

| Gate | Result |
|---|---|
| tools-check, t1-scope, toolchain, toolchain-guard, rust-fmt, rust-clippy, build-release (dirty=true: uncommitted docs) | PASS |
| rust-test (7314 passed, 34 skipped, 3 of them quarantined) | PASS |
| infra-smoke (44 of 44, xfailed 0), init-temp-home, node-wiring-local, parity-layer2, contract | PASS |
| node-hook-client (1036 of 1037, 1 skipped), node-package (1041 of 1043, 2 skipped) | PASS |
| node-zero-deps, node-size, node-audit-suites, node-test-count, node-wiring-e2e, inference-sites | PASS |
| ci-selftest (433 of 433) | PASS |
| one-method-guard, negative-proof (a, b1, b2 detected) | PASS |
| size-ratchet (6), deny-advisories (27), deny-licenses (6) | WARN |

This is the Linux x64 subset. It does not cover arm64, Windows or macOS.

`just t1-evidence`: **exit 0**

```
CI machinery changed (26 files): .github/actions/t1-provision/action.yml, .github/workflows/pr-cache-clean.yml, .github/workflows/t1-jobs.yml, .github/workflows/t1-macos.yml, justfile, scripts/ci/ci-cache.js, scripts/ci/ci-pr.sh, scripts/ci/t1-evidence.js, scripts/ci/t1-macos-leg.sh, scripts/ci/t1-registry.json, scripts/ci/t1-verdict.js, scripts/ci/test-support/gh-stub.js, scripts/ci/test-support/git-fixture.js, scripts/ci/test/ci-cache.test.js, scripts/ci/test/evidence-skip.test.js, scripts/ci/test/evidence.test.js, scripts/ci/test/fixtures/gh-run-view-jobs.json, scripts/ci/test/fixtures/scope-skip-run.json, scripts/ci/test/macos-leg.test.js, scripts/ci/test/macos.test.js, ...
run 51978687960 attempt 1 event push https://github.com/dug-21/unimatrix/actions/runs/51978687960
macOS (not part of T1): PASS run=51978687751 attempt=1 sha=de4210a782490fff983c8ea4d02b0bbb72273d52
T1 13.0 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1
T1-GATE t1-evidence PASS run=51978687960 attempt=1 sha=de4210a782490fff983c8ea4d02b0bbb72273d52 ci_machinery=changed
```

`just t1-macos-status`: `T1-GATE t1-macos-status PASS run=51978687751 attempt=1 sha=de4210a782490fff983c8ea4d02b0bbb72273d52`

One-time checks:

- Cell listing: 45 rows listed, all `success`; every HEAD registry cell is listed. Base 36 cells, minus 6 Node 18/20 cells of hook-client and package, plus 15 arm64 cells, equals 45 (SCOPE Background 1). Other base cells that disappear by key are Node pins moved from 20 to 24, and `node-wiring-e2e` 20 to 22. No job or OS lost; no mode changed.
- `${{` inside `run:` bodies: 0 hits in `t1.yml`, `t1-pr.yml`, `t1-jobs.yml` (29 blocks), `t1-macos.yml` (6), `t1-provision/action.yml` (9) and `pr-cache-clean.yml`.
- `release.yml` and the files it references: no diff against `origin/main`.

## Detailed findings

### Behavioral outcomes
**Status**: WARN

| Outcome | Proof |
|---|---|
| Code push: red on arm64-only failure | K1 51973601374, K2 51973604827 (both `failure`); T1 51978687960 green |
| Fork PR: same outcome | EV-8 selftest and `t1-pr.yml` reading only. Accepted gap D-032 |
| Docs-only push | K5 run 51973616330, SCOPE-SKIP exit 3 |
| Red check names arm64 and the suite | K1, K2 markers |
| `t1-evidence` | Run here; missing, failed and `latency` cases EV-1, EV-2, EV-5, EV-7 |
| No arm64 runner | K4 51973608307, queued then cancelled |
| Reports from both architectures | `gh run download`, cited in RISK-COVERAGE-REPORT (not repeated here) |
| `ci-selftest`, `ci-pr` | Run here; Node 24 count from T1 |
| macOS | `t1-macos-status` PASS |
| `npm install` below Node 22 | Packed install: `EBADENGINE` on 20, none on 22 and 24 (agent 5 report) |
| Docs and changelog | Files state >=22; changelog closes after merge (AC-20) |
| Devcontainer pin | File check, `"version": "24"` |

### Test integrity
**Status**: PASS

- No test file deleted. Selftest names absent at HEAD (RR-09, RR-14, E-1, MW-20, SC-36, V-6, VC-15) are each replaced by a wider case under the same or a renamed id.
- No xfail, `#[ignore]`, quarantine or nextest change; `product/test` and `suites` unchanged. The one added `skip` is a Linux platform guard on new `tools-check` cases, which run on Linux.
- **e58c5d4a (D-041)**: the helper moved to `tests/fake_daemon_common/mod.rs`; its only change is a 30 s bounded wait on `is_unimatrix_process(pid)` that panics on timeout. No test body or assertion changed. Same strength.
- **de2ae687 (D-039)**: `Outcome::Failed` and `needs_rebuild()` kept, a check that the old graph returns all 20 ids added. The two removed asserts were preconditions, replaced by a precondition that `new_graph` panics. The panic now occurs before any insert, not after a partial replacement; both are inside the same `catch_unwind`. Same strength.
- `quarantine.json` and `.config` show no diff against the merge base.
- Integration counts are in the RISK-COVERAGE-REPORT. Smoke ran here and in T1 on both architectures. The other infra-001 suites are excluded by the test plan (no server, store, tool or schema change).
- Tripwire: no startup timeout in this run or in the cited T1 run.

### Risk coverage
**Status**: PASS

Cited selftest ids were searched in `scripts/ci/test/`. All are present, some under combined names (T-10 to T-12, DL-4 to DL-6) or inside wider cases (DL-1 to DL-3, EV-4, EV-6). K1, K2 and the clean-up run 51977483425 were re-queried with `gh`; K4, K5 and the dry run are taken from `testing/`.

### Specification and decisions
**Status**: PASS

- AC-20: exactly one subject carries `!:`, `feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)` (fb819987); no `BREAKING` body text. Closes after merge.
- AC-19: confirmed (see Test integrity).
- AC-12: not judged here; warm attempts on the final HEAD follow this gate. AC-28 closes after merge.
- D-038: 35 entries deleted as listed. D-039: own commit before the arm64 graph commit 31012bbe. D-040: #1148. D-041: reproduction recorded (d85ab137) and own commit. D-042: #1150, not seen again. D-043: #1151.
- `engines` `>=22` in both packages; devcontainer pin 24; `save-if` and `pr-cache-clean.yml` match ADR-003 and ADR-004.

### Delivery evidence accuracy
**Status**: WARN

`testing/delivery-evidence.md` now holds the `purge apply` output with all 35 `delete id=` lines, yet its "Cache records" section still says the ids are not recorded, as do RISK-COVERAGE-REPORT (R-26 row and Gaps) and the tester report. Correct the text before it is committed. AC-25 itself is satisfied.

## Notes for the leader

- #1143 is still open; e58c5d4a fixes it. Name it as closed in the PR body.
- #1150 (startup timeout, cause unknown) can turn the required check red again.
- `packages/test-package-structure.js` fails 5 cases, reported as identical on `origin/main` (not re-run here); no gate runs it.
- Committing reports and evidence moves HEAD: T1 and `t1-evidence` must be cited again on the final HEAD (#6228).

## Rework Required
None.

## Knowledge Stewardship
- Stored: nothing novel to store -- the findings are specific to this feature.
