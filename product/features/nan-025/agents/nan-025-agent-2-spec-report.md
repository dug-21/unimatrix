# nan-025-agent-2-spec report

Output: product/features/nan-025/specification/SPECIFICATION.md

- 57 FRs (FR-01..FR-57), 9 NFRs, AC-01..AC-23 and UO-01..UO-14 all carried and mapped.
- Evidence rule: [GH-RUN] ACs are verified only from a real T1 run on the PR HEAD SHA (lesson #5915), not from config inspection.
- Architect-owned choices are expressed as requirements/constraints only (§8).
- W0 test/production classification adopted from ass-111 S8 R1 (OQ-01).
- Open questions: OQ-01..OQ-07.

## Revision 2 (architecture alignment)
- Aligned to ARCHITECTURE.md and ADR-001..014: ADR-012 W0 classification, pin 1.89.0 via RUSTUP_TOOLCHAIN, t1.yml/t1-pr.yml/t1-jobs.yml, ci.yml + nan-024-e2e.yml deleted, nextest quarantine.json, model.lock, exit codes 0/1/2 + T1-GATE marker, t1-evidence, one-method-guard, 16 retired paths. FRs renumbered FR-01..FR-62.
- OQ-01..05 and OQ-07 resolved; OQ-06 kept; OQ-A added (ndp/legacy retirement scope).
- Conflicts: C-1 binary-verify vs MCP shim (needs architect); C-2 AC-01 'single workflow / every pull_request' interpretation; C-3 AC-15 live no-op only after merge.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- Unimatrix unavailable: "Agent registry error: database error: pool timed out while waiting for an open connection" (context_get #5915 and #5180 failed the same way). Revision 2: Unimatrix recovered; consulted #5915, #5984, #5986, #5992, #5993, #5995. Revision 1 used the SCOPE/SRA citations of #5915, #5180, #5973, #5912, #840, #5327 and #5980 instead.

## Revision 3 (risk-review alignment)
- Absorbed t1-provision, ci-env, t1-registry.json, nextest.toml, NEGATIVE_PROOF_SHIM_LOG, Node one-method-guard/t1-evidence, t1-workflow-lint; revised negative proof (controls, fault signals, shim argv), verdict, evidence selection, guard, nextest triage, rust-cache key. ADR IDs updated (#6001-#6006). AC verification aligned to RTS evidence classes (GH-RUN/CANARY/SELFTEST/LOCAL/REPO). C-1 resolved. OQ-B added (canary approval). FRs now FR-01..FR-62 (renumbered within sections E-L).
- Unimatrix entries consulted (cumulative): #5915, #5984, #5986, #5992, #5993, #5995.

## Revision 4 (final architecture pass)
- Absorbed inventory floor, exit-probe-check, path-set additions + self-audit, T1_NEEDS via env, composite rules, nextest override validation, matrix name template/t1-evidence mapping/captured fixture, prose-only allow marker + --new-allows in Gate 3c, infra-smoke failed+error classification. ADR IDs #6007-#6011. FR numbering stable; added FR-07a, FR-13a, FR-26a.

## Revision 5 (simplified architecture, D-022..D-027)
- Withdrew FR-07a, FR-13a, FR-26a; rewrote FR-02/12/13/48/50/57/62 per D-024; added FR-63 (Gate 3b size-ratchet-gate incl. rename/conservation/freshness), FR-64 (Gate 3c inventory comparison + ${{ grep), FR-65 (CLAUDE.md line), FR-66 (required-check handoff); AC-11b, AC-24 added. ADR IDs #6012-#6019. OQ-A/OQ-B closed; OQ-C (path-set additions) open.

## Revision 6 (D-028..D-034)
- FR-63/AC-11b per D-028 (no conservation; preconditions). OQ-C closed (D-029). Canaries 15/16 in AC-13/14 (D-030). FR-12/constraints cite D-031. FR-26a restored (D-032), AC-07 + selftest. GH #1070 cited (D-022/D-033). Canary count 16 (D-034). ADR-011 #6021, ADR-012 #6020.
