# Alignment Report: vnc-051

> Reviewed: 2026-12-31
> Artifacts reviewed:
>   - product/features/vnc-051/architecture/ARCHITECTURE.md (with ADRs #6521, #6524, #6526 to #6530)
>   - product/features/vnc-051/specification/SPECIFICATION.md
>   - product/features/vnc-051/RISK-TEST-STRATEGY.md
> Scope source: SCOPE.md, DECISIONS.md (D-001 to D-066), SCOPE-RISK-ASSESSMENT.md
> Vision source: product/PRODUCT-VISION.md, goal entries #5957, #5681, #6493

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Vision Alignment | PASS | Advances `personal-cloud`; protects per-project isolation |
| Milestone Fit | PASS | Later work (#1190, #1246, #1220, retention) stays out |
| Scope Gaps | WARN | AC-23 in the specification drops "who may run the command" (W-1) |
| Scope Additions | VARIANCE | Added refusals and criteria without recorded human approval (V-2) |
| Architecture Consistency | VARIANCE | Two limits on the human decision D-064 are unconfirmed (V-1); W-2 to W-4 |
| Risk Completeness | PASS | All SR-01 to SR-17 traced; residual process risk noted (W-5) |

Totals: 3 PASS, 1 WARN, 2 VARIANCE, 0 FAIL.

## Scope Alignment

| Type | Item | Details |
|------|------|---------|
| Gap | Docs: who may run the command | SCOPE AC-23 requires it; specification AC-23 does not list it (W-1) |
| Addition, human-approved | `--dry-run` (D-028); refusal for unreadable directories (D-036); crash durability (D-037); free-space refusal (D-038); caller rule (D-039, D-055, D-065); refusal of an archive others can write to (D-041, D-046); keeping unverified indexes (D-053); "searchable" (D-054, D-066) | No action |
| Addition, human concurred (D-056) | Pre-merge Docker smoke and `just docker-smoke` (D-047); unreadable source store (D-048); unusable-archive guard (D-050) | No action |
| Addition, no recorded human approval | D-057 to D-062; AC-10 (d) and (e) | V-2 |
| Addition, tests of stated goals | AC-36 to AC-40 | Acceptable: they verify SCOPE goals and SR-13, SR-16, SR-17, without new behaviour |
| Simplification | `--dry-run` only in slug mode | D-028 left this to the architect; rationale in ADR #6528 |
| Simplification | Local mode has no `.partial`, sync, caller or space check | D-033, D-044; SIGKILL leftovers accepted by the human (D-040) |

## Variances Requiring Approval

### V-1. Two limits on D-064 (human decision)

1. **What**: D-064 says the AC-43 and AC-44 errors "name both owners and print `chown -hR` for the store directory", without exceptions. The design adds two:
   - no command is printed if the store base belongs to root and the database to the server's user;
   - if `unimatrix.db` is a link, the error names its target and says the command does not reach it.

   FR-16 marks both "Awaiting confirmation at design-review". ARCHITECTURE.md, ADR #6530 and RISK-TEST-STRATEGY.md (R-05 scenarios 5 and 8) treat them as settled, SCOPE.md does not mention them, and the specification still says "Open Questions: None".
2. **Why it matters**: It narrows a human decision on trust and an acceptance criterion (authority matrix H1, H7, H11).
3. **Recommendation**: Accept both. The first avoids a command that hands the server's store to root. The second avoids advising the operator to give away a file that a link points to. Record the decision, remove the marker in FR-16, and add the limits to SCOPE.md.

### V-2. Behaviour added after approval without recorded human approval

1. **What**: SCOPE.md was approved at D-015. The human reviewed D-047 to D-052 (D-056). These later additions were decided by uni-zero-design, or have no register entry:

   | Source | Addition |
   |---|---|
   | D-058, AC-48 | Changes error texts and help of `export --slug` and `import --slug`, which #1245 does not cover |
   | D-059 | New refusals: unreadable `archive`, `archive/<slug>` or `HOME` |
   | D-061 | New refusals: free space cannot be determined; unreadable `vector`. Also defines the results for an unreadable `vector_map` and a closed stdout |
   | D-060 | Narrows AC-12: an unverified index that keeps changing for 10 s is dropped |
   | D-057, D-062 | Set the boundaries of the D-036 and D-050 refusals |
   | AC-10 (d), (e) | New refusals: store bind-mounted at the archive; linked file in a store. Source is ADR #6524; no D-number |

2. **Why it matters**: Adding to SCOPE.md or redefining a criterion is reserved for the human (H2, H7). Each refusal can block an operator's snapshot.
3. **Recommendation**: Accept as one batch and record it. Each item follows from a human decision (D-003, D-024, D-036, D-038, D-053) or makes the dry run match the real run (D-029). D-058 is the one to look at separately, because it reaches other commands; it changes texts only, and AC-48 requires that both still fail in the same cases.

   The earlier uni-zero-design entries D-031 to D-034 and D-042 to D-044 also amend criteria (AC-27, AC-33, AC-35) or limit guarantees to slug mode, and have no recorded concurrence. Include them in the same confirmation.

## Warnings

| ID | Finding | Suggested fix |
|---|---|---|
| W-1 | SCOPE AC-23 lists "the free-space refusal, who may run the command". Specification AC-23 has only "the free space needed" and omits the caller rule (D-039). Its archive repair covers "cannot write to (D-050)" but not "cannot read" (D-059). The R-20 review checks against this list, so the omissions would pass | Add the three topics to specification AC-23 |
| W-2 | ADR #6530 lets root switch to "the owner of the directory at fault if the base itself cannot be looked at". D-065, FR-15, FR-16 and ARCHITECTURE.md name only the owner of the store base. The snapshot is refused either way, but this is a trust rule (H1) | Confirm with V-1 and add it to the specification, or remove it from the ADR |
| W-3 | SCOPE AC-10 can be read as refusing a link loop at any directory under the store base. ARCHITECTURE.md and ADR #6524 skip loops in neighbouring stores and refuse only for the source. FR-13 and AC-46 cover only the source for causes other than permissions | State in FR-13 that loops in other stores are skipped, and that other errors there are refused |
| W-4 | D-063 lists the ADR set as #6521, #6515, #6522, #6516, #6518, #6523 and #6520. All but #6521 are superseded; ADR-INDEX.md has #6524, #6530, #6526, #6527, #6528 and #6529 | Append a register entry that points to ADR-INDEX.md instead of listing IDs |
| W-5 | Container evidence depends on a manual `just docker-smoke` before merge. The strategy itself says it "can be forgotten or run on an older commit" (R-02) | No design change; Gate 3c must check the cited commit |

## Detailed Findings

### Vision Alignment

- **Goal**: `personal-cloud` (#5957) requires each project to be "fully isolated (own DB, vector index, hash chain, analytics)" and operation without ops friction. One command snapshots one slug from a running distroless container (AC-01), and FR-09 to FR-14 keep it from writing to any store.
- **Enabling work**: It unblocks ass-115 and the #1240 verification, which serve `trusted-identity` (#6493).
- **Principle 1, hash chain**: Supported. The source is opened read-only without fallback in slug mode (AC-28), never through `SqlxStore::open()`, and the copy is exact (FR-21).
- **Principle 2, audit log**: Not affected. A snapshot changes no knowledge state. The documents do not discuss auditing the export of full query history; this matches the existing `--out` command.
- **Principle 3, capability checks**: N/A for an offline operator command. Access is controlled by the operating system user (D-039).
- **Principle 5, graceful degradation**: An unusable index gives an empty `vector/` and a warning, not a failed snapshot (FR-27).
- **Principle 6, single binary**: No new dependency and no server, schema, MCP or config change (ARCHITECTURE.md, System Overview). The busybox repairs are printed advice, not a requirement of the command.
- **Principles 4, 7, 8**: N/A. No change to the graph, the hot path or stored secrets.

### Milestone Fit

- "NOT in Scope" of the specification matches the SCOPE.md non-goals: #1190, #1246, retrieval, retention, scheduling, live backup and restore.
- `SavedIndex::check` is needed for AC-12, AC-14 and AC-27 and does not anticipate #1190; ADR #6526 leaves the identity check to that issue.
- I did not check the `goal:*` label of #1245.

### Architecture Review

- All nine SCOPE goals have a component and an ADR. The archive location follows D-024 (ADR #6521), not the replaced D-017.
- Changes to shared code are bounded: `ensure_data_directory` changes only its error, `load` keeps its behaviour, and `resolve_slug_store` keeps its signature.
- ADR #6529 replaces #6416, an ADR of nan-007. It keeps the `--out` guards and splits the rules by mode, as SCOPE.md states.
- The accepted gaps match D-035 and D-040.
- Deviations: V-1, W-2, W-3.

### Specification Review

- AC-01 to AC-35 keep their numbers, and differences from SCOPE.md are marked "Amended". Not marked: the omissions in W-1.
- AC-19 is narrowed to write failures; read failures fall under AC-12. This follows D-023 and D-027.
- FR-36 lists the permitted local-mode changes and matches D-008 with its exceptions (D-009, D-010, D-019, D-026).

### Risk Strategy Review

- Every scope risk maps to an architecture risk, and every row of the behavioural table has a scenario that drives the real command (B-01 to B-12).
- The priorities fit the vision: store isolation (R-01), silent index loss (R-03), the user switch (R-05) and image-only behaviour (R-02) are Critical.
- The scenario counts in "Coverage Summary" match the listed scenarios.
- "No open questions" should wait for V-1.
