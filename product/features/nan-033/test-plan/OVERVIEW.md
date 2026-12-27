# nan-033 Test Plan Overview

Sources: DECISIONS.md (D-001 to D-040, wins), SCOPE.md, SPECIFICATION.md, ARCHITECTURE.md, RISK-TEST-STRATEGY.md, ACCEPTANCE-MAP.md. ADRs #6303, #6308, #6277, #6278, #6309; amended #6283, #6285, #6288, #6310, #6311; #6105 and #6128 (proof method).

## Evidence classes

| Class | Meaning | Where |
|---|---|---|
| **L** | Fixture in `scripts/ci/test/`, run by `just ci-selftest` | Local and T1 |
| **RED** | An L test seen red with its rule removed (NFR-04) | `testing/red-proof.md`, method in c11-selftests |
| **CHK** | One-time command, output pasted into RISK-COVERAGE-REPORT.md | Stage 3c |
| **P-n** | Real run on this feature's PR | c12-proof |
| **S-n** | Step on the stand-in `canary/nan-033-main` | c12-proof |
| **CAN-n** | Canary with one deliberate break | c12-proof |
| **REV** | Diff review | Gate 3b, 3c |
| **POST** | After merge, owned by the human (D-035) | PR checklist |

Rules:
- A fixture or reading YAML never discharges P, S, CAN or POST (#6031, #4876).
- Every L case asserts exit code **and** marker or output content. Each recipe has at least one case per exit code through `just`.
- Every ID in these files is a required test, except those marked CHK and `PT-`, which are recorded checks. Stage 3c greps for each ID before it claims coverage (#4202, #2758). A dropped or merged ID is reported with a reason.
- Expected markers of P, S and CAN steps are committed before the push.

## Test files and ID prefixes

| File | IDs | Plans |
|---|---|---|
| `source.test.js` (new) | `SQ-` rules, `RA-` run access | c3, c4 |
| `carry.test.js` (new) | `CY-` | c2, and the lookup side of c3, c5 |
| `verdict-carry.test.js` (new) | `VK-` | c6 |
| `evidence-carry.test.js` (new) | `EK-` | c7 |
| `workflow-carry.test.js` (new) | `WK-` workflows and lists, `PQ-` path questions | c1, c5 |
| `main-status.test.js` | `MK-` added | c8 |
| `prune.test.js` | `PR-11` added | c9 |
| `scope.test.js` | one line in the list `B1` used by SC-19 | c9 |

Helpers: only `test-support/git-fixture.js` (unchanged) and `test-support/gh-stub.js` (extended). No other helper file.

## Risk-to-test mapping

`s` is a scenario number of RISK-TEST-STRATEGY.md.

| Risk | Priority | Tests | Real proof |
|---|---|---|---|
| R-01 | Critical | s1-s3 SQ-01..07, CY-04; s4 CY-07; s5 SQ-10, SQ-11; s6 SQ-14; s7 CY-02, CY-03; s8 SQ-12; s9 SQ-13; s10 CY-27 | s4 P-3; s7 P-6; s11 P-7 |
| R-02 | High | s1-s6 SQ-20..25, CY-08; s7 EK-05; s8 EK-06, MK-04 | none |
| R-03 | High | s1-s3 RA-03..05, CY-09; s4 RA-06; s5 CY-09 | none |
| R-04 | Critical | s1 CY-14; s2 CY-15; s3 CY-16; s4 CY-17; s5 CY-18; s6 CY-19; s7 CHK | CAN-1, CAN-2 |
| R-05 | High | s1 WK-01..03; s4 POST | s2 P-1, P-2; s3 P-6 |
| R-06 | Medium | s2, s4 CY-23; s3 CY-24 | s1 times of P-1, P-2, P-7 |
| R-07 | High | s1 VK-05; s2-s4 CY-10; s5 VK-07; s6 EK-13 | s1 P-5a, P-5b; s2 P-5c |
| R-08 | High | s1 VK-01; s2 VK-02..05; s3 VK-06; s4 VK-08; s5 WK-05 | s3 S-3; s5 CAN-1 |
| R-09 | High | s1 CY-13, EK-07; s2-s4 EK-08, MK-07; s5 CY-13 (full run), EK-08; s6 CY-25 | P-2 (needs the proof) |
| R-10 | Medium | s1-s6 RA-10..14, CY-20, EK-09; s7 CY-21 | S-4 (fetch in the scope job) |
| R-11 | Medium | s1 CY-05; s2-s4 CY-06; s5 PQ-07 | s2 P-8 |
| R-12 | High | s2 EK-03; s3 EK-04, EK-06; s4 EK-10; s5 EK-11; s6 EK-12; s7 EK-09; s8 CHK | s1 P-4 |
| R-13 | High | s2 MK-03; s3 MK-04; s4 MK-02; s5 MK-05; s6 MK-06 | s1 S-5; s4 S-6 |
| R-14 | High | s1-s3 SQ-30..32; s4 EK-14; s5 SQ-33; s6 EK-10; s7-s10 SQ-34..37; s11 SQ-38 | none |
| R-15 | Medium | s1 RA-08; s2 CY-28, EK-15, MK-10; s3, s4 EK-14; s5 SQ-05 | none |
| R-16 | Medium | s1 CY-11; s2 WK-08..10; s3 CY-11; s4 CY-02 | s5 S-8; s6 POST |
| R-17 | Low | s1, s2 CY-12; s3 existing DL-4..DL-9, CHK | s4 POST |
| R-18 | Low | s1, s2 SQ-02, SQ-10 | s3 P-1 |
| R-19 | Medium | s1 PR-11, WK-06, CHK; s2 PQ-06; s3 PQ-08; s4 RA-01 | macOS run of P-1 |
| R-20 | Medium | s1 REV; s2, s3 VK-09, EK-16; s4 EK-01 | P-4 |
| R-21 | Medium | s1, s2 CY-22, EK-17; s3 PQ-02; s4 RA-07 | none |
| R-22 | Low | PR-11, CHK search | none |
| R-23 | Medium | review of `testing/canary-evidence.md` | S-0, freshness table |
| R-24 | Medium | s1 CHK; s3 EK-03 exit codes | s2 P-9 |

Accepted residuals without a test, reported as residuals: D-016, D-030 (a run created more than 7 days ago is re-run and fails; SQ-14 only pins that such a run is outside the list), D-031.

## Acceptance criteria to evidence

| AC | Evidence | AC | Evidence |
|---|---|---|---|
| 01 | P-2 | 15 | P-1, P-2, P-7 |
| 02 | S-4, S-7; CY-11 | 16 | S-0 to S-7 |
| 03 | VK-10; P-2 | 17 | S-8 |
| 04 | CY-07, EK-03; P-3 | 18 | CHK: ADR-INDEX.md, `context_get` of the five entries and #6234 |
| 05 | S-3 | 19 | CY-13, EK-07, EK-08 |
| 06 | CY-05, CY-06; P-7, P-8 | 20 | CY-14, CY-18; CAN-2 |
| 07 | CY-04, CY-08, CY-09, CY-15, CY-16, CY-20 | 21 | WK-01..03; P-1. Fork start: POST |
| 08 | SQ-01, CY-02 | 22 | EK-10, EK-11, EK-14 |
| 09 | CY-02, CY-03; P-6 | 23 | PR-11, SC-19, SC-23 |
| 10 | VK-01..05 | 24 | CHK diff; P-9 |
| 11 | EK-01, EK-02; P-4 | 25, 26 | POST only |
| 12 | EK-03..09 | 27 | CY-10, VK-05; P-5 |
| 13 | MK-01..07; S-5, S-6 | 28 | SQ-10, SQ-11, CY-08; S-3 |
| 14 | existing tests unmodified, REV | | |

## Cross-component tests

1. **One table of broken sources, three callers.** `brokenSources()` in `gh-stub.js` returns `{name, rule, edit}` rows, one per way to break Q1 to Q7. CY-04, EK-03 and MK-03 all loop over the same rows, so a rule that one caller misses is red there (R-01, SR-14).
2. **Writer to reader.** VK-11 runs the real `t1-verdict.js`, then feeds its `t1-gates.json` to `t1-evidence` and `t1-main-status`. No hand-written `carried` record stands between them.
3. **Lookup to verdict.** VK-12 puts the real `carry` line of `just t1-carry` into `T1_NEEDS` and expects CARRIED.
4. The YAML expression between lookup and verdict is executed only on GitHub: P-2 for the hit, CAN-1 for a failed step.

## Integration harness plan (infra-001, infra-002)

nan-033 changes no Rust file, no MCP tool, no storage and no Node client. The `unimatrix` binary is built from identical source.

| Suite | Run? | Why |
|---|---|---|
| infra-001 smoke, `just infra-smoke` | Yes | Mandatory minimum; also a T1 gate and part of `just ci-pr` |
| `tools`, `protocol`, `lifecycle`, `volume`, `security`, `confidence`, `contradiction`, `edge_cases` and the other infra-001 files | No | They exercise server behaviour, which cannot differ |
| infra-002 link smoke | No | Required for Rust changes only. If a `.rs`, `Cargo.toml` or `Cargo.lock` file enters the diff, this row changes to Yes |
| `just rust-test`, `just negative-proof` | Yes, inside `just ci-pr` | The diff touches `scripts/ci/**`, so the full negative proof runs and proves that the gates still turn red |

No new infra-001 test: nothing in this feature is visible through MCP. The integration level here is the recipe (`just t1-carry`, `t1-verdict`, `t1-evidence`, `t1-main-status`) against a stub `gh` and a real git remote, then GitHub itself. CHK: `git diff --name-only origin/main...HEAD -- crates packages product/test` lists nothing, otherwise the table is reviewed.

## Stage 3c order

1. `just ci-selftest`, then the ID check. 2. Red proof (c11). 3. `just ci-pr`, table captured. 4. CHK items. 5. P steps. 6. Stand-in and canaries. 7. Freshness check. 8. P-9 last, on the final docs-only HEAD: `just t1-evidence` and the `just t1-macos-status` line as printed.

A red `parity-layer2-uds` (#1161) in a proof run is a known flake. It voids sources with the same code until the failed run is re-run and passes, or T1 is dispatched (D-029). Record both attempts.

## Questions and readings

| ID | Point | State |
|---|---|---|
| T-1, OQ-P1 | Source with a latency-only re-run: live attempt 2, record `run_attempt` 1 (R-15 s2) | Closed, D-038: valid in the lookup and both readers when every other rule holds for the latest attempt. CY-28, EK-15, MK-10 |
| T-2 | `T1_REGISTRY` in the lookup | Settled by ADR-001, FR-07 and AC-09: ignored. CY-03, RP-32 |
| T-3 | Captured shortened-run fixture and freshness | Settled by #6105 and #6128: recorded as not repeated, with the reason (c12, Freshness) |
| T-4 | When the PR branch is deleted | Before the checkout step (c12 S-4) |
| OQ-P2 | `t1-paths.sh` fails in the lookup | Settled by ADR-002 and ARCHITECTURE section 6: full run, whatever `full_proof` says. "Needed" in R-09 s5 is older wording. CY-13 |
| OQ-P3 | "Until now" is the local clock (ADR-002) | CY-29, EK-19. Limit, reported and not tested: a reader whose clock is slow, but later than the shortened run, does not see failures created after its own time |
| OQ-P4 | No run on `event.before` | No cold-cache warning. CY-12 |
| OQ-P5 | `negative-proof-scope.sh`, unusual file names | Closed, D-040: only the `path:` lines of names that git quotes may differ. PQ-06 |
| E-2 | Record of a skipped-looking `main` run not downloadable | Closed, D-039: exit 1 `main-skip` with the added text. EK-11. It takes precedence over FR-19's exit 2 for this one case |
