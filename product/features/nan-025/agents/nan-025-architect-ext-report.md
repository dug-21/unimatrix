# nan-025-architect-ext report — Gate 3a F-1 (t1-provision inputs)

## Verdict
Accepted. The pseudocode `t1-provision` input extension is consistent with ADR-004 and ARCH §3.2 intent:
- `nextest-deny` is a flag compared `== 'true'` (R-26 string-`if` rule holds). R-26 "never vacuously green" holds: a job running `just rust-test` / `just deny` without the flag exits 2 on the missing tool. `tools-check` in CI checks nextest/deny only when `T1_NEXTEST_DENY=true`; locally it always does.
- `cache-class` is ADR-006's per-class rust-cache `shared-key` (ARCH §3.4) made explicit; `node-version` feeds setup-node. Both are used only in `with:`, never in `if:` or `run:` (R-24 holds).

## Changes
- `architecture/ARCHITECTURE.md`: §3.2 input list, step 1 (nextest/deny + `T1_NEXTEST_DENY`), step 3 (`shared-key`), step 4 (`node-version`; `model-ensure` last, matching pseudocode); §3.8 negative-proof "every input on" → the five inputs it needs; §6 Integration Surface row; header ID list.
- ADR-004 corrected #6013 → #6024 (context_correct).
- `architecture/ADR-INDEX.md`: ADR-004 row → #6024.
- `pseudocode/t1-workflows.md`: "architect to record" note replaced with the ADR reference; ADR-004 ID updated.

Other docs citing #6013 (brief, RTS, spec, test plan) resolve to #6024 via context_get; not edited.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- no nan-025-specific entries beyond the ADR set; read ADR-004 #6013.
- Stored: entry #6024 "ADR-004 ..." via context_correct (supersedes #6013). No new pattern -- feature-specific.

Unimatrix entries consulted: #6013
