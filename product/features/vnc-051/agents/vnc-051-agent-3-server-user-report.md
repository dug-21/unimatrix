# vnc-051-agent-3-server-user: C8 server-user

## Files

- `crates/unimatrix-server/src/http/state_owner.rs` (205 -> 280 lines): `StateOwner::{of_path, uid, gid, assume}`, `CallerRefusal`, `check_caller`. Existing functions unchanged.
- `crates/unimatrix-server/src/http/state_owner_tests.rs` (155 -> 378 lines): existing tests unchanged, 8 new.

Not committed, as instructed.

## Tests

`cargo test -p unimatrix-server --lib state_owner`: 17 passed, 0 failed (9 existing, 8 new). Only this filter was run, not the workspace suite.

- `of_path`: file, directory, link to a root-owned file, dangling link, loop.
- `check_caller`: all 9 rows of the plan, plus database root / base S / euid 0 and same uid with another gid.
- `assume`, in a child process as root (`sudo -n`, `setpriv`): real, effective, saved and filesystem IDs, groups, no way back to root; failure without CAP_SETUID and without CAP_SETGID. As the user itself: no change.

These two child-process tests fail without root or passwordless sudo, and never skip (D-088).

## Deferred tests (need C1 to C3)

- Refusal texts (`NotServerUser`, `OwnersDiffer`): C3.
- AC-49 `test_root_without_known_owner_does_not_switch` and its positive control.
- `test_refused_caller_skips_permission_checks` (D-090, D-093).
- Command without CAP_SETUID: tree unchanged, caller refused in the dry run.
- Stand-in owner (R-05.9); image cases.

## Issues

1. `of_path`, `uid`, `gid`, `assume`, `CallerRefusal` and `check_caller` have no caller until C2/C3, so the lib build gives `dead_code` warnings and `just rust-clippy` (`-D warnings`) fails until then. Expected by `pseudocode/OVERVIEW.md`; no `#[allow]` added.
2. Dev container: `/usr/local/lib/libonnxruntime.so` is missing, so test binaries do not link. Tests ran with `LIBRARY_PATH` and `LD_LIBRARY_PATH` set to a copy of 1.20.1 in the session scratchpad. `scripts/ci/ort-install.sh` installs it; not run, because it changes the system.
3. `just` is not installed here. The command of `size-ratchet-gate` was run directly and exited 0, but it compares commits, so it does not see this uncommitted work. Both files are under their limits (500 / 1,000). Repeat after the commit.
4. After a failed `assume` the process may have lost its groups or gid. C2 must only refuse and exit (documented on the function).

No departures from the pseudocode.

Unimatrix entries consulted: #6531, #6020, #5723, #6316

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #5723 (permission tests as root) and #6316 (boot tests) read; ADR #6531 and #6020 applied
- Stored: entry #6538 "Test process-wide user switches by re-running the same unit test as root through sudo and setpriv, with a done-marker" via context_store
