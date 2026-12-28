# Gate Bugfix Report: bugfix-1195 (#1195)

## Re-gate on 4e73ccfb (2026-12-28)

> Result: PASS
> HEAD: 4e73ccfb9aff6be670ade53db4fd245e5ba69e13
> Base: ce4bc1db3a51f56efeb3367aa1a79e722c88a050 (origin/main after fetch, ancestor of HEAD)
> Procedure: #6350

Delta `c3eb3733..4e73ccfb` (6 files, no code): `docs/testing/eval-harness.md` and `eval-two-corpus-model.md` (`$SNAP_DIR` quoting, D-009 link, #1200 caveat) and `product/features/1195/` records (DECISIONS, STALLS, security report, this report). The link anchor matches the Step 1 heading; #1200 is open. The verification grep is empty (exit 1).

```
CI machinery unchanged
T1-GATE t1-evidence SCOPE-SKIP run=52195957554 attempt=1 sha=4e73ccfb9aff6be670ade53db4fd245e5ba69e13 base=ce4bc1db3a51f56efeb3367aa1a79e722c88a050 reason=all 6 path(s) allowlisted
T1-GATE t1-macos-status SCOPE-SKIP outcome=missing not required: non-code change run=52195957433 attempt=1 sha=4e73ccfb9aff6be670ade53db4fd245e5ba69e13
```

`t1-evidence` exit 3 is accepted: the change has no code. No `ci-pr` or cargo run for this delta. The walkthrough was run at c3eb3733 and not re-run.

Unimatrix entries consulted: #6350. Stored: nothing novel to store -- no gate failure.

---

The results below are the earlier gate at c3eb3733, unchanged.

> Gate: Bug Fix Validation
> Date: 2026-12-28
> HEAD: c3eb3733678ccbdc069c0b10b0aa7d600374f44a (pushed)
> Result: PASS

## Summary

| Check | Status | Notes |
|---|---|---|
| Root cause addressed | PASS | `snapshot` writes `{out_parent}/vector/` (snapshot.rs:126, 284-294); eval reads `{db_parent}/vector/` (layer.rs:246). All snapshot examples in both affected docs now create a new directory per snapshot |
| Fix minimal | PASS | 2 files in `docs/testing/` plus `product/features/1195/DECISIONS.md`. Added callout lines and `mkdir -m 700` are recorded in D-003 and the design review |
| No TODO/placeholder/unsafe | PASS | No matches in added lines; no code changed |
| Verification check | PASS | Grep is empty on HEAD (exit 1) and matches 30 lines on origin/main, so it would have caught the bug. No code tests expected |
| `just ci-pr` | PASS | exit 0, table below |
| `just t1-evidence` | PASS | exit 3 SCOPE-SKIP, accepted: the change has no code |
| xfail hygiene | PASS | No markers added |
| Knowledge stewardship | PASS | Investigator, architect (design review) and uni-docs comments each have `Queried:` and `Stored:`/`Declined` with a reason |

## Grep

`git grep -nE '/tmp/eval/(snap|scenarios|results|report|\$\(date \+%Y%m%d\)-snap)' -- docs`: empty. Remaining `/tmp/eval` lines are TOML paths, `SNAP_DIR=` and `mkdir -p`. `eval-odometer.md:100` uses one fixed path in its own directory and does not contradict the rule.

## T1

```
CI machinery unchanged
T1-GATE t1-evidence SCOPE-SKIP run=52189528245 attempt=1 sha=c3eb3733678ccbdc069c0b10b0aa7d600374f44a base=ce4bc1db3a51f56efeb3367aa1a79e722c88a050 reason=all 3 path(s) allowlisted
T1-GATE t1-macos-status SCOPE-SKIP outcome=missing not required: non-code change run=52189528198 attempt=1 sha=c3eb3733678ccbdc069c0b10b0aa7d600374f44a
```

A new commit on the branch needs a new `just t1-evidence`.

## just ci-pr (run by this gate, tester venv on PATH, exit 0)

| gate | result | exit | detail |
|------|--------|------|--------|
| tools-check | PASS | 0 | tools-check PASS |
| t1-scope | PASS | 0 | t1-scope PASS code=false base=ce4bc1db3a51f56efeb3367aa1a79e722c88a050 reason=all 3 path(s) allowlisted |
| toolchain | PASS | 0 | no marker; log target/t1-out/ci-pr/toolchain.log |
| toolchain-guard | PASS | 0 | toolchain-guard PASS pin=1.89.0 parity=1.89 (Cargo.toml, release.yml x2, Dockerfile, infra-001) |
| rust-fmt | PASS | 0 | rust-fmt PASS |
| rust-clippy | PASS | 0 | rust-clippy PASS |
| build-release | PASS | 0 | build-release PASS sha=c3eb3733678ccbdc069c0b10b0aa7d600374f44a version=0.12.1 dirty=true wall_s=1 |
| rust-test | PASS | 0 | rust-test PASS quarantined=3 wall_s=130 |
| infra-smoke | PASS | 0 | infra-smoke PASS collected=56 passed=56 xfailed=0 |
| init-temp-home | PASS | 0 | init-temp-home PASS read-back install-layout cred-mode installed-version (hash=8616529cef1f8fb8) |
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

`build-release` ran with `dirty=true` from the untracked `product/features/1195/STALLS.md`. The WARNs are warn-only and the diff has no `.rs` or dependency files.

NOT RUN LOCALLY: node-hook-client and node-wiring-e2e Windows cells, every linux-arm64 job, Node versions other than v18.20.8, latency, t1-verdict.

## Non-blocking notes

- From the knowledge-corrections comment, with no issue cited: #6399 names a nonexistent `unimatrix status` command; the TOML in #6398 does not parse; `product/test/eval-baselines/snap-*/` is not in `.gitignore`. The primary should decide whether to file them.
- The docs state the limit only; the code still allows sharing until #1190.

## Knowledge Stewardship
- Queried: context_briefing; context_get #5207, #6396
- Stored: nothing novel to store -- no gate failure; the rule and its cause are in #6386 and #6396

Unimatrix entries consulted: #5207, #6396
