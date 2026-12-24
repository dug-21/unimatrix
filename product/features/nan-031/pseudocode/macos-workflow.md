# C5 macos-workflow (YAML, JS, bash)

**Purpose:** all macOS work in its own workflow with an always-run reporter. ADR-001 (#6094), FR-27 to FR-31. Lands with C2 and C3.

## .github/workflows/t1-macos.yml

```
on: push (branches '**'), pull_request (branches [main]), workflow_dispatch
permissions: contents: read
concurrency:
  group: t1-macos-${{ github.ref == 'refs/heads/main' && github.sha || github.ref }}
  cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}

scope:                                   # ubuntu-latest, 5 min
  if: github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository
  outputs: code, base, reason
  steps: checkout fetch-depth 0; provision (node, prune 'false'); id classify, same env as t1-jobs: just t1-scope

macos-remote:                            # macos-latest, 30 min
  needs: [scope]
  if: needs.scope.outputs.code == 'true'
  outputs: started, and one per leg: n<node>_<suite> from the step below
  steps, each with timeout-minutes:
    checkout (1)
    for N in 18, 20, 22, 24:
      id: prov<N>   if: !cancelled()     t1-provision node-version N          (1)
      id: leg<N>    if: !cancelled() && steps.prov<N>.outcome == 'success'
                                         run: just t1-macos-leg <N>           (5)
      only N = 22, after its leg, same condition:
        id: cert22                       just e2e-cert "$RUNNER_TEMP/e2e-cert"             (1)
        id: lat22   also needs cert22    just latency-report "$RUNNER_TEMP/latency.json"   (2)
  outputs: started: ${{ steps.prov18.outcome }}
           n18_node-hook-client: ${{ steps.leg18.outputs.node-hook-client }} ...
           n22_latency: ${{ steps.lat22.outcome }}

macos-status:                            # ubuntu-latest, 5 min
  needs: [scope, macos-remote]
  if: always() && (<same fork condition as scope>)
  steps: checkout; provision (node; prune stays at its default 'true');
         env T1_NEEDS: ${{ toJSON(needs) }}, T1_HEAD_SHA: ${{ github.event.pull_request.head.sha || github.sha }}
             run: just t1-macos-report
         if: always() upload target/t1-out/t1-macos-status.json as t1-macos-status, 90 days, overwrite: true
```

- Only `scope` sets `prune-noncode: 'false'` here (ADR-003 #6099, ARCH 11). The reporter reads only `scripts/ci`, which is never pruned.
- An `if` starting with `!` must be written as `${{ !cancelled() }}` or quoted.
- Limits: 1 + 4 + 20 + 3 = 28.
- `T1_HEAD_SHA` exists because `GITHUB_SHA` on a pull request is the merge commit, while run lists use the head commit. The record joins to T1 on `sha`.
- No `latency.json` upload on macOS (D-045). The figures stay in the step log and the run summary. Linux and Windows keep the upload.

## scripts/ci/t1-macos-leg.sh <node>          (bash 3.2)

```
G=t1-macos-leg
node missing or not digits -> gate_error; major of `node --version` != node -> gate_error G node "wanted X found Y"
suites = node-hook-client node-package ; node 20 or 24 -> plus node-wiring-e2e
now = date +%s ; end = now + 270 ; export T1_DEADLINE_EPOCH_MS="${end}000"
out(suite, value): print "<suite>=<value>"; append to GITHUB_OUTPUT if set          # at once, not at the end
failed= ; notrun=
for suite:
    date +%s >= end -> out suite not-run; add to notrun; continue
    if suite is node-wiring-e2e and E2E_CERT_DIR unset:
        cert = last line of `just e2e-cert "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/e2e-cert"`; export E2E_CERT_DIR
        fails -> out suite not-run; add to notrun; continue                          # setup fault, not a test failure
    just <suite>: rc 0 -> out success ; else -> out failure; add to failed
failed non-empty -> gate_fail G suites "node=<n> failed: .. not-run: .."
notrun non-empty -> gate_error G not-run "node=<n> .."
gate_pass G "node=<n>"
```

If the 5 min step limit kills the leg, suites already written keep their value and the rest are empty.

## scripts/ci/t1-macos.js

### macosOutcome({ scope: {result, code}, job: {result, started}, legs }) -> { scope, outcome, reason, red, legs }

Pure. `legs` holds one entry per expected registry leg: `{node, suite, raw}`. Normalise: `success` and `failure` stay; `not-run`, `skipped`, `cancelled`, empty or absent become `not-run`; anything else is unknown.

First match wins (rows of ARCH 2; 1 and 2 belong to the reader):

```
3 scope.result !== success or code not "true"/"false" -> unknown,  missing, "scope <result>", red
4 code false and job skipped    -> non-code, missing, "not required: non-code change", not red
5 code true and job cancelled or skipped -> code, missing, red; reason lists any failed legs
      started empty -> "cancelled before provisioning (unassigned or superseded)"
      else          -> "cancelled after start (superseded, timed out or cancelled)"
6 code true, job success or failure, any leg failure -> failed, red; list failed and not-run legs
7 same, any leg not-run         -> missing, red, list them     (a leg of unknown value goes to 9)
8 job success, all legs success -> passed, not red
9 anything else                 -> missing, "unexpected state", red
```

**Limit to document on #1068:** `needs` cannot tell an unassigned job from a superseded one. nan-029 can: count a cancelled job as superseded if another `t1-macos` run with the same `ref` was created after this run and before its `finished_at`. Runs on `main` are never superseded.

### report

```
T1_NEEDS invalid or registry unusable -> lib.error (no record; reads as missing)
expected legs from registry.macos.cells; raw = needs["macos-remote"].outputs["n<node>_<suite>"]
record = { version 1, macos_run_id: GITHUB_RUN_ID, attempt: GITHUB_RUN_ATTEMPT (number), sha: T1_HEAD_SHA or GITHUB_SHA,
           event, ref, finished_at: ISO now, scope, outcome, reason, legs:[{node, suite, outcome}] }
write T1_OUT/t1-macos-status.json (failure -> exit 2)
summary: title, "macOS arm64: <outcome>"; missing with a reason -> "missing (<reason>)"; table node x suite
not red -> lib.pass("outcome=<outcome>" ..)       red -> lib.fail(<outcome>, reason)
```

On row 4 the text is exactly `missing (not required: non-code change)`.

### status [sha]

```
sha = argument or git rev-parse HEAD; argument must be 40 hex, else exit 2
runs = gh api --paginate "repos/{owner}/{repo}/actions/runs?head_sha=<sha>&per_page=100"
       keep path starting ".github/workflows/t1-macos.yml"
       events: push, workflow_dispatch; with T1_EVIDENCE_FORK=1: pull_request only
none                      -> FAIL missing "no t1-macos run"
run = newest by created_at, then id
status not completed      -> FAIL pending run=<id>
record = readRecord(run)
    list artifacts of the run (API error -> exit 2); no unexpired t1-macos-status -> null
    gh run download <id> -n t1-macos-status -D <tmp> (error -> exit 2); parse error -> null
    check: version 1; sha, macos_run_id and attempt match; scope and outcome are known values; legs is an array
    outcome passed but an expected registry leg is not success -> null
null                      -> FAIL missing "no valid record"
scope non-code            -> scopeSkip(GATE, "outcome=missing", "not required: non-code change")
passed -> pass(run=, attempt=, sha=) ; failed -> fail("failed", legs) ; missing -> fail("missing", reason)
```

- Every `gh` call has a 20 s timeout. All record text is printed through `oneLine`.
- The run lookup uses `head_sha` because the workflow file is not on `main` before merge.
- Exit: 0 passed, 1 failed, missing or pending, 2 tool error, 3 non-code.

## Key test scenarios

- Every outcome row in order, with the pairs in risk R-08 scenario 3 and row 9 cases.
- Status: no run; finished without record; expired artifact; malformed record; running; same-repo PR run only; push and dispatch on one SHA; record from an older attempt.
- Leg: wrong major version exits 2; a failing suite does not stop the next; past deadline gives `not-run`; outputs appear as each suite ends. Stub `just` on `PATH`.
- One-time Stage 3c command, not a selftest (D-046): every step in `macos-remote` has a limit, and the limits add up to at most the job limit. Output goes into `testing/RISK-COVERAGE-REPORT.md`.
- A completion rate can be computed from fixture records alone, leaving out `scope: non-code`.
