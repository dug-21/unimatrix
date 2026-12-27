# Decision Register — bugfix-1195

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve diagnosis and architect-revised docs-only fix (one new directory per snapshot via `$SNAP_DIR`)? | Approved | uni-zero-bugfix | Issue #1195; diagnosis comment 8133318043; design review 8133357295 | Root cause shown in code (snapshot.rs writes `{out_parent}/vector/`, layer.rs reads `{db_parent}/vector/`); architect concurs; docs only, no contract change |
| D-002 | diagnosis | Also fix `docs/testing/eval-two-corpus-model.md:87-98` (same bad example, not named in the issue)? | Yes | uni-zero-bugfix | D-001; issue #1195 expected behavior | Same defect, same fix; leaving it would ship known-bad guidance |
| D-003 | diagnosis | Add callout lines: don't trust results from snapshots already sharing a directory; on `snapshot` failure delete the directory and retry? | Yes | uni-zero-bugfix | D-001 | Part of correcting the guidance; no contract change |
| D-004 | diagnosis | Amend ADR #3524 (shared-directory example, invalid commands)? | Yes, uni-architect via context_correct; does not block PR | uni-zero-bugfix | bugfix-1182 D-005 precedent; standing guidance: ADR corrections are architect-owned | Correction of stale content, not a reversal (not H3) |
| D-005 | diagnosis | Correct Unimatrix entries #2660, #4647, #2806 (write snapshots straight into `/tmp`)? | Yes, this cycle | uni-zero-bugfix | D-001; uni-zero-reviewer stance (comment 8133378343) | Same defect in knowledge layer; correction, not new scope |
