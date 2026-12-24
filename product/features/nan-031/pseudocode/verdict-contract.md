# C3 verdict-contract (JS, bash)

**Purpose:** closed verdict table, manifest v2, SCOPE-SKIP marker, guard output. nan-025 ADR-010 (#6078), FR-13 to FR-16. Lands with C2 and C5.

## gate-lib.js

```
scopeSkip(gate, ...parts)  -> finish(gate, "SCOPE-SKIP", 3, parts)
escName(text)              -> U+0000-001F and U+007F -> \xNN; U+0080-009F, U+2028, U+2029 -> \uNNNN (lower-case hex); then ghEscape
oneLine(text, max = 300)   -> escName(String(text)), cut to max
export scopeSkip, escName, oneLine, and the existing names
```

`ghEscape` and `gh_escape` are unchanged, so existing gates print what they print today. `escName` and `esc_path` (C1, `change-base.sh`) give identical output; the table is in scope-classifier.md.

`gate-lib.sh`: header comment only, naming exit 3 as reader-only. No bash gate uses it.

## one-method-guard.js

Detection and markers unchanged. Two changes.

**Printing:** each hit line and the `unreadable <file>` error go through `escName` instead of `ghEscape`. The whole line is escaped, because both the file name and the matched text come from the PR.

**Output:**

```
writeGuard(hits):
    if GITHUB_OUTPUT unset: return
    text = first 5 hits as "file:line", joined with ", "; more -> " (+N more)"
    replace every character outside [A-Za-z0-9._/:,+() -] with "?"
    append "guard=<text>\n"
0 hits -> writeGuard([]) gives "guard="
before lib.error(git or read) -> append "guard=tool-error"
```

## t1-verdict.js

### verdict(needs, registry) -> {code, outcome, scope, cache, gates, bad, missing, extra, message}

Pure.

```
needs not a plain object                               -> code 2
registry.version !== 2 or jobs not an array            -> code 2
job without id or mode, or mode not in {scope, gating, warn, report-only} -> code 2
not exactly one job with mode scope                    -> code 2
expected = jobs with mode scope, gating or warn, except t1-verdict
needs keys differ from expected                        -> code 2, missing, extra, "needs != registry"

out = needs[scopeId].outputs or {}
scope = { result, code: out.code, base: out.base, reason: out.reason, guard: out.guard }   # absent -> null
cache = needs.build.outputs["cache-hit"]: "true" -> warm; absent or "" -> unknown; else cold
gates = expected without scope, as { name, result, mode }      # unknown result kept as text

if scope.result === "success" and scope.code === "true":
    bad = gates with result !== "success"
    none -> code 0, outcome "full", "<n> gates success"
    else -> code 1, outcome "fail", "failing: <names>"
else if scope.result === "success" and scope.code === "false":
    bad = gates with result !== "skipped"
    none -> code 0, outcome "scope-skip", "base=<base> reason=<reason>"
    else -> code 1, outcome "fail", "ran on a non-code change: <names>"
else:
    code 1, outcome "fail", bad = gates not success
    scope.result !== "success" -> "scope <result>" + (guard ? "; one-method-guard: <guard>" : "")
    otherwise                  -> "scope reported no valid code value"
```

`code` is compared exactly: `"True"`, `"true "`, `""` and `null` are all red. A scope-skip with an empty `base` or `reason` is also red: the reason must be recorded.

### main

```
parse T1_NEEDS, load registry: as today (exit 2)
v = verdict(..); code 2 -> print missing and extra; lib.error
manifest = { version: 2, outcome, sha, run_id, event, scope, cache, gates }   -> T1_OUT/t1-gates.json; failure -> exit 2
print scope line, one row per gate, cache state
v.scope.guard -> print "one-method-guard: <oneLine(guard)>"
build failed -> the existing "consumers skipped" line
if GITHUB_STEP_SUMMARY: append outcome (full, scope-skip or fail); for a skip, base and reason; for a guard hit, the hits
    names and reasons go in as code text through oneLine, with backticks and "|" replaced
if scope-skip and GITHUB_EVENT_NAME is push and GITHUB_REF is refs/heads/<T1_MAIN>:
    print and summarise "This is not the state of <T1_MAIN>. Run: just t1-main-status"
code 1            -> lib.fail(GATE, "results", message)
outcome scope-skip -> print line(GATE, "SCOPE-SKIP", message); exit 0          # required check: not lib.scopeSkip
else              -> lib.pass
```

`T1_MAIN` comes from `t1-runs.js` (created in step 2).

## Errors

| Case | Exit |
|---|---|
| Needs or registry unusable, mismatch, manifest not writable | 2, no green |
| Any combination outside the two green rows | 1, cause named |
| Summary not writable | warning line only |

## Key test scenarios

- Every combination of scope result (success, failure, cancelled, skipped, missing), `code` value (`"true"`, `"false"`, `""`, `"False"`, `"true "`, absent) and gate shape (all success, all skipped, one failure, one odd one out): exactly two shapes are green.
- `latency` in needs: exit 2. Version 1 registry or unknown mode: exit 2.
- `cache-hit` `true`, `false`, empty, absent: warm, cold, unknown, unknown.
- Guard log: a hit in a file whose name holds a newline and `T1-GATE one-method-guard PASS`, or an ANSI code, prints as one line with visible escapes.
- Guard output: 7 hits give 5 and `+2 more`; a file name with newline and `code=false` gives one safe line; tool error is red.
- Scope-skipped `main` push prints the pointer; a branch push does not. Take the name from `T1_MAIN`.
- Exit 0 with marker `SCOPE-SKIP` through `just t1-verdict`.
