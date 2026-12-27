# C7 — Evidence reader

File: `scripts/ci/t1-evidence.js`. ADR #6288, D-005, D-014, D-022.

## Purpose

For a HEAD whose run was shortened, check the named source with C3 and cite it. Full-run and scope-skip results stay as they are.

## Changes in `main()`

```
unchanged up to: kind = runKind(jobs, registry); print macosLine

if kind === 'scope-skip' and no blockers:
  found = gh.manifest(id)                                   # read once, handed on
  if found.error:                                           # FR-19: the run may be shortened, also on the main branch
    lib.error(GATE, 'manifest', lib.oneLine(`${found.error}; dispatch T1`))
  if found.manifest and found.manifest.outcome === 'carried':
    carriedPath({run, info, jobs, found, head, registry, machinery})        # always exits
  scopeSkipPath(run, attempt, head, found)                  # always exits
```

`scopeSkipPath` gets `found` instead of downloading. Its own order stays: main-skip check first, then `requireManifest`.

Without the record a scope-skip and a shortened run look the same, so `t1-evidence` cannot say which it is:
- Off the main branch: exit 2 as today; the message now names the dispatch.
- On the main branch: exit 2 naming the dispatch, instead of today's exit 1 `main-skip`. With a readable `scope-skip` record it stays exit 1 `main-skip`. Never exit 0 in either case. This is the one deliberate change to a scope-skip result; no existing test covers it.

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
| Record of the source, or of the run on HEAD, not downloadable (main branch included) | 2, names the dispatch |
| Fork mode with a `carried` record | 1, `fork` |

A stale `origin/<main>` is exit 1 and its reason names `git fetch origin <main>` (ADR-004).

## Key test scenarios

- Exit 0 with a green shortened run: marker with both SHAs and `confirmed_by`, every source cell, duration line, machinery and macOS lines.
- One green shortened run per broken rule Q1 to Q7: exit 1.
- Disqualifying run after the shortened run: exit 1. Its passing re-run: exit 0. A dispatch on HEAD: exit 0 on the new full run.
- Read 30 days later: exit 0. Source record gone: exit 2.
- Record of the shortened run gone, HEAD on a branch and on the main branch: exit 2, names the dispatch.
- Recorded base unknown to the remote: exit 1. Remote unreachable while the base is fetched: exit 2.
- Source re-run completely after the shortened run: exit 0, both attempts printed. The same, failed or running: exit 1.
- HEAD on the main branch: works, with the recorded base.
- Every existing evidence test unchanged.
