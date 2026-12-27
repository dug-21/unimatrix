# Gate 3c Report: nan-033

> Gate: 3c (Risk Validation)
> Date: 2026-12-27
> Result: PASS
> Checked: HEAD ea4dbcef8ca69553a83dbc99d99c61c28830346a (pushed; draft PR #1172)

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| 1 Behavioral outcomes (scope lens) | PASS (WARN) | 11 of 12 proven from the user's entry point; fork PR push unproven until merge (D-035) |
| 2 Risk mitigation | PASS | R-01 to R-24 have passing tests or real runs; R-24 closed by P-9 |
| 3 Test coverage | PASS (WARN) | R-05, R-16, R-17 partial: post-merge items and D-031 |
| 4 Specification compliance | PASS (WARN) | 25 AC pass, AC-21 partial, AC-25 and AC-26 open; ACCEPTANCE-MAP statuses still PENDING |
| 5 CI evidence | PASS | `just ci-pr` exit 0, `just t1-evidence` exit 0 on HEAD |
| 6 Architecture compliance | PASS | ADR-001 to 005 (#6303, #6308, #6277, #6278, #6309); gate 3b PASS, no production file changed since |
| 7 Knowledge stewardship | PASS | Tester report has Queried and Stored (#6327) |
| Integration test validation | PASS | infra-001 smoke 48/48; no xfail added, no test deleted |

## Findings

### 1 Behavioral outcomes

| Entry point (SCOPE-RISK-ASSESSMENT.md) | Proof |
|---|---|
| Docs-only push, qualifying source | real P-2, P-3; HEAD run 52073938337 |
| Code, test or CI change, also below a docs tip | real P-7, P-8 |
| No source, or lookup fails or hangs | real P-1, CAN-1, CAN-2 |
| Merge push to the main branch, also behind a shortened head | stand-in S-4, S-7 (literal `main` open, AC-25) |
| Cache-key change on the main branch | stand-in S-8 (cache saving open, AC-26) |
| Docs-only push that breaks `one-method-guard` | stand-in S-3 G1 |
| `workflow_dispatch` | real P-6 |
| Fork PR push | NOT PROVEN (fixtures for permissions only) |
| Re-runs of a shortened run | real P-5a, P-5b, P-5c |
| `just t1-evidence` | real P-4, P-9 |
| `just t1-main-status` | stand-in S-5, S-6; EK/MK fixtures |
| Gate 3c validator reading the output | P-9 (below) |

The fork PR start is a WARN, not a FAIL: the human assigned it to post-merge confirmation (D-035) and no artifact reports it as passed.

### Real-run spot check against GitHub

Checked from job lists and job logs: 52059439826, 52060855873, 52061039631 (attempts 1 to 4), 52063086319, 52064553299, 52066149425, 52067943158, 52068091007, 52068252966, 52068444733, 52069678979, 52071539781, 52066199954, 52066200179, 52073938337. Event, branch, conclusion and executed/skipped counts also for 52061543264, 52066097330, 52066212751, 52068578897, 52069784028.

- Markers and job counts equal `testing/canary-evidence.md`, and the observed values meet the expected rows.
- S-4: tree of `77defe84` is `d5d0cbce`; canary PRs #1173 to #1175 have the stand-in as base; no `canary/*` branch remains.
- S-0: compare `d735eaa1...01f0f9bf` lists the five expected files.
- Freshness: `d735eaa1..HEAD` changes nothing under `scripts/ci`, `.github`, `justfile`; `a2656923..HEAD` changes the four named files under `scripts/ci/test/`. `main` is still `84e2c81f`.
- Part 1 steps not repeated (P-3 to P-7): the reasons hold, since only test files and a fixture differ.

Not re-verified: the red proof (gate 3b repeated 14 removals), the local reader output of S-5, S-6 and the old-reader check, lookup step times, and the one-time comparisons (PQ-07, PQ-08, the 52 `t1-scope` combinations).

### AC-25, AC-26, fork PR start

Reported as OPEN, PARTIAL (AC-21) and "Unproven until merge" in `RISK-COVERAGE-REPORT.md` and `canary-evidence.md`. None is reported as proven.

### P-9 (AC-24, R-24)

`just t1-evidence` run fresh on HEAD: exit 0. Accepted by the D-032 wording: the cited SHA `d735eaa1` differs from HEAD, and the output names HEAD, the confirming run 52073938337 and the cited run 52064553299. PT-1 to PT-3 re-checked: both approved lines present once, two files changed `1 1`.

Writing this report makes another docs-only push. P-9 must be repeated on the HEAD that is merged (c12-proof.md).

### 5 CI evidence

`CI machinery` line and evidence output:

```
CI machinery changed (38 files): .github/workflows/t1-jobs.yml, .github/workflows/t1-pr.yml, .github/workflows/t1.yml, justfile, scripts/ci/change-base.sh, scripts/ci/negative-proof-scope.sh, scripts/ci/noncode-paths.txt, scripts/ci/rust-cache-paths.txt, scripts/ci/t1-carry.js, scripts/ci/t1-carry.sh, scripts/ci/t1-evidence.js, scripts/ci/t1-gh.js, scripts/ci/t1-main-status.js, scripts/ci/t1-paths.sh, scripts/ci/t1-range.sh, scripts/ci/t1-runs.js, scripts/ci/t1-source-io.js, scripts/ci/t1-source.js, scripts/ci/t1-verdict.js, scripts/ci/test-support/gh-stub.js, ...
run 52073938337 attempt 1 event push https://github.com/dug-21/unimatrix/actions/runs/52073938337
macOS (not part of T1): PASS run=52073938278 attempt=1 sha=ea4dbcef8ca69553a83dbc99d99c61c28830346a
run 52073938337 on HEAD ran no gate; the evidence is run 52064553299 attempt 1 sha=d735eaa14fa162e9e98f039e76a8a2ebd2005214
T1 14.4 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1
T1-GATE t1-evidence PASS run=52064553299 attempt=1 sha=d735eaa14fa162e9e98f039e76a8a2ebd2005214 head=ea4dbcef8ca69553a83dbc99d99c61c28830346a confirmed_by=52073938337 ci_machinery=changed
```

Cell listing (all `success`):

```
t1 / scope                                                     scope       success
t1 / deny                                                      warn        success
t1 / build-arm64                                               gating      success
t1 / build                                                     gating      success
t1 / rust-fmt                                                  gating      success
t1 / rust-clippy                                               gating      success
t1 / inference-sites                                           gating      success
t1 / rust-test                                                 gating      success
t1 / node-package (os=ubuntu-latest, node=22)                  gating      success
t1 / size-ratchet                                              warn        success
t1 / node-hook-client-arm64 (os=ubuntu-22.04-arm, node=22)     gating      success
t1 / toolchain-guard                                           gating      success
t1 / node-package (os=ubuntu-latest, node=24)                  gating      success
t1 / ci-selftest                                               gating      success
t1 / node-package-arm64 (os=ubuntu-22.04-arm, node=22)         gating      success
t1 / rust-test-arm64                                           gating      success
t1 / node-hook-client-arm64 (os=ubuntu-22.04-arm, node=24)     gating      success
t1 / node-wiring-e2e-arm64 (os=ubuntu-22.04-arm, node=22)      gating      success
t1 / node-wiring-e2e-arm64 (os=ubuntu-22.04-arm, node=24)      gating      success
t1 / node-audit                                                gating      success
t1 / node-wiring-e2e (os=windows-latest, node=22)              gating      success
t1 / latency (os=ubuntu-latest, node=22)                       report-only success
t1 / node-hook-client (os=windows-latest, node=22)             gating      success
t1 / node-package-arm64 (os=ubuntu-22.04-arm, node=24)         gating      success
t1 / latency (os=windows-latest, node=22)                      report-only success
t1 / node-wiring-e2e (os=ubuntu-latest, node=24)               gating      success
t1 / node-hook-client (os=ubuntu-latest, node=24)              gating      success
t1 / latency (os=ubuntu-22.04-arm, node=22)                    report-only success
t1 / node-hook-client (os=ubuntu-latest, node=22)              gating      success
t1 / node-wiring-e2e (os=windows-latest, node=24)              gating      success
t1 / node-hook-client (os=windows-latest, node=24)             gating      success
t1 / node-wiring-e2e (os=ubuntu-latest, node=22)               gating      success
t1 / infra-smoke-arm64                                         gating      success
t1 / parity-layer2-arm64                                       gating      success
t1 / node-wiring-local-arm64                                   gating      success
t1 / contract-arm64                                            gating      success
t1 / negative-proof-arm64                                      gating      success
t1 / init-temp-home-arm64                                      gating      success
t1 / negative-proof                                            gating      success
t1 / infra-smoke                                               gating      success
t1 / node-wiring-local                                         gating      success
t1 / parity-layer2                                             gating      success
t1 / contract                                                  gating      success
t1 / init-temp-home                                            gating      success
t1 / t1-verdict                                                gating      success
```

`just t1-macos-status` (not part of T1), as printed (exit 0, last read):

```
T1-GATE t1-macos-status PASS run=52073938278 attempt=1 sha=ea4dbcef8ca69553a83dbc99d99c61c28830346a
```

An earlier read during this gate printed `FAIL pending` for the same run.

`just ci-pr` on HEAD (`ci-selftest` log: 786 tests, 786 pass, 0 fail, 0 skipped):

| gate | result | exit | detail |
|------|--------|------|--------|
| tools-check | PASS | 0 | tools-check PASS |
| t1-scope | PASS | 0 | t1-scope PASS code=true base=84e2c81febbf5e75e3c5687544f7f0ccd049831c reason=always-code path changed |
| toolchain | PASS | 0 | no marker; log target/t1-out/ci-pr/toolchain.log |
| toolchain-guard | PASS | 0 | toolchain-guard PASS pin=1.89.0 parity=1.89 (Cargo.toml, release.yml x2, Dockerfile, infra-001) |
| rust-fmt | PASS | 0 | rust-fmt PASS |
| rust-clippy | PASS | 0 | rust-clippy PASS |
| build-release | PASS | 0 | build-release PASS sha=ea4dbcef8ca69553a83dbc99d99c61c28830346a version=0.12.1 dirty=false wall_s=0 |
| rust-test | PASS | 0 | rust-test PASS quarantined=3 wall_s=104 |
| infra-smoke | PASS | 0 | infra-smoke PASS collected=48 passed=48 xfailed=0 |
| init-temp-home | PASS | 0 | init-temp-home PASS read-back install-layout cred-mode installed-version (hash=5164d46667ab16b7) |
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
| size-ratchet | WARN | 0 | size-ratchet WARN findings 7 |
| deny-advisories | WARN | 0 | deny-advisories WARN findings=27 |
| deny-bans | PASS | 0 | deny-bans PASS findings=0 |
| deny-licenses | WARN | 0 | deny-licenses WARN findings=6 |
| ci-selftest | PASS | 0 | no marker; log target/t1-out/ci-pr/ci-selftest.log |
| one-method-guard | PASS | 0 | one-method-guard PASS 0 retired forms in 57 files |
| negative-proof | PASS | 0 | negative-proof PASS a b1 b2 detected (wall_s=592) |

t1-scope is information only: ci-pr runs every gate regardless
rustc pin: 1.89.0; local node: v18.20.8
NOT RUN LOCALLY (cite from T1 run via just t1-evidence):
  - node-hook-client Windows cells
  - node-wiring-e2e Windows cells
  - every linux-arm64 job
  - Node versions other than local v18.20.8
  - latency (report-only)
  - t1-verdict (needs-equality runs only in T1)
macOS cells are not part of T1: see just t1-macos-status

One-time checks:
- Cells against SCOPE inventory: `t1-registry.json` and the job ids in `t1-jobs.yml` are unchanged from `origin/main`; 45 cells: 39 gating (verdict included), 2 warn, 3 report-only, scope.
- No `${{` inside any `run:` body of `t1*.yml` or `t1-provision/action.yml`.
- `release.yml` is byte-identical to `origin/main`.

### Integration tests

The diff has no file under `crates/`, `packages/` or `product/test/`, so smoke (48 collected, 48 passed, 0 xfailed) is the relevant suite. No test file deleted, no `skip`/`only`/`todo` added, no GitHub issue needed. RISK-COVERAGE-REPORT.md has the integration counts.

## Open before merge (WARN)

| Item | Who |
|------|-----|
| PR #1172 body has no checklist for AC-25, AC-26 and the fork PR start (D-035) and still says the proof is in progress | delivery leader |
| ACCEPTANCE-MAP.md statuses are all PENDING | delivery leader |
| RISK-COVERAGE-REPORT.md lists P-9 as open; this report closes it for ea4dbcef | delivery leader |
| Repeat `just t1-evidence` on the final HEAD | delivery leader |

## Unimatrix entries consulted

#6105, #6128, #6277, #6278, #6288, #6303, #6308, #6309, #6311 (briefing, lookup, search; #6288 read by ID)

## Knowledge Stewardship
- Stored: nothing novel to store -- no recurring failure found; findings are specific to this feature.
