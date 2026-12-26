# Risk Coverage Report: nan-032

Stage 3c, HEAD de4210a7, 2026-12-26. Selftest ids are those of `test-plan/`.

## Coverage Summary

| Risk ID | Risk | Test(s) and evidence | Result | Coverage |
|---|---|---|---|---|
| R-01 | Suites never run on arm64 | Dry run 51957537249, 51959603449; T1 51965462602 (C) | PASS | Full |
| R-02 | `-arm64` job on x64 runner | T-1 to T-5, T-14, T-15; runner lines of all 45 cells | PASS | Full |
| R-03 | Green but skipped on arm64 | Count table below; `ca-trust-tls` 46 of 46 on arm64 Node 22 and 24; model check in the dry run | PASS | Full |
| R-04 | `openssl` check | T-6 to T-14; `tools-check PASS` in all 45 cells | PASS | Full |
| R-05 | Evidence rule loosened | `t1-runs.js`, `t1-main-status.js` diff empty; E-2, E-4, EV-1 to EV-4 | PASS | Full |
| R-06 | arm64 `latency` and evidence | E-7, RR-08, EV-1, EV-2, EV-5, EV-6, V-7 | PASS | Full |
| R-07 | Verdict green without arm64 | VA-1 to VA-3, EV-7; K1, K2 | PASS | Full |
| R-08 | No arm64 runner | K4 queued and cancelled (51973608307) | PASS with deviations D-042, D-043 | Full |
| R-09 | Intermittent arm64 failures | Dry-run repeats; list of all branch runs | PASS; one arm64 red, #1143, cause shown and fixed | Full |
| R-10 | Warm run over its limit | 51978687960: 13.0 min, limit 20 | PENDING on the final HEAD | Partial |
| R-11 | Cache growth | Cache lists: one arm64 `t1-release`, no arm64 `t1-dev`, none on canary refs | PASS | Full; fork rule by reading only |
| R-12 | Cache state or limit misreported | VA-4, VA-5, DL-1 to DL-10; 51978687960 warm and 51965462602 cold | PASS | Full |
| R-13 | Step aliases | Dry run; the `just` commands of the 14 gating arm64 cells equal their x64 cells | PASS | Full |
| R-14 | Artifact mix-up | 51978687960: `-X64` and `-ARM64` artifacts, ELF AArch64 and X86-64; `binary-verify PASS` in 6 arm64 consumers | PASS | Full |
| R-15 | arm64 provisioning | `setup-python` 3.11.18 before `ort-install` in `build-arm64` | PASS | Full; path from step environment |
| R-16 | Node 24 on re-pinned recipes | T1 51958496485 (A), 51978687960; `ci-selftest` 433 | PASS | Full |
| R-17 | Leftover Node 18/20 | Searches; packed install on 20, 22, 24 (agent 5) | PASS | Full |
| R-18 | Registry, workflow, fixtures disagree | JG-1 to JG-4, SF-1 to SF-6; 45 cells; K5 | PASS | Full |
| R-19 | Stale proof or self-judging change | Diff from canary base d85ab137: only `scope-skip-run.json` | PASS at de4210a7 | Full; repeat on the final HEAD |
| R-20 | macOS legs misreported | WG-02, MW, MA-1 to MA-3; run 51978687751 | PASS | Full |
| R-21 | Breaking marker lost | Exactly one `!:` subject, on the `engines` commit; no `BREAKING CHANGE` body | Inputs PASS | Partial until merge |
| R-22 | Unclear failure | K1, K2 name the `-arm64` id; LE-6, LE-7; real `ci-pr` prints `every linux-arm64 job` | PASS | Full |
| R-23 | Fork PR | EV-8; `t1-pr.yml` read | PASS | Partial, accepted (D-032) |
| R-24 | Devcontainer pin | File check, version 24 | PASS | Partial, accepted (D-026) |
| R-25 | Wrongly classed fix | Diff of tests, quarantine and nextest settings; D-039, D-041 | PASS | Full |
| R-26 | Purge | C-9 to C-12, CP-1 to CP-4; records; current cache list | PASS | Full; deleted ids in delivery-evidence.md |
| R-27 | Close deletes wrong caches | C-1, C-3 to C-8, CX-1 to CX-5; run 51977483425 | PASS | Full |
| R-28 | Write token | Workflow read; C-7, C-8; K4 log | PASS | Full |
| R-29 | Caches left behind | C-2, C-8; K4 close | PASS | Partial: merged close seen after merge |
| R-30 | Cache records | CU-1 to CU-3; before, after, pre-AC-12 | PASS | Partial: third AC-28 record after merge |

## Test Results

### T1 on HEAD

- `just t1-evidence`: exit 0, `PASS run=51978687960 attempt=1`, 45 of 45 cells `success`, 15 arm64 rows.
- `T1 13.0 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1`
- `CI machinery changed (26 files)`: this PR changes the gates that judge it.
- `T1-GATE t1-macos-status PASS run=51978687751 attempt=1 sha=de4210a782490fff983c8ea4d02b0bbb72273d52`

### `just ci-pr` (local, x64, Node 18.20.8)

| Run | Result |
|---|---|
| 1 | exit 2: `infra-smoke ERROR prereq pytest deps missing; run just py-deps`, and `negative-proof ERROR` because its control is `infra-smoke`. No smoke test ran. Every other gate passed or was WARN |
| 2, after `just py-deps` in a scratch virtual environment | **exit 0**. All gates PASS; WARN: `size-ratchet` 6 findings, `deny-advisories` 27, `deny-licenses` 6 |

### Unit tests

| Suite | Total | Passed | Failed | Skipped |
|---|---|---|---|---|
| `rust-test`, local | 7314 | 7314 | 0 | 34 |
| `ci-selftest`, local Node 18 and T1 Node 24 | 433 | 433 | 0 | 0 |
| `node-hook-client`, local | 1037 | 1036 | 0 | 1 |
| `node-package`, local | 1043 | 1041 | 0 | 2 |

`node packages/test-package-structure.js`: 25 pass, 5 fail, exit 1. The Node floor assertion `test_root_package_engines_node_22` passes. `origin/main` (37413850) gives 25 pass and the same 5 failures: version 0.6.2, two optional-dependency cases, skill count, skill list. No gate runs this file.

Full-workspace link smoke (infra-002): PASS, exit 0. Run because two Rust test files changed.

### Integration tests

| Suite | Total | Passed | Failed | xfailed |
|---|---|---|---|---|
| `infra-smoke`, local | 44 | 44 | 0 | 0 |
| `infra-smoke`, T1 x64 | 44 | 44 | 0 | 0 |
| `infra-smoke-arm64`, T1 | 44 | 44 | 0 | 0 |
| `node-wiring-local`, local | 45 | 45 | 0 | 0 |
| `node-wiring-e2e`, local | 45 | 45 | 0 | 0 |
| `parity-layer2`, local | 24 | 24 | 0 | 0 |

- Local `init-temp-home`, `contract` and `negative-proof` (a, b1, b2 detected): PASS.
- The other infra-001 suites were not run: the test plan excludes them, because no server, store, tool or schema code changes.
- **xfail**: nan-032 adds none, and the smoke set has none. Existing markers outside it were not touched (among them GH#111, #405, #406).
- **Tripwire**: `test_server_process_cleanup` and `test_cold_start_search_equivalence` (#1150) passed in `infra-smoke` and `infra-smoke-arm64` in T1, and locally. No startup timeout.

### arm64 against x64, T1 51978687960

| Suite | arm64 | x64 | Skipped on both |
|---|---|---|---|
| rust-test | 7314 pass, 0 fail | same; identical test names | 34, 3 of them quarantined |
| infra-smoke | 44 of 44 | same | 0 (700 deselected) |
| node-hook-client 22, 24 | 1036 of 1037, each | same | 1 |
| node-package 22, 24 | 1019 of 1024, each | same | 5 (#1053); files without a server binary not counted |
| node-wiring-e2e 22, 24 | 42 of 42, each | same | 0 |
| node-wiring-local (24) | 45 of 45 | same | 0 |
| parity-layer2 (24) | 24 of 24 | same | 0 |
| init-temp-home, negative-proof (24) | PASS; a, b1, b2 detected | same | - |
| contract | PASS, 0 checks registered | same | - |

## Gaps

| Gap | State |
|---|---|
| AC-12: two warm full attempts on the final HEAD | Open. This run is warm, but committing this report moves HEAD |
| AC-20, AC-28, merged-PR close (R-29) | After merge |
| Live fork-PR path (R-23, fork part of `save-if`) | Accepted, D-032 |
| Rebuilt devcontainer (R-24) | Accepted, D-026 |
| `DistDot` accepts non-unit vectors on arm64, #1148 | Accepted, D-040 |
| Startup timeout seen once in K4's x64 `negative-proof`, #1150 | Accepted for the canary, D-042. Cause unknown; it can make the required check red again |
| `consumers skipped: none` on a cancelled run, #1151 | Accepted, D-043 |
| 15-minute limit on a real run | Not shown: this PR always runs the full proof |
| Ids of the 35 purged caches | Added after Stage 3c: `apply` output in delivery-evidence.md |
| AC-06: `ort-install` does not print its interpreter | Read from `pythonLocation` |

Anything committed after de4210a7 needs a new T1 citation (#6228).

## Acceptance Criteria Verification

| AC-ID | Status | Evidence |
|---|---|---|
| AC-01 | PASS | 8 single-cell arm64 suites success; `just` commands equal x64; `found=arm64` |
| AC-02 | PASS | 6 gating Node cells and `latency` on arm64; modes `local,remote`; TLS cases ran |
| AC-03 | PASS | Registry: arm64 cells only for the 11 `-arm64` ids and `latency` |
| AC-04 | PASS | 6 consumers `binary-verify PASS`; aarch64 ELF |
| AC-05 | PASS | One `gh run download`: junit 1309971 bytes each, smoke reports 414715 and 414724 bytes |
| AC-06 | PASS | 3.11.18 set up before `ort-install`; read from `pythonLocation`; x64 step order from run 51965462602 |
| AC-07 | PASS | K1 51973601374, K2 51973604827 |
| AC-08 | PASS | VA-1, VA-2 |
| AC-09 | PASS | EV-7, EV-9; exit 0 on HEAD, 15 rows |
| AC-10 | PASS | Three files unchanged; SF-2, SF-3; K5 exit 3 |
| AC-11 | PASS | E-7, RR-08, E-2, E-4, RR-47; `t1-runs.js` unchanged |
| AC-12 | PENDING | Selftests pass; warm runs on the final HEAD outstanding |
| AC-13 | PASS | Both `package.json` files |
| AC-14 | PASS | Workflow and registry search; JG-4 |
| AC-15 | PASS | 433 on both; empty match exit 1 |
| AC-16 | PASS | MW, MA selftests; macOS PASS, three suites on both legs |
| AC-17 | PASS | Search: only test data for old runs is left |
| AC-18 | PASS | 45 cells. Against base: no job lost, only Node 18/20 cells gone or re-pinned |
| AC-19 | PASS | `quarantine.json`, `nextest.toml` unchanged; no skip or xfail added; D-039, D-041 |
| AC-20 | PENDING | fb819987 has the exact subject, no other `!:` |
| AC-21 | PASS | `"version": "24"` |
| AC-22 | PASS | 126 s and 122 s; 270 < 300; 16 of 30 min |
| AC-23 | PASS | `testing/dry-run.md`; created 13:56:19Z, before commit C |
| AC-24 | PASS | T-1 to T-15; 14 cells `found=arm64`; no Rust cache on K1, K2, K4, K5 |
| AC-25 | PASS | `testing/delivery-evidence.md`, cache records; C-9 to C-12 |
| AC-26 | PASS | Run 51977483425, `deleted=2`, nothing else gone |
| AC-27 | PASS | C-1 to C-8; workflow read |
| AC-28 | PENDING | Before and after purge recorded |

25 PASS, 3 PENDING (AC-12, AC-20, AC-28), 0 FAIL.
