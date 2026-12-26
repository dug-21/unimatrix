# C4 — Verdict

File: `scripts/ci/t1-verdict.js`. Commit B. ADR #6229, #6078.

## Purpose

Record the cache state of both builds and whether the full negative proof ran. The closed table in `decide()` does not change: it compares with `success` only, so `abandoned` is already red.

## Functions

```
BUILDS = ['build', 'build-arm64']
PROOFS = ['negative-proof', 'negative-proof-arm64']

output(needs, id, key): ((needs[id] || {}).outputs || {})[key]

# replaces cacheState
cacheStates(needs) -> {cache, cache_builds}:
    for id of BUILDS:
        hit = output(needs, id, 'cache-hit')
        cache_builds[id] = hit is undefined, null or '' ? 'unknown' : hit === 'true' ? 'warm' : 'cold'
    states = values(cache_builds)
    cache = 'unknown' in states ? 'unknown' : 'cold' in states ? 'cold' : 'warm'

# new
fullProof(needs) -> true | false | null:
    values = PROOFS.map(id => output(needs, id, 'full-proof'))
    if any === 'true': return true
    if every === 'false': return false
    return null
```

`verdict()` return value: replace `cache: cacheState(needs)` with `...cacheStates(needs), full_proof: fullProof(needs)`.

Manifest key order (VC-01 pins it): `version, outcome, sha, run_id, event, scope, cache, cache_builds, full_proof, gates`. Version stays 2.

`report(v)`:

```
gate rows: name.padEnd(24)                              # longest: node-wiring-local-arm64, 23
print "cache <cache> (build <state>, build-arm64 <state>)"
print "full negative-proof <true|false|unknown>"
for id of BUILDS:
    gate = v.gates.find(name === id)
    if gate and gate.result not in ('success', 'skipped'):
        skipped = v.gates where result === 'skipped'
                  and (name endsWith '-arm64') === (id === 'build-arm64')
        print "<id> failed: consumers skipped: <names joined ', ' or none>"
```

Exports: `verdict, cacheStates, fullProof`.

## Behaviour between commits

Commit B has no arm64 jobs: `cache_builds['build-arm64']` is `unknown`, so the run state is `unknown`. `full_proof` is `true` if the x64 job ran the full proof, otherwise `null` (never `false` with one output missing). On a scope-skip both are unknown and `null`.

## Error handling

No new error path. Unexpected output values never give `warm`, `true` or `false`. Missing or extra `needs` ids stay exit 2 before these functions run.

## Key test scenarios

- `cacheStates`: all nine combinations, plus `null`, empty and missing job.
- `fullProof`: either `'true'`; both `'false'`; one missing; both missing; `''`, `'TRUE'`, boolean `true` -> `null` unless the other is `'true'`.
- VC-01 key list and values; VC-15 rewritten to both builds; V-4 text unchanged for `build`; new case: `build-arm64` failed, its six consumers skipped, line names only them and no `build failed` line.
- V-6 loops over every counted job: removal is exit 2 and named.
- Every `-arm64` gating id with `failure`, `cancelled`, `skipped`, `abandoned`, `''` and `odd`: exit 1, id in the message (from commit C; the loop reads the registry, plus a fixed count of 11).
