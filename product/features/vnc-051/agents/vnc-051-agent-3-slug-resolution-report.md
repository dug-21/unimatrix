# vnc-051-agent-3-slug-resolution report (C9)

## Files
- `crates/unimatrix-server/src/projects/slug_store.rs` (180 lines): `find_slug_store`, `SlugStoreError`, `From<SlugStoreError> for ServerError`, `base`/`slug` on `SlugStorePaths`, corrected "no store found" text. `resolve_slug_store` keeps its signature and wraps `find_slug_store`. `ensure_routed_slug` behaviour unchanged.
- `crates/unimatrix-server/src/projects/slug_store_tests.rs` (447 lines, new): the inline tests moved here unchanged apart from indentation and formatting, plus 8 new tests.

## Tests
- `cargo test -p unimatrix-server --lib -- slug export::`: 219 passed, 0 failed (20 in `slug_store`: 12 existing, 8 new).
- `--test export_integration --test import_integration`: 59 passed, 0 failed.
- States covered: present, missing, no database, dangling link (store and database), plain file, directory 0000, link loop, invalid/reserved/traversal slug. Each `find_alpha` lookup also checks that the base is unchanged.
- Size ratchet: PASS, but it compares commits, so it did not see these uncommitted files. Both are under their limits.

## Issues
1. Not done, outside this component's file: the AC-30/AC-39/AC-48 CLI rows in `tests/snapshot_slug_cli.rs`, including the 14-cell exit-code baseline. The baseline must come from a binary of the merge base (`ac711b71`) or v0.13.2, not from this tree.
2. `just` is not installed here; the recipe's command was run directly (`node scripts/ci/check-rust-file-size.js --feature-gate auto --mode enforce`). `just rust-test`/`rust-clippy` were not run.
3. ONNX Runtime is missing from `/usr/local/lib`, so server tests do not link. Tests ran with `LIBRARY_PATH` and `LD_LIBRARY_PATH` set to a copy another agent had installed in the session scratchpad.
4. `SlugStorePaths.base` gives a `dead_code` warning until C2 reads it (expected, OVERVIEW.md build order).
5. The unreadable-directory test skips as root (`skip_if_root`); it ran here as uid 1000.

Departures from pseudocode: none. The test move happened in the same uncommitted change, not as a separate commit.

Unimatrix entries consulted: #6020, #6537, #6521, #5694, #5693

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries; relevant: #5693, #6521, #4972
- Stored: nothing novel to store -- the missing/cannot-look distinction is already in ADR #6537 and D-057
