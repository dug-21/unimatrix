# nan-032 canaries K1, K2, K4, K5 and the cache clean-up proof (ARCH 9.3, 9.4, 9.6)

Base of every canary: D = 42ac974d (`feature/nan-032`), T1 run 51967738142. There is no K3. Nothing here is merged.

## Expected, written 2026-12-26T15:27:37Z, before any push

| ID | Branch, commit | Change | Expected |
|---|---|---|---|
| K1 | `canary/nan-032-k1` 7f1836bf | New unit test in `unimatrix-core/src/error.rs` under `cfg(target_arch = "aarch64")` that panics | `rust-test` success, `rust-test-arm64` failure, every other gate success; `T1-GATE t1-verdict FAIL results failing: rust-test-arm64`; `just t1-evidence` exit 1 naming `rust-test-arm64` |
| K2 | `canary/nan-032-k2` 3744e9c7 | One existing case in `hook-client/session-id.test.js` fails if platform `linux`, arch `arm64`, Node major 22. No case added | `node-hook-client` success in all 4 cells; `node-hook-client-arm64` node=22 failure, node=24 success; every other gate success; `T1-GATE t1-verdict FAIL results failing: node-hook-client-arm64`; `just t1-evidence` exit 1 naming the node=22 cell only |
| K4, queued | `canary/nan-032-k4` e2411d58, draft PR to `main` | `build-arm64` `runs-on: canary-nan-032-no-such-runner` | All other jobs that do not need `build-arm64` success; `build-arm64` queued and visible in the PR's check list; `t1 / t1-verdict` not reported; merge blocked; `just t1-evidence` exit 1, `T1 still running on HEAD (run <id>)` |
| K4, cancelled | same run | Run cancelled by hand | `T1-GATE t1-verdict FAIL results failing:` `build-arm64` and infra-smoke-arm64, init-temp-home-arm64, node-wiring-local-arm64, parity-layer2-arm64, contract-arm64, negative-proof-arm64, no x64 id; line `build-arm64 failed: consumers skipped:` with these six; `just t1-evidence` exit 1 |
| K5, stand-in | `canary/nan-032-main` eb958a68 | D plus the main-branch name in 4 places and `main-pin.test.js` | Diff to D is those 5 files, byte equal to D after replacing the name back; `ci-selftest` green; T1 full run green (`no before sha`) |
| K5, docs-only | `canary/nan-032-docs` c95dd9a6 (stand-in plus one line in SCOPE.md) | Docs-only | Only `scope` and `t1-verdict` run, every other job skipped, arm64 included; `T1-GATE t1-verdict SCOPE-SKIP base=eb958a68...`; `t1 / t1-verdict` green; `just t1-evidence` exit 3 |
| AC-24 | all five refs, before any seed or close | | No Rust cache entry (`v0-rust-*`) on the ref |
| AC-26 | K4 PR, last | Seed workflow, base changed to the stand-in, close | `T1-GATE ci-cache-pr-close PASS pr=<n> deleted=2`; only the two seed entries gone; the log shows checkout of the base branch |

The macOS runs of all canaries are cancelled by hand; they prove nothing here.

## Status 2026-12-26T15:40:42Z: stopped before the first push

Base run 51967738142 (D, 42ac974d) is **red**, so no canary was pushed, no PR opened and no cache touched. `rust-test-arm64` (job 160675448735) and therefore `t1-verdict` failed; the other 43 cells are green.

- Failing test: `unimatrix-server::import_integration test_import_slug_live_pid_hard_errors_no_vector_write`, `import_integration.rs:1780`, `assertion failed: is_unimatrix_process(pid)`. 7313 of 7314 passed.
- D changes only a JSON fixture and documents against commit C, whose `rust-test-arm64` passed (run 51965462602). The test and `pidfile.rs` are not changed by nan-032.
- Likely cause: a race in the test. It reads `/proc/<pid>/cmdline` once, right after `spawn()`. Linux can still return an empty file then, and `is_unimatrix_process` answers `false`.
- Measured outside the repository with a small program that spawns a copy of `sleep` named `unimatrix` and makes the same check at once (x64, 16 CPUs): false in 2847 of 3000 spawns when idle, and in 8463 of 12000 under load. The file was empty in all but 5 of these cases. The check always became true, at the latest after 36 ms. The real test runs `is_process_alive` between spawn and check, which normally hides the race.
- Not shown: the real test failing locally, or an empty `cmdline` in the failed CI job.

The prepared commits above are based on D. If D changes they are rebuilt, and the commit ids in the expected table change.

## Second round: base d85ab137, written 2026-12-26T16:13:37Z, before any push

New base B = d85ab137 (D plus the D-041 test fix and documents). Its T1 run 51971875914 is `success`. The five commits were rebased on it with the same changes. The expected results in the table above are unchanged except for the commits:

| Canary | Commit | Parent |
|---|---|---|
| K1 `canary/nan-032-k1` | 05a807ce | d85ab137 |
| K2 `canary/nan-032-k2` | 78722783 | d85ab137 |
| K4 `canary/nan-032-k4` | f6de43c3 | d85ab137 |
| K5 stand-in `canary/nan-032-main` | 71abf1e1 | d85ab137 |
| K5 docs-only `canary/nan-032-docs` | 34e93b7c | 71abf1e1 (so expected `SCOPE-SKIP base=71abf1e1...`) |

- Byte check: the diff B to stand-in lists `t1-macos.yml`, `t1.yml`, `change-base.sh`, `t1-runs.js`, `main-pin.test.js`; each equals B's version byte for byte after replacing the name back.
- `just ci-selftest` on the stand-in and on K4: 433 of 433 pass (Node 18, local).

### Runs (pushed 2026-12-26T16:13Z)

| Canary | T1 run | macOS run (cancelled by hand) |
|---|---|---|
| K1 | 51973601374 | 51973601324 |
| K2 | 51973604827 | 51973604737 |
| K4 | 51973608307 | 51973608301 |
| K5 stand-in | 51973612528 | 51973612470 |
| K5 docs-only | 51973616330 | 51973616212 |

### K5 docs-only, observed: as expected

- Run 51973616330 (34e93b7c), `success`. 33 jobs listed: `scope` and `t1-verdict` success, 31 skipped, all 12 rows with an arm64 suite included (11 `-arm64` ids and the unexpanded `latency` matrix).
- `T1-GATE t1-verdict SCOPE-SKIP base=71abf1e1e47b709345015dff38e1d2a05f306bb0 reason=all 1 path(s) allowlisted`.
- `just t1-evidence` in that checkout: `CI machinery unchanged`, `T1-GATE t1-evidence SCOPE-SKIP run=51973616330 attempt=1 sha=34e93b7c... base=71abf1e1...`, exit 3.
- Capture for commit E: same 33 job names, gate names and keys as the synthetic fixture, without its `synthetic` key. With the capture in place, `just ci-selftest` in the throwaway checkout passes 433 of 433.

### K1, observed: as expected

Run 51973601374: 43 of 45 cells success. `rust-test` success; `rust-test-arm64` (job 160694088230) failed on `unimatrix-core error::tests::test_canary_nan_032_k1_fails_on_aarch64` only (7314 of 7315 passed). `T1-GATE t1-verdict FAIL results failing: rust-test-arm64`. `just t1-evidence` exit 1, blockers: the run, `t1 / rust-test-arm64`, `t1 / t1-verdict`.

### K2, observed: as expected

Run 51973604827: 43 of 45 cells success. All four `node-hook-client` cells and `node-hook-client-arm64` node=24 success; node=22 (job 160693984898) failed with `CANARY nan-032 K2: deliberate failure on linux arm64 Node 22`. `T1-GATE t1-verdict FAIL results failing: node-hook-client-arm64`. `just t1-evidence` exit 1, blockers: the run, `t1 / node-hook-client-arm64 (os=ubuntu-22.04-arm, node=22)`, `t1 / t1-verdict`.

### K5 stand-in, observed: as expected

Run 51973612528: 45 of 45 cells success, `T1-GATE t1-verdict PASS 30 gates success`.

### K4 queued, observed 2026-12-26T16:28Z: as expected except for one red x64 job

Run 51973608307, draft PR #1149.

- `build-arm64` queued since 16:14:01Z and shown as `pending` in the PR's check list. `t1 / t1-verdict` not reported: `gh pr checks 1149 --required` says `no required checks reported`. PR state `BLOCKED`; the branch protection asks for this one check and no approvals.
- `just t1-evidence`: `BLOCKER: T1 still running on HEAD (run 51973608307)`, exit 1.
- 36 cells success. The six consumers of `build-arm64` are not listed yet.
- **Not expected: `negative-proof` (x64, job 160695242748) failed.** `T1-GATE negative-proof ERROR a control did not PASS (rc=1)`. The control is an unmodified `infra-smoke`: 42 passed, 1 failed, 1 error. `test_server_process_cleanup` and `test_cold_start_search_equivalence` both got no reply within the harness's 10 s while the server was starting.
- The K4 change is one `runs-on` line of `build-arm64`; this job does not use it. In the same run the `infra-smoke` job passed the same suite with the same x64 binary, at the same time (16:18 to 16:23Z). `negative-proof` passed on K1, K2, the stand-in and B.
- In the newest 100 T1 runs this is the only `negative-proof` failure (72 passes); `infra-smoke` has none (73 passes). Cause not found: the job uploads no report and prints only the last 40 lines of the control.

### AC-24, cache list at 2026-12-26T16:34Z

11 entries: `main` 7, `bugfix/1121-purge-safety` 3, `feature/nan-032` 1, the same as before the push. None on a `canary/*` ref or on `refs/pull/1149/merge`. Final for K1, K2 and both K5 branches. For K4 the list is repeated before the seed.

### Stopped 2026-12-26T16:39:58Z

K4 has not been cancelled: the cancelled verdict would also name `negative-proof`, against the expected "no x64 id". Open: K4 cancelled state, AC-26, clean-up. All five branches, the draft PR and the queued run are left as they are.

### K4 cancelled, observed 2026-12-26T16:43Z: red as required, two deviations

Run 51973608307 cancelled at 16:42:14Z; verdict job 160704747559.

- `T1-GATE t1-verdict FAIL results failing: build-arm64,infra-smoke-arm64,init-temp-home-arm64,node-wiring-local-arm64,parity-layer2-arm64,contract-arm64,negative-proof,negative-proof-arm64`. `t1 / t1-verdict` is red on PR #1149.
- `just t1-evidence` exit 1, 10 blockers: the run, `build-arm64`, its six consumers, `negative-proof`, `t1-verdict`.
- Raw `needs`: `build-arm64` and its six consumers `cancelled`, `negative-proof` `failure`, every other gate `success`. Verdict: `cache unknown (build warm, build-arm64 unknown)`.
- **Deviation 1 (D-042):** the verdict also names x64 `negative-proof`. Flake #1150.
- **Deviation 2 (no register row yet):** expected `build-arm64 failed: consumers skipped:` with the six ids; printed `build-arm64 failed: consumers skipped: none`. When the run is cancelled GitHub reports the consumers as `cancelled`, and `t1-verdict.js` lists only gates with the result `skipped`. Selftest VA-6 sets `build-arm64` to `cancelled` but keeps its consumers `skipped`, so it does not cover this. The exit code and the marker are right; only this information line is wrong. The filter on `skipped` is also in `main`.

AC-24, repeated for K4 before the seed: 0 entries on each of the five canary refs and on `refs/pull/1149/merge`; 11 entries in total, as before.

Stopped 2026-12-26T16:43:47Z before the seed because of deviation 2. Open: AC-26 and clean-up.

D-043: deviation 2 is accepted. The expected line was wrong for a cancelled run; the code matches ARCH 6.3. Follow-up #1151.

## AC-26, expected, written 2026-12-26T16:44:32Z before the push

Seed commit b2bbb596 on `canary/nan-032-k4` adds `canary-cache-seed.yml`. Its push run saves one entry on `refs/heads/canary/nan-032-k4`, its pull_request run one on `refs/pull/1149/merge`. After the base is changed to `canary/nan-032-main` (71abf1e1) and the PR closed: `pr-cache-clean` runs, checks out the base branch and prints `T1-GATE ci-cache-pr-close PASS pr=1149 deleted=2 bytes=<sum>`; only these two ids are gone.

### AC-26, observed: as expected

- Seed runs 51977342580 (push) and 51977348290 (pull_request), both success. T1 run 51977342674 and macOS run 51977342512 of the seed commit cancelled and finished before the list. Seed entries: 12789442416 on `refs/heads/canary/nan-032-k4`, 12789441718 on `refs/pull/1149/merge`, 1244 bytes each.
- Base changed to `canary/nan-032-main`; the PR was mergeable. List A 16:45:41Z: 13 entries. PR closed 16:45:42Z.
- `pr-cache-clean` run [51977483425](https://github.com/dug-21/unimatrix/actions/runs/51977483425), created 16:45:44Z, success. It checked out `canary/nan-032-main` at 71abf1e1, the base commit, and printed `T1-GATE ci-cache-pr-close PASS pr=1149 deleted=2 bytes=2488`.
- List B 16:46:25Z: 11 entries. A minus B is exactly the two seed ids; nothing else was deleted or added.
- T1 run 51976966622 on `feature/nan-032` (892d904e) was in progress during this; it changed no entry between the lists.

### Clean-up, 2026-12-26T16:47:10Z

- PR #1149 is closed, `mergedAt` null.
- Each of the five refs had 0 caches before its branch was deleted (with `gh api`). `git ls-remote --heads origin 'canary/*'` is empty. Local branches and the five worktrees are removed. The stand-in commit is not an ancestor of the feature HEAD.
- `just ci-cache-usage`: 11 entries, 3397164459 bytes, the same as before the first push. Used: five branches and one draft PR.

### Freshness

`git diff --name-only d85ab137 a3e0e921 -- scripts/ci .github justfile` lists only `scripts/ci/test/fixtures/scope-skip-run.json`, the allowed exception. No canary needs repeating. Check again on the merge candidate.

### Summary

| AC | Result |
|---|---|
| AC-07 | Shown by K1 and K2 |
| AC-10 | Shown by K5 |
| AC-24 | Shown on K1, K2, K4 and both K5 branches. The first K4 list before the seed is the proof; the seed entries are not Rust caches |
| AC-26 | Shown for a PR closed without merging. The merged case is first seen when this feature's PR merges |

Deviations: D-042 (extra x64 `negative-proof` red, #1150) and D-043 (consumer line on a cancelled run, #1151). The #1150 failure was not seen in any other completed canary run.
