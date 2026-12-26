# Gate Bugfix Report: bugfix-1121 (#1121, #1122, #1123, #1131, #1113)

> Gate: Bug Fix Validation
> Date: 2026-12-26
> HEAD: 3c7770159d093ea3b57b54b19160ea67cb3c60f9 (rebased onto 47427756, nan-032)
> Result: PASS. First local `just ci-pr` exit 1 (`node-package`); control run with `codex` off PATH exit 0. Both kept below. T1 and macOS pass on this HEAD.

## Re-gate on 3c777015

### Rebase
- `git range-diff 37413850..4cf1f03a origin/main..HEAD`: all 11 earlier commits `=`; one added DECISIONS.md commit.
- Files changed by both sides: `README.md`, `docs/client-setup.md`. The branch's own added and removed lines in both are identical before and after the rebase; no conflict markers.
- nan-032 changes under `crates/` are test files only.
- The branch adds no Node 18/20 requirement to product files or docs; it changes nothing under `packages/`.

### `just ci-pr` run 1: exit 1
PATH: session venv, then `/usr/local/share/nvm/versions/node/v24.18.1/bin` (nothing installed). No other ci-pr was running. `dirty=false`.

| Gate | Result |
|------|--------|
| node-package | **FAIL** |
| tools-check, t1-scope, toolchain, toolchain-guard, rust-fmt, rust-clippy, build-release, rust-test (quarantined=3), infra-smoke (48/48) | PASS |
| init-temp-home, node-wiring-local, parity-layer2, contract, node-hook-client, node-zero-deps, node-size, node-audit-suites, node-test-count, node-wiring-e2e | PASS |
| inference-sites, deny-bans, ci-selftest, one-method-guard, negative-proof | PASS |
| size-ratchet | WARN (7 findings) |
| deny-advisories / deny-licenses | WARN (27 / 6 findings) |

The failure: 47 test files ran, 1 failed.

```
test at test/wire.test.js:157:3
test_wire_codex_not_detected_yields_skipped_leg
  actual 'created', expected 'skipped-not-detected'   (wire.test.js:162)
FAILED wire.test.js (exit 1 signal null)
```

Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/node-package-3c777015.log`

Facts for triage, not a classification:
- `codex-install.js` detects Codex by looking for `codex` on PATH (or a `.codex` directory).
- The v24.18.1 `bin` directory placed on PATH contains a `codex` executable; the v18.20.8 `bin` directory has none.
- All four T1 `node-package` cells on this HEAD passed (x64 and arm64, Node 22 and 24).
- The link between the PATH content and the failure is not confirmed by a rerun.

### T1 and macOS on 3c777015
- `T1-GATE t1-evidence PASS run=52019198693 attempt=1 sha=3c7770159d093ea3b57b54b19160ea67cb3c60f9 ci_machinery=unchanged`
- `CI machinery unchanged`
- `T1-GATE t1-macos-status PASS run=52019198674 attempt=1 sha=3c7770159d093ea3b57b54b19160ea67cb3c60f9`
- All listed cells success, including every arm64 job and `t1-verdict`. No reruns.
- T1 duration: `15.6 min (limit 20, full negative-proof), cache cold (build warm, build-arm64 cold), attempt 1`.

### `just ci-pr` run 2 (control): exit 0
Requested by the Bugfix Leader, who states that the PATH given for run 1 was their error: it added the whole v24.18.1 `bin` directory, including `codex`.

One variable changed: instead of the whole v24.18.1 `bin` directory, PATH had a new directory with symlinks to only `node`, `npm` and `npx` from it. `command -v codex` returned nothing under that PATH. Same HEAD, same session venv, idle host, no code change, nothing installed. (The tree was `dirty=true` because this report was modified and uncommitted; run 1 was `dirty=false`.)

| Gate | Result |
|------|--------|
| node-package | PASS (47 test files, 0 failed; `test_wire_codex_not_detected_yields_skipped_leg` passed) |
| rust-test | PASS (7382 passed, 34 skipped; quarantined=3) |
| infra-smoke | PASS (48/48) |
| negative-proof and all other gating gates | PASS |
| size-ratchet | WARN (7 findings) |
| deny-advisories / deny-licenses | WARN (27 / 6 findings) |

Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/gate-cipr-3c777015-control.log`. The run 1 log is `gate-cipr-3c777015.log` in the same directory, with `node-package-3c777015.log`.

## Earlier re-gate on 3ec16273 (PASS)

| Item | Result |
|------|--------|
| Security finding 1 (D-H16..D-H18 rework) | PASS: `install` accepts only a regular file inside the resolved hub repo directory; a symlinked repo directory is refused (`cache_perms.rs`, `download.rs`) |
| Finding 2 (D-H16) | PASS: no chmod through a symlink at the path; mode set through a handle compared with the checked file (`cache_perms.rs`, `state_dirs.rs`) |
| Finding 3 (D-H17) | PASS: writable store files tightened with a WARN at boot and on re-attach (`store_dirs.rs`) |
| Tests | PASS: new symlink, outside-repo and store-file tests; rust-dev reports they fail with each fix disabled |
| Added lines since 68fa6b18 | No `unsafe`, `todo!`, `unimplemented!`, `TODO`, `FIXME`, xfail or ignore in code |
| Rework stewardship | rust-dev rework comments on #1121 carry `Queried:` and `Declined:` with reason |
| `just ci-pr` | PASS, exit 0 |
| `just t1-evidence` | PASS, run 52012446015 |
| Rebase | onto 9e07c1a5; the five earlier commits are unchanged by range-diff |

Accepted limits, per DECISIONS.md: hard link in the hub cache (D-H18); no WARN when boot corrects `~/.unimatrix` and `{data_dir}/vector` (D-H19).

## Summary

CI rows below are for 3c777015; the other checks carry over (identical commits).

| Check | Status | Notes |
|-------|--------|-------|
| Root cause coverage | PASS | All five issues addressed at the diagnosed cause |
| Fix minimality | PASS | All changed files trace to the five issues or D-H11..D-H15 |
| Tests would catch the bugs | PASS | Regression tests per issue; base and control runs reported |
| CI: `just ci-pr` | PASS | control run exit 0; run 1 exit 1 (`node-package`), see above |
| CI: `just t1-evidence` | PASS | run 52019198693 (3c777015) |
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

## Earlier CI evidence (3ec16273)

### `just ci-pr` (run by this validator)
exit 0, with the session's existing venv on PATH (nothing installed). `dirty=false`. Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/gate-cipr-3ec16273.log`.

| Gate | Result |
|------|--------|
| tools-check, t1-scope, toolchain, toolchain-guard, rust-fmt, rust-clippy, build-release | PASS |
| rust-test | PASS (7382 passed, 34 skipped; quarantined=3) |
| infra-smoke | PASS (48/48) |
| init-temp-home, node-wiring-local, parity-layer2, contract | PASS |
| node-hook-client, node-package, node-zero-deps, node-size, node-audit-suites, node-test-count, node-wiring-e2e | PASS |
| inference-sites, deny-bans, ci-selftest, one-method-guard, negative-proof | PASS |
| size-ratchet | WARN (6 findings) |
| deny-advisories / deny-licenses | WARN (27 / 6 findings) |

ci-pr is the Linux subset; it does not cover Windows or macOS.

### T1
- `T1-GATE t1-evidence PASS run=52012446015 attempt=1 sha=3ec162733d5dc20d8147f25bf8998fdfd406b50b ci_machinery=unchanged` (exit 0; all 36 listed cells success, including both Windows node-wiring-e2e cells)
- `CI machinery unchanged`
- `T1-GATE t1-macos-status PASS run=52012445977 attempt=1 sha=3ec162733d5dc20d8147f25bf8998fdfd406b50b`
- T1 Linux duration: 13.8 min against the 15 min budget. No rerun on this HEAD.

## Knowledge stewardship

| Agent | Block on #1121 | Status |
|-------|----------------|--------|
| investigator | Queried; Stored #6204 | PASS |
| architect (1121-design-reviewer) | Queried; Declined with reason | PASS |
| rust-dev (1121-agent-1-fix) | Queried; Stored #6236 (issuecomment-8101820086) | PASS |

## Earlier gate history (e10beabe)

`ci-pr` run 1 exited 2 (validator shell had no pytest), run 2 with the venv exited 0; T1 run 51984541463 passed. First gate result: FAIL, the rust-dev comment on #1121 was a progress note with no stewardship block. The fix report is now posted as issuecomment-8101820086 with `Queried:` and `Stored:` entries. Re-check of that item on e10beabe: PASS.

## Open items

1. Earlier `just ci-pr` on 7da76d86 exited 1 with three rust-test failures: `distill::test_select_4mib_under_50ms`, `retrospective::test_large_report_performance`, `http::token::tests::test_concurrent_creation_forced_interleave_converges` ("found 0"). It overlapped another session's ci-pr and our lib test loop. Later runs: the tester reports all three passed in `just ci-pr` on e10beabe; this validator's run 2 on e10beabe passed rust-test with 0 failures. On 3ec16273 this validator's `ci-pr` passed rust-test (7382 passed, 0 failed).
2. T1 Linux run 51984541463 took 15m23s (15.4 min) against the 15-minute budget. `t1-evidence` marks it `OVER` and exits 0. Nothing is waived.
3. T1 run 52004967031 on 5a663f03: attempt 1 red (`node-wiring-e2e` windows-latest node 24, "init succeeds into a home containing a space and pings the stub"; `cannot reach 127.0.0.1:49831`; `t1-verdict` failed as a result). Attempt 2 (rerun of the failed job) fully green. Both results are kept. Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/t1-5a663f03-win24.log`. The same cell passed on attempt 1 of run 52012446015 (3ec16273).
4. Follow-up #1154 (D-H19), plus #1138, #1139.
5. On 4cf1f03a: T1 run 52015063288 PASS; macOS run 52015063268 `macos-remote` cancelled unprovisioned (no runner, no steps) on both attempts.

## Knowledge Stewardship
- Queried: context_briefing; context_get #4532, #6219, #6218, #6226, #6246, #6220, #6245
- Stored: nothing novel to store -- the missing phase-report pattern is already #4532
