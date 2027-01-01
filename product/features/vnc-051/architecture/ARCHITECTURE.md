# vnc-051 Architecture: `unimatrix snapshot --slug`

Sources: `SCOPE.md`, `specification/SPECIFICATION.md` (AC-nn, FR-nn), `DECISIONS.md` (D-nnn), `SCOPE-RISK-ASSESSMENT.md` (SR-nn). ADRs are in Unimatrix, see `ADR-INDEX.md`. In this file "ADR-nnn" means an ADR of vnc-051, and "#nnnn" is a Unimatrix entry.

## System Overview

`snapshot` is an offline CLI command that is dispatched before tokio starts. It reads a store directly from disk, usually while a server is using it. This feature adds a second mode:

| | `--out <path>` (local) | `--slug <slug>` |
|---|---|---|
| Source | Store of the hashed project directory | `$HOME/.unimatrix/<slug>/` |
| Target | Path chosen by the user, `vector/` beside it | `$HOME/archive/<slug>/<timestamp>/` |
| Store protection | Guards of ADR #6529 (formerly #6416), unchanged | `guards::check` (ADR-002) |
| Runs as | The caller | The server's user, also when started as root (ADR-003) |
| Completeness marker | None | `.partial` name until the final rename (ADR-005) |
| Free space for one full copy | Checked at the directory of `--out` (D-110) | Checked at the archive (D-038) |
| `--dry-run` | Usage error | Yes (ADR-006) |

Both modes share file creation, the index copy and check, the database copy and cleanup. No server code, schema, MCP interface or config changes.

## Component Breakdown

| # | Component | File | Responsibility | Tier |
|---|---|---|---|---|
| C1 | CLI and dispatch | `unimatrix-server/src/snapshot.rs`, `main.rs` | `SnapshotArgs`, mode selection, local mode and its guards. In `main.rs` also the help of `export --slug` and `import --slug`: the base comes from `HOME`, not from `--project-dir` (D-058) | hard |
| C2 | Slug mode | `unimatrix-server/src/snapshot/slug.rs`, `plan.rs`, `plan_output.rs` | `plan()`, `execute()`, naming, reservation, rename, dry-run output | hard |
| C3 | Store protection | `unimatrix-server/src/snapshot/guards.rs`, `resolve.rs`, `refusals.rs` | `check()`, link resolver, refusal texts with repairs (D-097) | hard |
| C4 | Files | `unimatrix-server/src/snapshot/files.rs` | Private creation, `Created` list, cleanup, sync, rename without replacing | hard |
| C5 | Database copy | `unimatrix-server/src/snapshot/database.rs` | Open modes, `VACUUM INTO`, reading the copied `vector_map` | hard |
| C6 | Index copy | `unimatrix-server/src/snapshot/index_copy.rs`, `index_source.rs` (D-105) | Source checks, copy, retry, comparison, warnings | hard |
| C7 | Saved-index check | `unimatrix-vector/src/saved_index.rs`, `dump_check.rs`, `persistence.rs`, `metadata.rs`, `lib.rs` (`mod saved_index;`, re-exports) | Public check that shares its rules with `load` | hard |
| C8 | Server's user | `unimatrix-server/src/http/state_owner.rs` | Owner of a store, also through a link (D-055); caller check; switching to the owner | hard |
| C9 | Slug resolution | `unimatrix-server/src/projects/slug_store.rs` | Return `base` and `slug`; tell "cannot look" from "missing" (D-048, D-057); correct the `--project-dir` advice | hard |
| C10 | Dangling-link error (GH #1204) | `unimatrix-engine/src/state_dirs.rs` | Name the path and say that the target is missing | hard |
| C11 | Docs | `docs/client-setup.md`, `README.md`, `docs/testing/eval-*.md`, `product/test/ass-098/README.md`, `CHANGELOG.md` | AC-23 to AC-26. `README.md` says in the backup section and in the `export` and `import` rows that the base comes from `--project-dir`; correct that (D-058) | routine |
| C12 | Container proof | `product/test/infra-001/scripts/snapshot-slug-lib.sh` (new), `docker-http-posture-smoke.sh`, `justfile` | Every AC with level Image, in the smoke and through `just docker-smoke` before merge, see "Container proof" | hard |

## Component Interactions

### Slug mode

`plan()` only reads. `--dry-run` stops after it.

1. **Resolve.** `resolve_paths`, then `find_slug_store`: slug validation, then the existence gate. If this refuses, the later steps do not run. The dry run then prints the refusal and shows what cannot be determined as "not determined" (AC-04, AC-05). If permissions prevent the look at `unimatrix.db`, that is not "missing" (D-048): of the later steps, only the caller check still runs. If it passes, the refusal names the directory at fault and its repair, not `project register`. A plain file where a directory should be is "no store found", as today. Any other error, such as a link loop, is refused with the path and the system error, without a repair (D-057).
2. **Caller (D-039).** `check_caller` with the owner of `unimatrix.db`, or of its target if it is a link (D-055). Root switches to that user, and is refused if the store base has another owner. A caller that is neither root nor the owner is refused. If the owners of the database and the base differ, both refusals name both and print the repair `chown -hR` (D-064), within the limit of D-089, D-098 and D-116 (see "Store protection"). If step 1 could not look at the database, the owner of the store base stands in for the owner (ADR-003). Root switches to that user and is still refused (D-065). A caller that is neither root nor that owner gets the caller refusal, and the dry run shows "slug and store" as "not determined". Everything after the caller check is "not determined" in both cases. If the caller cannot look at the store base either, no other owner is inferred (D-070): no caller check, no switch, also for root. The refusal then gives the path and the system error, without a repair, because the server's user is unknown.
3. **Source.** The store's `vector` must not be a dangling link (AC-20). The index files must be regular files, and their metadata must not name a file elsewhere. This reads directory entries and the metadata text, not the database, so the dry run reports it too (D-031). In slug mode, a directory that cannot be read gets the refusal with the repair; an index file that cannot be read is damage (AC-12).
4. **Paths and guards.** Compute `ArchivePaths`, run `guards::check`. Steps 2 to 5 add their results to the plan's guard list and do not stop at the first refusal, so the dry run can print all of them. One exception: if step 2 refused the caller, `check` skips the permission checks (rule 3 of ADR-002), because `access` would answer for the wrong user. The dry run shows them as "not determined"; the first refusal is still the caller's, and the exit code does not change (D-090).
5. **Free space (D-038, D-042).** Refuse if the filesystem of the nearest existing directory among `archive/<slug>`, `archive` and `HOME` has less free space than the source database, its WAL and the index files take, or if the free space cannot be determined (D-061). The dry run shows "not determined" if step 4 refused the archive path itself.

`execute(plan)`:

6. The first refusal in the plan is the error.
7. Create `archive` and `archive/<slug>` if missing (0700), then `<name>.partial` exclusively. Require that `<name>` does not exist; otherwise remove `.partial` and take a new time. If a parallel run removed a parent level, create it again.
8. `guards::check` again. This is the check after creation that SR-12 asks for.
9. Create `vector/`. Copy the index into it and check it. Before every further attempt, here and in step 11, remove the previous copy, metadata first, so there are never two copies (D-051).
10. Create `unimatrix.db` with `create_new` and 0600, then `VACUUM INTO` it.
11. Compare the index with the copied `vector_map`. If no entry is searchable, copy the index again (ADR-004). That copy can be newer than the database (D-049).
12. Sync the files, `vector/`, `.partial`, `archive` and `HOME` (D-037). The last two always, because a parallel run may have created `archive` without having synced it yet.
13. `guards::check` a third time, then rename to `<name>` without replacing anything.
14. Sync `archive/<slug>`, then print the path.

A failure in steps 7 to 13 calls `Created::undo`. In step 14 the snapshot is already published and stays whatever happens. If the sync fails, the command exits non-zero, prints no path on stdout, and the error names the snapshot and says that it may not survive a host crash (D-043). If stdout is a pipe with no reader, that is also an error that names the snapshot (#6333, D-061). A stdout that is closed from the start is not covered: Rust reopens it as `/dev/null`, so the write succeeds (D-127).

### Local mode

1. `ensure_data_directory`, as today.
2. Resolve `--out` to an absolute path. An empty parent means `.` (AC-18).
3. Existing guards: live database, project directory.
4. Refuse if anything exists at `--out`, links included (AC-16, AC-17).
5. Source checks as in slug mode step 3.
6. **Free space (D-110).** As in slug mode step 5, with the same function: refuse if there is less free space than the source database, its WAL and the index files of step 5 take, or if either amount cannot be determined. Index files whose size cannot be read are left out of the count, because the index is then handled as damaged (D-113). Measured at the resolved directory of `--out`, which must exist; the database and `vector/` are both created in it. Nothing has been created there yet. The error ends with what was written, like the one of step 4 (D-103), because step 1 can have created the project's own `vector` directory.
7. Create `vector/`, then the existing scan for links that lead to it.
8. Index copy, database copy and comparison, as in slug mode steps 9 to 11.
9. Print the path to stderr, as today.

`--dry-run` does not apply to local mode (usage error, ADR-006, D-108), so step 6 runs only in the real run, and nothing predicts its result.

Local mode keeps its read-write fallback when the read-only open fails. Slug mode has none (D-021).

Changes in local mode are exactly AC-12 to AC-20, AC-27 and the free-space check (AC-42, D-110). Anything else is a regression (SR-09). There is no completeness marker and no new sync: files left at `--out` after SIGKILL are accepted (D-033, D-040). The caller check is for slug mode only (D-044).

### Store protection (ADR-002)

`resolve_missing_ok(path)` follows links component by component. From the first missing component on, it appends names literally. A dangling link therefore resolves to where it would lead. This is the variant that creates nothing, and the only one: the dry run and the real run call the same function.

"Store" means every entry of the base that is a directory or a link. For each store the check covers the entry itself, its `vector`, and every link directly in either.

| Case | How it is found |
|---|---|
| `archive` or `archive/<slug>` is a link or not a directory | `lstat` |
| Others can write to an existing `archive` or `archive/<slug>` (D-041, D-046) | `lstat`: a group or other write bit, or an owner that is neither the server's user nor root |
| The server's user cannot write to the directory in which the run must create an entry: `archive/<slug>`; `archive` if the former is missing (D-050); `HOME` if `archive` is missing too (D-081) | `access(W_OK \| X_OK)` after the switch of user; only "permission denied" counts |
| The server's user cannot read `archive`, `archive/<slug>` or `HOME`, as far as they exist (D-059) | `access(R_OK)`; the syncs in steps 12 and 14 open these directories for reading |
| A store is bind-mounted at either | Same device and inode, or a `unimatrix.db` in it |
| Either target path is inside a store or the base | Resolved path comparison |
| A store, its `vector` or a linked file in it leads to or into either target path, also with a missing target | `resolve_missing_ok`, then path comparison |
| An entry cannot be examined (D-036) | Any error on a directory. Only link loops in other projects' stores are skipped, because they lead nowhere (D-071); in the source store they are refused. Permission denied, also for the source's `vector` (D-061): with the repair. Other errors: path and system error (D-057) |

**Others can write (D-041, D-046).** A sticky bit is no exemption. A POSIX ACL that lets another user write shows up in the group bits. Directories the command creates are 0700 and always pass. The rule covers `archive/<slug>` because the snapshots are in it: whoever can write there can replace them.

**The server's user cannot use the archive (D-050, D-059, D-062, D-081).** Typical case: `archive` made by root on the host, mode 0755. It passes the rule above, because root is trusted, but the server's user cannot create `archive/<slug>`. If the server's user can use an existing `archive/<slug>`, a root-owned `archive` that it can read is fine. In the same way, a `HOME` without write permission is refused only if `archive` must be created. These checks are a guard of their own, "archive permissions", and are skipped after a refused caller (D-090). A read-only filesystem is not a guard: it fails in the real run, and the dry run says that it does not check whether the target is writable (D-052).

**Refusal text with a remedy (D-036, D-041, D-048, D-050, D-089, D-098, D-116).** The error names the directory at fault, which can be the target of a link. A repair command is printed only if the path of `HOME` contains no link (D-116) and that directory, with links resolved, is `<HOME>/.unimatrix` (the store base at its configured path) or `<HOME>/archive`, or lies under one of them. A store base or an `archive` that is itself a link gives no limit, and the place it leads to counts as outside (D-098). Otherwise the error gives only the path and the system error, because a link can lead to a system directory (D-089). So a store base linked to another disk, or a `HOME` reached through a link, works, but refusals print no command there. The repair is for that one directory, not recursive. The exception is the repair for different owners, to which the limit applies too: no command if the store directory is a link that leads outside. Paths are printed resolved, because `chown -h` and `chown -hR` change only the link itself when they are given one (checked with busybox). The command changes nothing itself and never suggests deleting anything.

Commands for a directory within that limit:

| Refusal | Directory belongs to the server's user (for D-041: or to root) | Otherwise |
|---|---|---|
| Cannot be examined, also the source store itself | `chmod u+rx <dir>` | `chown -h <uid>:<gid> <dir>` |
| Server's user cannot use `archive` or `archive/<slug>` | `chmod u+rwx <dir>` | `chown -h <uid>:<gid> <dir>` |
| Server's user cannot read `HOME` (D-059), or cannot write to it and `archive` is missing (D-081) | Names the path and the missing permission, no command | The same |
| Others can write | `chmod go-w <dir>` | `chown -h <uid>:<gid> <dir>`, then `chmod go-w <dir>` if it has write bits |
| Owners of database and store base differ (D-064) | Not applicable | `chown -hR <uid>:<gid> <store directory>` with the owner of the base. No command if the base belongs to root: the text then suggests running as the owner of the database, without `-u 0`. If `unimatrix.db` is a link to a file outside the store directory, the text also names that file, which the command does not reach (D-068, D-095). The docs give this command as the only repair for a root-owned store (D-084) |

If the owner's permission bits are also missing, the `chown` is followed by the `chmod` of the same row.

`<uid>:<gid>` is the server's user from ADR-003. The image has no shell, `chown` or `chmod`, and `-u 0` does not help because the command switches users. There is no container detection (D-017), so the text shows both forms:

```
cannot examine '/data/.unimatrix/c39bdf6073b535c2' for links into the archive: permission denied
  every directory in '/data/.unimatrix' must be readable by the server's user (uid 65532)
  to repair it, run
    on this host:       sudo chown -h 65532:65532 '/data/.unimatrix/c39bdf6073b535c2'
    for a container:    docker run --rm -v <mount>:/data busybox chown -h 65532:65532 '/data/.unimatrix/c39bdf6073b535c2'
  <mount> is the volume name or host path behind /data, see docs/client-setup.md
  nothing was written
```

The last line is not part of the guard's refusal, because the same check also runs after `.partial` exists. The caller adds it only when it is true; after creation it says what the cleanup did (D-096).

Every directory within the limit is under `HOME`, which is the mount point, so both forms are always shown. Tested with image v0.13.2: `health` as root with another `--project-dir` leaves such a directory (owner root, 0700), and the busybox command makes it readable for UID 65532.

**Accepted gaps (D-035, D-124, recorded in ADR-002):** a store under another base with a link into this archive; a link created between a check and the write that follows it; a printed repair command, also `chown -hR`, redirected by a link that is created after it was printed, because the limit is checked when printing and `-h` protects only the last component.

### Index check (ADR-004)

| State | Result |
|---|---|
| Consistent; every mapped entry is searchable | Index kept |
| Consistent; some mapped entries are not searchable (D-054) | Index kept; warning with both counts, searchable and listed (AC-14) |
| No checksums, saved by an older version; otherwise as one of the two rows above, or `vector_map` is empty | Index kept; warning that it could not be verified, plus the counts warning if it applies (D-053) |
| None of a non-empty map is searchable (D-066), also when the index was saved while empty (D-032) | Retry, then empty `vector/` and warning (AC-27) |
| Inconsistent, damaged or unreadable | Retry, then empty `vector/` and warning (AC-12) |
| Never saved | Empty `vector/`; stderr says that vector search will find nothing (AC-13) |
| Saved while empty, and `vector_map` is empty | Metadata kept, no warning |
| `vector_map` cannot be read from the copy (D-061) | Empty `vector/` and warning |
| No checksums, and the source files keep changing until the retry limit (D-060) | Empty `vector/` and warning |
| Link, not a regular file, or metadata that names a path elsewhere | Refused (D-027) |
| Write to the snapshot fails | Error; the snapshot is removed (AC-19) |

"Searchable" is the count `load` arrives at: entries that share a data ID do not count. After a retry the index can be newer than the database copy. One compaction during the snapshot still gives a matching pair; two can end in an empty `vector/` with the warning (D-049).

An index without checksums is checked as `load` checks it: structure, vector lengths and link distances. A mix of old and new files could pass that, so the source files must also be unchanged after the copy; otherwise the copy is repeated.

AC-19 and D-027 meet at "an index copy fails". The line is drawn by side: a failed read of the source is damage, a failed write to the snapshot is an error. The copy loop must therefore keep read and write errors apart (`std::io::copy` does not).

### Output

- Real run, slug mode: stdout gets one line, the path of the finished snapshot. Warnings go to stderr. Local mode prints to stderr only, as today.
- Dry run: the plan goes to stdout, and a refusal is also the error on stderr. Example:

```
Dry run: nothing was written.
  source store:  /data/.unimatrix/acme
  archive:       /data/archive
  snapshot:      /data/archive/acme/20261231T152833.123Z  (a real run uses its own timestamp)
Actions:
  create /data/archive/acme (0700)
  copy the saved index to vector/
  copy the database to unimatrix.db (0600)
  rename 20261231T152833.123Z.partial to 20261231T152833.123Z
Checks:
  ok       slug and store
  ok       caller is the server's user (uid 65532)
  ok       vector directory
  ok       index files are regular files
  refused  store protection: '/data/.unimatrix/beta/vector' leads to '/data/archive/acme'
  ok       archive permissions
  ok       free space: 48 MiB needed, 9.1 GiB available
Not checked: whether the database can be opened, whether the index is complete,
whether the target is writable.
```

- Warnings are written with `writeln!`, not `tracing`: this command has no log subscriber, so a log warning would be lost.

### Container proof (C12, D-047)

- `snapshot-slug-lib.sh` is sourced by `docker-http-posture-smoke.sh`, like the other gate libraries. It holds one gate, which uses its own container and volume, because it stops the server and changes owners. The name must not contain "smoke": `release-gate-bundle-static-test.sh` allows only the known `*smoke*.sh` files.
- It covers AC-01, AC-10 (d), AC-15, AC-21, AC-30, AC-38, AC-43, AC-44, AC-45 (every image case) and AC-46. It also runs the accepted `--dry-run` (B-11 in `RISK-TEST-STRATEGY.md`: plan shown, exit 0, nothing written) and the commands that `docs/client-setup.md` documents under AC-23, as written there apart from the container and volume names: snapshot, dry run, repairs, and the busybox deletion of snapshots and `.partial` directories (D-079). It runs the printed busybox repairs, `chown -h` and `chown -hR`, and repeats the snapshot.
- The image has no shell, so files are inspected and changed with a busybox container on the same volume.
- Before merge, `just docker-smoke` builds the image from the working tree and runs the whole smoke. Its output, with the commit it was built from, is cited at Gate 3c next to `just t1-evidence`. It is not part of `ci-pr` or T1, which have no Docker.
- `gate-run.sh` turns every non-zero exit into a failure, so the smoke's "skipped, no Docker" (exit 3) is not a pass. The cited output must contain `ALL GATES PASSED`.
- `release.yml` already runs this smoke on both architectures. Its two test jobs need one change: they install `strace`, because the AC-41 and AC-49 tests fail without it (D-099). That is proven only at a release tag.

Checked: the existing smoke passes through `gate-run.sh` in the dev container with image v0.13.2.

## Technology Decisions

| Topic | Decision | ADR |
|---|---|---|
| Archive location, names, `--project-dir` | Beside the store base; no effect of `--project-dir` | ADR-001 (#6521) |
| Store protection | One read-only check, run three times; refuse when it cannot look, or when others can write to the archive or the server's user cannot use it | ADR-002 (#6555) |
| Root | Switch to the owner of the store's database, through a link if it is one | ADR-003 (#6543) |
| Index | Copy before the database, check like `load`, count searchable entries, keep an unverified index with a warning | ADR-004 (#6526) |
| Files and publication | `create_new` 0600, list of created paths, sync, rename without replacing | ADR-005 (#6556) |
| Dry run | The planning phase; slug mode only | ADR-006 (#6536) |
| `VACUUM INTO` and `--out` guards | Updated for both modes | #6529, corrects #6416 |

No new dependencies. `nix` (features `fs`, `user`), `fs2` and `clap` are already in `unimatrix-server`.

**Checked for this design.** The amalgamation bundled with libsqlite3-sys 0.30.1 (SQLite 3.46.0), compiled into a small C program, under umask 0000:

| Behaviour | Result |
|---|---|
| `VACUUM INTO` an existing empty 0600 file | Succeeds; same inode, stays 0600 |
| `VACUUM INTO` a new path | 0644 |
| Transient `<out>-journal` | Created 0600, then removed |
| Output that is a dangling link | Written through; the target is created |
| Output `file:out/uri.db?x=1` | Taken as a URI, so `create_new` on the literal name would protect the wrong file. Hence always an absolute path |
| Journal mode of the output | `delete`: a read-only open leaves no `-wal` or `-shm` |
| Read-only open of a stopped WAL store | Leaves `-wal` and `-shm` (D-025) |

This closes the open point of SR-02. A regression test through sqlx is still required.

Also checked: `docker exec -u 0` into a container that runs as another user has the capabilities to switch to UID 65532 (with `setpriv`).

## Integration Points

- **Server:** none at runtime. The command must tolerate index saves (`infra/shutdown.rs`) and compactions (`services/index_compaction.rs`) while it runs.
- **`eval run`:** reads `vector/` beside the snapshot database with `VectorConfig::default()`. `SavedIndex::check` gets the same config, so "kept" means "loads".
- **`export --slug`, `import --slug`:** share `resolve_slug_store`. They ignore the new fields and get two corrected error texts: the `--project-dir` advice, and "cannot examine <path>" with the system error where they said "no store found" although they could not look. They print no repair command and still fail in the same cases. The criterion is AC-48 (D-058).
- **All commands that call `ensure_data_directory`, and the server:** get the clearer dangling-link error and no other change (SR-13).
- **`VectorIndex::load`:** calls the extracted verification. Its behaviour must not change.

## Integration Surface

Signatures marked "existing" are in the code today. The others are new.

| Integration point | Type / signature | Source |
|---|---|---|
| CLI variant | `Command::Snapshot(unimatrix_server::snapshot::SnapshotArgs)` | `main.rs` (changed) |
| `SnapshotArgs` | `#[derive(clap::Args)] pub struct { pub out: Option<PathBuf>, pub slug: Option<String>, pub dry_run: bool }`; required, exclusive group of `out` and `slug`; `dry_run` requires `slug` | `snapshot.rs` |
| Dispatch | `pub fn run(project_dir: Option<&Path>, args: &SnapshotArgs) -> Result<(), Box<dyn Error>>`; refuses invalid combinations itself too | `snapshot.rs` |
| Local mode | `pub fn run_snapshot(project_dir: Option<&Path>, out: &Path)`, `run_snapshot_with_base(.., base_dir: &Path)`; signatures unchanged. Both pass `fs2::available_space` to the private `run_snapshot_inner(.., free_space: &dyn Fn(&Path) -> io::Result<u64>)`, so tests can simulate a full disk (D-110) | `snapshot.rs`, existing |
| Slug mode | `pub(super) fn run_slug(project_dir: Option<&Path>, slug: &str, dry_run: bool, env: &Env) -> Result<(), Box<dyn Error>>` | `snapshot/slug.rs` |
| Test seam | `pub(super) struct Env<'a> { base_dir: Option<&'a Path>, stdout: RefCell<&'a mut dyn Write>, retry: RetryPolicy, on_stage: &'a dyn Fn(Stage), free_space: &'a dyn Fn(&Path) -> io::Result<u64>, sync_dir: &'a dyn Fn(&Path) -> io::Result<()> }`; the last two default to `fs2::available_space` and `files::sync_dir`, so tests can simulate a full disk and a failing sync before or after the rename; `enum Stage { Reserved, IndexCopied, DatabaseWritten, BeforeRename }` | `snapshot/slug.rs` |
| Plan | `struct Plan { resolved: Option<(SlugStorePaths, ArchivePaths)>, index_files: Vec<String>, guards: Vec<Guard> }`; `None` when the slug was refused, or the store is missing or cannot be examined; the dry run prints a guard that is not in the list as "not determined"; `fn plan(..) -> Result<Plan, Box<dyn Error>>`, `Err` only for failures that are no guard, such as a missing `HOME`; `fn execute(plan: Plan, env: &Env) -> Result<PathBuf, Box<dyn Error>>` | `snapshot/plan.rs`; `execute` in `snapshot/slug.rs` |
| Paths | `pub(super) struct ArchivePaths { archive, slug_dir, partial, finished: PathBuf }` | `snapshot/guards.rs` |
| Guard result | `pub(super) struct Guard { pub name: &'static str, pub refusal: Option<String> }` | `snapshot/guards.rs` |
| Store check | `pub(super) fn check(paths: &ArchivePaths, base: &Path, owner: StateOwner, caller_refused: bool) -> Vec<Guard>`; guards "store protection" and "archive permissions" (rule 3), refusals in the order in which they are found. With `caller_refused`, "archive permissions" is not in the list. The flag is the result of `check_caller`, not a comparison of user IDs: root that is refused can have the same ID as the database's owner. The second and third check pass `false` | `snapshot/guards.rs` |
| Link resolver | `fn resolve_missing_ok(path: &Path) -> Result<Option<PathBuf>, Unreadable>`; `None` is a link loop; `struct Unreadable { dir: PathBuf, error: io::Error }` names the directory that could not be searched or read | `snapshot/resolve.rs` |
| Space needed | `fn bytes_needed(db: &Path, vector_dir: &Path, index_files: &[String]) -> io::Result<u64>`; file sizes only, a missing `-wal` counts as 0 | `snapshot/plan.rs` |
| Space check, both modes | `pub(super) fn space_refusal(dir: &Path, needed: io::Result<u64>, free_space: &dyn Fn(&Path) -> io::Result<u64>) -> Option<String>`; `None` if the space is enough, also if it is exact. The text does not say what was written; the caller adds that (D-096, D-103) | `snapshot/plan.rs` |
| Repair text | `fn repair(dir: &Path, base: &Path, commands: &str) -> Option<String>`; `commands` is the `chown`/`chmod` text for that directory; `HOME` and `archive` follow from `base` (ADR-001). `base` is the store base as configured and absolute, not resolved, in all three checks. `None` if `HOME` differs from its resolved form (D-116), or if the resolved `dir` is neither `<HOME>/.unimatrix` or `<HOME>/archive` nor under one of them; a base or `archive` that is itself a link never matches (D-089, D-098) | `snapshot/refusals.rs` |
| Created paths | `Created::{dir, shared_dir, file, sidecars_of, undo}`; `undo(self, cause: Box<dyn Error>) -> Box<dyn Error>` | `snapshot/files.rs` |
| Publish | `fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()>`, `fn sync_dir(dir: &Path) -> io::Result<()>` | `snapshot/files.rs` |
| Database copy | `async fn write_copy(source: &Path, out: &Path, open: OpenMode) -> Result<(), Box<dyn Error>>`; `enum OpenMode { ReadOnly, ReadOnlyOrFallback }` | `snapshot/database.rs` |
| Mappings | `async fn vector_mappings(db: &Path) -> Result<Vec<(u64, u64)>, sqlx::Error>`; `(entry_id, hnsw_data_id)` from `vector_map`, `i64 as u64` like `iter_vector_mappings` | `snapshot/database.rs` |
| Retry limits | `struct RetryPolicy { every, settled_after, give_up_after: Duration }`; 500 ms, 1 s, 10 s | `snapshot/index_copy.rs` |
| Index result | `enum IndexOutcome { Kept { verified: bool, searchable: usize, listed: usize }, Unusable(String), NoIndex }`; the two warnings of `Kept` are independent | `snapshot/index_copy.rs` |
| Saved index | `pub struct SavedIndex`; `SavedIndex::check(metadata: &str, graph: &Path, data: &Path, config: &VectorConfig) -> Result<SavedIndex>`; `points(&self) -> usize`; `verified(&self) -> bool`, false for points without checksums; `searchable(&self, mappings: Vec<(u64, u64)>) -> usize` | `unimatrix_vector` (`saved_index.rs`), re-exported in `lib.rs` |
| Name outside the directory | `pub fn names_other_directory(metadata: &str) -> bool`; true if a `basename` value has a path separator | `unimatrix_vector` (`metadata.rs`), re-exported in `lib.rs` beside `saved_basename` |
| Basename | `pub fn saved_basename(metadata: &str) -> Result<String>` | `unimatrix_vector`, existing |
| Points per ID | `check_files` keeps its signature; a sibling also returns the origin IDs that `check_point` reads | `dump_check.rs`, `pub(crate)` |
| Unique IDs | `pub(crate) fn unambiguous(mappings, &HashMap<u64, usize>) -> Vec<(u64, u64)>` | `data_ids.rs`, existing |
| Store owner | `StateOwner::of_path(path: &Path) -> io::Result<Self>`, with `std::fs::metadata`, which follows links; used for the database and the base. `StateOwner::assume(self) -> Result<(), ServerError>`, which does nothing when the caller already is that user; `uid()` and `gid()` for the texts | `http/state_owner.rs` |
| Caller check | `fn check_caller(database: StateOwner, base: StateOwner, euid: u32) -> Result<StateOwner, CallerRefusal>`; `enum CallerRefusal { NotServerUser { required: StateOwner }, OwnersDiffer { database: StateOwner, base: StateOwner } }`. If the database cannot be examined, the owner of the base is passed as both. Not called if the base cannot be looked at (D-070) | `http/state_owner.rs` |
| Private file | `pub(crate) fn create_exclusive(path: &Path, mode: u32) -> io::Result<File>` | `http/state_owner.rs`, existing |
| Slug store | `SlugStorePaths { db_path, vector_dir, base: PathBuf, slug: ProjectSlug }`; the last two are new | `projects/slug_store.rs` |
| Slug funnel | `pub(crate) fn resolve_slug_store(paths: &ProjectPaths, raw_slug: &str) -> Result<SlugStorePaths, ServerError>`; signature unchanged, now a wrapper around `find_slug_store` | `projects/slug_store.rs`, existing |
| Slug funnel for `snapshot` | `pub(crate) fn find_slug_store(paths: &ProjectPaths, raw_slug: &str) -> Result<SlugStorePaths, SlugStoreError>`; `enum SlugStoreError { Refused(ServerError), CannotExamine { store: SlugStorePaths, error: io::Error } }`; `NotADirectory` becomes `Refused` with "no store found" (D-057), every other error `CannotExamine`; `From<SlugStoreError> for ServerError`. Uses `try_exists()` instead of `exists()`. `resolve_missing_ok(db_path)` then finds the directory at fault | `projects/slug_store.rs` |
| Paths without writes | `pub fn resolve_paths(override_dir: Option<&Path>, base_dir: Option<&Path>) -> io::Result<ProjectPaths>`; confirmed: it creates nothing | `unimatrix-engine/src/project.rs`, existing |
| Dangling link | `pub fn missing_link_target(path: &Path) -> Option<io::Error>`; used by `state_dirs::create` and slug mode; keeps the original error kind | `state_dirs.rs` |
| UTC time | `rfc3339(secs: u64) -> String`; today `pub(super)` in the private module `tokens_cli`. Make the function `pub(crate)` and add `pub(crate) use tokens_cli::rfc3339;` in `client_bundle/mod.rs`. Directory name: remove `-` and `:`, add milliseconds before `Z` | `client_bundle/tokens_cli.rs`, existing; `client_bundle/mod.rs` |
| Directory permissions | `nix::unistd::access(path, flags)` with `R_OK`, `W_OK`, `X_OK` from `AccessFlags`; feature `fs`, already enabled. It tests the real user ID, which the switch changes too | nix 0.31, existing |
| Smoke gate | `snapshot_slug_gate`, `snapshot_slug_teardown` (called from the smoke's `cleanup`) | `snapshot-slug-lib.sh` |
| Recipe | `docker-smoke:` with `[linux]`: `bash scripts/ci/gate-run.sh docker-smoke env -u IMAGE bash product/test/infra-001/scripts/docker-http-posture-smoke.sh`. Without `IMAGE` the smoke builds the image itself | `justfile` |
| Async bridge | `pub(crate) fn block_export_sync(fut) -> Result<(), Box<dyn Error>>`; return values leave through a captured variable, so `export.rs` stays untouched | `export.rs`, existing |

### Error boundaries

- Usage errors: clap, exit code 2. All other failures: `Err` from `run`, printed by `main`, exit code 1.
- Nothing is written before `execute`, so refusals need no cleanup, except those from the second and third guard check.
- Errors after creation pass through `Created::undo`, which keeps the cause first and adds what the cleanup did: removed, or left at a named path (D-096).
- `Created` does not clean up on drop. A panic leaves `.partial`, like SIGKILL. This also lets tests simulate an interruption from `on_stage`.

## User-Facing Outcomes

Each row of the risk assessment, traced from the actual command.

| Entry point | How the outcome is met from there | Proof level |
|---|---|---|
| Documented container command | `HOME=/data` in the image gives `/data/archive/<slug>`; `VACUUM INTO` on a read-only connection; the path on stdout | Shipped image (C12) |
| Same with `-u 0` | Continues as UID 65532, whether or not the hash directory exists. An `archive` that this user cannot write is refused with the repair, also in the dry run | Shipped image, also without `--project-dir`, where the hash directory is missing |
| Repeated or parallel | Exclusive `.partial`, millisecond names, a new time on collision | Built binary, parallel processes |
| Sync fails after the rename | Non-zero exit, error on stderr names the snapshot, nothing on stdout, snapshot stays | Test through `Env::sync_dir` |
| Too little free space, `--slug` | Refused before anything is written; the dry run refuses with the same reason | Built binary on a small filesystem, or test through `Env::free_space` |
| Too little free space, `--out` | Refused before anything is created at `--out`, with the amounts needed and available; no dry run (D-110) | Built binary with `--out` on a small filesystem; exact limit through `run_snapshot_inner` |
| Interrupted | Only a `.partial` directory stays; the next run ignores it. The sync before the rename covers a host crash | Built binary with SIGKILL; order of sync, rename and output in an `strace` trace (AC-41); the test fails, not skips, if `strace` is missing |
| Without `--project-dir` | The base comes from HOME only, so the place is the same; store and archive always share it | Shipped image and built binary |
| Unknown, reserved or invalid slug | Validation and existence gate before any write | Built binary, comparing the tree |
| `--slug` with `--out`, or neither | Clap group, and `run` refuses it again | Built binary |
| Slug snapshot with an unreadable store directory (also its own), or an archive that others can write to or the server's user cannot use | Refused before anything is written, with a repair that works for the distroless image; for a directory outside the store base and `archive`, or if these are links or the `HOME` path contains one, only the path and the system error (D-089, D-098, D-116) | Built binary for the text; shipped image for the repair |
| `--slug <slug> --dry-run` | `plan()` only: the same guards as the real run, and no write | Shipped image for an accepted run (C12); built binary for accepted and refused runs, comparing the tree |
| `--dry-run` without `--slug` | Usage error in clap, and `run` refuses it again; never a real snapshot | Built binary |
| `--out` | Listed changes only | Existing and extended `snapshot_tests.rs` |
| `eval run --db <finished snapshot>` | Same check, config and counting rule as `load`; a warning when the snapshot is taken if entries are not searchable or the index could not be verified | Round trip: seed, save the index, snapshot by slug, search, results not empty (SR-17) |
| Any command with a dangling own `vector` | Changed text in `state_dirs::create` | Built binary with `health` or `export`, and `snapshot --slug` |

## Risk Coverage

| Risk | Answer |
|---|---|
| SR-01, SR-15, SR-16 | ADR-001. The output names the store and the target; help and errors say what `--project-dir` does |
| SR-02 | Verified above; ADR-005 |
| SR-03 | ADR-004: one definition of "consistent", bounded retries, defined result when they run out |
| SR-04 | ADR-004: messages and docs do not call the comparison an identity check |
| SR-05 | ADR-005: refusal in both modes and in the slug dry run when space is short (D-038, D-042, D-110), cleanup, space requirement in the docs |
| SR-06 | ADR-005: sync before and after the rename (D-037, D-043), slug mode |
| SR-07, SR-11, SR-12 | ADR-002 and ADR-003. Accepted gaps: D-035, D-124 |
| SR-08 | Docs (C11) |
| SR-09 | List under "Local mode" |
| SR-10 | ADR-003: the owner comes from the store, not from the hash directory |
| SR-13 | C10: only the text changes. Test valid links, missing directories and dangling links |
| SR-14 | C12: the smoke runs before merge, not first at a release tag (D-047) |
| SR-17 | Round-trip test, warnings asserted from the CLI |

## Modularity (#6020: production files 500 lines, test files 1,000)

| File | Lines today | Plan |
|---|---|---|
| `unimatrix-server/src/main.rs` | 2420, over the limit | Must not grow. The variant takes `SnapshotArgs`, like `ClientBundle`; field and help text move to the library, so the file gets shorter. The help of `export` and `import` is corrected in place, without more lines |
| `unimatrix-server/src/main_tests.rs` | 1448, over the limit | Must not grow. Adjust `test_snapshot_command_parsed` in place. New parser tests go to `snapshot_tests.rs` with a small test-only `Parser` around `SnapshotArgs` |
| `unimatrix-server/src/export.rs` | 3023, over the limit | Not modified |
| `unimatrix-server/src/snapshot.rs` | 425 | Index and database functions move to the new submodules; about 350 after the change |
| `snapshot/{slug,plan,plan_output,guards,resolve,refusals,files,database,index_copy,index_source}.rs` | New | Under 450 each |
| `unimatrix-server/src/snapshot_tests.rs` | 680 | Room for about 300 lines: the local-mode changes and parser tests |
| `snapshot/slug_tests.rs`, `snapshot/guards_tests.rs`, `snapshot/refusals_tests.rs`, `snapshot/index_copy_tests.rs` | New | Reuse the `Project` helper from `snapshot_tests.rs`, made `pub(super)`. The `_tests` names satisfy the ratchet |
| `projects/slug_store.rs` | 398 | About 440 |
| `http/state_owner.rs` | 205 | About 280 |
| `unimatrix-vector/src/dump_check.rs` | 415 | About 435 |
| `unimatrix-vector/src/persistence.rs` | 351 | Shorter: the verification in `load` moves to `saved_index.rs` |
| `unimatrix-vector/src/lib.rs` | 23 | Two more lines |
| `unimatrix-server/src/client_bundle/mod.rs` | 424 | One more line |
| `unimatrix-engine/src/state_dirs.rs` | 223 | About 250 |
| `docker-http-posture-smoke.sh` | 499 | Not covered by the ratchet, but the scripts keep to 500 lines. It needs three more lines (source, teardown, call), so shorten existing comments. The gate itself goes to `snapshot-slug-lib.sh`, under 400 lines |

No new over-limit file and no `approved_raises` entry is expected. The moves out of `snapshot.rs` and `persistence.rs` come first, as pure moves with the existing tests passing, before behaviour changes.

## Build Order

1. C7, C9, C10, C8: independent of each other.
2. C4, C5, C3, C6.
3. C1 (local mode on the shared parts, existing tests), then C2.
4. C11, C12.

## Existing Tests That Change

| Test | Why |
|---|---|
| `test_snapshot_command_parsed` | The variant takes `SnapshotArgs` |
| `test_failed_vacuum_leaves_no_vector_directory` | An existing `--out` is refused earlier, without "VACUUM INTO" in the text (AC-16) |
| `test_failed_copy_says_what_to_delete` | An unreadable index file is damage: success, empty `vector/`, warning (D-027) |
| `test_snapshot_without_index_files` | Metadata with 4 points but no files is inconsistent: empty `vector/` instead of a lone metadata file (D-023) |

## Notes for the Specification

1. **Retry order (FR-28, AC-27):** the first index copy is never newer than the database copy. A copy made again can be (D-049): after one compaction the two still match, after two the result can be an empty `vector/` with the warning. The test hook runs one compaction after the index copy, and in a second test another one after the database copy.
2. **AC-19 and D-027:** a failed read of the source index is a warning, a failed write to the snapshot is an error.
3. **AC-10 cases this design adds:** a store bind-mounted at `archive` or `archive/<slug>`, and an index file that links to a missing file in the target.
4. **AC-23:** also document the space needed, all repairs above, also `chown -hR`, which is the only repair for a root-owned store, without `project delete` and `project register` (D-084), the warning for an index that could not be verified, that `.partial` directories may be deleted when no snapshot is running, and that the index comparison is not an identity check.
5. **Output (OQ-17 of the specification):** slug mode prints the path and the dry-run plan on stdout; everything else goes to stderr.

## Open Questions

None. All earlier questions are settled by D-035, D-036, D-046 to D-081, D-084, D-089, D-090, D-095 to D-098, D-110, D-116, D-124 and D-127.
