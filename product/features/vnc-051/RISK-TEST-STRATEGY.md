# Risk-Based Test Strategy: vnc-051

Sources: `SCOPE.md`, `DECISIONS.md` (D-nnn), `architecture/ARCHITECTURE.md` (components C1 to C12), `specification/SPECIFICATION.md` (AC-nn, FR-nn), `SCOPE-RISK-ASSESSMENT.md` (SR-nn). "#nnnn" is a Unimatrix entry; GitHub issues are written "GH #nnn".

Test levels, as in the specification: **Image** = the built container image. **CLI** = the built binary in a child process with its own `HOME`. **Test** = in-process test.

Priority: Critical = High severity with High or Medium likelihood. High = High with Low, or Medium with High. Medium = Medium with Medium. Low = the rest.

All questions are closed (D-047 to D-081), see "Closed Questions".

## Risk Register

| Risk ID | Risk Description | Severity | Likelihood | Priority |
|---------|-----------------|----------|------------|----------|
| R-01 | A link or mount between a store and the archive is not detected, and the snapshot is written into a store | High | Med | Critical |
| R-02 | Behaviour that exists only in the image (user, umask, HOME, root) is first exercised at a release tag | High | High | Critical |
| R-03 | A snapshot index is missing, partial, damaged, unverified or foreign, and the operator is not told, or eval finds nothing | High | Med | Critical |
| R-04 | Slug mode changes a store by a route other than links: hash directory, read-write open, mode correction | High | Low | High |
| R-05 | The switch from root to the server's user is incomplete, late or to the wrong user | High | Med | Critical |
| R-06 | Cleanup removes something the run did not create, or leaves something unnamed | High | Low | High |
| R-07 | A snapshot file is readable by others for a moment, or SQLite writes through a link or to another name | High | Low | High |
| R-08 | The dry run and the real run disagree, or the dry run writes | Med | Med | Medium |
| R-09 | An incomplete snapshot has a final name, or a finished one is replaced | High | Low | High |
| R-10 | The index retry never ends, gives up too early, or keeps a set mixed from two saves | Med | Med | Medium |
| R-11 | Read and write errors of the index copy are confused: a full disk becomes "damaged index", or damage aborts the snapshot | Med | Med | Medium |
| R-12 | The snapshot fills the volume of the live stores, and the server's writes fail | High | Low | High |
| R-13 | A guard refuses without need, or its message sends the operator the wrong way | Med | High | High |
| R-14 | Local mode changes beyond the list in FR-36 | Med | Med | Medium |
| R-15 | Shared code (`ensure_data_directory`, `VectorIndex::load`, the slug lookup of `export` and `import`) changes behaviour for the server or other commands | High | Low | High |
| R-16 | The snapshot holds the wrong project or lands in an unexpected place, and the command reports success | Med | Med | Medium |
| R-17 | The database copy is inconsistent, or the snapshot disturbs the server | High | Low | High |
| R-18 | Parallel runs of one slug break each other | Med | Med | Medium |
| R-19 | Warnings, the path or a final error are lost or go to the wrong stream | Med | Med | Medium |
| R-20 | The docs, the only control for retention and sensitivity, are incomplete or advise something harmful | Med | Med | Medium |
| R-21 | Tests share `/tmp/archive` or change the test process, and so pass or fail for the wrong reason | Low | Med | Low |

## Risk-to-Scenario Mapping

### R-01: A link or mount between a store and the archive is not detected
**Severity**: High
**Likelihood**: Med. This class has recurred: #6370 (own index emptied), #6435 (link to a missing target), ADR #6529 (known gaps).
**Impact**: A project's database or index is replaced or gains foreign files. This breaks D-003.

**Test Scenarios**:
1. `archive` and `archive/<slug>` as a link to a store, to a harmless directory, and to a missing target: all refused.
2. A store, its `vector`, and one index file as a link into the archive, each leading to `archive`, `archive/<slug>`, the `.partial` path and the final path, with the target present and missing. Relative links, chains of two links, `..` in a target, and links through a linked parent are included.
3. A store that is a link to an ancestor of the target, such as `HOME`.
4. The store base itself is a link: into the archive (refused), and to another disk (accepted, archive stays in `HOME`, ADR #6521).
5. A link loop in another store is skipped and does not block the snapshot (D-071), and a dangerous link in the next store is still found. A loop in the source store is refused.
6. A store bind-mounted at `archive/<slug>`, or a directory with a `unimatrix.db` there: refused.
7. A dangerous link placed at `Stage::Reserved`, and another at `Stage::BeforeRename`: the second and third check refuse, and nothing the run created is left.

**Coverage Requirement**: AC-10. Every row of the "Store protection" table in ARCHITECTURE.md has a refusal test that compares names, contents and modes of all stores. Scenarios 1 to 3 run through the CLI. The two gaps of D-035 are not tested as protected.

### R-02: Image-only behaviour is first exercised at a release tag
**Severity**: High
**Likelihood**: High. Today `docker-http-posture-smoke.sh` runs only in `release.yml`; no T1 or PR job uses Docker. `just docker-smoke` (D-047) is a manual step before merge, so it can be forgotten or run on an older commit. #6439 records two releases that broke this way; #4582 records container facts that review missed.
**Impact**: The documented command fails for operators, or a release is blocked at the tag.

**Test Scenarios**:
1. Before merge, `just docker-smoke` builds the image from the working tree and runs the extended smoke. Gate 3c cites the output with the commit. That commit is no older than the last code change of the PR.
2. The smoke covers every criterion with level Image: AC-01, 10 (d) where mounts are needed, 15, 21, 30, 38, 43, 44, 45 and 46, with every image case that the specification lists for them. It also covers the accepted dry run of B-11 (AC-32), and runs the commands of `docs/client-setup.md` as documented under AC-23: snapshot, dry run, repairs, and the busybox deletion of snapshots and `.partial` directories (D-079).
   The printed repairs `chown -h` and `chown -hR` are executed with busybox, and the snapshot is repeated.
3. The shared check functions of the new smoke gate fail when they are broken on purpose, in a negative control run by hand (D-086). Not every smoke case is broken separately (accepted, D-128). A run without Docker fails the recipe and is not reported as a pass (#5180), and the stderr of the command is shown on failure (#5266).
4. The gate removes its own container and volume, also after a failure, and the older gates of the script still pass. The output contains `ALL GATES PASSED`.

**Coverage Requirement**: One recorded pass of `just docker-smoke` on a branch image, cited at Gate 3c (D-047), from a commit no older than the last code change. "Runs at release" is not evidence.

### R-03: The operator is not told about a missing, partial, damaged or foreign index
**Severity**: High
**Likelihood**: Med. #6438: snapshots once had no index, every eval run returned nothing, and tests on empty databases passed.
**Impact**: Eval baselines are wrong without a sign of it.

**Test Scenarios**:
1. Round trip through the binary: seed, save the index, `snapshot --slug`, `eval run`. Results are not empty and include seeded entries (AC-36).
2. Save the index, add N entries, take a snapshot: the index is kept, and both counts are exact. They match what `eval run` can find.
3. No saved index; an index saved while empty with and without rows in `vector_map`; a store with no entries at all: each gives the documented result and message.
4. Truncated graph, truncated data, wrong checksum, unparsable metadata, metadata without files, wrong dimension: empty `vector/`, warning with the reason, exit 0.
5. For each file set in scenarios 2 to 4, `SavedIndex::check` and `VectorIndex::load` agree on accept or reject.
6. An index saved by an older version, without checksums (D-053): kept, with a warning that it could not be verified. With missing entries the counts warning appears too. With an empty `vector_map` it is kept with the first warning only.
7. `vector_map` with one data ID for two entries, and an index with two points for one ID (GH #1118, D-054): these entries count as not searchable, and both counts in the warning match what `eval run` can find. If every entry is of this kind, the index is unusable (D-066).
8. An index from another project in the source passes, and no message says that it belongs to the database (FR-29).
9. `vector_map` cannot be read from the copy: empty `vector/`, a warning with the reason, exit 0 (D-061).
10. An index without checksums that is damaged, or whose vectors or distances fail the checks of `load`, or whose files keep changing until the limit (D-060): empty `vector/` and a warning. It is not kept as "unverified".

**Coverage Requirement**: AC-12 to AC-14, AC-27 and AC-36. One test per row of the "Index check" table, with the message asserted on the stderr of the binary. Scenario 1 must use a populated store.

### R-04: Slug mode changes a store without a link
**Severity**: High
**Likelihood**: Low
**Impact**: A store gets new files, new modes or a migration while the server uses it.

**Test Scenarios**:
1. Compare all stores before and after a success, a refusal and a failure in each stage, with the server stopped. Only `-wal`/`-shm` in the source may differ.
2. The hash directory is missing before the run, and still missing afterwards, also with `--dry-run` and as root.
3. Store directories with unusual but valid modes keep them: the mode correction of `ensure_data_directory` does not run.
4. The read-only open fails: error names the database, and there is no read-write open.
5. A source with an older schema version is copied and not migrated, neither in the store nor in the snapshot.

**Coverage Requirement**: AC-11 and AC-28 through the CLI.

### R-05: The switch to the server's user is incomplete, late or wrong
**Severity**: High
**Likelihood**: Med. Root under `docker exec` left unusable files before (#6332, #6333).
**Impact**: Root-owned files block the server or later snapshots, or root writes where the server's user could not.

**Test Scenarios**:
1. Root run, then a default-user run, then deletion by the default user: all succeed. Owner and group of every new entry are the server's user (AC-21).
2. The same without `--project-dir`, with the hash directory missing.
3. After the switch, uid, gid and supplementary groups are those of the server's user in the real, effective and saved IDs, and root cannot be regained.
4. The switch comes before the first write and the first database open. With the server stopped, `-wal`/`-shm` belong to the server's user, and the server then starts and writes (AC-38).
5. Root with a database owner that differs from the store base owner, and a third user: refused, both owners or the required user named, nothing created (AC-43, AC-44). If the owners differ, the error prints `chown -hR` for the store directory with the owner of the base (D-064). After it, the snapshot succeeds as root and as the default user. If the base belongs to root, no `chown` is printed, and the error suggests running without `-u 0` (D-068). If the store directory is a link that leads outside the store base and `archive`, or the store base is itself a link, or the `HOME` path contains a link, no `chown` is printed (D-089, D-098, D-116).
6. The switch fails (no CAP_SETUID): refused, nothing created.
7. `--dry-run` as root gives the same guard results as the real run.
8. `unimatrix.db` is a link (D-055): the owner of the target counts. A root-owned link to a database of the server's user is accepted. A link of the server's user to a foreign or root-owned database is refused, and the error names the target without a command for it.
9. The caller cannot look at `unimatrix.db`: the owner of the store base stands in. That user gets the repair, any other user the caller refusal (ADR #6543). Root switches to the stand-in owner and is still refused (D-065). A link loop at `unimatrix.db` produces this case for root, who can read past ordinary permissions. If the store base cannot be examined either, there is no other fallback: root refuses without switching, and every caller gets the path and the system error, without a repair (D-070).
10. Store directory (0700) and database both belong to root: root gets the refusal about the owners, the default user the unreadable directory. After that first repair, the default user gets the refusal about the owners with `chown -hR`, and after the second one the snapshot succeeds.
11. Binary run as root, with a store base that is a link loop, real run and dry run (AC-49): refused with the path and the system error, no repair, `HOME` tree unchanged. An `strace` trace shows no change of user. If root or `strace` is missing, the test fails; it does not skip (D-077).

**Coverage Requirement**: 1, 2, 4, 5, 8 and 10 in the image, 11 as root (AC-49). The switch is never tested in the test process.

### R-06: Cleanup removes too much or too little
**Severity**: High
**Likelihood**: Low
**Impact**: Data loss, or leftovers that block a retry. #6434: earlier recovery advice could have led to the deletion of all stores.

**Test Scenarios**:
1. A failure in every stage, both modes, with unrelated files beside and inside the parent directories: only the run's paths are gone, and a retry succeeds.
2. An existing `archive` and `archive/<slug>` survive a failure; ones the run created go only if they are empty.
3. `-journal`, `-wal` or `-shm` files that already existed beside `--out` survive our cleanup. Exception (D-117, #6545): SQLite itself deletes an existing `<out>-journal` and `<out>-wal` when it writes the copy, also if the write then fails.
4. A removal fails: the original cause comes first, and what is left is named.
5. No message suggests deleting a directory the run did not create, also for `--out` directly in `HOME` or the store base.
6. A created path is replaced by a link before cleanup: the target is untouched.
7. A failure after a retry has removed the previous index copy: paths that are already gone are not reported as leftovers.

**Coverage Requirement**: AC-19. Failure injection for each stage in both modes.

### R-07: Files are readable by others, or SQLite writes elsewhere
**Severity**: High
**Likelihood**: Low. Verified on SQLite 3.46.0, but the behaviour is undocumented (ADR #6552).
**Impact**: Full query history becomes readable, or another project's database is created.

**Test Scenarios**:
1. Through sqlx with the bundled SQLite: a pre-created 0600 file keeps inode and mode after `VACUUM INTO`. The test stays in the suite.
2. During the run, all files in the output, temporary index files and `-journal` included, are 0600 and directories 0700. `main` raises the umask to at least 022, so one test must also run the creation code with umask 0000 in a child process, without `main`.
3. Source index files with mode 0644 give 0600 copies.
4. `--out` as a dangling link to another project's missing database: refused, database not created.
5. `--out` names such as `file:x.db?mode=memory`, a name with `?` or `%`, and `s.db` without a directory: the literal file is written.

**Coverage Requirement**: AC-15 to AC-18 in both modes, and scenario 1 as a permanent regression test.

### R-08: Dry run and real run disagree, or the dry run writes
**Severity**: Med
**Likelihood**: Med
**Impact**: The operator trusts a preview that is wrong.

**Test Scenarios**:
1. Every refusal case is run in both forms on the same tree: same exit status, same reason (AC-33).
2. The `HOME` tree is identical before and after a dry run: archive absent, archive present, server stopped, refused run.
3. Two refusals at once: the dry run prints both, and the real run reports the first one. If the caller is refused, the dry run shows the permission checks as "not determined" (D-090).
4. A corrupt database and a damaged index do not change the exit code. The output contains "whether the database can be opened", "whether the index is complete" and "whether the target is writable" (D-052).
5. An invalid slug and a missing store: the output shows the refusal and "not determined" for the rest.
6. Metadata that names a file elsewhere, and a linked index file: refused in both forms.
7. A root-owned `archive` with 0755 and no `archive/<slug>`: refused in both forms with the same repair (D-050).
8. An unreadable source store: refused in both forms with the same reason. Of the later checks only the caller check is shown, everything else as "not determined". If the caller is refused, "slug and store" is "not determined" too (ADR #6536).
9. `archive` missing under a `HOME` with mode 0555: refused in both forms with the same reason. The error names `HOME` without a `chown`, and nothing is created (AC-50, D-081). The same `HOME` with a usable `archive`: accepted, and the snapshot succeeds.
10. A read-only filesystem: the dry run may pass and says that it does not check whether the target is writable; the real run fails and leaves nothing (AC-35).

**Coverage Requirement**: AC-31 to AC-35, and AC-50. One shared table of cases drives both forms, so that a new guard cannot be tested in one form only.

### R-09: An incomplete snapshot has a final name, or a finished one is replaced
**Severity**: High
**Likelihood**: Low
**Impact**: A damaged snapshot is used as a baseline, or an earlier snapshot is lost.

**Test Scenarios**:
1. SIGKILL during the index copy, during the database copy and before the rename: only a `.partial` directory remains, and the next run succeeds and leaves it alone.
2. The system call trace shows: every file, `vector/`, `.partial`, `archive` and `HOME` synced, then the rename, then `archive/<slug>` synced, then the path printed. If `strace` is missing, the test fails; it does not skip.
3. The sync fails before the rename: cleanup. It fails after the rename: non-zero exit, empty stdout, error names the snapshot, snapshot stays.
4. The final name exists, as an empty and as a filled directory: it is unchanged, and the run takes a new name. Both with RENAME_NOREPLACE and with the fallback. A plain `rename` replaces an empty directory.
5. A finished snapshot opens on its own after the source store is removed.

**Coverage Requirement**: AC-29, AC-41 and AC-47. Scenario 2 by trace, not by review.

### R-10: The index retry does not end, ends early or mixes two saves
**Severity**: Med
**Likelihood**: Med
**Impact**: The command hangs, or gives an empty index although a good one was available.

**Test Scenarios**:
1. A compaction after the index copy whose save arrives within the limit: usable index at the end.
2. The source changes on every attempt: the command ends within the limit with an empty `vector/` and a warning.
3. The source is replaced between two of the three renames: the finished set is from one save.
4. Two compactions during one snapshot, so that the index is newer than the database copy: either a matching pair, or an empty `vector/` with the warning and exit 0, within the limit (D-049).
5. A file becomes a link between two attempts: refused, and the run's output is removed.
6. After a retry, no temporary files and no files of an earlier attempt are left in `vector/`.
7. While a retry runs, `vector/` never holds two copies of the index, and the metadata of the previous copy is removed first (D-051).
8. An index without checksums is replaced during the copy: the mix of old and new files is not kept, although no checksum can show it.
9. Such an index changes on every attempt: the command ends within the limit with an empty `vector/`, a warning and exit 0 (D-060).

**Coverage Requirement**: Short `RetryPolicy` values in tests. One test asserts the shipped limit of 10 s.

### R-11: Read and write errors of the index copy are confused
**Severity**: Med
**Likelihood**: Med. `std::io::copy` hides which side failed.
**Impact**: A full disk gives a "successful" snapshot without an index, or a damaged index blocks the database copy.

**Test Scenarios**:
1. A read error at open, and one in the middle of a file: warning, empty `vector/`, exit 0.
2. A write error at create, write, sync and rename: non-zero exit and cleanup.
3. Unreadable metadata file, compared with an unreadable `vector` directory: the first is damage in both modes (AC-12). The second is a refusal with the repair in slug mode (AC-46), and damage in local mode (D-027).

**Coverage Requirement**: Both sides, in both modes.

### R-12: The snapshot fills the volume of the live stores
**Severity**: High
**Likelihood**: Low
**Impact**: All projects on the server stop accepting writes.

**Test Scenarios**:
1. Free space just below and exactly at the needed amount: refused and accepted. The error gives both amounts, and nothing is created.
2. The needed amount includes a large WAL and the index files, and no `-wal` counts as 0.
3. `archive` is on another filesystem than `HOME` (bind mount): the space of that filesystem is used.
4. Free space cannot be determined: refused in both forms, and in local mode (D-061, D-110).
5. The disk fills up during the database copy and during the index copy: non-zero exit, everything removed, and the server's writes work again.
6. Local mode with too little space: refused before anything is copied, with both amounts in the error and nothing created in the directory that holds `--out`. The same command succeeds once there is enough space (D-110). If the disk fills up during the copy, it cleans up after the failure.
7. Free space for exactly one full copy, and a retry of the index copy: the run succeeds (D-051).

**Coverage Requirement**: AC-42, and scenario 5 on a real small filesystem.

### R-13: A guard refuses without need, or its message misleads
**Severity**: Med
**Likelihood**: High. `~/archive` with 0775 is common, and a root-owned 0700 hash directory was reproduced with v0.13.2 (ADR #6554).
**Impact**: Snapshots are blocked for every slug, and the operator cannot repair it from the message.

**Test Scenarios**:
1. Existing `archive` of the server's user with 0755 and 0700: accepted. 0770, 0775, 0777 and 1777: refused, at both levels.
2. The printed repair commands are executed as printed, in the image with the busybox form and on a host path with spaces and quotes. The next snapshot succeeds. This includes the repairs for D-036, D-041, D-048, D-050, D-059 and D-064, and a directory under the store base or `archive` that is reached through a link, where the resolved path must be printed. If the resolved directory is elsewhere, the error gives only the path and the system error, without a command (D-089). The same holds if the store base or `archive` is itself a link: nothing behind it gets a command (D-098). If the `HOME` path contains a link, no command is printed at all (D-116).
3. The unreadable directory is the source store itself, or a store base of the server's user whose owner can still be seen (D-048): the error names the directory at fault and the repair, and mentions neither "no store found" nor `project register`. A store that is really missing still gives "no store found".
4. Root-owned with 0755 (D-050): `archive` without `archive/<slug>` is refused, `archive/<slug>` is refused, and `archive` with an `archive/<slug>` of the server's user is accepted. The refusals name the `chown`, not a `chmod`.
5. Plain files and other non-store entries under the store base do not cause a refusal.
6. The text names one directory and suggests no deletion. Only the repair for different owners is recursive (`chown -hR`, D-064).
7. Causes other than permissions (D-057): a plain file `<base>/<slug>` gives "no store found". A link loop at `unimatrix.db` gives the path and the system error. Neither prints a repair.
8. An `archive` or `archive/<slug>` that can be written and searched but not read, such as 0300, or root-owned 0711 for `archive`: refused with the repair in both forms, before anything is created (D-059).
9. `HOME` that cannot be read: refused, path and missing permission named, no command (D-059).
10. The `vector` directory of the source or of another store cannot be read: refused, with the repair if the resolved directory is under the store base or `archive`, that one is not itself a link, and the `HOME` path contains no link (D-061, D-089, D-098, D-116).
11. Another store gives an error that is neither missing permission nor a link loop, for example a link whose target has a name of more than 255 bytes: refused in both forms with the path and the system error, no repair, nothing created (D-076). Only FR-13 requires this; AC-46 does not test it.

**Coverage Requirement**: AC-43 to AC-46, and FR-13 for scenario 11, with scenario 2 proving the repair and not only its text.

### R-14: Local mode changes beyond the agreed list
**Severity**: Med
**Likelihood**: Med
**Impact**: Existing scripts break.

**Test Scenarios**:
1. The existing suite passes. Every changed assertion maps to a row of FR-36; ARCHITECTURE.md lists four such tests.
2. Local mode as root, as a foreign user and with a loose `~/archive`: no new refusal.
3. The read-write fallback still works in local mode, stdout stays empty, and there is no `.partial`.
4. An unreadable directory under the store base does not block `--out`.
5. A failed run followed by the same command succeeds.

**Coverage Requirement**: AC-22, with scenarios 2 to 4 as negative tests for the slug-only checks.

### R-15: Shared code changes behaviour for others
**Severity**: High
**Likelihood**: Low
**Impact**: The server does not start, or loads or rejects an index differently. Or `export` and `import` accept or refuse other stores than before: `import` writes to the store it finds, and both open it with migration.

`export --slug` and `import --slug` call `resolve_slug_store`, now a wrapper around `find_slug_store`. That uses `try_exists()` where `exists()` was used. Checked with a small program: `exists()` is false for a missing file and for every error; `try_exists()` returns an error for "permission denied", "not a directory" and a link loop, and false for a dangling link. The design keeps "no store found" for "not a directory" (D-057), so the text changes for the other errors.

**Test Scenarios**:
1. `ensure_data_directory` with a real, a linked, a missing and a dangling `vector`: only the text of the last case changes, and the error kind stays.
2. The existing `load` tests pass unchanged after the move of the verification code, before any behaviour change.
3. `export --slug` and `import --slug`, through the binary, for each state of the store: present, missing, directory without a database, dangling link, unreadable, plain file in place of the directory, link loop. They succeed and fail in the same cases as before, with the same exit code. After each failure no store, database or output file has been created.
4. Their texts: a missing store still gives "no store found" with the full path and `project register`, but no advice to check `--project-dir`. It says that the store base comes from `HOME`. An unreadable store and a link loop give "cannot examine <path>" with the system error, without "no store found", `project register` or a repair command. A plain file gives "no store found".
5. The text of `export` and `import` does not claim rules that hold only for snapshots, such as "for links into the archive" or "nothing was written": both have already set up the hash directory at that point.
6. A slug that is invalid or reserved is refused by both functions with the same text as before. The existing tests of `slug_store.rs` pass; only assertions on the changed texts may differ.

**Coverage Requirement**: AC-20, AC-40, and AC-48 with scenarios 3 to 6 for `export` and `import`. The moves are separate commits with unchanged tests.

### R-16: Wrong project or unexpected place
**Severity**: Med
**Likelihood**: Med
**Impact**: The operator analyses another project's data, or loses the snapshot with the container.

**Test Scenarios**:
1. Different marker rows in two slugs and the hash store: the snapshot holds only those of the named slug.
2. No `--project-dir`, and one that points elsewhere: same source and same archive. One that does not exist: refused in both forms, nothing created (D-080).
3. `HOME` missing, empty or relative: an error, or the documented place; never a success elsewhere.
4. An unregistered slug with a store works. An unknown one fails, names the path and does not advise changing `--project-dir`.

**Coverage Requirement**: AC-03, AC-30 and AC-39 through the CLI, and AC-30 also in the image.

### R-17: Inconsistent database copy, or the server is disturbed
**Severity**: High
**Likelihood**: Low
**Impact**: Unusable snapshots, or failed writes for users.

**Test Scenarios**:
1. A writer commits multi-row transactions during the snapshot: `integrity_check` passes, all earlier rows exist, no partial transaction, no writer error.
2. The same with a compaction and an index save during the run.
3. Committed rows that are still only in the WAL are in the snapshot.

**Coverage Requirement**: AC-02, with a database large enough that the writer overlaps the copy, and an assertion that it did.

### R-18: Parallel runs break each other
**Severity**: Med
**Likelihood**: Med
**Impact**: One run fails or removes the directory the other one needs.

**Test Scenarios**:
1. Several runs start at once, with `archive` missing, repeated: all succeed in different directories.
2. One run fails and cleans up while another has just found `archive/<slug>` present: the second one creates it again.
3. Two runs get the same millisecond: two names, no replacement.

**Coverage Requirement**: AC-07, AC-08, and AC-37 with parallel processes, and 2 and 3 through `on_stage`.

### R-19: Messages are lost or go to the wrong stream
**Severity**: Med
**Likelihood**: Med. The command has no log subscriber, and `println!` panics on a closed pipe (#6333).
**Impact**: The operator misses an index warning, or a script reads a wrong path.

**Test Scenarios**:
1. Slug mode: stdout is exactly one line, also when there are warnings. Warnings are on stderr.
2. stdout is a pipe with no reader: non-zero exit, the error names the snapshot, no panic, and the snapshot stays (D-061, D-127).
3. stderr is closed: the snapshot is still completed.
4. Warnings from shared vector code that uses `tracing` do not replace the ones the operator must see.

**Coverage Requirement**: AC-09. Asserted on the output of the binary.

### R-20: Docs are incomplete or harmful
**Severity**: Med
**Likelihood**: Med
**Impact**: Sensitive snapshots stay forever, or eval baselines use an old index.

**Test Scenarios**:
1. Review `docs/client-setup.md` against each item of AC-23.
2. Execute the documented commands as written, apart from container and volume names, in the image. This is part of `just docker-smoke` (D-079).
3. The docs contain the repair for an archive that the server's user cannot write to, and the "could not be verified" warning (AC-23). For a root-owned store they give `chown -hR` on the store directory as the only repair, without `project delete` and `project register` (D-084).
4. `README.md` and the help of `export` and `import` say that the store base comes from `HOME`, not from `--project-dir` (AC-24, D-058).
5. Search the eval docs for `/tmp/eval` and `/var/tmp/rqa`: no hits. Search the snapshot section for `docker cp`: no hits.

**Coverage Requirement**: AC-23 to AC-26.

### R-21: Tests share state
**Severity**: Low
**Likelihood**: Med
**Impact**: Flaky or false-green tests.

**Test Scenarios**:
1. All test stores use a base such as `<tmp>/.unimatrix`; after the suite, `/tmp/archive` does not exist.
2. Umask, user switch and `HOME` are changed only in child processes.

**Coverage Requirement**: Review, plus the check for `/tmp/archive`.

## Behavioral-Outcome Coverage (from the scope behavioral lens)

Every row of the lens, and `--dry-run`, which was added later (D-028). The scenario drives the command the user types. A seam or unit test does not count here.

| Outcome (from scope lens) | Entry point | Required scenario (drives the real entry point, asserts the outcome) |
|---|---|---|
| Exit 0, new directory with that slug's data, path printed, server keeps serving, stores unchanged | `docker compose exec unimatrix unimatrix --project-dir /data snapshot --slug <slug>` | B-01, Image: write a marker entry through the server, run the command, read the marker from the snapshot at the printed path, write again through the server, compare the other stores |
| Same; the server's user can read and delete the result, and its next snapshot succeeds | Same with `exec -u 0` | B-02, Image: root run, then default-user run, then deletion as UID 65532; with and without `--project-dir` |
| Each run gives its own snapshot; earlier ones unchanged | Same, repeated or in parallel | B-03, CLI: two immediate runs and N parallel processes; hash the first snapshot before and after; open each one |
| Nothing looks finished; next run succeeds | Same, interrupted | B-04, CLI: SIGKILL the binary during the copy; list the archive; run again |
| Snapshot at the documented place with its path printed, or an error (place decided by D-024) | `snapshot --slug <slug>` without `--project-dir` | B-05, Image: `/data/archive/<slug>/`. CLI: `$HOME/archive/<slug>/` from another working directory |
| Non-zero exit with the reason; nothing created | `snapshot --slug <unknown, reserved or invalid>` | B-06, CLI: one run per value of AC-04 and AC-05; compare the `HOME` tree. Also a store that exists but cannot be read: not reported as missing (D-048) |
| Usage error; nothing created | `--slug` with `--out`, or neither | B-07, CLI: exit code 2; compare the `HOME` tree and the `--out` path |
| As today, with owner-only files, refusal of existing paths, and a retry that works | `snapshot --out <path>` | B-08, CLI: success with modes checked; file, link and dangling link at the path; failure, then the same command again |
| Vector search finds the saved entries; otherwise the operator was told at snapshot time | `eval run --db <finished snapshot>` | B-09, CLI: seed, save, `snapshot --slug`, `eval run`, non-empty results with seeded entries. Again with a missing, a partial, an unverified and an unusable index, asserting the stderr of `snapshot` |
| Error that names the path and says the target is missing | Any command on a project whose own `vector` is a dangling link | B-10, CLI: one command that uses the hash store, such as `export`, plus `snapshot --out` and `snapshot --slug` |
| Plan and guard results shown, nothing written, exit code as the real run | `snapshot --slug <slug> --dry-run` | B-11, Image: accepted run. CLI: accepted and refused runs; compare the `HOME` tree; then the real run on the same tree |
| Usage error, never a real snapshot | `--dry-run` without `--slug` | B-12, CLI: `--out <path> --dry-run`; nothing exists at the path |

## Integration Risks

- **Server and snapshot share files without a lock** (C5, C6). Index saves and compactions can happen at any point of the run: R-03, R-10, R-17.
- **`SavedIndex::check` and `load` must stay one rule** (C7). If they drift, "kept" no longer means "loads": R-03, R-15.
- **One slug lookup, three commands** (C9). `find_slug_store` serves `snapshot`, and through `resolve_slug_store` also `export` and `import`. A change made for `snapshot` reaches the other two, which open the store read-write: R-13, R-15.
- **The stand-in owner** (C8, C9). If the database cannot be examined, the caller check uses another source for the owner than usual, and runs after a refused step: R-05, R-08.
- **Order inside `plan()`** (C2, C3, C8). The user switch must come before the guards, or root sees directories that the server's user cannot: R-05, R-08.
- **Slug-only and shared steps in one code path** (C1, C2). Caller, archive and sync checks must not reach local mode: R-14. The free-space check applies to both modes (D-110): R-12.
- **Error type across `block_export_sync`.** The database error must reach the user with the database path, and still trigger cleanup: R-04, R-06.

## Edge Cases

- Slug with the maximum length; a slug that looks like a hash directory name (accepted, D-013).
- Run across a second, day or year boundary; non-UTC `TZ`; a clock set back, so that a newer snapshot sorts earlier.
- Store with an empty database, without `vector/`, or with `vector` as a file.
- `vector/` with unrelated extra files, or temporary files of a server save: not copied, no failure.
- Valid link: a store or its `vector` on another disk, not leading to the archive. Accepted as source and as neighbour.
- `archive` present as a file; `archive/<slug>` present and empty.
- Unknown entries in `archive/<slug>`: left alone.
- `HOME` with a trailing slash, or reached through a link (then no repair command, D-116).
- Filesystem without RENAME_NOREPLACE, or one that cannot sync directories.
- Store deleted (`project delete --purge`) during the snapshot: failure with cleanup, and the store is not created again.

## Security Risks

**Untrusted input**

| Input | Possible damage | Covered by |
|---|---|---|
| `--slug` | Path traversal into another store or out of the archive | One validation edge, joined from `ProjectSlug` only. B-06 |
| `--out` | Overwriting a database, writing through a link, SQLite URI options | R-07, B-08 |
| Links and entries under the store base and `archive` | Writing into a store; reading files outside it | R-01, R-10 scenario 5 |
| Index metadata (`basename`) | Copying any readable file into the snapshot (GH #1183) | Refused: absolute path, `../x`, separator. R-08 scenario 6 |
| Index files | Memory or CPU use from huge counts; a crash in the parser | Checked by the rules of `load` before hnsw_rs reads them. R-03 scenarios 4, 5 and 10 |
| Source database | A crafted or corrupt file | Read-only open, no migration. R-04 |
| Owner and target of a linked `unimatrix.db` | The server's user links it to a file of root, so that the refusal leads the operator to give that file away | The target is named without a command. `chown -hR` names only the store directory, resolved. R-05 scenarios 5 and 8 |
| Paths printed in messages and repair commands | Shell injection when the operator copies a command that contains an odd directory name; terminal control characters | R-13 scenario 2: quote correctly, with `'`, spaces and newlines in a directory name |

**Blast radius.** The command can read every store of the server's user. As root it could write anywhere until it switches users, so what runs before the switch must only read (R-05 scenario 4). A snapshot holds full query history, so a wrong mode exposes a whole project (R-07).

**Remaining, accepted (D-035).** A store under another `HOME` that links into the archive, and a link created between a check and the write. Also accepted: a printed `sudo chown` can be redirected by a link created after it is printed (D-124), and index metadata is read without a size limit (D-125).

## Failure Modes

| Failure | Expected behaviour |
|---|---|
| Any guard refuses | Non-zero exit, reason, nothing created; for permissions also the repair, but only for directories under the store base or `archive`, and not if that one is itself a link or the `HOME` path contains a link (D-089, D-098, D-116) |
| Index without checksums | Exit 0, index kept, warning that it could not be verified. If its files keep changing for 10 s: empty `vector/` with a warning |
| `vector_map` cannot be read from the copy | Exit 0, empty `vector/`, warning |
| Free space cannot be determined | Refused in both modes; nothing created, in local mode nothing in the directory that holds `--out` |
| Two compactions during one snapshot | Exit 0, a matching pair or an empty `vector/` with the warning |
| `export` or `import` cannot examine the store | Non-zero exit, path and cause named, no database opened |
| Failure after `.partial` exists and before the rename | The run's own paths removed; cause first, then what is left; a retry works |
| Read error or damage in the source index | Exit 0, empty `vector/`, warning with the reason |
| Write error in the snapshot | Non-zero exit, cleanup |
| Read-only open fails, slug mode | Non-zero exit, database named, no fallback |
| SIGKILL, panic or host crash before the rename | Only `.partial` remains |
| Sync fails after the rename, or stdout is a pipe with no reader | Non-zero exit, snapshot stays and is named on stderr |
| Disk full in spite of the check | Cleanup frees the space; the server recovers |
| SIGKILL in local mode | Files stay at `--out` and block the same path (accepted, D-040) |

## Scope Risk Traceability

| Scope Risk | Architecture Risk | Resolution |
|-----------|------------------|------------|
| SR-01 | R-16 | D-024: archive beside the store base (ADR #6521). AC-30 |
| SR-02 | R-07 | Verified on bundled SQLite 3.46.0 (ADR #6552). Regression test through sqlx required |
| SR-03 | R-03, R-10 | One definition of "consistent", bounded retries, defined end (ADR #6526, D-049, D-053, D-054) |
| SR-04 | R-03 | Messages and docs make no identity claim. GH #1190 owns the rest |
| SR-05 | R-12 | Free-space refusal in both modes (D-038, D-110), cleanup, docs |
| SR-06 | R-09 | Sync before and after the rename (D-037, D-043) |
| SR-07 | R-01 | One check, run three times (ADR #6554). Two gaps accepted (D-035) |
| SR-08 | R-20 | Accepted (D-006, D-011). Docs are the only control |
| SR-09 | R-14 | Closed list in FR-36. Slug-only checks tested as absent |
| SR-10 | R-05 | Owner taken from the store's database, through a link if it is one (ADR #6543, D-055) |
| SR-11 | R-05, R-06 | Switch of user instead of chown; existing entries keep owner and mode |
| SR-12 | R-01 | Resolver that follows missing targets, and a check after creation |
| SR-13 | R-15 | Only the error text changes. AC-40. The same rule for the slug lookup of `export` and `import`: AC-48 |
| SR-14 | R-02 | Extended smoke (C12), run before merge through `just docker-smoke` and cited at Gate 3c (D-047) |
| SR-15 | R-16 | One base for store and archive; both paths printed |
| SR-16 | R-16, R-13 | Help and error text changed. AC-39 |
| SR-17 | R-03 | Round trip through the binary. AC-36, B-09 |

## Closed Questions

No open questions.

| # | Question | Decision |
|---|---|---|
| Q-1 | Index without checksums | Kept with a warning (D-053). R-03 scenarios 6 and 10, R-10 scenario 8 |
| Q-2 | Meaning of "missing" in AC-14 | Not searchable (D-054). R-03 scenario 7 |
| Q-3 | Evidence for image criteria before merge | Extended smoke through `just`, cited at Gate 3c (D-047). R-02 |
| Q-4 | Unreadable source store | Path and repair, not `project register` (D-048). R-13 scenario 3 |
| Q-5 | Index newer than the database copy after a retry | Accepted, wording corrected (D-049). R-10 scenario 4 |
| Q-6 | Root-owned `archive` with 0755 | Guard in both forms, with the repair (D-050). R-08 scenario 7, R-13 scenario 4 |
| Q-7 | Owner if `unimatrix.db` is a link | Owner of the target (D-055). R-05 scenario 8 |
| Q-8 | Space for a second index copy | Not needed, the first copy is removed (D-051). R-10 scenario 7, R-12 scenario 7 |
| Q-9 | "Not checked" text | "whether the target is writable" (D-052). R-08 scenario 4 |
| Q-10, Q-17 | Old ADR IDs and function names | D-074, D-078. Current IDs are in `ADR-INDEX.md`, and this file uses them |
| Q-11 | Errors other than "permission denied" | Plain file: "no store found". Others: path and system error, no repair (D-057). R-13 scenario 7 |
| Q-12 | Which checks run if the store cannot be examined | Only the caller check (ADR #6536, #6543). R-08 scenario 8 |
| Q-13 | Store and database both belong to root | AC-46 with `-u 0` covers only databases of the server's user. The owner refusals print `chown -hR` (D-064). Root switches to the owner of the base and is refused (D-065). R-05 scenarios 5, 9 and 10 |
| Q-14 | Texts of `export` and `import`, README and help | AC-48, AC-24 (D-058). R-15, R-20 scenario 4 |
| Q-15 | "Searchable" in AC-27 | As in AC-14 (D-066). R-03 scenario 7 |
| Q-16 | Repairs and warnings in the docs | AC-23. R-20 scenario 3 |
| Q-18 | Missing read permission | Part of the guard; for `HOME` without a command (D-059, D-081). R-08 scenario 9, R-13 scenarios 8 and 9 |
| Q-19 | Unverified index whose files keep changing | Empty `vector/` with a warning after 10 s (D-060). R-03 scenario 10, R-10 scenario 9 |

## Coverage Summary

| Priority | Risk Count | Required Scenarios |
|----------|-----------|-------------------|
| Critical | 4 | 32 scenarios |
| High | 8 | 49 scenarios |
| Medium | 8 | 43 scenarios |
| Low | 1 | 2 scenarios |

In addition, the 12 scenarios B-01 to B-12 are required from the user's entry point.

## Knowledge Stewardship

- Queried: `context_briefing` and `context_search` for lessons, risk patterns and rework. #6370, #6434, #6435, #6438, #6439, #6333, #6332, #6498 and #4582 raised or shaped the risks above
- Stored: nothing novel to store. The recurring patterns (release-only gates, CLI paths, link guards) already have entries
