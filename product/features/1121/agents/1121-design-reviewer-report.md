# Design Review: 1121-design-reviewer (bugfix-1121: #1121, #1122, #1123, #1131)

**Assessment: APPROVED WITH NOTES.** The diagnosis and the slug-directory flock are right. F1 to F5 must go into the fix. No code changed, no ADR stored.

## Findings

| # | Sev | Issue | Finding | Required change |
|---|-----|-------|---------|-----------------|
| F1 | High | #1122 | Removing the stanza "with the same atomic write" brings #1113 (open) onto the purge path. `docker exec` can run with umask 0000, so `config.toml` is written 0666. The next boot rejects it, falls back to defaults, and HTTP does not come up. With `-u 0` the file also becomes root-owned. | The shared writer in `projects/config_write.rs` sets mode 0600 explicitly, opens the temp file with `create_new`, gives the file to the data dir's owner when run as root, and refuses any other uid. Do not take `tokens.lock`: a root-owned lock (#1117) would then break `register`. This also fixes #1113. |
| F2 | High | #1121 | Keeping the handles in a `main` local until after `graceful_shutdown` depends on drop order. Spawned HTTP connection tasks are not joined, so they can outlive the async fn's locals. | Never drop the handles: `std::mem::forget` them once boot has taken them. Only process exit releases the lock, which covers the dump and every exit path. |
| F3 | Med | #1121 | Lock-then-check misses one case: the server opens the directory, a purge and a re-register replace it, then the server locks the deleted inode. Tested: that lock succeeds, and a later purge can lock the new directory. | After locking, on both sides, compare (dev, ino) of the handle with the path. Server: retry once, then treat as unavailable. Purge: refuse. |
| F4 | Med | #1123 | Rule 5 covers purge only. `register bin` creates `unimatrix.db` inside `bin/`, so a later purge passes rule 5 and deletes the launcher. | Apply rule 5 to `register` too. An empty directory, or one holding only a pre-placed `config.toml`, stays allowed. |
| F5 | Med | #1122 | `[[projects]]` merges by whole section (`config.rs:4409`). Removing the last stanza from the project file makes the global file's list apply again. `UNIMATRIX_CONFIG` can also still declare the slug. The slug then stays served after a restart. | After removal, reload the merged config. If the slug is still declared, print a warning that says so and names the other two places. Exit code unchanged. |
| F6 | Med | #1121 | Not specified: what the server does when the shared lock fails for a reason other than "held" (for example, a filesystem without flock). | Log a WARN and serve the slug. Purge on that filesystem refuses on any lock error, and its message gives the manual route (stop the server, remove the directory). |
| F7 | Med | all | `main.rs` (2483 lines) is over the size limit and may not grow (#6020). `projects/tests.rs` is also over. | Put the boot pre-pass and lock in a new `projects/slug_lock.rs`; keep `main.rs` line-neutral. New tests go in new files. |
| F8 | Low | #1122 | `ensure_project_stanza` reads with `unwrap_or_default()`, so an unreadable config is treated as empty and overwritten. | Only "not found" means empty, for both add and remove. |
| F9 | Low | #1121 | Since Rust 1.89, `File::try_lock_shared` is a std method and shadows the `fs2` one, with a different error type. | Call `fs2::FileExt::try_lock_shared(&f)` explicitly (ADR #189). |
| F10 | Low | #1121 | Any local user who can read a slug directory can hold a flock on it, which blocks purge or makes boot skip the slug. | Accept. Availability only, and the ERROR log names the slug. |

## Checks with no finding
- **Hot path:** none. One open and one flock per slug at boot, plus one descriptor per slug. Nothing on requests or ticks.
- **Child processes:** std opens files close-on-exec. Tested: a live child does not keep the lock. The daemon launcher spawns before any slug is opened.
- **Stdio, local and HTTP-off servers:** they never open slug stores, so they take no lock.
- **Platforms:** the server crate already uses Unix-only APIs without a cfg guard (`http/state_owner.rs`), so no Windows branch is needed.
- **Dump sites:** `graceful_shutdown` is the only one in the server that writes a slug's `vector/`.

## Revised approach

### #1121
1. **Boot:** a pre-pass over `project_slugs` opens each slug directory, takes the shared non-blocking lock, checks the inode (F3), then checks the DB with `try_exists`. It returns the loadable slugs and their guards. `main` iterates over that list and forgets the guards (F2).
2. **Purge order:**
   1. validate the slug, check `--confirm`, run the #1123 guard
   2. take the exclusive lock and check the inode
   3. read all token tables
   4. remove the stanza
   5. revoke, printing per table
   6. destroy the directory

   The stanza goes before the revoke because `register` can restore it, while a revoke is permanent. A malformed config then stops the purge without a separate pre-check.
3. **Refusal message:** the agreed text, plus the second remedy: `or run 'project delete <slug>', restart the server, then re-run`.
4. **No slug directory:** nothing to lock. Purge still cleans tokens and the stanza.

### #1122
- `remove_project_stanza` for both delete paths, using the fixed writer (F1, F5, F8). Drop the `projects` key when it becomes empty.
- Plain delete succeeds if the data or the stanza exists, and errors if neither does.
- Boot skips a slug whose store is missing or whose lock is held by a purge, with an ERROR naming the slug, path and remedies.
- Boot still fails if projects are declared and none can be loaded.
- Permission errors, corrupt databases and bad per-slug config stay fatal. Log the loaded count.

### #1123
- The proposed guard, with rule 5 also applied to `register` (F4). Keep it out of `validate_slug` and out of boot validation.
- Plain delete still accepts a 16-hex name, so a mistaken registration can be undone.

### #1131
- As proposed: report through a callback after each table is written. No owner pre-check.

## The four open questions

| Question | Recommendation |
|---|---|
| Changed container purge procedure | **Accept.** Document `project delete <slug>`, `docker restart`, then `docker exec ... --purge` as the main route; it needs no mount flags. Give the stopped-server `docker run --rm -v ...` route as the alternative. |
| Boot with a missing store | **Skip it with an ERROR if at least one project loads. If none loads, keep failing the boot.** Nothing healthy is being protected in that case, and booting would hide a missing volume behind a green health check. The cost: a host daemon that also serves a local store over UDS stays down, as today. The error must name the one-off `project delete` and `project register` commands, because `docker exec` cannot reach a container that is restarting. An empty `[[projects]]` still boots (#5083), so purging the last project is safe. |
| Plain delete removes the stanza | **Yes.** It is what de-register means, `register` restores it, and the container procedure needs it. The output must say that the server keeps serving the slug until it restarts. |
| Refuse all 16-hex slugs | **Yes, in `register` and purge only.** A stopped data directory cannot be told from a slug directory by its contents. A real project with such a name keeps running; to destroy it, de-register it, stop the server and remove the directory by hand. |

## Scope
Nothing exceeds bugfix scope. F1 also fixes #1113, so the primary should decide whether this PR closes it.

Left out, with no change here:
- `import --slug` and `register` do not take the slug lock, so running either during a purge is still a race.
- `/health` does not report skipped slugs.
- #1117 (root-owned `tokens.lock`).

## Contract changes
- Purge exits 1 while the slug is served.
- `project delete` edits `config.toml`, and comments in that file are lost, as with `register`.
- `config.toml` is written 0600 and owned by the data dir's owner.
- `register` and purge refuse 16-hex names, symlinks, and directories that are not slug directories.
- A server with some missing stores boots; with all missing it still exits.
- A purge that fails partway may already have removed the stanza. The error must say so. Re-running is safe.

## Limits to document
- **Upgrade:** a server still running a pre-fix binary holds no lock. Restart it after upgrading and before any purge.
- The lock is visible only within one kernel. A CLI on a macOS host does not see a server inside a Docker VM.
- Replacing a slug directory under a running server detaches the lock.

## Tests to add to the investigator's list
- Stanza add and remove under umask 0000: mode 0600, and the server boots with HTTP.
- `register bin`-style directory refused; a directory with only `config.toml` still registers.
- Removing the last stanza while the global config declares the slug: warning printed.
- Exclusive lock held at boot: that slug is skipped, the others serve. All slugs unavailable: boot fails.
- Directory replaced between open and lock: detected on both sides.
- Revoke failure after stanza removal: data intact, re-run succeeds.

## ADR drafts (for after approval)

**New ADR-001 bugfix-1121: a server holds a shared flock on each slug directory it serves; purge needs it exclusively.**
- Context: config is read once at boot, and a PID does not say which slugs are loaded (#6204). Slug stores are shared by every `--project-dir` under a HOME.
- Decision: shared non-blocking flock on the directory inode, taken before the DB check, inode verified, held until process exit. Purge takes it exclusively through the destroy and refuses on any lock error. The server serves without the lock only when the filesystem does not support it.
- Consequences: covers several servers and containers on one kernel, and clears on SIGKILL. The limits above apply. `import` keeps its PID check (#5695).
- Rejected: PID file, config check, SQLite locks, evicting the store from a live server.

**New ADR-002 bugfix-1121: boot skips a project whose store is missing, and fails only when none loads.**
- Context: the vnc-034 rule OQ-PR-5 (missing store fails the boot) lives only in feature docs, so there is no ADR to supersede.
- Decision: ERROR log plus the existing 404; never auto-create; other errors stay fatal.
- Consequences: one stale stanza no longer stops the other projects. A skipped project is visible only in the log and in `project list`.

**Correct #6165 (vnc-050 ADR-001):** new purge order with the guard, lock and stanza steps; revoked labels are printed per table, also on failure.

**Correct #6166 (vnc-038 ADR-007):** `project delete` removes the stanza; `register` refuses 16-hex names and non-slug directories; the writer sets owner and mode.

No change: #5083, #4951, #5694, #5695, #189. Pattern #5091 becomes wrong once delete edits the config; correct it at retro.

## Unimatrix entries consulted
#80 (briefing summary), #189, #667, #4575, #4951, #4972, #5083, #5091, #5694, #5695, #6020, #6155, #6165, #6166, #6187, #6202, #6204

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing, context_get, context_lookup, context_search -- #6165, #6166, #6155, #6204, #6020 shaped the findings
- Declined: ADRs not stored; the human has not approved the approach. Drafts are above.
