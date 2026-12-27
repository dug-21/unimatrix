# nan-033 Implementation Brief — T1 confirms existing evidence instead of re-running it

GH #1156 (`goal:platform`, capability PL-SHIP #6049). Branch `feature/nan-033`.

## Source Document Links

| Document | Path |
|----------|------|
| Scope | product/features/nan-033/SCOPE.md |
| Decision register (binding, delivery input) | product/features/nan-033/DECISIONS.md |
| Scope risk assessment | product/features/nan-033/SCOPE-RISK-ASSESSMENT.md |
| Architecture | product/features/nan-033/architecture/ARCHITECTURE.md |
| ADR index | product/features/nan-033/architecture/ADR-INDEX.md |
| Specification | product/features/nan-033/specification/SPECIFICATION.md |
| Risk Strategy | product/features/nan-033/RISK-TEST-STRATEGY.md |
| Alignment Report | product/features/nan-033/ALIGNMENT-REPORT.md |
| Acceptance Map | product/features/nan-033/ACCEPTANCE-MAP.md |

**Delivery input:** read `DECISIONS.md` (D-001 to D-037) before any work. Precedence: `DECISIONS.md` over SCOPE, SCOPE over the specification.

## Design Review Outcome (D-024 to D-035)

Approved with changes. No decision is pending.

| Subject | Outcome | Decision |
|---------|---------|----------|
| `scripts/ci/model.lock` on the cache-key list, one test case | Add | D-024 |
| Missing source commit with an equal tree id | Refused (AC-07) | D-025 |
| Readings of ARCHITECTURE section 14 | All nine accepted; 2 and 4 refine D-021 and D-023; 5 limited to runs created within 7 days | D-026 to D-029 |
| 7 to 30 day run search | Dropped; residual recorded | D-030 |
| Evicted `main` caches | Accepted; fix is a manual T1 dispatch on `main` | D-031 |
| Process wording, two places | Approved as drafted in SPECIFICATION "Proposed process wording"; delivery applies it | D-032 |
| Cold-cache warning, `rust-cache` pin test, `scope.test.js` split issue | Kept | D-033 |
| Flake issue #1161, nightly-dispatch note on #1068, expected saving on #1156 | Approved | D-034 |
| Post-merge proofs AC-25, AC-26, fork PR start | Human owns them through a PR checklist | D-035 |

## Required: Post-Merge Checklist in the Delivery PR

The delivery session writes this into the PR body; the human confirms each item on the first real runs (D-035). None is reported as proven before merge, and AC-21 is not reported as fully proven at merge.

- [ ] AC-25: the first qualifying real merge is shortened on `main`, and `just t1-main-status` answers from its source.
- [ ] AC-26: the first real push to `main` that changes a cache-key input (`scripts/ci/model.lock` included, D-024) runs in full and saves the Rust or model caches whose key changed.
- [ ] Fork PR start: a real fork PR run starts with the new permissions (part of AC-21).

## Expected Saving and Known Flake

- On `main`, about 9 of the 12 repeat runs measured in SCOPE, before the other source rules: merges #1130, #1152 and #1153 touch the cache-key list and would run in full (D-007, D-034).
- #1161: `parity-layer2-uds` `test_replay_http_origin_frames_over_uds` did not converge within 5 s. Expect it during proof runs. A failure voids citations of that code until a dispatch, or until the failed run is re-run and passes (D-022, D-029).

## Goal

T1 stops re-running gates on code and tests that a passing full run has already proven: first for docs-only commits on a PR (D-002), second for merge pushes to `main`. A shortened run (`carried`) runs no gate and names an earlier full run, the source, which readers check themselves and cite (D-005). Any change to code or tests, or any doubt, gets a full run (D-003).

## Component Map

| Component | Tier | Pseudocode | Test Plan |
|-----------|------|-----------|-----------|
| C1 workflows and `t1-carry` recipe | hard | pseudocode/c1-workflows.md | test-plan/c1-workflows.md |
| C2 lookup entry | hard | pseudocode/c2-lookup-entry.md | test-plan/c2-lookup-entry.md |
| C3 rule set | hard | pseudocode/c3-rule-set.md | test-plan/c3-rule-set.md |
| C4 run access | hard | pseudocode/c4-run-access.md | test-plan/c4-run-access.md |
| C5 path questions | hard | pseudocode/c5-path-questions.md | test-plan/c5-path-questions.md |
| C6 verdict and record | hard | pseudocode/c6-verdict.md | test-plan/c6-verdict.md |
| C7 evidence reader | hard | pseudocode/c7-evidence.md | test-plan/c7-evidence.md |
| C8 main status reader | hard | pseudocode/c8-main-status.md | test-plan/c8-main-status.md |
| C9 allowlist line | hard | pseudocode/c9-allowlist.md | test-plan/c9-allowlist.md |
| C10 process text | routine | pseudocode/c10-process-text.md | test-plan/c10-process-text.md |
| C11 selftests and fixtures | routine | pseudocode/c11-selftests.md | test-plan/c11-selftests.md |
| C12 proof on real runs | hard | pseudocode/c12-proof.md | test-plan/c12-proof.md |

### Cross-Cutting Artifacts (populated during Stage 3a)

| Artifact | Path | Consumed By |
|----------|------|-------------|
| Pseudocode Overview | pseudocode/OVERVIEW.md | Stage 3b (all agents), Gate 3a |
| Test Strategy + Integration Plan | test-plan/OVERVIEW.md | Stage 3c (tester), Gate 3a, Gate 3c |

**Order of changes:** verdict, record, both readers and the lookup must land together. A partial change leaves `main` never green.

## Resolved Decisions

| Decision | Resolution | Source | ADR (Unimatrix ID) |
|----------|-----------|--------|--------------------|
| Where the lookup runs | Step `carry` in the `scope` job after `classify`; only for `code=true` on `push`; only endings are "source proven" or "full run"; 120 s limit, lowerable only | D-015, D-013 | ADR-001 (#6303) |
| Source rules | One rule set, used by lookup and both readers; only the error policy differs | D-010 to D-012, D-015, D-020 to D-023, D-025 to D-030 | ADR-002 (#6308) |
| "Newer" failure | By end time, per attempt; counts unless shown older than the source; unreadable list proves nothing | D-028, D-030 | ADR-002 (#6308) |
| Re-runs | `carried` valid only in the attempt that chose the source; a run that once ran a gate is never shortened; moment = start of the scope job | AC-27 | ADR-003 (#6277) |
| Negative-proof base | Readers use the recorded base after checking it; base equal to HEAD fails | D-015, SR-13 | ADR-004 (#6278) |
| Cache-key change on `main` | A path in `rust-cache-paths.txt` changed since the previous push: full run | D-007, D-024 | ADR-005 (#6309) |
| Token | `actions: read` on the scope job only; both callers grant it | D-013 | ADR-001 (#6303), amended nan-025 ADR-003 (#6311) |
| Verdict and record | Third green row, marker `CARRIED`, `carry` and `run_attempt` in `t1-gates.json` v2 | D-014 | nan-025 ADR-010 (#6285) |
| Readers on `main` | Shortened run judged by its source; state `unproven-source` | D-014, D-022 | nan-031 ADR-006 (#6310) |
| Scope gate | All or nothing; proven code skips every gate; compared commit only from a proven source | SR-17 | nan-031 ADR-002 (#6283) |
| Gate 3c evidence | `t1-evidence` checks and cites the source | D-005, D-018 | nan-025 ADR-014 (#6288) |
| Cache saves | Unchanged | D-007 | nan-032 ADR-003 (#6234) |
| Allowlist | Add `product/process-findings/**` only; macOS scope changes in that one case | D-017 | nan-031 ADR-002 (#6283) |
| Not changed | Cancellation (D-008), `t1-macos.yml` (D-009; evidence reads only T1, D-037; the allowlist exception for macOS scope is D-036), no build for `main` commits (D-019) | register | nan-025 ADR-014 (#6288) for D-009 |
| Accepted residual | Branch caches not cross-checked on `main` | D-016 | — |
| Accepted residual | A run created more than 7 days ago, re-run now and failing on the same code, does not disqualify; no test | D-030 | ADR-002 (#6308) |
| Accepted residual | Evicted `main` caches stay cold until a manual dispatch | D-031 | ADR-005 (#6309) |

The amended ADRs (#6283, #6285, #6288, #6310, #6311) are already live, with `[nan-033]` parts marked as not in force until merge. They cite superseded ids #6276, #6280 and #6281; `context_get` resolves them.

## Source Rules (summary; full text ADR-002 (#6308) and specification Q1 to Q7)

| # | Rule |
|---|------|
| Q1 | `t1.yml`, this repository, event `push` or `workflow_dispatch` |
| Q2 | Latest attempt completed with success; `runKind` full; no `classifyJobs` blocker |
| Q3 | `t1-gates.json` readable, well formed, says `full`, agrees with run and jobs |
| Q4 | Same code: source commit readable and `t1-range.sh` reports no code change. An equal tree id alone is not enough (D-025). Ancestry irrelevant |
| Q5 | Age at most 7 days from the earliest gate-job start; lookup judges now, readers as of the shortened run |
| Q6 | No disqualifying run on the same code, created within 7 days of the moment of judging, judged as of now |
| Q7 | If HEAD needs the full negative proof, the source has `full_proof: true` |

- Gate jobs: registry `gating` and `warn` jobs without `t1-verdict`.
- Attempt conclusion: `success` never counts; `cancelled` or unfinished counts only with a gate job concluded other than `success`, `skipped`, `cancelled`; any other value counts unless every gate job is listed as `skipped`.
- An attempt is older only if finished and its end (latest gate `completed_at`, else `updated_at`) lies before the source's earliest gate start.
- A run whose latest attempt passed does not disqualify, also after a failed earlier attempt (D-029). A run is never its own source.
- Commit missing only on `not our ref <sha>`: missing source refused, missing failed run counts as same code. Other fetch failures: full run (lookup), exit 2 (reader). Never `--depth`.
- Completeness: one list of runs created from 7 days before the moment of judging until now; all pages, unique ids match `total_count`, current (or shortened) run present; ranges of 1,000 or more split. Older runs are not searched (D-030).
- Evaluation order: origin, content, result, age, disqualifying runs, record; newest first; stop the search at the first candidate failing on a disqualifying run.

## Files to Create/Modify

| Path | Change | Comp |
|------|--------|------|
| `.github/workflows/t1-jobs.yml` | `carry` step, `code` and `carry` outputs, scope permissions | C1 |
| `.github/workflows/t1.yml`, `t1-pr.yml` | Caller job `t1` grants `contents: read`, `actions: read` | C1 |
| `justfile` | Recipe `t1-carry` (`[linux]`): `bash scripts/ci/t1-carry.sh` | C1 |
| `scripts/ci/t1-carry.sh`, `t1-carry.js` (new) | Time limit wrapper and lookup | C2 |
| `scripts/ci/t1-source.js` (new, pure), `t1-source-io.js` (new) | Rules; fact collection | C3 |
| `scripts/ci/t1-gh.js`, `t1-runs.js` | Error policy and call limit, run rows, attempts, `parseCarry`, `gateIds`, kind `carried` | C4 |
| `scripts/ci/change-base.sh` | Add `match_paths` | C5 |
| `scripts/ci/t1-paths.sh` (new) | Internal path question between two commits | C5 |
| `scripts/ci/negative-proof-scope.sh` | Use `match_paths`, same output and policy | C5 |
| `scripts/ci/t1-range.sh` | Header comment (callers) | C5 |
| `scripts/ci/rust-cache-paths.txt` (new) | Cache-key input patterns | C5 |
| `scripts/ci/t1-verdict.js` | Green row, attempt check, manifest fields, summary | C6 |
| `scripts/ci/t1-evidence.js` | Check and cite the source | C7 |
| `scripts/ci/t1-main-status.js` | Judge a shortened run by its source | C8 |
| `scripts/ci/noncode-paths.txt` | One line `product/process-findings/**` | C9 |
| `.claude/agents/uni/uni-validator.md:151`, `.claude/protocols/uni/uni-delivery-protocol.md:398` | Apply the wording approved in D-032, exactly | C10 |
| `scripts/ci/test-support/gh-stub.js` | Paging, `total_count`, status filters, `filter=all`, `carriedRun()`, `hang` mode | C11 |
| `scripts/ci/test/{source,carry,verdict-carry,evidence-carry,workflow-carry}.test.js` (new), `main-status.test.js` | New cases | C11 |
| `scripts/ci/test/scope.test.js` | One allowlist line in SC-19 only | C11 |
| `scripts/ci/test/prune.test.js` | One new case for AC-23; existing cases unchanged | C11 |

`t1-scope.sh`, `t1-macos.yml` and `t1-registry.json` do not change. No job is added. No Rust file changes.

`rust-cache-paths.txt` (git `:(glob)`): `**/Cargo.toml`, `**/Cargo.lock`, `**/.cargo/**`, `**/rust-toolchain`, `**/rust-toolchain.toml`, `justfile`, `.github/workflows/t1-jobs.yml`, `.github/actions/**`, `scripts/ci/ci-env.sh`, `scripts/ci/model.lock` (D-024). The first nine are derived from `Swatinem/rust-cache` v2.9.3 (d1527c8f); the last is the model cache key. Ten patterns.

## Approved Process Wording (C10, D-032)

Verbatim from SPECIFICATION "Proposed process wording". Replace each current text with the proposed text; the shared rule ("exit 0 is the pass") does not change.

### `.claude/agents/uni/uni-validator.md`, line 151

Current:

```
   - `just t1-evidence` → attach output (run ID, attempt, every cell; verdict success on `headSha` = HEAD; every gating cell in the T1 registry success (Linux and Windows)). No run on HEAD, SHA mismatch, missing cell, or non-success gating cell = FAIL (blocker). A macOS result is never a missing cell.
```

Proposed:

```
   - `just t1-evidence` → run it fresh on the current HEAD and attach output (run ID, attempt, every cell; T1 verdict success on `headSha` = HEAD; every gating cell in the T1 registry success (Linux and Windows)). If the run on HEAD was shortened, the output cites an earlier full run as the evidence. That run's SHA may differ from HEAD: accept it only if the command exits 0 and names HEAD, the confirming run on HEAD and the cited run. No run on HEAD, a cited SHA that differs from HEAD in any other case, missing cell, or non-success gating cell = FAIL (blocker). A macOS result is never a missing cell.
```

### `.claude/protocols/uni/uni-delivery-protocol.md`, line 398

Current:

```
    - Run `just ci-pr` and `just t1-evidence` on HEAD; both must pass, `t1-evidence` under the shared rule (blockers: no run, SHA mismatch, missing cell, non-success gating cell, `gh` unauthenticated)
```

Proposed:

```
    - Run `just ci-pr` and `just t1-evidence` fresh on the current HEAD; both must pass, `t1-evidence` under the shared rule (blockers: no run on HEAD, SHA mismatch, missing cell, non-success gating cell, `gh` unauthenticated). A cited SHA that differs from HEAD is not a mismatch when `t1-evidence` exits 0 and names HEAD, the confirming run on HEAD and the earlier full run it cites
```

## Data Structures

| Structure | Shape |
|-----------|-------|
| `carry` (step and job output) | one-line JSON `{"run_id":int,"attempt":int,"sha":"<40 hex>","decided_attempt":int}` or empty |
| Job output `code` | `true` \| `false` \| `carried`; expression `steps.carry.outputs.carry != '' && 'carried' \|\| steps.classify.outputs.code` |
| `t1-gates.json` v2 | adds `run_attempt: int\|null`, `carry: object\|null`; `outcome` and `scope.code` add `carried` |
| `RunRow` | `{databaseId, attempt, status, conclusion, event, headSha, headBranch, treeId, path, repo, headRepo, createdAt, startedAt, updatedAt, url}` |
| Attempt | `{attempt, status, conclusion, updatedAt, jobs}` |
| `ctx` | `{gh, registry, sha, asOfMs, selfId, needsProof}` |

## Function Signatures

| Interface | Behavior |
|-----------|----------|
| `parseCarry(text\|object)` | `{run_id, attempt, sha, decided_attempt}` or `null` |
| `gateIds(registry)` | gate job ids |
| `manifestAgrees(g, run, kind)` | `kind` adds `'carried'` (event `push` only) |
| `runKind`, `classifyJobs`, `select` | unchanged |
| `reader(gate, {onError, timeoutMs} = {})` | defaults unchanged; lookup passes a throwing `onError`, 30 s per call |
| `gh.runRows({from, to})` | `RunRow[]`, complete or `onError` |
| `gh.allJobs(id)`, `gh.attempts(id, count)` | jobs of every attempt; one entry per attempt |
| `originProblem(row)`, `resultProblem(jobs, registry)`, `ageProblem(jobs, registry, asOfMs)`, `recordProblem(manifest, row, needsProof)` | `null` or fixed-text reason |
| `earliestGateStart(jobs, registry)` | ms, or `null` |
| `disqualifies(attempts, registry, sinceMs)` | boolean |
| `earlierAttemptRanGates(allJobs, attempt, registry)` | boolean; `true` if an attempt is missing |
| `fetchCommits(shas)` | `{missing: sha[]}`; other failures to `onError` |
| `findSource(ctx)` | `{source, carry}` or `{reason}` |
| `checkSource(ctx, carry)`, `checkShortened(ctx, run)` | `{ok, reason, source, jobs, manifest}` |
| `match_paths <list-file> <base> <head> <out-file>` | sets `MP_KIND` `hit`, `none`, `error` |
| `t1-paths.sh <list-name> <base> <head>` | two known list names; NUL-separated `hit=true\|false` and paths; exit 2 on error |

## Behavior Contracts

- **Lookup wrapper.** `carried=false` unless event `push`, `T1_BASE` is a SHA and `GITHUB_SHA` equals HEAD. `timeout --kill-after=5 <limit> node t1-carry.js` with stdout to a file, never `$( )`. Publish only after exit 0, one line, valid shape. Always exit 0 with `T1-GATE t1-carry PASS carried=<true|false>`; the reason for `false` also goes to the run summary. `T1_CARRY_LIMIT_S` honoured only as integer 1 to 120. Step: `continue-on-error: true`, `timeout-minutes: 3`.
- **Lookup order.** Earlier attempt ran a gate: full. On `main`, cache-key path changed: full. Compute `needsProof`. `findSource` (print up to 20 rejections). On `main` when shortened, warn "caches may be cold, dispatch T1" if the newest run on `event.before` did not succeed.
- **Verdict.** Green `carried` only if scope success, complete `carry`, base SHA, event `push`, `decided_attempt` = `GITHUB_RUN_ATTEMPT`, every gate skipped. Marker `T1-GATE t1-verdict CARRIED source=<id> attempt=<n> source_sha=<sha> sha=<HEAD>`. Attempt mismatch only: `scope result is from attempt <n>; use "Re-run all jobs" or dispatch T1`. No API call.
- **`checkShortened`.** Manifest agrees as `carried` with `run_attempt` and `decided_attempt` equal to the live attempt; recorded base passes ADR-004; no earlier attempt ran a gate; `checkSource` with age as of the scope job start. Source re-run since citation: judge the live attempt, print both.
- **`t1-evidence`.** Exit 0 lists the source cells and prints `T1-GATE t1-evidence PASS run=<source> attempt=<n> sha=<source sha> head=<HEAD> confirmed_by=<run> ci_machinery=<state>`. Rule not met exit 1; check impossible exit 2; both name the fix. `carried` with `T1_EVIDENCE_FORK=1` refused.
- **`t1-main-status`.** A shortened run is the answer, never passed over; green or `FAIL unproven-source`. Ancestry, tip and untested-code checks use the shortened run's SHA.
- **Readers, shortened versus scope-skip.** Same job list; the manifest separates them; agreement with neither is today's exit 1 / `incomplete`.

## Constraints

- `t1 / t1-verdict` stays the only required check, same name, always reports.
- No new way to get green on an untested code change.
- Verdict `needs` equals the registry's jobs.
- No `pull_request_target`, no secrets, read-only token. Token passed only to the `carry` step.
- CI logic only through `just` recipes; no `${{` inside `run:`.
- `change-base.sh` keeps the only allowlist parser and classifier; `t1-range.sh` stays internal.
- `.github/**`, `scripts/ci/**`, `justfile` stay always-code.
- Scope job limit stays 5 minutes.
- Main branch name stays in its pinned places; `T1_MAIN` comes from `t1-runs.js`.
- API text, record fields and file names are untrusted: validate before use, print via `oneLine` / `escName`.
- New scripts under 300 lines each; `scope.test.js` does not grow beyond the SC-19 line; file a follow-up issue for splitting its `NP-*` cases.
- Extend existing test helpers; existing full-run and scope-skip tests pass unmodified apart from new fixture fields.
- Agent, skill and protocol text changes only at the two C10 places, with the wording approved in D-032.

## Dependencies

- GitHub Actions REST API, `gh` CLI, git, `timeout`; `Swatinem/rust-cache` v2.9.3 key rules. No new crates or npm packages.
- ADRs binding and unchanged: #6105 (stand-in main), #6117 (prune), #6234.
- #1066 (nan-027) must not expect a T1 build per `main` commit; #1068 (nan-029) triggers a review of the 7 day limit.

## Proof Plan (C12, ARCHITECTURE section 12)

- This PR: full run (wait for `latency` to finish), docs-only commit shortened, second docs-only commit (same source), `just t1-evidence`, "Re-run all jobs", `t1-verdict` alone (red) then all jobs, dispatch, code commit (full).
- Stand-in `canary/nan-033-main`: own full run first; merge of a PR whose head was shortened, **PR branch deleted before the lookup runs**; cache-key merge (full); docs commit with retired command form (red); `just t1-main-status`.
- Canary with a failing lookup: gates run, check green.
- Record lookup step times (hit, miss, miss with failures) against the 15 to 35 s estimate.
- Gate 3c of this feature runs on a docs-only HEAD under the approved wording.

**Unproven until real runs:** `actions: read` allows the `t1-gates` download; unauthenticated `git fetch <sha>` in the scope job; lookup time; time limit with a hanging grandchild (fixture); fork PR start (stays unproven at merge). AC-25, AC-26 and the fork PR start go into the PR checklist (D-035). This PR's own merge runs in full.

## Acceptance Criteria

Same ids, text and types as ACCEPTANCE-MAP.md, which adds the verification detail; `SCOPE.md` holds the full criteria.

| AC | Criterion | Type |
|----|-----------|------|
| AC-01 | Docs-only push on a same-repo PR branch after a qualifying source runs no gating, warn or report-only job; verdict green | shell |
| AC-02 | Push to `main` with proven code runs only `scope` and `t1-verdict`, green, also behind a shortened PR head; a Rust cache-key or `model.lock` change gives a full run | test |
| AC-03 | Shortened run records source id, attempt, SHA and own SHA in log, summary and record | test |
| AC-04 | A shortened run or scope-skip is never a source | test |
| AC-05 | `one-method-guard` runs on HEAD in every shortened run; violation is red | manual |
| AC-06 | Any non-allowlisted difference gives a full run | test |
| AC-07 | Full run (never red or shortcut) for missing, failed, cancelled, incomplete, running, disqualified (runs of the last 7 days), too old, unrecorded, unreadable source, API or git failure | test |
| AC-08 | Fork, other workflow or other event is never a source; fork PRs never shortened | test |
| AC-09 | Dispatch always full; nothing forces a shortened run or picks its source | test |
| AC-10 | Verdict green for `carried` only with scope success, complete source, all gates skipped | test |
| AC-11 | `t1-evidence` checks every source rule, exits 0, cites source, cells, both SHAs, confirming run | test |
| AC-12 | `t1-evidence` fails if any check fails, including a later disqualifying run | test |
| AC-13 | `t1-main-status` answers from the source, prints both; later failure red until a dispatch or a passing re-run of the failed run; unproven never green nor passed over | test |
| AC-14 | Full-run and scope-skip results unchanged in all three readers | test |
| AC-15 | Part (a) on real runs: full, docs-only shortened, code commit full | manual |
| AC-16 | Part (b) on a stand-in main, including a merge with a shortened PR head | manual |
| AC-17 | Stand-in: a change to a Rust or model cache-key input (`scripts/ci/model.lock` included) runs full despite an equal-content source | manual |
| AC-18 | ADRs #6228, #6225, #6101, #6080, #6078 amended; #6234 unchanged | file-check |
| AC-19 | If HEAD needs the full negative proof, a source without `full_proof: true` is rejected by lookup and `t1-evidence` | test |
| AC-20 | Lookup has its own limit under 5 minutes; expiry gives a full run, not red | test |
| AC-21 | `actions: read` for the scope job only; others `contents: read`; fork PRs still start | test |
| AC-22 | A source within age as of the shortened run does not go stale for readers | test |
| AC-23 | `product/process-findings/**` plus allowlisted paths is non-code and pruned | test |
| AC-24 | Process wording accepts a differing cited SHA, still requires fresh `t1-evidence`; wording approved in D-032 | grep |
| AC-25 | First qualifying real merge is shortened on `main`; `just t1-main-status` answers from the source | manual |
| AC-26 | First real `main` push changing a cache-key input (`scripts/ci/model.lock` included) runs full and saves the Rust or model caches whose key changed | manual |
| AC-27 | Re-running a shortened run never gives green from a source currently refused | test |
| AC-28 | Scope-only failure or cancel without failed gate does not disqualify | test |

## Top Risks

R-01 (source rule missing or wrong: false green) and R-04 (lookup makes the check red or partial) are Critical. High: R-02, R-03, R-05, R-07, R-08, R-09, R-12, R-13, R-14. Each false-green case needs a test seen red with its rule removed (NFR-04).

## NOT in Scope

Per-gate reuse; any change to the required check; shortened runs for fork PRs or `t1-macos.yml`; cache save rules; cancellation rules; a build for `main` commits; fully docs-only handling; preventing a PR from editing its own gates; runner-image drift; replacing `just ci-pr`; other allowlist lines; other process text.

## Alignment Status

ALIGNMENT-REPORT.md (after design review): 6 PASS, 0 WARN, 0 VARIANCE, 0 FAIL. V-1 to V-6, readings 1 to 9, the process wording, W-1, W-2 and W-6 are resolved by D-024 to D-035.

| Item | What | State |
|------|------|-------|
| O-1 | SCOPE's macOS constraint gained the `product/process-findings/**` exception after scope review; follows from D-017 | Closed by D-036 |
| O-2 | SCOPE wording on earlier attempts of a newer run | SCOPE now matches D-026 and D-029 |
| O-3 | Brief and acceptance map predated design review | Updated here |
| O-4 | Specification AC-13 wording on clearing a block | Specification now matches D-029 |
| O-5 | Expected saving on #1156 | Corrected on #1156 |
| W-5 | Amended ADRs of nan-025 and nan-031 are live, `[nan-033]` parts not in force until merge | Standing: the architect removes them if the feature is dropped |

Unproven until delivery: `actions: read` download (UA-1), lookup time (UA-2), fetch of a commit on no branch in the scope job (UA-4). If UA-4 fails, merges to `main` run in full and part (b) has no benefit.

## Glossary of Cited Ids

AC: acceptance criteria; D: `DECISIONS.md`; C1 to C12: Component Map.

| Id | Meaning |
|----|---------|
| Q1 to Q7 | Source rules, table "Source Rules" above |
| R-01 | A source rule is missing, wrong or bypassed: false green |
| R-02 | A failure is hidden because only a run's latest attempt is read |
| R-03 | Incomplete or stale run list misses a newer failure |
| R-04 | Lookup error, hang or partial output makes the check red or shortens the run |
| R-05 | Permission change stops runs from starting, or does not allow the record download |
| R-07 | A re-run gives green from an old decision |
| R-08 | Verdict accepts a contradictory or incomplete `carried` result |
| R-09 | Negative-proof need judged from a wrong base |
| R-12 | `t1-evidence` cites an unchecked source or refuses a valid one |
| R-13 | `t1-main-status` is green on an unproven shortened run, or passes over it |
| R-14 | Times misread: wrong job for age, source younger than the shortened run, missing times |
| SR-13 | Negative-proof check is empty on `main`, where the merge-base is HEAD (ADR-004) |
| SR-17 | Comparing branch to branch reopens the base choice of nan-031 ADR-002; compared commit comes only from a proven source |
| NFR-04 | Every false-green case has its own test that fails if the rule is removed |
| UA-1 | Unproven: `actions: read` allows the `t1-gates` download and run and job lists |
| UA-2 | Unproven: a lookup takes 15 to 35 s |
| UA-4 | Unproven: unauthenticated `git fetch <sha>` works in the scope job, also for commits on no branch |
| SC-19 | Existing test in `scope.test.js` that pins the exact allowlist |
| PL-SHIP | Capability "Proven change delivery" (Unimatrix #6049) |
| O-1 to O-5 | Open items of ALIGNMENT-REPORT.md, table "Alignment Status" |
| V-1 to V-6 | Variances of ALIGNMENT-REPORT.md, resolved by D-025 to D-031 |
| W-1, W-2, W-5, W-6 | Warnings of ALIGNMENT-REPORT.md: fork PR start unproven; unrequested additions; ADRs live before merge; reading 9 described as settled early |
