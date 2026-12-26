# Agent Report: 1121-investigator (bugfix-1121)

Diagnosis only; no code changed. Each section below is also posted on its GH issue.

Unimatrix entries consulted: #80, #667, #4575, #4951, #4972, #5083, #5087, #5091, #5694, #5695, #6163, #6165, #6166, #6187, #6202. Stored: #6204.

---

## Bug Investigation Report: 1121-investigator (#1121)

### Root cause
`ProjectRegistry::delete` (`crates/unimatrix-server/src/projects/delete.rs:16-97`) goes from `--confirm` to revoke to `remove_dir_all` (line 85) without checking for a live holder. The server opens each slug's store once at boot (`main.rs:1324-1471`, `http_provision.rs:172`), so its open file handles outlive the unlink. At shutdown it dumps every per-slug index (`infra/shutdown.rs:195`), and `dump` calls `create_dir_all`, which recreates the directory.

### Reproduced (debug build of this branch, throwaway HOME, real HTTPS daemon)
| Item | Result |
|---|---|
| Purge while live | rc 0; old token 401; server keeps serving |
| Token issued after the purge reads old data | **Confirmed**: search returned the purged entry |
| Purged embeddings written back | **Confirmed**: shutdown wrote `vector/unimatrix.hnsw.data` (3124 B) and `.graph` |
| Writes in the window are lost | **Confirmed**: store reported success; no `unimatrix.db` existed afterwards |

### How the CLI can tell that a server holds the slug
| Mechanism | Verdict |
|---|---|
| PID file + `is_unimatrix_process` (used by `import --slug`) | No. It covers one `--project-dir` and does not say which slugs are loaded. In a one-off container, PID 1 is the CLI itself, so a stale file containing `1` is a false match. |
| flock on `unimatrix.pid` | No. Stale-safe, but still not per slug; the server continues without it if acquiring fails (`main.rs:915`). |
| `[[projects]]` on disk | No. Read only at boot, and the current docs tell operators to edit it before the restart. |
| Socket / health endpoint | No. Neither reports slugs; not reachable from another container. |
| SQLite locks | No. Depends on pooled connections being open, and probing opens the database. |
| **Shared flock on the slug directory, held by the server** | **Yes** |

### Proposed fix
1. Server: before opening each slug, open `{base}/{slug}` and take a shared non-blocking flock. Then check that the DB exists. Keep the handles in `main` until after `graceful_shutdown`, because the dump runs there.
2. Purge: after the `--confirm` check and before reading token tables, take the exclusive non-blocking flock. If it is held, exit non-zero with the agreed message. Any other lock error also refuses. Hold the lock through `remove_dir_all`.

How this handles the listed cases:
- **Several servers or `--project-dir`s under one HOME:** shared locks coexist; any one of them blocks the purge.
- **Stale PID / SIGKILL:** the kernel releases the lock.
- **Registered but not loaded, or stdio/UDS server:** no lock, so purge is allowed.
- **Server starting during a purge:** its shared lock fails, and the slug is skipped (see #1122).
- **Containers:** tested with two containers sharing a volume: refused while held, acquired after `docker kill`. No new file is created.

Plain `delete` destroys nothing and needs no refusal.

### Contract changes
- Purge exits 1 while the slug is served, where it exited 0.
- **The documented `docker exec ... --purge` stops working while the slug is served.** Either run `project delete <slug>`, restart, then purge with `docker exec` (needs the #1122 stanza removal), or stop the server and use `docker run --rm -v <mount>:/data <image> --project-dir /data project delete ...`. The docs' claim that purge cannot run with the server stopped is wrong.

### ADRs
- #6165 (vnc-050 ADR-001): the purge order needs the lock step added.
- #5695 (vnc-048 ADR-003) uses a PID check for import. No conflict; import is unchanged.
- The slug-directory lock needs a new ADR.

### Missing tests
- infra-001, `lifecycle_http_server`: purge while live gives rc != 0 and the agreed message; the DB still holds its entry, `tokens.json` is byte-identical, and the old token still gets 200. After `halt()`, purge succeeds and `vector/` does not come back.
- Same fixture: plain delete, restart, purge on the running server succeeds.
- Rust: shared lock held means refused and unchanged; lock released with a stale PID file means allowed.

The existing #1089 test always halts the server first, so it could not catch this.

### Risk
- **Blast radius:** boot loop, shutdown lifetime, purge.
- **Main regression risk:** dropping the handles before the dump reopens the bug.
- **Limits:** a server still running a pre-fix binary holds no lock, so restart it after upgrading. On network filesystems, flock may be unsupported (not tested); purge then refuses.
- **Confidence:** high.

### Knowledge Stewardship
- Queried: context_briefing, context_search -- #5695, #6165, #6187, #667, #4575
- Stored: #6204 (destructive CLI commands need a lock on the resource itself)

---

## Bug Investigation Report: 1121-investigator (#1122)

### Root cause
Two parts:
1. `register` writes the stanza (`projects/config_write.rs`), but nothing removes it. Both delete paths only print a reminder (`projects/delete.rs:46` and `:94`).
2. At boot, one missing store is fatal for the whole server: `build_project_server` returns an error (`http_provision.rs:177`) and the loop propagates it with `?` (`main.rs:1409`).

### Reproduced
- After a purge, `serve` exits 1: `slug 'arch-a' in [[projects]] is not registered (no store at ...)`. The healthy second project goes down too.
- Plain `delete` prints "de-registered", but `project list` still shows the slug, and `register` refuses it as "already registered and routing".

### Proposed fix: both
**Remove the stanza**, for purge and plain delete:
- Add `remove_project_stanza` next to `ensure_project_stanza`, with the same atomic write.
- Edit only the command's own `{data_dir}/config.toml`, the file `register` writes. Do not edit other project dirs, the global config or `UNIMATRIX_CONFIG`.
- Purge order: lock, read token tables, check that the config parses, revoke, remove the stanza, destroy. A malformed config stops purge before any change.
- A purge of a slug with no data but a leftover stanza removes it and succeeds.

**Tolerate a missing store at boot.** Removal alone is not enough: stanzas can sit in a file the command does not edit, and existing deployments already have stale ones.
- In the `main.rs` loop, before `resolve_slug_config`, skip a slug whose store is missing and log an ERROR that names the slug, the path and the remedies.
- Its requests get the existing unknown-project 404. The store is still never auto-created.
- Skip only on "not found" (`try_exists`). Permission errors, corrupt databases and bad per-slug config stay fatal.
- Log the count of loaded slugs, not configured ones (`main.rs:1491`).

Plain delete is included because it is what "de-register" was specified to do (vnc-034 D4), and the container purge path in #1121 depends on it.

### Contract changes
- `project delete` now edits `config.toml`; the README says it does not. Like `register`, the rewrite drops comments in that file.
- A server with a missing store boots instead of exiting. **If `/data` slug directories are missing entirely, it comes up healthy but serves nothing**; today it fails to boot.

### ADRs
- #6166 (vnc-038 ADR-007) covers only the write; it needs the removal added.
- #5083 (vnc-038 ADR-004): consistent (unknown slug is a hard error, no fallback).
- The vnc-034 rule "missing store fails loud" (OQ-PR-5) changes from a failed boot to an ERROR log plus 404. This needs an architect decision.

### Missing tests
- infra-001: two projects, purge one, restart; the other serves, and the purged slug's stanza is gone.
- infra-001: put the stale stanza back, restart; the server boots and logs the ERROR.
- Rust: removal keeps other sections and stanzas; a malformed config changes nothing; delete then register re-attaches **without** `set_routing(&[])`. Existing tests use that call to simulate the operator's edit, which hid this gap.

### Risk
- **Blast radius:** boot loop, config writer, both delete paths.
- **Regression risk:** masking a real missing-volume fault, as above.
- **Confidence:** high.

### Knowledge Stewardship
- Queried: context_briefing, context_search -- #5091, #6166, #5083, #6187, #6202
- Stored: nothing separate for this issue; see #6204 on #1121

---

## Bug Investigation Report: 1121-investigator (#1123)

### Root cause
Slug directories and server data directories are siblings under `{HOME}/.unimatrix`. A data directory's name is 16 lowercase hex characters (`compute_project_hash`, `unimatrix-engine/src/project.rs`), which is a valid slug. `delete` checks only the charset (`projects/delete.rs:22`) and then removes whatever is at that path.

### Reproduced (server stopped, throwaway HOME)
| Command | Result |
|---|---|
| `delete <hash> --purge --confirm <hash>` | rc 0; the whole data dir is gone: `token`, `tokens.json`, `tls/`, `config.toml`, DB |
| `delete bin --purge --confirm bin` | rc 0; `bin/` deleted. The npm client keeps its launcher there. `pkg` is exposed the same way. |
| `register <hash>` | rc 0; "re-attached" and **written to `[[projects]]`**, so the server's internal store would be routed as a project after a restart (serving it was not tested) |
| `delete <hash>` | rc 0; "de-registered" |
| Purge of a slug that is a symlink | rc 0 and "purged", but only the link is removed; the target survives |

Case is not an exposure: slugs are lowercase only. Traversal is already blocked by the charset.

**Other commands:** `export`/`import --slug` also accept a hash name. That is a recorded decision (#5694, vnc-048 ADR-002), so leave it. `client-bundle` requires a routed slug.

### Proposed fix
Add one guard in `projects/`, called by `register` and purge before any change. **Do not put it in `validate_slug`**, which export and import share. Refuse when:
1. the name is reserved (delete should also use `validate_slug`);
2. the name is exactly 16 lowercase hex characters;
3. the path is a symlink or not a directory;
4. the directory holds `token`, `tokens.json` or `tls`;
5. for purge, the directory is non-empty and has none of `unimatrix.db`, `vector`, `config.toml` (covers `bin` and `pkg`).

Rule 2 is needed because a stopped local data directory can look the same as a slug directory (#4972).

Plain `delete` should still accept a hash name that is in `[[projects]]`, so that a mistaken registration can be undone.

### Contract changes
- `register` and purge refuse 16-hex names such as `deadbeefdeadbeef`. A genuine project with such a name keeps running but can no longer be purged by the CLI.
- Purge refuses symlinked slug directories.

### ADRs
- #6166 (vnc-038 ADR-007): `register` gains a refusal.
- #4951 (vnc-034 ADR-004): the slug charset itself is unchanged.
- Boot validation of `[[projects]]` should not change, or an existing entry could stop the server.

### Missing tests
- Purge and register of the own hash and of another project dir's hash: refused, directory unchanged.
- Purge of `bin`, of a symlink and of a reserved name: refused, unchanged.
- Purge of a leftover slug directory without a DB still works.
- Plain delete of a routed hash removes only the stanza.

### Risk
- **Blast radius:** register and delete only.
- **Regression risk:** rule 5 refusing a legitimate leftover directory; covered by a test above.
- **Confidence:** high.

### Knowledge Stewardship
- Queried: context_briefing, context_search -- #4972, #5694, #4951, #80
- Stored: nothing novel -- #4972 already records that hash names are valid slugs

---

## Bug Investigation Report: 1121-investigator (#1131)

### Root cause
`revoke_all` (`projects/slug_tokens.rs:75`) collects revoked tokens across all tables and returns them only if every table succeeds. The caller prints afterwards (`projects/delete.rs:68`). If a later table fails, the error lists only labels, so the other slugs lost by a multi-slug token are never printed. The re-run skips tokens that are already revoked, so it cannot recover them.

### Reproduced
Two tables, the first with token `multi` for alpha, beta and gamma, the second not writable (used as a stand-in for a different owner; both fail when the writer is acquired):
- First purge: rc 1, `tokens already revoked: multi`. Beta and gamma are not mentioned.
- Re-run after the fix: prints only `revoked client token 'solo'`.

No CLI command creates multi-slug tokens today, so this needs a hand-edited `tokens.json`. Severity is low.

### Proposed fix: print per table
Have `revoke_all` report each table's rows through a callback as soon as that table is written, and have `delete` print `revoked_line` there. Keep the label list in the error.

**Why not an owner pre-check:** it covers only wrong ownership. A full disk, a failed rename or a permission change between check and write would still lose the output. Printing per table covers every failure after a revoke, so the pre-check is unnecessary.

### Contract changes
On a partial failure, stdout now has the `revoked client token ...` lines before the error. Exit code, error text and the success output are unchanged. The manual recovery steps in `docs/client-setup.md` (line 108) can be removed.

### ADRs
No conflict. #6165 already says purge prints the labels and the other slugs each token loses; this makes that true on failure too.

### Missing test
Extend `test_purge_revoke_failure_reports_progress_and_keeps_data`: put a multi-slug token in the first table and assert that the other slugs are reported when the second table fails. The existing test uses single-slug tokens and checks only the label.

### Risk
- **Blast radius:** purge only; `revoke_all` has one caller.
- **Regression risk:** low.
- **Confidence:** high.

### Knowledge Stewardship
- Queried: context_briefing -- #6165, #6187
- Stored: nothing novel -- local reporting-order defect

---

# Addendum: re-verification on base 37413850 (#1099, d4f80545)

**Verdict: the approved design does not change.** Two implementation details need to be exact (see the end). Checked by reading the code and by rerunning the reproduction on a build of this base. No code changed.

## 1. The #1121 root cause still holds
- Purge still has no check for a live server; `projects/delete.rs:85` removes the directory. #1099 did not touch `projects/`, `infra/shutdown.rs` or the store crate.
- The server still opens each slug at boot (`main.rs:1293`, `:1378`) and dumps every slug's index at shutdown (`infra/shutdown.rs:195`). `dump` still starts with `create_dir_all` (`unimatrix-vector/src/persistence.rs:39`).
- Rerun: purge of a live slug exits 0 and removes the directory; shutdown then recreates `vector/` with the purged vectors.

## 2. The background rebuild
- **When:** at boot only, when the loaded graph has an old or missing `graph_revision` (`infra/vector_boot.rs:30`, `persistence.rs:270`).
- **Where:** a detached OS thread, `hnsw-rebuild` (`graph_rebuild.rs:65-83`), one at a time per process (`:28`).
- **Slug-dir writes:** none directly. It copies from memory, builds in memory and swaps (`:94-148`). Confirmed: after a forced rebuild, names, sizes and mtimes under `vector/` were unchanged. The new `graph_revision` reaches disk only at the next dump.
- **Indirect access:** it briefly holds the index (`:180-187`, `:200-203`), which holds the store. If it drops the last reference, closing SQLite on that path could touch `unimatrix.db-wal` and `-shm` (inferred, not observed).
- **Lifetime:** nothing joins it, so it can outlive the dump and `main`'s locals. It ends with the process.
- **Coverage:** yes. The lock is taken before the store is opened, so before the thread exists, and forgotten handles last until process exit. This is a further reason for F2: a guard dropped at the end of `main` could be released while this thread runs.

Nothing else in #1099 writes to a slug directory.

## 3. Shutdown-dump risk
Dump path and order are unchanged; `graceful_shutdown` is still the only server code that dumps. With a rebuild running:
- The dump holds the graph read lock and the swap needs the write lock (`persistence.rs:52-55`, `graph_rebuild.rs:134`), so the files and the revision marker always match.
- Before the swap, the old graph is dumped without a revision and rebuilt at the next boot. After it, the new graph is dumped.
- The dump can wait for a swap in progress. That only delays exit, and the lock is still held.

The #1121 regression risk is unchanged.

## 4. Names in a slug directory
#1099 adds no file name, only the `graph_revision` line in the metadata file.

| Location | Names |
|---|---|
| Top level | `unimatrix.db`, `unimatrix.db-wal`, `unimatrix.db-shm`, `config.toml`, `vector/` |
| Top level, SQLite temporary | `unimatrix.db-journal` (possible while a DB is created; not observed) |
| Top level, old-schema migration | `unimatrix.db.v5-backup`, `unimatrix.db.v8-backup` (`migration.rs:1744`, `:2319`, `:2546`) |
| `vector/` | `unimatrix-vector.meta`, `unimatrix.hnsw.graph`, `unimatrix.hnsw.data` |
| `vector/`, temporary (left only by a crash or failed dump) | `.unimatrix.tmp.hnsw.graph`, `.unimatrix.tmp.hnsw.data`, `.unimatrix.hnsw.graph.tmp`, `.unimatrix.hnsw.data.tmp`, `.unimatrix-vector.meta.tmp` |

Operators may add their own files. Server data directories hold more names (`token`, `tls/` and so on); rule 4 covers those.

The #1123 content check is unaffected by #1099, but the list exposes a gap that was already there. `-wal` and `-shm` remain after a clean stop (observed). A purge that fails partway could leave only those or a backup file, and rule 5 would then refuse the re-run that the error message asks for.

## Implementation details to get right
1. **Rule 5:** accept any top-level name starting with `unimatrix.db`, not only `unimatrix.db` itself. Test: a directory holding only `unimatrix.db-wal` can be purged.
2. **F2:** forget the handles as soon as the boot pre-pass returns, before the first `build_project_server` call. If that call fails for a later slug, `?` would otherwise drop the guards while earlier slugs' stores and rebuild threads are still alive.

Line numbers in the main report predate the rebase: the boot loop is now `main.rs:1293-1440`, and the slug-count log is `main.rs:1460`.

**Not covered:** `import --slug` writes `vector/` from the CLI process (`embed_reconstruct.rs:110`) without the lock. That is already the D-H09 follow-up.

**Confidence:** high.

## Knowledge Stewardship
- Queried: context_get -- #6159 (bugfix-1099 ADR-001) matches the code: the rebuild does not change the disk
- Stored: nothing novel -- #6204 already covers holding the lock for the process lifetime
