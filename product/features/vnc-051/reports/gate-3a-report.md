# Gate 3a Report: vnc-051

> Gate: 3a (Design Review)
> Date: 2026-12-31
> Result: PASS (rework iteration 2, final)

## Rework iteration 2 (final)

Scope: F6 and W6 in `test-plan/server-user.md`, "Refused caller in the dry run". Passed checks were not reopened.

| Check | Status | Notes |
|-------|--------|-------|
| Architecture alignment | PASS | Carried over; ADR #6537, #6536 re-read |
| Specification coverage | PASS | Carried over |
| Risk coverage | PASS | Carried over |
| Interface consistency | PASS | F6 fixed |
| Knowledge stewardship | PASS | Carried over |

- F6 fixed: row 2 makes `unimatrix.db` and `archive` (0555) root-owned. `check_caller(0, S, 0)` gives `OwnersDiffer`, `owner` is uid 0, so rule 2 accepts the `archive`: "store protection" and free space `ok`, "archive permissions" not determined. A uid comparison would run rule 3 as root and print `ok`, so the row still catches it.
- W6 fixed: each row names its `archive` mode; the test user twins are rows 4 (0555) and 5 (0755).
- Rows 1, 3, 4 and 5 agree with `slug-mode.md` (`plan`, `free_space_guard`) and `store-protection.md` (`archive_rules`). The rest of the file is consistent with these. (The file is untracked, so this is a read of the current text, not a diff.)
- Open, not blocking: W2. W5 accepted by D-093.

## Rework iteration 1 (history, result: REWORKABLE FAIL)

F1 to F5 are fixed. One defect remains (F6): it was present before the rework and the first pass missed it.

| Check | Status | Notes |
|-------|--------|-------|
| Architecture alignment | PASS | Unchanged; ADR #6537, #6536 re-read |
| Specification coverage | PASS | F1 fixed |
| Risk coverage | PASS | F3 fixed |
| Interface consistency | FAIL | F6 |
| Knowledge stewardship | PASS | F5 fixed |

| Issue | Status | Evidence |
|-------|--------|----------|
| F1 | Fixed | `slug-mode.md` `bytes_needed` counts `NotADirectory` as 0; `index-copy.md` `NoIndex` only on `NotFound`; `test_vector_as_plain_file` in `test-plan/slug-mode.md` |
| F2 | Fixed | `test-plan/server-user.md`: `archive` 0555 fixture; `archive` 0700 row expects "not determined", which matches `archive_rules` and `free_space_guard` |
| F3 | Fixed | `pseudocode/container-proof.md` has S-05 dry run, S-09, S-10 (0711), S-14, the `strace`/`sudo`/`id` stubs; `snap_look`/`snap_change` match the test plan |
| F4 | Fixed | `copy_stream(&mut impl Read, &mut impl Write)` in pseudocode and test plan |
| F5 | Fixed | Block added to `agents/vnc-051-synthesizer-report.md` |
| W1, W3, W4 | Fixed | Brief signatures, `name_at`, eval docs directory |

### F6 (FAIL). Root row of the refused-caller dry run expects an impossible result

`test-plan/server-user.md`, table under "Refused caller in the dry run", row "Root": `unimatrix.db` owned by root, base and `archive` (0555) by the test user; expects "store protection" `ok`.

- `slug-mode.md` `plan`: after `OwnersDiffer`, `owner` is `database`, here uid 0.
- `store-protection.md` `archive_rules` (ADR-002 #6537, rule 2): an `archive` whose owner is neither `owner.uid` nor root is refused. The test user is neither.
- So "store protection" is refused (`others_can_write`). The test fails against correct code, and the easy "fix" in code would weaken rule 2.

Fix (uni-tester, test plan only): in the Root row, also make `archive` owned by root (through `as_root`, mode 0555). "store protection" is then `ok`, and the row still catches a uid comparison: it would report "archive permissions" as `ok`, not "not determined".

Not a SCOPE FAIL: the item is not one that failed to be fixed, and no scope, ADR or design change is needed.

### Warnings

- W2 (open): ARCHITECTURE.md dry-run example shows details on `ok` lines; D-087 accepts plain `ok`.
- W5: accepted by D-093.
- W6: in the same table, the first "Twin" row says "As above" directly under the `archive` 0700 row, but its expected refusal needs the 0555 fixture. Say "0555".

### Rework required

| Issue | Agent | What to fix |
|-------|-------|-------------|
| F6 (and W6) | uni-tester | `test-plan/server-user.md` |

## First pass (history)

### Summary

| Check | Status | Notes |
|-------|--------|-------|
| Architecture alignment | PASS | C1 to C12, signatures and ADRs #6521, #6537, #6531, #6526, #6527, #6536, #6529 match; ADR-INDEX rows are active |
| Specification coverage | FAIL | F1: a plain-file `vector` is refused in slug mode, against D-087 |
| Risk coverage | FAIL | F3: C12 pseudocode omits required image scenarios and one CI change |
| Interface consistency | FAIL | F2 and F4: pseudocode and test plan disagree |
| Knowledge stewardship | FAIL | F5: synthesizer report has no block |

### Failures

### F1. Plain-file `vector` refused by the free-space guard (slug mode)
- `index-copy.md` `find_files`: `lstat(vector/unimatrix-vector.meta)` gives `ENOTDIR`, an "other error", so it returns `[meta name]`.
- `slug-mode.md` step 3: `NotADirectory -> ok` ("damage, found by the copy"), so `index_files = [meta name]`.
- `slug-mode.md` `bytes_needed`: only `NotFound = 0`. `ENOTDIR` is an error, so the guard refuses with "cannot determine the space needed".
- Required (D-087, `test-plan/index-copy.md` edge cases): exit 0, empty `vector/`, warning.
- Fix: `bytes_needed` counts `NotADirectory` as 0; add a slug-mode test row.

### F2. Refused-caller dry run: test expects results that the pseudocode cannot give
- `test-plan/server-user.md`: foreign user, `archive` 0500, no `archive/<slug>`: "'store protection' and free space have a result".
- `store-protection.md`: `lstat(archive/<slug>)` fails with `PermissionDenied` (0500 gives others no search), stops, and `store_rules` do not run, so "store protection" is not determined.
- `slug-mode.md` `free_space_guard`: a level that cannot be looked at gives `None`, so free space is not determined too.
- Fix: use a fixture that a foreign user can search (`archive` 0555; the right user is still refused), and state in the test plan that with an archive the caller cannot search, both are "not determined". No ADR change needed.

### F3. C12 pseudocode lags its test plan
`container-proof.md` (pseudocode) lacks:
- S-09 (R-05 scenario 10, Critical, required in the image): store 0700 and database root-owned, the two-step repair.
- S-14: `--cap-drop SETUID -u 0`.
- S-05: `--dry-run` as root gives the same guard results (R-05 scenario 7).
- S-10: root-owned `archive` 0711 (R-13 scenario 8).
- `scripts/ci/test/quarantine.test.js`: `runRustTest` needs `strace` and `sudo` stubs, or `ci-selftest` turns red once `rust-test.sh` requires both (`test-plan/OVERVIEW.md`). Verified: it stubs only `cargo`.
- Stub name: `snap_vol` (pseudocode) against `vol` (test plan).
- Fix: add these to the pseudocode; align the stub name.

### F4. No seam for the mid-file read error
- `test-plan/index-copy.md` (R-11 scenario 1) needs a copy loop over `impl Read`/`impl Write`.
- `index-copy.md` `copy_file(src, dst, created)` opens and loops itself.
- Fix: split out the loop, e.g. `copy_stream(&mut impl Read, &mut impl Write) -> Result<(), CopyError>`.

### F5. Missing stewardship block
`agents/vnc-051-synthesizer-report.md` has no `## Knowledge Stewardship` section.

### Rework Required

| Issue | Agent | What to fix |
|-------|-------|-------------|
| F1 | uni-pseudocode, uni-tester | `slug-mode.md`, `test-plan/slug-mode.md` or `index-copy.md` |
| F2 | uni-tester | `test-plan/server-user.md` |
| F3 | uni-pseudocode, uni-tester | `pseudocode/container-proof.md`; `test-plan/container-proof.md` stub name |
| F4 | uni-pseudocode | `pseudocode/index-copy.md` |
| F5 | uni-synthesizer | add the block |

Sweep pseudocode and test plan together (#5667).

### Warnings (not blocking)

- W1. `IMPLEMENTATION-BRIEF.md` "Function Signatures" is stale: `check` lacks `caller_refused`; `repair` is `(dir, home, commands) -> String` instead of `(dir, base, commands) -> Option<String>`. Architecture and pseudocode agree; fix the brief (uni-synthesizer), since developers read it.
- W2. ARCHITECTURE.md dry-run example shows details on `ok` lines; D-087 accepts plain `ok`.
- W3. `slug-mode.md` passes `SystemTime` to `plan` but `name_at` takes a `Duration`.
- W4. Eval docs replacement directory differs: `"$HOME/unimatrix-eval"` (pseudocode) against `mktemp -d` (test plan). Both are private.
- W5. After a refused foreign caller, "store protection" and free space are "not determined" whenever the archive is 0700 (the mode the command creates). Consistent with FR-32 wording only as "cannot be determined".

### Passed evidence

- Build order, shared types, `CopyJob`/`copy_store`, `check`/`repair`, `find_slug_store`, `SavedIndex` and `check_caller` are consistent across pseudocode files and with the Integration Surface.
- Existing code claims checked: `resolve_slug_store`, `snapshot.rs`, `state_owner.rs`, `VectorIndex::load`, `rfc3339`, `block_export_sync`, `state_dirs::create`.
- R-01 to R-21 and B-01 to B-12 map to test scenarios.
- No unrequested scope; additions follow D-085, D-086, D-088.

### Knowledge Stewardship
- Stored: nothing novel to store -- pseudocode/test-plan divergence is already #5667 and #6353
