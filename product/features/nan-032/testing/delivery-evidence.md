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
