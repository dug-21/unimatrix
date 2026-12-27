# nan-033-retro-architect report

Mode: retrospective. PR #1172, merged 2026-12-27.

## 0. Stewardship of entries stored in the cycle

| Entry | Result |
|---|---|
| #6313, #6324 (git repack race) | Duplicates. Merged into #6351; #6324 deprecated |
| #6314 (spawnSync limit), #6319 (fetch of one id fails), #6325 (red proof by mutated copies), #6327 (try canary breaks against the selftests) | Good; unchanged |
| Five nan-033 ADRs, five amended ADRs | See 3 |

## 1. Patterns

- New: #6354 (enforce a time limit on a shell step), #6357 (reading earlier GitHub Actions runs from a script; replaces #6355, stored a few minutes earlier).
- Updated: #6351 (was #6313).
- Checked, still accurate: #6128, #6068, #6249, #6242.
- Skipped: C5 path questions, C6 verdict row, C9 allowlist line, C10 process text (one-off, or already in the ADRs).

## 2. Procedures

- #6348 (was #6195): step 5 said every push re-runs the full T1. Now covers shortened runs, their output, re-run rules, and the closed arm64 gap.
- #6349 (was #6124): Node 22/24 only, arm64 jobs, CARRIED. Checked against `t1-registry.json`.
- #6350 (was #6265): step 5 exempted the gate-report commit from a fresh citation, against ADR-014.

## 3. ADR status

The "takes effect when nan-033 merges" notice is removed everywhere. No decision changed.

| ADR | Was | Now | Status |
|---|---|---|---|
| nan-033 ADR-001 | 6303 | 6338 | Validated on real runs; lookup 5 to 9 s |
| nan-033 ADR-002 | 6328 | 6342 | Validated, with the known gap D-044 (#1177): correction due there, no supersession now |
| nan-033 ADR-003 | 6277 | 6339 | Validated (P-5a to P-5c) |
| nan-033 ADR-004 | 6278 | 6340 | Validated by fixtures and P-2; `size-ratchet` caveat added (D-045) |
| nan-033 ADR-005 | 6309 | 6341 | Validated; saving of changed caches still open |
| nan-031 ADR-002 | 6283 | 6343 | In force |
| nan-025 ADR-010 | 6285 | 6344 | In force |
| nan-031 ADR-006 | 6310 | 6345 | In force |
| nan-025 ADR-003 | 6311 | 6346 | In force; fork PR start unproven |
| nan-025 ADR-014 | 6288 | 6347 | In force; D-039 exception added |

Flagged for supersession: none. `ADR-INDEX.md` updated in nan-033, nan-025 and nan-031.

Post-merge items (D-035), read from GitHub on 2026-12-27; the human confirms them:
- **AC-25 observed.** Merge push `7a1b79fa` (bugfix-1112), run 52119836242: 2 jobs executed, 31 skipped, `CARRIED source=52116556237`. `just t1-main-status` exits 0 and answers from that source.
- **AC-26 half observed.** The nan-033 merge, run 52114135758, ran in full because two listed files changed. No cache key changed, so no new cache was saved; that half is open.
- **Fork PR start**: open.

## 4. Lessons

- #6352 (was #6114): GitHub job states under unexpected words. Third feature in a row. The gates missed it because code, tests and design shared one assumption; the security reviewer checked the repository's run history.
- #6353 (was #3644): parallel pseudocode and test plan diverge (Gate 3a F-1, F-5).
- #6356 (new): parallel agents share one scratchpad and temp dir.
- Not stored again: literal `main` in tests and canary breaks that hit the selftests (#6327); sleep polling (#6253).

## 5. Retrospective findings

- sleep_workarounds (66): recurring, #6253 exists and did not prevent it. Same count and cluster count as bugfix-1121 (66 / 58); not investigated.
- coordinator_respawns (73): resumes of one SM; #1042 is open for this metric.
- cold_restart, session_timeout: waiting for the human and CI. No action.
- file_breadth, reread_rate: one burst at session start. No action.
- 13 Bash failures: spread over 11 clusters, no common cause visible in the review.
- Post-gate window: no code change. Gate 3c report still calls R-02 fully mitigated; `RISK-COVERAGE-REPORT.md` says Partial.
- Example of use: #6105 (stand-in main, nan-031) was retrieved in design. ARCHITECTURE section 12 and the ten stand-in steps S-0 to S-9 rest on it. Its byte check in test execution exposed two tests with a literal `main`.

## 6. Relationship edges

None asserted; bar not met. Existing edges were carried over by the corrections.

## 7. Process findings (not stored in Unimatrix)

1. `.claude/protocols/uni/uni-delivery-protocol.md:97`: pseudocode and test plan are spawned in parallel; divergence recurred (#6353). Fix: test plan after pseudocode, or evidence-only components belong to the test plan alone.
2. `.claude/protocols/uni/uni-delivery-protocol.md:260`, `.claude/agents/uni/uni-js-dev.md:114`, `uni-rust-dev.md:111`: no rule for temporary files; agents overwrote and deleted each other's. Fix: "temporary files only in `<scratchpad>/<agent-id>/`; delete only exact paths you created".
3. `.claude/protocols/uni/uni-delivery-protocol.md:500`: no step for decisions made after Gate 3c; its report went stale after D-044. Fix: the validator appends a delta note, as in bugfix-1112.
4. `crates/unimatrix-server/src/infra/scanning.rs:303`: the phone pattern has no digit boundary and matches inside any long number, so an entry with a GitHub run ID is rejected (ADR-002 lost its run ID). Fix: no digit directly before or after the match.
5. `.claude/agents/uni/uni-architect.md:165`: nothing asks for evidence for values of external systems. Fix: list each with the real observation, or mark it unproven.
6. `.claude/agents/uni/uni-architect.md:98`: "update its index row" does not say which index when another feature's ADR is amended. nan-032 left old IDs in the nan-025 and nan-031 indexes (nan-025 ADR-004, nan-031 ADR-001 and ADR-008 still are). Fix: update the owning feature's index too.
7. `justfile:38` (`tools`): shellcheck and actionlint are not installed; several agents and the security review could not run them (accepted for this PR, D-046). Fix: add both, pinned.
8. `context_briefing` failed twice in Gate 3b with "pool timed out". Likely #993; add the occurrence there.
9. Wrong `Supports` edges seen, not changed: #6181 (mcp-bridge) to nan-025 ADR-003, #6253 (sleep polling) to vnc-038 ADR-007.
10. Worktrees `.claude/worktrees/nan-032` and `nan-033` are still present after their merges.

## Unimatrix entries consulted

#6105, #6114, #6122/#6195, #6124, #6128, #6147, #6179, #6234, #6242, #6244, #6249, #6253, #6258, #6265, #6277, #6278, #6283, #6285, #6288, #6303, #6309, #6310, #6311, #6313, #6314, #6319, #6324, #6325, #6327, #6328, #1204, #3644, #5101, #6068

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 8 entries, the T1 ADRs relevant; then searches and lookups by topic and tag
- Stored: #6354, #6356, #6357 (new); #6348 to #6353 (corrections); #6338 to #6347 (ADR corrections); #6324 deprecated
