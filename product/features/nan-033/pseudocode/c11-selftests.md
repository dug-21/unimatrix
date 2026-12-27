# C11 — Selftests and fixtures

Files: `scripts/ci/test-support/gh-stub.js`; new `scripts/ci/test/{source,carry,verdict-carry,evidence-carry,workflow-carry}.test.js`; `main-status.test.js`, `prune.test.js`, `scope.test.js` (one line). Scenario lists belong to the test plan; this file fixes the shared support.

## `gh-stub.js`

Existing options, call log and answers stay. New requests, all answered from `records`:

| Request | Answer |
|---|---|
| `api .../workflows/t1.yml/runs?created=A..B&per_page=P&page=N` | raw API page `{total_count, workflow_runs}`: rows whose `createdAt` lies in the range, both ends included, newest first, page N |
| `api .../runs/<id>/jobs?filter=all` | jobs of every attempt |
| `api .../runs/<id>/attempts/<n>` | raw `{run_attempt, status, conclusion, updated_at}` |
| `api .../runs/<id>/attempts/<n>/jobs` | jobs of that attempt |

```
record gains: attempts?: [{status, conclusion, updatedAt, jobs}]     # index 0 is attempt 1
  absent: one attempt, from run, info and jobs
raw run from record.run, with defaults: attempt from info, path '.github/workflows/t1.yml',
  repository and head_repository 'o/r', tree from record.run.treeId, updated_at from run.updatedAt or the latest completed_at
order of matching: attempts/<n>/jobs, attempts/<n>, jobs, workflows/.../runs, then the existing info answer
steps for `fail`: existing names plus 'rows', 'alljobs', 'attempt'
options: totalCount (overrides total_count), dropIds (rows left out of pages), dupIds (rows served twice), rawRows (text as is)
hang: <step>: start a grandchild `bash -c 'trap "" TERM; sleep 300'`, write its pid to a file in the stub directory, never answer
```

The run list and attempts are raw API objects so that the mapping in `t1-gh.js` runs in the tests. Capture one real page for the field names; strip it to the fields used, and record the source run ids. Synthetic records are labelled so (#6288).

`carriedRun` starts synthetic. After the first real shortened run its data is replaced by a capture of that run, as a data-only code commit before the stand-in is built (C12, P-7).

`git` hang and failure: a stub `git` first on `PATH` that hangs or fails on `fetch` and passes every other command to the real git.

## Builders

```
carriedRun({sha, id, base, source, attempt = 1, startedAt, ...run}):
  jobs: those of the scope-skip fixture; scope started_at = startedAt
  manifest: {version: 2, outcome: 'carried', sha, run_id: String(id), event: 'push', run_attempt: attempt,
             scope: {result: 'success', code: 'carried', base, reason: '1 code path(s)', guard: null},
             carry: {run_id: source.id, attempt: source.attempt, sha: source.sha, decided_attempt: attempt},
             cache: 'unknown', ..., full_proof: null, gates: all skipped}
at(record, ms): shift createdAt, updatedAt and every job time of a record by one offset, so that its scope job starts at ms.
  Lookup tests use times relative to now; the fixtures are dated and would leave the 7 day window.
```

`skipRun` and `fullRun` gain only the new record fields (`run_attempt`, `carry: null`). Export the builders; do not create a second stub.

## Repository fixture

Reuse the bare remote and clone of `main-status.test.js`; move it to `test-support` only if three test files need it, with the existing tests unchanged. A bare directory serves commits by SHA and answers `not our ref` for missing ones. "Commit gone": a SHA that was never pushed. "Unreachable": a remote URL that refuses connections.

## Test files

| File | Drives |
|---|---|
| `source.test.js` | pure functions with fixed clocks; `findSource`, `checkSource` for fetch behaviour |
| `carry.test.js` | `just t1-carry` with `GITHUB_OUTPUT`, `GITHUB_STEP_SUMMARY`, `GITHUB_RUN_ID`, `GITHUB_RUN_ATTEMPT`, `GITHUB_SHA`, `T1_*` |
| `verdict-carry.test.js` | `verdict()` over the generated table; the script for log, summary, record |
| `evidence-carry.test.js` | `t1-evidence.js`, exit 0 and 2 also through `just` |
| `main-status.test.js` | new cases appended |
| `workflow-carry.test.js` | text checks of the three workflows; the ten patterns, exact; the `rust-cache` SHA in `t1-provision`; `GITHUB_ENV` writers |
| `prune.test.js` | AC-23, below |

One table test passes the same broken record to `findSource`, `t1-evidence` and `t1-main-status` and compares the results (SR-14).

**Pin test, `GITHUB_ENV` part.** For every tracked file under `.github/` and `scripts/ci/` (without `test/`) that writes to `GITHUB_ENV` and is not matched by the list: no written name starts with `CARGO`, `CC`, `CFLAGS`, `CXX`, `CMAKE` or `RUST`. Files today: `e2e-cert.sh` (`E2E_CERT_DIR`), and two workflows outside T1. A block redirect such as `{ ... } >> "$GITHUB_ENV"` must be recognised; unknown shapes fail the test.

**AC-23 case.** Repository with the real allowlist on its main branch; a commit changing `product/process-findings/x.md` and one other allowlisted file. `t1-scope.sh` says `code=false`; the prune deletes both; exit 0, so the code-root check passed; work tree clean. The file's shared `DOCS` constant stays as it is, so existing cases are unchanged.

## Rules

- No test names the main branch as a literal: use `T1_MAIN` (`main-pin.test.js`, #6105).
- Children that run while an in-process server or timer matters use async `spawn`. The stub is a separate process, so `spawnSync` is fine here.
- Time-limit tests set `T1_CARRY_LIMIT_S` to 2 or 3, assert a wide upper bound and that the recorded pids are gone.
- Every false-green case is run once with its rule removed and the red result recorded in `testing/red-proof.md`, in the form of the test plan (NFR-04).
- New test files stay under 500 lines (ARCHITECTURE section 11). One that would exceed it is split by subject, with its test IDs kept.
- `scope.test.js`: only the SC-19 line. File the issue for moving its `NP-*` cases (D-033).
