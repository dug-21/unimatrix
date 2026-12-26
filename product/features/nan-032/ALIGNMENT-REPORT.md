# Alignment Report: nan-032

> Reviewed: 2026-12-26
> Artifacts reviewed:
>   - product/features/nan-032/architecture/ARCHITECTURE.md (ARCH)
>   - product/features/nan-032/specification/SPECIFICATION.md (SPEC)
>   - product/features/nan-032/RISK-TEST-STRATEGY.md (RISK)
> Vision source: product/PRODUCT-VISION.md
> Also read: SCOPE.md, SCOPE-RISK-ASSESSMENT.md, DECISIONS.md, ADR-INDEX.md, ADRs #6105, #6207, #6208, #6211 to #6216, goal #5689, capability #6049, `product/v2/plans/cicd.md`, and the current `t1-jobs.yml`, `t1-macos.yml`, `t1-provision/action.yml`, `tools-check.js`

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Vision Alignment | PASS | Advances PL-SHIP (#6049) under `goal:platform`. No architectural principle is weakened |
| Milestone Fit | WARN | Stays out of nan-026 to nan-028 work, but `cicd.md` does not describe arm64 in T1 (W-5) |
| Scope Gaps | VARIANCE | All 5 goals and 23 ACs are covered. Three outcomes cannot be proven before merge (V-3) |
| Scope Additions | VARIANCE | Three additions are not put to the human (V-2). Others are listed below |
| Architecture Consistency | VARIANCE | Evidence rule relaxed (V-1); AC-02 and AC-12 reinterpreted (V-4, V-5); W-3, W-4 |
| Risk Completeness | VARIANCE | All SR-01 to SR-20 are traced. The definition of "trivial" needs approval (V-6); W-1, W-2 |

Checks: 1 PASS, 1 WARN, 4 VARIANCE, 0 FAIL. Findings: 6 variances, 5 warnings.

## Scope Alignment

| Type | Item | Details |
|------|------|---------|
| Gap | AC-20, second half of AC-21, live fork-PR path | Not provable before merge. See V-3 |
| Addition | Runner-architecture check in `tools-check`, all T1 jobs (FR-30, ADR-001 #6216) | Not in SCOPE or the register. See V-2 |
| Addition | `openssl` check in `tools-check`, all Linux T1 jobs, x64 included (FR-07) | Not in SCOPE or the register. See V-2 |
| Addition | `canary/*` branches save no Rust cache on any architecture (FR-29, ADR-003 #6207) | D-017 records cache capacity as a risk only. See V-2 |
| Addition | `reportOnlyTail` in `t1-evidence` and `t1-main-status` (FR-12, FR-31, ADR-002 #6215) | SCOPE Background 2: "Neither script needs new logic for arm64". See V-1 |
| Addition | `cache_builds` in `t1-gates.json` and the evidence line (FR-28, #6208) | Answers OQ-7, which SCOPE left to the architect. See V-5 |
| Addition | Recapture of `scope-skip-run.json`, and canary K5 (FR-27) | SCOPE names only the job fixture. Needed: a skip counts only if every registry job is listed as skipped. Acceptable |
| Addition | `ci-pr.sh` names the architecture it does not cover; "consumers skipped" message per build | Small; serve SR-19 and SR-17. Acceptable |
| Simplification | `rust-test-arm64` never saves its cache and always compiles cold | Rationale: capacity (D-017); the job is off the critical path (#6207). Acceptable |
| Simplification | Test-count parity between architectures is checked twice, not permanently (ARCH 9.2) | Rationale: nan-025 D-024 excludes CI checks of CI. Acceptable |

D-001 to D-021 are reflected in the documents. D-022 (label, comment on #1066) is outside them and was not checked.

## Variances Requiring Approval

### V-1: `t1-evidence` accepts a run that is unfinished or did not succeed (HD-6)

1. **What**: SPEC FR-12 and ADR-002 #6215 let evidence pass if only report-only cells explain the run state. The rule also covers x64 and Windows `latency` and `t1-main-status`. SCOPE expected no new logic in the script.
2. **Why it matters**: It relaxes an approved Gate 3c rule (nan-025 ADR-014), and nan-031 ADR-001 rejected teaching `t1-evidence` to ignore a job (H3). Gate 3c has accepted wrong evidence before (#6031). Without the change, a queued arm64 `latency` cell blocks evidence, against D-011.
3. **Recommendation**: Accept, with a register row. Any doubt is exit 1 (FR-31), and canary K3 proves the rule on a real run. If K3 fails, the decision returns to the human.

### V-2: Three additions beyond SCOPE and D-001..D-022 are not put to the human

1. **What**: The runner-architecture check, the `openssl` check and the canary cache rule change x64 T1 as well. SPEC states them as settled requirements, without a `[design-review]` mark or an HD item, and ARCH 11 omits them from "Register rows needed".
2. **Why it matters**: Scope additions are the human's decision (H2). The `openssl` check has the widest effect: "`scope` and `t1-verdict` included, so a docs-only run needs `openssl` too" (FR-07). An image without `openssl` would then block every PR, docs-only ones included, although those two jobs run no TLS suite.
3. **Recommendation**: Add one HD item with three parts.
   - Runner check: accept. Without it, a wrong `runs-on` in `rust-test-arm64` passes on x64 and reads as arm64 evidence, against D-005 and D-019.
   - `openssl` check: accept, but leave out `scope` and `t1-verdict`. If the human prefers all jobs, record the effect on docs-only PRs.
   - Canary cache rule: accept. It affects only throwaway branches.

### V-3: Three outcomes are still unproven at merge (HD-2, HD-4, no HD for the third)

1. **What**:
   - AC-20: the changelog entry is visible only at the next release. SPEC reports it as "inputs verified, outcome pending".
   - AC-21: `node --version` needs a rebuilt devcontainer, which the delivery session cannot do.
   - Fork PRs: Goal 1 covers every codebase-touching PR, but the live fork path stays "unproven" (ARCH 9.3, SPEC workflow 5, RISK R-23).
2. **Why it matters**: Shipping with an open criterion or an uncovered risk is a human decision (H4). HD-2 and HD-4 ask for the first two. Nothing asks for the fork path; RISK only says to state it in the merge recommendation.
3. **Recommendation**: Decide HD-2 and HD-4 as SPEC proposes, with a named person and date for the rebuild. Add the fork path as an accepted gap: fork PRs call the same `t1-jobs.yml`, and nan-025 ADR-014 already treats its fork exception as proven by fixture only.

### V-4: AC-02 is met by separate job ids, not matrix cells (HD-5)

1. **What**: AC-02 says `node-hook-client`, `node-package` and `node-wiring-e2e` "have `ubuntu-22.04-arm` cells", and SCOPE proposed adding the label to `matrix.os`. The design uses `node-hook-client-arm64`, `node-package-arm64` and `node-wiring-e2e-arm64` (ADR-001 #6216). OQ-6 gave the architect this choice only for the eight single-cell jobs.
2. **Why it matters**: It changes how an approved criterion reads (H7).
3. **Recommendation**: Accept, with a register row. Suites, runner label and Node versions are the same, and the required check then names arm64 (SR-17).

### V-5: "Warm" in AC-12 means both builds (HD-7)

1. **What**: A run counts as warm only if `build` and `build-arm64` both had an exact cache hit (#6208). NFR-01 also asks for at least two warm runs; AC-12 asks for one.
2. **Why it matters**: It redefines an approved criterion (H7), here to a stricter one. It also makes AC-12 harder to meet (W-1).
3. **Recommendation**: Accept, with a register row. Under the old reading a run with a cold arm64 build could count as warm.

### V-6: Definition of "trivial" (HD-1)

1. **What**: D-015 lets nan-032 fix a trivial product defect but does not define the word. SPEC sets five conditions, among them one shipped file and at most 10 changed lines.
2. **Why it matters**: The definition decides which product changes may enter a CI feature. It refines a human-decided entry (H11).
3. **Recommendation**: Accept. If any condition is false or in doubt, the defect gets its own bugfix.

## Warnings

- **W-1: AC-12 has about 1 minute of margin (HD-8).** ARCH 13 estimates about 14 of 15 minutes and assumes arm64 is as fast as x64. This PR runs the full `negative-proof` on both architectures, which many later PRs will not. Suggested: keep 15 minutes and decide again when the dry run has measured it.
- **W-2: The proof work is larger than the register says.** D-020 says to run the recipes "once". ARCH 9.1 repeats suites 3 to 5 times, adds an alias test job, changes one line of `t1-provision`, and repeats the whole dry run after each fix. SR-01 and SR-04 justify this. HD-3 asks for seven branches but mentions neither the repeats nor the draft PR that RISK proposes for K4. Add both to HD-3.
- **W-3: ADR-001 and the other documents disagree on the runner check outside T1.** ADR #6216 says "Other workflows are not checked". ARCH 5 checks any `GITHUB_JOB` found in the registry, and RISK (Integration Risks) says the `scope` job of the macOS workflow is checked too. The architect should align the ADR text before delivery.
- **W-4: ADRs of other features already state undecided points.** #6208, #6211, #6213 and #6214 are active and contain the content of HD-5, HD-6 or HD-7. All four say "Takes effect when nan-032 merges". If the human rejects one of these points, the architect must correct the matching entries as well as the nan-032 ADRs.
- **W-5: `product/v2/plans/cicd.md` will be out of date.** Its T1 row lists Linux x64 only, and it says one platform-support declaration drives the CI matrix, which D-004 decided against. The nan-027 row stays valid, because it covers tested release candidates in T2. uni-zero owns this file; update it outside nan-032.

## Detailed Findings

### Vision Alignment

- PL-SHIP (#6049): "every change is proven behavior-safe at the client/server and store boundaries before it merges". ARCH 1 adds 14 gating arm64 cells to the only required check. SCOPE keeps PL-SHIP at `delivery:partial` and names the owners of its open clauses (D-016).
- Goal `platform` (#5689): the feature supports it through PL-SHIP and does not touch the extension contract.
- Principles 1 to 5 and 7: not applicable. ARCH 3: "No Rust file and nothing under `packages/unimatrix/lib/` changes." Only a trivial product fix could change that (V-6).
- Principle 6 (single binary, client as adapter): unchanged. The higher Node floor affects only the JS client. Node 18 and 20 are end of life, and D-008 is a human decision.
- Principle 8 (no secrets in databases): unchanged. New jobs keep `persist-credentials: false` and read-only permissions (SPEC NFR-05). `tools-check` creates a throwaway CA; RISK notes that its files can remain on the runner if the helper fails.

### Milestone Fit

- The work extends the T1 tier. `release.yml`, T2, new remote suites and new macOS/Windows coverage stay out in all three documents (D-003, D-007).
- `cicd.md` places the first arm64 build and tests after merge, in nan-027. nan-032 moves them before merge by human decision (D-002, D-010). No nan-027 deliverable, such as candidate artifacts, is built here.

### Architecture Review

- OQ-6 and OQ-7 are resolved, as SCOPE asked. V-4 covers the part that goes beyond OQ-6.
- Counts agree across the documents: 45 cells, 33 job ids, 14 gating and 1 report-only arm64 cells. They match SCOPE (36 - 6 + 15).
- D-019 holds: no fallback to x64 results and no bypass (FR-13, canary K4).
- D-006 holds: the classifier files do not change. The `openssl` check still adds a new way for a docs-only run to fail (V-2).
- Commit order separates the Node change from arm64 (ARCH 10), so reverting arm64 keeps the Node change. This answers SR-06 within D-009.
- Two assumptions wait for the dry run: YAML aliases in a called workflow, and the value of `GITHUB_JOB` there. ARCH gives a stop or a fallback for each.

### Specification Review

- All 23 ACs are present, each with a verification method. None is dropped.
- AC-08 can be tested as SCOPE words it. SPEC states the remaining limit: only evidence sees a missing single Node cell.
- "NOT in Scope" matches SCOPE's Non-Goals and adds "Changes to `/uni-release` or `uni-git`".
- SCOPE assumes a squash merge, while `uni-git` requires rebase for a PR with several commits. The `feat!:` subject on the `engines` commit covers both. The merge method is still the human's choice (HD-2).

### Risk Strategy Review

- 25 risks; every SR has a row in the traceability table. The scenario totals match the listed scenarios (3, 41, 58, 15).
- The two risks that matter most for PL-SHIP, false arm64 evidence (R-02, R-03) and a relaxed evidence rule (R-05, R-06), have selftests plus real-run proof.
- RISK lists which scenarios change if HD-1 to HD-8 go the other way. V-2 and the fork path have no such entry, because no HD item exists for them.
