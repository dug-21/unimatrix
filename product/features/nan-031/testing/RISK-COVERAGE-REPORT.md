# Risk Coverage Report: nan-031

Run IDs are GitHub Actions runs in dug-21/unimatrix. Canary and stand-in details: `testing/canary-evidence.md`.

## Gate 3c rework 2 (D-052 to D-061)

Code tip `48ee2604`. The commit that adds this section changes only files under `product/features/nan-031/` and has its own T1 run, given in the tester's return.

T1 run [51612792634](https://github.com/dug-21/unimatrix/actions/runs/51612792634), attempt 1: 36 of 36 jobs green, warm cache, 15.6 min, **over the 15 min limit** while two full stand-in runs competed for runners (D-055). `just t1-evidence` exit 0; `CI machinery changed (47 files)`:

```
T1-GATE t1-evidence PASS run=51612792634 attempt=1 sha=48ee26049ef905bc79427dfd2eff55d76741f18b ci_machinery=changed
T1-GATE t1-macos-status FAIL missing run=51612792484 attempt=1 sha=48ee26049ef905bc79427dfd2eff55d76741f18b cancelled before provisioning (unassigned or superseded)
```

Local, on `48ee2604` with uncommitted files under `product/features/nan-031/`: `just ci-pr` exit 0, 28 gates, 25 PASS and 3 WARN (`size-ratchet`, `deny-advisories`, `deny-licenses`); `infra-smoke` collected=37 passed=37; `ci-selftest` 362; `negative-proof` a b1 b2 detected. Workspace link smoke PASS. T1 `rust-test`: 7,251 passed, 37 skipped; losses 41, 82 and 39 of 10,000.

### Accepted by the human

Accepted as unproven or as known limits. None is a pass. Numbers are the unmapped items in `reports/gate-3c-report.md`.

| Items | Decision | Where tracked |
|---|---|---|
| #6, #7, #8, #11: proven by fixture only | D-052: accepted, D-040 allows fixtures as proof | here |
| #2, #9, #10, #18 | D-053: accepted | IMPLEMENTATION-BRIEF, Follow-up Validation |
| #12, #13, #15: detection limits | D-054: accepted | #12 and #13: comment on #1099 |
| #14: 17.7 min warm run under contention | D-055: accepted; the 15 min budget is unchanged | here. The 15.6 min run above is a second case |
| S-4: `.claude/skills/**`, symlinks and submodules under allowlisted paths count as non-code | D-058: accepted for this PR | comment on #1067 |
| Gap E: 33 older suites missing from `test-counts.json`, 171 cases of headroom | D-059: accepted | #1104 |

### Fixed

| Item | Decision | Evidence |
|---|---|---|
| S-3: prune guarded only by `CI=true` | D-057 | Needs `CI=true` and `GITHUB_ACTIONS=true`. PR-02 covers each variable missing or wrong; `ci-selftest` 362 pass, locally and on S. On real runners the prune passes in every pruning T1 job on Linux and Windows, in `macos-status`, and on a macOS runner (canary-evidence.md, repeat after D-057) |
| Gap F: rate guard misses a deleted check | D-060 | `every_rebuilt_fixture_has_a_rate_check` and `call_scan_finds_calls_anywhere_but_not_in_comments_or_strings` added; the older guard now finds calls anywhere in a line. Mutations by the developer: `agents/nan-031-agent-17-rate-guard-report.md`. Limits listed there |

### Follow-up issues

- #1102 (S-1): log output escaping of untrusted strings.
- #1103 (S-2): `install-action` `cargo-binstall` fallback.
- #1104 (gap E): `test-counts.json`.

## Earlier HEAD, `1f9ed1e0`

This section describes `1f9ed1e013b1d28208d22494fe142723d8f9276f`. The commit that adds it changes only this file and has its own T1 run, whose `t1-evidence` output is given in the tester's return, not here. Gate 3c rework follows it: `aff5cffb` changes only files under `product/features/nan-031/`; the D-051 change after that adds one Rust test and three `test-counts.json` entries, so it needs its own T1 run.

T1 run [51596362440](https://github.com/dug-21/unimatrix/actions/runs/51596362440), attempt 1: 36 of 36 jobs green, warm cache, 13.7 min. `just t1-evidence` exit 0:

```
CI machinery changed (47 files): .github/actions/t1-provision/action.yml, .github/workflows/t1-jobs.yml, .github/workflows/t1-macos.yml, .github/workflows/t1-pr.yml, .github/workflows/t1.yml, justfile, scripts/ci/change-base.sh, scripts/ci/ci-machinery.sh, scripts/ci/ci-pr.sh, scripts/ci/gate-lib.js, scripts/ci/gate-lib.sh, scripts/ci/negative-proof-scope.sh, scripts/ci/nextest.toml, scripts/ci/noncode-paths.txt, scripts/ci/noncode-prune.sh, scripts/ci/one-method-guard.js, scripts/ci/rust-size-baseline.json, scripts/ci/t1-evidence.js, scripts/ci/t1-gh.js, scripts/ci/t1-macos-leg.sh, ...
T1-GATE t1-evidence PASS run=51596362440 attempt=1 sha=1f9ed1e013b1d28208d22494fe142723d8f9276f ci_machinery=changed
```

macOS is not part of T1 and is not a pass here. `just t1-macos-status` exit 1:

```
T1-GATE t1-macos-status FAIL pending run=51596362346 sha=1f9ed1e013b1d28208d22494fe142723d8f9276f
```

## Coverage Summary

"Limits" are listed under Gaps and limits and are not passes.

| Risk | Description | Tests and evidence | Result | Coverage |
|---|---|---|---|---|
| R-01 | Skip claims beyond the evidence | Stand-in steps 1 to 7, run IDs in canary-evidence.md; skip fixture captured | PASS | Full, with limits |
| R-02 | Green verdict on an unproven skip | VC-01 to VC-08 (`verdict.test.js`); CAN-4 51574595681; step 3 51581745814 | PASS | Full |
| R-03 | Malformed allowlist line | SC-20 to SC-26 (`scope.test.js`), PR-06 (`prune.test.js`) | PASS | Full (fixtures) |
| R-04 | A PR exempts itself | SC-15 to SC-18, PR-03 to PR-05, RR-30 to RR-37; `t1-evidence` prints `changed` on the feature branch, `unchanged` in step 3a, `unknown` in step 5 | PASS | Full; residual accepted (D-033) |
| R-05 | Base selection hides code | SC-01 to SC-14; docs-only tip 51575699350 ran the full graph; steps 1, 2, 5 | PASS | Full |
| R-06 | `main` reads green over untested code | RR-40 to RR-57 (`main-status.test.js`); real `main` reads red; steps 1, 5, 6 | PASS | Full; untested code then docs by fixture only |
| R-07 | Scope-skip used as a pass | RR-01 to RR-16; step 3a exit 3, step 5 exit 1; RR-60 to RR-63 | PASS | Full; fork path by fixture only |
| R-08 | macOS delays the gate, or missing reads as passed | MW-01 to MW-17 (`macos.test.js`); CAN-6; step 3b; unassigned jobs 51500059621, 51575699295 | PASS after a fix | Full |
| R-09 | Guard violation masked | VC-10 to VC-14; CAN-3 51574596126; step 4 51581750463 | PASS | Full |
| R-10 | Prune step | PR-01 to PR-11; both guard variables (D-057), repeated on real runners; `pruned=13206` in every gate job of 51502558225, Linux, Windows and macOS; counts below | PASS | Full |
| R-11 | Suite modes lose coverage | SM-01 to SM-12; case comparison below; Windows and macOS logs list the dropped files | PASS | Full; an unlisted primitive is not found (SM-07) |
| R-12 | Client refusals change | PD-01 to PD-10; Windows and macOS cells green | PASS | Full |
| R-13 | Per-file runner loses failures | RN-01 to RN-14; CAN-5 51574596057 | PASS after a test fix | Full |
| R-14 | UDS test clock | UC-01 to UC-12 | PASS | Full |
| R-15 | Rebuilds hide a regression | PE-01 to PE-11, PE-15; rate guard tightened (D-060); loss counts below | PASS after a test fix | Full, within the known 2% limit |
| R-16 | Test file split | PE-12 (no name lost, 11 added), PE-13, PE-14 | PASS | Full |
| R-17 | Contract files disagree | WG-01 to WG-04, VC-07, RR-08, RR-46; 36 jobs map to the registry in 51502558225; full-run fixture captured from it | PASS | Full |
| R-18 | A macOS hang costs other versions | MW-20 to MW-27, RN-07 to RN-09; CAN-5 on macOS 51574597827: all four versions still ran | PASS | Partial: scenario 5 is a limit |
| R-19 | T1 over 15 min, or cold cited as warm | VC-15; Timing below | PASS | Full, see the contention note |
| R-20 | Forged markers | SC-30 to SC-32a, VC-13, RR-35, RR-56a, MW-14 | PASS | Full (fixtures) |
| R-21 | Scope gate masks proven breaks | CAN-1 51574595617, CAN-2 51574594942 | PASS | Full |
| R-22 | Superseded and lapsed runs look alike | MW-10 to MW-13; rule posted to #1068 and checked on superseded run 51574510396 | PASS | Full, with the documented limit. MW-13 (re-run) by fixture only |
| R-23 | The stand-in differs by more than the name | WG-05 to WG-07; byte check | PASS | Full |
| R-24 | Stale stand-in evidence | D-057 changed `scripts/ci`: stand-in rebuilt on `48ee2604`, byte check redone, steps 0, 1, 2, 3, 3a, 3b, 6 and 7 repeated, reasons given for the rest | PASS | Full |
| R-25 | Stand-in merged or left behind | PR #1100 closed unmerged; no `canary/*` branch left, checked again after the repeat; neither substitution commit not in HEAD | PASS | Full |

## Test Results

### Local

`just ci-pr` on `42c1ba05`: exit 0, 28 gates, 25 PASS and 3 WARN (warn-only gates). A first run on the same commit exited 2: `infra-smoke` reported `pytest deps missing`, and `negative-proof` failed through its control. `just py-deps` was run in a scratch virtual environment and the whole recipe was repeated. The table is the second run.

| Check | Result |
|---|---|
| `tools-check` | PASS |
| `t1-scope` | PASS, code=true base=6ac5c77f17df36682c631ae74918ad34c7d59766 reason=always-code path changed |
| `toolchain` | PASS |
| `toolchain-guard` | PASS, pin=1.89.0 parity=1.89 (Cargo.toml, release.yml x2, Dockerfile, infra-001) |
| `rust-fmt` | PASS |
| `rust-clippy` | PASS |
| `build-release` | PASS, sha=42c1ba0562de8c902eacd1fab66dc124bf3fc4ac version=0.12.1 dirty=true wall_s=0 |
| `rust-test` | PASS, quarantined=6 wall_s=45 |
| `infra-smoke` | PASS, collected=37 passed=37 xfailed=0 |
| `init-temp-home` | PASS, read-back install-layout cred-mode installed-version (hash=cf49f682298ac819) |
| `node-wiring-local` | PASS |
| `parity-layer2` | PASS |
| `contract` | PASS, 0 contract checks registered |
| `node-hook-client` | PASS |
| `node-package` | PASS |
| `node-zero-deps` | PASS |
| `node-size` | PASS |
| `node-audit-suites` | PASS |
| `node-test-count` | PASS |
| `node-wiring-e2e` | PASS |
| `inference-sites` | PASS |
| `size-ratchet` | WARN, findings 2 |
| `deny-advisories` | WARN, findings=27 |
| `deny-bans` | PASS, findings=0 |
| `deny-licenses` | WARN, findings=6 |
| `ci-selftest` | PASS, 360 pass, 0 fail |
| `one-method-guard` | PASS, 0 retired forms in 56 files |
| `negative-proof` | PASS, a b1 b2 detected (wall_s=542) |
| `check-workspace-link-smoke.sh` (infra-002) | exit 0 |
| UC-12: 200 repetitions of 3 UDS files, 32 busy loops on 16 cores | 600 file runs, 0 failures |
| `reachability_requires_every_seed`, 3,000 repetitions after its fix | 0 failures |

After the D-051 change, uncommitted on `aff5cffb`, these were rerun: `rust-test` PASS (7,249 passed, 37 skipped; losses 41, 75 and 42 of 10,000, all printed), `rust-fmt`, `rust-clippy`, `size-ratchet-gate` and `node-test-count` PASS. The whole of `ci-pr` was not repeated.

`ci-pr` marks the tree dirty because this report, `ACCEPTANCE-MAP.md` and `canary-evidence.md` were uncommitted, and because of the untracked directory `product/features/1079/`, which is not part of this feature.

### Unit and Node tests in T1

| Suite | Before (`main`, 47882298522, unpruned) | After (51502558225, pruned) | Difference |
|---|---|---|---|
| `rust-test` | 7,238 passed, 37 skipped | 7,248 passed, 37 skipped | +10 new C10 tests |
| `ci-selftest` | 157 | 359 (360 after `86f67446`) | new cases |
| `node-hook-client`, Linux, per cell | 979 | 1,007 | no case lost |
| `node-hook-client`, Windows, per cell | 946 | 950 | lost: `parity-uds-framing` 10, `parity-uds-sync-stdout` 5, the already skipped `transport-uds` |
| `node-package`, Linux, per cell | 998 | 1,024 | no case lost |
| `node-wiring-e2e`, Linux / Windows | 42 / 10 | 42 / 10 | the two local files, already skipped on Windows, are no longer started there |

Failed: 0 in every row. Compared by case name on Node 20 (SM-20). The losses are exactly the permitted ones.

### Test-name comparison for the file split (R-16, PE-12)

`cargo nextest list -p unimatrix-server`, names sorted, binary name ignored. Before: merge-base `6ac5c77f`, 5,006 names. After: the tree with the D-051 change, 5,017 names. None lost, 11 added (10 at `8453fc05`; the W-3 guard is the eleventh). Full `diff`:

```
136a137
> count_losses_detects_five_percent
446a448
> every_rate_check_is_selected_by_the_printing_override
2239a2242,2244
> loss_rate_four_point_fixture
> loss_rate_retains_terminal_active_head
> loss_rate_superseded_but_active
3377a3383
> missing_model_fails_when_ci_set
3454a3461,3465
> rate_exceeded_boundary
> reachability_lost_seed_fails_after_five_builds
> reachability_requires_every_seed
> reachability_seed_in_fifth_build_passes
> reachability_two_point_fixture_never_rebuilds
```

D-060 adds two more names, `call_scan_finds_calls_anywhere_but_not_in_comments_or_strings` and `every_rebuilt_fixture_has_a_rate_check`: 5,019 at `48ee2604`.

The 16 original `pipeline_e2e` tests keep every `assert*!` and `panic!` they had (compared by script, not with `git diff --color-moved`). Eight of them gained one `panic!("unexpected fixture size: ...")` guard.

### Integration tests (infra-001)

| Run | Collected | Passed | Failed | xfailed |
|---|---|---|---|---|
| `infra-smoke`, `main` 47882298522, unpruned | 37 | 37 | 0 | 0 |
| `infra-smoke`, 51502558225, pruned | 37 | 37 | 0 | 0 |

- `negative-proof` 51502558225: `PASS a b1 b2 detected`.
- No feature suite applies: the feature changes no server tool, schema or storage code.
- No xfail marker and no quarantine entry was added. No integration test was deleted or changed. The 6 existing quarantine entries (#757, #833, #1072, #1073, #1077, #1078) are unchanged.

### Loss-rate checks (10,000 builds, limit 200)

| Fixture | 51500059608 | 51502558225 | 51579495527 | 51585171950 |
|---|---|---|---|---|
| `four_point_fixture` | 39 | 37 | 50 | 33 |
| `retains_terminal_active_head` | 72 | 82 | 84 | 76 |
| `superseded_but_active` | 35 | 46 | 31 | 36 |

They ran in `rust-test`, neither skipped nor quarantined, in 1.2 to 4.6 s each. PE-15 (1,000 repetitions per test, 7,000 runs, 0 failures) was run by the C10 developer and not repeated; the table is in `agents/nan-031-agent-6-pipeline-e2e-setup-report.md`.

### `parity-layer2` p95 (limit 20 ms, unchanged)

| Run | sync | fnf |
|---|---|---|
| `main` 47882298522 | 3.75 ms | 0.51 ms |
| 51500059608 | 0.42 ms | 0.27 ms |
| 51502558225 | 0.47 ms | 0.33 ms |
| 51579495527 | 0.38 ms | 0.25 ms |
| 51585171950 | 3.88 ms | 0.39 ms |
| local `ci-pr`, `42c1ba05` | 9.60 ms | 1.81 ms |

The failures seen in Stage 3b under heavy local load did not recur.

## Timing (AC-12)

From run start to `t1-verdict` completion. Cache state is from `t1-gates.json`; `negative-proof` ran in full on each.

| Warm run | Event | Time | `scope` job, with queue | Note |
|---|---|---|---|---|
| **51502558225** (cited) | push | **13.0 min** | 21 s | log: `full match: true` |
| 51579495527 | push | 13.1 min | 18 s | |
| 51585171950 | dispatch | 13.5 min | 18 s | |
| 51596362440 | push | 13.7 min | 34 s | earlier HEAD, `1f9ed1e0` |
| 51612792634 | push | **15.6 min, over the limit** | not measured | competed with the repeated stand-in runs |
| 51575699350 | push | **17.7 min, over the limit** | 1 min 59 s | competed for runners with the canary runs |

The 17.7 min run waited for runners: 45 s before its `scope` job was created, 1 min 43 s for `scope` and 2 min 4 s for `build` to start. AC-12 holds on an idle account and does not hold when several T1 runs overlap.

Cold runs, not judged: 51500059608 16.8 min, 51579501571 17.8 min, 51581740953 12.4 min, 51581241332 19.4 min. The first push of a new branch is normally cold.

## macOS, runner assigned (51502558268)

`passed`, 11 of 11 legs. Runner after 6 min. Legs 124, 128, 119 and 111 s (limit 270 s). Provisioning 12, 9, 4 and 5 s (limit 60 s). No `local` file ran.

## One-time checks (D-046)

WG-10, WG-11 and MW-26. No workflow file changed after this output.

```python
import yaml
bad=0
for f in ("t1-jobs.yml","t1-macos.yml","t1.yml","t1-pr.yml"):
    d=yaml.safe_load(open(f".github/workflows/{f}"))
    for j,v in d["jobs"].items():
        if "uses" in v: print(f"{f:13} {j:18} caller job (uses {v['uses']}): cannot set a timeout"); continue
        t=v.get("timeout-minutes"); ok=isinstance(t,int) and t<=30; bad+=not ok
        c=v.get("if",""); n=v.get("needs",[])
        g=""
        if f=="t1-jobs.yml" and j not in("scope","t1-verdict"):
            g="scoped" if "scope" in n and "needs.scope.outputs.code == 'true'" in c else "NOT SCOPED"; bad+=g!="scoped"
        print(f"{f:13} {j:18} timeout={t} {g}")
d=yaml.safe_load(open(".github/workflows/t1-macos.yml"))["jobs"]["macos-remote"]
l=[(s.get("id",s.get("uses","?").split("@")[0]),s.get("timeout-minutes")) for s in d["steps"]]
bad+=any(t is None for _,t in l); tot=sum(t or 0 for _,t in l)
print("macos-remote steps:",l); print(f"sum={tot} job limit={d['timeout-minutes']}"); bad+=tot>d["timeout-minutes"]
import re
for f in ("t1-jobs.yml","t1-macos.yml","t1.yml","t1-pr.yml"):
    s=open(f".github/workflows/{f}").read(); d=yaml.safe_load(s)
    r=[x.get("run","") for v in d["jobs"].values() for x in v.get("steps",[])]
    print(f, "expr-in-run",sum("${{" in x for x in r),"non-just-run",[x for x in r if x and not all(q.strip().startswith("just ") for q in x.strip().splitlines())],"secrets",s.count("secrets."),"prt",len(re.findall(r"^\s*pull_request_target:",s,re.M)),"paths-ignore",len(re.findall(r"^\s*paths-ignore:",s,re.M)),"perm",d.get("permissions"))
print("BAD",bad)
```

```
t1-jobs.yml   scope              timeout=5 
t1-jobs.yml   build              timeout=15 scoped
t1-jobs.yml   rust-fmt           timeout=5 scoped
t1-jobs.yml   rust-clippy        timeout=15 scoped
t1-jobs.yml   rust-test          timeout=20 scoped
t1-jobs.yml   deny               timeout=10 scoped
t1-jobs.yml   infra-smoke        timeout=12 scoped
t1-jobs.yml   init-temp-home     timeout=8 scoped
t1-jobs.yml   node-wiring-local  timeout=8 scoped
t1-jobs.yml   parity-layer2      timeout=8 scoped
t1-jobs.yml   contract           timeout=5 scoped
t1-jobs.yml   negative-proof     timeout=20 scoped
t1-jobs.yml   inference-sites    timeout=5 scoped
t1-jobs.yml   toolchain-guard    timeout=5 scoped
t1-jobs.yml   size-ratchet       timeout=5 scoped
t1-jobs.yml   ci-selftest        timeout=5 scoped
t1-jobs.yml   node-hook-client   timeout=8 scoped
t1-jobs.yml   node-package       timeout=8 scoped
t1-jobs.yml   node-audit         timeout=5 scoped
t1-jobs.yml   node-wiring-e2e    timeout=8 scoped
t1-jobs.yml   latency            timeout=8 scoped
t1-jobs.yml   t1-verdict         timeout=5 
t1-macos.yml  scope              timeout=5 
t1-macos.yml  macos-remote       timeout=30 
t1-macos.yml  macos-status       timeout=5 
t1.yml        t1                 caller job (uses ./.github/workflows/t1-jobs.yml): cannot set a timeout
t1-pr.yml     t1                 caller job (uses ./.github/workflows/t1-jobs.yml): cannot set a timeout
macos-remote steps: [('actions/checkout', 1), ('prov18', 1), ('leg18', 5), ('prov20', 1), ('leg20', 5), ('prov22', 1), ('leg22', 5), ('cert22', 1), ('lat22', 2), ('prov24', 1), ('leg24', 5)]
sum=28 job limit=30
t1-jobs.yml expr-in-run 0 non-just-run [] secrets 0 prt 0 paths-ignore 0 perm {'contents': 'read'}
t1-macos.yml expr-in-run 0 non-just-run [] secrets 0 prt 0 paths-ignore 0 perm {'contents': 'read'}
t1.yml expr-in-run 0 non-just-run [] secrets 0 prt 0 paths-ignore 0 perm {'contents': 'read'}
t1-pr.yml expr-in-run 0 non-just-run [] secrets 0 prt 0 paths-ignore 0 perm {'contents': 'read'}
BAD 0
```

All timeouts equal the ARCHITECTURE section 8 table. Accepted cost: a timeout or step limit removed later is not caught.

| Check | Result |
|---|---|
| RR-60, RR-61: six process files | shared rule once per file; all 17 replacement texts present exactly once |
| RR-62: other consumers of `t1-evidence` | none missing. `CLAUDE.md` names the command only |
| RR-63: `just one-method-guard` | PASS, 56 files |
| SM-05: undeclared file; UDS suite declared `remote` | clean tree exit 0; exit 1 naming the file in both cases |
| ST-01, ST-02 | hunk equals `0f96ff57` apart from the mode line; `product/features/1092` not in the diff |
| ST-05: advancing clock | old test fails, new test passes |
| UC-10: `TIMEOUT_MS` = 41 in a scratch copy | the constant test fails |
| UC-11, PE-15 REV | no diff in `lib/hook-client/**`, `crates/*/src` or `release.yml` |
| PD-07: `"linux"` in `bin/` and `lib/` | only `shim-entry.js` (literal by design, parity-tested) and the trust call in `unimatrix.js` |
| WG-07: `main` as a branch | the four places, the size ratchet and the `pull_request` triggers |
| WG-16 | `t1-range.sh` and `ci-machinery.sh` have no recipe and no workflow use |
| #1051 | CLOSED 2026-12-23 |
| #1068 | record format, R-22 limit and counting rule posted: issuecomment-8032573368 |

## Defects found in this stage

| # | Finding | Kind | Resolution |
|---|---|---|---|
| 1 | RN-11 counted `~`, which is in the Windows temp path | test | fixed, `1a61652f` |
| 2 | An unassigned macOS job arrives as `abandoned`; the record said `unexpected state` (still `missing` and red) | code and design | fixed by a developer, `86f67446`; ARCHITECTURE section 2 corrected |
| 3 | `reachability_requires_every_seed` failed in about 6% of runs: the second of two points can be lost | test, and the ADR-009 wording | fixed, `e3f264df`; ADR-009 is now #6115; figure posted on #1099 |

No new GitHub issue was filed at that point. Gate 3c follow-ups are listed under Gate 3c rework 2.

## Gate 3b warnings

| ID | Status |
|---|---|
| W-3: a renamed `loss_rate_*` test would silently stop printing its count | Closed (D-051). `every_rate_check_is_selected_by_the_printing_override` in `pipeline_seed_rate.rs` fails unless the tests that run a loss-rate check are exactly those the `nextest.toml` override prints. Shown to fail on: a renamed test, a new check with another name, and an override with a changed prefix, a changed binary or no `success-output`. No file under `scripts/ci`, `.github` or `justfile` changed |
| W-4: new test files are not in the `test-counts.json` baseline | Closed (D-051, by uni-js-dev). `suite-modes.test.js` (10), `run-hook-client.test.js` (19) and `platform-modes.test.js` (11, not named by W-4) are listed; `just node-test-count` PASS, 67 suites, 1,470 tests. Every suite new in nan-031 is now listed. Remaining: 33 of 100 suites, all older than nan-031, are unlisted; 13 listed suites exceed their baseline by 171 cases in total, which could be dropped unnoticed; the guard does not report an unlisted suite |
| W-5: synthetic evidence fixtures | Closed. Full run from 51502558225 (`32a83954`), skip from 51581745814 (`42c1ba05`). `fixtures/macos-abandoned-run.json` was added with fix 2. Records built inside tests are labelled synthetic |

## Gaps and limits

No risk is without coverage. These are not proven. The human decisions on the unmapped ones are listed under Gate 3c rework 2:

- **Fork PRs (E4), including the fork scope-skip of D-047:** fixtures only. Unproven until a real fork PR runs.
- The literal name `main` in a live push run: fixtures, the pin test and the byte check only.
- An actual merge of a docs-only PR. PR #1100 also contained the feature, so it proves the required check, not the diff.
- The real `main` being green. It reads red today (47882298522).
- Git errors, a missing `origin/main`, no merge-base, a non-ancestor `before` and a bad allowlist on a real run: fixtures only.
- Untested code followed by docs on `main`: fixture only.
- A code HEAD citing a skip: fixture only.
- GitHub ending a hung `e2e-cert`, `latency-report` or leg step at its step limit, keeping the outputs already written, and going on to the next version. In CAN-5 the Node runner stopped the hung file itself, so no step limit fired.
- A job superseded while still queued has not been observed. The record cannot separate it from an unassigned job.
- A seed-loss rise that stays under about 2%, or a loss outside the vector index (ADR-009).

## Acceptance Criteria Verification

Status and evidence per AC are in `ACCEPTANCE-MAP.md`. All 23 are verified, with the limits above.
