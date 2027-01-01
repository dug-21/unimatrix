# vnc-051 Implementation Brief: `unimatrix snapshot --slug`

GH issue: #1245. The PR closes #1245, #1194 and #1204, and only refs #1190.

## Source Document Links

| Document | Path |
|----------|------|
| Scope | product/features/vnc-051/SCOPE.md |
| Scope Risk Assessment | product/features/vnc-051/SCOPE-RISK-ASSESSMENT.md |
| Decision Register (binding) | product/features/vnc-051/DECISIONS.md |
| Architecture | product/features/vnc-051/architecture/ARCHITECTURE.md |
| ADR Index | product/features/vnc-051/architecture/ADR-INDEX.md |
| Specification | product/features/vnc-051/specification/SPECIFICATION.md |
| Risk Strategy | product/features/vnc-051/RISK-TEST-STRATEGY.md |
| Alignment Report | product/features/vnc-051/ALIGNMENT-REPORT.md |
| Acceptance Map | product/features/vnc-051/ACCEPTANCE-MAP.md |

This brief summarises. Exact behaviour is in the specification (FR-01 to FR-40, AC-01 to AC-51); exact mechanism in the architecture and ADRs.

## Component Map

| Component | Tier | Pseudocode | Test Plan |
|-----------|------|-----------|-----------|
| C1 cli-dispatch (`snapshot.rs`, `main.rs`) | hard | pseudocode/cli-dispatch.md | test-plan/cli-dispatch.md |
| C2 slug-mode (`snapshot/slug.rs`) | hard | pseudocode/slug-mode.md | test-plan/slug-mode.md |
| C3 store-protection (`snapshot/guards.rs`) | hard | pseudocode/store-protection.md | test-plan/store-protection.md |
| C4 files (`snapshot/files.rs`) | hard | pseudocode/files.md | test-plan/files.md |
| C5 database-copy (`snapshot/database.rs`) | hard | pseudocode/database-copy.md | test-plan/database-copy.md |
| C6 index-copy (`snapshot/index_copy.rs`) | hard | pseudocode/index-copy.md | test-plan/index-copy.md |
| C7 saved-index-check (`unimatrix-vector`) | hard | pseudocode/saved-index-check.md | test-plan/saved-index-check.md |
| C8 server-user (`http/state_owner.rs`) | hard | pseudocode/server-user.md | test-plan/server-user.md |
| C9 slug-resolution (`projects/slug_store.rs`) | hard | pseudocode/slug-resolution.md | test-plan/slug-resolution.md |
| C10 dangling-link-error (`state_dirs.rs`, GH #1204) | hard | pseudocode/dangling-link-error.md | test-plan/dangling-link-error.md |
| C11 docs | routine | pseudocode/docs.md | test-plan/docs.md |
| C12 container-proof | hard | pseudocode/container-proof.md | test-plan/container-proof.md |

### Cross-Cutting Artifacts (populated during Stage 3a)

| Artifact | Path | Consumed By |
|----------|------|-------------|
| Pseudocode Overview | pseudocode/OVERVIEW.md | Stage 3b (all agents), Gate 3a |
| Test Strategy + Integration Plan | test-plan/OVERVIEW.md | Stage 3c (tester), Gate 3a, Gate 3c |

### Build Order

1. C7, C9, C10, C8 (independent).
2. C4, C5, C3, C6.
3. C1 (local mode on the shared parts, existing tests pass), then C2.
4. C11, C12.

The moves out of `snapshot.rs` and `persistence.rs` come first, as pure moves with existing tests passing, before behaviour changes.

## Goal

An operator snapshots one project's store from a running container with one command, without stopping the server and without writing into any project's store. Each run creates a new self-contained directory `$HOME/archive/<slug>/<UTC-timestamp>/` (`unimatrix.db`, `vector/`), and `--dry-run` shows what would happen. The snapshot hardening items of #1194 and #1204 are closed in both modes.

## Resolved Decisions

| Decision | Resolution | Source | ADR (Unimatrix ID) |
|----------|------------|--------|--------------------|
| Archive location and names | `base.parent()/archive/<slug>/<YYYYMMDDTHHMMSS.mmmZ>`; `--project-dir` selects nothing, but a nonexistent one is refused; exclusive `.partial` reservation | D-005, D-006, D-014, D-024, D-080 | ADR-001 (#6521) |
| Store protection | One read-only check that resolves missing link targets, run three times; refuses when it cannot look (in other stores only link loops are skipped; any other error refuses), or when the archive is writable by others or unusable, also a `HOME` without write access when `archive` must be created; repair commands only for the store base, `archive` and directories under them; one that is itself a link does not count; none if the `HOME` path contains a link | D-003, D-018, D-035, D-036, D-041, D-046, D-050, D-057, D-059, D-062, D-071, D-076, D-081, D-089, D-098, D-116 | ADR-002 (#6554) |
| Caller and root | Root switches to the owner of the store's database (link target), or of the store base if the database cannot be examined, with no further fallback; no chown; other callers refused | D-039, D-055, D-064, D-065, D-068, D-070, D-077 | ADR-003 (#6543) |
| Index copy and check | Index before database; checked with the rules of `load`; counts searchable entries; unusable gives empty `vector/` and a warning | D-016, D-022, D-023, D-027, D-032, D-049, D-053, D-054, D-060, D-061, D-066 | ADR-004 (#6526) |
| Files and publication | `create_new` 0600, list of created paths for cleanup (SQLite itself deletes an existing `<out>-journal` or `<out>-wal`), sync, rename without replacing, free-space refusal in both modes | D-009, D-037, D-038, D-043, D-051, D-110, D-117 | ADR-005 (#6552) |
| Dry run | The planning phase of the real run; slug mode only; never opens the database; after a refused caller the permission checks are "not determined" | D-028 to D-031, D-034, D-042, D-052, D-090 | ADR-006 (#6536) |
| `VACUUM INTO` and `--out` guards | Rules for both modes; `--out` guards kept. Supersedes #6416 | D-008, D-019, D-026 | nan-007 ADR-001 (#6529) |
| Local mode | Unchanged except AC-12 to AC-20, AC-27 and the free-space check (AC-42); no `.partial`, sync or caller check | D-008, D-033, D-040, D-044, D-110 | #6529 |
| #1190 identity check | Out; refs only | D-002 | none |
| Design-review gate | Approved. Limits on D-064 accepted (the root-owned-base case suggests running without `-u 0`); behaviour added after scope approval accepted as one batch | D-067 to D-069 | none |
| Index without checksums | Support stays | D-073 | ADR-004 (#6526) |
| Docs additions | Busybox delete command (image has no `rm`), which repair for a root-owned store, eval baselines need the project's config | D-072 | none |
| Repair for a root-owned store (docs) | `chown -hR` on the store directory is the only repair, and it keeps the store; `project delete` + `project register` is not given as a repair | D-075, D-084 | none |
| Container evidence | `just docker-smoke` before merge, cited at Gate 3c with its commit | D-047 | none |

## Files to Create/Modify

Paths are under `crates/unimatrix-server/src/` unless given in full.

| File | Change |
|------|--------|
| `snapshot.rs` | `SnapshotArgs`, `run` dispatch, local mode and its guards; index and database code moves out |
| `snapshot/slug.rs` (new) | `plan()`, `execute()`, naming, reservation, rename, dry-run output |
| `snapshot/guards.rs` (new) | Link resolver, `check()`, refusal and repair texts |
| `snapshot/files.rs` (new) | Private creation, `Created` list, cleanup, sync, rename without replacing |
| `snapshot/database.rs` (new) | Open modes, `VACUUM INTO`, read the copied `vector_map` |
| `snapshot/index_copy.rs` (new) | Source checks, copy, retry, comparison, warnings |
| `main.rs` | `Snapshot(SnapshotArgs)`; help of `export --slug`/`import --slug` (base comes from `HOME`); must not grow |
| `main_tests.rs` | Adjust `test_snapshot_command_parsed` in place; must not grow |
| `snapshot_tests.rs` | Local-mode and parser tests; `Project` helper to `pub(super)` |
| `snapshot/{slug,guards,index_copy}_tests.rs` (new) | Slug-mode tests |
| `projects/slug_store.rs` | `find_slug_store`, `base`/`slug` fields, corrected error texts |
| `http/state_owner.rs` | Store owner through links, caller check, user switch |
| `client_bundle/tokens_cli.rs` | `rfc3339` to `pub(crate)` |
| `client_bundle/mod.rs` | `mod tokens_cli` is private: re-export `rfc3339` as `pub(crate)` |
| `crates/unimatrix-engine/src/state_dirs.rs` | Dangling-link error names path and missing target |
| `crates/unimatrix-vector/src/saved_index.rs` (new), `dump_check.rs`, `persistence.rs`, `metadata.rs` | Public saved-index check sharing its rules with `load` |
| `crates/unimatrix-vector/src/lib.rs` | `mod saved_index;` and re-exports of `SavedIndex` and `names_other_directory` |
| `product/test/infra-001/scripts/snapshot-slug-lib.sh` (new) | Container gate; name must not contain "smoke" |
| `product/test/infra-001/scripts/docker-http-posture-smoke.sh` | Source, teardown, call; stay at 500 lines |
| `justfile` | New `docker-smoke` recipe (Linux) |
| `docs/client-setup.md`, `README.md`, `docs/testing/eval-*.md`, `product/test/ass-098/README.md`, `CHANGELOG.md` | AC-23 to AC-26 |

`export.rs` is not modified.

## Data Structures

```rust
#[derive(clap::Args)] pub struct SnapshotArgs { pub out: Option<PathBuf>, pub slug: Option<String>, pub dry_run: bool }
// required exclusive group of out/slug; dry_run requires slug

pub(super) struct Env<'a> { base_dir: Option<&'a Path>, stdout: RefCell<&'a mut dyn Write>, retry: RetryPolicy,
    on_stage: &'a dyn Fn(Stage), free_space: &'a dyn Fn(&Path) -> io::Result<u64>,
    sync_dir: &'a dyn Fn(&Path) -> io::Result<()> }
enum Stage { Reserved, IndexCopied, DatabaseWritten, BeforeRename }
struct Plan { resolved: Option<(SlugStorePaths, ArchivePaths)>, index_files: Vec<String>, guards: Vec<Guard> }
pub(super) struct ArchivePaths { archive, slug_dir, partial, finished: PathBuf }
pub(super) struct Guard { pub name: &'static str, pub refusal: Option<String> }
struct Unreadable { dir: PathBuf, error: io::Error }
enum OpenMode { ReadOnly, ReadOnlyOrFallback }              // slug mode: ReadOnly only
struct RetryPolicy { every, settled_after, give_up_after: Duration }  // 500 ms, 1 s, 10 s
enum IndexOutcome { Kept { verified: bool, searchable: usize, listed: usize }, Unusable(String), NoIndex }
pub struct SavedIndex;                                       // unimatrix_vector
SlugStorePaths { db_path, vector_dir, base: PathBuf, slug: ProjectSlug }  // base, slug new
enum SlugStoreError { Refused(ServerError), CannotExamine { store: SlugStorePaths, error: io::Error } }
enum CallerRefusal { NotServerUser { required: StateOwner }, OwnersDiffer { database: StateOwner, base: StateOwner } }
```

## Function Signatures

```rust
pub fn run(project_dir: Option<&Path>, args: &SnapshotArgs) -> Result<(), Box<dyn Error>>
pub fn run_snapshot(project_dir: Option<&Path>, out: &Path)                 // existing; run_snapshot_with_base too
pub(super) fn run_slug(project_dir: Option<&Path>, slug: &str, dry_run: bool, env: &Env) -> Result<(), Box<dyn Error>>
fn plan(..) -> Result<Plan, Box<dyn Error>>          // Err only for failures that are no guard
fn execute(plan: Plan, env: &Env) -> Result<PathBuf, Box<dyn Error>>
pub(super) fn check(paths: &ArchivePaths, base: &Path, owner: StateOwner, caller_refused: bool) -> Vec<Guard>
    // guards "store protection", "archive permissions" (absent if caller_refused); checks 2 and 3 pass false
fn resolve_missing_ok(path: &Path) -> Result<Option<PathBuf>, Unreadable>   // None = link loop
fn bytes_needed(db: &Path, vector_dir: &Path, index_files: &[String]) -> io::Result<u64>
fn repair(dir: &Path, base: &Path, commands: &str) -> Option<String>        // None outside base and archive; one that is itself a link does not count; None if the HOME path contains a link (D-089, D-098, D-116)
Created::{dir, shared_dir, file, sidecars_of, undo}  // undo(self, cause: Box<dyn Error>) -> Box<dyn Error>
fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()>
fn sync_dir(dir: &Path) -> io::Result<()>
async fn write_copy(source: &Path, out: &Path, open: OpenMode) -> Result<(), Box<dyn Error>>
async fn vector_mappings(db: &Path) -> Result<Vec<(u64, u64)>, sqlx::Error>
SavedIndex::check(metadata: &str, graph: &Path, data: &Path, config: &VectorConfig) -> Result<SavedIndex>
SavedIndex::{points(&self) -> usize, verified(&self) -> bool, searchable(&self, Vec<(u64, u64)>) -> usize}
pub fn names_other_directory(metadata: &str) -> bool                        // unimatrix_vector
StateOwner::of_path(path: &Path) -> io::Result<Self>                         // follows links
StateOwner::assume(self) -> Result<(), ServerError>                          // plus uid(), gid()
fn check_caller(database: StateOwner, base: StateOwner, euid: u32) -> Result<StateOwner, CallerRefusal>
pub(crate) fn find_slug_store(paths: &ProjectPaths, raw_slug: &str) -> Result<SlugStorePaths, SlugStoreError>
pub(crate) fn resolve_slug_store(paths: &ProjectPaths, raw_slug: &str) -> Result<SlugStorePaths, ServerError>  // signature unchanged
pub fn missing_link_target(path: &Path) -> Option<io::Error>                 // state_dirs.rs
```

Smoke: `snapshot_slug_gate`, `snapshot_slug_teardown`. Recipe: `docker-smoke: bash scripts/ci/gate-run.sh docker-smoke env -u IMAGE bash product/test/infra-001/scripts/docker-http-posture-smoke.sh`.

## Slug-Mode Flow

`plan()` only reads: resolve store (`resolve_paths`, `find_slug_store`), caller check and user switch, source index checks, path guards, free space. Guards are all collected; `--dry-run` prints them and stops. `execute()`: first refusal is the error; create `archive`/`<slug>` (0700) and `<ts>.partial`; guard check 2; copy index; `VACUUM INTO` a pre-created 0600 file; compare and re-copy index if needed; sync; guard check 3; rename; sync `archive/<slug>`; print the path (only stdout line). Failure before the rename calls `Created::undo`; after it the snapshot stays.

## Constraints

- No `SqlxStore::open()` on source or snapshot; read `vector_map` through a raw read-only connection.
- Dispatched before tokio, bridged by `block_export_sync`.
- One base derivation, one join site, one validation edge for slugs (ADR #5693); existence gate before any database open (ADR #5694).
- Never remove recursively a directory the command did not create; cleanup never follows links.
- Give SQLite an absolute path; files 0600 and directories 0700 from creation, under any umask (pattern #6506).
- Keep index read errors (damage, warning) apart from write errors (failure); `std::io::copy` does not.
- Warnings use `writeln!` to stderr, not `tracing`.
- The user switch is process-wide: test in the container or a child process.
- Test store bases must be nested in the temp dir (`<tmp>/.unimatrix`), or the archive lands in shared `/tmp/archive`.
- `ensure_data_directory`: only the error text changes. `VectorIndex::load` behaviour must not change.
- Regression test for `VACUUM INTO` mode and no-write-through on the bundled SQLite, through sqlx (not yet checked through sqlx).
- Production files 500 lines, test files 1,000; no new `approved_raises` entry.
- Extend existing test infrastructure; CI runs only through `just`.

Existing tests that change: `test_snapshot_command_parsed`, `test_failed_vacuum_leaves_no_vector_directory`, `test_failed_copy_says_what_to_delete`, `test_snapshot_without_index_files` (reasons in ARCHITECTURE.md).

## Delivery Notes

1. `just docker-smoke` does not exist yet and must be created. Its output is cited at Gate 3c, from a commit no older than the last code change.
2. The AC-41 `strace` test fails, never skips, where `strace` is missing.
3. `--dry-run` runs on the real cloud volume before the first ass-115 snapshot.
4. The AC-49 `strace` test also fails, never skips, where `strace` is missing, and runs as root.
5. D-076 (any error but a link loop in another store refuses) is tested only through `RISK-TEST-STRATEGY.md`, not by AC-46.


## Delivery Evidence

Container ACs are proven by `just docker-smoke` on an image built from the working tree, run before merge. Gate 3c cites its output (with `ALL GATES PASSED`; skipped is not a pass) **with the commit it was built from**, next to `just t1-evidence`. That commit is no older than the last code change. It is not part of `ci-pr` or T1. `release.yml` needs no change.

The `just docker-smoke` run must cover (ARCHITECTURE.md C12; scenarios per the "Image" text of each AC in the specification):

| Item | What the run shows |
|------|--------------------|
| AC-01, AC-30 | Snapshot of a served project as the default user, with and without `--project-dir` |
| AC-10 (d) | Store bind-mounted at `archive` or `archive/<slug>` is refused (where mounts are allowed; otherwise a store placed at that path) |
| AC-15 | File and directory modes under `docker exec` |
| AC-21 | Root run, then default-user run; owners; no hash store created |
| AC-38 | After a root run with the server stopped, the server starts and writes |
| AC-43, AC-44 | Caller refusals and owner mismatch; the printed `chown -hR` works |
| AC-45 | Every image case: foreign owner at both levels, root-owned `archive` and `archive/<slug>` |
| AC-46 | Unreadable directories as default user and with `-u 0`; the printed `chown -h` works |
| AC-32, B-11 (D-079) | Accepted `--dry-run`: plan shown, exit 0, nothing written |
| AC-23 (D-079) | The commands in `docs/client-setup.md`, as written apart from container and volume names: snapshot, dry run, repairs, busybox deletion of snapshots and `.partial` directories |

## Dependencies

No new external dependency (`nix` features `fs`/`user`, `fs2`, `clap`, sqlx-bundled SQLite 3.46.0 already present). Crates: `unimatrix-server`, `unimatrix-engine`, `unimatrix-vector`. Image keeps `HOME=/data` and its non-root user. Ships before #1229. Follow-up #1246.

## NOT in Scope

- Database identity in index metadata (#1190).
- Host retrieval command or documented `docker cp` route.
- Retention or pruning of the archive.
- Operator-chosen path in slug mode; links to relocate the archive.
- Scheduled snapshots; live per-slug backup/restore (#1220).
- Server saving its index on request (#1246); embedding during a snapshot.
- Container detection.
- Closing the accepted gaps: `--out` gaps of #6529; store under another `HOME` or link created between check and write (D-035); local-mode SIGKILL leftovers (D-033, D-040).
- Correcting mode or owner of an existing `archive` or unreadable directory.

## Alignment Status

Design-review approved (D-067); D-068 to D-081 are folded in. No variances or gaps are open.

| ID | Item | Resolution |
|----|------|------------|
| V-1 | Two limits on D-064 (FR-16, AC-43, AC-44) | Accepted (D-068) |
| V-2 | Behaviour added after scope approval | Accepted as one batch (D-069) |
| W-1 | Specification AC-23 omissions | Addressed in AC-23 |
| W-2 | ADR fallback owner for the root switch | Dropped: root refuses instead (D-070, ADR #6543) |
| W-3 | Link loops in other stores | Skipped; stated in FR-13 and AC-46 (D-071) |
| W-4 | D-063 lists superseded ADR IDs | D-074 sets the ADR set; ADR-002 (#6554) and ADR-006 (#6536) were re-stored after it, and ADR-INDEX.md is current |
| W-5 | `just docker-smoke` is manual | Delivery note 1 |
