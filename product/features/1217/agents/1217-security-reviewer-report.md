# Security Review: 1217-security-reviewer

## Risk Level: low

## Summary
Reviewed `main...67c00044` against D-001, the [diagnosis](https://github.com/dug-21/unimatrix/issues/1217#issuecomment-8201336026) and [architecture review](https://github.com/dug-21/unimatrix/issues/1217#issuecomment-8201359240) on #1217. No separate architecture, ADR index or risk strategy was present in the issue directory. No blocking findings.

## Findings

### Document the trusted-backup boundary
- **Severity**: low
- **Location**: `README.md:79`, `crates/unimatrix-server/src/import/bootstrap.rs:110`
- **Description**: Entry hashes do not authenticate registry policy. A valid customized implant policy can confer elevated capabilities, as can ordinary imported identities. D-001 explicitly permits trusted customized implant restores.
- **Recommendation**: Tell operators to restore only trusted dumps in the per-slug restore instructions.
- **Blocking**: no

## Blast Radius Assessment
Incorrect reconciliation could persist unauthorized privileges or lock administrators out of the destination slug after restart. Only non-force slug imports snapshot existing seed keys under `BEGIN IMMEDIATE`. Raw target policy must match; protected incoming policy must also match. The implant check validates trust, capability codes, nullable scope arrays and active state. Each exception permits one bound update affecting exactly one row; duplicates revert to strict insertion. Errors during ingestion or hash checks roll back on the same connection. Vector reconstruction and provenance remain post-commit.

No new path or command processing, interpolated production SQL, unsafe code, credentials or dependencies. Existing advisory warnings are not a dependency change. Diagnostics identify the local DB and fixed seed ID without echoing policy contents.

## Regression Risk
Shared provisioning retains the three policies, transaction and `INSERT OR IGNORE`. Slug resolution, PID and audit gates, force cleanup and path-hash behavior are unchanged. Strict comparisons may refuse differently serialized defaults rather than silently replace them. Reviewed Gate 3 evidence and tests for raw registry fidelity, absent seeds, unprovisioned targets, duplicates, policy failures, late rollback, re-bootstrap and persisted-index search. Restart was simulated; no independent container or CI run.

## PR Comments
- Posted [one review](https://github.com/dug-21/unimatrix/pull/1222#pullrequestreview-6553159762) on PR #1222.
- Blocking findings: no

## Knowledge Stewardship
- Unimatrix entries consulted: #5593, #5693, #5714, #6020, #5643, #5697, #5698, #6454, #4452, #5734, #6273.
- Stored: nothing novel to store — #6454 covers the provisioning fixture gap; the operator guidance is PR-specific.
