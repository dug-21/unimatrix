# nan-032 Test Plan Overview

Sources: IMPLEMENTATION-BRIEF.md (component map and delivery order are binding), RISK-TEST-STRATEGY.md, ACCEPTANCE-MAP.md, ARCHITECTURE.md (ARCH), SPECIFICATION.md (SPEC), DECISIONS.md (D-001..D-037). ADRs: #6221, #6234, #6233, #6228, #6229, #6232, #6209, #6235, #6227, #6225, #6105. ADR-002 (#6215) is withdrawn: no test may expect the relaxed evidence rule.

## Evidence classes

| Class | Meaning | Where |
|---|---|---|
| **L** | Selftest, `just ci-selftest` | Every pushed commit, locally and in T1 |
| **CHK** | One-time command or diff, output pasted into the evidence | Devcontainer |
| **DRY** | Dry run on real arm64 runners | GitHub |
| **CAN** | Canary K1, K2, K4, K5 | GitHub |
| **DEL** | T1 run on the delivery HEAD | GitHub |
| **POST** | After merge | GitHub |

Rules:
- L never replaces DRY, CAN or DEL where one of these is named. Reading YAML proves none of them.
- Assert exit code **and** marker together. Exit codes are observed by running the command (#4876), at least once per code through `just`.
- Loops go over the registry, not a copied id list. A fixed count (11 ids, 14 gating cells, 45 cells) guards against an empty loop.
- Accepted gaps and POST items are reported as gaps or pending, never as passed.

## Test infrastructure (extend, do not duplicate)

| Asset | Change |
|---|---|
| `scripts/ci/test-support/git-fixture.js` | `cleanEnv` must also remove `GITHUB_JOB`. Today it removes `CI` and `T1_*` (so `T1_GRAPH`) but not `GITHUB_JOB`, which the `ci-selftest` job sets itself |
| `scripts/ci/test-support/gh-stub.js` | Serves paged caches, open PRs, one PR, repository, deletes and a failure per call; records every call. Its synthetic manifest gets `cache_builds` and `full_proof` |
| `verdict`, `evidence`, `evidence-skip`, `registry`, `macos`, `macos-leg`, `main-status` tests | Extended |
| `scripts/ci/test/tools-check.test.js`, `ci-cache.test.js` | New; use the shared helpers |

Fixture traps:
1. New test files sit directly in `scripts/ci/test/`; the recipe pattern does not descend.
2. `T1_MAIN` comes from the constant. A literal `main` in a test makes `ci-selftest` red on the K5 stand-in.
3. `ci-selftest` runs pruned: no test may read `product/features/**` or `.claude/**`.
4. The recapture commits D and E change one JSON file each. Tests read run ID, SHA and base from the fixture.

## Risk-to-test mapping

| Risk | Priority | Plan | Key evidence |
|---|---|---|---|
| R-01 | Critical | runner-proof | DRY table of all suites; full run of commit C |
| R-02 | High | provisioning, t1-job-graph | T-1..T-6; DRY `GITHUB_JOB`; DEL 15 runner lines |
| R-03 | High | runner-proof | Count table; TLS cases; model check |
| R-04 | Medium | provisioning | T-6..T-12, T-13, T-14; DEL TLS cases |
| R-05 | Medium | evidence-output | Unchanged-file diff; EV-1..EV-4 |
| R-06 | Medium | evidence-output, verdict | E-7, RR-08, EV-1, EV-2, EV-5, EV-6, V-7 |
| R-07 | Medium | verdict, evidence-output, runner-proof | VA-1, VA-2, EV-7; K1, K2 |
| R-08 | Medium | runner-proof | K4 queued and cancelled |
| R-09 | High | runner-proof | DRY repeats; list of every arm64 red |
| R-10 | Medium | runner-proof | Two warm full attempts |
| R-11 | Medium | provisioning, runner-proof | Cache lists per ref |
| R-12 | Low | verdict, evidence-output | VA-4, VA-5, DL-1..DL-9; DEL log comparison |
| R-13 | Medium | t1-job-graph, runner-proof | DRY alias proof; DEL step comparison |
| R-14 | Medium | t1-job-graph, provisioning | DEL artifact download, `binary-verify` |
| R-15 | Medium | provisioning | arm64 log review |
| R-16 | Medium | local-entry-points, node-floor | Commit A run; test count; LE-1..LE-5 |
| R-17 | Low | node-floor | Searches; packed install on Node 20, 22, 24 |
| R-18 | High | selftests-fixtures, t1-job-graph, runner-proof | K5; SF-1..SF-6; 45 cells |
| R-19 | Medium | runner-proof | Markers before push; D-to-HEAD diff; byte check |
| R-20 | Low | macos-workflow | MW changes, MA-1..MA-3 |
| R-21 | Medium | node-floor | Commit subjects; changelog rule; POST |
| R-22 | Low | runner-proof, local-entry-points | K1, K2 text; LE-6, LE-7 |
| R-23 | Low | evidence-output, t1-job-graph | EV-8; inspection. Live path unproven (D-032) |
| R-24 | Medium | node-floor | File check only (D-026) |
| R-25 | Medium | runner-proof | Diff against the delivery base |
| R-26 | Medium | cache-cleanup | C-9..C-12, CP cases; real purge |
| R-27 | Medium | cache-cleanup | C-1, C-3..C-8, CX cases; K4 close |
| R-28 | Medium | cache-cleanup | Inspection; C-7, C-8; K4 log |
| R-29 | Medium | cache-cleanup, runner-proof | C-2, C-8; K4 close; POST merged close |
| R-30 | Low | cache-cleanup | CU-1..CU-3; three records |

## AC coverage

| AC | Class | Plan |
|---|---|---|
| AC-01, 03, 05, 18 | DEL, CHK | t1-job-graph |
| AC-02 | L, DEL | t1-job-graph, selftests-fixtures |
| AC-04, 06 | DEL | provisioning, t1-job-graph |
| AC-07 | CAN K1, K2 | runner-proof |
| AC-08 | L | verdict |
| AC-09, 11 | L, DEL | evidence-output |
| AC-10 | L, CHK, CAN K5 | runner-proof, selftests-fixtures |
| AC-12 | L, DEL | verdict, evidence-output, runner-proof |
| AC-13, 14, 17, 21 | CHK, L | node-floor |
| AC-15 | L, DEL | local-entry-points |
| AC-16, 22 | L, DEL | macos-workflow |
| AC-19, 23 | CHK, DRY | runner-proof |
| AC-20 | CHK, POST | node-floor |
| AC-24 | L, CAN, DEL | provisioning, runner-proof |
| AC-25 | L, real purge | cache-cleanup |
| AC-26 | CAN K4 (else POST) | cache-cleanup, runner-proof |
| AC-27 | L, CHK | cache-cleanup |
| AC-28 | Three records, last is POST | cache-cleanup |

## Evidence by delivery step

Files, all under `testing/`: `cache-evidence.md`, `dry-run-evidence.md`, `canary-evidence.md`, `RISK-COVERAGE-REPORT.md`. Copy what expires: the server artifacts are kept 3 days.

| Step (brief) | Must be captured before the next step |
|---|---|
| 1 Branch | Delivery base SHA; `just ci-selftest` count there (362 measured on Node 18.20.8 at `cbe47c23`) |
| 1a Commit P, purge | `ci-cache` selftests green; **record 1**: `just ci-cache-usage` with date, SHA, open PRs; proof that no T1 or release run is in progress elsewhere; the plain `ci-cache-purge` list, read before `apply`; `apply` output and exit 0; **record 2** |
| 2 Dry run | Run ID, commit, creation time; per suite: result, class, duration, executed and skipped counts, repeats; alias proof; `GITHUB_JOB` values; release cache size; cache lists before and after clean-up; x64 T1 run of the same commit |
| 3 Commit A | T1 run ID, x64 only, green; selftest count on Node 24; macOS status |
| 4 Commit B | T1 run ID; new fields present in the real `t1-gates.json`, `build-arm64` `unknown` |
| 5 Commit C | First full green arm64 pass, 45 cells; its job list is the fixture source; every arm64 red listed |
| 6 Commit D | T1 run ID, green. D is the base of all canaries |
| 7 Canaries | Expected markers committed before each push, then observed. K1 and K2: red arm64 cell, green x64 counterpart, verdict and evidence text. K4: queued state, cancelled state, raw `needs`, then the AC-26 proof. K5: byte check, SCOPE-SKIP, evidence exit 3. Rust cache list of each branch **before** clean-up or close |
| 8 Commit E | Diff D..E over machinery paths is only `scope-skip-run.json` |
| 9 Final HEAD | `just ci-cache-usage` right before; at least two full attempts with both builds warm; `just t1-evidence`; `just t1-macos-status`; count table; artifacts. Every delivery-branch run listed |
| 10 After merge | AC-20 subject on `main`; merged-close `pr-cache-clean` run; **record 3** on #1133 |

Any commit after the citation, documentation included, needs a new run and citation (#6228). So all evidence files are committed first, and the results of the final HEAD are posted on the PR.

## Integration harness (infra-001)

No server, store, tool or schema code changes, so no feature suite of the selection table applies.

| Item | Plan |
|---|---|
| Smoke gate | `just infra-smoke` locally on x64 (minimum gate), and as `infra-smoke` and `infra-smoke-arm64` in T1. Compare collected, passed and skipped counts from both `smoke-report.json` files |
| `init-temp-home`, `node-wiring-local`, `parity-layer2`, `contract`, `negative-proof` | Existing recipes on the arm64 binary: DRY, then DEL |
| `tools`, `lifecycle`, `volume`, `security`, `confidence`, `contradiction`, `edge_cases`, `protocol` in full | Not run: nothing they cover changes, and full suites on arm64 are outside D-002 |
| New infra-001 tests | None. There is no new behaviour visible through MCP |
| Trivial product fix (D-023) | Then also run the suites of the touched area and the infra-002 link smoke (`bash product/test/infra-002/check-workspace-link-smoke.sh`). Without a Rust change the link smoke is not needed |

Triage follows USAGE-PROTOCOL.md with one restriction: an `xfail`, skip or quarantine for an arm64 failure needs a human register row (D-015, AC-19).

## Cross-component dependencies

- `t1-gates.json`: written by C4, read by C3, stubbed by C8. The same field names in all three; DL-10 runs the real verdict output through the evidence reader.
- `full-proof` and `cache-hit` outputs: set in C1, read in C4. Only a real run proves the wiring; a wrong step reference reads as `null` or `unknown`.
- Registry: read by C2 (runner check), C3, C4, C5 and C8. A change needs all their selftests.
- C10's PR-close recipe runs from the base branch: K4's proof needs the K5 stand-in first.
