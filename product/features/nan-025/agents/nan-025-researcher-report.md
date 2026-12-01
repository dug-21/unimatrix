# nan-025-researcher report

- Output: product/features/nan-025/SCOPE.md (23 ACs, 14 behavioral outcomes, 10-row check inventory; open questions resolved per D-012..D-021)
- Decisions applied: D-001..D-021 (D-011 and D-012..D-021 applied after scope review, verified in DECISIONS.md)
- Unimatrix entries consulted: #5973, #840, #5327, #5980, #5915, #5912 (+ briefing)

## Key findings
- No justfile, rust-toolchain.toml or deny.toml exist; no required status checks on main.
- A root rust-toolchain.toml would override `dtolnay/rust-toolchain@1.89` in release.yml (D-010 conflict).
- test-count guard is duplicated (ci.yml hook-client-audit + nan-024-e2e test-count).
- build-once already exists in nan-024-e2e.yml; D-007 deferral not forced.
- 139 .rs files >500 lines (W0 baseline); 38 `#[ignore]`; 37 smoke markers; infra-001 preflight satisfied by same-SHA artifact.
- Merge-blocking (UO-01) only effective once T1 is required — out of scope per #1064.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-019/nan-022 CI gate patterns, #5915 Gate 3c lesson; context_get on the six named entries
- Stored: nothing novel to store -- toolchain-override finding is candidate for architect to store as part of the pin ADR once decided
