# C2 slug-mode: `snapshot/slug.rs`, `plan.rs`, `plan_output.rs`

## Purpose

`snapshot --slug`: `plan()` reads, `execute()` writes. `--dry-run` stops after the plan (ADR-006, #6536). The plan and the free-space functions are in `snapshot/plan.rs`, the dry-run output in `plan_output.rs` (D-107).

## Types

```
pub(super) enum Stage { Reserved, IndexCopied, DatabaseWritten, BeforeRename }
pub(super) struct Env<'a> { base_dir, stdout: RefCell<&'a mut dyn Write>, retry, on_stage, free_space, sync_dir }   // as in the brief
struct Plan { resolved: Option<(SlugStorePaths, ArchivePaths)>, index_files: Vec<String>, guards: Vec<Guard> }

Env::for_process(stdout: &mut dyn Write) -> Env:      // [internal]
    base_dir None, RetryPolicy::default(), no-op stage, fs2::available_space, files::sync_dir
```

Guard names, in output order:

```
SLUG_AND_STORE "slug and store" | CALLER "caller is the server's user" | VECTOR_DIR "vector directory"
INDEX_FILES "index files are regular files" | STORE_PROTECTION "store protection"
ARCHIVE_PERMISSIONS "archive permissions" | FREE_SPACE "free space"
```

## `run_slug`

```
pub(super) fn run_slug(project_dir, slug, dry_run, env):
    plan = plan(project_dir, slug, env, SystemTime::now())
           Err(e) -> Err(guards::nothing_written(e))
    if dry_run:
        print_plan(&plan, env)?                                  // stdout; a failed write is an error
        return first refusal as Err(guards::nothing_written(refusal)), else Ok
    finished = execute(plan, env)?                               // its errors already say what was written
    write finished as absolute path + "\n" to env.stdout, flush  // writeln-style, never println!
        Err(e) -> Err("the snapshot '<finished>' is complete, but its path could not be printed: {e}")
```

`now` is a parameter of `plan`, so a test can fix the first name (AC-33, R-18) without a new `Env` field.

## `plan`

`Err` only for failures that are no guard: missing `HOME`, `--project-dir` that does not exist, base without a parent. Never writes, never opens the database.

```
paths = project::resolve_paths(project_dir, env.base_dir)
        Err with project_dir given -> "cannot use --project-dir '<dir>': {e}"
make paths.data_dir absolute with std::path::absolute (a relative HOME); links are not resolved
guards = []

// 1. store, 2. caller
euid = geteuid()
match find_slug_store(&paths, slug):
    Refused(e)  -> guards = [SLUG_AND_STORE refused e]; return Plan { resolved: None, .. }
    CannotExamine { store, error } -> return unexaminable(store, error, euid)
    Ok(store):
        caller = check_caller(of_path(store.db_path), of_path(store.base), euid)
                 // an error of of_path here is a race: same as CannotExamine
        Ok(owner):
            owner.assume()  Err(e) -> CALLER refused e; caller_refused = true; go on with step 3
            if euid != owner.uid():                              // root switched: look again as the server's user
                match find_slug_store(&paths, slug): not Ok -> as above, with euid = owner.uid()
            CALLER ok
        Err(refusal): CALLER refused (guards::not_server_user(required, euid) / owners_differ(database, base, &store))
            caller_refused = true                                // the result, never a comparison of user IDs
            owner = `required` or `database`                     // for rule 2 only; see "After a refused caller"
guards = [SLUG_AND_STORE ok, CALLER ..]

// 3. source
if let Some(e) = missing_link_target(store.vector_dir) -> VECTOR_DIR refused e
else match read_dir(store.vector_dir):
    Ok | NotFound | NotADirectory -> ok                          // missing: no index; a file: damage, found by the copy
    Err(PermissionDenied) -> refused: guards::cannot_examine(&Unreadable, &store.base, owner) for the directory at fault (resolve_missing_ok, else vector itself)
    Err(e) -> refused: path and system error
if VECTOR_DIR ok: index_files = index_copy::find_files(..): Err(text) -> INDEX_FILES refused; Ok -> ok
else INDEX_FILES not added                                       // "not determined"

// 4. archive and stores
archive = ArchivePaths::new(&store.base, &store.slug, &name_at(now)) or Err("the store base has no parent directory")
guards += guards::check(&archive, &store.base, owner, caller_refused)

// 5. free space
FREE_SPACE per free_space_guard(..), or not added
Plan { resolved: Some((store, archive)), index_files, guards }
```

### Store that cannot be examined (D-048, D-057, D-065, D-070)

```
unexaminable(store, error, euid):
    match StateOwner::of_path(&store.base):
        Err(e)  -> [SLUG_AND_STORE refused: path of the base and e, no repair]          // no caller check, no switch
        Ok(base):
            match check_caller(base, base, euid):
                Err(refusal) -> [CALLER refused]                                        // SLUG_AND_STORE "not determined"
                Ok(owner):
                    owner.assume()  Err -> [CALLER refused]
                    reason = match resolve_missing_ok(&store.db_path):                  // now as the server's user
                        Err(u)  -> guards::cannot_examine(&u, &store.base, owner)                      // repair if permission denied
                        Ok(_)   -> "cannot examine '<db_path>': {error}"                // link loop and others
                    [SLUG_AND_STORE refused reason, CALLER ok]
    resolved: None, index_files: []
```

### Free space (D-038, D-061, D-110)

```
free_space_guard(store, archive, index_files, env) -> Option<Guard>:
    dir = nearest existing of slug_dir, archive, HOME, by lstat from HOME down:
          a level that is a link, no directory, or cannot be looked at -> None ("not determined")
    needed = bytes_needed(&store.db_path, &store.vector_dir, index_files)
    Some(Guard { FREE_SPACE, refusal: space_refusal(dir, needed, env.free_space) })

// Both modes, see `cli-dispatch.md` for local mode
pub(super) fn space_refusal(dir: &Path, needed: io::Result<u64>, free_space: &dyn Fn(&Path) -> io::Result<u64>) -> Option<String>:
    needed Err(e)           -> "cannot determine the space needed: {e}"
    free = free_space(dir)  Err(e) -> "cannot determine the free space of {quote(dir)}: {e}"
    free < needed           -> "not enough free space in {quote(dir)}: {needed} bytes needed, {free} bytes available"
    else None                                                    // exactly enough is enough
    // never says what was written: the caller adds that (D-096, D-103)

pub(super) fn bytes_needed(db: &Path, vector_dir: &Path, index_files: &[String]) -> io::Result<u64>:
    db = canonicalize(db)                                        // a linked database has its -wal beside the target
    len(db) + len(db + "-wal") + sum len(vector_dir/name);  NotFound or NotADirectory = 0;  other error -> Err
                                                                 // NotADirectory: `vector` is a plain file, damage and no refusal (D-087)
```

## Names

```
fn name_at(now: SystemTime) -> String:                           // [internal]
    t = now.duration_since(UNIX_EPOCH), 0 if earlier
    s = rfc3339(t.as_secs())                                     // "2026-12-31T15:28:33Z"
    remove '-' and ':', then replace the final "Z" by format!(".{:03}Z", t.subsec_millis())
```

`rfc3339` becomes `pub(crate)` in `client_bundle/tokens_cli.rs`, re-exported in `client_bundle/mod.rs` with `pub(crate) use tokens_cli::rfc3339;`.

## `execute`

```
fn execute(plan, env) -> Result<PathBuf, Box<dyn Error>>:
    first refusal in plan.guards -> Err(guards::nothing_written(text))
    (store, planned) = plan.resolved                             // Some, because nothing was refused
    owner = StateOwner::of_path(&store.db_path)                  // same user as in the plan; Plan does not carry it
    // One form for every path that is created, recorded, synced or renamed: links in HOME resolved.
    // `archive` and `archive/<slug>` are no links (rule 1), so nothing below HOME needs resolving.
    real_base = canonicalize(parent of store.base) / file name of store.base
    archive = ArchivePaths::new(&real_base, &store.slug, <name of planned.finished>)
        an error in the three steps above -> Err(guards::nothing_written(e))
    created = Created::new()
    reserve(&real_base, &store.slug, &mut archive, &mut created):
        Err(cause) -> return Err(created.undo(cause))            // `.partial` is not ours: say nothing about it
    match build(&store, &archive, owner, env, &mut created):
        Err(cause) -> e = created.undo(cause); return Err(guards::after_cleanup(&e.to_string(), &archive.partial))
        Ok(())     ->                                            // published: nothing is undone from here on
    finished = planned.slug_dir / file name of archive.finished  // printed as HOME is written; same directory
    env.sync_dir(&archive.slug_dir) Err(e) ->
        Err("the snapshot '<finished>' was written, but syncing '<slug_dir>' failed: {e}; it may not survive a crash of the host")
    Ok(finished)

fn build(..):
    on_stage(Reserved)
    refuse_if(guards::check(&archive, &store.base, owner, false))?             // second check
    partial = &archive.partial                                               // absolute and resolved, as SQLite needs it
    created.dir(partial/vector)?
    outcome = copy_store(CopyJob { store.db_path, store.vector_dir, partial/unimatrix.db, partial/vector,
                                   OpenMode::ReadOnly, &env.retry, env.on_stage }, created)?
    outcome.warn(stderr)
    sync_file: unimatrix.db and every file in partial/vector
    env.sync_dir: partial/vector, partial, archive, HOME                     // the last two always (ADR-005)
    on_stage(BeforeRename)
    refuse_if(guards::check(.., false))?                                     // third check
    rename_no_replace(&archive.partial, &archive.finished)?
```

`check` gets `&store.base` as configured, because the repair limit depends on it (D-098, D-116), and `archive` in the resolved form, because that is where this run writes.

Every path in `created` is in the resolved form: `archive`, `archive/<slug>`, `.partial`, `vector/`, the database, its sidecar files and the index files. `undo` compares ancestors as text (`files.md`), so with two forms it would not notice a replaced `.partial`. `planned` is only used for its name and for the printed path.

### Failures and what was written (D-096)

| Failure | Text added |
|---|---|
| Plan, real run and dry run: guard refusals and other errors | `guards::nothing_written` |
| `reserve`, before this run holds `.partial` | `undo` only: the directory can belong to another run, and `archive` may have been created |
| After `reserve`, up to the rename, also the second and third check | `undo`, then `guards::after_cleanup` with `archive.partial` |
| After the rename | Neither; the error names the snapshot, which stays |

The sentence never goes into a `Guard` (only the text of a failed `assume` brings its own). Paths in all messages of this file go through `guards::quote`; `'<..>'` stands for that.

### Reservation

```
reserve(real_base, slug, archive: &mut ArchivePaths, created):
    loop (at most 100 rounds, then Err naming slug_dir):
        created.shared_dir(archive.archive)?; created.shared_dir(archive.slug_dir)
            NotFound -> continue                                 // a parallel run cleaned up the parent
        match created.dir(archive.partial):
            NotFound      -> continue
            AlreadyExists -> take a new name; continue
            Err(e)        -> Err("cannot create '<partial>': {e}")
        if lstat(archive.finished) is NotFound -> return Ok
        created.remove(archive.partial)?; take a new name
    take a new name: sleep 1 ms until name_at(SystemTime::now()) differs; ArchivePaths::new(real_base, slug, ..) again
```

`shared_dir` must not record the same path twice; a removed and re-created parent is recorded once.

The holder of `<name>.partial` is the only run that may create `<name>`, so `AlreadyExists` at the rename means that something else made it: an ordinary failure with cleanup.

## Dry-run output

Format as in ARCHITECTURE.md "Output". Rules:

- `source store`, `archive`, `snapshot` from `plan.resolved`; `archive` resolved with `resolve_missing_ok`, as written if that fails. `resolved == None`: "not determined" for each, and no actions.
- Actions: `create <dir> (0700)` for each missing level; index line only if `index_files` is not empty, otherwise "create an empty vector/ (no saved index)"; database; rename.
- Checks: every guard name in the order above. Present without refusal: a plain `ok` and the name (D-087). Refused: `refused  <name>: <text>`, once per refusal. Not in the list: `not determined`.
- Always: "Dry run: nothing was written.", "a real run uses its own timestamp", and the "Not checked" sentence with its three parts word for word.
- A refusal is also the error on stderr, exit 1. The error is the first refusal in `plan.guards`, in both forms; `check` lists its refusals as found, so within its two names the printed order can differ.

## After a refused caller (D-090)

If `check_caller` or `assume` refused and the store can be examined, the later guards still run, except the permission checks: `plan` passes `caller_refused = true` to `guards::check`, and "archive permissions" is printed as "not determined". The caller refusal is earlier in the list, so it stays the first refusal and the real run's error; the exit code does not change.

"cannot examine" results of the other guards are still judged with the current user's rights. ADR-006 (#6536) keeps those guards.

## Error handling

| Step | Result |
|---|---|
| Any guard | `nothing_written(refusal)`, nothing created |
| `reserve` | `undo(cause)` |
| `build` | `undo(cause)`, then `after_cleanup` |
| Sync after the rename, stdout | `Err` naming the snapshot, which stays |

`Err` of the stderr writer is ignored.

A stdout that was closed with `>&-` cannot be detected: Rust opens `/dev/null` in its place at startup. A pipe without a reader gives `EPIPE` and is reported.

## Key test scenarios

- One table of refusal cases drives dry run and real run: same exit status and reason, `HOME` tree identical (AC-31, AC-33, R-08). Two refusals at once: both in the dry run, the first in the real run.
- Names: format, order across second, day and year boundaries, non-UTC `TZ` (AC-08). Fixed `now` with `<name>` or `<name>.partial` taken, empty and filled: new name, old one unchanged (AC-29).
- Refused caller in a dry run: "archive permissions" is "not determined", the caller is the error, exit 1. Also for root when database and process have the same uid but the base does not (root-owned database, base of the server's user).
- `on_stage(Reserved)` and `on_stage(BeforeRename)` place a dangerous link: refused, nothing left (R-01). The error says that the unfinished snapshot was removed, not "nothing was written"; with an undeletable `.partial` it says where it is left (D-096). A plan refusal ends with "nothing was written", once.
- `HOME` through a link: `on_stage(DatabaseWritten)` moves `.partial` away and puts a link to a directory with files of the same names in its place, then `Env::sync_dir` fails: those files stay, and `undo` reports "its directory was replaced". With two path forms in `created` they would be deleted.
- `sync_dir` fails before and after the rename; `free_space` fails, is one byte short, is exact (AC-41, AC-42, AC-47).
- A parallel run removes `archive/<slug>` between the two creations. N parallel processes with `archive` missing (AC-37).
- SIGKILL during index copy and database copy; the next run succeeds and leaves `.partial` alone (AC-29).
- `strace` of the binary: files, `vector/`, `.partial`, `archive`, `HOME`, rename, `archive/<slug>`, output, in this order.
- `test_vector_as_plain_file` (D-087): the dry run gives exit 0 with "vector directory", "index files are regular files" and "free space" as `ok`; the real run gives exit 0, an empty `vector/`, the damage warning and a database that opens. `bytes_needed` counts 0 for the index.
- `test_bytes_needed` passes `&store.db_path, &store.vector_dir`; the results do not change. The texts of the guard do not change either.
- Linked `unimatrix.db` with a large `-wal` beside the target: counted.
- Test base is always `<tmp>/.unimatrix`.
- Seed, save the index, `snapshot --slug`, `eval run`: seeded entries found (AC-36).

Size: under 400 lines. If it grows past that, move the output to `snapshot/plan_output.rs`.
