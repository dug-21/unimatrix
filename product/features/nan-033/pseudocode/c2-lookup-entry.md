# C2 — Lookup entry

Files (new): `scripts/ci/t1-carry.sh`, `scripts/ci/t1-carry.js`. ADR-001 #6303, ADR-003 #6277, ADR-005 #6309.

## Purpose

End in exactly one of two ways: one proven source, or "full run" with a reason. Never red.

## Protocol between the two files

| `t1-carry.js` | stdout | exit |
|---|---|---|
| Source proven | one line: Carry JSON | 0 |
| Full run | one line: reason | 1 |
| Crash, kill | anything | anything else, or 1 with no line |

Everything meant for the log goes to stderr. stdout is the result file and nothing else.

## `t1-carry.sh`

```
set -uo pipefail                       # no -e: every failure needs its own reason
source gate-lib.sh, change-base.sh     # change-base.sh for esc_path
G=t1-carry; tmp=""; EXIT trap removes tmp

full_run(reason):                      # reason may hold untrusted text
  r = esc_path(first 300 characters of reason)
  echo "t1-carry: full run: $r"
  if GITHUB_STEP_SUMMARY is set:
    append "No earlier run stands in for this one: `<r with backtick and | replaced by ?>`"; ignore a failure
  gate_pass G "carried=false reason=$r"            # exits 0

[ T1_EVENT = push ]                    || full_run "event is not push"
T1_BASE matches ^[0-9a-f]{40}$         || full_run "no base sha"
top = git rev-parse --show-toplevel; cd top        || full_run "not a git work tree"
head = git rev-parse HEAD                          || full_run "git rev-parse failed"
[ "${GITHUB_SHA:-}" = head ]           || full_run "GITHUB_SHA is not HEAD"
GITHUB_OUTPUT is set                   || full_run "GITHUB_OUTPUT unset"
node, timeout available                || full_run "missing <cmd>"

limit=120
if T1_CARRY_LIMIT_S matches ^([1-9]|[1-9][0-9]|1[01][0-9]|120)$ then limit = it
unset T1_REGISTRY GH_REPO GH_HOST      # nothing in the environment may change the rules or the repository
tmp = mktemp -d                        || full_run "mktemp failed"

# stdout to a file, never $( ): a surviving child would keep the pipe open.
timeout --kill-after=5 "$limit" node "$dir/t1-carry.js" > "$tmp/result" &
pid=$!
wait "$pid"; rc=$?
# timeout leads its own process group. When node dies on TERM, timeout returns without sending KILL,
# and a grandchild that ignores TERM would live on and hold the step's stderr.
kill -KILL -- "-$pid" 2>/dev/null || :

case rc in
  0) ;;
  124|137) full_run "lookup reached its time limit of ${limit} s" ;;
  *) line = first line of result; full_run "${line:-lookup failed (exit $rc)}" ;;
esac

[ number of lines in result = 1 ]      || full_run "lookup gave no single-line result"
# One definition of the shape: parseCarry. Prints canonical JSON, or exits 1.
json = node -e '
    const { parseCarry } = require(process.argv[1]);
    const c = parseCarry(require("fs").readFileSync(process.argv[2], "utf8"));
    if (!c) process.exit(1);
    console.log(JSON.stringify(c));' "$dir/t1-runs.js" "$tmp/result"   || full_run "lookup result has a wrong shape"
printf 'carry=%s\n' "$json" >> "$GITHUB_OUTPUT"    || full_run "cannot write GITHUB_OUTPUT"
echo "carry=$json"
gate_pass G "carried=true $json"
```

- `$( )` around the short shape check is safe: it starts no child.
- `dir` is the script's own directory, made absolute before `cd`.
- Elapsed time: at most the limit, plus 5 s if node itself does not end on TERM.

## `t1-carry.js`

```
console.log = console.error                     # gate-lib helpers may log; stdout is the result
class NoAnswer extends Error                    # thrown by onError
gh = reader('t1-carry', {timeoutMs: 30000, onError: (check, detail) => throw new NoAnswer(`${check}: ${detail}`)})

const finish = (code, text) => { fs.writeSync(1, `${text}\n`); process.exit(code); }
const intEnv = (name) => canonical positive safe integer from process.env[name], else throw NoAnswer

lookup() -> {carry} | {reason}:
  sha = gh.run('git', ['rev-parse', 'HEAD']).trim()
  base = T1_BASE; selfId = intEnv('GITHUB_RUN_ID'); attempt = intEnv('GITHUB_RUN_ATTEMPT')
  registry = gh.registry()
  onMain = T1_REF === `refs/heads/${T1_MAIN}`

  # 1. ADR-003: a run that once started gates stays full
  if attempt > 1 and earlierAttemptRanGates(gh.allJobs(selfId), attempt, registry):
    return {reason: 'an earlier attempt of this run started gates'}

  # 2. ADR-005, main only
  if onMain:
    keys = pathsTouched(gh, 'rust-cache-paths.txt', base, sha)
    if keys.length: log up to 20 through escName; return {reason: `${keys.length} cache-key input(s) changed`}

  # 3. D-015
  needsProof = pathsTouched(gh, 'negative-proof-paths.txt', base, sha).length > 0

  # 4.
  ctx = {gh, registry, sha, asOfMs: Date.now(), selfId, needsProof}
  found = findSource(ctx)                       # logs up to 20 rejections itself
  if !found.source: return {reason: found.reason}
  carry = {...found.carry, decided_attempt: attempt}      # key order as in the type

  # 5. ADR-005, D-033: information only
  if onMain: warnColdCaches(ctx, base)
  return {carry}

warnColdCaches(ctx, base):
  newest = newest row of runList(ctx) with headSha === base     # already read, no new call
  if newest and !(newest.status === 'completed' and newest.conclusion === 'success'):
    text = `Caches of ${T1_MAIN} may be cold: run <id> on the previous push did not succeed. Fix: dispatch T1 on ${T1_MAIN}.`
    console.error(text); lib.appendSummary([text])

main:
  try: r = lookup()
  catch e: finish(1, `lookup error: ${lib.oneLine(e.message)}`)
  if r.carry: finish(0, JSON.stringify(r.carry)) else finish(1, lib.oneLine(r.reason))
```

`findSource` returns `carry` without `decided_attempt` knowledge of the environment; this file adds it. No variable names a source: the only inputs are event, ref, base, run id, attempt and the limit, and the base is checked against the classifier's rules by the step that produced it.

## Error handling

| Failure | Ending |
|---|---|
| `gh` or `git` non-zero, missing, over 30 s; bad JSON; incomplete list; `t1-range.sh` or `t1-paths.sh` exit 2 | `NoAnswer`, exit 1, reason |
| Uncaught exception outside `lookup` | exit 1 without a line: "lookup failed (exit 1)" |
| Limit reached | 124 or 137: reason, process group killed |
| Exit 0 with two lines, wrong shape, extra key | no output, reason |
| Valid line, then non-zero exit | no output |
| `GITHUB_OUTPUT` not writable | no output, `code` stays `true` |

## Key test scenarios (through `just t1-carry`)

- Hit; miss; each refusing guard of the wrapper; `T1_CARRY_LIMIT_S` as `0`, `121`, `abc`, `08`, empty.
- Hanging `gh` and hanging `git fetch`, each with a grandchild that ignores TERM: exit 0 within limit + 5 s, no output, no process left. The case must be red without the group kill.
- A decoy `T1_REGISTRY`, and every other caller-settable variable: no shortened run.
- `t1-paths.sh` fails: full run, also when a source with `full_proof: true` exists.
- No run on `event.before`: shortened, no cold-cache warning.
- Attempt 2 after an attempt that ran a gate, was cancelled, or is not listed: full.
- Each of the ten cache-key patterns on `main`: full; the same change on a branch does not use the list.
- Previous run on `event.before` failed: warning in log and summary, still shortened.
