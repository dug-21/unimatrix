# Risk Coverage Report: nan-033

Test code under proof: `d735eaa1` (later commits are documents only). Details: [canary-evidence.md](canary-evidence.md), [red-proof.md](red-proof.md).

## Coverage Summary

| Risk ID | Risk Description | Priority | Test(s) | Real run | Result | Coverage |
|---|---|---|---|---|---|---|
| R-01 | A source rule is missing, wrong or bypassed, so untested code gets a green check | Critical | SQ-01..07, SQ-10..14, CY-02..04, CY-07, CY-27; red RP-01..09 | P-3, P-6, P-7 | PASS | Full |
| R-02 | A failure on the same code is hidden because only the latest attempt of a run is read | High | SQ-20..25, CY-08, EK-05, EK-06, MK-04 | none planned. A hung gate reported as `cancelled` is not covered (D-044, #1177) | PASS | Partial |
| R-03 | The run list is incomplete or stale, so a newer failure is missed | High | RA-03..06, CY-09 | none planned | PASS | Full |
| R-04 | A lookup error, hang or partial output makes the check red or selects a shortened run | Critical | CY-14..19; one-time: scope job without the lookup 9 to 17 s against a limit of 175 s | CAN-1, CAN-2 | PASS | Full |
| R-05 | The permission change stops runs from starting, or does not allow the record download | High | WK-01..03 | P-1, P-2 (record download), P-6. Fork start open | PASS | Partial |
| R-06 | The lookup is slow or always ends in "full run", silently | Medium | CY-23, CY-24 | lookup times, highest 9 s | PASS | Full |
| R-07 | A re-run of a shortened or failed run gives green from an old decision | High | VK-05, VK-07, CY-10, EK-13 | P-5a, P-5b, P-5c | PASS | Full |
| R-08 | The verdict accepts a contradictory or incomplete `carried` result | High | VK-01..06, VK-08, WK-05 | S-3, CAN-1 | PASS | Full |
| R-09 | The negative-proof need is judged from a wrong base, so a source without the proof is accepted | High | CY-13, CY-25, EK-07, EK-08, MK-07, SQ-41 | P-2 | PASS | Full |
| R-10 | An unreadable commit is judged wrongly: a transient fetch error reads as "same code" | Medium | RA-10..14, CY-20, CY-21, EK-09 | S-4 (76 commits by SHA, PR branch deleted) | PASS | Full |
| R-11 | "Same code" is wrong: hidden code commit, rename, always-code path, or a new classifier definition | Medium | CY-05, CY-06, PQ-07 (one-time) | P-8 | PASS | Full |
| R-12 | `t1-evidence` cites a source it did not check, or refuses a valid one | High | EK-03, EK-04, EK-06, EK-09..12; old reader on a shortened run: exit 1 | P-4 | PASS | Full |
| R-13 | `t1-main-status` is green on an unproven shortened run, or passes over it | High | MK-02..06 | S-5, S-6 | PASS | Full |
| R-14 | Times are misread: age from the wrong job, a source younger than the shortened run, missing times | High | SQ-30..38, EK-10, EK-14 | none planned | PASS | Full |
| R-15 | The record belongs to another attempt than the job list, or the source is re-run while cited | Medium | RA-08, CY-28, EK-14, EK-15, MK-10, SQ-05 | none planned | PASS | Full |
| R-16 | A cache-key input is missing from the list, so later PRs start cold | Medium | CY-02, CY-11, WK-08..10 | S-8. Saved caches open | PASS | Partial |
| R-17 | `main` caches are evicted, or a key-change run failed, and no run saves them again (accepted, D-031) | Low | CY-12, DL-4..DL-9 | dispatch on `main` open | PASS | Partial |
| R-18 | A run whose verdict is green is not yet a source, because report-only `latency` is still running | Low | SQ-02, SQ-10 | P-1 | PASS | Full |
| R-19 | Shared code changes behaviour elsewhere: `t1-scope`, macOS, `ci-pr`, `negative-proof-scope`, `ci-cache` | Medium | PR-11, WK-06, PQ-06, PQ-08 (one-time), RA-01; `t1-scope` old against new: 52 combinations, 6 differ, all from D-017 | macOS run of P-1 | PASS | Full |
| R-20 | Existing full-run or scope-skip results change in a reader or the verdict | Medium | VK-09, EK-01, EK-16; diff review | P-4, P-6 | PASS | Full |
| R-21 | Untrusted API text, record fields or file names are executed, or forge a marker line | Medium | CY-22, EK-17, PQ-02, RA-07 | none planned | PASS | Full |
| R-22 | The new allowlist line hides a test or fixture from every gate | Low | PR-11; no T1 reader of `product/process-findings`, which holds only `.md` files | none planned | PASS | Full |
| R-23 | Proof on the stand-in main is stale, or claims more than it shows | Medium | review | S-0 byte check, freshness: nothing differs | PASS | Full |
| R-24 | Process text and the tool disagree about a differing SHA | Medium | PT-1..4, PT-6, EK-03 exit codes | P-9 on `ea4dbcef` | PASS | Full |

## Test Results

### Unit Tests

| Suite | Total | Passed | Failed | Notes |
|---|---|---|---|---|
| `just ci-selftest` | 786 | 786 | 0 | `origin/main` has 433 |
| `just rust-test` | 7382 | 7382 | 0 | 34 skipped, quarantined=3; both existing |
| Red proof | 66 | 66 red | 0 | control without a mutation green |

### Integration Tests

| Suite | Total | Passed | Failed | Notes |
|---|---|---|---|---|
| infra-001 smoke | 48 | 48 | 0 | xfailed=0 |
| Real runs, Part 1 (P-1 to P-9) | 11 steps | 11 | 0 | P-9 by the gate 3c validator |
| Stand-in, Part 2 (S-0 to S-9) | 10 steps | 10 | 0 | first S-0 build failed on a test defect, fixed and repeated |
| Canaries, Part 3 | 2 | 2 | 0 | breaks limited to the scope job (D-043) |

Other infra-001 suites and the infra-002 link smoke were not run: the diff has no file under `crates/`, `packages/` or `product/test/`.

No `xfail` was added, no test was deleted or quarantined, and no GitHub issue was filed.

### Gate table (`just ci-pr`)

On `286e43d5` (documents only above `d735eaa1`), exit 0. WARN gates do not block.

| gate | result | exit | detail |
|---|---|---|---|
| tools-check | PASS | 0 | tools-check PASS |
| t1-scope | PASS | 0 | t1-scope PASS code=true base=84e2c81febbf5e75e3c5687544f7f0ccd049831c reason=always-code path changed |
| toolchain | PASS | 0 | no marker; log toolchain.log |
| toolchain-guard | PASS | 0 | toolchain-guard PASS pin=1.89.0 parity=1.89 (Cargo.toml, release.yml x2, Dockerfile, infra-001) |
| rust-fmt | PASS | 0 | rust-fmt PASS |
| rust-clippy | PASS | 0 | rust-clippy PASS |
| build-release | PASS | 0 | build-release PASS sha=286e43d5368d8dc9dbd71199b01386d06f27de80 version=0.12.1 dirty=false wall_s=1 |
| rust-test | PASS | 0 | rust-test PASS quarantined=3 wall_s=104 |
| infra-smoke | PASS | 0 | infra-smoke PASS collected=48 passed=48 xfailed=0 |
| init-temp-home | PASS | 0 | init-temp-home PASS read-back install-layout cred-mode installed-version (hash=60f7d89984c94452) |
| node-wiring-local | PASS | 0 | node-wiring-local PASS |
| parity-layer2 | PASS | 0 | parity-layer2 PASS |
| contract | PASS | 0 | contract PASS 0 contract checks registered |
| node-hook-client | PASS | 0 | no marker; log node-hook-client.log |
| node-package | PASS | 0 | no marker; log node-package.log |
| node-zero-deps | PASS | 0 | no marker; log node-zero-deps.log |
| node-size | PASS | 0 | no marker; log node-size.log |
| node-audit-suites | PASS | 0 | no marker; log node-audit-suites.log |
| node-test-count | PASS | 0 | no marker; log node-test-count.log |
| node-wiring-e2e | PASS | 0 | no marker; log node-wiring-e2e.log |
| inference-sites | PASS | 0 | inference-sites PASS |
| size-ratchet | WARN | 0 | size-ratchet WARN findings 7 |
| deny-advisories | WARN | 0 | deny-advisories WARN findings=27 |
| deny-bans | PASS | 0 | deny-bans PASS findings=0 |
| deny-licenses | WARN | 0 | deny-licenses WARN findings=6 |
| ci-selftest | PASS | 0 | no marker; log ci-selftest.log |
| one-method-guard | PASS | 0 | one-method-guard PASS 0 retired forms in 57 files |
| negative-proof | PASS | 0 | negative-proof PASS a b1 b2 detected (wall_s=601) |

### T1

- Full run on the code tip `d735eaa1`: 52064553299 attempt 1, 45 of 45 jobs, `T1-GATE t1-verdict PASS 30 gates success`, 14.5 min.
- `ci-selftest` job: 102 s on its first real run, 114 to 128 s later (limit 5 min).
- `just t1-evidence` on `286e43d5`, exit 0. The commit of this report is again documents only.
- P-9, gate 3c validator on `ea4dbcef`, exit 0: `T1-GATE t1-evidence PASS run=52064553299 attempt=1 sha=d735eaa14fa162e9e98f039e76a8a2ebd2005214 head=ea4dbcef8ca69553a83dbc99d99c61c28830346a confirmed_by=52073938337 ci_machinery=changed`. P-9 is repeated on the HEAD that is merged.

```
CI machinery changed (38 files): .github/workflows/t1-jobs.yml, .github/workflows/t1-pr.yml, .github/workflows/t1.yml, justfile, scripts/ci/change-base.sh, scripts/ci/negative-proof-scope.sh, scripts/ci/noncode-paths.txt, scripts/ci/rust-cache-paths.txt, scripts/ci/t1-carry.js, scripts/ci/t1-carry.sh, scripts/ci/t1-evidence.js, scripts/ci/t1-gh.js, scripts/ci/t1-main-status.js, scripts/ci/t1-paths.sh, scripts/ci/t1-range.sh, scripts/ci/t1-runs.js, scripts/ci/t1-source-io.js, scripts/ci/t1-source.js, scripts/ci/t1-verdict.js, scripts/ci/test-support/gh-stub.js, ...
run 52066149425 attempt 1 event push https://github.com/dug-21/unimatrix/actions/runs/52066149425
macOS (not part of T1): PASS run=52066149374 attempt=1 sha=286e43d5368d8dc9dbd71199b01386d06f27de80
run 52066149425 on HEAD ran no gate; the evidence is run 52064553299 attempt 1 sha=d735eaa14fa162e9e98f039e76a8a2ebd2005214
T1 14.4 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1
T1-GATE t1-evidence PASS run=52064553299 attempt=1 sha=d735eaa14fa162e9e98f039e76a8a2ebd2005214 head=286e43d5368d8dc9dbd71199b01386d06f27de80 confirmed_by=52066149425 ci_machinery=changed
```

- `just t1-macos-status` (not part of T1), as printed:

```
T1-GATE t1-macos-status PASS run=52066149374 attempt=1 sha=286e43d5368d8dc9dbd71199b01386d06f27de80
```

## Findings during the stage

1. **EK-08 and PQ-06 named the literal `main`** and failed on the stand-in. Test defect; fixed in `b1bc4c42`.
2. **Two missing tests**, found by the red proof: CY-05 with an allowlist that exempts its own change (`ad34ae79`) and SQ-41, a base that is no ancestor on a push to `main` (`f79fc6a4`). SQ-41 is not in the test plan.
3. **CAN-1 and CAN-2 as planned would have failed `ci-selftest`** and so could not end green. Decided in D-043.
4. `main`'s red run 52029294724 is the known flake #1161 (same test, same message; #1161 cites that run). `just t1-main-status` on `main` is red for that reason, not because of nan-033.

## Gaps

- R-02 is Partial: see security F-1 below. R-05, R-16 and R-17 are Partial: see the next section.
- Accepted residuals without a test: D-016, D-030, D-031.
- A reader whose clock is slow, but later than the shortened run, does not see failures created after its own time (OQ-P3).
- The run summary text was not read on a real run. Accepted, D-046; VK-10 covers the summary of AC-03.
- `actionlint` and `shellcheck` are not installed here, so neither was run. Accepted, D-046.
- Security F-1: a hung gate that GitHub reports as `cancelled` does not disqualify a source, which falls short of D-027. No test or real run here covers it, so R-02 is Partial. Accepted for this merge, D-044; follow-up #1177.
- Security F-2: the `size-ratchet` result depends on the merge-base, so the result of a source need not hold for HEAD. No effect while the mode is `warn`. Accepted, D-045; to be fixed in #1177 before the mode becomes `enforce`.

## Unproven until merge

None of these is claimed as passed. The human confirms them (D-035).

- **AC-25**: the first qualifying real merge is shortened on `main`, and `just t1-main-status` answers from its source.
- **AC-26**: the first real `main` push with a changed cache-key input runs in full and saves the changed caches.
- **Fork PR start** (part of AC-21): a fork PR on which `t1 / t1-verdict` reports and no lookup ran.
- The literal branch name `main` in a live run, and a dispatch on `main` that saves evicted caches (R-17 s4).

## Acceptance Criteria Verification

| AC-ID | Status | Evidence |
|---|---|---|
| AC-01 | PASS | P-2 52060855873, 286e43d5 run 52066149425: only `scope` and `t1-verdict` ran, green |
| AC-02 | PASS | S-4 52068252966 (behind a shortened PR head), S-7 52069678979, both 2 / 31; S-8 full; CY-11 |
| AC-03 | PASS | Log and `t1-gates.json` read on P-2; the run summary is not available through the API, covered by VK-10 |
| AC-04 | PASS | CY-07, EK-03; P-2 and P-3 name the same full run |
| AC-05 | PASS | S-3 G1 52067943158 red with `.claude/rules/rust-workspace.md:132`; F1 green |
| AC-06 | PASS | CY-05, CY-06; P-7, P-8 |
| AC-07 | PASS | CY-04, CY-08, CY-09, CY-15, CY-16, CY-20 |
| AC-08 | PASS | SQ-01, CY-02, WK-04 |
| AC-09 | PASS | CY-02, CY-03; P-6 52061543264 |
| AC-10 | PASS | VK-01..05 |
| AC-11 | PASS | EK-01, EK-02; P-4 |
| AC-12 | PASS | EK-03..09 |
| AC-13 | PASS | MK-01..07; S-5, S-6 |
| AC-14 | PASS | 786 of 786; no existing test weakened; P-6 full-run marker unchanged |
| AC-15 | PASS | P-1 52059439826, P-2 52060855873, P-7 52063086319 |
| AC-16 | PASS | S-0 to S-7 |
| AC-17 | PASS | S-8 52071539781 full; unused source K 52069784028 with an equal tree |
| AC-18 | PASS | #6283, #6285, #6288, #6310, #6311 current with the nan-033 text; #6234 unchanged |
| AC-19 | PASS | CY-13, EK-07, EK-08, SQ-41 |
| AC-20 | PASS | CY-14, CY-18; CAN-2 ended at 120 s, run green |
| AC-21 | PARTIAL | Proven for same-repository runs (WK-01..03, P-1, P-2); fork start open |
| AC-22 | PASS | EK-10, EK-11, EK-14 |
| AC-23 | PASS | PR-11, SC-19, SC-23 |
| AC-24 | PASS | Both files equal the D-032 text; P-9 accepted by the gate 3c validator on `ea4dbcef` |
| AC-25 | OPEN | Unproven until merge |
| AC-26 | OPEN | Unproven until merge |
| AC-27 | PASS | CY-10, VK-05; P-5a to P-5c |
| AC-28 | PASS | SQ-10, SQ-11, CY-08; S-3 F1 |
