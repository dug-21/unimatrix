# nan-033 C11 shared stub — agent report (nan-033-agent-3-c11-stub)

## Files modified
- `scripts/ci/test-support/gh-stub.js` (only file changed by this agent; not committed)

## What was added (per c11-selftests.md)
- Run list `api …/workflows/t1.yml/runs?created=A..B&per_page&page&status`: raw `{total_count, workflow_runs}`, both range ends inclusive, newest first, paged. Options `totalCount`, `dropIds`, `dupIds`, `rawRows`.
- `runs/<id>/jobs?filter=all`: jobs of every attempt.
- `runs/<id>/attempts/<n>` (raw `{run_attempt, status, conclusion, updated_at}`) and `…/attempts/<n>/jobs`. Record `attempts: [...]` (index 0 = attempt 1); absent = one attempt from run, info, jobs.
- Raw run rows use REST field names (`head_commit.tree_id` from `run.treeId`, `repository`/`head_repository` `o/r`, `updated_at` from `run.updatedAt` or latest `completed_at`). Optional `run.repo` / `run.headRepo` overrides are my addition, for fork tests.
- `hang: <step>` for any step (api, cache, auth, etc.): starts `bash -c 'trap "" TERM; sleep 300'`, appends its pid to `hang.pids`, never answers. `runReader` returns `pids`.
- Fail steps added: `rows`, `alljobs`, `attempt`.
- `carriedRun({sha, id=7002, base, source, attempt=1, startedAt, ...run})` (synthetic, `synthetic: true`), `at(record, ms)`; both exported.
- `skipRun` and `fullRun` manifests gain `run_attempt` and `carry` (only if absent / null).
- Unknown `api` requests for `info` now exit 1 with `unexpected request`; missing records in new branches do the same.
- Existing defaults unchanged.

## Gaps
- Pseudocode asks for a capture of a real run page for field names; none exists yet (C12 / P-2). Field names follow the GitHub REST shape and are synthetic.
- `git` shim (hang/fail on fetch) is not in this file; it belongs to the C3/C4 fixture work, not this stub part.
- Hang mode was smoke-tested for the stub's request paths only; the pid/liveness check belongs to CY-14 (not yet written). A `spawnSync` without timeout over a hang stub never returns, so hang tests must bound the reader with `T1_CARRY_LIMIT_S` or a timeout.

## Tests
- `just ci-selftest`: 449 run, 448 pass, 1 fail. The failure is `PQ-01` in untracked `scripts/ci/test/workflow-carry.test.js` (another agent's file): `ENOTEMPTY` on rmdir of `/var/tmp/paths-*` in `git-fixture.js` cleanup. Not caused by gh-stub.js. Existing tests pass unmodified.
- `just size-ratchet-gate`: PASS (exit 0).
- Smoke run (scratch, not committed): run list page, range, attempts, alljobs responded as specified.

## Lint
- No TODO or placeholder. No new dependencies. Module is CJS (unchanged). gh-stub.js is about 260 lines (under the 500-line limit).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing (nan-033 C11 stub; top hits #6242 ci-cache paging pattern, #6288 nan-025 ADR-014 synthetic-record labelling, #6255, #6247); mcp__unimatrix__context_get #6020 (ADR-012 size ratchet, read for modularity: 500-line limit).
- Stored: nothing novel to store — the paging and hang gotchas are already covered by the test plan rules and #6242.

Unimatrix entries consulted: #6242, #6288, #6255, #6247, #6020, #6177, #5778
