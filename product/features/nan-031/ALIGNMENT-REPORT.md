# Alignment Report: nan-031

> Reviewed: 2026-12-23
> Artifacts reviewed:
>   - product/features/nan-031/architecture/ARCHITECTURE.md
>   - product/features/nan-031/specification/SPECIFICATION.md
>   - product/features/nan-031/RISK-TEST-STRATEGY.md
> Vision source: product/PRODUCT-VISION.md
> Also read: SCOPE.md, SCOPE-RISK-ASSESSMENT.md, DECISIONS.md, ADR-INDEX.md, nan-031 ADR-001..009, amended nan-025 ADRs, goal #5689, capability #6049
>
> **Note (2026-12-24):** Design-review decisions D-028 to D-043 in `DECISIONS.md` postdate the findings below, which are unchanged and were not re-reviewed.
> - V-1: accepted (D-031).
> - V-2: the recommended fix is superseded. A green `main` is follow-up validation, not an acceptance criterion, and gates neither merge nor closing #1080 (D-040, D-041).
> - V-3: process text approved (D-032, D-042).
> - V-4: residual risk accepted, with an added "CI machinery changed" call-out (D-033).

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Vision Alignment | PASS | Advances PL-SHIP (#6049) under `goal:platform`. No architectural principle is weakened |
| Milestone Fit | PASS | Matches the nan-031 row in `product/v2/plans/cicd.md`. nan-026 to nan-029 work stays out |
| Scope Gaps | VARIANCE | No evidence item requires `main` to read green (V-2) |
| Scope Additions | WARN | Five additions, all traceable to a risk or constraint. One contradicts SCOPE wording (W-1) |
| Architecture Consistency | VARIANCE | AC-02 narrowed (V-1); consumer list incomplete (V-3) |
| Risk Completeness | VARIANCE | Self-exempting PR is open and needs a human decision (V-4); W-2, W-3 |

Checks: 2 PASS, 1 WARN, 3 VARIANCE, 0 FAIL. Findings: 4 variances, 5 warnings.

## Scope Alignment

| Type | Item | Details |
|------|------|---------|
| Gap | `main` reads green after delivery | D-006 and SCOPE Goal 7. See V-2 |
| Gap | AC-02 on a code change with a guard violation | See V-1 |
| Addition | Prune of allowlisted files before every gate (FR-11, ADR-003 #6099) | Not in SCOPE. Answers SR-06, which offered "add a check" or "record as an accepted residual" |
| Addition | `negative-proof` runs when `before` is not an ancestor (FR-09, ADR-011 #6081) | SCOPE Background 2: "`negative-proof` keeps its own narrower scope unchanged". See W-1 |
| Addition | `just t1-macos-status` reader | Serves AC-22 and E10 |
| Addition | One process per Node test file, 180 s limit, macOS 270 s deadline (ADR-007 #6086) | Serves AC-18 and SR-04 |
| Addition | `pipeline_e2e.rs` split (ARCHITECTURE section 12) | Required by the size limit, because AC-17 edits the file |
| Simplification | macOS isolated in `t1-macos.yml` | Rationale: a queued job holds the whole run open. SCOPE approach 7 left this to design |
| Simplification | Workflow matrix stays static, checked against the declaration | Rationale: dynamic job names break the registry mapping. Matches SCOPE approach 5 |

All 22 acceptance criteria appear in the specification with their SCOPE IDs and an evidence stage.

## Variances Requiring Approval

### V-1. A code change with a guard violation runs no gates (VARIANCE, H7)

1. **What**: SCOPE AC-02 says "Any change touching a codebase path runs the full T1 graph". FR-12 adds "provided the scope job succeeded", and FR-13 says a guard violation means "no gate job runs, on code changes too". The specification closes this itself (OQ-D). The register has no entry for it.
2. **Why it matters**: It narrows an approved AC. The effect is fail-safe: the verdict is red. The cost is that an author with a retired command form gets no test results until it is fixed.
3. **Recommendation**: Accept, and record it in `DECISIONS.md`. The alternative is to let gates run on `code == 'true'` even when the guard fails. That needs a new verdict row and an ADR-002 correction.

### V-2. Nothing requires `main` to read green (VARIANCE, scope gap)

1. **What**: D-006 defines done as including "`main` is green". The AC-21 post-merge item only asks that the reader "selects the earlier full run". ARCHITECTURE section 14 and R-06 scenario 13 say the same. All of these pass while `main` is red. ARCHITECTURE states that the newest T1 run on `main` failed.
2. **Why it matters**: D-003 and D-012 set the outcome as a green, usable T1. The feature could complete every listed item without reaching it.
3. **Recommendation**: Fix. Add a post-merge item to the specification, ARCHITECTURE section 14 and R-06: `just t1-main-status` exits 0 on `main` after the merge, run ID cited. No scope change is needed.

### V-3. Consumer list for the exit contract is incomplete (VARIANCE, H9)

FR-21 requires ARCHITECTURE to list "every consumer of the T1 exit contract". Two instructions are missed or only partly covered.

| Consumer | Current text | Problem after merge |
|---|---|---|
| `.claude/skills/uni-zero-delivery/SKILL.md:38` | "CI is green across the full matrix (`gh pr checks`). No skipped required jobs." | Not listed. An unassigned macOS job makes `macos-status` red, so this check would hold up a merge recommendation. A docs-only PR has every gate skipped |
| `.claude/agents/uni/uni-validator.md:153` | "every gating cell success incl. macOS/Windows" | Listed, but the proposed H9 text covers only exit 3. macOS cells leave the T1 registry, so "incl. macOS" cannot be met |

1. **What**: See the table. C-06 also names only `uni-validator.md` and two protocols, while ARCHITECTURE section 5 lists `uni-tester.md` and `USAGE-PROTOCOL.md` too.
2. **Why it matters**: The first item brings back through a checklist what D-015 removed from CI: macOS runner shortages blocking delivery.
3. **Recommendation**: Fix. Add the skill to the consumer table, extend the proposed text to cover macOS, and align C-06. Then ask for one H9 approval covering all files. The edits must land with the code (FR-21).

### V-4. A PR can still make itself green (VARIANCE, H1/H4)

1. **What**: A PR that rewrites the classifier, the verdict or a workflow can turn its own check green. The specification marks this "Not accepted: open, pending human decision (H1)". ADR-002 says "Review is the only control".
2. **Why it matters**: PL-SHIP depends on the one required check being honest. Review is not enforced today: branch protection on `main` has `required_approving_review_count: 0`, `require_code_owner_reviews: false` and `enforce_admins: false` (read 2026-12-23). The exposure predates this feature, since nan-025 already let a PR edit its own verdict.
3. **Recommendation**: Human decides before delivery. Either accept the residual in the register, or change branch protection. With a single maintainer, requiring code-owner review can block the owner's own PRs, so check that first.

## Warnings

| ID | Finding | Recommendation |
|---|---|---|
| W-1 | `negative-proof` scoping changes, while SCOPE says it stays unchanged. The change only adds runs | Acknowledge in the register along with V-1 |
| W-2 | AC-17 and D-018 ask for seed reachability to be asserted. ADR-009 rebuilds the fixture up to 5 times first, and says a real regression "still fails, after 5 builds". R-15 shows that is not general: a defect that loses a seed in half of all builds passes about 97% of the time | Correct the ADR sentence. Consider failing when the measured rebuild rate is well above 0.7% |
| W-3 | Risk strategy defects are out of date or open. DD-7 is listed open, but FR-10 and the residual table already have the requested wording. DD-6 is still open: ARCHITECTURE section 4 and ADR-002 claim any over-broad allowlist line turns its PR red | Close DD-7. Narrow the DD-6 claim in both places |
| W-4 | The risk strategy calls the prune script `noncode-prune.js` and "JavaScript". ARCHITECTURE (C6, section 11) defines `noncode-prune.sh` | Correct the risk strategy before pseudocode |
| W-5 | OQ-A is assigned to "Primary". D-016 is a human decision and says skipped means missing. A separate state for docs-only runs would overturn it (H11) | Keep the literal wording, or ask the human. The primary cannot change it alone |

## Other Human Decisions Already Raised by the Design

| Item | Source | Design recommendation |
|---|---|---|
| Paid arm64 runners | D-020, ARCHITECTURE section 10 | Do not adopt now |
| `compat-matrix` and `headless-smoke` (16 cases) run in no T1 gate | ARCHITECTURE question 4 (H4) | File an issue |
| Owner of post-merge evidence, and whether #1080 stays open until recorded | OQ-C (primary) | None given. Seven ACs depend on it |

## Detailed Findings

### Vision Alignment

- **Goal**: #6049 PL-SHIP advances #5689. The feature keeps the required check usable and does not claim more: SCOPE and D-021 keep PL-SHIP at `delivery:partial`.
- **Proven clause protected**: AC-20 and R-21 re-prove the broken MCP response and broken install layout through the new gate.
- **Principle 6 (client is an adapter)**: `lib/platform-modes.js` has no dependencies. FR-25 and R-12 pin refusal behaviour and text.
- **Principle 5 (graceful degradation)**: no ML path changes. The `hnsw_rs` defect stays in the product and is tracked in #1099.
- **Principles 1-4, 7, 8**: not applicable. No change to storage, audit, capability checks, graph, hot path or secrets. NFR-05 keeps a read-only token and no secrets.
- **Platform support**: macOS and Windows stay remote-only, which matches the supported modes. macOS coverage becomes non-blocking by human decision (D-015), with missing coverage always reported.

### Milestone Fit

- The outcome matches the `cicd.md` row: docs-only PRs skip gates with a recorded reason, no local suite runs off Linux, T1 takes 15 min or less.
- linux-arm64 and the T2 matrix stay with nan-027. Completion-rate computation and drift detection stay with nan-029. This feature only records the data.
- #1068 already lists D-019 and D-027. The note at the end of ARCHITECTURE is therefore mostly done; only the record format remains to be posted.

### Architecture Review

- The verdict is a closed table with two green rows (section 5), which meets Goal 2 and AC-06.
- `t1-macos.yml` satisfies D-015 and D-016. Section 2 step limits add up to 28 of 30 minutes, as stated.
- The allowlist matches the SCOPE recommended list (22 lines).
- `just t1-main-status` implements D-023 and goes further, by refusing green when untested code follows the run.
- ADR-008 notes that scope-skipped pushes no longer refresh `main` caches, so cold first runs may become more common. ARCHITECTURE section 9 omits this. D-026 excludes cold runs from the budget, so AC-12 is unaffected.
- Deviations: V-1, V-3, W-2, W-3.

### Specification Review

- Post-merge items are separated from pre-merge ones, and ER-01 forbids reporting them as passed. ER-03 forbids a diff-base override.
- "NOT in scope" agrees with the SCOPE non-goals.
- Deviations: V-1, V-2, W-1, W-5, and C-06 under V-3.

### Risk Strategy Review

- All 21 scope risks are traced. SR-07 and SR-08 are marked accepted with a reason.
- R-01 (skip path reported without a real run) is ranked Critical, which fits lesson #6031.
- All 13 entry points have a scenario that uses the real entry point. Fork PRs (E4) may be recorded as unproven.
- Deviations: V-2 (no scenario requires a green `main`), V-3 (R-07 scenario 8 checks only the consumers ARCHITECTURE lists), W-2, W-3, W-4.
