# nan-033 Architecture — T1 confirms existing evidence instead of re-running it

GH #1156. Inputs: `SCOPE.md`, `DECISIONS.md` (D-001 to D-037, binding), `SCOPE-RISK-ASSESSMENT.md`, `specification/SPECIFICATION.md`, `RISK-TEST-STRATEGY.md`. ADRs: `ADR-INDEX.md`. `#NNNN` is a Unimatrix entry.

## 1. System Overview

`t1.yml` (pushes, dispatch) and `t1-pr.yml` (fork PRs) call `t1-jobs.yml`. Its first job, `scope`, decides whether any gate runs. Its last job, `t1-verdict`, is the only required check. `just t1-evidence` and `just t1-main-status` read finished runs.

This feature adds one step to `scope`. When the change is code, the step looks for an earlier full run whose commit has the same code. If it proves one, no gate runs and the verdict is green with the outcome `carried`, naming that run. Readers then check the named run themselves and cite it.

```
push ─ scope: classify ── code=false ─────────────────────────────► gates skipped ─ verdict SCOPE-SKIP (as today)
              │ code=true
              └─ carry ── source proven ─► code=carried ──────────► gates skipped ─ verdict CARRIED source=<run>
                   │ anything else ──────► code=true ─────────────► every gate ──── verdict PASS / FAIL (as today)
              guard: one-method-guard on HEAD, always; a hit is red in all three cases
```

No Rust file changes. Terms are those of the specification: *source run*, *shortened run*, *gate job* (registry mode `gating` or `warn`, without `t1-verdict`). In code and records a shortened run is `carried`.

## 2. Open questions settled

| Question | Decision | ADR |
|---|---|---|
| SR-13 negative-proof base on `main` | Readers use the base the shortened run recorded (`event.before` on `main`), after checking that it is a strict ancestor. On a branch it must also equal the local merge-base. A base equal to HEAD fails | ADR-004 #6278 |
| SR-10 cache-key inputs | `scripts/ci/rust-cache-paths.txt`, ten patterns: nine taken from the source of `rust-cache` at the pinned SHA, and `scripts/ci/model.lock`, the model cache key (D-024). Any match on a `main` push is a full run | ADR-005 #6309 |
| SR-19, AC-27 re-runs | The verdict accepts `carried` only from a scope job of its own attempt. "Re-run all jobs" looks again. A run that once started gates is never shortened | ADR-003 #6277 |
| Which moment is "the shortened run" | `started_at` of the `scope` job in the run's latest attempt, as GitHub reports it | ADR-003 #6277 |
| OQ-S1 "newer" | By time of results, not creation: a failure counts unless it is shown to have ended before the source's earliest gate start. A re-run of an older run counts if that run was created within 7 days of the moment of judging (D-028, D-030) | ADR-002 #6308 |
| OQ-S2 source re-run after it was cited | The live latest attempt is judged and cited; the recorded one is printed if it differs. A re-run of a full run is always full | ADR-002, ADR-003 |
| OQ-S3, SR-11 failed key-change run | Compare with the previous push, as D-007 says. Log and summary warn that caches may be cold and name the fix | ADR-005 #6309 |
| GAP-1 to GAP-7 of the risk strategy | Section 6 (GAP-1, 2, 3, 5, 6, 7) and section 13 (GAP-4, accepted in D-031) | ADR-002 #6308, ADR-005 #6309 |

## 3. Component Breakdown

| # | Component | Files | Responsibility | Tier |
|---|---|---|---|---|
| C1 | Workflows, recipe | `.github/workflows/t1-jobs.yml`, `t1.yml`, `t1-pr.yml`, `justfile` | `carry` step, `code` and `carry` outputs, permissions, recipe `t1-carry` | hard |
| C2 | Lookup entry | `scripts/ci/t1-carry.sh`, `t1-carry.js` (new) | Time limit, only two endings, single writer of the output | hard |
| C3 | Rule set | `scripts/ci/t1-source.js` (new, pure), `t1-source-io.js` (new) | Every source rule once; facts from GitHub and git | hard |
| C4 | Run access | `scripts/ci/t1-gh.js`, `t1-runs.js` | Error policy and call limit per caller, run rows, `carried` in manifest agreement | hard |
| C5 | Path questions | `scripts/ci/change-base.sh`, `t1-paths.sh` (new), `negative-proof-scope.sh`, `t1-range.sh` (header comment), `rust-cache-paths.txt` (new) | "Did a path of this list change between two commits?" | hard |
| C6 | Verdict and record | `scripts/ci/t1-verdict.js` | Third green row, attempt check, manifest fields, summary | hard |
| C7 | Evidence reader | `scripts/ci/t1-evidence.js` | Checks and cites the source | hard |
| C8 | Main status reader | `scripts/ci/t1-main-status.js` | Judges a shortened run by its source | hard |
| C9 | Allowlist | `scripts/ci/noncode-paths.txt` | One line: `product/process-findings/**` | hard |
| C10 | Process text | `uni-validator.md:151`, `uni-delivery-protocol.md:398` | The wording drafted in the specification, approved by the human (D-018, D-032) | routine |
| C11 | Selftests, fixtures | `scripts/ci/test/**`, `scripts/ci/test-support/gh-stub.js` | Section 11 | routine |
| C12 | Proof on real runs | throwaway branches | Section 12 | hard |

## 4. C1 — Workflows

`scope` job in `t1-jobs.yml` (changed parts only):

```yaml
  scope:
    permissions:
      contents: read
      actions: read
    outputs:
      code: ${{ steps.carry.outputs.carry != '' && 'carried' || steps.classify.outputs.code }}
      base: ${{ steps.classify.outputs.base }}
      reason: ${{ steps.classify.outputs.reason }}
      carry: ${{ steps.carry.outputs.carry }}
      guard: ${{ steps.guard.outputs.guard }}
    steps:
      # checkout, t1-provision, classify: unchanged
      - id: carry
        if: steps.classify.outputs.code == 'true' && github.event_name == 'push'
        continue-on-error: true
        timeout-minutes: 3
        env:
          GH_TOKEN: ${{ github.token }}
          T1_EVENT: ${{ github.event_name }}
          T1_REF: ${{ github.ref }}
          T1_BASE: ${{ steps.classify.outputs.base }}
        run: just t1-carry
      # guard: unchanged, if: always()
```

- The 31 gate conditions `needs.scope.outputs.code == 'true'` do not change. `carried` is not `true`, so every gate and `latency` are skipped. No job is added, so registry and verdict `needs` stay equal.
- `t1.yml` and `t1-pr.yml`: the job `t1` gets `permissions: {contents: read, actions: read}`. The workflow level stays `contents: read`. Without this in **both**, runs do not start (SR-02).
- `t1-macos.yml` and `t1-scope.sh` do not change, and the lookup never affects macOS (D-009, SR-16). The macOS scope decision changes in one case, through the allowlist line of D-017: a change that touches only `product/process-findings/**` and other allowlisted paths becomes non-code there too.
- `justfile`: recipe `t1-carry` (`[linux]`), one line: `bash scripts/ci/t1-carry.sh`.

## 5. C2 — Lookup entry (ADR-001 #6303)

`t1-carry.sh`:
1. Exits with `carried=false` unless `T1_EVENT` is `push`, `T1_BASE` is a SHA and `GITHUB_SHA` equals `git rev-parse HEAD`.
2. Runs `timeout --kill-after=5 <limit> node t1-carry.js` with stdout **redirected to a file**. Never `$( )`: a surviving child keeps the pipe open and the limit does not hold.
3. Accepts the result only after exit 0, one line, and `parseCarry` shape. Then writes `carry=<json>` to `GITHUB_OUTPUT`.
4. Always ends with `T1-GATE t1-carry PASS carried=<true|false> ...` and exit 0. The reason for `false` also goes to the run summary, so a lookup that never works is noticed.

Limit: 120 s, constant. `T1_CARRY_LIMIT_S` is honoured only as an integer from 1 to 120. Time budget of the job (limit 5 min): the scope steps took 13 to 20 s on measured runs, the lookup at most 125 s, the step barrier is 180 s.

`t1-carry.js`, in this order:
1. Attempt above 1 and an earlier attempt ran a gate: full (ADR-003).
2. On `main`: `pathsTouched('rust-cache-paths.txt', base, HEAD)`: full (ADR-005).
3. `needsProof = pathsTouched('negative-proof-paths.txt', base, HEAD)`.
4. `findSource`. Prints up to 20 rejected candidates with their reason.
5. On `main`, when shortened: the cold-cache warning if the newest run on `event.before` did not succeed (kept, D-033).

`T1_MAIN` comes from `t1-runs.js`. The branch name stays in its four pinned places (#6105).

## 6. C3 — Rule set (ADR-002 #6308)

The rules are listed in ADR-002 and in the specification (Q1 to Q7). One module, two error policies:

| Caller | Rule not met | Check cannot be made |
|---|---|---|
| Lookup | next candidate, then full run | full run |
| `t1-evidence`, `t1-main-status` | exit 1, rule named | exit 2, fix named |

**Order of evaluation**, cheapest first: origin, content, result, age, disqualifying runs, record. Candidates are taken newest first. If a candidate fails because of a disqualifying run, the search stops, because older candidates normally fail for the same reason. Where one would not, the cost is one full run.

**Content.** A source's commit must be readable, also when its `treeId` equals HEAD's (SCOPE AC-07, D-025); `t1-range.sh` then decides. For a possible disqualifying run an equal `treeId` is enough. Commits not in the clone are fetched by SHA in one `git fetch --no-tags --no-write-fetch-head origin <sha>...`, then one by one if that fails. Never with `--depth`, which would make the clone shallow. A SHA is *missing* only if git reports `not our ref <that SHA>` from the remote; a missing source is refused, a missing failure counts as the same code. Every other fetch failure (network, authentication, unknown text) means the check cannot be made: full run in the lookup, exit 2 in a reader (GAP-2). Confirmed with real calls: a non-existent SHA and an unreachable host both exit 128, so only the text tells them apart. One missing SHA fails the whole batch.

**Newer failures** (GAP-1, GAP-6, GAP-7). A run on the same code whose latest attempt is not a success is judged attempt by attempt, each with its own conclusion and jobs (`GET /actions/runs/<id>/attempts/<n>` and its `/jobs`). A failed attempt therefore still counts when a later re-run was cancelled or has not finished. The conclusion classes are in ADR-002: `success` never counts; `cancelled` or unfinished counts only with a failed gate job; every other value, known or not, counts unless all gate jobs are listed as `skipped`.

A failed attempt counts unless it is shown to be older than the source: it has finished, and its end lies before the source's earliest gate start. The end is the latest `completed_at` of its gate jobs that were not skipped. If a gate job is missing from the list or has no end time, or none is listed (`startup_failure`), the attempt's `updated_at` is the end; without a usable time it counts. So a `startup_failure` disqualifies the sources before it, until the next full run, or a re-run of the failed run that passes (D-029), clears it.

A run whose latest attempt passed does not disqualify, also if an earlier attempt failed (D-029, SR-09). Side effect: re-running the failed run until it passes clears a D-022 block, not only a dispatch.

**Source re-run after it was cited** (GAP-3). Its gates then start after the moment of judging. That is within the age limit: the cited attempt is a newer full pass on the same commit (D-029). In the lookup, a start in the future is unusable.

**Source still finishing** (GAP-5). A run that is green except for a running `latency` cell is not completed and is no source. On a branch the docs push cancels it and runs in full. This follows D-008 and D-010; the risk strategy did not see it in the 13 newest full runs.

**Completeness of the list.** One list covers creation from 7 days before the moment of judging until now (ADR-002). GitHub's `total_count` is compared with the unique ids read, and the current run (lookup) or the shortened run (readers) must be in the list.

**Residual (D-030).** A run created more than 7 days before the moment of judging, re-run now and failing on the same code, does not disqualify. A search for such runs was designed and dropped.

**What a run listing costs.** 139 `t1.yml` runs in 7 days (2 pages, about 2 s each). `t1-range.sh` takes about 60 ms, so a push spends roughly 15 to 35 s (estimate; the real value is recorded in the proof).

**Facts these rules rest on**, checked on real runs:

| Fact | Evidence |
|---|---|
| After a partial re-run every job shows the new `run_attempt`, but unrepeated jobs keep `started_at` | run 52004967031: `rust-fmt` attempt 2, start time of attempt 1 |
| `filter=all` lists the jobs of each attempt | same run: 36 + 36 jobs |
| In a cancelled run `t1-verdict` concludes `failure` while no gate failed | run 51985862965 |
| A matrix that was never expanded is listed with its raw name | run 51977342674; `jobId` already handles it |
| A commit of a deleted branch can be fetched by SHA | `b2bbb596` (deleted canary branch) |
| An earlier attempt keeps its own conclusion | run 52004967031: attempt 1 `failure`, attempt 2 `success` |

## 7. C5 — Path questions

`change-base.sh` gains `match_paths <list-file> <base> <head> <out-file>`: reads a pattern list (the reader now in `negative-proof-scope.sh` moves here), diffs with `change_names`, sets `MP_KIND` to `hit`, `none` or `error`. `negative-proof-scope.sh` uses it with unchanged output and policy. The allowlist parser and `classify_range` do not change.

`t1-paths.sh <list-name> <base> <head>` is internal, like `t1-range.sh`: called only by `t1-source-io.js`, no recipe. It accepts only the two known list names, reads the list from `<head>`, and prints NUL-separated `hit=true|false` and the paths. Exit 2 on any error.

## 8. C6 — Verdict and record (ADR-010 #6285, ADR-003 #6277)

`decide()` gets one row: scope `success`, code `carried`, a complete `carry`, a base SHA, event `push`, `decided_attempt` equal to `GITHUB_RUN_ATTEMPT`, every gate `skipped`: exit 0, outcome `carried`. `carry` present with any other `code`, or `carried` with anything missing, is red. When only the attempt differs, the message is: `scope result is from attempt <n>; use "Re-run all jobs" or dispatch T1`.

Marker: `T1-GATE t1-verdict CARRIED source=<id> attempt=<n> source_sha=<sha> sha=<HEAD>`.

`t1-gates.json` stays version 2. New fields: `run_attempt` (integer; null for a local run), `carry` (object or null). `outcome` can be `carried`; `scope.code` can be `carried`.

## 9. C7, C8 — Readers

A shortened run and a scope-skip have the same job list, so `runKind` returns `scope-skip` for both and does not change. The manifest separates them. If it agrees with neither, the result is as today (exit 1, `incomplete`).

`checkShortened` (C3) serves both readers:
1. The manifest agrees as `carried`; `run_attempt` and `decided_attempt` equal the live attempt.
2. The recorded base passes ADR-004; compute `needsProof`.
3. No earlier attempt of the shortened run ran a gate.
4. `checkSource` for the named run, age as of the scope job's `started_at`, everything else as of now.

**`t1-evidence`** then lists the source's cells and its duration line, names the confirming run, and ends with
`T1-GATE t1-evidence PASS run=<source> attempt=<n> sha=<source sha> head=<HEAD> confirmed_by=<run> ci_machinery=<state>`.
It also works for a HEAD on `main`. The scope-skip and full paths, the `CI machinery` line and the macOS line are unchanged. With `T1_EVIDENCE_FORK=1` a `carried` record is refused.

**`t1-main-status`** stops at a shortened run as it does at a full one. `checkShortened` decides between green and `FAIL unproven-source`. The ancestor, tip and untested-code checks use the shortened run's SHA (SR-18).

## 10. Integration Surface

| Integration point | Type / signature | Source |
|---|---|---|
| Step and job output `carry` | one-line JSON `{"run_id":int,"attempt":int,"sha":"<40 hex>","decided_attempt":int}` or empty | new, C2 |
| Job output `code` | `true` \| `false` \| `carried` | extended, `t1-jobs.yml` |
| `t1-gates.json` v2 | adds `run_attempt: int\|null`, `carry: object\|null`; `outcome` adds `carried` | extended, `t1-verdict.js` |
| `parseCarry(text\|object)` | validated `{run_id, attempt, sha, decided_attempt}` or `null` | new, `t1-runs.js` |
| `gateIds(registry)` | ids with mode `gating` or `warn`, without `t1-verdict` | new, `t1-runs.js` |
| `manifestAgrees(g, run, kind)` | `kind` adds `'carried'` (event `push` only) | extended, `t1-runs.js` |
| `runKind`, `classifyJobs`, `select` | unchanged | `t1-runs.js` |
| `reader(gate, {onError, timeoutMs} = {})` | defaults keep today's behaviour (`lib.error`, no limit). The lookup passes a throwing `onError` and 30 s per call | extended, `t1-gh.js` |
| `RunRow` | `{databaseId, attempt, status, conclusion, event, headSha, headBranch, treeId, path, repo, headRepo, createdAt, startedAt, updatedAt, url}`; same names as `gh run list` rows where they exist | new, `t1-gh.js` |
| `gh.runRows({from, to})` | `RunRow[]`, complete or `onError`; `GET /actions/workflows/t1.yml/runs?created=<from>..<to>&per_page=100` | new, `t1-gh.js` |
| `gh.allJobs(id)` | jobs of every attempt (`filter=all`); used for the current or shortened run | new, `t1-gh.js` |
| `gh.attempts(id, count)` | `[{attempt, status, conclusion, updatedAt, jobs}]`, one per attempt, complete or `onError` | new, `t1-gh.js` |
| `fetchCommits(shas)` | `{missing: sha[]}`; any other failure to `onError` | new, `t1-source-io.js` |
| `originProblem(row)`, `resultProblem(jobs, registry)`, `ageProblem(jobs, registry, asOfMs)`, `recordProblem(manifest, row, needsProof)` | `null` or a fixed-text reason | new, `t1-source.js` |
| `earliestGateStart(jobs, registry)` | ms, or `null` if any gate job has no usable time | new, `t1-source.js` |
| `disqualifies(attempts, registry, sinceMs)` | boolean; judges each attempt, stops at the first that counts | new, `t1-source.js` |
| `earlierAttemptRanGates(allJobs, attempt, registry)` | boolean; `true` if an attempt is missing | new, `t1-source.js` |
| `findSource(ctx)` | `{source, carry}` or `{reason}` | new, `t1-source-io.js` |
| `checkSource(ctx, carry)`, `checkShortened(ctx, run)` | `{ok, reason, source, jobs, manifest}` | new, `t1-source-io.js` |
| `ctx` | `{gh, registry, sha, asOfMs, selfId, needsProof}` | new, `t1-source-io.js` |
| `match_paths` | bash function, section 7 | new, `change-base.sh` |
| `t1-paths.sh`, `t1-range.sh` | internal scripts, NUL-separated output, exit 0 or 2 | new / existing |
| `just t1-carry` | no arguments; environment of section 4 | new, `justfile` |

**Error boundaries.** Inside C3 and C4 an error is thrown or passed to `onError`; nothing is swallowed. The lookup catches at its top and in the wrapper. Readers end with `lib.error` (exit 2). API text, record fields and file names are untrusted: validated before use, printed only through `oneLine` or `escName`.

## 11. Entry points, modularity and tests

### Every entry point of the risk assessment

| Entry point | How the outcome is reached |
|---|---|
| Docs-only push after a qualifying full run | `carry` proves the source; all gates skipped; CARRIED names it |
| Push with code, also below a docs-only tip | Trees are compared with a *tested* commit, so a hidden code commit is in the difference |
| No source, lookup fails or hangs | Wrapper prints the reason, writes no output, exits 0; `code` stays `true` |
| Merge push to `main` with proven content | Same step, base `event.before`; finds the full run also behind a shortened PR head |
| `main` push that changes a cache-key input | Checked before the search; full run saves the caches |
| Docs push that breaks `one-method-guard` | `guard` fails the scope job; verdict red with file and line. Such a run disqualifies nothing |
| Dispatch | Step condition and script both refuse; full run |
| Fork PR | Event is `pull_request`: no lookup |
| Re-run of a shortened run | "All jobs": new lookup. "Failed jobs" or a single job: verdict red, says what to do |
| `just t1-evidence` | Section 9; exit 0 only after its own check |
| `just t1-main-status` | Section 9; both runs printed; `unproven-source` otherwise |
| Gate 3c validator | Marker line names `sha=`, `head=` and `confirmed_by=`; wording of C10 |

### Modularity (PL-10 #5715, #6020)

No `.rs` file is touched, so the size ratchet is unaffected. Applying the same 500 line cap to the other files:

| File | Lines now | Plan |
|---|---|---|
| `t1-jobs.yml` | 713, over | About 15 added lines. It is a declarative job list; another reusable workflow would change the check names. No split |
| `scripts/ci/test/scope.test.js` | 725, over | Only the approved allowlist in SC-19 gets one line. New tests go to new files. Delivery files an issue for a later split (kept, D-033): move the `NP-*` cases to `negative-proof-scope.test.js`, with identical test names and count before and after, no assertion changed |
| `verdict.test.js`, `evidence-skip.test.js` | 426, 458 | No growth beyond the new manifest fields; new cases go to new files |
| Existing scripts | at most 217 | All stay under 300 |
| New scripts | — | Each under 300; that is why rules and fact collection are two modules |

### Test structure

Extend `gh-stub.js`: run rows with paging, `total_count`, `filter=all`, a `carriedRun()` builder, and a `hang` mode for any step. `git-fixture.js` as it is.

| File | Covers |
|---|---|
| `source.test.js` (new) | Each rule alone, red when the rule is removed; attempt histories (failed then cancelled, running, queued, passed); every conclusion class with an invented value; `startup_failure` before, after and without a time; missing commit against unreachable remote; missing source commit with an equal tree id (refused) |
| `carry.test.js` (new) | `just t1-carry` end to end: every ending, a real hang against the limit with the process gone, incomplete lists, attempts, cache-key inputs; one case for `scripts/ci/model.lock`: a change to it gives a full run on `main` (D-024) |
| `verdict-carry.test.js` (new) | Full table of `code` × `carry` × gates, each field missing in turn, attempts |
| `evidence-carry.test.js` (new) | `t1-evidence` per rule with a green shortened run, HEAD on `main`, read 30 days later |
| `main-status.test.js` | Shortened, later failure, clearing dispatch, clearing re-run of the failed run that passes (D-029), unproven with an older green run behind it |
| `prune.test.js` | One new case (AC-23): with the real allowlist, a change to `product/process-findings/**` and other allowlisted paths is non-code, the path is pruned, and the code-root check passes |
| `workflow-carry.test.js` (new) | Permissions in three workflow files; step condition; pin of the cache list and the `rust-cache` SHA (ADR-005, kept in D-033) |

## 12. C12 — Proof on real runs

On this feature's PR (AC-15): full run; docs-only commit (shortened); second docs-only commit (names the same source); `just t1-evidence`; "Re-run all jobs"; re-run of `t1-verdict` alone (red), then all jobs; a dispatch; a code commit (full). This also shows whether `actions: read` allows the artifact download.

On a stand-in main (method and byte check of #6105, `canary/nan-033-main`): its own full run first, because its five changed files are code; a merge whose PR head was shortened; a merge that changes a cache-key input although a source with equal content exists (AC-17); a docs-only commit with a retired command form (AC-05); `just t1-main-status`.

**The PR branch is deleted before the merge's lookup runs** (UA-4). A source's commit must be readable, so part (b) depends on the scope job fetching the PR head by SHA, without credentials, once no branch holds it. The proof cites the lookup's log showing that the commit was fetched and was not already in the clone. If the branch was deleted too late, "Re-run all jobs" on the merge run makes a new lookup. If the fetch does not work, merges run in full: safe, but part (b) has no benefit.

Not provable before merge, and reported so: AC-25, AC-26, the start of a real fork PR run. The human owns these three (D-035): the delivery session writes a checklist into the PR, and the human confirms it on the first real runs. The freshness rule of #6105 applies.

## 13. Accepted residual: evicted caches on `main` (GAP-4, D-031)

**Evicted caches on `main` are not saved again by a shortened merge.** GitHub evicts a cache after 7 days without use, and the least recently used ones above 10 GB. Today the next full run on `main` saves it again. After this feature it can stay missing until a merge changes a cache-key input or someone dispatches T1. Eviction is unlikely at the 5.2 GB in use.

- Effect: slower PR runs. No effect on correctness.
- Noticed by: on PR runs, `cache` and `cache_builds` in `t1-gates.json` read `cold`, which `just t1-evidence` prints as `cache cold (...)` in its duration line; fewer entries for `refs/heads/main` in `just ci-cache-usage`.
- Fix: a manual T1 dispatch on `main`. It always runs in full and may save caches (#6234).

The design adds no mechanism for it.

## 14. Readings beyond the literal register text

The human accepted all nine; readings 2 and 4 refine D-021 and D-023 (D-027). Direction: *stricter* only adds full runs or refused citations (D-003); *both* and *accepts more* can also accept a source that another reading of the register would refuse. Numbers 2 and 4 go against the word "only" in D-023 and D-021.

| No. | Direction | Accepted in |
|---|---|---|
| 1, 3, 7, 8 | stricter | D-026 |
| 2, 4 | stricter | D-027 |
| 5 | both | D-028, limited by D-030 |
| 6, 9 | accepts more | D-029 |

1. **Unfinished newer runs count** if a gate job has already failed. D-010, D-021 and D-023 speak only of failed and cancelled runs.
2. **"Failed gate" is wider than `failure`** in a cancelled or unfinished run: any conclusion except `success`, `skipped` and `cancelled`, so `timed_out` too. D-023 names only `failure`.
3. **Earlier attempts of a newer run count** when its latest attempt is not a success (GAP-1). D-023 does not mention attempts.
4. **Unknown run conclusions count as failed** unless every gate job is listed as `skipped` (GAP-6). A `startup_failure` lists no jobs and therefore counts unless its last update is before the source's earliest gate start (GAP-7), although D-021 speaks of runs in which gate jobs ran.
5. **"Newer" means not shown to have ended before the source's gates started**, whatever the order of creation. An older run that overlaps the source, or is re-run later, can disqualify it, but only if it was created within 7 days of the moment of judging (D-030). It can also accept more: S is created at 10:00; R on the same code is created at 11:00 and fails at 11:20; S is re-run completely at 12:00 and passes. By creation order R voids S. Here S qualifies, because its pass is the latest result on that code. A partial re-run of S does not get this: its unrepeated gates keep their old start.
6. **A source re-run after it was cited** is judged by its live attempt, which started after the shortened run (GAP-3). D-012 and D-022 do not cover this. It accepts the citation, because the live attempt is a newer full pass of the same commit.
7. **A run in which any gate job ran in an earlier attempt is never shortened**, whatever that job's result. The specification's Q6 clarifications say the same.
8. **A newer failed run whose commit no longer exists** counts as the same code (SR-05).
9. **A newer run that failed and then passed on a re-run does not disqualify.** D-010 names the latest attempt for the source only. A flaky pass can thus hide a failure (SR-09); SCOPE accepts the lost second sample, but does not mention this case. Side effect: re-running the failed run until it passes also clears a D-022 block, not only a dispatch.

Kept literal: a source whose commit cannot be read is refused also with an equal tree id (AC-07, D-025). SR-11 stays with D-007 (compare with the previous push); GAP-5 stays with D-008 and D-010.

Text outside D-018 that mentions `t1-evidence` on HEAD (`uni-tester.md:116`, `uni-bugfix-protocol.md:360`, `uni-delivery-protocol.md:373`, `uni-zero-delivery/SKILL.md:40`) does not reject a differing SHA. No change proposed.

## 15. ADR amendments and when they apply

#6101, #6080, #6078, #6225 and #6228 are amended now and have new IDs (`ADR-INDEX.md`). A correction is live at once, so each amended entry marks the new parts `[nan-033]` and says they apply only when nan-033 merges. This follows nan-031 and nan-032. If the feature is dropped, the architect removes the marked parts. After merge, the retrospective removes the notice. #6234 is unchanged.
