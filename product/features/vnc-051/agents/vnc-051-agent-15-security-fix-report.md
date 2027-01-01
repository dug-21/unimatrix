# vnc-051-agent-15-security-fix

D-122, D-123 and D-126. Not committed.

## Changes

| Decision | Change |
|---|---|
| D-122 | `quote` moved unchanged from `snapshot/refusals.rs` to `unimatrix-engine/src/state_dirs.rs`; the server re-exports it. `missing_link_target` uses it for the link and the target, so `--slug`, `--out`, `export`, `health` and server start are all covered |
| D-122, same class | `snapshot/database.rs`: the paths in the "failed to open" and "VACUUM INTO" errors go through `quote`. The output path has the links in `HOME` resolved |
| D-123 | `snapshot/refusals.rs`, `owners_differ`: "check its owner too" is replaced by a conditional text. The target is still named |
| D-126 | An existing `s.db-shm` in `test_out_disk_that_fills_up` (index write and `VACUUM INTO` on a full tmpfs) and in `test_out_retry_after_failure` (built binary, `VACUUM INTO` over the file size limit) |

## New texts

```
'<vector>' is a link, but its target $'<dir>/gone\033[2J\007\012  to repair it, run' is missing; restore the target or correct the link
```

A plain name gives the same text as before.

```
  '<db>' is a link to '<target>'[, which this command does not change]
  the link may be wrong: change the owner of its target only if that file really is this project's database
```

## D-123 and the requirements

The spawn prompt asks that the hint does not name the target. FR-16, AC-43, AC-44, ADR-003 (#6543) and D-068 require the name. The fix keeps it, quoted and with a condition, as the security report recommends and as test-plan/server-user.md states. No AC or ADR has to change. If the name itself has to go, those five texts must change first.

## Other printed paths

- Paths found on the disk (link targets, store entries, index files, directories at fault) all go through `quote` or `quote_if_needed`.
- Printed without it: paths made only from `HOME` as configured and a validated slug or hash ("no store found", index warnings), and the operator's own `--out`. Errors of `--out` are printed in `Debug` form, which escapes control characters.
- Names inside the database: four databases with a hostile, malformed schema entry gave only SQLite's generic "database disk image is malformed". Other SQLite errors were not tried.

## Tests

- New: `test_hostile_target_of_dangling_vector` (binary, dry run and real run, absolute and relative target), `test_missing_link_target_escapes_hostile_names`. Extended: `test_caller_refusals_name_the_users`, also with a linked base and a linked `HOME`.
- Negative control: with the old formatting of the target, and with a cleanup that takes an existing `-shm`, the hostile-target test and both `-shm` tests fail.
- `rust-fmt`, `rust-clippy`, `size-ratchet-gate`: PASS. `cargo test -p unimatrix-engine`: 527 passed, 0 failed; rewritten fixtures restored (#5750).
- `cargo test -p unimatrix-server`: 5400 passed, 0 failed

## Still to edit

- `pseudocode/store-protection.md`, `owners_differ`: still has "; check its owner too".

Unimatrix entries consulted: #6543, #6554, #6552, #6541, #5750

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADRs #6536, #6521, #6554
- Stored: nothing novel to store -- #6541 already covers printing hostile names
