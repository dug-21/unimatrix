# vnc-051-agent-3-dangling-link-error Report (C10, GH #1204)

## Files
- `crates/unimatrix-engine/src/state_dirs.rs` (383 lines): `missing_link_target` (new, pub), `create` uses it on failure; 4 new tests. Not committed.

## Tests
- `cargo test -p unimatrix-engine`: 526 passed, 0 failed, 1 ignored. After a final formatting-only change, only the 8 `state_dirs` tests were re-run: 8 passed. The 4 existing ones are unchanged.
- Baseline: the `ensure_data_directory` and link-loop tests were run on the old code first. Kind was `AlreadyExists` ("File exists (os error 17)"); only the text assertions failed.
- `cargo clippy -p unimatrix-engine --all-targets -- -D warnings` and rustfmt on the file: clean.
- Size gate: `just` is not installed here, so its command was run directly (`node scripts/ci/check-rust-file-size.js --feature-gate auto --mode enforce`): PASS. It compares commits, so it did not see this uncommitted change; the file is under the 500-line limit by `wc -l`. Re-run after the commit.
- Not run: `cargo build --workspace`, `just rust-test`.

## Issues
1. Test plan departure: it says a missing `vector` is created 0700. The code before and after gives 0755 at most (`state_dirs::ensure`; only the data directory is 0700). The test asserts the existing behaviour (AC-40). The plan needs correcting.
2. Chain of links: the text names the first link's target, which is itself the dangling link, as "missing". This follows the pseudocode; the last target in the chain is not named.
3. Not done, outside this component's file: the CLI cases (AC-20, B-10; `tests/snapshot_slug_cli.rs` does not exist yet) and the server-start case (`tests/state_dir_boot_warnings.rs`). Both need an owner.
4. Environment: `/usr/local/lib/libonnxruntime.so` is missing, so test binaries do not link. Worked around with the repo's hash-pinned install script and `ORT_PREFIX` in the session scratchpad, plus `LIBRARY_PATH`/`LD_LIBRARY_PATH`. Nothing installed system-wide. `just rust-test` will stop on this until ORT is installed.
5. `cargo test -p unimatrix-engine` rewrites `bindings/fixtures/request_hookinput_flatten.json` and `request_record_event.json` with sorted keys (#5750). Restored with `git restore`; check for them before committing if anyone runs that command again.

Unimatrix entries consulted: #6020 (full); #5750 (search result). No ADR of the feature covers C10.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries, none specific to this change
- Stored: nothing novel to store -- the only trap met (fixtures rewritten by an isolated `-p` run) is already #5750
