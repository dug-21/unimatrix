# C6 Verdict and record: `t1-verdict.js`

Tests: `verdict-carry.test.js`, through `just t1-verdict` for one case per exit code and by the script otherwise. `verdict.test.js` changes only where a full record is compared (`run_attempt`, `carry`). Risks R-07, R-08, R-20, R-21. AC-03, 10, 14, 27.

| ID | Case | Expect |
|---|---|---|
| VK-01 | Generated table: `code` (`true`, `false`, `carried`, empty, `CARRIED`) × `carry` (complete, empty, malformed) × gates (all success, all skipped, one success among skips, one failure, one `cancelled`, one `abandoned`) × `scope` result (success, failure, cancelled) | exactly three shapes are green: `true` + empty + all success; `false` + empty + all skipped; `carried` + complete + all skipped, each with scope success. The test counts the green rows. All others: exit 1, outcome `fail` |
| VK-02 | `carried`, each field of `carry` missing or of a wrong type (rows of RA-09) | exit 1, message says the source is incomplete |
| VK-03 | `carried`, base missing, `none`, malformed | exit 1 |
| VK-04 | `carried`, event `workflow_dispatch`, `pull_request`, unset | exit 1 |
| VK-05 | `decided_attempt` 1 with `GITHUB_RUN_ATTEMPT` 2; 3 with 2; attempt unset or not a number | exit 1. For the first two the message is exactly `scope result is from attempt <n>; use "Re-run all jobs" or dispatch T1` |
| VK-06 | Scope failed because of the guard, `carry` complete, gates skipped | exit 1; message names `one-method-guard` with file and line |
| VK-07 | Partial re-run of a normal full run: `code=true`, `carry` empty, attempt 2 | exit 0, PASS |
| VK-08 | `T1_NEEDS` keys against the registry; the workflow's `needs` list | equal; no job added; missing or extra key exit 2 |
| VK-09 | Records of `full`, `scope-skip` and `fail` runs | `version` 2, `carry` null, `run_attempt` integer; local run: `run_attempt` null. All other fields as in VC-01 |
| VK-10 | One green shortened run | Marker is exactly `T1-GATE t1-verdict CARRIED source=<id> attempt=<n> source_sha=<sha> sha=<HEAD>`. Log, `GITHUB_STEP_SUMMARY` and `t1-gates.json` each hold source id, attempt, source SHA and own SHA. The summary says that no gate ran here and that the source is the evidence. The record has `run_attempt`, `carry.decided_attempt` and `scope.base`; `full_proof` is null, not `true` |
| VK-11 | The file written in VK-10, read by the real readers | `t1-evidence` and `t1-main-status` exit 0 on it |
| VK-12 | `carry` line of a real `just t1-carry` run placed in `T1_NEEDS` | CARRIED |
| VK-13 | Hostile text in `carry`, `code`, `base` | one marker line; no second table or marker; exit 1 |
| VK-14 | A `gh` on `PATH` that fails when called | verdict never calls it |

Real: P-2 (green row), P-5a and P-5b (attempt row), S-3 (guard row), CAN-1 (failed step).
