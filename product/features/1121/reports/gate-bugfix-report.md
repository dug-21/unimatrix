# Gate Bugfix Report: bugfix-1121 (#1121, #1122, #1123, #1131, #1113)

> Gate: Bug Fix Validation
> Date: 2026-12-26
> HEAD: e10beabe6bef5a12df081dfd79e7c68566bfbd57
> Result: PASS (after re-check of one stewardship item; first result REWORKABLE FAIL)

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Root cause coverage | PASS | All five issues addressed at the diagnosed cause |
| Fix minimality | PASS | All changed files trace to the five issues or D-H11..D-H15 |
| Tests would catch the bugs | PASS | Regression tests per issue; base and control runs reported |
| CI: `just ci-pr` | PASS | exit 0 on rerun; see CI evidence |
| CI: `just t1-evidence` | PASS | run 51984541463 |
| No unsafe / stubs / placeholders | PASS | None in added lines |
| xfail hygiene | PASS | No xfail or ignore markers added |
| Knowledge stewardship | PASS | All three blocks on #1121 (rust-dev: issuecomment-8101820086) |

## Findings

### Root cause coverage (PASS)
- #1121: `projects/slug_lock.rs`: the server holds a shared flock per served slug until exit; purge takes it exclusively before reading or changing anything (ADR-001, #6219).
- #1122: both delete paths remove the `[[projects]]` stanza; boot skips a missing store and fails only when none loads (ADR-002, #6218).
- #1123: `projects/slug_guard.rs` on `register` and purge (D-H05).
- #1131: `revoke_all` reports each table as soon as it is written.
- #1113: umask ORed with 022 first in `main`; directories enforced; `config.toml` 0644 and `tokens.json` 0600 (D-H15, ADR-004, #6246); root hand-over; model cache modes and load-time WARN (ADR-003, #6226).

### Fix minimality (PASS)
`main.rs` comment trimming keeps the over-limit file from growing (2420 lines). `product/features/1088/architecture/ADR-INDEX.md` changes one row to the corrected ADR id (6165 to 6220).

### Tests (PASS)
- `test_purge_safety.py` (11 tests), `slug_lock_tests.rs`, `slug_guard_tests.rs`, `config_write_tests.rs`, `store_dirs_tests.rs`, `cache_perms_tests.rs`, umask tests in `client_bundle_issue_e2e.rs`, per-table revoke test in `token_tests.rs`.
- Reported by rust-dev: 3 regression tests fail on the base commit's binary. By tester: the import umask test fails without the umask call.
- The root and copy-back infra cases need passwordless sudo, skip without it, and have no smoke marker, so T1 does not run them. The tester reports them passed, unskipped, on e10beabe.

### Unsafe / stubs (PASS)
No `unsafe`, `todo!`, `unimplemented!`, `TODO`, `FIXME` or placeholder in added lines. `nix::libc` is imported for two constants only. Added `.unwrap()` calls are in test code.

## CI evidence

### `just ci-pr` (run by this validator on e10beabe)
- Run 1: exit 2. `infra-smoke` ERROR `prereq pytest deps missing; run just py-deps`; `negative-proof` ERROR (control did not PASS). The validator shell's python3 had no pytest. Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/gate-cipr-run1-nopytest.log`.
- Run 2, with the session's existing venv on PATH (nothing installed): exit 0. Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/gate-cipr.log`.

| Gate | Result |
|------|--------|
| tools-check, t1-scope, toolchain, toolchain-guard, rust-fmt, rust-clippy, build-release | PASS |
| rust-test | PASS (7375 passed, 34 skipped; quarantined=3) |
| infra-smoke | PASS (48/48) |
| init-temp-home, node-wiring-local, parity-layer2, contract | PASS |
| node-hook-client, node-package, node-zero-deps, node-size, node-audit-suites, node-test-count, node-wiring-e2e | PASS |
| inference-sites, deny-bans, ci-selftest, one-method-guard, negative-proof | PASS |
| size-ratchet | WARN (6 findings) |
| deny-advisories / deny-licenses | WARN (27 / 6 findings) |

`dirty=true`: the only modified tracked file is the uncommitted tester report. ci-pr is the Linux subset; it does not cover Windows or macOS.

### T1
- `T1-GATE t1-evidence PASS run=51984541463 attempt=1 sha=e10beabe6bef5a12df081dfd79e7c68566bfbd57 ci_machinery=unchanged` (exit 0; every gating cell success)
- `CI machinery unchanged`
- `T1-GATE t1-macos-status PASS run=51984541554 attempt=2 sha=e10beabe6bef5a12df081dfd79e7c68566bfbd57`

## Knowledge stewardship

| Agent | Block on #1121 | Status |
|-------|----------------|--------|
| investigator | Queried; Stored #6204 | PASS |
| architect (1121-design-reviewer) | Queried; Declined with reason | PASS |
| rust-dev (1121-agent-1-fix) | Queried; Stored #6236 (issuecomment-8101820086) | PASS |

## Re-check

First run: FAIL, the rust-dev comment on #1121 was a progress note with no stewardship block. The fix report is now posted as issuecomment-8101820086 with `Queried:` and `Stored:` entries. HEAD is still e10beabe; `ci-pr` was not rerun.

## Open items

1. Earlier `just ci-pr` on 7da76d86 exited 1 with three rust-test failures: `distill::test_select_4mib_under_50ms`, `retrospective::test_large_report_performance`, `http::token::tests::test_concurrent_creation_forced_interleave_converges` ("found 0"). It overlapped another session's ci-pr and our lib test loop. Later runs: the tester reports all three passed in `just ci-pr` on e10beabe; this validator's run 2 on e10beabe passed rust-test with 0 failures.
2. T1 Linux run 51984541463 took 15m23s (15.4 min) against the 15-minute budget. `t1-evidence` marks it `OVER` and exits 0. Nothing is waived.

## Knowledge Stewardship
- Queried: context_briefing; context_get #4532, #6219, #6218, #6226, #6246, #6220, #6245
- Stored: nothing novel to store -- the missing phase-report pattern is already #4532
