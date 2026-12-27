# nan-033-agent-4-c5 — C5 path questions

## Files
- `scripts/ci/change-base.sh`: `read_path_specs`, `match_paths` (177 lines)
- `scripts/ci/t1-paths.sh`: new (37 lines)
- `scripts/ci/negative-proof-scope.sh`: uses both functions (64 lines)
- `scripts/ci/t1-range.sh`: header comment only
- `scripts/ci/rust-cache-paths.txt`: new, ten patterns
- `scripts/ci/test/workflow-carry.test.js`: new, PQ-01 to PQ-06, WK-08 to WK-10 (WK-01 to WK-07 and WK-11 belong to C1)

## Results
- `just ci-selftest`: 449 pass, 0 fail (with the other wave 1 agents' edits in the tree)
- `just size-ratchet-gate`: PASS. `just one-method-guard`: PASS. shellcheck is not installed; not run.
- PQ-06 CHK: old (`origin/main`) and new `negative-proof-scope.sh` on 70 fixture/event combinations. 67 identical; 3 differ only in `path:` lines of names git quotes (D-040).
- PQ-07 CHK: parser and classifier defined once; no recipe or workflow names `t1-range.sh` or `t1-paths.sh`; `t1-range.sh` differs only in comments.
- PQ-08 CHK: `match_paths` run in container `bash:3.2` (3.2.57) with an empty list, one pattern and a missing list, with `change_names` stubbed (the image has no git): error, hit, error.
- Red check: reading the list with `git show`, reading it from `<base>`, and accepting any list name each turned PQ tests red.

## Deviations and notes
- `t1-paths.sh` reads the list with `git cat-file blob`, not `git show` as in the pseudocode. For a directory of that name `git show` prints a listing, which would read as patterns and could answer `hit=false`. Covered by PQ-03. A test that shims `git show` to break `t1-paths.sh` must shim `cat-file blob` or `diff`.
- `read_path_specs` checks `-r` only, not "is a regular file", to keep today's output of `negative-proof-scope.sh`.
- PQ-04, Node half (missing final NUL, extra records, unknown first record) belongs to `t1-source-io.js` (C3) and is not covered here.
- WK-10 finds direct assignments in files that name `GITHUB_ENV`. It does not see a name built at run time or a write through another variable.
- The first `ci-selftest` run failed in the cleanup of PQ-01 (ENOTEMPTY): git's detached auto-repack raced the removal. Fixed in the new test file with `maintenance.auto false`; 48 of 48 runs under load pass (2 of 16 failed before). `git-fixture.js` is unchanged, so other tests with many commits can hit it.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 16 entries, none specific to C5; ADRs read: #6278, #6308, #6309, #6020
- Stored: entry #6313 "Git fixture tests with many commits: turn off maintenance.auto or cleanup races a detached repack" via context_store
