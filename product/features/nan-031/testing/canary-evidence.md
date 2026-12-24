# Canary Evidence: nan-031

Expected markers are committed before the branch is pushed (#6039). Observed values are added afterwards.

## Ordinary canaries

Base: `1a61652f`, whose own T1 run [51502558225](https://github.com/dug-21/unimatrix/actions/runs/51502558225) is green. One break per branch.

| ID | Branch | Break | Expected |
|---|---|---|---|
| CAN-1 | `canary/nan-031-01-mcp-response` | `context_status` without a topic returns an internal error (`mcp/tools.rs`, rustfmt and clippy clean) | scope `code=true`; `T1-GATE infra-smoke FAIL` with failed + error at least 1; `negative-proof ERROR` through its control; verdict red naming `infra-smoke` |
| CAN-2 | `canary/nan-031-02-install-layout` | `install-store.js` writes a second credstore-shaped directory (`bin/remote.json`) | `T1-GATE init-temp-home FAIL`; `negative-proof ERROR` through its control; verdict red naming `init-temp-home`. Other Node cells may be red |
| CAN-3 | `canary/nan-031-03-retired-form` | a retired command form appended to `CLAUDE.md` | scope job fails, every gate skipped, verdict `FAIL` and its own log prints `CLAUDE.md:102` |
| CAN-4 | `canary/nan-031-04-scope-crash` | `exit 1` at the top of `t1-scope.sh` | the guard step still runs; every gate skipped; verdict `FAIL` naming scope, not `SCOPE-SKIP` |
| CAN-5 | `canary/nan-031-05-hung-file` | `test/hook-client/zz-canary-hang.test.js`, `remote`, one `it()` that never ends | `TIMEOUT hook-client/zz-canary-hang.test.js after 180 s` on Linux and Windows; the other files run; the `node-hook-client` cells are red within minutes; verdict red |
| CAN-6 | `canary/nan-031-06-macos-unassigned` | `runs-on` of `macos-remote` is a label no runner has | T1 completes green and `just t1-evidence` exits 0 while the macOS job is queued; `just t1-macos-status` prints `pending`, exit 1. After a cancel: summary and record `missing`, reader exit 1 |

CAN-6 is run twice. Attempt 1 (base `1a61652f`) was cancelled early, because the first real run had already shown that `t1-macos.js` did not know the job result `abandoned`. Attempt 2 is cut from the tip with the fix (`86f67446`) and must also give the reason `cancelled before provisioning (unassigned or superseded)`.

### Observed

| ID | Run | Observed | Result |
|---|---|---|---|
| CAN-1 | T1 [51574595617](https://github.com/dug-21/unimatrix/actions/runs/51574595617) (`abd09fde`) | scope `code=true`; `T1-GATE infra-smoke FAIL tests failed=4 error=0`; `T1-GATE negative-proof ERROR a control did not PASS (rc=1)`; `T1-GATE t1-verdict FAIL results failing: infra-smoke,negative-proof`; the other 33 jobs green | as expected |
| CAN-2 | T1 [51574594942](https://github.com/dug-21/unimatrix/actions/runs/51574594942) (`b800bd34`) | `T1-GATE init-temp-home FAIL read-back ... found 2`; `negative-proof ERROR b control did not PASS (rc=1)`; `t1-verdict FAIL results failing: rust-test,init-temp-home,negative-proof,node-package` | as expected on the named gates. `node-package` (4 cells) is caused by the break. `rust-test` is **not**: see Unexpected results 3 |
| CAN-3 | T1 [51574596126](https://github.com/dug-21/unimatrix/actions/runs/51574596126) (`b380edcb`) | scope failed, 20 jobs skipped; the verdict's own log: `T1-GATE t1-verdict FAIL results scope failure; one-method-guard: CLAUDE.md:102` | as expected |
| CAN-4 | T1 [51574595681](https://github.com/dug-21/unimatrix/actions/runs/51574595681) (`4c128cc0`) | `T1-GATE one-method-guard PASS` in the failed scope job, so the guard step ran; 20 jobs skipped; `T1-GATE t1-verdict FAIL results scope failure` | as expected |
| CAN-5 | T1 [51574596057](https://github.com/dug-21/unimatrix/actions/runs/51574596057), macOS [51574597827](https://github.com/dug-21/unimatrix/actions/runs/51574597827) (`34b49f0f`) | `TIMEOUT hook-client/zz-canary-hang.test.js after 180 s` in all 8 `node-hook-client` cells (`hook-client\\` on Windows); 34 files ran on Linux and 31 on Windows, 1 failed; cells red after 3.4 to 4.2 min; verdict red. A macOS runner was assigned: the file was killed on all four Node versions, every version and every other suite still ran, legs took 249 to 253 s | as expected |
| CAN-6, attempt 2 | T1 [51579501571](https://github.com/dug-21/unimatrix/actions/runs/51579501571), macOS [51579501630](https://github.com/dug-21/unimatrix/actions/runs/51579501630) (`aab70740`, cut from `debe527e`, T1 [51575699350](https://github.com/dug-21/unimatrix/actions/runs/51575699350) green) | see the timeline below | as expected |

CAN-6 timeline, 2026-12-24 UTC:

| Time | Event |
|---|---|
| 11:54:16 | `macos-remote` queued, no runner ever assigned |
| 12:11:39 | `t1-verdict` completed, success |
| 12:11:48 | `just t1-evidence`: `PASS run=51579501571`, exit 0, macOS line `FAIL pending`; `macos-remote` still `queued` |
| 12:11:50 | `just t1-macos-status`: `FAIL pending`, exit 1; `macos-remote` still `queued` |
| 12:13:38 | cancelled by hand |
| 12:14:01 | summary and record written: `missing`, `cancelled before provisioning (unassigned or superseded)`; `just t1-macos-status` exit 1 |

CAN-6 attempt 1: T1 [51574596341](https://github.com/dug-21/unimatrix/actions/runs/51574596341) and macOS [51574596450](https://github.com/dug-21/unimatrix/actions/runs/51574596450), both cancelled by hand. The macOS runs of CAN-1, 2 and 3 were cancelled by hand to free runners.

### Unexpected results

1. **First feature run, T1 [51500059608](https://github.com/dug-21/unimatrix/actions/runs/51500059608) (`e35fdbbb`), red.** RN-11 failed in the four Windows `node-hook-client` cells. Test defect: it counted `~`, which is also in the Windows temp path `RUNNER~1`. Fixed in `1a61652f`.
2. **An unassigned macOS job reaches `needs` as `abandoned`, not `cancelled`** (macOS [51500059621](https://github.com/dug-21/unimatrix/actions/runs/51500059621)). The outcome was still `missing` and red, but the reason was `unexpected state`. Code defect, fixed in `86f67446` before the stand-in was built. A second unassigned job, [51575699295](https://github.com/dug-21/unimatrix/actions/runs/51575699295), then gave the right reason.
3. **`rust-test` red on CAN-2:** `reachability_requires_every_seed`, a test added by this feature, failed at random (181 of 3,000 local runs). It expected the second of two index points to be found, and about 6% of builds lose it. Test-only fix in `e3f264df`; 0 failures in 3,000 runs afterwards. Not quarantined, because the cause was fixed.

## Stand-in main

S is `canary/nan-031-main`: the feature tip plus one substitution commit.

| Step | Push | Expected |
|---|---|---|
| 0 | none | `git diff --name-only <tip> <S>` lists `change-base.sh`, `t1-runs.js`, `main-pin.test.js`, `t1.yml`, `t1-macos.yml` and nothing else; with the name replaced back each file equals the tip's byte for byte; `just ci-selftest` green on S |
| 1 | S, new branch | full run, base reason names a zero `before`, verdict `PASS`; `just t1-main-status` exit 0, `PASS`, names this run |
| 2 | `canary/nan-031-same` at S | full run, reason `empty diff` |
| 3 | `canary/nan-031-docs`: S + a doc, a protocol and a skill file | only `scope` and `t1-verdict` run; `T1-GATE t1-verdict SCOPE-SKIP` with base S and reason; `t1-gates.json` `outcome=scope-skip` |
| 3a | none | `just t1-evidence` exit 3, `SCOPE-SKIP`, `CI machinery unchanged` |
| 3b | none | macOS record `scope=non-code`, `outcome=missing`, `not required: non-code change`; `just t1-macos-status` exit 3 |
| 3c | draft PR to `main`, closed unmerged | `gh pr checks --required` exit 0, `t1 / t1-verdict` pass |
| 4 | `canary/nan-031-guard`: S + a retired form in `.claude/rules/rust-workspace.md` | no gate runs; verdict `FAIL` and its log prints `.claude/rules/rust-workspace.md:<line>` |
| 5 | docs-only commit to S | `SCOPE-SKIP`, base = step 1's SHA through `event.before`; `t1-main-status` exit 0, step 1's run, `newer_skipped=1`; `t1-evidence` exit 1 naming `just t1-main-status`; `CI machinery unknown` |
| 6 | A (breaks `rust-fmt`), then B and C (docs-only), three pushes to S | B and C are green skips that end before A; none is cancelled; A red at `rust-fmt`; `t1-main-status` exit 1 `failed`, names A; macOS runs of B and C uncancelled |
| 7 | delete every branch | `git ls-remote --heads origin 'canary/*'` empty |

### Observed

S = `29d7fb9f`, one commit on feature tip `ef8b15f3`. Readers ran in a checkout of the stand-in branches after fetching S; each printed `canary/nan-031-main` as the main branch.

| Step | Run | Observed | Result |
|---|---|---|---|
| 0 | local | see Byte check; `just ci-selftest` on S: 360 pass, 0 fail | as expected |
| 1 | T1 [51581241332](https://github.com/dug-21/unimatrix/actions/runs/51581241332) | full, 36 of 36 jobs green; `t1-scope code=true base=none reason=no before sha on canary/nan-031-main push`; `T1-GATE t1-main-status PASS run=51581241332 sha=29d7fb9f... newer_skipped=0`, exit 0 | as expected |
| 2 | T1 [51581740953](https://github.com/dug-21/unimatrix/actions/runs/51581740953) | `code=true base=29d7fb9f... reason=empty diff`; 36 of 36 jobs green | as expected |
| 3 | T1 [51581745814](https://github.com/dug-21/unimatrix/actions/runs/51581745814) (`9c6a7bf6`) | 2 jobs ran (`scope`, `t1-verdict`), 20 skipped; `T1-GATE t1-verdict SCOPE-SKIP base=29d7fb9f... reason=all 3 path(s) allowlisted`; `t1-gates.json` `outcome=scope-skip` | as expected |
| 3a | same | `CI machinery unchanged`; `T1-GATE t1-evidence SCOPE-SKIP run=51581745814 attempt=1 sha=9c6a7bf6... base=29d7fb9f... reason=all 3 path(s) allowlisted`; exit 3. Captured as `scope-skip-run.json` in `42c1ba05`: one JSON file, no test code changed | as expected |
| 3b | macOS [51581745856](https://github.com/dug-21/unimatrix/actions/runs/51581745856) | record `scope=non-code`, `outcome=missing`, `not required: non-code change`; `t1-macos-status SCOPE-SKIP outcome=missing not required: non-code change`, exit 3 | as expected |
| 3c | PR #1100 | draft, titled `CANARY nan-031: never merge`, base `main`; `gh pr checks 1100 --required`: `t1 / t1-verdict pass`, exit 0; closed, `mergedAt` null | as expected |
| 4 | T1 [51581750463](https://github.com/dug-21/unimatrix/actions/runs/51581750463) (`95942ef8`) | `code=false`; 20 jobs skipped, no gate ran; `T1-GATE t1-verdict FAIL results scope failure; one-method-guard: .claude/rules/rust-workspace.md:133` | as expected |
| 5 | T1 [51584546547](https://github.com/dug-21/unimatrix/actions/runs/51584546547) (`ba4c2aaf`) | `SCOPE-SKIP base=29d7fb9f...`, equal to `event.before`; `t1-main-status PASS run=51581241332 newer_skipped=1`, exit 0; `t1-evidence FAIL main-skip ... run: just t1-main-status`, exit 1; `CI machinery unknown, treat as changed: HEAD is already on canary/nan-031-main` | as expected |
| 6 | A, B, C below | while A ran: `t1-main-status FAIL running run=51584721866`, exit 1. After all three: `FAIL failed run=51584721866 sha=d1b545ee...`, passing over C and B, exit 1 | as expected |
| 7 | none | `git ls-remote --heads origin 'canary/*'` empty; local branches and worktrees removed | as expected |

Step 6, 2026-12-24 UTC:

| Push | T1 run | Start | End | Result | macOS run |
|---|---|---|---|---|---|
| A `d1b545ee` | [51584721866](https://github.com/dug-21/unimatrix/actions/runs/51584721866) | 12:26:26 | 12:34:35 | red, `rust-fmt FAIL` only; not cancelled | [51584721812](https://github.com/dug-21/unimatrix/actions/runs/51584721812), cancelled by hand at cleanup |
| B `e8ec7ae6` | [51584791110](https://github.com/dug-21/unimatrix/actions/runs/51584791110) | 12:26:52 | 12:28:12 | green `SCOPE-SKIP` | [51584790920](https://github.com/dug-21/unimatrix/actions/runs/51584790920), success |
| C `fa3d148e` | [51584821067](https://github.com/dug-21/unimatrix/actions/runs/51584821067) | 12:27:03 | 12:28:15 | green `SCOPE-SKIP` | [51584821121](https://github.com/dug-21/unimatrix/actions/runs/51584821121), success |

B and C ended more than 6 min before A.

### Byte check

```
tip ef8b15f3afd18a08de7da392c43714515333a5ec
S 29d7fb9f169027e9ac38b8a01dd7610eced20333
.github/workflows/t1-macos.yml
.github/workflows/t1.yml
scripts/ci/change-base.sh
scripts/ci/t1-runs.js
scripts/ci/test/main-pin.test.js
identical after replacing the name back: .github/workflows/t1-macos.yml
identical after replacing the name back: .github/workflows/t1.yml
identical after replacing the name back: scripts/ci/change-base.sh
identical after replacing the name back: scripts/ci/t1-runs.js
identical after replacing the name back: scripts/ci/test/main-pin.test.js
```

### Freshness (DD-9)

`git diff --name-only ef8b15f3 42c1ba05 -- scripts/ci .github justfile` lists only `scripts/ci/test/fixtures/scope-skip-run.json`, the allowed exception. No stand-in step was repeated. Later changes are files under `product/features/nan-031/` and, for D-051, `crates/unimatrix-server/tests/pipeline_seed_rate.rs` and `packages/unimatrix/test/fixtures/test-counts.json`. None is on the DD-9 list.

CAN-1 to CAN-5 ran on `1a61652f`, before the `t1-macos.js` fix `86f67446`. That script is read only by the macOS workflow and the macOS readers, so only CAN-6 was repeated. CAN-5's macOS result (`failed`, row 6) uses a row the fix did not change. The later changes to `crates/unimatrix-server/tests/` and `product/` are outside the DD-9 list.

The substitution commit is not an ancestor of the feature HEAD, and all four places say `main`.
