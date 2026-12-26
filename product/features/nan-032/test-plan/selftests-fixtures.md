# C8 Selftests and fixtures: test plan

Risks: R-05, R-18. ACs: 02, 09, 10, 11, 18.

## Tests that change

E-1, RR-14, `runKind`, V-6, VC-01, VC-15, WG-02, WG-03, MW-20, MW-22, MW-25 and the tests that name legs 18 and 20. E-2, E-4, E-7, RR-08 and RR-47 stay unmodified. The Gate 3b diff shows nothing else loosened or deleted.

## Fixtures

| Fixture | Commit C | Final | Source |
|---|---|---|---|
| `gh-run-view-jobs.json` | Extended by hand, `synthetic` flag | Commit D | Full green run of C, 45 jobs, through the paginated jobs API |
| `scope-skip-run.json` | Extended by hand, `synthetic` flag | Commit E, nothing else in it | K5 docs-only run |

Neither fixture has a label today, so the label is a new top-level key that the loaders ignore. After recapture each file names its run ID.

| ID | Case | Expected |
|---|---|---|
| SF-1 | Full fixture against the registry | Each of the 45 cells maps to exactly one job; no unmapped job |
| SF-2 | Skip fixture | `runKind` is `scope-skip`; evidence exit 3 |
| SF-3 | Loop: each arm64 job removed from the skip fixture, then set to `success`, `cancelled` | `incomplete` each time |
| SF-4 | Skipped `node-*-arm64` listed once, unexpanded | Maps by id (RR-09) |
| SF-5 | `runKind` with one arm64 cell of the full fixture dropped or skipped | `incomplete`; with arm64 `latency` failed: `full` |
| SF-6 | Manifest in the skip fixture | Has the new fields; `cache` `unknown`, `full_proof` `null` |

SF-6 holds for the K5 run too, because its verdict code is the new one.

## `gh` stub

- Pages: `per_page` and `page` are honoured. Without `--paginate` only the first page is served, so a missing `--paginate` fails a test.
- Failure per call: cache list first and second time, PR list, completeness check, single PR, repository, delete.
- Delete status 404, and a delete that leaves the entry in the list.
- Every call is recorded. Cache tests assert the recorded `DELETE` calls, not only the exit code.
- Existing callers of the stub pass unmodified.

## Agreement per commit (CHK)

Each pushed commit P, A, B, C, D, E: `just ci-selftest` green, and its T1 run has no unmapped, missing or duplicate cell. If a commit is not green, it is not the base of the next one.

Before Gate 3c, neither fixture is synthetic, and the diff of commits D and E shows one JSON file each under `scripts/ci/**`.
