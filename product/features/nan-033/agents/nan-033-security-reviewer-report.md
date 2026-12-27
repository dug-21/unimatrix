# Security Review: nan-033-security-reviewer

PR #1172, HEAD `dd4d4cb4`, base `origin/main`. Fresh-context review of the full diff.

## Risk Level: medium

## Summary
No injection, access-control, secret or dependency defect found. One gap against D-027: a gate that hits its time limit in a newer run on the same code does not disqualify a source. One latent gap: `size-ratchet` depends on the merge-base, like the negative proof, but is not handled. Neither blocks the merge.

## Findings

### F-1: A timed-out gate does not disqualify a source
- **Severity**: medium
- **Location**: `scripts/ci/t1-source.js:10`, `:86-89`
- **Description**: D-027 and ARCHITECTURE section 14 no. 2 count a timed-out gate as a failure, on the assumption that GitHub reports the job as `timed_out`. In the one real case found it did not. Run 47467633388 (attempt 1, `main`): `node-hook-client (macos-latest, 18)` has the annotation "The job has exceeded the maximum execution time of 6h0m0s". The job concluded `cancelled`, the run `cancelled`, `t1-verdict` `failure`; every other job had succeeded. `disqualifies()`, run on that run's live API data, returns `false`. The tests (`source-rules.test.js:104`) use a `timed_out` job, not a recorded one.
- **Not verified**: that a job ending at its own `timeout-minutes` is reported the same way. The recorded case is the 6 h default limit.
- **Effect**: a hang on already proven code is ignored, and a later push is green from the older source. Limits: that source is a genuine full pass on the same code; `t1-evidence` on the hung run's own HEAD and `t1-main-status` with the hung run as newest are still red; a re-run of the hung run stays full (ADR-003).
- **Recommendation**: record a real `timeout-minutes` run on a canary. If it reads `cancelled`, count a cancelled gate job that ran for its time limit as failed, with that run as fixture; or have the human accept the residual and correct D-027, ARCHITECTURE section 14 and ADR-002.
- **Blocking**: no. It departs from a human decision, so it needs a recorded decision.

### F-2: `size-ratchet` result depends on the merge-base (latent)
- **Severity**: low
- **Location**: `scripts/ci/check-rust-file-size.js:92`, `justfile:10`
- **Description**: rule `unapproved-raise` compares with the merge-base of `origin/main`. Source and HEAD can have equal code and different merge-bases, so the source's result need not hold for HEAD. No effect today: `size_ratchet_mode` is `warn`, so findings never fail the job. SCOPE.md:86 notes the comparison and the mode, not this consequence.
- **Recommendation**: before the mode becomes `enforce`, treat it like the negative proof (ADR-004). Note it at `size_ratchet_mode`.
- **Blocking**: no

## Checks

| Check | Result |
|---|---|
| Injection | SHAs match `^[0-9a-f]{40}$` before any git call; run ids are integers; `spawnSync` without a shell; no `${{ }}` inside `run:` in the diff |
| Log and output forging | API text and file names go through `oneLine`, `escName` or `esc_path`; `carry` is re-serialised by `parseCarry` |
| Deserialization | `t1-gates.json`: size limit, no symlink followed, shape checked. A malformed run row is an error, not dropped |
| Path traversal | `t1-paths.sh` accepts two fixed list names and reads them from the commit |
| Permissions | Only `actions: read` is added, on the scope job and its callers. The live log shows `Actions: read, Contents: read`. `GH_TOKEN` is set on the `carry` step only |
| Fork and `pull_request` | No `pull_request_target`, no secrets. The lookup is skipped for fork PRs. Fork runs use `t1-pr.yml`, are not in the run list searched, and fail the origin rule |
| Forged source | The source must have equal `.github/**`, `scripts/ci/**` and `justfile`, so its machinery is HEAD's |
| Failure direction | Lookup error, time-out or bad output gives a full run. A contradictory verdict input is red |
| Dependencies, secrets | No manifest or lock file changed; pattern scan of added lines: 0 hits; GitGuardian check passes |
| Existing tests | Three edited; two expected lists extended, one test added; no assertion weakened |

Run here: `just ci-selftest` 786 of 786. `just t1-evidence` on HEAD exit 0, citing run 52064553299 (`d735eaa1`); the diff from that commit to HEAD is only `product/features/nan-033/**`. Not run: `shellcheck`, `actionlint`.

## Blast Radius Assessment
Worst case: a wrong "same code" or a missed rule gives a green `t1 / t1-verdict`, the only required check, on untested code, and it can be merged. The verdict checks only the shape of the source; `t1-evidence` and `t1-main-status` check it again, but with the same rule module, so a rule error (such as F-1) passes all three. `release.yml` does not read T1 results. Other failures are safe: full runs.

## Regression Risk
- `negative-proof-scope.sh` now uses `match_paths`: same patterns, base and fail-safe.
- `t1-gates.json` gains two fields; records without them are still read.
- `product/process-findings/**` becomes non-code for macOS and `ci-pr` too (D-017); no gate reads it.
- `ci-selftest` takes up to 128 s of its 5 min limit (coverage report).
- Open until real runs: AC-25, AC-26, fork PR start (D-035).

Accepted residuals D-016, D-029, D-030, D-031 and D-042 were read and not reopened.

## PR Comments
- Posted 1 comment on PR #1172
- Blocking findings: no

## Knowledge Stewardship
- Unimatrix entries consulted: #6303, #6308, #6277, #6278, #6309, #6126
- Stored: nothing novel to store -- F-1 is specific to this PR until the `timeout-minutes` case is recorded; the retrospective can then add it beside #6249
