# nan-025-agent-1-pseudocode — Report

## Output
pseudocode/OVERVIEW.md plus 13 component files: entry-point-layer, t1-workflows, toolchain-pin, build-once, rust-test-quarantine, infra-smoke-model-cache, init-temp-home, negative-proof, size-ratchet, cargo-deny, gate-contract, gate3c-retirement, dockerfile-usage-protocol.
Tool pins applied: just 1.59.0, nextest 0.9.152, deny 0.21.0.

## Open questions / gaps
1. **Extra scripts beyond brief file list** (all under scripts/ci/, needed because ADR-001 bans multi-line justfile logic): ci-pr.sh, tools-check.js, ci-env.sh, e2e-cert.sh, ort-install.sh, build-release.sh, binary-verify.sh, gate-lib.sh/.js, gate-run.sh, smoke-classify.js, deny-classify.js, size-ratchet/{classify,findings,git}.js. Modularity accounting grows by ~600 lines; no file near limits.
2. **rust-test model provisioning**: architecture gives rust-test a model cache but no build artifact. Model-ensure falls back to dev-profile `cargo run -p unimatrix-server -- model-download` (not a release build; keeps no `needs:`). Confirm acceptable under FR-16.
3. **Bugfix validator re-execution conflict**: FR-58/D-019 make the bugfix validator run `just ci-pr`; the current protocol forbids validator re-execution (lesson #5207). Pseudocode follows FR-58; SM/architect to confirm.
4. **Guard hits outside the 17-row list**: `.claude/skills/uni-retro/SKILL.md:205` (`cargo audit`) and `USAGE-PROTOCOL.md:123` (PYTEST_ARGS example normalizes to a pytest smoke match). Both must be reworded or the strict guard fails; added to C12.
5. **Canary 10 wording**: a bare `exit 0` neuter yields proof ERROR (control has no PASS marker); FAIL requires the neutered script to print the PASS marker. Canary specified accordingly.
6. **t1-registry `t1-verdict` entry**: excluded from needs-equality (it is the consumer); t1-evidence still requires it success.
7. negative-proof job calls `t1-provision` twice (just-only for scope, full when run=true).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-025 ADRs (#5982..#6023), md-only delivery pattern #1258, cross-file consistency procedure #555, interface-correction lessons #3611/#3614.
- Read ADRs: #5982, #5983, #5986, #5989 (full); #6015, #6020, #6021, #6023 (summaries; content mirrored in ARCHITECTURE.md).
- Deviations from established patterns: none; extra scripts (Q1) follow ADR-001's logic-in-scripts rule.

Unimatrix entries consulted: #5982, #5983, #5986, #5989, #6015, #6020, #6021, #6023, #1258, #555, #3611, #3614

## Gate 3a rework (iteration 1)
- F-1: `t1-provision` boolean inputs are ARCH §3.2's six plus extension flag `nextest-deny`; every conditional is `inputs.<flag> == 'true'`. `cache-class` and `node-version` are value-only inputs (never in `if:`). `tools-check` is one unconditional step; it auto-detects full vs just-only via `T1_NEXTEST_DENY` (set to `$GITHUB_ENV` by the flagged install step). Job table updated. Architect should record the `nextest-deny`/value-input extension (ADR-004/ARCH §3.2). Files: pseudocode/t1-workflows.md, pseudocode/entry-point-layer.md.
- F-4: selftest is 8 files; smoke classifier table moved to `infra-smoke.test.js`. Files: pseudocode/infra-smoke-model-cache.md, pseudocode/gate-contract.md, pseudocode/OVERVIEW.md.
