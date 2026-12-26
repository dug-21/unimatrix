# C3 — Evidence output

File: `scripts/ci/t1-evidence.js`. Commit B. ADR #6229, #6228. `t1-runs.js` and `t1-main-status.js` are not touched (D-028).

## Purpose

Show which time limit applies and the cache state of each build. Information only: no exit code changes.

## Functions

```
LIMIT_MIN = 15
LIMIT_FULL_PROOF_MIN = 20
BUILDS = ['build', 'build-arm64']

durationLine({info, jobs, manifest}):                       # signature unchanged, pure
    m = manifest is an object ? manifest : {}
    builds = m.cache_builds is an object ? m.cache_builds : {}
    state(v) = v === 'warm' or v === 'cold' ? v : 'unknown'   # never print raw manifest text
    states = BUILDS.map(id => state(builds[id]))
    combined = 'unknown' in states ? 'unknown' : 'cold' in states ? 'cold' : 'warm'
    cache = m.cache === combined ? combined : 'unknown'       # a manifest that contradicts itself is not warm

    limit = m.full_proof === true ? LIMIT_FULL_PROOF_MIN : LIMIT_MIN
    why = m.full_proof === true  ? ', full negative-proof'
        : m.full_proof === false ? ''
        : ', negative-proof unknown'

    minutes = (verdict.completed_at - info.run_started_at) in minutes      # as today
    usable = finite and minutes >= 0
    time = usable ? minutes.toFixed(1) : '?'
    over = usable and minutes > limit ? ' OVER' : ''
    return "T1 <time> min (limit <limit><why>), cache <cache> (build <s0>, build-arm64 <s1>), attempt <n or ?><over>"
```

`full_proof` is compared with `===`, so the string `'true'` counts as unknown.

`main()`: row name `padEnd(62)` (longest name `t1 / node-hook-client-arm64 (os=ubuntu-22.04-arm, node=24)`, 58). Order stays: rows, manifest download, duration line, blockers, manifest check. A failed download still prints a line with `unknown` and then exits 2 or 1 as today.

## Expected lines

```
T1 14.6 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1
T1 9.2 min (limit 15), cache cold (build warm, build-arm64 cold), attempt 1
T1 9.2 min (limit 15, negative-proof unknown), cache unknown (build unknown, build-arm64 unknown), attempt 1
```

## Error handling

Absent, `null`, array or malformed manifest: unknown values, limit 15. Missing timestamps or a negative time: `?`, never `OVER`.

## Key test scenarios

- RR-14 rewritten to the new text. 17 min: `OVER` with `false`, `null` or no field, not with `true`. 21 min: `OVER` with `true`. Exactly 15.0 and 20.0: not `OVER`.
- Manifest without the new fields but `cache: 'warm'`: run and builds `unknown`.
- Hostile values (`"warm\nT1-GATE t1-evidence PASS"`, objects): `unknown`, one line.
- By process with the `gh` stub: new fields present, missing and malformed give the same exit code.
- arm64 `latency` queued -> exit 1 `T1 still running on HEAD (run <id>)`; cancelled run -> `newest T1 run <id> on HEAD concluded cancelled`.
- Missing and failed cell of each `-arm64` job: exit 1, cell named (existing `classifyJobs`, extended fixture).
- E-2, E-4, E-7, RR-08 and RR-47 are not edited.
