# Specification: vnc-051 `unimatrix snapshot --slug`

Sources: `SCOPE.md` (approved), `DECISIONS.md` (binding, cited as D-nnn), `SCOPE-RISK-ASSESSMENT.md` (SR-nn), `architecture/ARCHITECTURE.md`. Where the register amends SCOPE.md, the register applies. "#nnnn" is a Unimatrix entry; GitHub issues are written "GH #nnn". This document specifies behaviour. The mechanism is the architect's.

## Objective

An operator can snapshot one project's store from a running container with one command, without stopping the server and without any risk of writing into a project's store. Each snapshot is a new, self-contained directory at a fixed location. `--dry-run` shows what would happen and writes nothing. The open hardening items of the snapshot code (GH #1194, GH #1204) are closed in both modes.

## Domain Models

| Term | Meaning |
|---|---|
| Store base | `$HOME/.unimatrix`. In the container `HOME=/data`, so `/data/.unimatrix` |
| Store | A directory directly under the store base that holds a project's data: `unimatrix.db` and `vector/`. A store directory or its `vector` can be a link |
| Slug store | The store `<store base>/<slug>/`. It exists if its `unimatrix.db` exists; registration is not required (D-013) |
| Hash store | The store `<store base>/<hash>/`, derived from the project directory. Local mode reads it |
| Source store | The store a snapshot reads |
| Archive | `$HOME/archive`, the sibling of the store base (D-024). In the container `/data/archive` |
| Snapshot directory | `<archive>/<slug>/<timestamp>/` with `unimatrix.db` and `vector/`. Also "final path" |
| Partial directory | `<archive>/<slug>/<timestamp>.partial/`: a snapshot being built, or one that was interrupted (D-014) |
| Finished snapshot | A snapshot directory without the `.partial` suffix. Only a successful run produces one. It is complete, also after SIGKILL or a host crash (D-014, D-037) |
| Slug mode / local mode | `snapshot --slug <slug>` / `snapshot --out <path>` without `--slug` |
| Saved index | The index files in a store's `vector/`. The server writes them only on graceful shutdown and after a compaction, so they can lag behind the database (#6498) |
| `vector_map` | The database table that lists the entries the index should hold, by data ID |
| Consistent index | The files match the checksums in their own metadata. This does not prove that they belong to the database (SR-04, GH #1190) |
| Unverified index | Saved by an older version without checksums, otherwise loadable, and its files did not change during the copy (D-060). It is kept with a warning (D-053) |
| Searchable entry | An entry in the snapshot's `vector_map` that vector search on the snapshot can find. An entry is not searchable if its data ID is not in the index, or if several entries or index points share that ID (D-054) |
| Index lag | Some, but not all, entries in the snapshot's `vector_map` are searchable |
| Damage and write failure | A source index file that cannot be read is damage. A failed write to the snapshot is an error |
| Unusable index | Damaged, impossible to copy as a consistent set, or without a searchable entry although `vector_map` has entries, also because the index was saved empty (D-023, D-027, D-032) |
| Unsafe index | An index file that is a link, or metadata that names a file outside the index directory. Refused, not treated as damaged (D-027, GH #1183) |
| Guard | A check that can refuse a snapshot before data is written. A dry run reports every guard, including the free-space check (D-042) |
| Server's user | The user the server runs as; UID 65532 in the image. For a slug store: the owner of its `unimatrix.db`, or of the link's target if that file is a link (D-039, D-055) |

Relationships: one store base holds many stores. One archive holds one directory per slug, and that holds many snapshot directories. Each snapshot has exactly one database and one `vector/`, which may be empty.

## User Workflows

Commands are given as the operator types them.

**W1. Snapshot in the container, server running**

```
docker compose exec unimatrix unimatrix --project-dir /data snapshot --slug <slug>
```

The operator gets exit code 0, the path of a new directory under `/data/archive/<slug>/` on stdout, and any index warning on stderr. The server keeps serving.

**W2. Preview**

```
docker compose exec unimatrix unimatrix --project-dir /data snapshot --slug <slug> --dry-run
```

The operator reads the source, the target, the planned actions and the guard results. Exit code 0 means that no guard refuses.

**W3. Retry after a failure or interruption.** The operator runs the same command again. Nothing has to be cleaned up first.

**W4. Eval baseline.** The operator restarts the server, which saves the index, takes the snapshot, and runs `eval run --db <snapshot>/unimatrix.db`. Vector search finds the saved entries. If the index is missing, behind or unusable, the operator was told when the snapshot was taken.

**W5. Run as root.** With `docker compose exec -u 0 ...`, the command continues as the server's user. That user can read and delete the result, and its next snapshot succeeds.

**W6. Workstation.** `unimatrix snapshot --slug <slug>` writes to `~/archive/<slug>/`, whatever `--project-dir` says.

**W7. Local mode.** `unimatrix snapshot --out <path>` works as today, except for the changes listed under FR-36.

## Functional Requirements

### Invocation

- **FR-01** `snapshot` takes exactly one of `--slug <slug>` and `--out <path>`. Both or neither is a usage error, also with `--dry-run`. Nothing is created (D-007).
- **FR-02** The slug is validated before any filesystem change, by the same rules as the other slug commands. Reserved and invalid slugs are refused.
- **FR-03** The source is the named slug's store. A slug without a store is refused with the full resolved path. Registration is not checked (D-013). A store that exists but cannot be read is not reported as missing; FR-13 applies (D-048). A plain file in place of the store directory counts as no store (D-057).
- **FR-04** `--project-dir` selects neither the store nor the archive in slug mode (D-024). A directory that does not exist is still refused, and nothing is created (D-080, ADR #6521). The help says that the option selects nothing in slug mode, and the unknown-slug error of `snapshot` does not suggest that changing `--project-dir` would help (SR-16). `export --slug` and `import --slug` share this resolution, and their error texts, help and README text say the same (D-058).

### Location and naming

- **FR-05** Slug mode writes only under `$HOME/archive/<slug>/`. There is no option to change this (D-005, D-024).
- **FR-06** The timestamp is UTC, sorts chronologically as text, and uses only characters valid in file names on Linux, macOS and Windows.
- **FR-07** Each run gets its own directory, also when runs of one slug fall in the same second or overlap. No run changes, replaces or removes a directory of another run.
- **FR-08** On success, slug mode prints the absolute path of the finished snapshot as the only line on stdout. Warnings go to stderr. If the path cannot be written because stdout is a pipe with no reader, the exit code is non-zero, the error names the snapshot, and the snapshot stays (D-061, D-127). Local mode prints to stderr only, as today.

### Store protection

- **FR-09** Slug mode creates, changes and removes nothing in any store. The only exception is SQLite's `-wal`/`-shm` files in the source store, also when the server is stopped (D-003, D-012, D-025). A missing hash store is not created.
- **FR-10** Slug mode refuses if `archive` or `archive/<slug>` is a link of any kind, also a dangling one (D-018), or if a store is bind-mounted there. It also refuses if others can write to an existing `archive` or `archive/<slug>`: it has a group or other write bit, or its owner is neither the server's user nor root (D-041, D-046). The same applies if the server's user cannot write to and search (write and execute permission) the one of them in which the run must create an entry, for example a root-owned `archive` with mode 0755 and no `archive/<slug>` (D-050). If `archive/<slug>` exists and is writable, a root-owned `archive` is accepted (D-062). An existing `archive` or `archive/<slug>` that the server's user cannot read is refused too (D-059). The error names the directory and the repair command, within the limit of FR-13. If the server's user cannot read `HOME`, the command refuses and names the path, without a `chown` command (D-059). The same applies if `archive` is missing and the server's user cannot write to and search `HOME` (D-081). The command changes nothing itself.
- **FR-11** Slug mode compares fully resolved paths in both directions, for the partial and the final path. It refuses if either path is inside a store or the store base, or if a store directory or its `vector` is a link that leads to or into either path. The same applies to a link directly in a store or in its `vector`, such as a linked index file.
- **FR-12** FR-11 also covers links whose target does not exist until the command creates the archive directories (SR-12). After such a refusal, the directories this run created are gone.
- **FR-13** If an entry under the store base, including the source store itself and a store's `vector` directory, cannot be examined for lack of permission, slug mode refuses. The error names the path and the repair command (D-036, D-048), and does not advise `project register`. A repair command is printed only for a directory that, with links resolved, is the store base or `archive` or lies under one of them; elsewhere the error gives the path and the system error (D-089). The store base counts only at its configured path, `$HOME/.unimatrix`. If it or `archive` is itself a link, it does not count, and nothing behind it gets a command (D-098). If the path of `HOME` contains a link at any level, no repair command is printed at all; the error gives the path and the error instead (D-116). If the source store cannot be examined for another reason, such as a link loop, the error gives the path and the system error, without a repair command (D-057). A link loop in another store is skipped, because it leads nowhere (D-071). Any other error in another store is refused in the same way, with the path and the system error (D-076).
- **FR-14** Slug mode opens the source database read-only and never read-write. If that fails, the command fails and names the database (D-021).

### Caller (D-039), slug mode

- **FR-15** The command runs as the owner of the source store's `unimatrix.db`. If that file is a link, the owner of its target counts (D-055). Root switches to that user before anything is created and before the database is opened. If the database cannot be examined, root switches to the owner of the store base; the snapshot is still refused by FR-13 (D-065). If the store base cannot be examined either, root refuses without switching; no other owner is used (D-070). The error then gives the path and the system error, without a repair command, also for other callers (ADR #6543).
- **FR-16** Refused before anything is created: a caller that is neither root nor that owner, and root when that owner differs from the owner of the store base. The error names the users involved. If the database cannot be examined, the owner of the store base stands in for its owner, and this check comes before FR-13 (ADR #6543). If the owner of the database and the owner of the store base differ, it names both and prints a `chown -hR` command for the store directory, with the owner of the store base (D-064). Two limits (D-068): if the store base belongs to root and the database to the server's user, there is no `chown` command, and the error suggests running without `-u 0`; if `unimatrix.db` is a link, the error also names its target, unless the printed command covers it because the target is inside the store directory. It says that the command does not change the target only if that is true (D-095). FR-13's limit applies too: if the store directory is a link that leads outside the store base and `archive`, or the store base is itself a link, or the path of `HOME` contains a link, there is no `chown` command (D-089, D-098, D-116).
- **FR-17** None of this needs the hash store to exist.

### Building the snapshot

- **FR-18** The snapshot is built in the partial directory and renamed only when it is complete. The rename never replaces an existing directory (D-014).
- **FR-19** Every file and directory of a slug snapshot is synced before the rename, and the directory that holds it after the rename. The path is printed only then (D-037). If the sync after the rename fails, the snapshot stays, the exit code is non-zero, the error names the snapshot, and nothing is printed on stdout (D-043).
- **FR-20** Both modes refuse before anything is copied if the filesystem that will hold the snapshot has less free space than a full copy needs: the source database, its WAL and the index files (D-038, D-110), or if the free space cannot be determined (D-061). That is the archive's filesystem in slug mode, and the filesystem of the directory that holds `--out` in local mode. Slug mode refuses before it creates anything; local mode refuses before it creates anything in that directory. A retry of the index copy removes the previous copy first, so it needs no additional space (D-051). This is a safeguard, not a reservation. If the disk fills up later, FR-24 applies.
- **FR-21** The database copy is one consistent state of the source. It holds every row committed before the command started and no partial transaction.
- **FR-22** Every file is 0600 and every directory the command creates is 0700, from the moment it exists and under any umask.
- **FR-23** The database and the temporary index files are created exclusively. The command never writes through an existing file or link.
- **FR-24** If a step fails before the rename, everything this run created is removed, and nothing else. Exception: SQLite itself deletes an existing `<out>-journal` or `<out>-wal` when it writes the copy; this is accepted (D-117). If cleanup fails, the error names what is left. In slug mode, an error after the partial directory was created says what cleanup did: removed, or left at a named path. "Nothing was written" is printed only when it is true (D-096). Removal never follows links and never recurses into a directory the command did not create.
- **FR-25** In slug mode, everything the run creates belongs to the server's user, also when started as root. Entries that existed before keep their owner and mode (SR-11).

### Index copy, both modes

- **FR-26** A finished snapshot holds a consistent index, an unverified index with a warning (D-053), or an empty `vector/`.
- **FR-27** The index outcome follows this table. "Warning" means a prominent message on stderr; the exit code stays 0.

| State of the saved index | `vector/` | Message |
|---|---|---|
| Consistent, every entry in `vector_map` is searchable | Index | None |
| Consistent, some but not all entries are searchable | Index | Warning with both counts: searchable and listed (D-022, D-054) |
| Unverified, files did not change during the copy, at least one entry is searchable or `vector_map` is empty | Index | Warning that the index could not be verified, plus the counts warning if it applies (D-053, D-060) |
| No saved index | Empty | stderr says that vector search on the snapshot will find nothing |
| Changes during the copy, or no entry of a non-empty `vector_map` is searchable, also because the index has no entries (D-032) | Retry, then one of the other rows | As in that row |
| Still changing after 10 s (also an unverified index, D-060), still inconsistent or without a searchable entry after the retries, or damaged, including a file that cannot be read | Empty | Warning with the reason (D-023) |
| Any, but `vector_map` cannot be read from the database copy | Empty | Warning with the reason (D-061) |
| Unsafe | Command refused | Error that names the file (D-027) |

- **FR-28** The index is copied before the database, and a retry repeats only the index copy. After a retry, the index can be newer than the database copy (D-049). One compaction at any moment during the snapshot still gives a usable index, if the server saves it within the retry limit. After two compactions, the result can be an empty `vector/` with the FR-27 warning.
- **FR-29** Messages do not claim that the index is known to belong to the database (SR-04).

### Dry run (D-028 to D-031, D-034, D-042)

- **FR-30** `--slug <slug> --dry-run` creates, changes and removes nothing, and does not open the source database.
- **FR-31** On stdout it prints the source store's path, the resolved archive path, the timestamped directory name with the full target path, the actions a real run would take, and the result of each guard. It says that nothing was written and that a real run uses its own timestamp.
- **FR-32** It refuses with a non-zero exit code, and the same reason, whenever a guard would refuse a real run in the same filesystem state. The plan and all guard results are printed then too, and the refusal is also the error on stderr. If the slug is invalid or has no store, the refusal is printed, and what cannot be determined is shown as such. If the caller is refused, the permission checks (whether the server's user may read, write to and search `archive`, `archive/<slug>` and `HOME`) are skipped and shown as "not determined"; the other guards still run, and the exit code and the first refusal stay the same (D-090). "Same state" ignores the timestamp, which is only indicative in a dry run (D-034).
- **FR-33** It says what it does not check: whether the database can be opened, whether the index is complete, and whether the target is writable. The caller check, the free-space check and the FR-10 checks of `archive`, `archive/<slug>` and `HOME` are reported (D-081), but the permission checks among them as "not determined" if the caller is refused (FR-32, D-090). "Whether the target is writable" therefore means only the filesystem, for example a read-only one.
- **FR-34** `--dry-run` exists in slug mode only (ADR #6536, under D-028). Without `--slug` it is a usage error, and no real snapshot is taken.

### Hardening and compatibility

- **FR-35** If the source project's own `vector` is a dangling link, the error names the path and says that the link target is missing. This applies to every command that sets up the data directory, and to a slug's store in slug mode. A dangling `vector` is never read as "no index".
- **FR-36** Local mode changes only as listed here. Any other difference is a regression (D-008, SR-09).

| Local change | Source |
|---|---|
| Files 0600, created directory 0700 | AC-15 |
| Anything that exists at `--out` is refused, including an empty file and any link | AC-16, AC-17, D-019 |
| `--out s.db` works like `--out ./s.db` | AC-18 |
| Everything created is removed after a failure, so a retry works. After SIGKILL, the leftovers stay as today (D-033, D-040) | AC-19 |
| Dangling own `vector` gives a clear error | AC-20 |
| Index checks, retries and warnings | AC-12, AC-13, AC-14, AC-27, D-026 |
| Refused if there is too little free space, or if it cannot be determined | AC-42, D-110 |
| The refusals for an existing `--out`, an existing `vector` beside it, and a project's `vector` that leads there say what was created, and "nothing was written" only when it is true. Texts only | D-103, D-104 |
| Untrusted text in messages is escaped (FR-40). Texts only | AC-51, D-122, D-131, D-132, D-133, D-135, D-136, D-138, D-139 |

- **FR-37** Local mode does not switch users, has no caller or archive checks, no `.partial` stage and no new sync (D-033, D-044). It has the free-space check of FR-20 (D-110).
- **FR-38** The guards for `--out` (ADR #6529, formerly #6416) stay as they are, apart from the texts listed in FR-36.
- **FR-40** Untrusted text never reaches stdout or stderr raw, in both modes and in a dry run. Untrusted text is a name read from the disk, such as the target of a link (D-122), and the text of an SQLite error, which can contain names from the database (D-131). Escaped are at least control characters, including line breaks; every Unicode format character (general category Cf), which includes the bidi controls (U+061C, U+202A to U+202E, U+2066 to U+2069) and zero-width and other invisible characters (U+00AD, U+200B to U+200F, U+2060 to U+2064, U+FEFF); the tag characters (U+E0000 to U+E007F); the variation selectors (U+180B to U+180D, U+180F, U+FE00 to U+FE0F, U+E0100 to U+E01EF); the combining grapheme joiner (U+034F); the invisible Khmer vowels (U+17B4, U+17B5); the Hangul fillers (U+115F, U+1160, U+3164, U+FFA0); and the line and paragraph separators U+2028 and U+2029 (D-132, D-133, D-136, D-138). Bytes that are not valid UTF-8 are printed in octal. An SQLite error text that contains such bytes does not crash the command; if the run fails, FR-24 applies and what it created is removed (D-135, D-139). Only the untrusted part is escaped, so the line breaks of the command's own text stay. An escaped path in a printed command is still one shell word for the same path. Runs of spaces are not escaped; this is an accepted gap (D-132).

### Documentation

- **FR-39** The operator docs, README, CLI help, eval docs and CHANGELOG are changed as AC-23 to AC-26 require. For the consequences of never pruning, the docs are the only control (SR-08), so they are deliverables.

## Non-Functional Requirements

- **NFR-01 Availability.** The server's writes succeed throughout a snapshot. No restart, lock or stop is needed.
- **NFR-02 Bounded work.** Index retries end after a fixed time (10 s, ADR #6526). The command ends without operator action when the server keeps saving its index.
- **NFR-03 Confidentiality.** At no moment can another user read a snapshot file. Tested under umask 0000.
- **NFR-04 Runtime.** Works in the distroless image as its default user, without a shell or external tools.
- **NFR-05 Bundled SQLite.** The mode and no-write-through guarantees are proven with the SQLite version that ships in the binary, by a test that stays in the suite (SR-02).
- **NFR-06 Disk space.** A snapshot needs about the size of the database plus the index, on the same volume as the live stores. During a long copy, the live WAL can also grow (SR-05). The docs say so, and both modes check it first (FR-20).
- **NFR-07 Sensitivity.** Snapshots hold agent IDs, session IDs and full query history. The help and docs keep the existing warning.
- **NFR-08 Compatibility.** Existing scripts that use `--out` with a new path keep working, if there is enough free space (FR-20). A finished slug snapshot works as input for `eval scenarios` and `eval run` without extra steps.

## Acceptance Criteria

AC-01 to AC-35 keep their SCOPE.md numbers. AC-36 to AC-51 are new: AC-36 to AC-40 test stated goals and constraints, AC-41 to AC-50 the decisions D-036 to D-081 and D-110, AC-51 the decisions D-122, D-131 to D-133, D-135, D-136, D-138 and D-139. "Amended" marks a criterion that differs from SCOPE.md, with the source. The human accepted the behaviour added after scope approval as one batch (D-069).

Verification levels: **Image** = in the built container image. **CLI** = the binary in a child process with its own `HOME`. **Test** = extended `snapshot_tests.rs` or a unit test. **Review** = reading the document or PR.

Evidence for every check with level Image is produced before merge: the Docker smoke script covers it, runs through `just` on a locally built image, and its output is cited at Gate 3c (D-047).

### Slug mode

| ID | Criterion | Verification |
|---|---|---|
| AC-01 | With the server running, `unimatrix --project-dir /data snapshot --slug <slug>` exits 0 and creates `/data/archive/<slug>/<UTC-timestamp>/` with `unimatrix.db` and `vector/`, in the shipped image as its default user | Image: run W1 against a served project |
| AC-30 | Without `--project-dir`, the container command also writes to `/data/archive/<slug>/`. Outside the container the snapshot goes to `$HOME/archive/<slug>/`, whatever `--project-dir` says. A `--project-dir` that does not exist is refused, and nothing is created. Amended: the refusal (D-080, ADR #6521) | Image: omit the flag. CLI: own `HOME` with a different `--project-dir`; with one that does not exist, compare the `HOME` tree |
| AC-02 | A snapshot during continuous writes passes `PRAGMA integrity_check`, holds every row committed before the command started and no partial transaction. The server's writes succeed throughout | Test: writer that commits multi-row transactions during the snapshot; count writer errors |
| AC-03 | The snapshot holds the data of the named slug, not of the hash store or another slug | CLI: distinguishable rows in two slugs and the hash store |
| AC-04 | A slug without a store exits non-zero, names the resolved path, and creates nothing in the archive or under the store base. An unregistered slug with a store works | CLI: compare the `HOME` tree before and after; second run with an unregistered store |
| AC-05 | `v1`, `health`, `observe`, `tools` and slugs with invalid characters, including `../x`, are refused before any filesystem change | CLI: one run per value; compare the `HOME` tree |
| AC-06 | `--out` with `--slug` is a usage error, and so is neither. Nothing is created | CLI: both forms, also with `--dry-run` |
| AC-07 | Two consecutive snapshots of one slug, also within the same second, give two directories. The first is unchanged byte for byte, and each opens on its own with its own index | CLI: two immediate runs; hash the first before and after; load both |
| AC-08 | The timestamp is UTC, sorts chronologically as text, and contains only characters valid in file names on Linux, macOS and Windows | Test: format and order across second, day and year boundaries, including names from the same second; non-UTC `TZ` |
| AC-09 | The path of the finished snapshot is printed | CLI: stdout is exactly one line, an absolute path that exists; warnings are on stderr only |
| AC-29 | The snapshot is built as `<timestamp>.partial` and renamed on success. After SIGKILL, no directory without that suffix exists for the run; the next snapshot succeeds and leaves the `.partial` directory alone. The rename never replaces an existing directory | CLI: SIGKILL during the database copy and during the index copy, then rerun. Test: final name already taken |

### Store protection

| ID | Criterion | Verification |
|---|---|---|
| AC-10 | Refused, with every store unchanged, if: (a) `archive` or `archive/<slug>` is a link, wherever it leads, also a dangling one; (b) the resolved partial or final path is inside a store or the store base; (c) a store directory or its `vector` is a link that leads to or into either path, including one whose target did not exist before; (d) a store is bind-mounted at `archive` or `archive/<slug>`; (e) a file in a store or its `vector`, such as an index file, is a link that leads into either path, also if the target is missing. Amended: (d), (e) (ADR #6554) | CLI: one case per condition. For (c): links to `archive`, to `archive/<slug>` and to the run's own path, with the target present and absent. (d) in the image or where mounts are allowed; otherwise a store placed at that path. Compare all stores, and check that no created directory is left |
| AC-11 | After successful and failed slug snapshots, no store has a new, removed or changed file or mode, except SQLite's `-wal`/`-shm` in the source store, also when the server is stopped. A missing hash store is not created | CLI: compare names, modes and contents of all stores, server stopped. For a store being written, compare rows, because WAL moves bytes in the main file |
| AC-28 | Slug mode never opens the source read-write. If the read-only open fails, the command fails with an error that names the database | Test: a source that cannot be opened read-only; the source is unchanged |

### Dry run

| ID | Criterion | Verification |
|---|---|---|
| AC-31 | `snapshot --slug <slug> --dry-run` creates, changes and removes nothing: no archive directory, `.partial`, hash store or `-wal`/`-shm` file | CLI: compare the whole `HOME` tree (names, contents, modes) with the archive absent and present, with the server stopped, and for a refused run |
| AC-32 | The output names the resolved archive path, the directory name with the full target path, the source store's path, the actions of a real run and the result of each guard. If the caller is refused, the permission checks (whether the server's user may read, write to and search `archive`, `archive/<slug>` and `HOME`) are shown as "not determined", and the other guards still run (D-090). It says that nothing was written and that a real run uses its own timestamp | CLI: assert each item, for an accepted and a refused run, including a refused caller. Image: an accepted dry run (D-079) |
| AC-33 | For the same filesystem state, ignoring the timestamp, a dry run refuses in every case in which AC-04, AC-05, AC-06, AC-10, AC-20, AC-30, AC-42 to AC-46, AC-49 or AC-50 refuses a real run, and for an unsafe index (a linked index file, or metadata that names a file outside the index directory). The reason is the same. It exits non-zero then, and 0 otherwise. Amended: unsafe index (D-031), timestamp (D-034), new refusals (D-036, D-039, D-041, D-042, D-046, D-070, D-080, D-081) | CLI: run each case in both forms; compare exit status and reason. For links to one exact timestamp, fix the timestamp in a test |
| AC-34 | Using `--dry-run` without `--slug` is a usage error. It never takes a real snapshot. Amended: local mode has no dry run (ADR #6536) | CLI: `--out <path> --dry-run`; nothing exists at the path |
| AC-35 | The output states what a dry run does not check: whether the database can be opened, whether the index is complete, and whether the target is writable. The last point means the filesystem, for example a read-only one; the permissions on `archive`, `archive/<slug>` and `HOME` are checked (AC-45, AC-50); if the caller is refused, the permission checks named in AC-32 are not. Free space and the caller are checked and reported too. Amended: free space is checked (D-042); "permissions" is replaced by whether the target is writable, and directory permissions are checked (D-050, D-059, D-081) | CLI: assert the text; a corrupt database does not change the result; too little free space refuses, and nothing is created |

### Index copy

| ID | Criterion | Verification |
|---|---|---|
| AC-12 | The index files in a finished snapshot always match the checksums in their metadata, also when the server saves its index during the copy. If the saved index is damaged, one of its files cannot be read, `vector_map` cannot be read from the database copy, or no consistent set can be copied, the snapshot succeeds with an empty `vector/` and a prominent warning on stderr with the reason. An index that an older version saved without checksums is kept, with a warning that it could not be verified, if its files did not change during the copy. If they still change after 10 s, `vector/` stays empty, with the warning. Amended: a failed read of the source counts as damage (D-023, D-027); index without checksums (D-053, D-060); `vector_map` (D-061) | Test: replace the source index during the copy, once and on every attempt, with and without checksums; unreadable `vector_map` in the copy. CLI: truncated graph file, corrupt metadata, index file without read permission, index saved without checksums |
| AC-13 | If the store has no saved index, the snapshot succeeds with an empty `vector/`, and stderr says that vector search on it will find nothing | CLI |
| AC-14 | If some but not all entries in the snapshot's `vector_map` are searchable, the snapshot succeeds, keeps the index, and warns with both counts. Amended: "missing" means not searchable, which includes entries that share a data ID (D-054) | CLI: save the index, add entries, take the snapshot; assert both numbers. Test: two entries with one data ID; the count equals what `eval run` can find |
| AC-27 | If no entry of a non-empty `vector_map` is searchable in the saved index, also because the index has no entries, the command retries. If that does not change, the index is unusable: empty `vector/` and the AC-12 warning. Amended: index with no entries (D-032); "searchable" as in AC-14 (D-054, D-066) | Test: a compaction that starts after the index copy and is saved within the retry limit ends with a usable index; a permanent mismatch and an index saved while empty end with an empty `vector/` and the warning. Two compactions end in a defined result within the retry limit (D-049) |

### Hardening, both modes

| ID | Criterion | Verification |
|---|---|---|
| AC-15 | Every file of a snapshot is 0600 and every directory the command creates is 0700, also under umask 0000. No file is readable by others at any time while it is written | CLI: child process with umask 0000, modes checked during and after the run, both modes. Image: `docker exec` |
| AC-16 | The database and the temporary index files are created with `create_new`. In local mode, anything that exists at `--out` is refused, including an empty file and any link | CLI: file, empty file, directory, link and dangling link at `--out`. Review: creation calls |
| AC-17 | `--out` that is a link to another project's missing `unimatrix.db` is refused, and that database is not created | CLI |
| AC-18 | `--out s.db` works like `--out ./s.db` | CLI: both forms from an empty working directory |
| AC-19 | If the database write or a write of an index copy fails, everything this run created is removed, and nothing else. Exception: SQLite itself deletes an existing `<out>-journal` or `<out>-wal` when it writes the copy. A retry with the same `--out` succeeds once the cause is gone. If cleanup fails, the error names what is left. Amended: only write failures; for reads see AC-12; the SQLite exception (D-117) | Test: write failure in each step, both modes, with an unrelated file next to the output, other than `<out>-journal` and `<out>-wal`; failed cleanup. Include a disk that fills up during the copy |
| AC-20 | If the project's `vector` is a dangling link, the error names the path and says that the link target is missing, for the hash store and for a slug's store. Nothing is written | CLI: both stores |
| AC-21 | Run as root (`docker compose exec -u 0`), new archive directories and files belong to the server's user, and a later run as the default user succeeds. This also holds without `--project-dir`, when the hash store is missing. Amended: missing hash store | Image: root run, then default-user run; check owners; with and without `--project-dir`. The hash store is not created |

### Compatibility and docs

| ID | Criterion | Verification |
|---|---|---|
| AC-22 | Without `--slug`, behaviour is unchanged except for AC-15 to AC-20, the index checks AC-12, AC-13, AC-14 and AC-27, the free-space check AC-42, and the escaping of untrusted text AC-51. Existing snapshot tests pass, apart from assertions on behaviour these ACs change. Amended: free-space check (D-110), escaping (D-122, D-131, D-132) | Test: existing suite. Review: every changed assertion maps to a row of FR-36 |
| AC-23 | `docs/client-setup.md` documents the command with the other operator commands: NFR-07 sensitivity, deleting snapshots after use, no automatic pruning and shared disk space, inclusion in `/data` backups, snapshots that remain after `project delete --purge`, file ownership on a bind mount, and the index limits, with the instruction to restart the server before a snapshot for an eval baseline (GH #1246). It also covers who may run the command (D-039), the free space needed and the refusal when there is too little (D-038), the repair commands for an unreadable directory under the store base (D-036) and for an archive that others can write to (D-041) or that the server's user cannot write to (D-050) or read (D-059), the `chown -hR` repair for a store whose database and store base have different owners (D-064), that this `chown -hR` is the only repair for a root-owned store, without `project delete` and `project register` as a repair (D-072, D-084), what the warning for an index that could not be verified means (D-053), that `.partial` directories may be deleted when no snapshot is running, a busybox command that deletes snapshots and `.partial` directories, because the image has no `rm` (D-072), that an eval baseline for a project with its own `config.toml` needs a matching profile, because the snapshot does not contain that file (D-072), and that the index comparison does not prove that index and database belong together. It has no `docker cp` instructions for snapshots (D-020). Amended: the topics from "who may run the command" on (ARCHITECTURE.md, D-072, D-084) | Review: one check per item. Image: the smoke runs the documented commands as written, including the repair and delete commands, and an accepted dry run (D-079) |
| AC-24 | `README.md` and the CLI help describe `--slug`, its fixed location, its conflict with `--out`, and `--dry-run`. `docs/client-setup.md` shows the dry run too. The README (backup section, rows for `export` and `import`) and the help of `export` and `import` no longer say that `--project-dir` determines the store base of `--slug`; it comes from `HOME`. Amended: `export` and `import` (D-058) | Review; CLI: `--help` of `snapshot`, `export` and `import` |
| AC-25 | The eval docs no longer use a shared, predictable parent directory: `/tmp/eval` in `eval-harness.md` and `eval-two-corpus-model.md`, `/var/tmp/rqa` in `eval-odometer.md` and `product/test/ass-098/README.md`. They tell the reader to delete snapshot directories afterwards | Review: search for both paths |
| AC-26 | `CHANGELOG.md` `[Unreleased]` has an entry for `--slug` and `--dry-run`, and a note that `snapshot --out` now refuses anything that exists at that path. The PR closes GH #1245, #1194 and #1204, and refs #1190 | Review |

### Added by this specification

| ID | Criterion | Verification |
|---|---|---|
| AC-36 | Round trip: after a project is seeded and its index saved, `snapshot --slug` followed by `eval run` on the result returns non-empty vector results that include seeded entries (SR-17, #6438) | CLI: whole path through the binary |
| AC-37 | Two snapshots of one slug started at the same time both succeed, in different directories, each complete. This also holds when `archive` does not exist yet (FR-07) | CLI: parallel child processes, repeated |
| AC-38 | After a root run with the server stopped, the server starts as its default user and can write to the source store. SQLite files left there do not block it (D-025) | Image |
| AC-39 | `snapshot --help` says that `--project-dir` selects neither the store nor the archive in slug mode. The unknown-slug error of `snapshot` does not suggest changing it (SR-16) | CLI |
| AC-40 | The GH #1204 fix changes only the error text: with a valid `vector` link, a real `vector` directory and a missing one, data directory setup behaves as before (SR-13) | Test |
| AC-41 | A finished slug snapshot survives a host crash: every file and directory in it is synced before the rename, and the directory that holds it after the rename. The path is printed only after that. A failed sync before the rename is a failure as in AC-19 (D-037) | CLI: order of sync, rename and output in a system call trace. Test: failing sync before the rename |
| AC-42 | In both modes, if the filesystem that will hold the snapshot has less free space than a full copy needs, the command exits non-zero before anything is copied, and the error gives the space needed and available. It also refuses if the free space cannot be determined. Slug mode has created nothing then, and a dry run refuses too. Local mode has created nothing in the directory that holds `--out`, and a retry with the same `--out` succeeds once there is enough space. A retry of the index copy never holds two copies of the index at once (D-038, D-042, D-051, D-061, D-110) | CLI: small filesystem, or a test that sets the available space or fails to determine it; compare the `HOME` tree, and for `--out` the directory that holds it. Both modes: too little space, and space that cannot be determined. Test: files in the partial directory during a retry |
| AC-43 | In slug mode, a caller that is neither root nor the owner of the store's `unimatrix.db` is refused before anything is created, and the error names the required user. If that owner differs from the owner of the store base, the error names both and prints `chown -hR` for the store directory, with the limits in FR-16. If `unimatrix.db` is a link, the owner of its target counts, and an error about different owners also names the target, unless the printed command covers it (D-039, D-055, D-064, D-089, D-095, D-098, D-116) | Image: `exec -u <other uid>`; the archive and stores are unchanged. A root-owned link to a database of the server's user is accepted. A store and database owned by root, run as the default user: the error has both owners and the command |
| AC-44 | In slug mode, root is refused before anything is created if the owner of the store's `unimatrix.db` differs from the owner of the store base. The error names both owners and prints `chown -hR` for the store directory, with the limits in FR-16: if the store base belongs to root, there is no `chown` command and the error suggests running without `-u 0`; a linked `unimatrix.db` also gives the target, unless the printed command covers it (D-039, D-064, D-068, D-089, D-095, D-098, D-116) | Image: root-owned database in a store base of the server's user; after the printed command, the snapshot succeeds as root and as the default user. Root-owned store base with a database of the server's user: both owners, no `chown` command, the hint to run without `-u 0`. Linked `unimatrix.db` with a root-owned target outside the store directory: the error names the target. Target inside the store directory: the error does not say that the command leaves it unchanged. Store directory that is a link to a directory outside the store base and `archive`, a store base that is itself a link, and a `HOME` whose path contains a link: no `chown` command |
| AC-45 | An existing `archive` or `archive/<slug>` is refused if it has a group or other write bit, or if its owner is neither the server's user nor root. It is also refused if the server's user cannot write to and search the one in which the run must create an entry, or cannot read an existing one. If `archive/<slug>` is writable, a root-owned `archive` with mode 0755 is accepted. If the server's user cannot read `HOME`, the command refuses and names the path, without a `chown` command. A dry run refuses too. Its mode, owner and content are unchanged, and the error names the directory and the repair command. If the path of `HOME` contains a link, the error gives the path and the error, without a repair command (D-041, D-046, D-050, D-059, D-062, D-116) | CLI: modes 0770, 0707, 0777 and 1777 refused at both levels; 0755 and 0700 of the server's user accepted. Image: a foreign owner at both levels; root-owned `archive` with 0755, without and with a writable `archive/<slug>`; root-owned `archive/<slug>` with 0755. CLI: mode 0300 at both levels; unreadable `HOME`; a `HOME` whose path contains a link, with mode 0770 on `archive`: no command |
| AC-46 | If a directory under the store base cannot be read, every slug snapshot is refused, also for other slugs. This includes the source store itself, which is not reported as missing, and the `vector` directory of a store. The error names that path and the repair command, not `project register`. If that directory, with links resolved, is outside the store base and `archive`, or the store base is itself a link, or the path of `HOME` contains a link, the error gives the path and the system error, without a repair command. Nothing is created. With `-u 0` this applies if the store's `unimatrix.db` belongs to the server's user; otherwise AC-44 applies. A source store that cannot be examined for another reason gives the path and the system error, without a repair command; a plain file in its place is "no store found". A link loop in another store is skipped and does not block the snapshot (D-036, D-048, D-057, D-061, D-064, D-071, D-089, D-098, D-116) | CLI: unreadable directory beside the source store; unreadable source store; unreadable `vector`; `vector` that links to an unreadable directory outside the store base and `archive`; unreadable directory in a store base that is a link, and in one whose `HOME` path contains a link; plain file; link loop at `unimatrix.db`; link loop in another store, where the snapshot succeeds. Image: unreadable directories as default user and with `-u 0`, databases owned by the server's user |
| AC-47 | If the sync after the rename fails, the command exits non-zero, the error on stderr names the snapshot, and stdout is empty. The snapshot stays under its final name. If stdout is a pipe with no reader when the path is printed, the exit code, the error and the snapshot are the same (D-043, D-061, D-127) | Test: failing sync after the rename. CLI: stdout is a pipe with no reader |
| AC-48 | `export --slug` and `import --slug`: the unknown-slug error does not suggest changing `--project-dir` and says that the store base comes from `HOME`. A store that cannot be examined for lack of permission is reported with its path and as such, not as "no store found". Both commands still fail in the same cases as before (D-058) | CLI: both commands with an unknown slug and an unreadable store; existing `export` and `import` tests |
| AC-49 | In slug mode, if neither the source store's `unimatrix.db` nor the store base can be examined, root is refused without switching to another user, and no other owner is inferred. The error gives the path and the system error, without a repair command. A dry run refuses too. Nothing is created (D-070, D-077) | CLI as root: a store base that is a link loop, in both forms; a system call trace shows no change of user; compare the `HOME` tree |
| AC-50 | In slug mode, if `archive` does not exist and the server's user cannot write to and search `HOME`, the command is refused before anything is created. The error names `HOME`, without a `chown` command. A dry run refuses too, with the same reason. If a usable `archive` exists, `HOME` need not be writable (D-081) | CLI: `HOME` with mode 0555 and no `archive`, in both forms; compare the `HOME` tree. The same `HOME` with a usable `archive`: the snapshot succeeds |
| AC-51 | In both modes, text that others can choose is escaped before it is printed: the targets of links and other names read from the disk, and the texts of SQLite errors, both when the database is opened or copied and in the warning that `vector_map` cannot be read. No character that FR-40 lists, such as a control character, bidi control, zero-width or other invisible character, from such text reaches stdout or stderr raw, and such text cannot start a new line. An SQLite error text that is not valid UTF-8 does not crash the command: its invalid bytes are printed in octal, and if the run fails, everything it created is removed as in AC-19. An escaped path in a printed command still names the same path. Runs of spaces are printed as they are, which is accepted (D-122, D-131, D-132, D-133, D-135, D-136, D-138, D-139) | CLI: dangling `vector` whose target has terminal sequences, line breaks and a fake repair text, dry run and real run (`test_hostile_target_of_dangling_vector`); a database whose copy fails on a collation with a hostile name; a view named `vector_map` that calls a function with a hostile name, where the snapshot succeeds with the warning; the database cases in both modes, also with names that are not valid UTF-8, and with nothing left after a failed run (`test_hostile_names_in_sqlite_errors`). Test: link target and link name (`test_missing_link_target_escapes_hostile_names`); each character class of FR-40 in `quote` (`test_quote_hides_nothing_and_stays_correct`); invalid UTF-8 in an error text (`test_escape_shows_invalid_utf8_as_octal`); printed commands run with hostile names (`test_printed_commands_survive_hostile_names`). Review: all four places that print an SQLite error escape it (D-131) |

## Constraints

- No `SqlxStore::open()` on the source or the snapshot, because it migrates (ADR #6529).
- Dispatched before tokio and bridged by `block_export_sync`.
- One base derivation, one join site and one validation edge for slugs (ADR #5693). The archive location is derived from the same base.
- The existence gate runs before any database is opened (ADR #5694).
- No recursive removal of a directory the command did not create (ADR #6529).
- Root and umask 0000 are normal under `docker exec` (ADR #6320, #6332). They are tested in a child process, because the umask is process-wide.
- `ensure_data_directory` is shared with the server and most commands. Only its error may change.
- Tests must use a store base nested inside their temporary directory. The archive is the sibling of the store base, so a bare temporary directory would put it in the shared `/tmp/archive`.
- Existing tests and fixtures are extended. CI runs only through `just`.
- The accepted store-protection gaps of slug mode are recorded in ADR #6554 (D-035).
- The user switch is process-wide. It is tested in the container or a child process.

## Dependencies

- **Crates:** `unimatrix-server` (command, slug resolution, owner rule), `unimatrix-engine` (path resolution, data directory setup), `unimatrix-vector` (checksum check, today private). SQLite as bundled by sqlx. No new external dependency.
- **Existing components:** `resolve_slug_store` (`export`, `import`), `resolve_paths`, `StateOwner`, `block_export_sync`, `eval run`.
- **New shared component:** `find_slug_store`, the slug resolution for `snapshot`. It tells a store that cannot be examined from a missing one; `resolve_slug_store` builds on it.
- **Environment:** the image keeps `HOME=/data` and its non-root user.
- **Order:** ships before GH #1229. GH #1246 later removes the restart needed for eval baselines.

## NOT in Scope

- Database identity in the index metadata (GH #1190, D-002).
- A host retrieval command or documented `docker cp` route for snapshots (D-004, D-020).
- Retention or pruning of the archive (D-006, D-011).
- An operator-chosen path in slug mode, or links to relocate the archive (D-005, D-007, D-018).
- Scheduled snapshots; live per-slug backup and restore (D-011).
- Making the server save its index on request (GH #1246), or embedding entries during a snapshot.
- Container detection (D-017).
- Closing the gaps that were accepted for `--out` mode (ADR #6529).
- Two accepted gaps in slug mode (D-035): a store under another `HOME` that links into the archive, and a link created between a check and the write that follows it.
- Recognising or cleaning up what SIGKILL leaves at `--out` in local mode (D-033, D-040).
- Correcting the mode or owner of an existing `archive`, or of an unreadable directory under the store base. The command only names them.

## Open Questions

None. OQ-8 to OQ-22 are closed by D-029 to D-046, the questions in `RISK-TEST-STRATEGY.md` that concern this document by D-047 to D-081, and, for OQ-17, OQ-18 and OQ-21, by ARCHITECTURE.md.

## Knowledge Stewardship

- Queried: mcp__unimatrix__context_briefing -- ADRs #6416 (now #6529), #5693, #5694, #6320, #6521, #6554, #6526, #6552, #6529, #6543, #6536 and patterns #6435, #6332, #6498, #6438 bear on this feature and are reflected above
