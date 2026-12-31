# vnc-051: `unimatrix snapshot --slug`

**Status:** approved with changes (D-015). Later decisions, including `--dry-run` (D-028) and the design-phase additions (D-029 to D-081), are folded in. No open questions.

Binding decisions: `product/features/vnc-051/DECISIONS.md` (D-001 to D-081), cited below as "D-nnn". Decisions of bugfix-1190 are cited as "1190 D-nnn".

## Problem Statement

`unimatrix snapshot` reads only the store of the hashed project directory (`.unimatrix/<hash>/`). In the personal-cloud model each project has its own store (`/data/.unimatrix/<slug>/`), so an operator cannot snapshot a project. The runtime image is distroless: there is no shell or `sqlite3` as a fallback.

This blocks ass-115, cloud-side eval baselines and the #1240 verification step. The same code also has open hardening items (#1194, #1204), which ship here.

## Goals

1. One command snapshots a project store from a running container, without stopping the server:
   `docker compose exec unimatrix unimatrix --project-dir /data snapshot --slug <slug>`
2. Each run creates a new, self-contained directory `$HOME/archive/<slug>/<UTC-timestamp>/` with `unimatrix.db` and `vector/`. In the container this is `/data/archive/...`. Nothing is overwritten (D-006, D-024).
3. The command never writes output into any project's store, including through links.
4. Snapshot files are readable only by their owner (0600), in both modes.
5. A failed snapshot never blocks a retry or looks complete. In slug mode this also holds for an interrupted one (D-014, D-033), and a finished snapshot survives a host crash (D-037).
6. The database copy is exact. The index is the last one the server saved: verified, and with a warning when it is incomplete or unusable (D-016, D-022, D-023).
7. The #1194 and #1204 items are closed (D-009, D-010).
8. `--dry-run` shows what a slug snapshot would do and where it would go, and writes nothing (D-028).
9. A slug snapshot does not endanger the live server: it is refused when there is too little free space for a full copy (D-038), and it never runs as a user other than the store's owner (D-039).

## Non-Goals

- **Database identity in the index metadata, checked by `load` (#1190).** Own feature. The PR says "Refs #1190" (D-002).
- **Host retrieval command, or a documented `docker cp` / `docker compose cp` route** (D-004, D-020).
- **Retention or pruning of `/data/archive`** (D-006, D-011).
- **An operator-chosen path in slug mode** (D-005, D-007).
- **Scheduled snapshots; live per-slug backup/restore** (ass-113, #1220) (D-011).
- **Making the server save its index on request.** Follow-up #1246 (D-016). Embedding entries during a snapshot is also out.
- **Container detection.** The command uses only the filesystem it is given (D-017). `--project-dir` does not move the archive (D-024).
- **Links at the archive path** as a way to relocate it. Use a bind mount (D-018).
- **The accepted gaps of ADR #6529** (1190 D-006, D-009, D-011) in `--out` mode.
- **Closing the gaps listed under "Accepted Gaps".**

## Background Research

### Existing code to reuse

| What | Where |
|------|-------|
| Snapshot command and its guards | `crates/unimatrix-server/src/snapshot.rs` (425 lines), ADR #6529, pattern #6435 |
| Slug validation and existence gate | `projects/slug_store.rs::resolve_slug_store`, ADRs #5693, #5694. Slug mode uses a new variant, `find_slug_store`, that tells "missing" from "cannot be examined"; `resolve_slug_store` becomes a wrapper around it for `export` and `import` |
| Path resolution that creates nothing | `unimatrix-engine/src/project.rs::resolve_paths` |
| Owner of files written by root | `http/state_owner.rs::StateOwner`, ADR #6320, pattern #6332 |
| UTC formatting without a date crate | `client_bundle/tokens_cli.rs::rfc3339` (contains `:`, so not usable as a directory name as is) |
| `--slug` CLI and `*_with_base` test pattern | `export.rs` |

### Issue claims and decisions checked against the code

| Claim or decision | Result |
|---|---|
| Snapshot reads only the hash store | Confirmed: `run_snapshot_inner` uses `ensure_data_directory(...).db_path`. |
| `/data/archive` is outside every store (D-005) | Confirmed in the container: `HOME=/data`, so the store base is `/data/.unimatrix` and the archive is its sibling. Every slug command takes the store base from `HOME`, not from `--project-dir`. Checked with `project register` in image v0.13.2: the store is `/data/.unimatrix/<slug>` with and without `--project-dir /data`. The archive follows the same rule (D-024). |
| Distroless, non-root | Feasible. UID 65532 owns `/data` in the image. The code needs no shell or external tool. |
| Consistent copy of the database while the server writes | Confirmed: `VACUUM INTO` reads one WAL snapshot. |
| Consistent copy of the vector index | **Not met by copying files alone.** See the next section. |
| 0600 files (D-009) | Feasible without a window at 0644. `VACUUM INTO` accepts an existing empty file and keeps its mode. Tested with SQLite 3.40.1: pre-created 0600 file stays 0600; without it the result is 0644. To be confirmed with the version bundled in sqlx. |
| `--out` is a link to another project's missing database (1190 D-010) | Reproduced at SQLite level: `VACUUM INTO` writes through a dangling link. `create_new` refuses it, so the 0600 fix closes this too. |
| Bare `--out s.db` (1190 D-015) | Confirmed: `canonicalize_or_parent` canonicalizes an empty parent. |
| Dangling own `vector` (#1204) | Confirmed in `ensure_data_directory`, which most commands share. **A slug's dangling `vector` is worse:** that path is not touched by `ensure_data_directory`, and `find_vector_files` reads it as "no index". The snapshot would succeed with an empty index. |
| "any registered project" vs `resolve_slug_store` | The gate is file existence, not registration (ADR #5694). De-registered projects and 16-hex server data directories also resolve. Accepted (D-013). |

### The vector index on disk lags behind the running server

- The server writes index files only on graceful shutdown and after a compaction (`infra/shutdown.rs`, `services/index_compaction.rs`). New entries exist only in memory until then.
- A project that has never had either has no index files. Its snapshot gets an empty `vector/`.
- A compaction gives every entry a new data ID in the database, then saves the files. A snapshot that straddles it gets a database and index that share no IDs. IDs are never reused (#1118), so results are missing, not wrong.
- The server publishes graph, data and metadata by three renames. A copy made between them has checksums that do not match, and `eval run` then fails to load it.
- `eval run` does not embed missing entries. Vector search cannot find them, and the only signal is a log warning.

Effect: ass-115 and #1240 need only database tables and are not affected. Cloud-side eval baselines need a server restart first, which saves the index (D-016). #1246 will remove that step.

### Links can point both ways

Checking whether the archive path leads into a store is not enough. A store directory can itself be a link into the archive (`.unimatrix/b -> /data/archive/...`). The check must compare fully resolved paths in both directions. The current checks cover only the output's own directory and linked `vector` entries.

### What the command touches inside a store

- `ensure_data_directory` creates the hash directory and changes modes. ADR #5693 accepts this for `export --slug`. Slug snapshots must not do it: the command creates nothing in a store (D-012).
- Opening a WAL database, even read-only, uses `-shm` and creates `-wal`/`-shm` if absent. With the server stopped, these files stayed after a read-only open (tested, SQLite 3.40.1). `immutable=1` would avoid it but is unsafe while the server writes. Tolerated, also with the server stopped (D-012, D-025).
- `do_snapshot` falls back to a read-write open if the read-only open fails. Not allowed in slug mode (D-021).

### Operational effects

- The default `docker-compose.yml` uses a named volume, not a bind mount. With a bind mount, files are owned by UID 65532 with mode 0600, so a host user needs `sudo`.
- The archive shares the volume with the live databases and is never pruned. A full disk affects the server, so a slug snapshot checks free space first (D-038).
- The documented `/data` backup (`tar czf ... /data`) will include every snapshot.
- `project delete --purge` removes only the store. Snapshots of a purged project remain, with full query history. A later project with the same slug shares the archive directory.

## Proposed Approach

1. **CLI:** `--slug <slug>` and `--out <path>` are mutually exclusive; one is required. Clap rejects misuse before anything is touched.
2. **Resolve:** in slug mode, `resolve_paths`, then `find_slug_store`; an existing store is enough (D-013). Started as root, the command switches to the owner of the store's `unimatrix.db`, links followed (D-055), before it writes; other callers are refused (D-039). `ensure_data_directory` is not called, because it writes to the hash store (D-012). If the source store cannot be read, root switches to the owner of the store base, and the snapshot is still refused (D-065). If the store base cannot be examined either, root refuses without switching (D-070). Without `--slug`, `ensure_data_directory` as today.
3. **Archive location:** `$HOME/archive`, the sibling of the store base `$HOME/.unimatrix` (D-024). It is derived from the store base, so there is one base derivation (ADR #5693) and tests can use a temporary base. Container: `/data/archive`. Workstation: `~/archive`.
4. **Reserve:** refuse any link at `archive` and `archive/<slug>` (D-018), an `archive` or `archive/<slug>` that others can write to, that has a foreign owner, or that the server's user cannot read or write (D-041, D-046, D-050, D-059), a missing `archive` under a `HOME` that the server's user cannot write to (D-081), a directory under the store base that cannot be read (D-036), and too little free space (D-038). Create missing levels as 0700, then `<timestamp>.partial` with an exclusive `create_dir`. Before writing data, compare the resolved `.partial` and final paths with every store, in both directions (D-014).
5. **Write:** copy the index first, then the database (ADR #6526). Open the source read-only, with no read-write fallback in slug mode (D-021). Create `unimatrix.db` with `create_new` and 0600, then `VACUUM INTO`. Copy index files through `create_new` 0600 temporary files, not `fs::copy`, which also copies the source mode.
6. **Check the index copy:** its checksums, and which data IDs of the copied `vector_map` it holds. Retry the index copy if the set is inconsistent or if no entry in `vector_map` is searchable in it (D-066), and remove the first copy before that, so that the space for one full copy is enough (D-051). If that does not help, leave `vector/` empty and warn (D-022, D-023). An index with no entries and a non-empty `vector_map` counts as unsearchable (D-032). An index without checksums is kept only if its files did not change during the copy; if they keep changing for 10 seconds, `vector/` stays empty, with a warning (D-060). An unreadable `vector_map` in the copy has the same result (D-061). After a retry the database copy can be older than the index; two compactions during one snapshot can end with an empty `vector/` (D-049).
7. **Finish:** in slug mode, sync the data to disk (D-037), then rename `<timestamp>.partial` to `<timestamp>` and sync the rename. On a failure before the rename, remove only what this run created. If the sync after the rename fails, keep the snapshot and report an error (D-043).
8. Both modes share steps 5 to 7, except where a step names slug mode.
9. **`--dry-run`** runs steps 1 to 3 and the checks of step 4, including free space (D-042), prints the plan and stops. The checks must therefore work without creating anything, including the one for links whose target does not exist yet. ADR #6529 does that check after `create_dir`.
   `--dry-run` is for slug mode only (ADR #6534).

The ADRs of this feature are listed in `architecture/ADR-INDEX.md`. ADR #6416 (snapshot, nan-007) is superseded by #6529.

## Acceptance Criteria

This document defines AC-01 to AC-35. Later criteria (AC-36 and up) are defined only in `specification/SPECIFICATION.md`, including those for the behaviours under "Added in Design".

### Slug mode

- AC-01: With the server running, `unimatrix --project-dir /data snapshot --slug <slug>` exits 0 and creates `/data/archive/<slug>/<UTC-timestamp>/` with `unimatrix.db` and `vector/` (D-005, D-006, D-024). Proven in the shipped container image as its default user.
- AC-30: The same command without `--project-dir`, run in the container, also writes to `/data/archive/<slug>/`. Outside the container the snapshot goes to `$HOME/archive/<slug>/`, whatever `--project-dir` says (D-024). A `--project-dir` that does not exist is refused (D-080).
- AC-02: A snapshot taken during continuous writes passes `PRAGMA integrity_check`, holds every row committed before the command started, and holds no partial transaction. The server's writes succeed throughout.
- AC-03: The snapshot holds the data of the named slug, not of the hash store or another slug. Tested with distinguishable data in at least two slugs and the hash store.
- AC-04: A slug without a store (one that cannot be read is AC-46 in the specification) exits non-zero, names the resolved path, and creates nothing, neither in the archive nor under the store base. A plain file in place of the store directory counts as no store (D-057). A slug that has a store but is not registered works (D-013).
- AC-05: Reserved slugs (`v1`, `health`, `observe`, `tools`) and slugs with invalid characters, including `../x`, are refused before any filesystem change.
- AC-06: `--out` with `--slug` is a usage error, and so is neither of them. Nothing is created.
- AC-07: Two consecutive snapshots of one slug, also within the same second, give two directories. Files of the first are unchanged byte for byte, and each opens on its own with its own index.
- AC-08: The timestamp is UTC, sorts chronologically as text, and contains only characters valid in file names on Linux, macOS and Windows.
- AC-09: The path of the finished snapshot is printed.
- AC-29: The snapshot is built as `<timestamp>.partial` and renamed on success. After SIGKILL during the run, no directory without that suffix exists for it, and the next snapshot succeeds and leaves the `.partial` directory alone. The rename never replaces an existing directory (D-014).

### Store protection (D-003)

- AC-10: The command is refused, and every store is unchanged, in each of these cases:
  - `archive` or `archive/<slug>` is a link, wherever it leads, also if its target is missing (D-018);
  - the resolved `.partial` or final path is inside a store or the store base;
  - a directory under the store base cannot be read; the error names the path and the repair command. This includes the source store itself, where the error does not suggest `project register` (D-036, D-048). For a cause other than permissions, such as a link loop in the source store, it names the path and the system error, without a repair command (D-057). A link loop in another project's store is skipped, because it leads nowhere (D-071);
  - a store directory or its `vector` is a link that leads to or into either path, including one whose target did not exist before.
- AC-11: After successful and failed slug snapshots, no store directory (source, other slugs, hash store) has a new, removed or changed file or mode, except SQLite's `-wal`/`-shm` files in the source store, also when the server is stopped (D-012, D-025). A missing hash store is not created.
- AC-28: Slug mode never opens the source database read-write. If the read-only open fails, the command fails with an error that names the database (D-021).

### Dry run (D-028)

- AC-31: `snapshot --slug <slug> --dry-run` creates, changes and removes nothing: no archive directory, `.partial`, hash store, or `-wal`/`-shm` file. Tested by comparing the whole `$HOME` tree (names, contents, modes) before and after, with the archive absent and present, with the server stopped, and for a refused run.
- AC-32: Its output names the resolved archive path, the timestamped directory name with the full target path, the source store's path, the actions a real run would take, and the result of each guard. It says that nothing was written and that a real run uses its own timestamp.
- AC-33: For the same filesystem state, a dry run refuses in every case in which AC-04, AC-05, AC-06, AC-10 or AC-20 refuses a real run, for unsafe index files (D-027, D-031), and for each refusal under "Added in Design" (free space: D-042), with the same reason. It exits non-zero then, like the real run, and 0 otherwise (D-029). The timestamp is not part of the comparison (D-034).
- AC-34: `--dry-run` without `--slug` is a usage error (ADR #6534). It never takes a real snapshot.
- AC-35: The output states what a dry run does not check: whether the database can be opened, whether the index is complete, and whether the target is writable (D-052). The guards on an existing `archive` still apply (D-050). If `archive` is missing, write access to `HOME` is checked, and a dry run refuses like the real run (D-081). It does not open the database (D-030). Free space is checked (D-042).

### Index copy

- AC-12: The index files in a finished snapshot always match the checksums in their metadata, also when the server saves its index during the copy (the command retries). An index saved by an older version has no checksums. If it passes the other checks it is kept, with a warning that it could not be verified (D-053), unless its files keep changing during the copy (D-060). If the saved index is damaged or no consistent set can be copied, the snapshot succeeds with an empty `vector/`, and a prominent warning on stderr gives the reason (D-023).
- AC-13: If the store has no saved index, the snapshot succeeds with an empty `vector/`, and stderr says that vector search on it will find nothing.
- AC-14: If some, but not all, of the entries in the snapshot's `vector_map` can be found by vector search in its index, the snapshot succeeds, keeps the index, and warns with both counts. "Missing" means not searchable, not only absent from the files (D-022, D-054).
- AC-27: If no entry of a non-empty `vector_map` is searchable in the saved index, for example because a compaction ran during the copy or because the index has no entries, the command retries. If that does not change, it treats the index as unusable: empty `vector/` and the AC-12 warning. "Searchable" means the same as in AC-14 (D-022, D-023, D-032, D-066).

### Hardening, both modes (#1194, #1204)

- AC-15: Every file of a snapshot is 0600 and every directory the command creates is 0700, also under umask 0000. No file is readable by others at any time while it is written.
- AC-16: The database and the temporary index files are created with `create_new`. In local mode, anything that exists at `--out` is refused, including an empty file and any link (D-019).
- AC-17: `--out` that is a link to another project's missing `unimatrix.db` is refused, and that database is not created.
- AC-18: `--out s.db` (no directory part) works like `--out ./s.db`.
- AC-19: If the database write or an index copy fails, everything this run created is removed, and nothing else. A retry with the same `--out` succeeds once the cause is gone. If cleanup fails, the error names what is left.
- AC-20: If the project's `vector` is a dangling link, the error names the path and says that the link target is missing. This holds for the hash store and for a slug's store. Nothing is written.
- AC-21: A slug snapshot run as root (`docker compose exec -u 0`) switches to the owner of the store's `unimatrix.db` (D-039). If that is a link, the owner of its target counts (D-055). New archive directories and files belong to the server's user, and a later run as the default user succeeds.

### Added in Design

Required behaviour in slug mode only; local mode has none of these checks (D-008, D-044). The numbered criteria are in the specification.

- **Durability (D-037):** the data is synced to disk before the rename, so a directory without `.partial` is complete also after a host crash.
- **Sync after the rename fails (D-043):** the command exits non-zero with an error that names the snapshot, and prints no path on stdout. The snapshot stays. If stdout is closed after publishing, the error also names the snapshot, which stays (D-061).
- **Free space (D-038):** if there is too little space for a full copy, or the free space cannot be determined (D-061), the command is refused before it creates anything.
- **Caller (D-039, D-055):** root continues as the owner of the store's `unimatrix.db`, or of the link's target if it is a link. Any other user who is not that owner is refused. Root is refused if that owner differs from the owner of the store base; the error names both owners and prints the `chown -hR` for the store directory (D-064). Two limits (D-068): if root owns the store base and the server's user owns the database, there is no `chown`, and the error suggests running without `-u 0`; if `unimatrix.db` is a link, the error also names its target, which the `chown` does not reach. If no owner can be determined, root refuses instead of switching (D-070).
- **Archive others can write to (D-041, D-046):** an existing `archive` or `archive/<slug>` is refused if it has a group or other write bit, or if its owner is neither the server's user nor root.
- **Archive the server's user cannot read or write (D-050, D-059):** refused, also in a dry run, and the error names the repair command. An example is a root-owned `archive/<slug>` with mode 0755. A root-owned `archive` with a writable `archive/<slug>` is not refused (D-062).
- **`HOME` the server's user cannot read, or cannot write to while `archive` is missing (D-059, D-081):** refused, also in a dry run; the error names the path and prints no `chown`.
- **Unreadable directory under the store base (D-036):** every slug snapshot is refused until it is repaired, because its links cannot be checked. This includes an unreadable `vector` (D-061).

### Compatibility and docs

- AC-22: Without `--slug`, behaviour is unchanged (D-008) except for AC-15 to AC-20 and the shared index checks AC-12, AC-13, AC-14 and AC-27 (D-026). Existing snapshot tests pass, apart from assertions on behaviour these ACs change. `export --slug` and `import --slug` change only in two error texts: for an unknown slug, and for a store that cannot be examined (AC-48 in the specification, D-058).
- AC-23: `docs/client-setup.md` documents the command with the other operator commands. It covers: NFR-07 sensitivity, deleting snapshots after use, no automatic pruning, shared disk space and the free-space refusal, who may run the command, inclusion in `/data` backups, snapshots that remain after `project delete --purge`, file ownership on a bind mount, and the index limits, with the instruction to restart the server before a snapshot for an eval baseline (D-016, #1246). It also gives the repair commands for an unreadable directory under the store base and for a refused archive, and says that `.partial` directories may be deleted when no snapshot is running. Because the image has no `rm`, it gives a busybox command for deleting snapshots. It says which repair to use for a root-owned store, and that eval baselines need the project's config (D-072). It has no `docker cp` instructions for snapshots (D-020).
- AC-24: `README.md` and the CLI help describe `--slug`, its fixed location, its conflict with `--out`, and `--dry-run`. `docs/client-setup.md` shows the dry run too. The README and the CLI help no longer say that the store base comes from `--project-dir`, also for `export` and `import`; it is `$HOME/.unimatrix` (D-024, D-058).
- AC-25: The eval docs no longer use a shared, predictable parent directory: `/tmp/eval` in `eval-harness.md` and `eval-two-corpus-model.md`, and `/var/tmp/rqa` in `eval-odometer.md` and `product/test/ass-098/README.md`. They tell the reader to delete snapshot directories afterwards.
- AC-26: `CHANGELOG.md` `[Unreleased]` has an entry for `--slug` and `--dry-run`, and a note that `snapshot --out` now refuses anything that exists at that path (D-019). The PR closes #1245, #1194 and #1204, and refs #1190.

## Constraints

- **No `SqlxStore::open()`** on the source or the snapshot: it migrates (ADR #6529, C-02). The ID check (AC-14, AC-27) must read the copied `vector_map` through a raw read-only connection.
- **Synchronous path:** dispatched before tokio, bridged by `block_export_sync` (C-09, C-10).
- **One base derivation, one join site, one validation edge** for slugs (ADR #5693).
- **Never remove recursively** a directory the command did not create (ADR #6529).
- **Root and umask 0000** are normal under `docker exec` (ADR #6320, #6332). Test them in a child process.
- **ADR #6529 guards for `--out` stay.** They are not weakened to fit slug mode.
- **Unsafe index files are still refused, not treated as damaged:** links, and metadata that names a file outside the index directory (#1183). Any other unreadable or inconsistent index counts as damaged (D-027).
- **#1204 fix is in shared code.** `ensure_data_directory` is used by the server and most commands; only the error may change.
- **Checksum check is private to `unimatrix-vector`** (`dump_check`), so AC-12, AC-14 and AC-27 need a small public function there.
- **Extend existing tests** (`snapshot_tests.rs`), no separate scaffolding. CI runs through `just`.
- **Evidence for container ACs before merge (D-047):** the Docker smoke script is extended to cover them and run through `just` on a locally built image. Gate 3c cites its output.
- **Sequenced before #1229.** No dependencies.

## Resolved Questions

| # | Question | Resolution |
|---|---|---|
| OQ-1 | What the snapshot promises about the index | Last saved index, verified, with a warning; restart before an eval baseline. Follow-up #1246 (D-016, D-022, D-023) |
| OQ-2 | Archive root | `$HOME/archive`, beside the store base; no container detection; `--project-dir` does not move it (D-017 as amended by D-024) |
| OQ-3 | SQLite `-wal`/`-shm` in the source store | Tolerated, also with the server stopped; the command itself creates nothing in a store (D-012, D-025) |
| OQ-4 | Archive path that is a link | Refuse every link at `archive` and `archive/<slug>` (D-018) |
| OQ-5 | Registered slug or existing store | Existing store (D-013) |
| OQ-6 | `--out` that already exists | Refuse anything, including links (D-019) |
| OQ-7 | Interrupted snapshot | `<timestamp>.partial`, renamed on success (D-014) |
| OQ-8 | Exit code of a dry run when a guard would refuse | Non-zero, same as the real run (D-029) |
| OQ-9 | May a dry run open the source database | No (D-030) |

Questions from OQ-10 on were raised in the specification. They are answered by D-031 to D-081 and the ADRs.

## Accepted Gaps

- **Links to the archive that the check cannot see:** from a store under another `HOME`, or created between the check and the write. Recorded in ADR #6533 (D-035).
- **SIGKILL in local mode:** files left at `--out` can look finished and block a retry with the same path. Unchanged behaviour (D-033, D-040).
- **Repair text for differing owners:** the two limits of D-068, under "Caller" in "Added in Design".
- **Index lag:** the snapshot holds the last saved index (D-016, #1246).

## Tracking

https://github.com/dug-21/unimatrix/issues/1245 (folds #1194, #1204; refs #1190). Follow-up: #1246.

Implementation brief: `product/features/vnc-051/IMPLEMENTATION-BRIEF.md`. Acceptance map: `product/features/vnc-051/ACCEPTANCE-MAP.md`.
