# Agent Report: nan-031-agent-2-testplan (uni-tester, Stage 3a)

## Output

`product/features/nan-031/test-plan/`: `OVERVIEW.md` and one plan per component C1-C11, named as in the brief's Component Map. All 25 risks and 23 ACs map to named cases or real-run steps. Plans only; no tests were implemented or run.

## Risk coverage

| Risks | Plan |
|---|---|
| R-01, R-21, R-23 to R-25 | OVERVIEW, workflow-graph |
| R-03, R-04, R-05, R-20 | scope-classifier; also provisioning, run-readers, verdict-contract |
| R-02, R-09, R-17, R-19 | verdict-contract, workflow-graph |
| R-06, R-07 | run-readers |
| R-08, R-18, R-22 | macos-workflow; R-18 also suite-modes-runner |
| R-10 | provisioning |
| R-11, R-13 | suite-modes-runner |
| R-12 | platform-declaration |
| R-14 | uds-test-clock |
| R-15, R-16 | pipeline-e2e-setup |

Fixture-only: untested code then docs; git errors on a real run. Unproven: fork PRs (E4), unless a real fork run exists.

## Integration suites

`just infra-smoke` and the infra-002 link smoke are mandatory. No infra-001 feature suite applies and no new infra-001 test is planned: no server behaviour changes.

## Findings for pseudocode and Stage 3b

1. File names are escaped through `esc_path` / `escName`, which handle control characters; `gh_escape` / `ghEscape` stay unchanged (SC-32, SC-32a).
2. Swapping in the captured skip fixture must change one JSON file and no test code, or DD-9 forces a stand-in rebuild.
3. `ci-selftest` runs pruned, so the six-file wording check is a one-time Stage 3c command.
4. Runner tests that must hold on Windows belong in the `hook-client` set.
5. At stand-in step 5, `t1-evidence` should print `CI machinery unknown`, because HEAD is on the main branch.

## Update after D-044 to D-047 and the architect's rulings

- D-044: no `c14-opencode` exception (SM-06).
- D-045: no macOS upload of `latency.json` (macos-workflow, Real).
- D-046: AC-18 timeout and step-limit checks are one-time Stage 3c commands, output pasted into RISK-COVERAGE-REPORT.md (WG-10, MW-26). Deadline fixtures and CAN-5 stay.
- D-047: RR-07 "other SHA" limited to non-fork runs; fork cases RR-07a to RR-07c added. Fixture-only until a real fork PR.
- Architecture rulings: head SHA in the macOS record (MW-11b), registry `suites` (WG-02), guarded `before` hooks (SM-11a), files without tests (RN-03), remote on unknown platforms (PD-02), no push between build steps 2 and 3 (PR-13a).

## Rework, Gate 3a iteration 1

Checked against the current `pseudocode/` files. No plan was run.

| Item | Change |
|---|---|
| F-1 | SC-32: parity kept, exact escape forms, valid UTF-8 only |
| F-2 | PR-13: `macos-status` keeps the prune |
| F-3 | PE-06 to PE-08 names already match; PE-10 uses real 2-point indexes; PE-11 tests `missing_model_action` over four inputs; seam `reach_loop` |
| F-4 | SC-22: three reasons; the list under test is in the base commit |
| W-1 | macos-workflow: R-18 scenario 5 split into proven locally and reported limit; MW-27 |
| W-2 | RR-15, RR-16, RR-48 (pagination, list window); MW-17 (two macOS runs on main) |
| W-3 | SM-04a: fixture strings built by concatenation |
| W-4 | uds-test-clock: all cases in `transport-uds.test.js`; UC-02, UC-08 |
| Pseudocode matches | RR-52, RR-56, RR-56a, VC-03a, VC-07, VC-12, VC-13, MW-11, MW-20a, RN-05 (actual limit printed), RN-08, RN-14 |

## Open questions

None. Closed:
1. AC-18 proof method: D-046.
2. R-22: the record cannot separate unassigned from superseded. Documented limit; it goes in the #1068 post with the rule for nan-029 (MW-11, MW-11a).

## Knowledge Stewardship

- Queried: mcp__unimatrix__context_briefing and context_search -- CI canary, flaky-test and Node runner entries used in the plans.
- Unimatrix entries consulted: #6094, #6101, #6099, #6071, #6072, #6088, #6086, #6077, #6098, #6105, #6078, #6080, #6081, #6082, #6103, #6039, #6066, #6061, #5782, #5778
- Stored: nothing novel to store -- the fixture traps are specific to this feature and are recorded in test-plan/OVERVIEW.md.
