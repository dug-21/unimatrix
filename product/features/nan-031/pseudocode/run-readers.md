# C4 run-readers (JS, bash)

**Purpose:** evidence on HEAD, state of `main`, CI machinery line. nan-025 ADR-014 (#6103), ADR-006 (#6088), FR-18 to FR-23, FR-37.

## t1-runs.js (new, pure, no process calls)

Two stages. **Step 2, before C1:** `T1_MAIN` and a pure move of `select`, `classifyJobs` and what they use. **Step 4:** the two `classifyJobs` changes, `jobId` and `runKind`.

```
T1_MAIN = "main"                      # constant; never read from the environment
RUNNING, JOB_RE, cellKey              moved
select(runs, head)                    moved, unchanged
classifyJobs(jobs, registry)          moved; two changes in step 4:
    mode "scope" also must be success
    a skipped job of a multi-cell id whose name has no matching cell (matrix not expanded):
        one row, one blocker "<id> skipped (matrix not expanded)", no "unmapped" or "missing cell" for that id

jobId(name): /^t1 \/ ([a-z0-9-]+)(?: \(.*\))?$/ -> id or null

runKind(jobs, registry) -> "full" | "scope-skip" | "incomplete"
    group jobs starting "t1 / " by jobId
    scope-skip if: exactly one scope job and one t1-verdict job, both success;
                   every other registry job (report-only included) has at least one entry, all skipped;
                   no unknown id
    full if:       t1-verdict success; every gating and warn cell has exactly one job with conclusion success;
                   a scope job, if present, is success
                   (jobs outside the registry are ignored here, so runs from before the gate can count)
    else incomplete
```

`t1-evidence.js` re-exports `select` and `classifyJobs`.

## ci-machinery.sh (new, no recipe)

```
source gate-lib.sh, change-base.sh
emit(state, base, reason, file-list): each as printf '%s\0'; exit 0
cd top                                              fails -> unknown "not a git work tree"
refs/remotes/origin/$T1_MAIN missing                -> unknown "origin/$T1_MAIN unavailable"
base = git merge-base origin/$T1_MAIN HEAD          fails -> unknown "no merge-base"
base == HEAD                                        -> unknown "HEAD is already on $T1_MAIN"
DIFF base HEAD -- ':(glob)<each ALWAYS_CODE>' > tmp fails -> unknown "git diff failed"
tmp empty -> unchanged ; else -> changed, then tmp as it is
```

## t1-range.sh <from> <to> (new, no recipe, no workflow use)

Prints NUL-separated `code=true|false`, then deciding paths. Exit 0, or 2 on error.

```
both arguments must be 40 hex commits that exist, else exit 2
allow = temp file from `git show <to>:scripts/ci/noncode-paths.txt`    # the tip's own list; missing -> empty file -> code
classify_range from to allow out
CL_KIND: error -> exit 2 ; empty or non-code -> code=false ; else -> code=true, then out
```

An empty comparison is `false` here, unlike in `t1-scope`. Say so in a comment.

## t1-evidence.js

```
machineryLine({ state, reason, files }) -> one line, pure
    changed   -> "CI machinery changed (<n> files): <first 20 escName'd, joined ', '>" + (n > 20 ? ", ..." : "")
    unchanged -> "CI machinery unchanged"
    else      -> "CI machinery unknown, treat as changed: <oneLine(reason)>"

readMachinery(): spawn bash ci-machinery.sh; bad exit or shape -> { state: "unknown", reason: "ci-machinery.sh failed" }

main:
  head = git rev-parse HEAD                              (exit 2 on error)
  m = readMachinery(); print machineryLine(m)            # before auth and any lookup, so every later exit shows it
  gh auth status; load registry (version 2)              exit 2
  runs -> sel = select(runs, head); no run -> FAIL as today
  jobs (paginated), run info { run_attempt, run_started_at }
  print run line and older runs
  kind = runKind(jobs, registry)
  print the macOS line (below)
  if kind == "scope-skip" and sel.blockers is empty: scopeSkipPath()
  cls = classifyJobs(..); print rows; print durationLine
  blockers -> FAIL as today
  PASS "run= attempt= sha= ci_machinery=<state>"
```

### scopeSkipPath

```
sel.run.event == push and headBranch == T1_MAIN
      -> FAIL "main-skip" "a skipped push to <T1_MAIN> is not evidence; run: just t1-main-status"
g = download artifact t1-gates into a temp dir           gh error -> exit 2
g malformed, version != 2, outcome != "scope-skip", run_id != run, scope.result != "success",
  scope.code != "false", or base not 40 hex              -> FAIL "manifest" "job list and t1-gates.json disagree"
if sel.run.event == "pull_request":                      # the event GitHub reports, never T1_EVIDENCE_FORK
      g.event != "pull_request" or g.sha not a string of exactly 40 hex -> same FAIL
      # g.sha is the merge commit here and can never equal head
else if g.sha != head                                    -> same FAIL
local = bash t1-scope.sh, without T1_* and GITHUB_OUTPUT in env; parse code= and base=; no code -> exit 2
local.code != "false" -> print its deciding-path lines; FAIL "code-change" "local classification is code: <reason>"
local.base != g.scope.base -> FAIL "base" "CI base=<a> local base=<b>; run: git fetch origin <T1_MAIN>"
scopeSkip(GATE, run=, attempt=, sha=, base=, reason=)    # exit 3
```

The fork exception drops only the SHA comparison (D-047). `select` still requires the run's `headSha` to be HEAD, and `run_id`, the local classification and the equal-base check still apply.

`t1-scope.sh` is what `just t1-scope` runs. Call it directly, so fixture repositories need no `justfile`.

### Information lines (never change the exit code)

- **Duration:** `T1 <m.m> min (limit 15), cache <warm|cold|unknown>, attempt <n>`. Minutes from `run_started_at` to `t1-verdict` `completed_at`. Cache from `t1-gates.json`; any failure is `unknown`. Over 15 adds `OVER`.
- **macOS:** spawn `t1-macos.js status <head>` with a 60 s limit; print `macOS (not part of T1): <marker text after T1-GATE t1-macos-status>`. Exit 2, timeout or no marker: `macOS (not part of T1): UNKNOWN`. Do not copy the `T1-GATE` prefix.

## t1-main-status.js

```
gh auth; registry                                        exit 2
git fetch --quiet origin +refs/heads/<T1_MAIN>:refs/remotes/origin/<T1_MAIN>      fails -> exit 2
tip = git rev-parse refs/remotes/origin/<T1_MAIN>
runs = gh run list --workflow t1.yml --branch <T1_MAIN> --limit 100 --json ..
       keep headBranch == T1_MAIN and event push or workflow_dispatch
       sort by createdAt, then databaseId, newest first
skipped = []
for r in runs:
    status not completed            -> state running; stop
    conclusion cancelled            -> cancelled; stop
    conclusion not success          -> failed; stop
    kind = runKind(jobs of r)
    scope-skip -> skipped.push(r); continue
    incomplete -> incomplete; stop
    full       -> candidate; stop
nothing left -> none

candidate checks, in this order:
    git merge-base --is-ancestor r.headSha tip : rc 1 or unknown commit -> not-ancestor ; other rc -> exit 2
    no run in the list with headSha == tip     -> no-run-on-tip
    t1-range.sh r.headSha tip                  : exit != 0 -> exit 2
        code=true -> untested-code: print paths (20 max) and `git log --format=%h` of the commits in range
                     that touch them (all commits in range if none)
    else green

print "main tip <sha>", the selected run and SHA, and each newer skipped run
green -> pass("run=", "sha=", "newer_skipped=<n>")
else  -> fail(<state>, run= sha=); for untested-code, no-run-on-tip and none add "dispatch T1 on <T1_MAIN>"
```

- The run's own state is reported before the tip checks, so two states together always give the same answer.
- A running docs-only push reads `running`: its kind is not known yet.
- `gh` 2.23 is installed here. Use only flags already used in `t1-evidence.js`, plus `--branch` and `run download`.

## Process text (D-032, D-033, D-042)

The six files and exact text are in the brief, "Process File Edits". They must land in the same change as this code. **Owner:** the C4 implementer, in step 4. Copy the text verbatim; do not edit `SKILL.md:42`, `uni-validator.md:149`, `uni-tester.md:158`. Work from the bottom of each file upwards, since the line numbers are those before editing.

## Errors

`gh` missing, unauthenticated or failing: 2. Missing or malformed proof: never 0 or 3. Unknown machinery: line only.

## Key test scenarios

- `runKind`: full; proven skip with expanded and unexpanded names; `latency` ran on non-code; one gate skipped; warn job missing; no scope job (old run); unknown job.
- Evidence with stub `gh`: exits 0, 1, 2 and 3 with their markers; code HEAD citing a skip; base mismatch; `main` push; manifest missing or disagreeing; macOS lookup error and hang. For local classification, copy `scripts/ci` into a fixture repository and run the script from there; no override is added.
- Fork skip: event `pull_request`, manifest `event` `pull_request`, other 40-hex `sha` gives exit 3. Each condition broken alone (manifest event, `sha` empty, short, non-hex or with a trailing newline, `run_id`, base, local code) never gives 0 or 3. `T1_EVIDENCE_FORK=1` with a `push` run and another `sha` fails.
- Machinery line: ARCH 5 "Test seam"; exactly one line on pass, fail, skip and no run; same exit code with and without a change.
- Main status: a fixture per state; red then one and three skips; untested code then docs; code reverted (green); allowlist changed after the run (untested); failed fetch with a green stale ref (2); two states together; more runs than the limit.
- The stub `gh` in `evidence.test.js` is extended, not replaced: run info, artifact list and download, runs by `head_sha`.
- By review, not a selftest: nothing in the `justfile` or workflows names `t1-range.sh`.
