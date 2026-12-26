# nan-032 dry run on linux-arm64 (D-020, ARCH 9.1)

Branch `canary/nan-032-dryrun`, built from `feature/nan-032` b2aa82e7 (not from `main`, as instructed for this run; it adds commit P and docs to `main` 37413850). Runner `ubuntu-22.04-arm`, image 20261213.219.1. Contains #1130 and #1136.

## Runs

| Run | ID | Commit | Created (UTC) | Result |
|---|---|---|---|---|
| Dry run 1, all suites | 51957537249 | 57999be6541a59a0fa1382f13d34c8dadd07125f | 2026-12-26T13:56:19Z | failure: `rust-test` only |
| T1, x64 side of run 1 | 51957537240 | 57999be6 | 2026-12-26T13:56:19Z | success |
| Dry run 2, `rust-test` ×3 with the test fix | 51959603449 | 1d7bf2aa7411e50dd72de817db6af3257be4413c | 2026-12-26T14:14:15Z | success |
| T1, x64 side of run 2 | 51959603470 | 1d7bf2aa | 2026-12-26T14:14:15Z | success |
| T1 macOS | 51957537165, 51959603473 | same commits | same times | cancelled on purpose |

All runs were created before commit C exists (AC-23).

## Workflow findings

- **Aliases work in a called workflow.** `rust-test`, `rust-test-alias` and `rust-test-3` share one `steps` list (`&rust-test-steps`) that contains the local action with `id: provision`. All three ran the same step names and uploaded their own report. Not checked: the values of the job outputs. They are declared, but no job consumed them.
- **`GITHUB_JOB` is the called job's id**, not the caller's (`dryrun`). Printed: `rust-test`, `rust-test-alias`, `rust-test-3`, and the own id in every other job. In matrix jobs it is the id without the cell.
- **Image tools:** node v22.24.0, OpenSSL 3.0.2, Python 3.10.12 with pip 22.0.2, and rustup, git, gh, sudo, setsid, timeout, cc, npm are all present.
- `t1-model-v1` is restored on arm64 from `main`'s entry; no model cache was saved on the branch.

## Results per recipe

Seconds are whole job times. x64 is T1 run 51957537240; its single Node pins are 20, on arm64 24.

| Recipe | arm64 runs | Result | arm64 s | x64 s | arm64 counts (each run) | x64 counts |
|---|---|---|---|---|---|---|
| build-release | 1 | pass | 291 (cold) | 157 (warm) | - | - |
| rust-test, run 1 | 3 | **3 of 3 fail** | 374, 371, 370 | 485 | 7314 run, 7313 pass, 1 fail, 34 skipped | 7314 pass, 34 skipped |
| rust-test, run 2 | 3 | pass | 376, 382, 356 | 389 | 7314 pass, 0 fail, 34 skipped | job success |
| infra-smoke | 3 | pass | 308, 311, 306 | 310 | 44 of 44 pass | 44 of 44 pass |
| node-wiring-local (24) | 3 | pass | 22, 28, 39 | 27 | 45 pass, 0 skipped | 45 pass, 0 skipped |
| parity-layer2 (24) | 5 | pass | 21, 16, 25, 18, 17 | 24 | 24 pass, 0 skipped | 24 pass, 0 skipped |
| init-temp-home (24) | 1 | pass | 18 | 20 | gate PASS | gate PASS |
| contract | 1 | pass | 16 | 17 | binary-verify PASS, 0 checks registered | same |
| negative-proof, full (24) | 1 | pass | 579 | 586 | a, b1, b2 detected | same |
| node-hook-client 22 | 3 | pass | 58, 56, 59 | 56 | 1037 tests, 1036 pass, 1 skipped | same |
| node-hook-client 24 | 3 | pass | 54, 58, 60 | 54 | 1037 tests, 1036 pass, 1 skipped | same |
| node-package 22 | 3 | pass | 80, 57, 71 | 66 | 1024 tests, 1019 pass, 5 skipped | same |
| node-package 24 | 3 | pass | 72, 68, 53 | 59 | 1024 tests, 1019 pass, 5 skipped | same |
| node-wiring-e2e 22 | 3 | pass | 19, 20, 20 | 18 (Node 20) | 42 pass, 0 skipped | same |
| node-wiring-e2e 24 | 3 | pass | 26, 19, 17 | 19 | 42 pass, 0 skipped | same |
| latency 22 | 1 | pass, within budget | 31 | 32 | sync event p95 66.2 ms, limit 74 | p95 156.4 ms, over (report-only) |
| binary-verify with the published x64 0.12.1 binary | 1 | exit 2, as expected | 16 | - | `ERROR version 'version' subcommand failed` | - |

Doctests: 0 registered on both architectures.

## Coverage parity

- **Rust:** the 7314 test names in `junit.xml` are the same on x64 and arm64 in run 1. The 34 skipped include the 3 quarantined tests.
- **Node counts** are equal per suite and version. Tests skipped on both sides:
  - `node-hook-client`: `test_root_walk_windows_separators`.
  - `node-package`: 5 real-binary checks for claude, codex and opencode (#1053); also the whole files of `vnc-050 C11 headless smoke` and `vnc-050 R-21 compat matrix`, because that job has no server binary.
  - Wiring suites: the win32-only file; in `node-wiring-e2e` also the built-server file, which `node-wiring-local` runs.
- **TLS:** no skip names a TLS case or `openssl` on Node 22 or 24. The passing test names that match TLS, cert, pin or CA are as many as on x64 (50 in hook-client, 24 in package).
- **Model tests ran on arm64:**
  - `model-ensure` PASS in every `rust-test` job.
  - `rust-test-3` ran with `NEXTEST_SUCCESS_OUTPUT=final`; its uploaded `nextest.log` has 0 `ONNX model not found` and no test `SKIP`, in both dry runs.
  - Local control: the same search finds 16 messages with the model absent and 0 with it present.
  - JUnit durations in `pipeline_e2e` and `pipeline_seed_filter_e2e` are at least 0.35 s on arm64 and 0.58 s on x64, against 0.01 to 0.05 s for an early return (local). Exception: `test_model_absence_skip`, which only reads the flag.

## Tests from #1130 and #1136, first arm64 run

| Test | arm64 |
|---|---|
| `unimatrix-vector graph_rebuild::tests::test_rebuild_finds_entry_lost_by_hnsw_033` (fixture `tests/fixtures/graph-hnsw-0.3.3`) | pass 6 of 6, 0.11 to 0.13 s |
| `pipeline_seed_rate loss_rate_four_point_fixture` | pass 6 of 6, 0 of 2000 lost (limit 10) |
| `pipeline_seed_rate loss_rate_retains_terminal_active_head` | pass 6 of 6, 0 of 2000 lost |
| `pipeline_seed_rate loss_rate_superseded_but_active` | pass 6 of 6, 0 of 2000 lost |
| Unquarantined by #1136: `test_self_search_50_entries`, `test_compact_search_consistency`, `test_ac14_scenario_search_returns_non_empty_ranked_list` | pass |
| `graph_rebuild::tests::test_panic_in_rebuild_keeps_old_graph` | **fail 3 of 3** in run 1; pass 3 of 3 in run 2 with the changed test |

Loss counts were read from the logs of all six `rust-test` jobs.

**Timing margin.** Seed-rate checks take 77 to 80 s on arm64 (90 to 91 s on x64) against the 300 s stop. The slowest UDS test took 0.73 s, `test_idle_connection_timeout` 3.01 s; neither is slower than about twice x64. Short tests vary up to 0.5 s on either side. Margins inside the individual UDS deadline tests were not measured.

## Failure F-1: `test_panic_in_rebuild_keeps_old_graph`

- **Disposition:** test fault, same assertion strength (SPEC failure classes). To be fixed in nan-032. Not flaky.
- **Evidence:** `graph_rebuild_tests.rs:286` `precondition: the distance panics`, in all three jobs of run 1; x64 passes on the same commit.
- **Root cause:** the test makes the rebuild panic by inserting vectors of length 3. Only the x86 SIMD code of `DistDot` asserts this (`patches/anndists/src/dist/disteez.rs:104`, `dot <= 1.001`). arm64 uses `scalar_dot_f32` (`distances.rs:260`), which clamps to 0 and never panics. Forcing the scalar code on x64 gives the same failure at the same line.
- **Product under test:** the catch of a panicking rebuild has no architecture-specific code and works on arm64 (run 2).
- **Fix proven on the canary**, test file only: the panic now comes from an impossible `max_elements` in `new_graph`, which only the rebuild calls. The outcome and flag assertions are unchanged, and the test now also checks that the old graph still answers. Removing `catch_unwind` makes the new test fail. It follows #6170: no production hook. The panic is now at the start of the build, no longer in an insert; both are inside the same `catch_unwind`.
- **D-023:** does not apply, because no shipped file changes.
- **Related product difference, not fixed:** `DistDot` rejects vectors that are not unit length on x86 and silently returns distance 0 on arm64. Known since #4277 (GH #552). If this were treated as the defect, it would be **not trivial**: condition 4 fails, since the fix is in `patches/`.

## Not repeated after the fix

The fix changes one file, `crates/unimatrix-vector/src/graph_rebuild_tests.rs`, which is compiled only into the `unimatrix-vector` test binary. Only `rust-test` uses it.

| Not repeated | Reason |
|---|---|
| build-release, infra-smoke, init-temp-home, node-wiring-local, parity-layer2, contract, negative-proof, wrong-arch check | the release binary does not contain the file |
| node-hook-client, node-package, node-wiring-e2e, latency | run no Rust code |

Commits A and B were made on the delivery branch during this dry run and are not in it. The first arm64 pass over them is the T1 run of commit C.

## Differences from ARCH 9.1

- The Rust and server jobs run `actions/setup-python` 3.11 before `t1-provision`, the order commit C introduces. So `ort-install` with the image's own Python 3.10 was not tried.
- Run 2 contains only the three `rust-test` jobs.

## Cache

- arm64 release cache: `v0-rust-t1-release-Linux-arm64-4de63eeb-f213778e`, id 12784772716, **422,430,114 bytes** (402.9 MiB). The x64 one on `main` is 444,225,596 bytes.
- No arm64 `t1-dev` entry was saved.

| Step | Result |
|---|---|
| List for the branch ref after run 1 and its T1 run | only id 12784772716 |
| Delete by id | done |
| List again | empty; full list differs only by that id |
| List for the branch ref after run 2 and its T1 run | empty |
| `just ci-cache-usage` at 14:30Z | `refs/heads/main entries=7 bytes=2023416984`, the same as before the dry run |

Remote and local branch and the temporary worktree are deleted. No `canary/*` ref is left.
