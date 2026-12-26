# nan-032-agent-1-architect report

Outputs: `architecture/ARCHITECTURE.md`, `architecture/ADR-INDEX.md`.

New ADRs: #6205, #6206, #6207. Corrected: #6082→#6213, #5986→#6209, #6005→#6210, #6113→#6214, #6094→#6212, #6112→#6211, #6077→#6208.

Verified locally: the `ci-selftest` file-list recipe passes 362 tests on Node 18.20.8 and exits 1 on an empty match. Not verified: GitHub's handling of YAML aliases in a `workflow_call` workflow (documented; the dry run proves it), and downloading `t1-gates.json` while a run is in progress (canary K3).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- CI ADRs of nan-025 and nan-031, canary and Node 24 patterns, runner lessons
- Stored: entries #6205, #6206, #6207 as decisions (topic nan-032); seven corrections listed above

## Update: conflicts C-1 to C-5 of the specification
All five are resolved in `ARCHITECTURE.md` (sections 4, 5, 8, 9.1, 9.4, 10). No ADR text or ID changed. Checked against #5982, #6105, #6205, #6207 and #6213.

## Update: risk strategy R-02, R-04, R-05
Corrected #6205→#6216 (runner check) and #6206→#6215 (stale job list, new `reportOnlyTail` signature). `ARCHITECTURE.md` sections 3, 4, 5, 6.1, 9.1, 9.3, 12 and `ADR-INDEX.md` updated. Checked: finished T1 re-runs list every job under the newest `run_attempt`; `makeCaFixture()` takes about 1 s and returns `null` without `openssl`. Not verified: the value of `GITHUB_JOB` in a called workflow, and how jobs are listed while a partial re-run is in progress.

## Update: alignment W-3
Corrected #6216→#6221: the runner check looks up the job id in any workflow, so the macOS `scope` job is checked. `ARCHITECTURE.md` section 5 and `ADR-INDEX.md` updated. The design did not change.

## Update: design review D-023 to D-032
Deprecated #6215 (D-028). Corrected #6211→#6225, #6212→#6227, #6214→#6228 (evidence rule restored), #6208→#6229 (15/20 min limits), #6213→#6230 (`openssl` check and exempt jobs, stale ID), #6210→#6231 (time limits). Checked and unchanged: #6207, #6209, #6221. `ARCHITECTURE.md` sections 2 to 6 and 8 to 15 and `ADR-INDEX.md` updated.

## Update: D-033, D-034
Corrected #6230→#6232 (`macos-status` exempt from the `openssl` check). Updated `ARCHITECTURE.md`, `ADR-INDEX.md`, `SCOPE.md`, `SPECIFICATION.md` (FR-07, AC-24, T-12), `RISK-TEST-STRATEGY.md` (R-04), `IMPLEMENTATION-BRIEF.md` and `ACCEPTANCE-MAP.md`.

## Update: D-035 (cache clean-up)
Stored #6233 (ADR-004). Corrected #6207→#6234 and #6231→#6235 (fork PRs save no Rust cache). `ARCHITECTURE.md`: component C10, sections 1 to 3, 5, 9.3 to 9.7, 10 to 15. Checked: the cache API's `ref` filter is exact; the ten non-`main` refs that hold caches no longer exist as branches; no fork PR among the last 200. Not verified: a `pull_request: closed` run for a retargeted PR (the K4 proof shows it).
