# Agent Report: 1121-agent-1-fix (bugfix-1121)

Covers #1121, #1122, #1123, #1131, #1113 (with D-H11 and D-H12). Nothing committed.

## Implemented
- **#1121**: `projects/slug_lock.rs`. `claim_for_process` locks every declared slug (shared flock, inode check, one retry), returns the slugs that have a store, and forgets the handles before the first `build_project_server`. Purge takes the lock exclusively before it reads or changes anything.
- **Purge order**: guard, `--confirm`, lock, read token tables, remove stanza, revoke, destroy.
- **#1122**: stanza removal in both delete paths; no write when it is absent; warning when another config still declares the slug or the check cannot be done; boot skips a missing store and fails only when none loads.
- **#1123**: `projects/slug_guard.rs`, used by `register` and purge only.
- **#1131**: `revoke_all` reports each table's tokens as soon as that table is written.
- **#1113**: `config.toml` and the per-slug `config.toml` seed are written 0600 and given to the server's user. Model downloads and the hf-hub copy (`unimatrix-embed/src/cache_perms.rs`) are never group- or world-writable. A cache that already is gets a WARN, logged before anything is tightened.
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
- `unimatrix version --project-dir` still seeds a missing `config.toml` with the process umask. Not changed.

## Open issue
`register` under umask 0000 still creates `~/.unimatrix`, `{slug}/` and `{slug}/vector/` as 0777 (checked; the DB is 0644). Another local user could replace the files in them, `config.toml` included. This is outside D-H11 and needs a decision before #1113 is closed.

## For the PR body (CHANGELOG has no unreleased section)
- `project delete --purge` is refused while a server is serving the project. In a container: `project delete <slug>`, restart, then purge.
- Restart every server after the upgrade and before any purge: older versions are not detected.
- `project delete` removes the `[[projects]]` stanza and drops comments in `config.toml`.
- A declared project without a store is skipped at boot with an ERROR; boot fails only if none has a store.
- `register` and purge refuse 16-hex names, symlinks and directories that are not project stores.
- If the server warns that the model cache is writable by other users: remove that access, delete both the model cache (`/shared/models`) and the Hugging Face copy (`/data/.cache`), and restart. Changing permissions alone is not enough.
- A `config.toml` that is already 0666 is not repaired when `register` finds the stanza present.

`product/features/1088/architecture/ADR-INDEX.md` is modified in this worktree, not by this agent.

Unimatrix entries consulted: #6165, #6166, #6020, #6204, #6187, #6218, #6219, #6223, #6224 (full); #6163, #5091, #4990, #4992 (summary).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing, context_get, context_lookup, context_search -- the entries above
- Stored: lesson "Umask 0000 fixes: run the whole command under umask 0 and check every path it creates, directories included"
