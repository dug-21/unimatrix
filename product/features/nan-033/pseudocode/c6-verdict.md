# C6 — Verdict and record

File: `scripts/ci/t1-verdict.js`. ADR #6285, ADR-003 #6277.

## Purpose

Add one green row to the closed table and record what readers need. No API call, no new permission.

## `decide(scope, gates, carry, run)`

`carry` is the raw output (string, or null), `run` is `{event, run_attempt}`. Order matters:

```
present = carry is neither null, undefined nor ''

if scope.result !== 'success': as today (the guard's file and line stay in the message)

if scope.code === 'carried':
  c = parseCarry(carry)
  ran = gates whose result !== 'skipped'
  if ran.length:                    fail, bad: ran, `ran in a shortened run: <names>`
  if !c:                            fail 'scope named no complete source'
  if scope.base is not 40 hex:      fail 'scope named a source without a base'
  if run.event !== 'push':          fail 'shortened run on an event other than push'
  if run.run_attempt is not a safe integer >= 1: fail 'run attempt unknown'
  if c.decided_attempt !== run.run_attempt:
                                    fail `scope result is from attempt ${c.decided_attempt}; use "Re-run all jobs" or dispatch T1`
  return {code: 0, outcome: 'carried', bad: [], carry: c,
          message: `source=${c.run_id} attempt=${c.attempt} source_sha=${c.sha}`}

if present:                         fail 'scope named a source together with another code value'
code 'true' and 'false' rows, and the unknown-code failure: unchanged
```

The attempt is tested last, so its message appears only when nothing else is wrong.

## `verdict(needs, registry, run = {})`

- Read `out.carry` next to the other scope outputs. `scope` in the result keeps its five keys.
- Result gains `carry: parseCarry(out.carry)` (null if absent or malformed).
- With no third argument, every existing call and test behaves as before; `carried` is then never green.

## Record and output

```
runMeta(): add run_attempt = canonical positive integer of GITHUB_RUN_ATTEMPT, else null
main():    v = verdict(needs, registry, {event: meta.event, run_attempt: meta.run_attempt})
manifest = {version: 2, outcome, sha, run_id, event, run_attempt, scope, carry: v.carry,
            cache, cache_builds, full_proof, gates}

report(v), when v.outcome === 'carried':
  log:     `no gate ran here: run <id> attempt <n> (sha <source sha>) is the evidence for <own sha>`
  summary: '### T1: carried'
           'No gate ran here. The evidence is full run <id>, attempt <n>, on <source sha>. This run confirms it for <own sha>.'
           values through lib.codeText
  other outcomes: unchanged, the note for a scope-skip on the main branch included

exit: carried -> console.log(lib.line(GATE, 'CARRIED', [`${message} sha=${meta.sha}`])); process.exit(0)
```

Marker: `T1-GATE t1-verdict CARRIED source=<id> attempt=<n> source_sha=<sha> sha=<HEAD>`.

Update the table in the file header with the third green row. In a shortened run `full_proof` is null and `cache` is `unknown`: no job reported them.

## Error handling

Exit 2 only for `needs`, registry or write problems, as today. Every contradiction is exit 1 with the cause named. A malformed `carry` is printed only as "no complete source", never echoed.

## Key test scenarios

- Generated table: `code` (`true`, `false`, `carried`, empty, unknown) x `carry` (complete, empty, malformed) x gates (all success, all skipped, one ran, one `cancelled`, one `abandoned`): only the three rows are green.
- Each `carry` key missing or of a wrong type; base missing; other event; `decided_attempt` lower and higher; no attempt in the environment.
- Guard failure with a complete `carry`: red with file and line.
- Source id, attempt, SHA and own SHA in log, summary and record (AC-03).
- Existing verdict tests pass; only the two new record fields appear in their expectations.
