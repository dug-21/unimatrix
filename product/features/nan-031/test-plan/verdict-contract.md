# C3 verdict-contract — Test Plan

Covers R-02, R-09, R-17, R-19, R-20; AC-01, 02, 06, 19. Files: `t1-verdict.js`, `gate-lib.{js,sh}`, `one-method-guard.js`.
Extends `verdict.test.js` (`allSuccess()` gains `scope: {result: 'success', outputs: {code: 'true', base, reason, guard: ''}}`) and `guard.test.js`.

## Closed table (FR-14)

- VC-01: `code='true'`, all success: exit 0, `T1-GATE t1-verdict PASS`, manifest `outcome=full`.
- VC-02: `code='false'`, all gates skipped: exit **0**, `T1-GATE t1-verdict SCOPE-SKIP` with base and reason, `outcome=scope-skip`.
- VC-03 (exhaustive, pure function): product of scope result {success, failure, cancelled, skipped, undefined} × `code` {`true`, `false`, `''`, absent, `False`, `TRUE`, `"true "`, boolean `true`, `1`} × gate shape {all success, all skipped, one success among skips, one of failure, cancelled, skipped, undefined among successes, build failed with consumers skipped}. **Exactly two** combinations return exit 0. Count them in the assertion.
- VC-03a: scope success, `code='false'`, all skipped, but `base` or `reason` empty or absent: exit 1. VC-03 uses non-empty values.
- VC-04: every gate in turn (`gating` and `warn`) is the odd one out, for both green shapes: exit 1, that gate named.
- VC-05: scope failed with everything skipped: exit 1, message names `scope`, never SCOPE-SKIP. Distinct from VC-02.
- VC-06: `build` failed, `code='true'`, consumers skipped: exit 1, names `build` and the consumers (existing V-4 retained).
- VC-07: needs without `scope`, with an extra key, or with `latency`: exit 2, no manifest. Registry version 1, unknown mode, no `scope` job, two `scope` jobs, or malformed JSON: exit 2.
- VC-08: no input can carry a `latency` result into the verdict. The result is identical whatever `latency` did.

Existing V-1 to V-10 stay. V-1's manifest version becomes 2; the V-9 fixtures become version 2 so that they still test the missing `jobs` array.

## Guard and its text (E3)

- VC-10: guard failed, `guard='CLAUDE.md:12'`: exit 1, and the verdict's **own** stdout and summary contain `CLAUDE.md:12`.
- VC-11: guard violation while `code='true'`, `'false'` or absent (classifier crashed): red and hit printed in all three.
- VC-12: `guard` output of `one-method-guard.js`: 0 hits: `guard=` empty. 1 and 5 hits: `file:line` entries joined with `, `. 7 hits: the first five, then ` (+2 more)`. No total and no matched text. One line in every case; stdout still lists every hit. Tool error: `guard=tool-error`, exit 2, and the verdict names it.
- VC-13: a file name or matched line with a newline, `code=false`, `T1-GATE one-method-guard PASS`, `::error::`, ANSI, Markdown table or link syntax. Guard log: one line per hit with visible escapes (`escName`). Guard output: one key; characters outside its safe set become `?`. Verdict log and summary: no forged marker, inert text.
- VC-14: the existing mutation table and out-of-scope cases are unchanged; clean tree writes an empty `guard`.

## Manifest v2 and summary

- VC-15: `scope.outputs`/`build.outputs['cache-hit']` of `true`, `false`, `''`, absent map to `warm`, `cold`, `unknown`, `unknown`. On a scope-skip it is not `warm`.
- VC-16: all fields present on full, scope-skip and fail: `version=2`, `outcome`, `sha`, `run_id`, `event`, `scope{result, code, base, reason, guard}`, `cache`, `gates[]`. It is written on failure too.
- VC-17: summary states full or scope-skip with base and reason. A scope-skip on `push` to the main branch also says the result is not the state of `main` and names `just t1-main-status`. A scope-skip on another branch does not say so.
- VC-18: missing `$GITHUB_STEP_SUMMARY` (local run) is not an error; an unwritable `$T1_OUT` stays exit 2.

## Library

- VC-19: `scopeSkip('x', 'a')` prints `T1-GATE x SCOPE-SKIP a` last and exits 3. The bash library is unchanged (REV).

Real: CAN-3, CAN-4, STEP 3, STEP 4, FB-1.
