# bugfix-1099 — Decision Register

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve revised fix (hnsw_rs 0.3.5 upgrade + graph_revision=1 marker + one-time background rebuild/swap in graph_rebuild.rs) and new ADR-001 (bugfix-1099) amending ADR #63? | Approved; architect corrects #63, #6115, #180 | human | — | Root cause evidenced; architect + reviewer concur |
| D-002 | diagnosis | Post-compaction crash restores entries under wrong ID (pre-existing) — fix here or separately? | File separate bugfix issue, first in queue, same release | human | — | Keeps 1099 scope; meets reviewer same-release condition |
| D-003 | diagnosis | Corrupt index files crash the process (pre-existing) | File separate issue | human | — | Out of 1099 scope |
| D-004 | diagnosis | Residual loss ~0.001% at 50/500 points after upgrade | Accepted | human | — | H4 |
| D-005 | diagnosis | Unfixed upstream level-scale-on-reload defect; send drafted upstream report? | Accept defect; do NOT send upstream report | human | — | No measurable harm |
| D-006 | diagnosis | Replacement for nan-031 loss-rate checks weakened by 0.3.5 fixed seed | Add 1,000-point full-reachability test (search + search_filtered); add varied-input sampling check; correct ADR #6115 | human | — | Keeps empty-bucket defect covered |
| D-007 | diagnosis | Bound rebuild across projects (reviewer condition 1) | Include in this fix | human | — | Rebuild introduced by this fix; not scope widening |
| D-008 | delivery | D-006 rationale ("keeps empty-bucket defect covered") is false — 0.3.5 fixed seed puts first 17 points at level 0, so no test exercises the empty-bucket defect | Accept gap; tests per D-006 stand; sole guard is hnsw_rs >= 0.3.5 requirement (ADRs #6159, #6162). Corrects D-006 rationale | human | — | H4 |
| D-009 | delivery | ADR #6162 sampling check removes nan-031 rebuild loop | Replaces nan-031 D-038 (uni-zero-design, not human-decided; no H11) | uni-zero-bugfix | ADR #6162, D-006 | Sampling check supersedes the loop's purpose |
| D-010 | delivery | Gate 3 warning: arm64 Linux not run | arm64 Linux must be run before merge; the warning is not acceptable as-is. No ci.yml edit (CI changes via issue) | human | — | Supported platform |
| D-011 | delivery | arm64 Linux run before merge (D-010) | Accepted gap for PR #1130; merge on x64 evidence; T1 linux-arm64 job filed as #1133 | human | — | supersedes D-010 |
| D-012 | delivery | Independence check on D-009 — citation completeness | D-009 Source corrected: ADR #6162 → current #6170; add nan-031 D-036 (human) as the purpose now served by the stricter sampling check. D-009 decision unchanged | uni-zero-bugfix | uni-zero-reviewer independence check, ADR #6170, nan-031 D-036 | Reviewer CONCUR; citation fix only |
