# Gate Bugfix Report: 1190 (finding 1)

## Re-gate after merging main (procedure #6422)

> Date: 2026-12-28
> HEAD: 14476bcd33eaf98635b4c4d48d408f02a1be6dfa (merge of origin/main 5f2413eb into 06bb77ff; old base 81d27a73)
> Result: PASS

| Check | Status | Notes |
|---|---|---|
| Branch commits unchanged | PASS | range-diff `81d27a73..06bb77ff` vs `5f2413eb..14476bcd`: 15 of 15 `=`; `--remerge-diff` of the merge is empty |
| Files changed by both sides | PASS | CHANGELOG.md, README.md: branch `+`/`-` lines identical before and after; no conflict markers |
| CHANGELOG `[Unreleased]` / README `snapshot` row | PASS | The #1190 entry sits under Fixes after the #1196 entries; one `snapshot` row, unchanged by main |
| Main's changes vs the fix's claims | PASS | #1196 changes the rate limiter, its tests, records and `rust-size-baseline.json` (drops the `gateway.rs` entry). No snapshot code or CLI |
| Commits since the last gate (`0d7ada26..06bb77ff`) | PASS | Records and docs only. D-014: `eval-odometer.md` and ass-098 README use a new directory per run and create `OUT` in the step-by-step form |
| `just ci-pr` | PASS | exit 0, table below |
| `just t1-evidence` | PASS | exit 0, run 52304850202 attempt 1, full run |
| Knowledge stewardship | PASS | No agent phase added since the last gate |

`ci_machinery=unchanged`: `ci-machinery.sh` diffs HEAD against its merge-base with origin/main, which is now 5f2413eb. Main's `scripts/ci` change is in the base, not in this branch, which touches no `scripts/ci` file.

Host: `pgrep -af 'just ci-pr|cargo test|cargo-nextest|ci-pr.sh'` found nothing before the run. PATH: scratchpad venv (`just py-deps`), a directory of symlinks to node/npm/npx (v18.20.8), `/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin`. No control run.

Notes (non-blocking):

- The PR #1202 Testing section still cites `0d7ada26` / run 52213030764 and says later commits are records only; D-014 docs and the merge of main came after.
- Pushing this report commit moves HEAD; `just t1-evidence` must pass on the new HEAD before merge.

### T1 evidence

```
CI machinery unchanged
T1 11.3 min (limit 15), cache warm (build warm, build-arm64 warm), attempt 1
T1-GATE t1-evidence PASS run=52304850202 attempt=1 sha=14476bcd33eaf98635b4c4d48d408f02a1be6dfa ci_machinery=unchanged
T1-GATE t1-macos-status FAIL missing run=52304850204 attempt=1 sha=14476bcd33eaf98635b4c4d48d408f02a1be6dfa cancelled before provisioning (unassigned or superseded)
```

macOS is `missing`: it did not run, is not part of T1 and does not block.

### `just ci-pr`

| gate | result | exit | detail |
|------|--------|------|--------|
| tools-check | PASS | 0 | tools-check PASS |
| t1-scope | PASS | 0 | t1-scope PASS code=true base=5f2413eb53fd298c4514c16ff8c411139a8d4504 reason=6 code path(s) |
| toolchain | PASS | 0 | no marker; log target/t1-out/ci-pr/toolchain.log |
| toolchain-guard | PASS | 0 | toolchain-guard PASS pin=1.89.0 parity=1.89 (Cargo.toml, release.yml x2, Dockerfile, infra-001) |
| rust-fmt | PASS | 0 | rust-fmt PASS |
| rust-clippy | PASS | 0 | rust-clippy PASS |
| build-release | PASS | 0 | build-release PASS sha=14476bcd33eaf98635b4c4d48d408f02a1be6dfa version=0.12.1 dirty=false wall_s=202 |
| rust-test | PASS | 0 | rust-test PASS quarantined=3 wall_s=104 |
| infra-smoke | PASS | 0 | infra-smoke PASS collected=56 passed=56 xfailed=0 |
| init-temp-home | PASS | 0 | init-temp-home PASS read-back install-layout cred-mode installed-version (hash=cc6bf4e0e625bf25) |
| node-wiring-local | PASS | 0 | node-wiring-local PASS |
| parity-layer2 | PASS | 0 | parity-layer2 PASS |
| contract | PASS | 0 | contract PASS 0 contract checks registered |
| node-hook-client | PASS | 0 | no marker; log target/t1-out/ci-pr/node-hook-client.log |
| node-package | PASS | 0 | no marker; log target/t1-out/ci-pr/node-package.log |
| node-zero-deps | PASS | 0 | no marker; log target/t1-out/ci-pr/node-zero-deps.log |
| node-size | PASS | 0 | no marker; log target/t1-out/ci-pr/node-size.log |
| node-audit-suites | PASS | 0 | no marker; log target/t1-out/ci-pr/node-audit-suites.log |
| node-test-count | PASS | 0 | no marker; log target/t1-out/ci-pr/node-test-count.log |
| node-wiring-e2e | PASS | 0 | no marker; log target/t1-out/ci-pr/node-wiring-e2e.log |
| inference-sites | PASS | 0 | inference-sites PASS |
| size-ratchet | WARN | 0 | size-ratchet WARN findings 9 |
| deny-advisories | WARN | 0 | deny-advisories WARN findings=27 |
| deny-bans | PASS | 0 | deny-bans PASS findings=0 |
| deny-licenses | WARN | 0 | deny-licenses WARN findings=6 |
| ci-selftest | PASS | 0 | no marker; log target/t1-out/ci-pr/ci-selftest.log |
| one-method-guard | PASS | 0 | one-method-guard PASS 0 retired forms in 57 files |
| negative-proof | PASS | 0 | no-op: no in-scope paths changed |

Not run locally (covered by the T1 run): Windows cells, linux-arm64 jobs, other Node versions, latency, t1-verdict.

### Knowledge Stewardship
- Queried: context_briefing; context_get #6350 (resolves to #6422)
- Stored: nothing novel to store -- the merge re-gate followed #6422 without deviation or failure

Unimatrix entries consulted: #6422

---

Earlier results follow.

> Gate: Bug Fix Validation
> Date: 2026-12-28
> HEAD: 4c5838159a52bc23472416f2eabcd6920b7051f0 (contains origin/main 81d27a73)
> Result: PASS

## Summary

| Check | Status | Notes |
|---|---|---|
| Root cause addressed | PASS | Guard no longer infers the owner of an existing `vector/`; `create_dir` refuses any entry, and a link check covers missing targets (ADR #6415) |
| Minimal, in scope | PASS | `snapshot.rs`, its tests, `--out` help, README, eval-harness, decision/ADR/stall records; matches D-001 as widened by D-004..D-006 |
| No stubs / unsafe / non-test unwrap | PASS | None in the added non-test code |
| `just ci-pr` | PASS | rc=0, table below |
| Tests catch the original bug | PASS | Posted red-first table: new tests fail on `ce4bc1db`, pass now; not re-run here |
| `just t1-evidence` | PASS | exit 0, run 52198488456 attempt 1 |
| xfail hygiene | PASS | No xfail markers added |
| Knowledge stewardship | PASS | Investigator, design review (architect) and rust-dev comments have `Queried:` and `Declined:` with reasons |

## Findings

- Fix: the directory is reserved before `VACUUM INTO`; on failure only the empty new directory is removed (`remove_dir`). Refusal messages do not suggest deleting `vector`.
- Documented residual gaps are those accepted in ADR #6415 (D-006 and others).
- `test_snapshots_with_different_names_share_a_directory` was replaced by `test_snapshot_file_names` plus `test_second_snapshot_in_a_directory_is_refused`, because sharing a directory is now refused (D-004).
- Unit tests were covered here by `rust-test` inside `ci-pr`; no ad-hoc cargo or pytest runs.
- The tester's own `ci-pr` exited 2 (missing pytest deps). This gate's full run, after `just py-deps` in a venv, passed.

## Notes (non-blocking)

- Tester observation, not introduced here: if the active project's own `vector` is a dangling link, `snapshot` fails with a bare `AlreadyExists` error naming no path. No issue filed.
- The PR should say "Refs #1190": findings 2-4 (existing directories) and the identity check remain open. The new refusal needs a release note.

## T1 evidence

```
T1 11.0 min (limit 15), cache warm (build warm, build-arm64 warm), attempt 1
T1-GATE t1-evidence PASS run=52198488456 attempt=1 sha=4c5838159a52bc23472416f2eabcd6920b7051f0 ci_machinery=unchanged
T1-GATE t1-macos-status FAIL missing run=52198488263 attempt=1 sha=4c5838159a52bc23472416f2eabcd6920b7051f0 cancelled before provisioning (unassigned or superseded)
```

CI machinery: unchanged. All gating cells success (Linux and Windows). macOS status is `missing`: it did not run, is not part of T1 and does not block.

## `just ci-pr`

| gate | result | exit | detail |
|------|--------|------|--------|
| tools-check | PASS | 0 | tools-check PASS |
| t1-scope | PASS | 0 | t1-scope PASS code=true base=81d27a7373faa4941ec4f15e1da0913ad00d247b reason=4 code path(s) |
| toolchain | PASS | 0 | no marker; log target/t1-out/ci-pr/toolchain.log |
| toolchain-guard | PASS | 0 | toolchain-guard PASS pin=1.89.0 parity=1.89 (Cargo.toml, release.yml x2, Dockerfile, infra-001) |
| rust-fmt | PASS | 0 | rust-fmt PASS |
| rust-clippy | PASS | 0 | rust-clippy PASS |
| build-release | PASS | 0 | build-release PASS sha=4c5838159a52bc23472416f2eabcd6920b7051f0 version=0.12.1 dirty=false wall_s=209 |
| rust-test | PASS | 0 | rust-test PASS quarantined=3 wall_s=102 |
| infra-smoke | PASS | 0 | infra-smoke PASS collected=56 passed=56 xfailed=0 |
| init-temp-home | PASS | 0 | init-temp-home PASS read-back install-layout cred-mode installed-version (hash=c81f24fddd3114bb) |
| node-wiring-local | PASS | 0 | node-wiring-local PASS |
| parity-layer2 | PASS | 0 | parity-layer2 PASS |
| contract | PASS | 0 | contract PASS 0 contract checks registered |
| node-hook-client | PASS | 0 | no marker; log target/t1-out/ci-pr/node-hook-client.log |
| node-package | PASS | 0 | no marker; log target/t1-out/ci-pr/node-package.log |
| node-zero-deps | PASS | 0 | no marker; log target/t1-out/ci-pr/node-zero-deps.log |
| node-size | PASS | 0 | no marker; log target/t1-out/ci-pr/node-size.log |
| node-audit-suites | PASS | 0 | no marker; log target/t1-out/ci-pr/node-audit-suites.log |
| node-test-count | PASS | 0 | no marker; log target/t1-out/ci-pr/node-test-count.log |
| node-wiring-e2e | PASS | 0 | no marker; log target/t1-out/ci-pr/node-wiring-e2e.log |
| inference-sites | PASS | 0 | inference-sites PASS |
| size-ratchet | WARN | 0 | size-ratchet WARN findings 9 |
| deny-advisories | WARN | 0 | deny-advisories WARN findings=27 |
| deny-bans | PASS | 0 | deny-bans PASS findings=0 |
| deny-licenses | WARN | 0 | deny-licenses WARN findings=6 |
| ci-selftest | PASS | 0 | no marker; log target/t1-out/ci-pr/ci-selftest.log |
| one-method-guard | PASS | 0 | one-method-guard PASS 0 retired forms in 57 files |
| negative-proof | PASS | 0 | no-op: no in-scope paths changed |

Not run locally (covered by the T1 run): Windows cells, linux-arm64 jobs, other Node versions, latency, t1-verdict.

## Knowledge Stewardship
- Queried: context_briefing; context_get #6415
- Stored: nothing novel to store -- no recurring gate failure; the design lesson is already in #6381

Unimatrix entries consulted: #6415

## Re-gate after rework

> Date: 2026-12-28
> HEAD: 0d7ada2645f97ea5ba1dd1033a88ea7347e05ede (contains origin/main 81d27a73)
> Result: PASS

| Check | Status | Notes |
|---|---|---|
| Root cause addressed; matches ADR #6416 and D-001, D-004..D-006 | PASS | `create_dir` on `{out_parent}/vector` before `VACUUM INTO`, link check, data-directory refusal, `remove_dir` if the database is not written |
| D-007 changelog | PASS | `[Unreleased]` / Fixes entry; says the identity check is still open |
| D-008 copy-failure message | PASS | Names only `--out` and the created `vector/`; `test_failed_copy_says_what_to_delete` asserts the output directory is not named |
| D-009..D-012 | PASS | D-009, D-011 gaps in #6416 and PR body; D-010 added to #1194; D-012 filed as #1204, #1205 |
| No stubs / unsafe / non-test unwrap | PASS | None in added lines |
| Minimal | PASS | `snapshot.rs`, its tests, `--out` help, README, CHANGELOG, eval-harness, feature and ADR records |
| Tests catch the bugs | PASS | Red-first table on `ce4bc1db` (rust-dev comment); D-008 test reported failing on the previous `snapshot.rs`; not re-run here |
| Tester results | PASS | "Testing (after rework)" on this HEAD, no failures |
| `just ci-pr` | PASS | exit 0, table below |
| `just t1-evidence` | PASS | exit 0, run 52213030764 attempt 1 |
| xfail hygiene | PASS | No xfail markers added |
| Knowledge stewardship | PASS | Investigator, architect (design review) and rust-dev comments, including the rework (stored #6417) |

Notes (non-blocking):

- The PR #1202 Testing section still cites run 52198488456 on `4c583815`.
- Pushing this report commit moves HEAD; `just t1-evidence` must pass on the new HEAD before merge.

### T1 evidence

```
CI machinery unchanged
T1 10.9 min (limit 15), cache warm (build warm, build-arm64 warm), attempt 1
T1-GATE t1-evidence PASS run=52213030764 attempt=1 sha=0d7ada2645f97ea5ba1dd1033a88ea7347e05ede ci_machinery=unchanged
T1-GATE t1-macos-status PASS run=52213030695 attempt=1 sha=0d7ada2645f97ea5ba1dd1033a88ea7347e05ede
```

All gating cells success. macOS is not part of T1.

### `just ci-pr`

| gate | result | exit | detail |
|------|--------|------|--------|
| tools-check | PASS | 0 | tools-check PASS |
| t1-scope | PASS | 0 | t1-scope PASS code=true base=81d27a7373faa4941ec4f15e1da0913ad00d247b reason=5 code path(s) |
| toolchain | PASS | 0 | no marker; log target/t1-out/ci-pr/toolchain.log |
| toolchain-guard | PASS | 0 | toolchain-guard PASS pin=1.89.0 parity=1.89 (Cargo.toml, release.yml x2, Dockerfile, infra-001) |
| rust-fmt | PASS | 0 | rust-fmt PASS |
| rust-clippy | PASS | 0 | rust-clippy PASS |
| build-release | PASS | 0 | build-release PASS sha=0d7ada2645f97ea5ba1dd1033a88ea7347e05ede version=0.12.1 dirty=false wall_s=214 |
| rust-test | PASS | 0 | rust-test PASS quarantined=3 wall_s=103 |
| infra-smoke | PASS | 0 | infra-smoke PASS collected=56 passed=56 xfailed=0 |
| init-temp-home | PASS | 0 | init-temp-home PASS read-back install-layout cred-mode installed-version (hash=a3ab3a0f6a0c3d96) |
| node-wiring-local | PASS | 0 | node-wiring-local PASS |
| parity-layer2 | PASS | 0 | parity-layer2 PASS |
| contract | PASS | 0 | contract PASS 0 contract checks registered |
| node-hook-client | PASS | 0 | no marker; log target/t1-out/ci-pr/node-hook-client.log |
| node-package | PASS | 0 | no marker; log target/t1-out/ci-pr/node-package.log |
| node-zero-deps | PASS | 0 | no marker; log target/t1-out/ci-pr/node-zero-deps.log |
| node-size | PASS | 0 | no marker; log target/t1-out/ci-pr/node-size.log |
| node-audit-suites | PASS | 0 | no marker; log target/t1-out/ci-pr/node-audit-suites.log |
| node-test-count | PASS | 0 | no marker; log target/t1-out/ci-pr/node-test-count.log |
| node-wiring-e2e | PASS | 0 | no marker; log target/t1-out/ci-pr/node-wiring-e2e.log |
| inference-sites | PASS | 0 | inference-sites PASS |
| size-ratchet | WARN | 0 | size-ratchet WARN findings 9 |
| deny-advisories | WARN | 0 | deny-advisories WARN findings=27 |
| deny-bans | PASS | 0 | deny-bans PASS findings=0 |
| deny-licenses | WARN | 0 | deny-licenses WARN findings=6 |
| ci-selftest | PASS | 0 | no marker; log target/t1-out/ci-pr/ci-selftest.log |
| one-method-guard | PASS | 0 | one-method-guard PASS 0 retired forms in 57 files |
| negative-proof | PASS | 0 | no-op: no in-scope paths changed |

Not run locally (covered by the T1 run): Windows cells, linux-arm64 jobs, other Node versions, latency, t1-verdict.

### Knowledge Stewardship
- Queried: context_briefing; context_get #6416
- Stored: nothing novel to store -- no recurring gate failure; rework lesson already stored as #6417

Unimatrix entries consulted: #6416
