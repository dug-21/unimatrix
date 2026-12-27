# C3 — Rule set

Files (new): `scripts/ci/t1-source.js` (pure), `scripts/ci/t1-source-io.js` (facts). ADR-002 #6308, ADR-003 #6277, ADR-004 #6278.

## `t1-source.js`: no process, file or clock access

```
MAX_AGE_MS = 7 * 24 * 3600 * 1000
WORKFLOW = '.github/workflows/t1.yml'
HARMLESS = {success, skipped, cancelled}
ms(text) = typeof text === 'string' ? Date.parse(text) : NaN

gateJobs(jobs, registry):       # Map id -> Job[], one entry for every gate id, [] if not listed
  ids = gateIds(registry); group jobs by jobId(job.name); ignore other ids
cellCount(registry, id) = registry job's cells.length
```

### Rules, each returns `null` or a fixed-text reason

```
originProblem(row):                                                        # Q1
  row.path !== WORKFLOW                         -> 'not a t1.yml run'
  !row.repo or row.headRepo !== row.repo        -> 'run is from another repository'
  row.event not push | workflow_dispatch        -> 'event is not push or workflow_dispatch'

statusProblem(row):                                                        # Q2, row part, no call
  row.status !== 'completed'                    -> 'run is still running'
  row.conclusion !== 'success'                  -> 'latest attempt did not succeed'

resultProblem(jobs, registry):                                             # Q2, job list
  runKind(jobs, registry) !== 'full'            -> 'not a full run'        # scope-skip and shortened end here
  classifyJobs(jobs, registry).blockers.length  -> 'job list has blockers'

earliestGateStart(jobs, registry):
  for every gate id: list empty -> null
  times = ms(started_at) of every gate job; any NaN -> null
  return min(times)

ageProblem(jobs, registry, asOfMs):                                        # Q5
  start = earliestGateStart(...)
  start === null                                -> 'a gate job has no usable start time'
  asOfMs - start > MAX_AGE_MS                   -> 'older than 7 days'     # exactly 7 days is accepted
  # A start after asOfMs is no problem here: a cited source may be re-run later (D-029).
  # findSource refuses it for the lookup.

recordProblem(manifest, row, needsProof):                                  # Q3, Q7
  !manifestAgrees(manifest, row, 'full')        -> 't1-gates.json does not agree with the run'
  needsProof and manifest.full_proof !== true   -> 'source has no full negative proof'
  # manifest.run_attempt is not compared (D-038): a latency-only re-run leaves it at 1.
```

### Disqualifying attempts (Q6)

```
finished(a) = a.status === 'completed'           # ADR-002: "none yet" means an unfinished status, not a missing conclusion

failed(a, registry):
  groups = gateJobs(a.jobs, registry); all = every listed gate job
  if finished(a) and a.conclusion === 'success': return false
  if !finished(a) or a.conclusion === 'cancelled':
    return all.some(j => j.conclusion and !HARMLESS.has(j.conclusion))     # no conclusion yet is not a failure
  # failure, timed_out, startup_failure, any unknown value, and null or '' on a completed attempt
  return !(every group is non-empty and every job in it is 'skipped')

endOf(a, registry):                              # ms, or NaN if unknown
  for [id, list] of gateJobs(a.jobs, registry):
    if list non-empty and all skipped: continue          # an unexpanded matrix is one skipped job
    if list.length < cellCount(id): return ms(a.updatedAt)
    for j of list not skipped: t = ms(j.completed_at); NaN -> return ms(a.updatedAt); keep the maximum
  return maximum, or ms(a.updatedAt) if none ran

disqualifies(attempts, registry, sinceMs):
  return attempts.some(a => failed(a) and !(finished(a) and endOf(a) < sinceMs))    # NaN < x is false: counts

earlierAttemptRanGates(allJobs, attempt, registry):
  for n in 1 .. attempt-1:
    jobs = allJobs where run_attempt === n
    if none: return true
    if any gate job of jobs has conclusion !== 'skipped': return true
  return false
```

## `t1-source-io.js`

Every function takes the caller's policy through `gh` (C4): `gh.run` and `gh.fail` do not return on an error, `gh.exec` returns the raw result under the same time limit.

### Git and script questions

```
hasCommit(gh, sha) = gh.exec('git', ['cat-file', '-e', `${sha}^{commit}`]) -> status 0
                     (result.error -> gh.fail('git', ...))

fetchCommits(shas, gh) -> {missing}:
  want = distinct shas that match SHA_RE and are not in the clone
         (a value that does not match -> gh.fail('git', 'malformed commit id'))
  if none: {missing: []}
  console.error(`fetching ${want.length} commit(s) not in the clone: ${want.join(' ')}`)      # evidence for UA-4 (C12)
  fetch = (list) => gh.exec('git', ['-c', 'maintenance.auto=false', 'fetch', '--no-tags', '--no-write-fetch-head',
            'origin', ...list], {env: {...process.env, LC_ALL: 'C', GIT_TERMINAL_PROMPT: '0'}})
  # Never --depth. maintenance.auto: a detached gc would leave the process group.
  if fetch(want) succeeds: missing = []
  else for each sha of want not in the clone now:
    r = fetch([sha])
    if r ok: continue
    if !r.error and r.stderr matches `(^|\s)not our ref <this sha>(\s|$)`: missing.push(sha)
    else gh.fail('fetch', oneLine(`cannot fetch ${sha}: <first stderr line, or time limit>`))
  every wanted sha not in missing must now satisfy hasCommit, else gh.fail('fetch', ...)
  return {missing}

nulAnswer(gh, check, script, args, yes, no) -> string[]:     # shared by the two internal scripts
  r = gh.exec('bash', [path.join(__dirname, script), ...args])
  [first, ...rest] = r.stdout.split('\0')
  if r.error or status !== 0 or rest.pop() !== '': gh.fail(check, `${script} failed`)
  if first === no and rest.length === 0: return []
  if first === yes and rest.length > 0: return rest
  gh.fail(check, `unexpected ${script} output`)

codePaths(gh, from, to)              = nulAnswer(gh, 'range', 't1-range.sh', [from, to], 'code=true', 'code=false')
pathsTouched(gh, listName, base, sha) = nulAnswer(gh, 'paths', 't1-paths.sh', [listName, base, sha], 'hit=true', 'hit=false')
```

`codePaths` replaces the copy in `t1-main-status.js` (C8), with the same `range` check id.

### Run list

```
runList(ctx):                                    # memoised per ctx
  rows = ctx.gh.runRows({from: ctx.asOfMs - MAX_AGE_MS, to: Date.now()})
  if no row has databaseId === ctx.selfId: ctx.gh.fail('list', 'run <selfId> is not in the run list')
  return rows sorted newest first (createdAt, then databaseId)
```

### Judging one candidate

```
judge(ctx, row) -> {ok, reason, stop?, unreadable?, source, jobs, manifest, start}:
  reason = originProblem(row) || statusProblem(row);                         if reason: refuse
  if row.databaseId === ctx.selfId: refuse 'a run is not its own source'

  # Q4. An equal tree id does not replace a readable commit (D-025).
  if fetchCommits([row.headSha], gh).missing includes it: refuse 'source commit does not exist'
  if codePaths(gh, row.headSha, ctx.sha).length: refuse 'code differs'

  jobs = gh.jobs(row.databaseId)
  if any job.run_attempt !== row.attempt: refuse 'source was re-run while it was read'
  reason = resultProblem(jobs, registry) || ageProblem(jobs, registry, ctx.asOfMs);   if reason: refuse
  start = earliestGateStart(jobs, registry)

  bad = disqualifyingRun(ctx, row, start)
  if bad: refuse `run <bad.id> failed on the same code<, its commit could not be read>`, stop: true

  found = gh.manifest(row.databaseId)
  if found.error: refuse oneLine(found.error), unreadable: true
  reason = recordProblem(found.manifest, row, ctx.needsProof);               if reason: refuse
  return {ok: true, source: row, jobs, manifest: found.manifest, start}

disqualifyingRun(ctx, source, sinceMs):                                      # Q6
  tree = gh.run('git', ['rev-parse', `${ctx.sha}^{tree}`]).trim()
  open = runList(ctx) without source and selfId, where
           !(status completed and conclusion success)                        # D-029
           and !(status completed and ms(updatedAt) < sinceMs)               # every attempt ended before; no call needed
  missing = fetchCommits(headSha of open rows with treeId !== tree, gh).missing
  for row of open:
    gone = missing includes row.headSha
    same = row.treeId === tree or gone or codePaths(gh, row.headSha, ctx.sha).length === 0
    if same and disqualifies(gh.attempts(row.databaseId, row.attempt), registry, sinceMs): return {id, gone}
  return null
```

The `updatedAt` filter keeps the number of calls independent of old failures (R-06 scenario 2). It is safe because an attempt's end is never after the run's last update.

### Lookup

```
findSource(ctx) -> {source, carry} | {reason}:
  rows = runList(ctx) without selfId
  prefetch: fetchCommits(headSha of rows that pass originProblem and statusProblem, gh)     # one batch
  rejected = []
  for row of rows:
    j = judge(ctx, row)
    if j.ok and j.start > ctx.asOfMs: j = refuse 'gate start is in the future'
    if j.ok:
      return {source: row, carry: {run_id: row.databaseId, attempt: row.attempt, sha: row.headSha}}
    rejected.push(`run ${id} attempt ${attempt} sha=${sha}: ${j.reason}`)
    if j.stop: break
  log rejected to stderr, at most 20, then "... and <n> more"
  return {reason: rejected.length ? `no source among <n> run(s); newest: <first reason>` : 'no earlier run in 7 days'}
```

`unreadable` is an ordinary refusal here: next candidate. Memoise the known-missing SHAs per ctx, so that `judge` does not fetch them again. `decided_attempt` is added by C2.

### Readers

```
checkSource(ctx, carry) -> Checked:
  row = runList(ctx) entry with databaseId === carry.run_id
  if none: not ok 'the named source is not a t1.yml run of the 7 days before the shortened run'
  if row.headSha !== carry.sha: not ok 'the named source has another commit'
  if row.attempt < carry.attempt: not ok 'the named source has no attempt <n>'
  j = judge(ctx, row)
  if j.unreadable: ctx.gh.fail('manifest', j.reason)                         # exit 2
  return {ok, reason, source: row, jobs, manifest}                           # source.attempt is the live attempt

checkShortened(ctx, run) -> Checked:
  # run: the `gh run list` row plus {attempt: live attempt, jobs, manifest}. ctx: {gh, registry, sha: run.headSha, selfId}
  1. m = run.manifest; carry = parseCarry(m.carry)
     !manifestAgrees(m, run, 'carried') or !carry          -> 'job list and t1-gates.json disagree'
     m.run_attempt !== run.attempt or carry.decided_attempt !== run.attempt
                                                           -> 'the source was chosen in another attempt'
  2. reason = baseProblem(ctx, run, m.scope.base);  if reason: not ok
     needsProof = pathsTouched(gh, 'negative-proof-paths.txt', base, ctx.sha).length > 0
  3. run.attempt > 1 and earlierAttemptRanGates(gh.allJobs(run id), run.attempt, registry)
                                                           -> 'an earlier attempt of the run on HEAD started gates'
  4. asOfMs = ms(started_at of the job whose id is the registry's scope job); NaN -> 'scope job has no start time'
     return checkSource({...ctx, asOfMs, needsProof}, carry)

baseProblem(ctx, run, base):                                                 # ADR-004
  if base === ctx.sha: 'recorded base is the commit itself'
  if fetchCommits([base, ctx.sha], gh).missing is not empty: 'recorded base or commit does not exist'
  isAncestor = git merge-base --is-ancestor base ctx.sha: 0 yes, 1 no, else gh.fail('git', ...)
  if no: 'recorded base is not an ancestor'
  if run.event === 'push' and run.headBranch === T1_MAIN: null
  mb = git merge-base refs/remotes/origin/<T1_MAIN> ctx.sha
       status other than 0 -> gh.fail('git', `no merge-base; run: git fetch origin ${T1_MAIN}`)
  if mb !== ctx.sha and mb !== base: `recorded base differs from the merge-base; run: git fetch origin ${T1_MAIN}`
  null
```

Exports: pure module all functions above except `ms`, `gateJobs`, `cellCount`; io module `fetchCommits`, `codePaths`, `pathsTouched`, `runList`, `findSource`, `checkSource`, `checkShortened`.

## Error handling

`missing` is a fact, not an error: a missing source is refused, a missing failure is the same code. Anything else that git, `gh` or an internal script cannot answer goes to `gh.fail`. Reasons are fixed text plus ids and validated SHAs; callers still print them through `oneLine`.

## Key test scenarios

- One broken rule at a time, in the lookup and in a reader; each case red when its rule is removed (NFR-04).
- Attempts: failed then cancelled, running, queued, passed; three attempts; all cancelled without a failed gate.
- Conclusion classes: `failure`, `timed_out`, `action_required`, `stale`, `neutral`, `null` on a completed attempt, an invented value, each with gates run and with all gates skipped; `startup_failure` before, after and without a usable `updatedAt`.
- End exactly at the source's earliest start: counts. One millisecond before: does not.
- Age at exactly 7 days and 1 s more; oldest gate a warn job; `latency` oldest is ignored; partial against complete re-run.
- Missing source commit with an equal tree id: refused. Unreachable remote: `gh.fail`. `not our ref` for another SHA: `gh.fail`. Batch with one bad SHA: the others are fetched.
- After a lookup: clone not shallow, refs and `FETCH_HEAD` unchanged.
- Base equal to the commit, no ancestor, missing, differing from the merge-base.
