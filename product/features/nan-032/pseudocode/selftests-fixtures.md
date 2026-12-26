# C8 — Selftests and fixtures

Files under `scripts/ci/test/` and `scripts/ci/test-support/`. Extend existing helpers; no new scaffolding. E-2, E-4, E-7, RR-08 and RR-47 are not edited.

## Commit P

`gh-stub.js`: `stubGh` and `runReader` accept, beside `records`:

```
caches:      [{id, ref, key, size_in_bytes}]
openPrs:     [{number, head_ref, head_repo}]
repoInfo:    {full_name, default_branch}        # default_branch defaults to T1_MAIN
failOn:      'caches' | 'pulls' | 'check' | 'repo' | 'delete'
gone:        [id]                               # DELETE answers HTTP 404
sticky:      [id]                               # DELETE succeeds, entry stays
appear:      Cache                              # is in the list from the second listing on
truncatePrs: n                                  # the list serves n rows, the check request still sees all
ignoreRef:   true                               # the ref filter is ignored
```

Dispatch, before the current `step` rule (which would call these `info`):

```
url matches /actions/caches/<id>  with -X DELETE -> delete (state kept in a file next to data.json)
url matches /actions/caches?                     -> caches: apply decoded ref filter; without --paginate only the first per_page rows
url matches /pulls?                              -> per_page=1 is the check (row number `page`); else the list, first per_page rows without --paginate
url is repos/{owner}/{repo}                      -> repoInfo
```

Rows are printed one JSON object per line, like `--jq`. Failure: `HTTP 500` on stderr, exit 1. The stub does not evaluate `--jq`, so the `not a list` branch is covered by malformed rows. `runReader(name, ...)` needs script arguments: add `args = []`, default unchanged.

New file `ci-cache.test.js`.

`git-fixture.js`: add `GITHUB_JOB` to `SCRUB`. `T1_GRAPH` is already removed by the `T1_` prefix. Without this, tests inside the `ci-selftest` job inherit its job id (needed from commit C; harmless earlier). `GITHUB_REPOSITORY` and the `PR_*` values are set explicitly by the tests.

## Commit A

- `gh-run-view-jobs.json`, by hand: remove the six jobs for Node 18/20 of hook-client and package; rename the two `node-wiring-e2e ... node=20` jobs to `node=22`. 30 jobs. Add top-level `"synthetic": "<what was changed>"`; readers use only `jobs`.
- `scope-skip-run.json`: unchanged (ids and unexpanded names are the same).
- `registry.test.js` WG-02: macOS legs 22 `[wiring, latency]`, 24 `[wiring]`; WG-03 control names 22 and 24.
- `macos-leg.test.js`, `macos.test.js`: see macos-workflow.md. MW-24 and the default leg use a supported version.

## Commit B

- VC-01, VC-15, V-6, new verdict cases: verdict.md. RR-14 and new line cases: evidence-output.md.
- `fullRun()` manifest: add `cache_builds: {build: 'warm', 'build-arm64': 'warm'}` and `full_proof: false`, so that default runs show `cache warm`.

## Commit C

- `gh-run-view-jobs.json`: add 15 jobs (11 ids, 14 cells, plus arm64 `latency`), 45 in total; `scope-skip-run.json`: add 11 skipped jobs, the three Node ones with the unexpanded name `t1 / <id>-arm64 (os=${{ matrix.os }}, node=${{ matrix.node }})`, 33 in total. Both labelled `synthetic`. Keep `jobs[3]` of the full fixture a gating job, because E-2 sets its result.
- `registry.test.js`: `CLIENT_JOBS` gets the three `-arm64` ids. `modeProblems` first reports every listed id that is not in the registry. New counts test: 33 ids, 45 cells, 11 arm64 gating ids, 14 arm64 gating cells, 1 arm64 report-only.
- `runKind`: skip fixture with any one arm64 job removed or `success` is `incomplete`; the full fixture without one arm64 cell is `incomplete`.
- Evidence: every arm64 gating cell missing and failing -> blocker that names it; fork mode with a full arm64 run passes and with a failed cell blocks.
- `tools-check.test.js`: provisioning.md. SC-36: local-entry-points.md.

## Commits D and E

```
capture full (D): run of commit C, conclusion success
    gh api --paginate repos/{owner}/{repo}/actions/runs/<id>/jobs?filter=latest&per_page=100 --jq (fields of t1-gh.js jobs())
    -> {"jobs": [...]}, no "synthetic" key; commit message cites the run
capture skip (E): K5 docs-only run
    -> {run, info, jobs, manifest} from gh run list row, run info, jobs, downloaded t1-gates.json; values untouched
    if K5 is on a stand-in, headBranch stays the canary name
```

Check after D that `jobs[3]` is still a gating job. If not, order the jobs in the file; do not edit E-2.

E holds only `scope-skip-run.json`.

## Error handling

Fixtures that contradict themselves must fail, not be repaired: adapt captured records by string swap, as `skipRun` does (#6111).

## Key test scenarios

`just ci-selftest` is green on Node 18 (container) and Node 24 (T1) at every commit, with a count that never falls below 362. No test depends on the literal branch name `main` except `main-pin.test.js`.
