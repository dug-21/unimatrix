# nan-025-vision-guardian report

- Report: product/features/nan-025/ALIGNMENT-REPORT.md
- Status: PASS 3 / WARN 2 rows (+5 itemised WARNs) / VARIANCE 2 / FAIL 0
- Variances:
  - V-1 OQ-A: ndp agents and legacy protocols are excluded from D-019 retirement and from the `one-method-guard` scope. Human chooses: accept the exclusion and record it with a follow-up issue, or delete them in nan-025.
  - V-2: the Gate 3b validator's "500-line FAIL" is replaced by warn-only ratchet findings, and the disposition at the gate is unspecified. Human confirms whether touched or grown files still FAIL at Gate 3b.
- Revision 3: V-3 is resolved by D-028 and WARN-6 is absorbed into FR-63. PASS 5, WARN 1 (WARN-2), VARIANCE 0, FAIL 0.
- Revision 2 (after D-022..D-027): PASS 4, WARN 1, VARIANCE 1, FAIL 0. V-1, V-2, WARN-3, WARN-4 and WARN-5 are resolved. New V-3: the per-crate line-conservation exemption in the D-023 size gate (R-32) loosens a human decision. The extra proof globs are accepted (fail-safe superset). The three withdrawn FRs (07a, 13a, 26a) leave no AC gap. New WARN-6: Gate 3b needs `git fetch` access.
- Revision 1 key WARNs: "cannot merge" and PL-SHIP done_when (1) stay unmet; same-repo PRs now test the head ref, not the merge ref (C-2 accepted); new D-### commit rule; post-merge-only evidence (C-3); meta-layer size.

Unimatrix entries consulted: #5689, #5980, #5984, #6000, #6009, #6011, #5915, #5180; goals #5681–#5957 listed.

## Knowledge Stewardship
- Queried: context_search for vision alignment patterns. No relevant prior vision patterns.
- Stored: nothing novel to store. Both variances are specific to this feature, and no cross-feature recurrence is evidenced.
