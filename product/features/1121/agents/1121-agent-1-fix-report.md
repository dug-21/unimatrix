# Agent Report: 1121-agent-1-fix (bugfix-1121)

Covers #1121, #1122, #1123, #1131, #1113 (with D-H11 to D-H15). The rework for findings 2 and 3 is not committed.

## Implemented
- **#1121**: `projects/slug_lock.rs`. `claim_for_process` locks every declared slug (shared flock, inode check, one retry), returns the slugs that have a store, and forgets the handles before the first `build_project_server`. Purge takes the lock exclusively before it reads or changes anything.
- **Purge order**: guard, `--confirm`, lock, read token tables, remove stanza, revoke, destroy.
- **#1122**: stanza removal in both delete paths; no write when it is absent; warning when another config still declares the slug or the check cannot be done; boot skips a missing store and fails only when none loads.
- **#1123**: `projects/slug_guard.rs`, used by `register` and purge only.
- **#1131**: `revoke_all` reports each table's tokens as soon as that table is written.
- **#1113**: `config.toml` and the per-slug `config.toml` seed are written 0644 (D-H15, first 0600) and given to the server's user. Model downloads and the hf-hub copy (`unimatrix-embed/src/cache_perms.rs`) are never group- or world-writable. A cache that already is gets a WARN, logged before anything is tightened.
- **Docs**: `docs/client-setup.md`, `README.md`.

## Tests
| Run | Result |
|---|---|
| `cargo test -p unimatrix-server` | 5093 passed, 0 failed, 3 ignored |
| `cargo test -p unimatrix-embed` | 113 passed, 0 failed, 27 ignored |
| infra-001 `test_purge_safety.py` + `test_headless_access.py`, debug build | 22 passed |
| Same infra tests on the base commit's binary | the 3 regression tests fail, as they should |
| `just rust-fmt`, `just rust-clippy` | pass |

- **Flaky, not caused here:** `test_ac14_correlated_sweep_non_vacuous` (open: #1038, #833) failed in 2 of 4 full server runs. In repeated runs of the lib suite it failed 3 of 12 on the base commit and 5 of 12 on this branch. It can turn CI red.
- **Not run:** the rest of the workspace suite, the full infra smoke set, any test as root (the ownership hand-over test skips itself), and any real container.
- `just size-ratchet-gate` passed, but it compares HEAD, so it has not seen these uncommitted files. Run it again after the commit. By line count, every new file is under its limit and no over-limit file grew.

## Choices to review
- The per-slug `config.toml` seed was not named in the design. It has the same defect and stops the next boot, so it follows the same rule.
- `model-download` now logs warnings to stderr. It had no log output, so the D-H12 WARN would have been lost.
- `register` checks the caller's user before it creates a store.
- No non-unix branch in the server crate: `http/state_owner.rs` already makes it unix-only. The embed crate has one.

## D-H13: state directories and root hand-over (ADR-004, #6238)
- `unimatrix-engine/src/state_dirs.rs`: creates directories 0755 at most and removes group/other write from existing ones. Used by `ensure_data_directory` (every command and server boot: `~/.unimatrix`, the data dir's `vector/`), `register` and the hook event queue. The index dump (shutdown, import) creates `vector/` 0755.
- `projects/store_dirs.rs`: `register` corrects `{slug}/` and `vector/` for new and re-attached projects. As root it then closes the store and gives `unimatrix.db`, `-wal`, `-shm`, `vector/` and `{slug}/` to the server's user. Links are refused.
- Projects that are already registered are corrected at server boot, with a WARN.
- Docs: `docs/client-setup.md` (start the server once before running commands as root; repair of a root-owned store).

| Run | Result |
|---|---|
| `cargo test -p unimatrix-server` | 5098 passed, 0 failed, 3 ignored |
| `cargo test -p unimatrix-engine` / `-p unimatrix-vector` | 520 passed, 1 ignored / 130 passed |
| infra-001 `test_purge_safety.py` + `test_headless_access.py` | 25 passed |
| `just rust-fmt`, `just rust-clippy` | pass |

- An earlier server run failed on `test_ac14_correlated_sweep_non_vacuous` (the known flake) and on an error message this change had reworded; the wording was restored.
- `test_server_can_use_a_store_registered_as_root` ran for real with `sudo`: register as root under umask 0000, then a server as uid 1000 wrote to the store. It skips itself without passwordless sudo. Not run in a container.
- Control: with a root-owned store the server does not start (`attempt to write a readonly database`).

Not covered:
- A de-registered project's directory stays writable until it is registered again.
- `~/.unimatrix` owned by another user cannot be corrected: WARN at server boot, silent in CLI commands (they have no log output).
- The Node client creates `~/.unimatrix` with the process umask in `credstore.js` and `trust.js`. The next Rust command corrects the mode.

## D-H14 and D-H15: umask and hand-editable config (ADR-004, #6243)
- `infra/umask.rs`: the binary ORs 022 into its umask as the first statement of `main`. A stricter umask is kept.
- Both `config.toml` files are written 0644 with the same owner rule. `create_exclusive` takes the mode; `tokens.json`, `token` and `tokens.lock` stay 0600.
- The two config permission messages in `infra/config.rs` now recommend 0644.
- Docs: `docs/client-setup.md`, "Editing a project's `config.toml`".
- Why 0644: with 0600, a `docker cp` round trip (checked with Docker) left the file `1000:1000 0600`, unreadable for a server with UID 65532.

| Run | Result |
|---|---|
| `cargo test -p unimatrix-server --no-fail-fast` | 5099 passed, 0 failed, 3 ignored |
| infra-001 `test_purge_safety.py` + `test_headless_access.py` | 29 passed, none skipped |
| `just rust-fmt`, `just rust-clippy` | pass |

- `test_ac14_correlated_sweep_non_vacuous` (the known flake) failed in one repeat of the lib suite. The lib suite also failed once in a run whose log was overwritten, so that test is not known.
- The copy-back test changes the file's owner with `sudo` instead of running `docker cp`. It and the root cases skip themselves without passwordless sudo.
- The import test was not run against a build without the umask change.

## Rework 1: security review of PR #1153 (D-H16 to D-H18)
- **Finding 1** (`d8964ffa`): a hub file is installed only if it resolves to a regular file inside the hub repo directory. A repo directory that is a symlink is refused.
- **Finding 2**: mode changes no longer follow a symlink at the path (`cache_perms.rs`, `state_dirs.rs`). The mode is set through a handle that is compared with the checked file. A symlinked `~/.unimatrix`, project directory or `vector/` still works; if others can write to the target, it gets a WARN instead of a change.
- **Finding 3**: tightened, with a WARN per file, at server boot and when `register` re-attaches a store. Covers the files in `{slug}/` and `{slug}/vector/`. A WARN alone would leave them editable by any local user. `{slug}/config.toml` is left alone: the server checks its mode when it loads it.
- **Hard links**: accepted, no code.

| Check | Result |
|---|---|
| `cargo test -p unimatrix-server --no-fail-fast` | 5113 passed, 0 failed, 3 ignored |
| `cargo test -p unimatrix-engine` / `-p unimatrix-embed` | 522 passed, 1 ignored / 116 passed, 27 ignored |
| infra-001 `test_purge_safety.py` + `test_headless_access.py` | 29 passed, none skipped |
| New tests with each fix disabled | fail, as they should |
| `just rust-fmt`, `just rust-clippy` | pass |

New tests: `test_mode_changes_do_not_follow_symlinks`, `test_deny_others_write_does_not_follow_symlinks`, `test_ensure_data_directory_works_behind_a_symlink`, `test_writable_store_files_are_tightened_at_boot_and_on_reattach`, `test_boot_changes_no_mode_through_a_symlink`. `test_server_corrects_writable_directories_at_boot` now covers files too.

Limits:
- Behind a symlink nothing is corrected, only reported. CLI commands have no log output, so for `~/.unimatrix` the report comes at server boot.
- Only a symlink at the path itself is refused. If `~/.unimatrix` is a symlink, the real directories inside it are still corrected.
- `ensure_data_directory` still sets the `{hash}` data directory to 0700 through a symlink. It did so before this branch and is not in finding 2. Not changed.
- The files of de-registered projects are corrected only when they are registered again.

## For the PR body (CHANGELOG has no unreleased section)
- Group and other write access is removed from `~/.unimatrix`, project directories and `vector/`. Setups that relied on it lose it. The same goes for files in a project store, except `config.toml`; behind a symlink the server only warns.
- A store registered as root by an older version keeps the server from starting; `docs/client-setup.md` has the repair.
- `project delete --purge` is refused while a server is serving the project. In a container: `project delete <slug>`, restart, then purge.
- Restart every server after the upgrade and before any purge: older versions are not detected.
- `project delete` removes the `[[projects]]` stanza and drops comments in `config.toml`.
- A declared project without a store is skipped at boot with an ERROR; boot fails only if none has a store.
- `register` and purge refuse 16-hex names, symlinks and directories that are not project stores.
- If the server warns that the model cache is writable by other users: remove that access, delete both the model cache (`/shared/models`) and the Hugging Face copy (`/data/.cache`), and restart. Changing permissions alone is not enough.
- A `config.toml` that is already 0666 is not repaired when `register` finds the stanza present.

`product/features/1088/architecture/ADR-INDEX.md` is modified in this worktree, not by this agent.

Unimatrix entries consulted: #6165, #6166, #6020, #6204, #6187, #6218, #6219, #6223, #6224, #6226, #6238, #6243 (full); #6163, #5091, #4990, #4992 (summary).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing, context_get, context_lookup, context_search -- the entries above
- Stored: entry #6236, lesson "Umask 0000 fixes: run the whole command under umask 0 and check every path it creates, directories included"
