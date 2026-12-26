# Gate 3a Report: nan-032

> Gate: 3a (Design Review)
> Date: 2026-12-26
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Architecture alignment | WARN | C1-C10 match ARCH and ADR #6221, #6234, #6233; ARCH 5 `GITHUB_JOB` fallback is probably not implementable (W-1) |
| Specification coverage | PASS | FR-01..FR-40 have pseudocode or a proof step; no unrequested scope |
| Risk coverage | PASS | R-01..R-30 and AC-01..AC-28 mapped in test-plan/OVERVIEW.md |
| Interface consistency | WARN | Shared types and names agree; two pseudocode/test-plan differences (W-2, W-3) |
| Delivery Order and DECISIONS.md | PASS | P, purge, dry run, A, B, C, D, canaries, E, final HEAD |
| Knowledge stewardship | PASS | All design agents that owe a block have one; synthesizer is exempt by its definition |

## Detailed Findings

### Architecture alignment (WARN)
- Component split, job ids, `needs`, timeouts, artifact names, `save-if` rule, PR-close workflow and ci-cache signatures match ARCH 4, 5, 9 and 12.
- Checked against the worktree: `build` has `id: provision`; `negative-proof` has `id: scope`; `latency` needs only `scope` and downloads no binary; the only shared-name uploads in aliased jobs are the three that are renamed; nine `node-version: '20'` pins in t1-jobs.yml and three in t1-macos.yml are covered.
- ADR-002 (#6215) is not implemented; `t1-runs.js` and `t1-main-status.js` stay unchanged.

### Specification coverage (PASS)
Each component traces to its FRs. The choices pseudocode makes beyond ARCH (`expected=arm64,x64`, `unknown-job none`, exit 2 on unreadable registry, PASS texts, helper names) are within FR-30 and FR-35 to FR-39.

### Risk coverage (PASS)
High and Critical risks: R-01 (dry run, commit C full run), R-02 (tools-check T-1..T-6, T-15, runner lines), R-03 (count table), R-09 (repeats, red list), R-18 (K5, SF-1..SF-6). Integration risks and edge cases are covered in the component plans.

### Interface consistency (WARN)
`cache_builds`, `full_proof`, `Cache`, `OpenPr`, `planPrClose`, `planPurge`, macOS output names and marker order agree across OVERVIEW, pseudocode, test plans and ARCH 12. Differences: W-2, W-3.

### Delivery Order and DECISIONS.md (PASS)
Commit contents match ARCH 10 and the brief. D-023, D-026, D-028, D-031, D-033, D-035..D-037 are reflected.

### Knowledge stewardship (PASS)
Architect (Queried, Stored), risk strategist (Queried, Stored with reason), pseudocode (Queried), spec (Queried), tester (Queried, Stored with reason), vision guardian (Queried, Stored with reason).

## Open items from design

| Item | Judgement |
|------|-----------|
| (a) `GITHUB_JOB` fallback | Accept the pseudocode (stop and escalate). See W-1. Not blocking: the dry run decides before commit C and the check fails closed |
| (b) README Node 18 mentions | Correct. Lines 31, 162, 174, 265 confirmed; AC-17 covers all. The repo search for 18/20 found no place that node-floor.md omits |
| (c) `cache` without `cache_builds` | Accept `unknown`. ARCH 6.2 is silent, but SPEC FR-28 and RISK R-12 scenario 4 ("never `warm`") settle it. Pseudocode and test plan DL-3 agree |

## Warnings (no rework required to pass)

| ID | Issue | Recommended fix | Owner |
|----|-------|-----------------|-------|
| W-1 | ARCH 5, test-plan/provisioning.md (real-runs table) and RISK R-02 scenario 6 name a job-level `env` that sets `GITHUB_JOB`. As far as known, GitHub does not allow overriding default `GITHUB_*` variables (not verified here). pseudocode/provisioning.md says escalate | If the dry run shows the caller's id, uni-architect picks another source, for example a literal job-level `T1_JOB: <id>` (`github.job` would likely carry the same wrong value) | uni-architect, only if triggered |
| W-2 | pseudocode/runner-proof.md (dry run, parity) relies on "no `skip_if_no_model` message in either `rust-test` log". test-plan/runner-proof.md shows this is vacuous (nextest hides passing output, #6107) and needs a dry-run repeat with `NEXTEST_SUCCESS_OUTPUT=final`, a `nextest.log` upload, `model-ensure` PASS and JUnit durations | Stage 3b and 3c follow the test plan; it must be in the dry-run workflow | delivery agent writing the dry run |
| W-3 | test-plan/provisioning.md T-6 expects `missing-tool openssl` for every non-exempt id "on its own architecture". By process, `-arm64` ids on an x64 machine give a `wrong-arch` marker first. pseudocode/provisioning.md restricts to this machine's architecture | Implement as pseudocode; cover the other ids by the pure `opensslApplies` | uni-rust-dev / uni-js-dev for C2 |

## Knowledge Stewardship
- Stored: nothing novel to store -- the warnings are specific to this feature
