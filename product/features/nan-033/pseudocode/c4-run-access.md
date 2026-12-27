# C4 — Run access

Files: `scripts/ci/t1-gh.js`, `scripts/ci/t1-runs.js`. ADR-002 #6308.

## `t1-gh.js`

### Policy and time limit

```
reader(gate, {onError, timeoutMs} = {}):
  fail = onError || ((check, detail) => lib.error(gate, check, detail))      # never returns
  limit = timeoutMs ? {timeout: timeoutMs, killSignal: 'SIGKILL'} : {}
  # SIGKILL: spawnSync waits for the child, so one that ignores TERM would outlive the limit.
  exec = (cmd, args, opts = {}) => spawn(cmd, args, {...limit, ...opts})
```

- Replace every `lib.error(gate, ...)` inside `reader` with `fail(...)`, and every `spawn(...)` with `exec(...)`. That includes `manifest()` and `auth()`, which call `spawn` directly today.
- `fail` must not return. Keep `return fail(...)` where a value is expected.
- Without options, behaviour is as today: exit 2, no limit. `ci-cache.js`, `t1-evidence.js`, `t1-main-status.js` stay on the defaults.
- `run()` names a timeout: if `r.error.code === 'ETIMEDOUT'`, the detail says `timed out`.
- `manifest()` keeps `{error}` for a failed download and `{manifest: null}` for text that is not JSON. Before reading, it checks the untrusted file:

```
st = fs.lstatSync(<dir>/t1-gates.json)          # lstat: a symlink is not followed
!st.isFile() or st.size > 1 MiB  -> {manifest: null}
```

  Missing file: `{manifest: null}`, as today. The download itself is bounded by the call limit in the lookup only.

### New members

```
raw(url, what):                                 # one JSON object, no --jq: tests then run the real mapping
  o = parse(run('gh', ['api', url]), what)
  not a plain object -> fail('json', `${what} is not an object`)

toRow(r):                                       # API run -> RunRow; every field is untrusted
  row = {
    databaseId: r.id, attempt: r.run_attempt, status: r.status, conclusion: r.conclusion, event: r.event,
    headSha: r.head_sha, headBranch: r.head_branch, treeId: r.head_commit?.tree_id if SHA_RE matches, else null,
    path: r.path, repo: r.repository?.full_name ?? null, headRepo: r.head_repository?.full_name ?? null,
    createdAt: r.created_at, startedAt: r.run_started_at, updatedAt: r.updated_at, url: r.html_url }
  databaseId and attempt must be safe integers >= 1, headSha must match SHA_RE
     -> otherwise fail('json', 'malformed run row')            # dropping a row could hide a failure
  return row

runRows({from, to}):                            # ms; both ends included; whole seconds, from down, to up
  list = (a, b):
    page = (n) => raw(`repos/{owner}/{repo}/actions/workflows/t1.yml/runs?created=${iso(a)}..${iso(b)}&per_page=100&page=${n}`, 'gh api runs')
           check: total_count is an integer >= 0 and workflow_runs is a list of objects
    first = page(1); total = first.total_count
    if total >= 1000:                           # the API serves at most 1,000 rows of a filtered list
      if a === b: fail('list', '1,000 or more runs in one second')
      mid = a + floor((b - a) / 2)
      return [...list(a, mid), ...list(mid + 1, b)]
    rows = first rows, then page(2 .. ceil(total / 100)); a differing total_count -> fail('list', 'run list changed while it was read')
    unique ids !== total or rows.length !== total -> fail('list', `run list incomplete: ${unique} of ${total}`)
    return rows.map(toRow)
  rows = list(floor(from / 1000), ceil(to / 1000))
  a repeated id across ranges -> fail('list', ...)
  return rows
  # iso(s): new Date(s * 1000).toISOString() without milliseconds, ending in Z

JOB_FIELDS = the projection jobs() uses today, moved to one constant
jobList(url) = the paginated call and line parser of jobs() today
jobs(id)    = jobList(`.../runs/${id}/jobs?filter=latest&per_page=100`)      # unchanged call
allJobs(id) = jobList(`.../runs/${id}/jobs?filter=all&per_page=100`)

attempts(id, count):
  for n in 1 .. count:
    a = raw(`.../runs/${id}/attempts/${n}`, 'gh api attempt')
    a.run_attempt !== n -> fail('json', 'attempt does not match')
    push {attempt: n, status: a.status, conclusion: a.conclusion, updatedAt: a.updated_at,
          jobs: jobList(`.../runs/${id}/attempts/${n}/jobs?per_page=100`)}
  return all

return {run, exec, fail, auth, registry, runs, jobs, runInfo, manifest, runRows, allJobs, attempts}
```

`exec` and `fail` are exposed so that C3 can ask git questions under the caller's limit and policy.

## `t1-runs.js`

```
gateIds(registry) = ids of registry.jobs with mode 'gating' or 'warn', without VERDICT

parseCarry(value):                              # string or object -> Carry | null; never throws
  if string: longer than 1000 characters -> null; JSON.parse, error -> null
  not a plain object, or its sorted keys are not exactly attempt, decided_attempt, run_id, sha -> null
  run_id, attempt, decided_attempt: Number.isSafeInteger and >= 1, else null
  sha: string matching SHA_RE, else null
  return {run_id, attempt, sha, decided_attempt}          # fixed key order

manifestAgrees(g, run, kind):
  existing checks up to scope.result unchanged (version, outcome, run_id, sha, event)
  if kind === 'carried':
    return run.event === 'push' and g.event === 'push' and scope.code === 'carried'
       and base matches SHA_RE and Number.isSafeInteger(g.run_attempt) and g.run_attempt >= 1
       and parseCarry(g.carry) !== null
  if g.carry !== null and g.carry !== undefined: return false                 # records from before nan-033 lack the key
  rest unchanged ('full' needs code 'true', 'scope-skip' needs code 'false' and a base)
```

Export `gateIds`, `parseCarry`, `SHA_RE`, `VERDICT` in addition. `select`, `classifyJobs`, `jobId`, `runKind` do not change. `runKind` returns `scope-skip` for a shortened run as well; only the manifest separates them.

## Error handling

Every failure ends in `fail`. No row, page or attempt is ever dropped.

## Key test scenarios

- `reader(gate)` without options: exit 2 with the same markers as before, also through `ci-cache.js`.
- Throwing `onError`: each member throws and the process lives on. A hanging `gh` that ignores TERM ends at the limit.
- `manifest()`: extra files ignored; a symlink named `t1-gates.json` and a 60 MB file read as malformed.
- 101 runs on 2 pages; `total_count` too high; a duplicate id with a matching row count; a total of 1,000 or more is split; bad totals.
- `parseCarry`: each key missing, extra key, wrong type, `0`, negative, `1e21`, `--upload-pack=x` as SHA, upper-case SHA, array, `null`.
- `manifestAgrees`: `carried` with event `workflow_dispatch` or `pull_request`; `carry` set in a `full` or `scope-skip` record; old records without the two new fields still agree.
