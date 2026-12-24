# nan-031 Architecture — T1 scope gate

Inputs: `SCOPE.md`, `DECISIONS.md` (binding), `SCOPE-RISK-ASSESSMENT.md`. ADRs live in Unimatrix; see `ADR-INDEX.md`. An ADR number without a feature is a nan-031 ADR. "Bn" is SCOPE Background section n.

## 1. System Overview

T1 keeps its shape (nan-025): one required check, `t1 / t1-verdict`, over jobs whose steps call `just` recipes. This feature adds a first job that decides whether the gates run, moves macOS out of the run, and adds the readers that keep a green skip from being mistaken for a pass.

```
 push / dispatch            fork pull_request              push / dispatch / fork PR
      |                           |                                  |
   t1.yml                     t1-pr.yml                        t1-macos.yml  (not required)
      \                         /                                    |
          t1-jobs.yml (reusable)                                   scope
                 |                                                   |  code == 'true'
   scope: t1-scope, one-method-guard                       macos-remote (1 arm64 job)
                 |  code == 'true'                                   |  always()
   build -> consumers | Rust | static | Node (Linux, Windows)  macos-status -> summary + record
                 |  always()
            t1-verdict -> t1-gates.json + summary

 Readers:  just t1-evidence (HEAD)   just t1-main-status (main)   just t1-macos-status (macOS)
```

## 2. macOS isolation (SR-03, SR-04, SR-19) — ADR-001 #6094

**Choice: a separate workflow.** A queued job keeps its whole run in progress, whatever its mode. Isolation therefore has to be at run level.

| Option | Verdict waits? | Evidence waits? | Outcome |
|---|---|---|---|
| Same run, report-only | no | **yes**, 25-35 min | rejected (D-015) |
| Same run, evidence ignores the job | no | the run's own `conclusion` stays unset, so evidence would have to stop requiring it | rejected |
| **Own workflow** | no | no; evidence reads `t1.yml` runs only | chosen |

`macos-remote`, `runs-on: macos-latest`, `timeout-minutes: 30`. For Node 18, 20, 22, 24 in order, two steps per version:

| Step | Contents | Step limit | Times | Total |
|---|---|---|---|---|
| checkout | | 1 min | 1 | 1 |
| `t1-provision` | that Node version | 1 min | 4 | 4 |
| `just t1-macos-leg <node>` | `node-hook-client`, `node-package`, and on 20 and 24 `e2e-cert` + `node-wiring-e2e` | 5 min | 4 | 20 |
| `just e2e-cert`, `just latency-report` | Node 22 only, after its leg | 3 min | 1 | 3 |
| **All limits added** | | | | **28 of 30** |

- **Every version can hang and every version is still attempted (FR-29).** The step limits add up to less than the job limit.
- **The leg stops itself first.** `t1-macos-leg.sh` sets `T1_DEADLINE_EPOCH_MS` to 270 s ahead. At that time the Node runner kills the files still running, names them, lists the files it never started, and fails. The 5 min step limit is only a backstop.
- **A hang can cost the rest of its own version, never another one.** Suites that did not start are reported as not run.
- The leg runs its suites in order, continues after a failure, and writes each suite's outcome as soon as it is known. It exits 2 if `node --version` is not the requested major version.
- Each leg step runs `if: !cancelled()` and only if that version's provision step succeeded.
- **Margin:** adding the slowest arm64 job seen for each suite gives about 210 s (51 + 123 + 36), against 270 s. A false stop would only turn this non-gating job red.
- **Job limit slack:** 2 min, for runner set-up and post steps. Set-up took 0-3 s in 28 of 29 macOS jobs and 68 s in one. Because legs stop at 270 s, four hung versions use 26 min plus set-up.
- **The 3 min for latency is two steps:** `e2e-cert` 1 min, `latency-report` 2 min (observed: 29 s on arm64, 67 s on Intel).
- **`latency.json` is not uploaded on macOS.** T1 uploads it today; a bounded upload step would take the total to 29 min and leave 1 min of slack, less than the 68 s set-up seen once. The result table still goes to the step log and the run summary, which `benchmark-wiring.js` writes itself. No reader of the artifact was found in the repository. Linux and Windows keep the upload.
- **D-006 is not affected.** Its 15 min is for T1. This workflow is outside T1 and nothing waits for it (D-015).
- `macos-status` runs on ubuntu with `if: always()`. It writes the summary and the record.

**Outcome table** (`scripts/ci/t1-macos.js`, pure function `macosOutcome`). Rows are checked top to bottom and **the first match wins**:

| # | Scope | `macos-remote` | Outcome | Reporter job | `just t1-macos-status` |
|---|---|---|---|---|---|
| 1 | no run, or run finished with no record | — | **missing** | — | 1 `missing` |
| 2 | run still going | — | — | — | 1 `pending` |
| 3 | scope failed or unknown | any | **missing** | red | 1 `missing` |
| 4 | non-code | skipped | **missing**, detail "not required: non-code change" | green | 3 SCOPE-SKIP, `outcome=missing` |
| 5 | code | job cancelled, unassigned or skipped, whatever its legs say | **missing**, any failed legs listed | red | 1 `missing` |
| 6 | code | job finished, at least one leg failed | failed, failed and empty legs listed | red | 1 `failed` |
| 7 | code | job finished, no leg failed, at least one leg empty or skipped | **missing**, empty legs listed | red | 1 `missing` |
| 8 | code | job success, every leg success | passed | green | 0 |
| 9 | anything else | | **missing** | red | 1 `missing` |

- **Cancelled beats failed (row 5 before 6).** AC-22 requires a cancelled job to read as missing. A leg that failed before the cancel is still named in the summary and in the record's `legs`.
- **Failed beats empty (row 6 before 7).** In a job that ran to its end, a real failure is not hidden by a leg that did not run.

The non-code row follows D-016 literally: a skipped job is reported as missing. The record also carries the scope, so nan-029 can leave those runs out of its rate. Wording decided in D-028.

**Record** (`t1-macos-status.json`, artifact `t1-macos-status`, 90 days): `{version, macos_run_id, attempt, sha, event, ref, finished_at, scope, outcome, reason, legs:[{node, suite, outcome}]}`. Values: `scope` is `code`, `non-code` or `unknown`; `outcome` is `passed`, `failed` or `missing`; a leg is `success`, `failure` or `not-run`. The T1 run ID is not available inside this workflow; join on `sha` and `event`.

- **`sha` is the head commit**, also on a fork PR, where `GITHUB_SHA` is GitHub's merge commit. Run lists and `just t1-macos-status` look runs up by head commit. Join it to the T1 run's head SHA, not to `sha` in `t1-gates.json`, which on a fork PR is the merge commit.
- **Limit: the record cannot tell an unassigned job from a superseded one (R-22).** `reason` separates only "cancelled before provisioning" from "cancelled after start", and the reporter makes no API calls. `needs` itself may differ: it gave `abandoned` for the one job seen that no runner took (run 51500059621; the jobs API said `cancelled`), and `cancelled` for three queued jobs whose run was cancelled. That is too little evidence to rely on, so row 5 treats `cancelled`, `abandoned` and `skipped` alike (#6114). nan-029 can separate them from the run list: count a cancelled job as superseded if another `t1-macos` run with the same `ref` was created after this run and before its `finished_at`. Runs on `main` are never superseded, because they are grouped by SHA. State this limit and rule in the #1068 post.

**Reading the right run.** A same-repo PR event also creates a `t1-macos` run whose jobs are all skipped. The reader keeps only `push` and `workflow_dispatch` runs, or `pull_request` runs when `T1_EVIDENCE_FORK=1`.

## 3. Component Breakdown

| # | Component | Files | Responsibility | Tier |
|---|---|---|---|---|
| C1 | Scope classifier | `scripts/ci/{change-base.sh,t1-scope.sh,noncode-paths.txt}`; `negative-proof-scope.sh` | Base, classification, outputs | hard |
| C2 | Workflow graph | `.github/workflows/{t1,t1-pr,t1-jobs}.yml`, `t1-registry.json`, `justfile` | `scope` job, conditions, timeouts, SHA grouping | hard |
| C3 | Verdict and contract | `t1-verdict.js`, `gate-lib.{js,sh}`, `one-method-guard.js` (output only) | Closed table, manifest v2, SCOPE-SKIP marker | hard |
| C4 | Run readers | `t1-runs.js` (shared), `t1-evidence.js`, `t1-main-status.js`, `t1-range.sh`, `ci-machinery.sh` | Evidence on HEAD; state of `main` | hard |
| C5 | macOS workflow | `.github/workflows/t1-macos.yml`, `scripts/ci/{t1-macos.js,t1-macos-leg.sh}` | Section 2 | hard |
| C6 | Provisioning | `t1-provision/action.yml`, `scripts/ci/noncode-prune.sh` | install-action pin, prune, cache output | hard |
| C7 | Platform declaration | `packages/unimatrix/lib/platform-modes.js` and its callers | One platform-to-mode map | hard |
| C8 | Suite modes and runner | `test/run-hook-client.js`, `test/helpers/{suite-modes,linux-local}.js`, mode line in 97 test files | Selection, audit, per-file timeout | hard |
| C9 | UDS test clock | `test/helpers/uds-clock.js` and the suites that use it | AC-16 | routine |
| C10 | `pipeline_e2e` setup | `crates/unimatrix-server/tests/pipeline_*` | AC-17, the loss-rate check and the file split | routine |
| C11 | `state.test.js` carry-in | commit `0f96ff57`, test hunk only | AC-14 | routine |

**Order (SR-09).** C2, C3, `t1-registry.json` and the evidence fixture have one owner.
1. C6 without the prune (install-action pin first, then the cache output), C11, C9, C10, C7: independent.
2. `t1-runs.js` (C4) as a pure move of `select` and `classifyJobs` plus `T1_MAIN`, because the C1 fixtures, C3 and C5 read it. Then C1, then the C6 prune (needs `change-base.sh` and `noncode-paths.txt`) and C8 (needs C7).
3. C2 + C3 + C5 as one change, so workflow `needs` and the registry never disagree. The test that pins the four `main` places lands here, when all four exist.
4. The rest of C4, including `runKind` and `t1-main-status`. It ships in the same PR as the gate (SR-21).
5. Push, capture the full-run fixture from the real run, commit it, push again.

Do not push between steps 2 and 3. Until step 3 moves `one-method-guard` to the scope job, it runs in `ci-selftest`, where the prune would already have deleted files it reads, and it exits 2.

## 4. Scope classification — ADR-002 #6101

`change_base <event> <ref> <before>` sets `CB_KIND` (`base`, `none`, `unresolved`), `CB_BASE` and `CB_REASON`. It decides no policy.

| Condition | `t1-scope` | `negative-proof-scope` |
|---|---|---|
| `workflow_dispatch` | code | merge-base diff; on `main` this is a no-op (unchanged) |
| No `origin/main`, no merge-base, git error | code | run |
| `main` push, `before` zero or missing | code | run |
| `main` push, `before` not an ancestor of HEAD | code | run (**changed**: was diffed; D-030, confirmed in D-043) |
| Empty diff | code | no-op (unchanged) |
| A path under `scripts/ci/**`, `.github/**` or `justfile` changed | code, **before the allowlist is read** | its own path list |
| Pattern file unreadable or empty | code | run |
| Allowlist has an invalid line | code, line number logged | — |
| Every path allowlisted | non-code | — |

- Matching is `git diff --name-only --no-renames -z <base> HEAD -- . ':(exclude,glob)<line>'…`. Any path left over is code. One engine and one semantic: `*` does not cross `/`.
- **The allowlist cannot exempt its own PR (DD-2).** Changes to the classifier, the allowlist, the workflows or the `justfile` are always code. That PR therefore runs the full graph, with the new list applied to the prune.
- **A green run does not prove a new allowlist line safe (DD-6).** A gate that needs a pruned file by name fails. Test suites are discovered, so pruned tests can disappear while the gate stays green; Cargo passes when a `tests/` directory is missing. Two controls use one list, `CODE_ROOTS` in `change-base.sh`: `crates/`, `packages/`, `patches/`, `scripts/`, `.github/`, `.cargo/`, `product/test/`.
  - **`noncode-prune.sh` checks before it deletes.** If the allowlist matches any tracked file under a code root, it deletes nothing, names the files and exits 2, so every job that prunes fails.
  - `ci-selftest` makes the same comparison on the real allowlist (risk strategy R-04, scenario 4), so `just ci-pr` catches it locally. Alone it is not enough: a line such as `scripts/ci/test/**` would prune the test itself.
  - Today 0 of the 13,153 allowlisted files are under a code root; adding `scripts/ci/test/**` matches 11.
  - **Limit:** a discovered test outside these roots, under an allowlisted path, could still vanish unseen. A new top-level code directory must be added to `CODE_ROOTS`.
- **Remaining limit:** a PR that rewrites the classifier script or the workflow can still make itself green. No in-repo check can stop that; the human accepted this (D-033). The merge decision is the control, informed by the `CI machinery` line (section 5).
- The allowlist is the B1 list, unchanged. `product/research/**` includes executable harnesses. They are outside the cargo workspace and outside T1 (SR-07).
- **Allowlist file format (DD-5).** One parser, `read_noncode_patterns` in `change-base.sh`, serves the classifier, the prune and `t1-range.sh`:
  - A trailing CR and surrounding whitespace are stripped. Blank lines and lines starting with `#` are skipped. There are no trailing comments.
  - Only three forms are valid: `<dir>/**`, `<dir>/*.md` and an exact path ending in `.md`. `<dir>` is one or more literal segments of `A-Z a-z 0-9 . _ -`, never `.` or `..`.
  - Any other line makes the **whole file** invalid, which means code. That covers `*`, `**`, `.`, `/`, `**/*.md`, pathspec magic (`:`), and bare directories.
  - Bare directories matter: in a test repository, `crates`, `crates/`, `.`, `**` and an empty pattern each excluded a changed `crates/a.rs`, all with exit 0. All 22 B1 lines pass the rule.
- Outputs: `code`, `base`, `reason`. File names go to the log only, escaped, never into an output.
- **Escaping a name takes two steps.** `gh_escape` and `ghEscape` only break `::`; a newline or an ANSI code passes through, so a file name could forge a marker line. Names are therefore printed only through `esc_path` (bash) or `escName` (JS), which first turn control characters into visible text and then apply `gh_escape`. This includes the hits that `one-method-guard` prints. `gh_escape` itself is unchanged, so existing gates print what they print today.
- Env in CI: `T1_EVENT`, `T1_REF`, `T1_BEFORE`. There is no base argument or variable for a caller to set. With no event, a local run is treated as a branch.
- Local uncommitted changes are not classified; the script says so.
- `just ci-pr` prints the classification as a row and states that it runs every gate regardless. Its exit codes stay 0/1/2.

**Guard.** `one-method-guard` moves from `ci-selftest` to the scope job, `if: always()`, so it also runs when classification crashes. It writes up to 5 `file:line` hits to a sanitised one-line `guard` output, and the verdict prints them (E3).

**On a code change with a violation, no gate runs (accepted, D-031).** This keeps one rule: a scope job that did not succeed is red. The author sees the fault in under a minute, and `just ci-pr` catches it locally.

**Allowlist decay (SR-06) — ADR-003 #6117.** Every gate job deletes the allowlisted files before running, so a gate that starts needing one by name fails in its own PR. Files found by discovery can vanish without a failure (DD-6, above). Tested on a copy of `61b81ff9` with 13,153 files pruned: identical pass counts for `ci-selftest`, `node-hook-client`, `node-package`, `node-wiring-e2e`, and `inference-sites`, `toolchain-guard`, `node-audit-suites` and `node-test-count` passed. The Rust and infra-001 gates were checked by path search only; the first real run settles them.

## 5. Verdict and evidence — nan-025 ADR-010 #6078, nan-025 ADR-014 #6113

The verdict is a closed table: two green rows, everything else red.

| `scope` result | `code` | Gates | `t1-verdict` | Marker |
|---|---|---|---|---|
| success | `true` | all success | green | PASS |
| success | `false` | all skipped | green | SCOPE-SKIP |
| any other combination | | | **red** | FAIL, cause named |
| `needs` keys differ from the registry | | | **red** (exit 2) | ERROR |

**`latency` is report-only, not a gate (DD-3).** "Gates" in this table means registry modes `gating` and `warn`.

| `latency` | Code change | Non-code change |
|---|---|---|
| Runs? | yes; needs `scope` like every other job | no |
| In the verdict's `needs`? | no | no |
| If it fails | verdict and evidence unaffected | — |
| If it ran anyway | — | verdict cannot see it; `t1-evidence` exits 1 and `t1-main-status` reports `incomplete` |

`just t1-evidence` on HEAD:

| Run on HEAD | Local `t1-scope` | Result |
|---|---|---|
| Full, all green, manifest agrees | not consulted | 0 PASS |
| Full, all green, manifest malformed or contradicting the jobs | not consulted | 1 FAIL |
| Full or skipped, all green, manifest cannot be downloaded | — | 2 ERROR |
| Full, anything else; running; none | — | 1 FAIL |
| Proven scope-skip | non-code, same base | **3 SCOPE-SKIP** |
| Proven scope-skip | code | 1 FAIL, deciding paths |
| Proven scope-skip | different base | 1 FAIL, both bases, `git fetch origin main` |
| Scope-skipped `main` push | — | 1 FAIL, use `just t1-main-status` |

- "Proven" means the job list and `t1-gates.json` agree.
- **A full green run needs the same agreement (D-049).** The manifest must be version 2, carry the run's `run_id`, say `outcome` `full` and `code` `true` with a successful scope, and pass the SHA check below. This only makes evidence stricter: a manifest never turns a failing job list green, and job blockers are reported first.
- **If the manifest is missing or expired** (artifacts are kept 90 days), the run can no longer be cited. After a `gh` error, run the command again; otherwise dispatch T1 on the branch.
- On a fork PR, CI's base matches the local one only when the branch is up to date with `main`. If it is not, evidence fails with the mismatch message.
- **SHA check on the manifest (D-047).** For a full run and for a scope-skip, `t1-evidence` also requires `sha` in `t1-gates.json` to equal HEAD, except when the selected run's `event`, as GitHub reports it, is `pull_request`. There `sha` is the merge commit and can never equal HEAD. The exception must follow the run's event, not `T1_EVIDENCE_FORK`.
- **The exception does not weaken evidence.** For a scope-skip, every condition of nan-025 ADR-014 (#6113) still applies: GitHub lists the run under HEAD's SHA, the manifest's `run_id` is that run, HEAD classifies as non-code locally, and both bases are equal. Equal bases mean HEAD already contains the `main` commit that was merged in, so the merge commit has the same tree as HEAD (checked in a test repository; the trees differ when the branch is behind, and then the bases differ too). On a fork run `t1-evidence` also requires `event` in the manifest to be `pull_request` and `sha` to be 40 hex digits. A full fork run tests the merge commit, as before this feature.
- Artifact uploads for `t1-gates` and `t1-macos-status` set `overwrite: true`, so a re-run replaces them.

### CI machinery line (D-033)

A PR can edit the checks that judge it. `t1-evidence` therefore says, on every run, whether it did.

| State | Line, printed right after HEAD is resolved | When |
|---|---|---|
| `changed` | `CI machinery changed (<n> files): <names>` | the diff from the merge-base with `origin/main` to HEAD touches `.github/**`, `scripts/ci/**` or `justfile` |
| `unchanged` | `CI machinery unchanged` | that diff touches none of them |
| `unknown` | `CI machinery unknown, treat as changed: <reason>` | git error, no `origin/main`, or HEAD already on `main` |

- Exactly one line, before any run lookup, so pass, fail and scope-skip all show it. The PASS marker also carries `ci_machinery=<state>`. **The exit code never depends on it.**
- Additions, deletions and both sides of a rename count. Names are escaped (`escName`, section 4) and capped at 20, with the total always shown.
- One path list: `ALWAYS_CODE` in `change-base.sh`, the same list the classifier uses (section 4).
- **The line is not proof on its own**, because the PR can edit `t1-evidence.js`. The merge recommendation repeats the check with a plain `git diff` that runs no code from the PR, and treats a missing line as changed.

**Test seam.** `scripts/ci/ci-machinery.sh` prints NUL-separated `state`, `base`, `reason`, then file names. `machineryLine({state, reason, files})` in `t1-evidence.js` is pure.
- Script, in real git fixture repositories: one change under each path; a deletion; a rename out of `scripts/ci/`; a near miss (`scripts/other.sh`, `docs/justfile`); no `origin/main`; HEAD on `main`.
- Function: each state; 21 files; a file name containing a newline and `T1-GATE`, which must not forge a marker.
- Whole command, with a stub `gh`: the line appears when there is no run on HEAD (exit 1), and the exit code is the same with and without a machinery change.

### Consumers of the exit contract (SR-12)

| Consumer | Today | With exit 3 |
|---|---|---|
| `gate-lib.js`, `gate-lib.sh` | define 0/1/2 | add SCOPE-SKIP to the JS library only; no bash gate uses it |
| `ci-pr.sh` | maps unknown codes to 1 | unchanged; calls no reader |
| `negative-proof.sh`, workflow steps | never call a reader | unaffected |
| `t1-verdict` job | exit code is the check | exits 0 on SCOPE-SKIP |
| `.claude/skills/uni-zero-delivery/SKILL.md:38,50` | "CI is green across the full matrix (`gh pr checks`). No skipped required jobs." | **edit**: a red or queued macOS check would hold up the merge recommendation |
| `.claude/agents/uni/uni-validator.md:153,180` | "every gating cell success incl. macOS/Windows"; "PASS on HEAD" | **edit**: macOS cells leave T1, so 153 could never be met |
| `.claude/agents/uni/uni-tester.md:116,342` | "run ID cited" | edit |
| `.claude/protocols/uni/uni-delivery-protocol.md:367,372,397` | "both must pass" | edit |
| `.claude/protocols/uni/uni-bugfix-protocol.md:311,324,347,360` | "PASS on HEAD" | edit |
| `product/test/infra-001/USAGE-PROTOCOL.md:158,322` | "green T1 run" | edit |
| `.claude/skills/uni-zero-bugfix/SKILL.md:31` | reuses section 4 and the report format of `uni-zero-delivery` | no edit; inherits both changes |
| `uni-validator.md:151`, `uni-bugfix-protocol.md:349` | wait for "T1 complete" | no change: T1 no longer contains macOS |
| `uni-validator.md:152`, `CLAUDE.md:62` | `ci-pr` does not cover macOS/Windows; names the command | no change needed |

Found by searching all tracked files outside `product/features`, `product/research` and `docs/research` for the T1 commands and for `gh pr checks`. The copies in `protocols/` and `packages/unimatrix/` contain neither.

**The edits must land in the same change as the code (FR-21).** Without them, exit 3 is read as "not PASS", which is safe. The two macOS lines are not safe to leave: they would let a runner shortage block delivery, which D-015 rules out.

### Protocol text (H9: approved in D-032, D-033 and D-042)

This section holds the complete text for the six files. Quoted text is exact.

**Shared rule.** Added once to each file as a paragraph that starts "**Shared rule (T1 evidence):**". The last sentence was added for D-033.

> `just t1-evidence` exit 0 is the pass. Exit 3 (SCOPE-SKIP) is accepted only when the change under review has no code; cite the marker line. For any code change, exit 3 is a blocker. macOS is not part of T1. Report the `just t1-macos-status` line as it is: `missing`, `pending` or `failed` never blocks and is never written as passed. Do not wait for it. Copy the `CI machinery` line into your report.

Where the paragraph goes:

| File | Place |
|---|---|
| `uni-zero-delivery/SKILL.md` | section 4, before the checklist |
| `uni-validator.md` | in "CI evidence (Gate 3c, the only CI method)", after line 153 |
| `uni-tester.md` | after step 3 of the Stage 3c list (line 116) |
| `uni-delivery-protocol.md` | in the Gate 3c prompt, after line 397 |
| `uni-bugfix-protocol.md` | in the validator prompt, after line 360 |
| `USAGE-PROTOCOL.md` | after line 158 |

**Line replacements.** Each entry replaces the whole line (or the quoted part of it):

| Line | New text |
|---|---|
| `uni-zero-delivery/SKILL.md:38` | "- [ ] T1 is green: `gh pr checks --required` passes and `just t1-evidence` on HEAD passes under the shared rule. Other checks, `t1-macos` included, are reported, not waited for." |
| `uni-zero-delivery/SKILL.md:50` | "CI:        {t1-evidence marker line} · macOS (non-blocking): {passed, failed, missing or pending}" |
| `uni-validator.md:153` | "- `just t1-evidence` → attach output (run ID, attempt, every cell; verdict success on `headSha` = HEAD; every gating cell in the T1 registry success (Linux and Windows)). No run on HEAD, SHA mismatch, missing cell, or non-success gating cell = FAIL (blocker). A macOS result is never a missing cell." |
| `uni-validator.md:180` | "4. **Gate 3c CI evidence** — `just t1-evidence` passes on HEAD under the shared rule (run ID cited; needs `gh` auth)." |
| `uni-tester.md:116` | last sentence: "After push, `just t1-evidence` on HEAD; cite the run ID and the `just t1-macos-status` line" |
| `uni-tester.md:342` | "- [ ] `just t1-evidence` run ID and the `just t1-macos-status` line cited" |
| `uni-delivery-protocol.md:367` | "T1 completes on HEAD, run `just t1-evidence` and cite the run ID and the `just t1-macos-status` line." |
| `uni-delivery-protocol.md:372` | "- `just t1-evidence` passes on HEAD under the shared rule (run ID cited)" |
| `uni-delivery-protocol.md:397` | "- Run `just ci-pr` and `just t1-evidence` on HEAD; both must pass, `t1-evidence` under the shared rule (blockers: no run, SHA mismatch, missing cell, non-success gating cell, `gh` unauthenticated)" |
| `uni-bugfix-protocol.md:311` | "4. Wait for T1 on HEAD, then `just t1-evidence` and post the run ID and the `just t1-macos-status` line" |
| `uni-bugfix-protocol.md:324` | "Return: `just ci-pr` table, `t1-evidence` run ID and the `just t1-macos-status` line, any failures," |
| `uni-bugfix-protocol.md:347` | "(its GH Issue comment). Run only `just ci-pr`, `just t1-evidence` and `just t1-macos-status` (FR-58/D-019);" |
| `uni-bugfix-protocol.md:360` | "- `just t1-evidence` passes on HEAD under the shared rule (run ID cited)" |
| `USAGE-PROTOCOL.md:158` | "must cite a green T1 run on HEAD before Gate 3c" becomes "must pass on HEAD under the shared rule before Gate 3c" |
| `USAGE-PROTOCOL.md:322` | "1. Verify `just ci-pr` (incl. `infra-smoke`) passed and `just t1-evidence` passes on HEAD under the shared rule (minimum gate)." |

The human approved these full lines as written (D-042). That includes `uni-bugfix-protocol.md:347`, which lets the validator run `just t1-macos-status`, the command whose line it must cite.

**New lines for the CI machinery (D-033).** Both go in `uni-zero-delivery/SKILL.md`:

| Line | Text |
|---|---|
| `uni-zero-delivery/SKILL.md`, new item after line 38 | "- [ ] CI machinery: run `git fetch origin main && git diff --no-renames --name-only origin/main...HEAD -- .github scripts/ci justfile` and compare it with the `t1-evidence` line. If any file is listed, or the line is missing or `unknown`, call it out in the recommendation." |
| `uni-zero-delivery/SKILL.md`, new line after line 50 | "CI machinery: {unchanged, or CHANGED: files, and what the change does to the checks. This PR can alter its own gates.}" |

The merge checklist's AC line (`SKILL.md:42`), `uni-validator.md:149` and `uni-tester.md:158` are not edited (D-040). The new checklist item is what verifies the merge-recommendation part of AC-23, when the recommendation is written (D-041).

- `gh pr checks --required` covers `t1 / t1-verdict` only, the one required check. A docs-only PR passes it although its gates were skipped.
- A macOS `failed` is a real test failure. It does not block (D-015), but the human sees it in the merge recommendation.

## 6. Is `main` green? (E9, SR-18, SR-21) — ADR-006 #6112

**The command is `just t1-main-status`.** It answers from the newest run on `main` that is not a proven scope-skip.

"Proven" has the section 5 meaning: the job list **and** `t1-gates.json` agree. A run whose jobs look skipped but whose manifest is malformed or contradicts them is not passed over; it is the answer, `FAIL incomplete`. If the manifest cannot be downloaded (missing, expired or a `gh` error), the command exits 2. The manifest of a full run is not read here.

| That run | Exit | Marker |
|---|---|---|
| completed, success, every gating and warn job ran, and no row below applies | 0 | `PASS run= sha= newer_skipped=` |
| running or queued | 1 | `FAIL running` |
| cancelled | 1 | `FAIL cancelled` |
| failed or timed out | 1 | `FAIL failed` |
| none in the window | 1 | `FAIL none` |
| green, but not every gating and warn job ran (neither full nor a proven skip) | 1 | `FAIL incomplete` |
| the tip of `main` has no run | 1 | `FAIL no-run-on-tip` |
| success, but code changed between its SHA and the tip | 1 | `FAIL untested-code`, commits and paths named |
| its SHA is not an ancestor of the tip | 1 | `FAIL not-ancestor` |

**A green run counts only if nothing untested follows it (DD-1).** A code push can lack a run (`[skip ci]`, or GitHub never created one). A later docs push then classifies from that commit and skips, so checking the tip alone would report green.
- The command fetches `origin/main` and compares the selected run's SHA with the tip, using the classifier's rules (`t1-range.sh <from> <to>`) and the tip's own allowlist. Any code path in between means not green.
- An empty comparison is fine here, unlike in `t1-scope`: the tip then has exactly the tested content.
- A failed fetch exits 2, never green.
- `t1-range.sh` takes explicit SHAs. It has no `just` recipe and no workflow calls it, so it is not a base override for the gate (FR-10).
- **To recover:** dispatch T1 on `main`.

GitHub's badge still shows a docs-only green. The verdict summary on a scope-skipped `main` push says so and names this command. `main` runs are grouped by SHA, so none displaces another (nan-025 ADR-003 #6080).

## 7. Platform modes — ADR-004 #6071, ADR-005 #6072

**Client callers changed to `supportsMode(platform, "local")`:** `bin/unimatrix.js:272`, `lib/init.js:522`, `lib/project-state.js:125`, `lib/hook-route.js:42,48`, `lib/resolve-runtime.js:165`, `lib/install-store.js:102`, `lib/wire.js:165`. Refusal text is unchanged.

**Kept literal:** `lib/shim-entry.js:102,143,145`. It is copied to `~/.unimatrix/bin` and may load only Node builtins before trust passes. A test compares it with the declaration for each platform.

**Unknown platforms.** `supportsMode` returns false for `local` and true for `remote`, as the client behaves today: its checks refuse only local mode off Linux (FR-25).

**Audit** (`--set audit`): undeclared, duplicate, invalid or contradicted mode, or a stale exception, fails and names the file. Expected exception entries:

| `remote` file | Local primitive | Reason |
|---|---|---|
| `index.test.js`, `index-decoration.test.js` | `transport-uds` | loaded, no socket opened |
| `c14-claude`, `c14-codex` | UDS ingress | local cases carry `linuxLocal` |
| `codex-detect`, `init-preflight`, `mcp-stdio-spawn` | `fake-package` | cases guarded by `supported` |
| `bridge-headless-root` | `net` | TCP listener |

**Hooks need the guard too.** `c14-claude.test.js:47` and `c14-codex.test.js:88` open a UDS in a `before` that runs on every OS, although the cases that use it carry `linuxLocal`. `requireLocalMode` would make that hook throw on macOS and fail the suite, in codex including its cloud cases. C8 creates the UDS ingress there only when `linuxLocal.skip` is unset. The codex HTTP ingress is still created, so no case is lost.

**Expected `local` files (11):** `transport-uds`, `parity-uds-framing`, `parity-uds-sync-stdout`, four `parity-layer2*`, `wiring-e2e-local`, `pkg-binary-copy`, `compat-matrix`, `headless-smoke`.

**Coverage change off Linux (SR-14).** Counts are static `it()`/`test()` sites.

| Suite | Cases | macOS | Windows | Why the loss is acceptable |
|---|---|---|---|---|
| `transport-uds` | 42 (33 before this feature, 9 added by C9) | the 33 are lost; the 9 never ran there | already skipped | UDS is not used there |
| `parity-uds-framing` | 10 | lost | lost | UDS wire format only |
| `parity-uds-sync-stdout` | 5 | lost | lost | UDS response mapping. The shared stdout writer stays covered by `transform.test.js` on every OS |
| the other 8 | — | no change | no change | already skipped or not scheduled there |

Delivery confirms this from executed-file lists.

## 8. Reliability

**Timeouts — ADR-007 #6086.** The Node runner kills any file after 180 s, or at `T1_DEADLINE_EPOCH_MS` if that is set and comes first, and names it. It also fails and names a file with no static `it()` or `test()` call (`count()` in `check-test-count.js`): `node --test` reports an empty file as passed (seen on Node 18.20.8; R-13 scenario 2). All 97 files have at least one today. nextest already stops a test after 5 min and pytest after 60 s.

| Job | Longest observed | `timeout-minutes` |
|---|---|---|
| scope, t1-verdict, rust-fmt, contract, static jobs, node-audit | 25 s | 5 |
| build | 391 s (cold) | 15 |
| rust-clippy | 96 s (warm; cold not measured) | 15 |
| rust-test | 382 s | 20 |
| deny | 31 s | 10 |
| infra-smoke | 303 s | 12 |
| init-temp-home, node-wiring-local, parity-layer2 | 30 s | 8 |
| negative-proof | 571 s | 20 |
| Node matrix jobs, latency | 75 s on Linux and Windows | 8 |
| macos-remote | 8.3-9.4 min total of today's gating jobs | 30 (section 2) |
| macos-status | not measured | 5 |

**UDS clock and vector seeds — ADR-009 #6115.** The 40 ms race also affects clients that tests spawn, not only `transport-uds.test.js`. `uds-clock.js` must also be applied through the child environment in `c14-verifier.js` (`makeUdsIngress` legs), `pkg-binary-copy`, `wiring-e2e-local` and `parity-layer2-uds`.

**Which fixtures may be rebuilt.** Setup checks that every expected seed is reachable. What happens on a loss depends on the fixture:

| Fixture | Tests that need a hit | Total builds allowed | Loss-rate check |
|---|---|---|---|
| 4 points (A, B, X, Y) | `excludes_deprecated_only_neighbor`, `supersession_false_positive_guard`, and both `_control` tests | 5 (first + 4 rebuilds) | yes |
| 3 points | `retains_terminal_active_head` | 5 (first + 4 rebuilds) | yes |
| 3 points | `superseded_but_active_is_retained` | 5 (first + 4 rebuilds) | yes |
| 2 points, seed inserted first | `all_seeds_deprecated_no_panic` | **1, no rebuild** | not needed |

`proposed_seed_excluded` (2 points) and `off_path_identical_to_baseline` (4 points) assert only absence, so a lost seed cannot turn them red.

**Why the 2-point fixture cannot lose its seed.** Its only expected seed is inserted **first**, and only the first point is safe. In `hnsw_rs` 0.3.3 the second point always links to the first, on its own level and on the first point's level when that is lower. The final search runs on the lower of the two levels, so it either starts on the first point or finds it as a neighbour. This holds for every pair of random levels, whatever the embeddings. Measured: 0 losses in 130,000 builds of the fixture, and 0 in 200,000 builds with fixed vectors. If an `hnsw_rs` upgrade changes this, the test goes red at once, because nothing rebuilds.

**The second of two points can be lost.** If it draws a higher level than the first, the first has no link to it on the level searched last. A query nearer the first point then moves there and never sees the second. Measured with fixed vectors through `search_filtered`: 5,926 of 100,000 builds (5.9%) with the query nearest the first point, 0 of 100,000 with the query nearest the second (#1099).
- **Rule for fixtures: insert the entries a test must find first.** A 2-point fixture that must find its second point may not use the single-build rule. Reorder it; at 5.9% it would also fail the 2% check.
- **Checked:** no 2-point fixture in the `pipeline_*` tests needs its second point. `all_seeds_deprecated_no_panic` needs only its first. `proposed_seed_excluded` asserts only absence. The exact 500 and 0 in `count_losses_detects_five_percent` look only for the first point. `reachability_requires_every_seed` did need the second and failed at random; fixed in `e3f264df`. The tests in `pipeline_e2e.rs` index no vectors.

**Loss-rate check (R-15, D-036).** Rebuilding removes the flake but can hide a regression: with 5 builds in total, a defect that loses a seed in half of all builds passes about 97% of the time (1 − (1/2)^5). A separate test therefore measures the loss rate directly.

| Item | Value |
|---|---|
| Where | `tests/pipeline_seed_rate.rs`, in `rust-test`; one test per fixture that may be rebuilt (three, table above) |
| Sample | 10,000 fresh `VectorIndex` builds from embeddings computed once |
| Counted | builds in which any allowed entry is missing from `search_filtered`, with the tests' own `ef` and allowed IDs |
| Fails at | **200 or more (2.0%)** |
| Measured baseline | `retains_terminal_active_head` 0.67-0.83%, `superseded_but_active` 0.30-0.43%, 4 points 0.32-0.45%, in runs of 10,000 to 60,000 builds; #1099 reports 0.72% |
| False failure per test | about 1e-35 at 0.72%; about 9e-7 even if the true rate were 1.4% |
| Detection | 51% at a 2.0% loss rate, 99.96% at 2.5%, over 99.99% at 3% |
| Cost | about 3-6 s per test in the dev profile on this machine; CI not measured |

- **No production hook.** It uses existing public functions only: `VectorIndex::new`, `allocate_data_id`, `insert_hnsw_only`, `search_filtered`, `TestHarness::load_embed_handle`. The database-writing `insert` gave the same rate.
- **Test seam:** `count_losses(builds, build)` and `rate_exceeded(losses, builds)`. Selftests: 199 of 10,000 passes and 200 fails; a build function that leaves the seed out of every 20th build (5%) must fail.
- A new fixture that allows a rebuild needs its own check.
- With `CI` set, a missing model fails the test instead of skipping it.
- **Not detected:** a rise that stays under about 2%, and a partial loss outside the vector index.
- **The limit is 5 builds in total: the first plus at most 4 rebuilds (D-038).** If the fifth build also loses a seed, setup fails and names it. The product review suggested 3 builds, which would add little to this check.

**Time box for the C7 hang (D-025, #1098).** One session: 500 runs of `index.test.js` and 50 of the hook-client set on Node 18 Linux, plus at most two macOS canary runs of 30 minutes. If it does not reproduce, #1098 goes to the human for acceptance. The work belongs to #1098, not to this feature.

**Residual reds accepted by the register (SR-08):** C7 cause unknown (#1098), C8 image drift (#1068), `hnsw_rs` defect (#1099). None waives a red run.

## 9. Budget and cache class (AC-12, SR-05) — ADR-008 #6077

**Rule:** a run is warm only if the `build` job's rust-cache reports an exact key hit. Partial or no restore is cold; no value is unknown and never counts as warm.

| `build` log | Runs | `build` job |
|---|---|---|
| `No cache found` | 47463927702, 51431426472 | 390 s, 391 s |
| `full match: true` | 51446647277, 47464759830, 47882298522, 46787332102, 47461009835 | 148-207 s (four measured) |

This confirms the cache miss that B6 could only infer.

- **Scope cost:** `ci-selftest`, which has the same checkout and provisioning, took 13-24 s. With queue time, expect roughly 0.3-0.6 min on top of the 11.7-12.8 min warm runs. Measure it on the first real run.
- `t1-evidence` prints minutes, cache state and the limit. It never changes the exit code.
- If warm runs exceed 15 min, the lever is the smoke split already named in nan-025 ADR-011 (#6081).
- On 2026-12-23 no cache existed for `main`; all 12 belonged to branches. New branches start cold until a full run on `main` seeds one, which this feature's merge will do.

## 10. Paid macOS arm64 runners (D-020) — decided: not now (D-034)

| Question | Finding |
|---|---|
| Labels | `macos-latest-xlarge`, `macos-15-xlarge`, `macos-26-xlarge` (M2, 5 cores) |
| Price | $0.102 per minute; larger runners are not free for public repositories ([GitHub pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing)) |
| Cost per run | about $1.00, assuming one job of about 10 min |
| Volume | 42 T1 runs in the 23 days since T1 began: 25 ordinary, 17 canaries |
| Monthly cost | about $35 for ordinary runs, about $55 with canaries. Scope-skipped changes cost nothing, so probably less |
| Availability | **No evidence either way.** GitHub publishes no queue-time commitment that I found |
| Eligibility | **Likely blocked today.** The repository belongs to a personal account. GitHub's limits page lists larger-runner concurrency only for Team and Enterprise, and its setup pages describe organization and enterprise owners. No page I read states the rule outright |

**Decision (D-034):** not now; revisit with nan-027 (#1066) if Apple Silicon should gate releases. Reasons: eligibility probably requires moving the repository to an organization on a Team plan, and availability is unproven. If the human wants gating macOS, first run a paid trial of about 20 runs and compare assignment times.

**If adopted:** change the runner label, move `macos-remote` into `t1-jobs.yml` as a gating job, and delete `t1-macos.yml`. That reverses D-015, so it needs a register entry.

## 11. Integration Surface

| Integration point | Type / signature | Source |
|---|---|---|
| `just t1-scope` | exit 0; outputs `code=true\|false`, `base=<sha>\|none`, `reason=<text>`; marker `T1-GATE t1-scope PASS code=…` | new, `t1-scope.sh` |
| `change_base <event> <ref> <before>` | sets `CB_KIND`, `CB_BASE`, `CB_REASON` | new, `change-base.sh` |
| `just t1-prune-noncode` | exit 0; exit 2 unless `CI=true` and `GITHUB_ACTIONS=true` (D-057) | new, `noncode-prune.sh`; an invalid allowlist, or one that matches a file under `CODE_ROOTS`, also exits 2 and deletes nothing |
| `just t1-evidence` | exit 0/1/2/3 | `t1-evidence.js` |
| `just t1-main-status` | exit 0/1/2 | new, `t1-main-status.js` |
| `just t1-macos-leg <node>` | exit 0/1/2; one output per suite: `success`, `failure` or `not-run` | new, `t1-macos-leg.sh` |
| `t1-range.sh <from> <to>` | prints `code=true\|false` and paths; not a recipe | new |
| `T1_DEADLINE_EPOCH_MS` | optional env; absolute time at which the Node runner stops | `run-hook-client.js`, set by the leg only |
| `T1_MAIN` | constant `main`; never read from the environment. Pinned by `ci-selftest` together with the `concurrency` blocks of `t1.yml` and `t1-macos.yml` | new, `change-base.sh` and `t1-runs.js` (ADR-010 #6105) |
| `CODE_ROOTS` | list of path prefixes the allowlist may never match | new, `change-base.sh` |
| `ALWAYS_CODE` | `.github/**`, `scripts/ci/**`, `justfile`; used by the classifier and the machinery line | new, `change-base.sh` |
| `ci-machinery.sh` | NUL-separated `state`, `base`, `reason`, files; exit 0; not a recipe | new |
| `machineryLine({state, reason, files})` | one line of text | new, `t1-evidence.js` |
| `count_losses(builds, build)`, `rate_exceeded(losses, builds)` | `usize`; `bool` | new, `tests/pipeline_common/mod.rs` |
| `read_noncode_patterns <file>` | patterns, or non-zero with the bad line number | new, `change-base.sh` |
| `just t1-macos-report` | in-run reporter; env `T1_NEEDS` | new, `t1-macos.js report` |
| `just t1-macos-status [sha]` | exit 0/1/2/3 | new, `t1-macos.js status` |
| `verdict(needs, registry)` | returns `{code, outcome, scope, cache, gates, bad, missing, extra, message}` | `t1-verdict.js`, extended |
| `runKind(jobs, registry)` | `'full' \| 'scope-skip' \| 'incomplete'` | new, `t1-runs.js` |
| `select`, `classifyJobs` | unchanged signatures | move to `t1-runs.js`, re-exported by `t1-evidence.js` |
| `scopeSkip(gate, ...parts)` | prints SCOPE-SKIP, exits 3 | new, `gate-lib.js` |
| `scope` job outputs | `code`, `base`, `reason`, `guard` | `t1-jobs.yml` |
| `build` job output | `cache-hit` | from `t1-provision` output `rust-cache-hit` |
| `t1-provision` input | `prune-noncode`, default `'true'`; `'false'` in `scope` and `t1-verdict` | `action.yml` |
| `t1-gates.json` v2 | `{version, outcome, sha, run_id, event, scope, cache, gates}` | `t1-verdict.js` |
| `t1-registry.json` v2 | `jobs[]` with `cells[].modes` on Node client cells; `macos {workflow, job, cells}`, where each macOS cell is `{os, node, modes, suites}` and `suites` lists the legs the reporter expects (`node-hook-client`, `node-package`, `node-wiring-e2e`, `latency`) | `scripts/ci/` |
| `PLATFORM_MODES`, `supportsMode(platform, mode)` | frozen map; boolean | new, `lib/platform-modes.js` |
| `esc_path <name>` | prints one safe line | new, `change-base.sh` |
| `escName(text)`, `oneLine(text, max)` | one safe line; `oneLine` also cuts to `max` (300) | new, `gate-lib.js` |
| `linuxLocal` | same shape, now derived from `supportsMode` | `test/helpers/linux-local.js` |
| `requireLocalMode(name)` | throws where local mode is unsupported | new, `linux-local.js` |
| `modeOf(text)`, `auditSuites(files)` | mode or error; list of findings | new, `test/helpers/suite-modes.js` |
| `holdUdsDeadline()` | returns a restore function; installs itself when preloaded | new, `test/helpers/uds-clock.js` |
| Gate condition | `if: needs.scope.outputs.code == 'true'` with `needs: [scope]`, or `[scope, build]` for build consumers | `t1-jobs.yml` |
| Concurrency group | `t1-${{ github.ref == 'refs/heads/main' && github.sha \|\| github.ref }}` | `t1.yml`; `t1-macos-` prefix in `t1-macos.yml` |

**Error boundaries.** Classification errors become `code=true`. A crash of the scope job is red. Reader tool errors exit 2. A failed macOS lookup inside `t1-evidence` prints UNKNOWN and changes nothing.

**Portability.** `noncode-prune.sh`, `change-base.sh` and `t1-macos-leg.sh` also run on macOS, whose system bash is 3.2, so they avoid `mapfile` and associative arrays.

**Security.** All triggers keep `contents: read` and no secrets. No `${{` appears inside `run:`. File names are untrusted: never evaluated, never written raw to an output or summary.

## 12. File size plan (#693, PL-10)

| File | Lines now | Plan |
|---|---|---|
| `tests/pipeline_e2e.rs` | 1,168 (limit 1,000) | **Split.** Move the crt-053 seed-filter group (from its header comment, near line 385) to `tests/pipeline_seed_filter_e2e.rs`, about 760 lines. Shared helpers and the reachability check go to `tests/pipeline_common/mod.rs`. Tighten the ratchet baseline. Test plan: the same test names and count run before and after, not counting the new tests |
| `tests/pipeline_seed_rate.rs` | new | Loss-rate check (section 8) |
| `src/test_support.rs` | 524 | Do not grow; the helper uses its public API |
| `init-remote`, `merge-settings`, `wire`, `build-request`, `config`, `index`, `mcp-bridge` tests | 1,060-1,774 | The mode comment goes on the existing `"use strict";` line, so none grows |
| `run-hook-client.js` | 292 | Audit logic goes to `suite-modes.js` |
| `lib/hook-client/**` | at its byte cap | Not touched |

## 13. Entry points

| # | Satisfied by |
|---|---|
| E1 | scope job, verdict SCOPE-SKIP row, summary |
| E2 | cumulative merge-base diff |
| E3 | guard in the scope job; hits printed by the verdict |
| E4 | same reusable workflow. Never observed, and not provable without a fork PR (SR-16): listed as follow-up validation in section 14. Doubt means a full run |
| E5 | `event.before` base, grouping by SHA |
| E6 | dispatch is always code; `negative-proof` keeps its own narrower scope. macOS is dispatched separately through `t1-macos.yml` |
| E7, E8 | section 5 |
| E9 | section 6 |
| E10 | section 2 |
| E11 | audit set, inside the gating `node-audit` job |
| E12 | declaration with refusal text pinned by existing tests |
| E13 | the same script; no event means branch rules. `ci-pr` runs everything and says so |

## 14. Proof plan (SR-10, SR-11, D-040, D-041) — ADR-010 #6105

Every AC is proven before merge. A branch that carries the gate differs from `main` by code, so against the real `main` no skip can run. The product gets no override for this. Instead, delivery pushes a never-merged **stand-in main**.

| Stage | What it proves |
|---|---|
| **Fixtures** (`ci-selftest`) | Every row of the tables in sections 2, 4, 5 and 6; every B1 code path; nested paths against each allowlist line; every invalid allowlist form; the prune refusing `scripts/ci/test/**` with nothing deleted; red-then-docs and untested-code-then-docs on `main` (AC-21); the four places that name `main`. Hand-written fixtures are labelled synthetic |
| **Feature branch run** | AC-02, AC-03 (docs-only tip), AC-09, AC-12, AC-14, dispatch |
| **Ordinary canaries** | Broken MCP response and broken install layout (AC-20); retired form (AC-19); crashing scope job (AC-06); hung test file (AC-18); macOS job on an unsatisfiable label, with verdict and evidence finishing while it queues, then cancelled and reported missing (AC-15, AC-22) |
| **Stand-in main** | The skip path, `main`-push scoping, run grouping and `t1-main-status` (AC-01, 04, 05, 08, 19, 21, 22) |

### Stand-in main

Branch `canary/nan-031-main` (S) is the feature tip plus one substitution commit. That commit changes the name `main` to S's name in four places (`T1_MAIN` in `change-base.sh` and `t1-runs.js`, the `concurrency` blocks of `t1.yml` and `t1-macos.yml`) and in the test that pins them. Nothing else changes, so classification, skip, verdict, evidence and reporting run as they will ship.

**Check first:** `git diff --name-only <feature tip> S` lists only those five files, and replacing S's name with `main` in them gives back the feature tip's versions, byte for byte. Cite the result.

Run the steps in order. Write the expected marker down before each push (#6039).

| Step | Action | Expected | AC |
|---|---|---|---|
| 1 | Push S (new branch, zero `before`) | Full run, green. `just t1-main-status` on S exits 0 and names this run | 04, 21 |
| 2 | Push `canary/nan-031-same` at S's SHA | Empty diff: full run | 04 |
| 3 | Push `canary/nan-031-docs`: S plus one commit that edits a doc, a protocol and a skill file | Only scope and verdict run. Verdict is green and prints the skip reason | 01 |
| 3a | `just t1-evidence` on that commit | Exit 3, `SCOPE-SKIP`, CI machinery `unchanged`. Capture this run as the skip fixture, replacing the synthetic one | 05 |
| 3b | Read its macOS summary and record | `scope` `non-code`, `outcome` `missing`, "not required: non-code change" | 22 |
| 3c | Open a **draft** PR from it to the real `main`; run `gh pr checks --required` | `t1 / t1-verdict` passes. Close the PR | 01 |
| 4 | Push `canary/nan-031-guard`: S plus one docs-only commit with a retired form in a scanned, allowlisted file | No gate runs. Verdict is red and prints file and line | 19 |
| 5 | Push a docs-only commit to S (not the one from step 3) | Skipped through the real `event.before`. `t1-main-status` passes over it, names the run from step 1, exits 0. `t1-evidence` exits 1 and points to `t1-main-status` | 05, 08, 21 |
| 6 | Three separate pushes to S: (A) a code commit that breaks one cheap gate, not `build`; then, while A runs, two docs-only commits (B) and (C) | B and C each finish as a green skip **before A finishes**. None of the three is cancelled, and A ends red. Then `t1-main-status` passes over C and B, exits 1 and names A | 08, 21 |
| 7 | Delete all stand-in branches; confirm none is left on the remote | | |

- **Why step 6 needs three pushes and the timing (DD-8).** Under the old single group, B would wait for A and C would cancel B, as happened to 47464149289 on `main`. With two pushes both would finish even under the old group. Cite the start and finish times of all three runs. If A ends before B and C, the step proves nothing: repeat it. The `t1-macos.yml` runs of B and C must also finish uncancelled.
- Steps 1, 2 and 6 cost about three full T1 runs. macOS jobs on them may be cancelled.
- Run the readers from a checkout of the stand-in branches, after fetching S. From a feature-branch checkout, `t1-main-status` reads the real `main`. Record the branch and SHA they print.
- **Freshness (DD-9).** The trigger is the `ALWAYS_CODE` list: `scripts/ci/**`, `.github/**`, `justfile`. If `git diff --name-only <feature tip used for S> <merge candidate>` lists any file under it, other than the captured skip fixture, rebuild S, redo the byte check and repeat every step that file can affect. Record which steps were repeated and why the others were not.
- Record run IDs, expected and observed markers in `testing/canary-evidence.md`, as nan-025 did.

### Proof per AC

| AC | Proven before merge by | Shows | Does not show |
|---|---|---|---|
| AC-01 | Fixtures; steps 3, 3c | A real docs, protocol and skill change runs no gate, the verdict is green with a reason, and the required check on a PR to `main` is satisfied | An actual merge of such a PR. The PR in 3c also contains the feature, so it proves the check, not the diff |
| AC-04 | One fixture per section 4 row; dispatch on the feature branch; steps 1, 2 | Zero `before`, empty diff and dispatch each give a full run on GitHub | Git errors, missing `origin/main`, no merge-base and a non-ancestor `before`: fixtures only |
| AC-05 | Fixtures, including a code HEAD and a base mismatch; steps 3a, 5 | Exit 3 and the marker from a real skipped run; exit 1 on a skipped push to the main branch | A code HEAD citing a skip cannot arise in a correct run: fixtures only |
| AC-08 | Fixtures with `refs/heads/main`; steps 5, 6 | Real push scoping from `event.before`; with three overlapping pushes, the later two finish while the first still runs, which the old shared group could not do | The literal name `main` in a live push run |
| AC-19 | Guard fixtures; ordinary canary; step 4 | A retired form in a docs-only change turns the verdict red, with no gate run | Nothing further |
| AC-21 | Fixtures for red-then-docs, untested-code-then-docs and every state in section 6; steps 1, 5, 6 | Red code then docs reads red on real runs; a skip is passed over; exit 0 when the newest full run is green | That the real `main` is green. Untested code then docs: fixture only |
| AC-22 | Fixtures per state; AC-15 canary; step 3b | A skipped job is recorded as `missing`, with the reason, in a real artifact | Nothing further |

**The gap left by the stand-in** is the name itself: no live push run on a branch called `main` exists before merge. The `refs/heads/main` fixtures run the unmodified scripts, the pinning test covers the four places, and the byte check shows that nothing else differed.

**AC-23.** Fixtures, `changed` on the feature branch and `unchanged` in step 3a prove the line. The existing checklist verifies the merge-recommendation part when the recommendation is written (D-041).

### Follow-up validation (not ACs)

These need the code on the real `main`. They gate neither the merge nor the closing of #1080, and have no assigned owner (D-040, D-041).

- First full T1 run on `main`, and `just t1-main-status` exiting 0 there.
- First docs-only push to `main`: skipped, and passed over by `t1-main-status`.
- First real docs-only PR merged on a skipped run.
- Overlapping pushes to `main` all finishing.
- First fork PR through `t1-pr.yml` (E4, SR-16).
- Manual dispatch of `t1-macos.yml`, which GitHub offers only once the file is on the default branch.

**Consequence for D-006.** D-006 lists a green `main` in the definition of done. That can only be seen after merge, so under D-041 it is follow-up validation and #1080 can close without it. The newest T1 run on `main` before this feature, 47882298522, failed.

## 15. Risk coverage

| Risk | Addressed in | Risk | Addressed in |
|---|---|---|---|
| SR-01 | §5 | SR-12 | §5 consumers |
| SR-02 | §4 | SR-13 | §5 |
| SR-03 | §2, §14 | SR-14 | §7 |
| SR-04 | §2 | SR-15 | §7, §12 |
| SR-05 | §9 | SR-16 | §13 E4, §14 follow-up validation |
| SR-06 | §4 | SR-17 | §4, §5 |
| SR-07 | §4 | SR-18 | §6 |
| SR-08 | §8 | SR-19 | §2 |
| SR-09 | §3 | SR-20 | §4 |
| SR-10 | §14 | SR-21 | §3 step 4, §6 |
| SR-11 | §3 step 5, §14 | | |

## 16. Open Questions

| # | Question | State |
|---|---|---|
| 1 | Adopt paid arm64 runners? | Closed, D-034: not now |
| 2 | macOS wording on a docs-only change | Closed, D-028: keep `missing (not required: non-code change)` |
| 3 | Protocol text in six files | Closed, D-032, D-033, D-042: approved as written in section 5 |
| 4 | `compat-matrix` and `headless-smoke` run in no T1 gate | Closed, D-035: accepted, attached to nan-026 (#1065) |
| 5 | A PR can change its own checks; code-owner review is not required | Closed, D-033: accepted, with the `CI machinery` line; branch protection unchanged |
| 6 | Who records post-merge evidence? | Closed, D-041 (reverses D-029): no AC has a post-merge part; follow-up validation gates nothing |
| 7 | Three checklist edits for post-merge AC parts | Closed, D-040: rejected; those lines stay as they are |

**For the scrum master:** D-019 and D-027 are already on #1068. The record format from section 2 still has to be posted there.
