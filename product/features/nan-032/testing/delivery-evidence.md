# nan-032 delivery evidence

## Full T1 run of commit C

Recorded 2026-12-26T15:23:46Z from the job logs and artifacts of the run.

- Run [51965462602](https://github.com/dug-21/unimatrix/actions/runs/51965462602), attempt 1, event `push`, commit 31012bbe53a35cdea4b755f43513441e33bb7381, created 2026-12-26T15:05:10Z, conclusion `success`, 45 of 45 cells `success`.
- `just t1-evidence` with HEAD at that commit: exit 0, `PASS run=51965462602 attempt=1 ... ci_machinery=changed`; 15 arm64 rows (14 gating, 1 report-only), all `success`.
- Duration line: `T1 15.3 min (limit 20, full negative-proof), cache cold (build warm, build-arm64 cold)`. Not a warm run, so it is not evidence for AC-12.
- Source of `scripts/ci/test/fixtures/gh-run-view-jobs.json` (commit D).

This is the run of commit C, not of the final HEAD. ACs that name the delivery HEAD need the final run cited again.

### Runner architecture (AC-01, AC-02)

`runner job=...` line in the log of each gating arm64 cell: 14 of 14 `found=arm64`.

| Job ID | Cell | Line | Job time (s) |
|---|---|---|---|
| 160668201429 | build-arm64 | `runner job=build-arm64 expected=arm64 found=arm64` | 279 |
| 160668201531 | rust-test-arm64 | `runner job=rust-test-arm64 expected=arm64 found=arm64` | 373 |
| 160668202197 | node-wiring-e2e-arm64 (os=ubuntu-22.04-arm, node=22) | `runner job=node-wiring-e2e-arm64 expected=arm64 found=arm64` | 25 |
| 160668202211 | node-hook-client-arm64 (os=ubuntu-22.04-arm, node=24) | `runner job=node-hook-client-arm64 expected=arm64 found=arm64` | 56 |
| 160668202247 | node-hook-client-arm64 (os=ubuntu-22.04-arm, node=22) | `runner job=node-hook-client-arm64 expected=arm64 found=arm64` | 60 |
| 160668202303 | node-package-arm64 (os=ubuntu-22.04-arm, node=24) | `runner job=node-package-arm64 expected=arm64 found=arm64` | 80 |
| 160668202450 | node-wiring-e2e-arm64 (os=ubuntu-22.04-arm, node=24) | `runner job=node-wiring-e2e-arm64 expected=arm64 found=arm64` | 17 |
| 160668202455 | node-package-arm64 (os=ubuntu-22.04-arm, node=22) | `runner job=node-package-arm64 expected=arm64 found=arm64` | 74 |
| 160669990819 | infra-smoke-arm64 | `runner job=infra-smoke-arm64 expected=arm64 found=arm64` | 307 |
| 160669990851 | contract-arm64 | `runner job=contract-arm64 expected=arm64 found=arm64` | 16 |
| 160669990859 | node-wiring-local-arm64 | `runner job=node-wiring-local-arm64 expected=arm64 found=arm64` | 28 |
| 160669990942 | negative-proof-arm64 | `runner job=negative-proof-arm64 expected=arm64 found=arm64` | 587 |
| 160669990950 | parity-layer2-arm64 | `runner job=parity-layer2-arm64 expected=arm64 found=arm64` | 21 |
| 160669990997 | init-temp-home-arm64 | `runner job=init-temp-home-arm64 expected=arm64 found=arm64` | 24 |

- `negative-proof-arm64` prints the line twice, because it provisions twice. The report-only `latency` arm64 cell (160668202292) prints `expected=arm64,x64 found=arm64`.
- All 30 other cells print `found=x64`.

### Suite results, arm64 against x64

| Suite | arm64 | x64 |
|---|---|---|
| rust-test | 7314 tests, 0 failures | same |
| infra-smoke | 44 of 44 passed | same |
| node-wiring-local (24) | 45 pass, 0 skipped | same |
| parity-layer2 (24) | 24 pass, 0 skipped | same |
| negative-proof (24) | a, b1, b2 detected (full proof) | job success |
| init-temp-home (24) | gate PASS | job success |
| contract | gate PASS, 0 contract checks registered | job success |
| node-hook-client 22, 24 | 1036 pass, 1 skipped, each | same |
| node-package 22, 24 | 1019 pass, 5 skipped, each | same |
| node-wiring-e2e 22, 24 | 42 pass, 0 skipped, each | same |

- Node counts are the sums of the per-file counts. A file skipped as a whole is not in them: in the arm64 logs, `node-package` skips the compat matrix and the headless smoke (no server binary), and `node-wiring-e2e` skips the Linux local case (no server binary) and the `.cmd` case (win32 only).
- TLS cases executed: `hook-client/ca-trust-tls.test.js` has 46 pass, 0 skipped in both `node-hook-client-arm64` cells.
- Node versions printed in the arm64 matrix cells: v22.24.0 and v24.24.0.

### Binary of the same run (AC-04)

| Job ID | arm64 consumer | Line |
|---|---|---|
| 160669990819 | infra-smoke-arm64 | `T1-GATE binary-verify PASS sha=31012bbe53a35cdea4b755f43513441e33bb7381 version=0.12.1` |
| 160669990851 | contract-arm64 | `T1-GATE binary-verify PASS sha=31012bbe53a35cdea4b755f43513441e33bb7381 version=0.12.1` |
| 160669990859 | node-wiring-local-arm64 | `T1-GATE binary-verify PASS sha=31012bbe53a35cdea4b755f43513441e33bb7381 version=0.12.1` |
| 160669990942 | negative-proof-arm64 | `T1-GATE binary-verify PASS sha=31012bbe53a35cdea4b755f43513441e33bb7381 version=0.12.1` |
| 160669990950 | parity-layer2-arm64 | `T1-GATE binary-verify PASS sha=31012bbe53a35cdea4b755f43513441e33bb7381 version=0.12.1` |
| 160669990997 | init-temp-home-arm64 | `T1-GATE binary-verify PASS sha=31012bbe53a35cdea4b755f43513441e33bb7381 version=0.12.1` |

The six x64 consumers print the same PASS line. `binary-verify` compares commit and version, not architecture. The download step of each arm64 consumer names `t1-server-linux-ARM64`, that of each x64 consumer `t1-server-linux-X64`:

| Artifact | `unimatrix` size (bytes) | ELF machine (`readelf -h`) | `build-info.json` |
|---|---|---|---|
| t1-server-linux-ARM64 | 39680248 | AArch64 | sha 31012bbe, dirty false, built 2026-12-26T15:10:00Z |
| t1-server-linux-X64 | 40147200 | Advanced Micro Devices X86-64 | sha 31012bbe, dirty false, built 2026-12-26T15:08:30Z |

### Reports of both architectures (AC-05)

Downloaded with one `gh run download 51965462602`. All non-empty; contents differ between the architectures.

| Artifact | File | Bytes | Content |
|---|---|---|---|
| t1-rust-test-junit-ARM64 | junit.xml | 1309972 | 7314 tests, 0 failures, started 15:09:29Z |
| t1-rust-test-junit-X64 | junit.xml | 1309972 | 7314 tests, 0 failures, started 15:09:58Z |
| t1-infra-smoke-ARM64 | smoke-report.json, smoke-timing.json | 414714, 5221 | 44 of 44 passed |
| t1-infra-smoke-X64 | smoke-report.json, smoke-timing.json | 414683, 5218 | 44 of 44 passed |

The two junit files have equal size but different SHA-256 (9dac63f9..., 16171783...), run UUIDs and times.

Other artifacts of the run: `t1-gates`, `latency-ubuntu-latest`, `latency-windows-latest`, `latency-ubuntu-22.04-arm`.

### Python for ort-install on arm64 (AC-06)

From `build-arm64` (160668201429):

```
15:05:51.0146 start-action actions/setup-python@a26af69b... id=provision.__actions_setup-python
15:05:51.1399 Successfully set up CPython (3.11.18)
15:05:51.1495 end-action ... outcome=success
15:05:51.1520 Run just ort-install
15:05:51.1550   pythonLocation: /opt/hostedtoolcache/Python/3.11.18/arm64
15:05:52.5481 T1-GATE ort-install PASS installed /usr/local/lib/libonnxruntime.so
```

- All 8 arm64 jobs that run `ort-install` (build, rust-test and the six binary consumers) have this order, and their `ort-install` step has the same `pythonLocation`.
- On x64 the added `setup-python` step is `skipped` in all 9 jobs that run `ort-install`.
- Limit: the log shows the interpreter through the step environment (`pythonLocation`, `LD_LIBRARY_PATH`). `ort-install` does not print which `python3` it runs, so the path is not shown by the script itself.

### ci-selftest count (AC-15)

| Where | Node | Result |
|---|---|---|
| Job 160668201932 of this run (commit C, before the recapture) | 24.24.0 | 433 tests, 433 pass, 0 fail, 0 skipped |
| Local, commit C plus the recaptured fixture | 18.20.8 | 433 tests, 433 pass, 0 fail, 0 skipped |

Above the 362 floor. The Node 24 count with the recaptured fixture comes from the T1 run of commit D. The empty-match part of AC-15 is not checked here.

## Cache records (AC-25, AC-28)

From `just ci-cache-usage`. The two purge records and the first reading of the third were given to this file by the delivery leader; the third was read again at Stage 3c with the same result.

| Record | Date (UTC) | HEAD | Open PRs | Entries | Bytes | Per ref |
|---|---|---|---|---|---|---|
| before purge | 2026-12-26T13:50:40Z | e0aff85e | #1141, #1052 | 42 | 11551251207 | not recorded |
| after purge | 2026-12-26T13:54:57Z | `e0aff85e` | #1141, #1052 | 7 | 2023416984 | all on `main` |
| pre-AC-12 | 2026-12-26T16:55:47Z | de4210a7 | #1141, #1052 | 11 | 3397164459 | `main` 7 / 2023416984; `bugfix/1121-purge-safety` 3 / 951310560; `feature/nan-032` 1 / 422436915 |

- The purge deleted 35 entries, 9527834223 bytes. This equals the list made before it (`agents/nan-032-agent-3-cache-cleanup-report.md`: keep 7, delete 35), and the bytes add up: 2023416984 + 9527834223 = 11551251207.
- Cache list at Stage 3c: the 7 `main` entries were all created before the purge (the newest 2026-12-26T01:33:23Z), so the purge and the later clean-ups deleted none of them. The other 4 entries were all created after it (from 14:55:05Z), so nothing older is left on another ref.
- Neither open PR had a cache at the purge.
- Deleted entry ids (35): listed under "Purge apply output" below.
- The third record of AC-28 (after merge) is still to be taken.

## T1 run of de4210a7 (Stage 3c)

- T1 run [51978687960](https://github.com/dug-21/unimatrix/actions/runs/51978687960), attempt 1, 45 of 45 cells `success`. `just t1-evidence`: exit 0, `T1-GATE t1-evidence PASS run=51978687960 attempt=1 sha=de4210a782490fff983c8ea4d02b0bbb72273d52 ci_machinery=changed`.
- `T1 13.0 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1`. Both build logs show `full match: true`.
- `T1-GATE t1-macos-status PASS run=51978687751 attempt=1 sha=de4210a782490fff983c8ea4d02b0bbb72273d52`.
- Counts, runner lines and artifacts: `testing/RISK-COVERAGE-REPORT.md`.

### macOS leg times (AC-22)

`Run just t1-macos-leg` step times. Limit 270 s in the script, 300 s for the step.

| Run | Commit | Leg 22 (s) | Leg 24 (s) |
|---|---|---|---|
| 51958496471 | fb819987 (commit A) | 126 | 138 |
| 51960230270 | b35b6684 | 122 | 111 |
| 51961967203 | de2ae687 | 119 | 115 |
| 51971875879 | d85ab137 | 125 | 123 |
| 51976966591 | 892d904e | 105 | 102 |
| 51978687751 | de4210a7 | 122 | 124 |

Runs 51965462547 and 51967738000 got no runner. Leg 22 stays below the 200 s at which the limits would be raised.

### All T1 runs of the delivery branch (AC-12, R-09)

Every run is attempt 1 and ran every job, with the full `negative-proof`.

| Run | Commit | Result | Minutes | Cache (build / build-arm64) | Red cells besides the verdict |
|---|---|---|---|---|---|
| 51958496485 | fb819987 (A) | success | 14.0 | warm / no job | - |
| 51960230322 | b35b6684 (B) | success | 13.8 | warm / no job | - |
| 51961967308 | de2ae687 | failure | 14.1 | warm / no job | `ci-selftest` CP-2, fixed in a2f6dca3 |
| 51965462602 | 31012bbe (C) | success | 15.3 | warm / cold | - |
| 51967738142 | 42ac974d (D) | failure | 15.1 | warm / warm | `rust-test-arm64`, #1143, fixed in e58c5d4a (D-041) |
| 51971875914 | d85ab137 | success | 13.6 | warm / warm | - |
| 51976966622 | 892d904e | success | 14.2 | warm / warm | - |
| 51978687960 | de4210a7 | success | 13.0 | warm / warm | - |

In run 51978687960 `negative-proof-arm64` (581 s) started 5 s after `build-arm64` ended. `rust-test-arm64` took 242 s, far below the 12 minutes of #6234.

## Purge apply output (AC-25, `just ci-cache-purge apply`, 2026-12-26T13:54Z, HEAD e0aff85e, open PRs #1141 and #1052)

```
node scripts/ci/ci-cache.js purge "apply"
open PR 1141 dug-21/unimatrix bugfix/1083-http-client-type
open PR 1052 dug-21/unimatrix chore/pin-setup-python-release
keep id=12707441095 ref=refs/heads/main bytes=145284835 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
keep id=12765264256 ref=refs/heads/main bytes=126684416 key=v0-rust-t1-dev-Linux-x64-15717a45-f213778e
keep id=12765309074 ref=refs/heads/main bytes=376010174 key=v0-rust-t1-clippy-Linux-x64-15717a45-f213778e
keep id=12765333269 ref=refs/heads/main bytes=444225596 key=v0-rust-t1-release-Linux-x64-15717a45-f213778e
keep id=12707255039 ref=refs/heads/main bytes=372470255 key=v0-rust-t1-clippy-Linux-x64-15717a45-5e6e42ff
keep id=12707162624 ref=refs/heads/main bytes=126707848 key=v0-rust-t1-dev-Linux-x64-15717a45-5e6e42ff
keep id=12707323877 ref=refs/heads/main bytes=432033860 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12769389682 ref=refs/heads/bugfix/1121-purge-safety bytes=126675792 key=v0-rust-t1-dev-Linux-x64-15717a45-ed775f4a
delete id=12769442960 ref=refs/heads/bugfix/1121-purge-safety bytes=444211076 key=v0-rust-t1-release-Linux-x64-15717a45-ed775f4a
delete id=12769407319 ref=refs/heads/bugfix/1121-purge-safety bytes=375993890 key=v0-rust-t1-clippy-Linux-x64-15717a45-ed775f4a
delete id=12758568010 ref=refs/heads/bugfix/1099-hnsw-unreachable bytes=376008452 key=v0-rust-t1-clippy-Linux-x64-15717a45-f213778e
delete id=12758537168 ref=refs/heads/bugfix/1099-hnsw-unreachable bytes=126694324 key=v0-rust-t1-dev-Linux-x64-15717a45-f213778e
delete id=12758620921 ref=refs/heads/bugfix/1099-hnsw-unreachable bytes=444231541 key=v0-rust-t1-release-Linux-x64-15717a45-f213778e
delete id=12652917260 ref=refs/heads/bugfix/1088-slug-bound-bundle-token bytes=145284848 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12652644545 ref=refs/heads/bugfix/1088-slug-bound-bundle-token bytes=126686438 key=v0-rust-t1-dev-Linux-x64-15717a45-5e6e42ff
delete id=12652932438 ref=refs/heads/bugfix/1088-slug-bound-bundle-token bytes=432019522 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12652771944 ref=refs/heads/bugfix/1088-slug-bound-bundle-token bytes=372505652 key=v0-rust-t1-clippy-Linux-x64-15717a45-5e6e42ff
delete id=12647902282 ref=refs/heads/bugfix/1084-topic-delivery-counter-race bytes=82983062 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12647206891 ref=refs/heads/bugfix/1084-topic-delivery-counter-race bytes=126714195 key=v0-rust-t1-dev-Linux-x64-15717a45-5e6e42ff
delete id=12670025473 ref=refs/heads/feature/nan-031 bytes=145284810 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12669795976 ref=refs/heads/feature/nan-031 bytes=126709716 key=v0-rust-t1-dev-Linux-x64-15717a45-5e6e42ff
delete id=12670019006 ref=refs/heads/feature/nan-031 bytes=431977998 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12669898844 ref=refs/heads/feature/nan-031 bytes=372492940 key=v0-rust-t1-clippy-Linux-x64-15717a45-5e6e42ff
delete id=12690633290 ref=refs/heads/canary/nan-031-main bytes=145284813 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12690334999 ref=refs/heads/canary/nan-031-main bytes=126707527 key=v0-rust-t1-dev-Linux-x64-15717a45-5e6e42ff
delete id=12690578813 ref=refs/heads/canary/nan-031-main bytes=432010050 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12690401388 ref=refs/heads/canary/nan-031-main bytes=372465675 key=v0-rust-t1-clippy-Linux-x64-15717a45-5e6e42ff
delete id=12690654737 ref=refs/heads/canary/nan-031-same bytes=145284825 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12690717624 ref=refs/heads/canary/nan-031-same bytes=431980433 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12690468383 ref=refs/heads/canary/nan-031-same bytes=126704328 key=v0-rust-t1-dev-Linux-x64-15717a45-5e6e42ff
delete id=12690542510 ref=refs/heads/canary/nan-031-same bytes=372485440 key=v0-rust-t1-clippy-Linux-x64-15717a45-5e6e42ff
delete id=12690199622 ref=refs/heads/canary/nan-031-06-macos-unassigned bytes=145284824 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12690082327 ref=refs/heads/canary/nan-031-06-macos-unassigned bytes=431968320 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12690042880 ref=refs/heads/canary/nan-031-06-macos-unassigned bytes=372484943 key=v0-rust-t1-clippy-Linux-x64-15717a45-5e6e42ff
delete id=12688557428 ref=refs/heads/canary/nan-031-06-macos-unassigned bytes=126701416 key=v0-rust-t1-dev-Linux-x64-15717a45-5e6e42ff
delete id=12689276233 ref=refs/heads/canary/nan-031-02-install-layout bytes=82983066 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12688991046 ref=refs/heads/canary/nan-031-01-mcp-response bytes=145284817 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12689094405 ref=refs/heads/canary/nan-031-01-mcp-response bytes=431983621 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12688933840 ref=refs/heads/canary/nan-031-05-hung-file bytes=145284838 key=t1-model-v1-5b07cb41998560a61f067077eaeb822a5476cf9f2427f04dc5d58ba172444ad0
delete id=12688881569 ref=refs/heads/canary/nan-031-02-install-layout bytes=431969878 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12688863475 ref=refs/heads/canary/nan-031-05-hung-file bytes=432003189 key=v0-rust-t1-release-Linux-x64-15717a45-5e6e42ff
delete id=12688854624 ref=refs/heads/canary/nan-031-05-hung-file bytes=372487964 key=v0-rust-t1-clippy-Linux-x64-15717a45-5e6e42ff
keep entries=7 bytes=2023416984
delete entries=35 bytes=9527834223
T1-GATE ci-cache-purge PASS deleted=35 bytes=9527834223 kept=7
```

## Rebase after Gate 3c

At PR time `main` required an up-to-date branch and had moved (#1141 and its retro, `9e07c1a5`), so `feature/nan-032` was rebased onto it, without conflicts. Commit ids cited in this feature's records before that point (for example `31012bbe`, `42ac974d`, `d85ab137`, `de4210a7`) are pre-rebase ids. Under `.github/`, `scripts/ci/` and `justfile`, the rebase brought in only `scripts/ci/rust-size-baseline.json`, so no canary was repeated (K1, K2, K4, K5 not re-run for that reason). T1 run 51985973471 on the rebased `08f9c593` succeeded. The warm runs and `just t1-evidence` for the final HEAD are posted on PR #1152.

## After merge (AC-20, AC-26 merged case, AC-28)

`just ci-cache-usage`, 2026-12-26T22:52:56Z, `main` at `47427756`, open PRs #1153 and #1052. Taken after merge-push T1 run 52019048027 (success) and `pr-cache-clean` run 52019046529 (success) finished.

| Record | Time (UTC, 2026-12-26) | SHA | Entries | Bytes |
|---|---|---|---|---|
| before purge | 13:50:40 | e0aff85e | 42 | 11551251207 |
| after purge | 13:54:57 | e0aff85e | 7 | 2023416984 |
| after merge | 22:52:56 | 47427756 | 12 | 3820697532 |

After merge, per ref: `main` 8 entries / 2445857640 bytes; `bugfix/1121-purge-safety` 4 / 1374839892.

Merged-PR clean-up: `T1-GATE ci-cache-pr-close PASS pr=1152 deleted=1 bytes=422436915`; no `feature/nan-032` entry remains.

AC-20: `feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)` is on `main` once (`eee14368`), with no other `!:` subject among this PR's commits.

Posted: https://github.com/dug-21/unimatrix/issues/1133#issuecomment-8105483075. macOS on `47427756`: PASS (run 52019047988). `just t1-evidence` on main: PASS run=52019048027, 16.6 min, cache cold on build-arm64 (first arm64 build on `main`; not an AC-12 run). Final-HEAD warm runs (AC-12): https://github.com/dug-21/unimatrix/pull/1152#issuecomment-8100445042
