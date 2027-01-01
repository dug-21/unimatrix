# C1 cli-dispatch: `snapshot.rs`, `main.rs`

## Purpose

Arguments, mode selection, local mode with its `--out` guards (ADR #6529), and the copy sequence both modes share.

## `main.rs` (must not grow)

- Replace the variant `Snapshot { out }` and its doc comment by `Snapshot(unimatrix_server::snapshot::SnapshotArgs)`. No doc comment on the variant: clap then takes `about`/`long_about` from the doc comment of `SnapshotArgs`.
- Dispatch arm: `Some(Command::Snapshot(args)) => unimatrix_server::snapshot::run(cli.project_dir.as_deref(), &args)`.
- `export --slug` and `import --slug` help, in place, same number of lines or fewer: "the base is `$HOME/.unimatrix`; `--project-dir` does not select it". Keep the substrings `--project-dir`, `in-container`, `not a registered` and, for `import`, `README`: `main_tests.rs` asserts them. The assertion messages there that say "derived from --project-dir" are corrected in place.
- `main_tests.rs`: `test_snapshot_command_parsed` matches `Command::Snapshot(args)` and compares `args.out` with `Some(..)`. Same line count.

## `SnapshotArgs`

```
/// doc comment = help text (moved from main.rs), must state:
///   - all tables; input for `eval scenarios` / `eval run`; may run while the server runs
///   - the NFR-07 sensitivity WARNING, unchanged
///   - --slug: snapshot of one project, written to $HOME/archive/<slug>/<UTC time>/ (container: /data/archive/...),
///     path printed on stdout; the location is fixed
///   - with --slug, --project-dir selects neither the store nor the archive; it must exist
#[derive(Debug, clap::Args)]
#[command(group(ArgGroup::new("target").required(true).multiple(false).args(["out", "slug"])))]
pub struct SnapshotArgs {
    #[arg(long)]                    pub out: Option<PathBuf>,   // "nothing may exist at this path"; conflicts with --slug
    #[arg(long)]                    pub slug: Option<String>,
    #[arg(long, requires = "slug")] pub dry_run: bool,          // "show plan and checks, write nothing"
}
```

Do not use `#[group(required, ...)]` on the struct: the derived group contains every field, also `dry_run`.

## `run`

```
pub fn run(project_dir, args) -> Result<(), Box<dyn Error>>:
    match (args.out, args.slug, args.dry_run):
        (Some(out), None, false) -> run_snapshot(project_dir, out)
        (None, Some(slug), dry)  -> slug::run_slug(project_dir, slug, dry, &Env::for_process(..))
                                        .map_err(|e| Box::new(Failure(e.to_string())))
        _ -> Err("use either --slug <slug> or --out <path>; --dry-run needs --slug")
```

`Failure(String)` **[internal]**: `Display` and `Debug` both write the text as it is, because `main` prints the `Debug` form. Only slug mode is wrapped; local mode keeps today's presentation (FR-36).

`Env::for_process`: see `slug-mode.md`.

## Shared copy sequence **[internal]**

Slug-mode steps 9 to 11 and local-mode step 7.

```
pub(super) struct CopyJob<'a> { source_db, source_vector, db_out, vector_out: &'a Path, open: OpenMode,
                                retry: &'a RetryPolicy, on_stage: &'a dyn Fn(Stage) }

pub(super) fn copy_store(job, created: &mut Created) -> Result<IndexOutcome, Box<dyn Error>>:
    // vector_out exists, was made by this run and is empty. db_out is absolute and resolved.
    index = IndexCopy::new(job.source_vector, job.vector_out, job.retry)
    index.copy(created)?                               // index first (ADR-004)
    on_stage(IndexCopied)
    created.sidecars_of(db_out)?                       // before the database exists
    created.file(db_out)?                              // create_new, 0600; handle dropped before SQLite opens it
    block_export_sync(write_copy(source_db, db_out, open))?
    on_stage(DatabaseWritten)
    let mut mappings = None
    if index.has_copy():
        block_export_sync(async { mappings = Some(vector_mappings(db_out).await); Ok(()) })?
    index.compare(mappings, created)                   // may copy the index again
```

## Local mode

`run_snapshot` and `run_snapshot_with_base` keep their signatures. Both call the private

```
fn run_snapshot_inner(project_dir, out, base_dir: Option<&Path>, free_space: &dyn Fn(&Path) -> io::Result<u64>)
```

with `&|dir| fs2::available_space(dir)`; tests pass their own closure (D-110). Order:

```
had_vector_dir = resolve_paths(project_dir, base_dir) is Ok and its vector_dir exists     // before anything is created
paths = project::ensure_data_directory(project_dir, base_dir)?      // unchanged; dangling `vector` text from C10
active_db = canonicalize(paths.db_path)                             // unchanged text
out_resolved = canonicalize_or_parent(out)?                         // empty parent now means "."
if active_db == out_resolved -> existing refusal
out_parent = out.parent(), "" -> "."                                // the literal parent, as today
refuse_project_directory(out_parent, &paths)?                       // unchanged
written = had_vector_dir ? "nothing was written" : "only the missing directory '<vector_dir>' was created"   // D-103
if exists(out)? -> Err("snapshot --out: '<out>' already exists\n  {written}; choose a new path for --out")
                                                                    // lstat: file, empty file, directory, any link (AC-16, AC-17)
names = index_copy::find_files(&paths.vector_dir)?                  // refuses unsafe files only
out_dir = canonicalize(out_parent)?
db_out = out_dir.join(out.file_name())                              // absolute: "file:x" is no URI, "?" is literal
vector_out = out_dir.join("vector")

// Free space (D-110, ADR-005 #6552): after the refusals that only read, before `created` has an entry
counted = names without those whose symlink_metadata(vector_dir/name) is PermissionDenied     // see below
needed = plan::bytes_needed(&paths.db_path, &paths.vector_dir, &counted)                      // io::Result, passed on
if let Some(refusal) = plan::space_refusal(&out_dir, needed, free_space)
    -> Err("snapshot --out: {refusal}\n  {written}")

created = Created::new()
create_vector_dir(vector_out, &written, &mut created)              // created.dir; texts "already exists" (with {written}, D-104) / "failed to create"
result = refuse_linked_project(vector_out, &paths)
           .and_then(|()| copy_store(CopyJob{ .., open: ReadOnlyOrFallback, retry: &RetryPolicy::default(), on_stage: &|_| () }, &mut created))
match result:
    Err(e)      -> return Err(created.undo(e))
    Ok(outcome) -> outcome.warn(stderr)
eprintln "snapshot written to <out>"                                // unchanged, `out` as given
```

- `canonicalize_or_parent`: only change is `parent == ""` -> `"."` (AC-18). `out_resolved` differs from `db_out` only if `out` is a link; that case is refused before `db_out` is used.
- `exists` stays in `snapshot.rs`; `index_copy.rs` uses it through `super`.
- Not here: `.partial`, sync, caller, archive checks, `dry_run` (FR-37). The free-space check **is** here (D-110), but nothing predicts its result: `--dry-run` with `--out` is a usage error (D-108).
- `counted`: a `vector` that exists but cannot be searched is damage in local mode: exit 0, empty `vector/`, warning (R-11.3, D-027). `find_files` then returns the metadata name, and `bytes_needed` would fail with `PermissionDenied` and refuse the snapshot. The copy cannot read such a file either, so it takes no space. Any other error still refuses (D-061). The filter is not in `bytes_needed`, so slug mode does not change.
- An existing `vector` beside `--out` is found by `create_vector_dir`, after the space check. With both faults the space is reported first.
- `refuse_project_directory`, `refuse_linked_project`: unchanged (FR-38).
- The text "the snapshot is incomplete; delete ..." goes away: `undo` cleans up.
- Module docs: update the invariants (created by us, 0600; two modes; pointer to ADRs #6529 and vnc-051).

## Error handling

| Failure | Result |
|---|---|
| Too little free space, or an amount that cannot be determined | `Err` with the text of `space_refusal` and `{written}`; nothing at `--out` |
| Before `created.dir` | `Err`, nothing to undo. `ensure_data_directory` may have created the hash directory, as today |
| `created.dir`, scan, write failure, database failure | `undo(cause)` |
| Damaged or missing index | Warning, `Ok` |

## Existing tests that change (AC-22)

| Test | Change |
|---|---|
| `test_failed_vacuum_leaves_no_vector_directory` | Refused with "already exists"; the file and directory count assertions stay |
| `test_failed_copy_says_what_to_delete` | Non-root: success, empty `vector/`. Rename to what it now tests |
| `test_snapshot_without_index_files` | Metadata without its files: empty `vector/` instead of one file |
| `test_snapshot_command_parsed` | `SnapshotArgs` |

`Project` in `snapshot_tests.rs` becomes `pub(super)`, with its methods, for the new test files.

## Size

`snapshot.rs`: 458 lines as built; the free-space check adds about 20. The limit is 500 (#6020), so the check itself stays in `snapshot/plan.rs`.

## Key test scenarios

- Parser through a small test-only `Parser` around `SnapshotArgs`: `--out`, `--slug`, both, neither, `--slug --dry-run`, `--out --dry-run`, `--dry-run` alone. Exit code 2 from the binary, tree unchanged (AC-06, AC-34). `run` refuses the same combinations itself.
- `snapshot --help`, `export --help`, `import --help` (AC-24, AC-39).
- `--out`: file, empty file, directory, link, dangling link, link to another project's missing `unimatrix.db` (AC-16, AC-17); names `s.db`, `file:x.db?mode=memory`, `a%20b?.db` write the literal file (AC-18, R-07).
- Failure in each stage, then the same command succeeds; unrelated neighbours and existing `<out>-wal` survive (AC-19).
- Free space (AC-42, R-12.6), through `run_snapshot_inner`: `needed - 1` refused with both amounts, `needed` accepted, `free_space` returns `Err` refused. Each refusal leaves nothing at `--out`, and the closure is called with the resolved directory of `--out`, also for a bare file name. The same `--out` then succeeds with enough space. The amount includes a large `-wal`.
- The text ends with "nothing was written", or names the `vector` directory if this run created it (D-103).
- Built binary with `--out` on a small tmpfs: refused before anything is created there.
- Project `vector` with mode 0000, non-root: still exit 0, empty `vector/`, warning. `vector` as a plain file: the same.
- Local mode with an unreadable neighbour, a loose `~/archive`, as root: no new refusal; stdout empty (R-14).
- A slug refusal printed by the binary contains real line breaks, not `\n`.
