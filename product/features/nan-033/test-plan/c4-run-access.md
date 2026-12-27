# C4 Run access: `t1-gh.js`, `t1-runs.js`

Tests: `RA-` in `source.test.js`, with the stub `gh` and a real bare git remote. Risks R-03, R-04, R-10, R-15, R-19, R-21. AC-07, 12, 14.

| ID | Case | Expect |
|---|---|---|
| RA-01 | `reader(gate)` without options, `gh` failing | exit 2 with the same marker as before; no time limit passed. The existing evidence, main-status and `ci-cache` tests stay unmodified |
| RA-02 | `reader(gate, {onError, timeoutMs})` with a throwing `onError`: every function (`run`, `auth`, `registry`, `runs`, `jobs`, `runInfo`, `manifest`, `runRows`, `allJobs`, `attempts`) made to fail and made to hang | each throws; the process does not exit; the call ends at `timeoutMs`. Includes `manifest`, which calls `spawn` directly |
| RA-03 | `runRows`: `total_count` above and below the unique ids read | `onError` |
| RA-04 | A row that moves from page 1 to page 2 between calls: duplicate id, matching row count | `onError` |
| RA-05 | 139 runs on two pages, the interesting one on page 2 | found; request has `created=<from>..<to>` and `per_page=100` |
| RA-06 | A range with 1,000 or more runs; one with 999 | split into ranges without gap or overlap, every id once; not split. A range that cannot be split further is an error |
| RA-07 | `manifest`: extra files in the artifact; a 60 MB file; a symlink named `t1-gates.json` | only `t1-gates.json` is read; bounded; never a value from outside the directory |
| RA-08 | `attempts(id, 2)` on the capture of run 52004967031 | two entries with their own conclusion, `updatedAt` and jobs; a missing attempt is `onError` |
| RA-09 | `parseCarry`: valid text and object; each field missing, `null`, wrong type; `run_id` 0, -1, 1.5, above `Number.MAX_SAFE_INTEGER`; SHA in upper case, 39 or 41 digits, `--upload-pack=x`; extra keys; two lines; array | the validated object only for the first two, otherwise `null` |
| RA-15 | `manifestAgrees(g, run, 'carried')`: valid; event `workflow_dispatch` or `pull_request`; `scope.code` `true`; `carry` null; wrong `sha` or `run_id` | true only for the first. Kinds `full` and `scope-skip` give the same answers as before for records without the new fields |
| RA-16 | `gateIds(registry)` | 30 ids: no `scope`, `latency` or `t1-verdict`; computed from the registry in the test, not typed |

## Commit access, `fetchCommits` (R-10)

The remote is a bare repository served over `file://`. Checked on this machine (git 2.55): a commit whose branch was deleted is fetched by SHA; an unknown SHA prints `fatal: remote error: upload-pack: not our ref <sha>`; an unreachable host prints `unable to access`; both failures exit 128.

| ID | Case | Expect |
|---|---|---|
| RA-10 | Commit on no branch of the remote, absent from the clone | fetched, not missing |
| RA-11 | Unknown SHA | in `missing`. Source: lookup `full`, reader exit 1. Failed run: counts as the same code, message names the run |
| RA-12 | Remote url on a closed port; authentication failure text; unknown text; `gh`-style HTML | `onError`, never `missing` |
| RA-13 | `not our ref` naming **another** SHA; translated git text from a `git` shim that answers in English only under `LC_ALL=C` | error; correct classification because the child gets `LC_ALL=C` |
| RA-14 | Three SHAs, one unknown | the other two are fetched one by one; only the unknown one is missing |

Every fetch call in the log has `--no-tags`, `--no-write-fetch-head` and no `--depth`.

CHK: record the real GitHub text for an unknown SHA (`git fetch origin <random sha>` in a scratch clone) and use it in RA-13.
