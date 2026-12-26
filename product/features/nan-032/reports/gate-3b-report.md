# Gate 3b Report: nan-032

> Gate: 3b (Code Review)
> Date: 2026-12-26
> HEAD: 42ac974d (`git diff origin/main...HEAD`, merge base 37413850)
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Pseudocode fidelity | PASS | C1-C8, C10 match; one addition (`setBlocking`, below) and internal helper differences |
| Architecture and ADRs (#6221, #6234, #6233) | PASS | aliases, conditions, `needs`, save-if, clean-up workflow match |
| Interfaces | PASS | manifest keys, `cache_builds`, `full_proof`, exported functions, exit codes as specified |
| Test plan alignment | PASS | T, C, CX, CP, CU, VA, DL, EV, JG, SF, MA, LE-6/7 cases present; removed tests are rewritten as planned |
| Build and code quality | PASS | build, rust-fmt, rust-clippy PASS; no TODO/todo!/unimplemented!/unwrap added |
| Size rule (#6020) | PASS | `just size-ratchet-gate` PASS, exit 0, base 37413850 |
| Security | WARN | `just deny` WARN (advisories, licenses; no Cargo file changed) |
| Stewardship | PASS | every implementation agent report has Queried and Stored/nothing-novel |
| DECISIONS D-001..D-040 | PASS | no quarantine, release.yml, patches/, t1-runs.js or t1-main-status.js change |
| D-039 test strength | PASS (note) | assertions kept, one added; fault point moved |
| a2f6dca3 `setBlocking` | WARN | undocumented API; acceptable |

## Verification run here

- `cargo build --workspace`, `just rust-fmt`, `just rust-clippy`: PASS. `just deny`: WARN.
- `just ci-selftest` (Node 18.20.8): 433 pass, 0 fail, 0 skipped.
- `cargo test -p unimatrix-vector`: 130 pass.
- `just size-ratchet-gate`: PASS.
- Full `rust-test` and `just ci-pr` were not run here; T1 run 51965462602 (commit 31012bbe) is recorded in `testing/delivery-evidence.md`. Commit D (HEAD) is Gate 3c / T1 evidence.

## Findings

### Workflow inspection (test-plan/t1-job-graph)
Each of the 11 `-arm64` jobs aliases its own x64 step list; `runs-on`/`matrix.os` is `ubuntu-22.04-arm`; consumers need `[scope, build-arm64]`; `t1-verdict.needs` holds all 11, not `latency`; `T1_GRAPH` once; no new `${{` in `run:`; setup-python reuses the existing SHA. `pr-cache-clean.yml`: `pull_request: closed` only, `permissions: {}`, base-ref checkout without credentials, fork condition, PR values through `env`.

### D-039: `test_panic_in_rebuild_keeps_old_graph`
- Original assertions (`Outcome::Failed`, `needs_rebuild()`) unchanged; added: the old graph returns all 20 ids. No loosening, skip or quarantine.
- With `--nocapture` the panic is `capacity overflow`, twice (precondition and inside the rebuild), so `Failed` comes from the panic path, not from an `Err`.
- Difference: the panic is now at `new_graph`, before any insert. The original panicked on an insert into the old graph's copy, after the replacement was partly built. Both are inside the same `catch_unwind`, and `swap_graph` follows the insert loop, so no swap path differs. Recorded in `testing/dry-run.md`. Class "test fault, same assertion strength" holds.

### a2f6dca3: `process.stdout._handle?.setBlocking?.(true)`
- Fixes a real fault: `gate-lib` calls `process.exit`, which drops queued pipe output, marker included, with exit 0 (before a `purge apply` the operator reads that list).
- Verified: with the line removed (copy in scratchpad), test CP-2 "late reader" fails; with it, passes.
- Undocumented libuv handle method. Optional chaining means a Node release that removes it degrades silently at run time, but CP-2 fails in `ci-selftest`. Accept. Documented alternative, if wanted later: `process.exitCode` in `gate-lib.js`, which changes the shared contract. Other Node gates have the same latent behaviour with small outputs (pre-existing).
- WARN: `scripts/ci/ci-cache.js`.

### deny
`deny-licenses findings=6` (unimatrix-engine, unimatrix-server have no license field) and advisories WARN. Pre-existing: the diff touches no `Cargo.*` or `deny` config.

## Notes (not failures)
- `testing/canaries.md` appeared untracked during this review (another agent); not reviewed.
- Pending by plan: commit E, canaries, warm runs, AC-12, final-HEAD evidence.

## Rework Required
None.

## Knowledge Stewardship
- Stored: nothing novel to store -- the pipe truncation trap is already #6247.
