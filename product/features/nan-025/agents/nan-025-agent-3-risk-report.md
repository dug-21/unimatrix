# nan-025-agent-3-risk report (architecture-risk)

Output: `product/features/nan-025/RISK-TEST-STRATEGY.md`

25 risks: 2 Critical, 9 High, 9 Medium, 5 Low. All 14 user outcomes (UO-01..UO-14) are mapped to scenarios that drive the real entry point (a canary branch push, a run on the HEAD SHA, local `just`, or the Gate 3c agent). All 22 scope risks (SR-01..SR-22) are traced.

Top risks:
- R-01: The negative proof can go red for the wrong reason. It has no same-job positive control and no fault-specific signal. SR-20 is only partly closed.
- R-02: nextest runs each test in its own process, so it behaves differently from `cargo test` (shared state, the model loaded in every process).
- R-03: The shim's argv match is `serve --stdio`, but the harness invokes `--project-dir <d> serve --stdio` (client.py:110).
- R-04 / R-05: `t1-verdict` needs-completeness, and how `t1-evidence` handles re-run attempts, duplicate runs and report-only jobs.

Open questions:
1. Architect: adopt the positive control in ADR-011.
2. Architect: fix the shim argv contract.
3. SM: approve canary-branch GH-RUN evidence.
4. Human: OQ-A, the retired-form inventory outside the guard's scope.

Revision 2: I updated the strategy against the revised architecture. I re-dispositioned R-01..R-12 and added R-26..R-31 for `t1-provision`, `t1-registry`, `nextest.toml`, `t1-evidence.js`, the allow marker, and proof runtime. No Critical risks remain; 6 are High. Revision 3 (round 2): 0 Critical and 2 High (R-01 and R-02, both pending evidence); 8 verification scenarios added for the round-2 artifacts; FR references renumbered. Revision 4 (simplified, D-022..D-027): 0 Critical, 2 High, 17 Medium, 15 Low, R-30 eliminated, R-28 validation restored (D-032), canaries up to 16 (D-034). R-32 added for the D-023 Gate 3b size gate (now Low after ADR-012 #6020, D-028; counts 0/2/16/16).

Unimatrix entries consulted: #5999, #5984, #5915, #5189, #5180, #5183, #5991, #5995, #5787, #4311, #5781, #5912, #6001, #6002, #6004, #6006, #6007, #6008, #6009, #6010, #6011, #6012, #6013, #6014, #6015, #6016, #6017, #6018, #6019, #6020, #6021, #6022, #6023

## Knowledge Stewardship
- Queried: context_briefing plus searches for CI false-green, gate rejection and risk patterns. These turned up #5180, #5183, #5189 (verify-by-name and pre-merge-provable gates) and #5915 (CI evidence on HEAD).
- Stored: entry #6000, "CI negative-proof (fault injection) needs a same-job positive control, not just a named-gate FAIL marker", via context_store (pattern spans nan-019 and nan-025).
