# Alignment Report: nan-033

> Reviewed: 2026-12-27, updated the same day after design review (DECISIONS.md D-024 to D-037)
> Artifacts reviewed:
>   - product/features/nan-033/architecture/ARCHITECTURE.md
>   - product/features/nan-033/specification/SPECIFICATION.md
>   - product/features/nan-033/RISK-TEST-STRATEGY.md
> Vision source: product/PRODUCT-VISION.md
> Scope source: SCOPE.md, DECISIONS.md (D-001 to D-037, binding), SCOPE-RISK-ASSESSMENT.md

"Resolved" below means that `DECISIONS.md` contains the decision. The Decided-by column is quoted from there.

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Vision Alignment | PASS | Serves PL-SHIP (#6049, `goal:platform`, D-006). No architectural principle is touched |
| Milestone Fit | PASS | No nan-027 or nan-029 capability is built |
| Scope Gaps | PASS | Every AC is addressed. The fork-start part of AC-21 is a post-merge proof owned by the human (D-035) |
| Scope Additions | PASS | All kept by decision (D-024, D-033) |
| Architecture Consistency | PASS | All variances resolved; the design documents follow D-024 to D-035 |
| Risk Completeness | PASS | Scenarios follow the decisions; D-030 is recorded as a residual without a test |

Counts: 6 PASS, 0 WARN, 0 VARIANCE, 0 FAIL. No variance needs approval.

## Still Open

None. O-1 to O-5 are closed; see Resolved Items.

**Unproven until real runs** (known, not decisions)
- After merge: AC-25, AC-26 and the fork PR start. The human owns them through the PR checklist (D-035). AC-21 must not be reported as fully proven at merge.
- During delivery: the artifact download with `actions: read` (UA-1), the lookup time (UA-2), and the fetch of a commit on no branch in the scope job (UA-4). If UA-4 fails, merges to `main` run in full and part (b) has no benefit.

## Resolved Items

| Item | Subject | Resolution | Decided-by |
|---|---|---|---|
| V-1 | Readings 2 and 4: `timed_out`, `startup_failure` and unknown conclusions count as failures | D-027: accepted, refines D-021 and D-023 | human |
| V-2 | Reading 5: "newer" goes by when gates ended | D-028: accepted, limited to runs created within 7 days (D-030) | human |
| V-3 | Reading 6: a source re-run after it was cited is judged by its latest attempt | D-029: accepted | human |
| V-4 | Option: equal tree id when the source's commit is missing | D-025: refused, per AC-07 | uni-zero-design |
| V-5 | GAP-4: evicted caches on `main` | D-031: accepted, fix is a manual dispatch | human |
| V-6 (was W-4) | Reading 9: a newer run that failed and then passed does not disqualify | D-029: accepted. Side effect: a passing re-run also clears a D-022 block | human |
| Readings 1, 3, 7, 8 | Stricter readings | D-026: accepted | human |
| Process wording | `uni-validator.md:151`, `uni-delivery-protocol.md:398` (D-018, AC-24) | D-032: approved as drafted; delivery applies it | human |
| W-1 | Owner of the fork PR start | D-035: the human, with AC-25 and AC-26 | human |
| W-2 | Cold-cache warning, `rust-cache` pin test, test-split issue | D-033: kept | human |
| W-6 | Reading 9 described as settled before it was | Closed by D-029; R-02 scenario 3 and ARCHITECTURE section 6 now cite it | human |
| O-1 (was W-3) | `SCOPE.md` edit after scope review: macOS exception for `product/process-findings/**` | D-036: confirmed, follows from D-017 | uni-zero-design |
| O-2 | `SCOPE.md` wording on earlier attempts of a newer run; D-031 missing | Fixed: AC-07, the "No newer failure" row and OQ-1 follow D-026 and D-029; D-031 is an accepted residual | document fix |
| O-3 | Brief and acceptance map predated design review | Fixed: decisions, ADR ids, ten cache patterns with `model.lock`, no 7 to 30 day search | document fix |
| O-4 | Specification AC-13 named only a dispatch | Fixed: a passing re-run is named too (D-029) | document fix |
| O-5 | Expected saving in #1156 | Fixed: the issue says about 9 of 12 (D-034) | document fix |

**W-5 stays as a standing condition**, without a register entry: the amended ADRs of nan-025 and nan-031 are live in Unimatrix, with `[nan-033]` parts marked as not in force until merge. If the feature is dropped, the architect removes those parts (ARCHITECTURE section 15).

## Changes Made at Design Review

| Decision | Effect | Alignment |
|---|---|---|
| D-024 (uni-zero-design) | `scripts/ci/model.lock` on the cache-key list | Goes beyond the "Rust cache key" of AC-02. Only adds full runs (D-003) and serves the purpose of D-007 |
| D-030 (human) | No search for runs created more than 7 days ago | Accepts more: such a run, re-run now and failing on the same code, does not disqualify. Recorded in ADR-002, specification and R-03 |
| D-034 (human) | Flake issue, note on #1068, expected saving in #1156 | Done: #1161, a comment on #1068, and #1156 says about 9 of 12 |

**Current ADRs**

| ADR | Now | Before |
|---|---|---|
| nan-033 ADR-001 | #6303 | |
| nan-033 ADR-002 | **#6308** | #6302 |
| nan-033 ADR-003 | #6277 | |
| nan-033 ADR-004 | #6278 | |
| nan-033 ADR-005 | **#6309** | #6296 |
| nan-031 ADR-006 | **#6310** | #6286 |
| nan-025 ADR-003 | **#6311** | #6287 |
| nan-031 ADR-002, nan-025 ADR-010, nan-025 ADR-014 | #6283, #6285, #6288 | |

## Scope Alignment

| Type | Item | Details |
|------|------|---------|
| Gap | Fork PR start (AC-21) | Permissions proven by fixture; the start is a post-merge proof (D-035) |
| Addition | Cold-cache warning, `rust-cache` pin test, test-split issue | Kept (D-033) |
| Addition | Model cache key | D-024 |
| Simplification | Cache-key list matches whole files | Rationale: too much only costs a full run (D-003, D-007) |
| Simplification | Search stops at the first candidate that fails because of a disqualifying run | Rationale: older candidates normally fail too; cost is one full run |
| Simplification | Runs created more than 7 days ago are not searched | Rationale: rare case, about 7 s per lookup (D-030) |

All 28 ACs of SCOPE.md appear in the specification under the same IDs. No difference in meaning was found.

## Variances Requiring Approval

None.

## Detailed Findings

### Vision Alignment

- PL-SHIP (#6049) requires that every change is proven before merge. SCOPE says that the feature "lowers the cost of the required check without weakening it" and completes no `done_when` clause. The specification does not claim more.
- The architectural principles concern the engine and its data. "No Rust file changes" (ARCHITECTURE section 1), so they are N/A. The token is read-only and no secrets are used (NFR-05).
- Evidence stays attributable: the source's run, attempt and SHA are in log, summary and record (FR-13, NFR-07).

### Milestone Fit

- nan-027: no build for `main` commits (D-019).
- nan-029: runner-image drift is excluded. The 7-day limit is to be revisited when it lands (D-012).

### Architecture Review

- Section 14 gives each of the nine readings its direction and decision (D-026 to D-030). Section 13 records GAP-4 as accepted (D-031).
- D-013: `t1-jobs.yml` has a workflow-level `contents: read`, so only `scope` gains `actions: read`, although the callers grant it to the whole called workflow.
- D-015: the lookup limit is 120 s. ADR-004 closes the `main` case of the negative-proof check (SR-13).

### Specification Review

- Q6, "Newer", FR-16, FR-22, AC-02, AC-07, AC-13 and AC-28 carry the decisions.
- No human question is left in "Open Questions".

### Risk Strategy Review

- All 22 scope risks are traced. The two Critical risks, R-01 (false green) and R-04 (red check from the lookup), match D-003 and D-015.
- R-17 is now Low, on the 5.2 GB cache use given in D-031.
- The unproven assumptions (UA-1 to UA-5) are named as such, each with a required proof.
