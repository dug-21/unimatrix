# Agent Report: 1121-agent-2-verify (bugfix-1121, Test Execution)

## Re-verification on final HEAD `5a663f03` (PR #1153, rebased on 9e07c1a5)

**Result: all local runs pass. T1 failed on attempt 1 (one Windows job) and passes on attempt 2.** `just ci-pr` was not run here; the validator runs it.

| Run | Result |
|---|---|
| `just size-ratchet-gate` | PASS |
| `cargo test -p unimatrix-embed -p unimatrix-engine` | 638 passed, 0 failed, 28 ignored |
| `just infra-suite "purge_safety headless_access protocol tools security lifecycle edge_cases"` | 446 collected: 437 passed, 8 xfailed, 1 xpassed, 0 failed, 0 skipped |
| `test_purge_safety.py` | 11 passed, none skipped |

The release binary was built from `5a663f03` but is stamped `dirty=true`: other agents were writing documents in this worktree. The only uncommitted files seen afterwards are under `product/features/1121/`.

### T1
- `T1-GATE t1-evidence PASS run=52004967031 attempt=2 sha=5a663f0347afa2d731b3f8f3a62acd48e0b86c6f ci_machinery=unchanged`
- `CI machinery unchanged`
- `T1-GATE t1-macos-status PASS run=52004967043 attempt=1 sha=5a663f0347afa2d731b3f8f3a62acd48e0b86c6f`
- T1 Linux duration: 13.2 min on attempt 1, the full run, against the 15 min budget. Attempt 2 shows 1.4 min because only failed jobs ran again.

### T1 attempt 1: `T1-GATE t1-evidence FAIL blockers 3 blocker(s) run=52004967031`
- Job: `t1 / node-wiring-e2e (os=windows-latest, node=24)`. `t1-verdict` failed as a result.
- Test: `wiring-e2e.test.js`, "init succeeds into a home containing a space and pings the stub".
- Error: `unimatrix init failed: Remote validation failed: cannot reach 127.0.0.1:49831 — check --remote URL`.
- The same job on Windows with Node 20 passed. The branch changes nothing under `packages/`, `scripts/` or `.github/` compared with main.
- Not classified. The rerun was not started by this agent. The cause is unknown; a passing rerun does not explain it.
- Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/t1-5a663f03-win24.log`

No commits, pushes, xfails, quarantines or GH issues in this round.

Unimatrix entries consulted: none new in this round.

### Knowledge Stewardship
- Queried: none in this round (briefing and ADRs were read in the earlier rounds)
- Stored: nothing novel to store -- the T1 failure is not yet explained

---

## Re-verification on `e10beabe` (superseded) (D-H13, D-H14, D-H15; rebased on b4bcd9f2)

**Result: every gate passes on `e10beabe`. Two items stay open: three tests failed in a local run on the pre-rebase commit and passed here without a fix, and T1 Linux exceeded its time budget.**

### Evidence on `e10beabe`
| Run | Result |
|---|---|
| `just ci-pr` | exit 0; started after the nan-032 ci-pr had finished |
| rust-test | 7375 passed, 34 skipped, 3 quarantined |
| infra-smoke | 48/48 |
| size-ratchet, deny-advisories, deny-licenses | WARN (6, 27, 6 findings) |
| Every other ci-pr gate | PASS |
| `just size-ratchet-gate` | PASS |
| `just infra-suite "purge_safety headless_access protocol tools security lifecycle edge_cases"` | 446 collected: 437 passed, 8 xfailed, 1 xpassed, 0 failed, 0 skipped |
| `test_purge_safety.py` | 11 passed, none skipped |

- `T1-GATE t1-evidence PASS run=51984541463 attempt=1 sha=e10beabe6bef5a12df081dfd79e7c68566bfbd57 ci_machinery=unchanged`
- `CI machinery unchanged`
- `T1-GATE t1-macos-status PASS run=51984541554 attempt=2 sha=e10beabe6bef5a12df081dfd79e7c68566bfbd57`. Attempt 1 was cancelled before it got a runner; the Leader reran it.
- **T1 Linux over budget, not waived:** run 51984541463 took 15.4 min (15m23s) against the 15 min limit. `t1-evidence` marks it `OVER` and still exits 0.

### Earlier run on `7da76d86` (before the rebase): `just ci-pr` exit 1
T1 passed on that commit (run 51964155235). Local rust-test: 7360 passed, 3 failed.

| Test | Failure | On `e10beabe` |
|---|---|---|
| `unimatrix-server http::token::tests::test_concurrent_creation_forced_interleave_converges` | `token file must contain exactly 64 hex characters, found 0` (`http/token/tests.rs:479`) | passed |
| `unimatrix-observe distill::tests::test_select_4mib_under_50ms` | 4 MiB rule pass took 3.75 s (`distill/mod.rs:64`) | passed |
| `unimatrix-server mcp::response::retrospective::tests::test_large_report_performance` | took 10 ms, expected under 5 ms (`retrospective.rs:2479`) | passed |

- Log: `/var/tmp/claude-1000/s/296617137491/scratchpad/nextest-7da76d86-failed.log`. Passing run: `/var/tmp/claude-1000/s/296617137491/scratchpad/nextest3.log`.
- Facts for triage; I have not classified them: this branch changes none of the files these tests exercise directly. All three depend on elapsed time; the token test's loser gives up after 50 ms (`LOAD_RETRY_CEILING_MS`). I did not record host load during the failing run, so load as the cause is unproven. One passing run does not show that they are fixed.
- Nothing was xfailed or quarantined, and no GH issue was filed.

### Checks asked for
- **Import under umask 0000 fails without the umask change: confirmed.** Control: `7da76d86` with only the `deny_others_write()` call removed. `test_import_under_umask_0000_leaves_nothing_writable` failed; the other 10 tests in the file passed.
  - That failure came from the export file (0666), before the import step. I removed that one assertion in the scratch copy and ran it again: the import left three writable index files in `vector/`, among them `unimatrix-vector.meta`. Both halves of the test therefore depend on the umask change.
- **Hand-edit test exists and ran unskipped:** `test_server_user_can_edit_the_config_of_a_registered_project[server-user]` and `[root]`, and `test_server_reads_a_config_copied_back_by_another_user`, all PASSED locally on `e10beabe`. The root and copy-back cases need passwordless sudo and skip themselves without it. They carry no smoke marker, so T1 does not run them.
- **The fix agent's unidentified lib-suite failure:** not identified. The three tests above are candidates, no more than that.

### Hang in `bridge::tests::test_do_bridge_returns_ok_when_peer_closes`
- My repeated lib-suite loop hung on it in its first run and the Leader stopped it, so there are no loop results.
- Reproduced: with stdin held open by a pipe the test does not finish (stopped after 20 s); with stdin from `/dev/null` it passes. `do_bridge` reads the process's real stdin.
- This branch does not change `bridge.rs`. The test passes under nextest, in ci-pr and T1.

### Not run
A real container; suites `volume`, `confidence`, `contradiction` and `adaptation` in full; the workspace link smoke on `e10beabe` (it passed on `7da76d86`).

The finding in the first report below (0777 store directories, root-owned stores) is fixed by D-H13 and tested by `test_server_corrects_writable_directories_at_boot` and `test_server_can_use_a_store_registered_as_root`.

No commits were made in this round. This report is uncommitted so that the evidence matches HEAD.

Unimatrix entries consulted: #6246 (requested as #6243), #6226, #6219, #6218, #6220, #6224 (full).

### Knowledge Stewardship
- Queried: mcp__unimatrix__context_get -- ADR-004 bugfix-1121 (#6246)
- Stored: nothing novel to store -- the open items are for triage first

---

# First verification, on `adb9c13c` (superseded)

Commit verified: `adb9c13c` (fix `625ba399` plus the test commit below).

**Result: all gates pass and no failure is caused by the fix. One finding needs a decision before #1113 is closed.**

## Finding: store directories are still exposed under umask 0000
Reproduced with the release binary in a throwaway HOME.
- `project register` under umask 0000 creates `~/.unimatrix`, `{slug}/`, `{slug}/vector/` and the data dir's `vector/` as 0777. The hash data dir itself is 0700. Any local user can replace the files in a 0777 directory, including the 0600 `config.toml` and the database.
- When it runs as root (`docker exec -u 0`), `{slug}/`, `vector/` and `unimatrix.db` also stay owned by root (DB 0644). `config.toml` is handed to the server's user correctly. A non-root server probably cannot write to that store; I did not test this.
- D-H11 covers `config.toml` and the model cache only. The fix commit title says "keep state private under umask 0000", which is wider than what the code does.

## Tests added: `test: cover purge under umask 0000 and the load-time model cache warning (#1121)` (`adb9c13c`, pushed)
- New `test_server_warns_when_it_loads_a_writable_model_cache`: a booted daemon logs the WARN with the path and remedy, still loads the model, and leaves the mode alone. A private cache is the control.
- `test_delete_restart_purge_on_a_running_server_under_umask_0000` now purges under umask 0000 and checks that `config.toml` and `tokens.json` are 0600.

| Coverage asked for | Test |
|---|---|
| register, delete under umask 0000 | `register_and_delete_under_umask_0000_write_private_configs`, infra test above |
| model download under umask 0000 (D-H11) | `model_download_under_umask_0000_leaves_no_writable_cache` |
| load-time WARN (D-H12) | `test_cached_writable_models_warn_and_are_still_used`, new infra test |

## Results
| Run | Result |
|---|---|
| `cargo test -p unimatrix-server projects` | 137 + 7 passed |
| `cargo test -p unimatrix-server --test client_bundle_issue_e2e` | 10 passed |
| `cargo test -p unimatrix-embed cache` / `download` | 17 / 6 passed |
| embed `cache_perms` tests as root (owner hand-over is skipped otherwise) | 5 passed |
| `test_purge_safety.py` | 5 passed |
| Workspace link smoke (#878) | pass |
| `just size-ratchet-gate` | PASS |
| `just infra-suite "purge_safety headless_access protocol tools security lifecycle edge_cases"` | 440 collected: 431 passed, 8 xfailed, 1 xpassed, 0 failed |

Not run: suites `volume`, `confidence`, `contradiction`, `adaptation` in full (code not touched), and a real container.

### `just ci-pr`: exit 0
| Gate | Result |
|---|---|
| tools-check, t1-scope, toolchain, toolchain-guard | PASS |
| rust-fmt, rust-clippy, build-release | PASS |
| rust-test | PASS (7355 passed, 34 skipped; 3 quarantined tests) |
| infra-smoke | PASS (47/47) |
| init-temp-home, node-wiring-local, parity-layer2, contract | PASS |
| node-hook-client, node-package, node-zero-deps, node-size, node-audit-suites, node-test-count, node-wiring-e2e | PASS |
| inference-sites, deny-bans, ci-selftest, one-method-guard, negative-proof | PASS |
| size-ratchet | WARN, 6 findings |
| deny-advisories / deny-licenses | WARN, 27 / 6 findings |

The size-ratchet growth warning on `main.rs` is not from this branch: 2420 lines on main and here.

### T1
- `T1-GATE t1-evidence PASS run=51895442617 attempt=1 sha=adb9c13c3f272b75d026e00b37021199eb470d76 ci_machinery=unchanged`
- `CI machinery unchanged`
- `T1-GATE t1-macos-status PASS run=51895442626 attempt=1 sha=adb9c13c3f272b75d026e00b37021199eb470d76`
- T1 runs on push, so no PR was needed. It took 14.9 min against a 15 min limit. Any new commit needs new evidence.

## Triage
- **`test_ac14_correlated_sweep_non_vacuous`** (#1038, #833): no sign that this branch affects it. The branch changes no eval, vector, search or store-crate code compared with main. The fix agent's 3/12 and 5/12 are too few runs to show a difference. It passed 12 of 12 run alone here, which fits a flake that needs parallel load. It is already in `scripts/ci/quarantine.json`, so it does not gate T1.
- **XPASS** `test_inferred_edge_count_unchanged_by_cosine_supports`: existing marker in a file this branch does not touch. Not changed.
- GH issues filed: none.

Unimatrix entries consulted: #6226, #6219, #6218, #6220, #6224 (full).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing, context_get -- the five ADRs of this fix
- Stored: nothing novel to store -- the umask lesson (check every created path, directories included) was already stored by 1121-agent-1-fix
