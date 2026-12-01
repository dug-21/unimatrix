# nan-025-agent-2-testplan report (Stage 3a)

Files: product/features/nan-025/test-plan/{OVERVIEW, entry-point-layer, t1-workflows, toolchain-pin, build-once, rust-test-quarantine, infra-smoke-model-cache, init-temp-home, negative-proof, size-ratchet, cargo-deny, gate-contract, gate3c-retirement, dockerfile-usage-protocol}.md

Coverage: every R-01..R-32 (R-30 eliminated) mapped in OVERVIEW; 16 canaries assigned to component plans; 7 selftest files specified case-by-case; all AC-01..AC-24 + AC-11b covered.

Integration harness: infra-001 harness/suites unmodified; no new infra-001 tests; smoke via `just infra-smoke`; Stage 3c `just infra-suite SUITES="protocol tools lifecycle"`.

Open questions: OQ-T3 (`failed` vs `failed+error`; plan follows ADR-011). OQ-T1/T2/T4 closed by rulings 7/6/8.

Gate 3a rework iteration 1: F-2 TP-2 now major.minor; F-3 canary 10/15 aligned to rulings 5/6, init-temp-home hedge removed; F-4 8 selftest files (`infra-smoke.test.js`) in OVERVIEW, infra-smoke-model-cache, gate-contract GC-3.

Unimatrix entries consulted: #6018, #6015, #5192, #5781, #3548, #4202, #2758, #1204

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-025 ADRs #6015/#6018, gate lessons (#2758 grep test names at 3c, #4202 named tests not implemented, #1204 cross-reference pseudocode edge cases)
- Stored: nothing novel to store -- plan applies existing patterns; novelty (CI selftest fixtures) to be judged after Stage 3c execution
