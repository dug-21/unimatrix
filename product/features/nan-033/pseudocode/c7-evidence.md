# C7 — Evidence reader

File: `scripts/ci/t1-evidence.js`. ADR #6288, D-005, D-014, D-022.

## Purpose

For a HEAD whose run was shortened, check the named source with C3 and cite it. Full-run and scope-skip results stay as they are.

## Changes in `main()`

```
unchanged up to: kind = runKind(jobs, registry); print macosLine

if kind === 'scope-skip' and no blockers:
  found = gh.manifest(id)                                   # read once, handed on
  if found.error:                                           # scope-skip and shortened look the same without it
    if run.event === 'push' and run.headBranch === T1_MAIN:                 # D-039: exit 1 stays
      lib.fail(GATE, 'main-skip', `a skipped push to ${T1_MAIN} is not evidence; run: just t1-main-status; record not downloadable; dispatch T1`)
    lib.error(GATE, 'manifest', lib.oneLine(`${found.error}; dispatch T1`)) # FR-19
  if found.manifest and found.manifest.outcome === 'carried':
    carriedPath({run, info, jobs, found, head, registry, machinery})        # always exits
  scopeSkipPath(run, attempt, head, found)                  # always exits
```

`scopeSkipPath` gets `found` instead of downloading. Its own order stays: main-skip check first, then `requireManifest`.

Without the record a scope-skip and a shortened run look the same, so `t1-evidence` cannot say which it is:
- Off the main branch: exit 2 as today; the message now names the dispatch.
- On the main branch: exit 1 `main-skip` as today; the message adds `record not downloadable; dispatch T1` (D-039). With a readable `scope-skip` record the message is today's. No scope-skip result changes (AC-14).

## `carriedPath`

```
if T1_EVIDENCE_FORK === '1': lib.fail(GATE, 'fork', 'a fork PR run is never shortened')
requireManifest(found, run, 'carried')                      # exit 1 if it disagrees with the job list

# Every tool error from here on names the way out.
src = reader(GATE, {onError: (check, detail) => lib.error(GATE, check, `${detail}; retry, or dispatch T1`)})
res = checkShortened({gh: src, registry, sha: head, selfId: run.databaseId},
                     {...run, attempt: info.run_attempt, jobs, manifest: found.manifest})
cited = found.manifest.carry
if !res.ok:
  lib.fail(GATE, 'source', lib.oneLine(`${res.reason}; source=${cited.run_id} confirmed_by=${run.databaseId} sha=${head}; dispatch T1`))

s = res.source
console.log(`run ${run.databaseId} on HEAD ran no gate; the evidence is run ${s.databaseId} attempt ${s.attempt} sha=${s.headSha}`)
if s.attempt !== cited.attempt: console.log(`cited attempt ${cited.attempt}, now attempt ${s.attempt}`)
for r of classifyJobs(res.jobs, registry).rows: print as on the full path
console.log(durationLine({info: {run_attempt: s.attempt, run_started_at: s.startedAt}, jobs: res.jobs, manifest: res.manifest}))
lib.pass(GATE, `run=${s.databaseId} attempt=${s.attempt} sha=${s.headSha} head=${head} confirmed_by=${run.databaseId} ci_machinery=${machinery.state}`)
```

- `requireManifest` handles `carry`, `run_attempt` shape and the event through `manifestAgrees`; a `run_attempt` that differs from the live attempt is refused in `checkShortened`.
- `databaseId` types: compare run ids as numbers after `parseCarry`; `gh run list` and `toRow` both give numbers.
- The `CI machinery` line is printed before any lookup, as today, so it also appears on every failure.
- Header comment: add the shortened run and its exit 0.

## Error handling

| Case | Exit |
|---|---|
| Rule not met, missing source commit, disagreeing record or attempt, bad base | 1, `source` or `manifest` |
| `git fetch` failure, API error, incomplete list | 2, names the dispatch |
| Record of the source, or of a run on HEAD off the main branch, not downloadable | 2, names the dispatch |
| Record of a skipped-looking push to the main branch not downloadable (D-039) | 1, `main-skip`, adds `record not downloadable; dispatch T1` |
| Fork mode with a `carried` record | 1, `fork` |

A stale `origin/<main>` is exit 1 and its reason names `git fetch origin <main>` (ADR-004).

## Key test scenarios

- Exit 0 with a green shortened run: marker with both SHAs and `confirmed_by`, every source cell, duration line, machinery and macOS lines.
- One green shortened run per broken rule Q1 to Q7: exit 1.
- Disqualifying run after the shortened run: exit 1. Its passing re-run: exit 0. A dispatch on HEAD: exit 0 on the new full run.
- Read 30 days later: exit 0. Source record gone: exit 2.
- Record of the shortened run gone: on a branch exit 2, names the dispatch; on the main branch exit 1 `main-skip` with `record not downloadable; dispatch T1`.
- Recorded base unknown to the remote: exit 1. Remote unreachable while the base is fetched: exit 2.
- Source re-run completely after the shortened run: exit 0, both attempts printed. The same, failed or running: exit 1.
- HEAD on the main branch: works, with the recorded base.
- Every existing evidence test unchanged.
