# C8 — Main status reader

File: `scripts/ci/t1-main-status.js`. ADR #6310, D-022, D-029.

## Purpose

A shortened run is the answer, judged by its source. It is never passed over and never green without proof.

## `runState(run, registry)` returns `{state, jobs?, manifest?}`

```
status, conclusion and kind tests: unchanged
if kind !== 'scope-skip': {state: kind}
found = gh.manifest(id); found.error -> lib.error(GATE, 'manifest', lib.oneLine(found.error) + DISPATCH)   # exit 2 and check id as today (ADR-006); only the fix is added to the text
if manifestAgrees(found.manifest, run, 'scope-skip'): {state: 'scope-skip'}
if manifestAgrees(found.manifest, run, 'carried'):    {state: 'carried', jobs, manifest: found.manifest}
{state: 'incomplete'}
```

## `main()`

```
loop: unchanged; only 'scope-skip' is passed over, so 'carried' stops it

cite = `run=${run.databaseId} sha=${run.headSha}`           # the selected run, as today
pass = cite
if state === 'carried':
  src = reader(GATE, {onError: (check, detail) => lib.error(GATE, check, `${detail}; retry, or dispatch T1 on ${T1_MAIN}`)})
  attempt = gh.runInfo(run.databaseId).run_attempt
  res = checkShortened({gh: src, registry, sha: run.headSha, selfId: run.databaseId},
                       {...run, attempt, jobs, manifest})
  source = manifest.carry
  if !res.ok: lib.fail(GATE, 'unproven-source', lib.oneLine(`${cite} source=${source.run_id} ${res.reason}`) + DISPATCH)
  s = res.source
  console.log(`source run ${s.databaseId} attempt ${s.attempt} (${s.event}) sha=${s.headSha} ${lib.oneLine(s.url || '')}`)
  if s.attempt !== source.attempt: console.log(`cited attempt ${source.attempt}, now attempt ${s.attempt}`)
  pass = `run=${s.databaseId} attempt=${s.attempt} sha=${s.headSha} head=${run.headSha} confirmed_by=${run.databaseId}`
else if state !== 'full': lib.fail as today

not-ancestor, no-run-on-tip, untested-code: unchanged, on run.headSha
lib.pass(GATE, pass, `newer_skipped=${skipped}`)
```

- Remove the local `codePaths`; use `codePaths(gh, from, to)` from C3, same `range` check id and messages.
- `isAncestor`, `show`, `showCommits` stay.
- The source is compared by content only. Its SHA is never tested for ancestry.
- Header comment: add the shortened run and `unproven-source`.

## Error handling

`unproven-source` is exit 1 with the rule named. A check that cannot be made is exit 2. In neither case is an older run used.

## Key test scenarios

- Shortened run on top of a full run on another branch: green, both runs printed, marker with `head` and `confirmed_by`.
- Unproven shortened run with an older green full run on the main branch: `FAIL unproven-source`; the older run is not named as the answer.
- In sequence on one repository: green; later failure on the same code on another branch: red; the failed run re-run and unfinished: red; re-run passed: green. The same cleared by a dispatch on the main branch.
- A scope-skip on top of a shortened run: passed over, the shortened run answers.
- Code commit without a run after the shortened run: `untested-code`.
- Source SHA on no branch: accepted. Unreachable remote: exit 2.
- All existing cases unchanged, `ERROR range` included.
