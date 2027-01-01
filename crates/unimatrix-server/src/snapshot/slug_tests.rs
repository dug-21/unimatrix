//! Tests of `snapshot --slug` through [`Env`] (vnc-051 C2). The binary is tested in
//! `tests/snapshot_slug_*.rs`.
//!
//! Tests with reduced modes or small filesystems need a normal user with `sudo -n`; they never
//! skip.

use std::cell::{Cell, RefCell};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use tempfile::TempDir;
use unimatrix_store::{PoolConfig, SqlxStore};
use unimatrix_vector::{VectorConfig, VectorIndex};

use super::super::index_copy::tests::SHORT;
use super::super::plan::bytes_needed;
use super::super::tests::fill_store;
use super::*;
use crate::export::block_export_sync;
use crate::projects::slug_store::find_slug_store;
use crate::test_support::ran_with_umask_0;

#[path = "slug_server_tests.rs"]
mod with_server;

/// A `HOME` with the store `acme`, which is the source, and the directory `beta`.
struct Home {
    /// Canonical. Holds `HOME`, the project directory and what a test adds.
    root: PathBuf,
    home: PathBuf,
    base: PathBuf,
    archive: PathBuf,
    slug_dir: PathBuf,
    project: PathBuf,
    mounts: RefCell<Vec<PathBuf>>,
    _tmp: TempDir,
}

impl Home {
    fn new() -> Self {
        let home = Self::without_store();
        let store = home.base.join("acme");
        fs::create_dir_all(store.join("vector")).unwrap();
        fill_store(&store.join("unimatrix.db"), &store.join("vector"));
        home
    }

    fn without_store() -> Self {
        assert!(
            !nix::unistd::geteuid().is_root(),
            "permissions mean nothing as root; run the tests as a normal user"
        );
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let (home, project) = (root.join("home"), root.join("project"));
        fs::create_dir_all(home.join(".unimatrix/beta")).unwrap();
        fs::create_dir(&project).unwrap();
        Home {
            base: home.join(".unimatrix"),
            archive: home.join("archive"),
            slug_dir: home.join("archive/acme"),
            root,
            home,
            project,
            mounts: RefCell::new(Vec::new()),
            _tmp: tmp,
        }
    }

    /// Both archive levels exist and hold a file of someone else.
    fn with_archive(self) -> Self {
        fs::create_dir_all(&self.slug_dir).unwrap();
        for dir in [&self.archive, &self.slug_dir] {
            set_mode(dir, 0o700);
            fs::write(dir.join("unrelated"), "unrelated").unwrap();
        }
        self
    }

    /// The error, or the path that was printed. After an error nothing was printed.
    fn run(&self, hooks: Hooks) -> Result<PathBuf, String> {
        let (result, stdout) = self.run_as(false, hooks);
        match result {
            Ok(()) => Ok(PathBuf::from(stdout.strip_suffix('\n').unwrap())),
            Err(e) => {
                assert_eq!(stdout, "", "{e}");
                Err(e)
            }
        }
    }

    fn run_as(&self, dry_run: bool, hooks: Hooks) -> (Result<(), String>, String) {
        let mut stdout = Vec::new();
        let result = self.run_to(&mut stdout, dry_run, hooks);
        (result, String::from_utf8(stdout).unwrap())
    }

    fn run_to(&self, out: &mut dyn Write, dry_run: bool, hooks: Hooks) -> Result<(), String> {
        run_slug(
            Some(&self.project),
            "acme",
            dry_run,
            &hooks.env(&self.base, out),
        )
        .map_err(|e| e.to_string())
    }

    /// Mount a tmpfs at `dir` that holds `kib` KiB and belongs to the caller.
    fn mount(&self, dir: &Path, kib: u64) {
        let meta = fs::metadata(&self.root).unwrap();
        let options = format!("size={kib}k,mode=700,uid={},gid={}", meta.uid(), meta.gid());
        sudo(&["mount", "-t", "tmpfs", "-o", &options, "tmpfs"], dir);
        self.mounts.borrow_mut().push(dir.to_path_buf());
    }

    fn slug_paths(&self) -> SlugStorePaths {
        let paths = crate::project::resolve_paths(Some(&self.project), Some(&self.base)).unwrap();
        find_slug_store(&paths, "acme").unwrap()
    }

    fn db(&self) -> PathBuf {
        self.base.join("acme/unimatrix.db")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        for dir in self.mounts.borrow().iter() {
            let _ = Command::new("sudo")
                .args(["-n", "umount"])
                .arg(dir)
                .status();
        }
        for dir in [&self.home, &self.archive, &self.slug_dir] {
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
    }
}

/// The parts of [`Env`] that tests replace.
struct Hooks<'a> {
    retry: RetryPolicy,
    on_stage: &'a dyn Fn(Stage),
    free_space: &'a dyn Fn(&Path) -> io::Result<u64>,
    sync_dir: &'a dyn Fn(&Path) -> io::Result<()>,
}

impl Default for Hooks<'_> {
    fn default() -> Self {
        Hooks {
            retry: SHORT,
            on_stage: &|_| (),
            free_space: &|dir| fs2::available_space(dir),
            sync_dir: &sync_dir,
        }
    }
}

impl<'a> Hooks<'a> {
    fn env(self, base: &'a Path, stdout: &'a mut dyn Write) -> Env<'a> {
        Env {
            base_dir: Some(base),
            stdout: RefCell::new(stdout),
            retry: self.retry,
            on_stage: self.on_stage,
            free_space: self.free_space,
            sync_dir: self.sync_dir,
        }
    }
}

fn sudo(args: &[&str], path: &Path) {
    let status = Command::new("sudo")
        .arg("-n")
        .args(args)
        .arg(path)
        .status()
        .expect("sudo must start");
    assert!(status.success(), "needs passwordless sudo");
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Path, mode, link target and content of everything under `dir`, if it exists.
fn tree(dir: &Path) -> Vec<(PathBuf, u32, Option<PathBuf>, Vec<u8>)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(path) = todo.pop() {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let content = if meta.is_file() {
            fs::read(&path).unwrap()
        } else {
            Vec::new()
        };
        if meta.is_dir() {
            todo.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        }
        let link = fs::read_link(&path).ok();
        out.push((path, meta.mode(), link, content));
    }
    out.sort();
    out
}

/// The result of `sql` on `db`, opened read-only.
fn query<T>(db: &Path, sql: &str) -> T
where
    T: Send + Unpin + 'static,
    (T,): for<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow>,
{
    let result = RefCell::new(None);
    block_export_sync(async {
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(db)
            .read_only(true);
        let pool = sqlx::SqlitePool::connect_with(options).await?;
        *result.borrow_mut() = Some(sqlx::query_as::<_, (T,)>(sql).fetch_one(&pool).await?.0);
        pool.close().await;
        Ok(())
    })
    .unwrap();
    result.into_inner().unwrap()
}

/// The number of entries that vector search finds, on a copy of `snapshot`, because opening a
/// store changes it. Asserts that the database is intact.
fn searchable(snapshot: &Path) -> usize {
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("s.db");
    fs::copy(snapshot.join("unimatrix.db"), &db).unwrap();
    assert_eq!(query::<String>(&db, "PRAGMA integrity_check"), "ok");
    let count = Cell::new(0);
    block_export_sync(async {
        let store = std::sync::Arc::new(SqlxStore::open(&db, PoolConfig::default()).await?);
        let vector = snapshot.join("vector");
        let index = VectorIndex::load(store, VectorConfig::default(), &vector).await?;
        count.set((0..100).filter(|id| index.contains(*id)).count());
        Ok(())
    })
    .unwrap();
    count.get()
}

fn names_removed_partial(error: &str) {
    assert!(error.contains(".partial' was removed"), "{error}");
    assert!(!error.contains("nothing was written"), "{error}");
    assert!(!error.contains("cannot remove"), "{error}");
}

// --- Names and reservation ---

fn at(seconds: u64, millis: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(seconds * 1000 + millis)
}

#[test]
fn test_name_format_and_order() {
    // 2026-12-31T23:59:59Z: the end of a second, a minute, a day and a year.
    let end = 1_798_761_599;
    let times = [
        at(end - 86_400, 999),
        at(end - 60, 0),
        at(end, 0),
        at(end, 7),
        at(end, 999),
        at(end + 1, 0),
    ];
    let names = times.map(name_at);
    assert_eq!(names[3], "20261231T235959.007Z");
    assert_eq!(names[5], "20270101T000000.000Z");
    assert!(names.is_sorted_by(|a, b| a < b), "{names:?}");
    assert_eq!(
        name_at(at(0, 0) - Duration::from_secs(1)),
        "19700101T000000.000Z"
    );
}

/// A name that exists as an empty or filled directory, or that another run holds, stays as it is.
#[test]
fn test_final_name_taken() {
    let now = at(1_798_731_000, 123);
    let name = name_at(now);
    for (taken, filled) in [
        (name.clone(), false),
        (name.clone(), true),
        (format!("{name}.partial"), false),
        (format!("{name}.partial"), true),
    ] {
        let home = Home::new().with_archive();
        let taken = home.slug_dir.join(taken);
        fs::create_dir(&taken).unwrap();
        if filled {
            fs::write(taken.join("unimatrix.db"), "other").unwrap();
        }
        let before = tree(&taken);
        let mut stdout = Vec::new();
        let env = Hooks::default().env(&home.base, &mut stdout);
        let plan = plan(Some(&home.project), "acme", &env, now).unwrap();
        assert!(plan.resolved.as_ref().unwrap().1.finished.ends_with(&name));

        let finished = execute(plan, &env).unwrap();

        assert_ne!(finished, home.slug_dir.join(&name));
        assert!(tree(&taken) == before);
        assert_eq!(searchable(&finished), 4);
        assert_eq!(names(&home.slug_dir).len(), 3, "both and `unrelated`");
    }
}

#[test]
fn test_same_millisecond() {
    let home = Home::new();
    let now = at(1_798_731_000, 0);
    let (mut out, mut other_out) = (Vec::new(), Vec::new());
    let other_env = Hooks::default().env(&home.base, &mut other_out);
    let other = RefCell::new(None);
    let second = |stage| {
        if stage == Stage::Reserved {
            let plan = plan(Some(&home.project), "acme", &other_env, now).unwrap();
            *other.borrow_mut() = Some(execute(plan, &other_env).unwrap());
        }
    };
    let hooks = Hooks {
        on_stage: &second,
        ..Hooks::default()
    };
    let env = hooks.env(&home.base, &mut out);

    let first = execute(plan(Some(&home.project), "acme", &env, now).unwrap(), &env).unwrap();

    let second = other.borrow().clone().unwrap();
    assert_eq!(first, home.slug_dir.join(name_at(now)));
    assert_ne!(first, second);
    for snapshot in [first, second] {
        assert_eq!(searchable(&snapshot), 4);
    }
    assert_eq!(names(&home.slug_dir).len(), 2);
}

/// Another run that fails removes the levels it made while this one uses them.
#[test]
fn test_parent_removed_by_parallel_run() {
    let home = Home::without_store();
    let slug = ProjectSlug::try_from("acme").unwrap();
    let (stop, removed) = (AtomicBool::new(false), AtomicUsize::new(0));
    thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                if fs::remove_dir(&home.slug_dir).is_ok() {
                    removed.fetch_add(1, Ordering::Relaxed);
                }
                let _ = fs::remove_dir(&home.archive);
                thread::sleep(Duration::from_micros(50));
            }
        });
        let start = std::time::Instant::now();
        let mut results = Vec::new();
        // The two threads must meet, however the scheduler treats them.
        while (results.len() < 200 || removed.load(Ordering::Relaxed) < 200)
            && start.elapsed() < Duration::from_secs(30)
        {
            let mut created = Created::new();
            let mut archive =
                ArchivePaths::new(&home.base, &slug, &name_at(SystemTime::now())).unwrap();
            let result = reserve(&home.base, &slug, &mut archive, &mut created);
            let held = archive.partial.is_dir();
            let left = created.undo("the cause".into()).to_string();
            results.push((result.map_err(|e| e.to_string()), held, left));
        }
        stop.store(true, Ordering::Relaxed);
        for (result, held, left) in results {
            assert_eq!((result, held, left.as_str()), (Ok(()), true, "the cause"));
        }
    });
    assert!(removed.load(Ordering::Relaxed) >= 200, "no overlap");
}

/// AC-10 (c) and (e): links to the `.partial` or final path of one exact time, which do not exist.
#[test]
fn test_links_to_the_exact_target() {
    let now = at(1_798_731_000, 123);
    let home = Home::new();
    let mut stdout = Vec::new();
    let env = Hooks::default().env(&home.base, &mut stdout);
    let refusal = || {
        let plan = plan(Some(&home.project), "acme", &env, now).unwrap();
        refuse_if(&plan.guards).map_err(|e| e.to_string())
    };
    fs::create_dir(home.base.join("beta/vector")).unwrap();
    assert_eq!(refusal(), Ok(()));
    for target in ["", ".partial", "/vector/x", ".partial/unimatrix.db"] {
        let target = PathBuf::from(format!(
            "{}{target}",
            home.slug_dir.join(name_at(now)).display()
        ));
        for link in ["gamma", "beta/x", "beta/vector/x", "acme/vector/x"] {
            let link = home.base.join(link);
            symlink(&target, &link).unwrap();
            let text = format!("'{}' leads to '{}'", link.display(), target.display());
            let error = refusal().unwrap_err();
            assert!(error.contains(&text), "no {text} in {error}");
            fs::remove_file(link).unwrap();
        }
    }
}

// --- Failures ---

/// What makes a run fail at a stage, and a part of the error.
const FAILURES: [(Stage, &str); 5] = [
    (Stage::Reserved, "leads to"),
    (Stage::IndexCopied, "failed to open source"),
    (Stage::DatabaseWritten, "cannot sync"),
    (Stage::BeforeRename, "leads to"),
    (Stage::BeforeRename, "cannot rename"),
];

#[test]
fn test_failure_at_each_stage() {
    for (failing, needle) in FAILURES {
        for existing in [true, false] {
            let home = Home::new();
            let home = if existing { home.with_archive() } else { home };
            let case = format!("{failing:?}, {needle}, existing: {existing}");
            let before = tree(&home.archive);
            let (link, moved) = (home.base.join("beta/vector"), home.root.join("moved"));
            let taken = RefCell::new(None);
            let sync_fails = Cell::new(false);
            let on_stage = |stage| {
                if stage != failing {
                    return;
                }
                match needle {
                    "leads to" => symlink(&home.slug_dir, &link).unwrap(),
                    "failed to open source" => {
                        // The store is deleted during the run.
                        fs::rename(home.base.join("acme"), &moved).unwrap();
                    }
                    "cannot sync" => sync_fails.set(true),
                    _ => {
                        let all = names(&home.slug_dir);
                        let mut partial = all.iter().filter_map(|n| n.strip_suffix(".partial"));
                        let name = home.slug_dir.join(partial.next_back().unwrap());
                        fs::create_dir(&name).unwrap();
                        *taken.borrow_mut() = Some(name);
                    }
                }
            };
            let sync = |dir: &Path| {
                if sync_fails.get() {
                    Err(io::Error::other("disk on fire"))
                } else {
                    sync_dir(dir)
                }
            };

            let error = home
                .run(Hooks {
                    on_stage: &on_stage,
                    sync_dir: &sync,
                    ..Hooks::default()
                })
                .unwrap_err();

            assert!(error.contains(needle), "{case}: {error}");
            names_removed_partial(&error);
            if let Some(taken) = taken.borrow().as_ref() {
                fs::remove_dir(taken).expect("not ours, so it stays");
                if !existing {
                    fs::remove_dir(&home.slug_dir).unwrap();
                    fs::remove_dir(&home.archive).unwrap();
                }
            }
            assert!(tree(&home.archive) == before, "{case}");
            let _ = fs::remove_file(&link);
            if moved.exists() {
                assert!(!home.base.join("acme").exists(), "the store came back");
                fs::rename(&moved, home.base.join("acme")).unwrap();
            }

            let finished = home.run(Hooks::default()).unwrap();
            assert_eq!(searchable(&finished), 4, "{case}");
        }
    }
}

/// The store behind the link is not touched, and the same link refuses a plan.
#[test]
fn test_guard_runs_after_creation_and_before_rename() {
    for stage in [Stage::Reserved, Stage::BeforeRename] {
        let home = Home::new();
        let link = home.base.join("beta/vector");
        let store = tree(&home.base.join("beta"));
        let on_stage = |now| {
            if now == stage {
                // To the final path, which does not exist yet.
                let partial = names(&home.slug_dir).remove(0);
                symlink(home.slug_dir.join(partial.replace(".partial", "")), &link).unwrap();
            }
        };
        let error = home
            .run(Hooks {
                on_stage: &on_stage,
                ..Hooks::default()
            })
            .unwrap_err();
        assert!(error.contains("leads to"), "{stage:?}: {error}");
        names_removed_partial(&error);
        assert!(!home.archive.exists());
        fs::remove_file(&link).unwrap();
        assert!(tree(&home.base.join("beta")) == store);

        symlink(&home.archive, &link).unwrap();
        let error = home.run(Hooks::default()).unwrap_err();
        assert!(error.contains("leads to"), "{error}");
        assert_eq!(error.matches("nothing was written").count(), 1, "{error}");
        assert!(error.ends_with("nothing was written"), "{error}");
        assert!(!home.archive.exists());
    }
}

/// `archive/<slug>` loses write permission, so `.partial` cannot be removed.
#[test]
fn test_failed_cleanup_names_what_is_left() {
    let home = Home::new().with_archive();
    let on_stage = |stage| {
        if stage == Stage::BeforeRename {
            set_mode(&home.slug_dir, 0o500);
        }
    };
    let error = home
        .run(Hooks {
            on_stage: &on_stage,
            ..Hooks::default()
        })
        .unwrap_err();
    set_mode(&home.slug_dir, 0o700);
    let partial = home.slug_dir.join(names(&home.slug_dir).remove(0));
    assert!(partial.to_str().unwrap().ends_with(".partial"));
    let left = |what: &str| error.contains(&format!("{what} '{}'", partial.display()));
    assert!(error.starts_with("the server's user"), "{error}");
    assert!(left("cannot remove") && left("is left at"), "{error}");
    assert!(!error.contains("nothing was written"), "{error}");
}

/// `HOME` is reached through a link, and `.partial` is replaced by a link to a directory with
/// files of the same names. The cleanup must notice that (it compares paths as text).
#[test]
fn test_replaced_partial_is_not_entered() {
    let home = Home::new();
    let alias = home.root.join("alias");
    symlink(&home.home, &alias).unwrap();
    let victim = home.root.join("victim");
    let before = RefCell::new(Vec::new());
    let on_stage = |stage| {
        if stage == Stage::DatabaseWritten {
            let partial = home.slug_dir.join(names(&home.slug_dir).remove(0));
            fs::rename(&partial, home.root.join("moved")).unwrap();
            fs::create_dir_all(victim.join("vector")).unwrap();
            for name in names(&home.root.join("moved/vector")) {
                fs::write(victim.join("vector").join(name), "victim").unwrap();
            }
            fs::write(victim.join("unimatrix.db"), "victim").unwrap();
            symlink(&victim, &partial).unwrap();
            *before.borrow_mut() = tree(&victim);
        }
    };
    let fails = |_: &Path| Err(io::Error::other("disk on fire"));
    let hooks = Hooks {
        on_stage: &on_stage,
        sync_dir: &fails,
        ..Hooks::default()
    };
    let mut stdout = Vec::new();
    let base = alias.join(".unimatrix");
    let env = hooks.env(&base, &mut stdout);
    let error = run_slug(Some(&home.project), "acme", false, &env)
        .unwrap_err()
        .to_string();

    assert!(error.contains("its directory was replaced"), "{error}");
    assert_eq!(
        before.borrow().len(),
        6,
        "directory, vector/, database, index"
    );
    assert!(tree(&victim) == *before.borrow());
}

/// The path is printed as `HOME` is written.
#[test]
fn test_home_through_a_link() {
    let home = Home::new();
    let alias = home.root.join("alias");
    symlink(&home.home, &alias).unwrap();
    let mut stdout = Vec::new();
    let base = alias.join(".unimatrix");
    let env = Hooks::default().env(&base, &mut stdout);
    run_slug(Some(&home.project), "acme", false, &env).unwrap();
    let printed = String::from_utf8(stdout).unwrap();
    assert!(printed.starts_with(alias.join("archive/acme/").to_str().unwrap()));
    assert_eq!(searchable(Path::new(printed.trim_end())), 4);
}

/// AC-41 and AC-47: a failure before the rename is cleaned up, one after it is not.
#[test]
fn test_sync_failure_before_and_after_rename() {
    let home = Home::new();
    let synced = RefCell::new(Vec::new());
    let record = |dir: &Path| {
        synced.borrow_mut().push(dir.to_path_buf());
        Ok(())
    };
    home.run(Hooks {
        sync_dir: &record,
        ..Hooks::default()
    })
    .unwrap();
    let count = synced.borrow().len();
    assert_eq!(count, 5, "{synced:?}");
    fs::remove_dir_all(&home.archive).unwrap();

    for failing in 0..count {
        let calls = Cell::new(0);
        let sync = |dir: &Path| {
            calls.set(calls.get() + 1);
            if calls.get() == failing + 1 {
                Err(io::Error::other("disk on fire"))
            } else {
                sync_dir(dir)
            }
        };
        let error = home
            .run(Hooks {
                sync_dir: &sync,
                ..Hooks::default()
            })
            .unwrap_err();
        assert!(error.contains("disk on fire"), "{error}");
        if failing + 1 < count {
            names_removed_partial(&error);
            assert!(!home.archive.exists(), "{failing}");
        } else {
            let snapshot = home.slug_dir.join(names(&home.slug_dir).remove(0));
            let named = format!("the snapshot '{}' was written", snapshot.display());
            assert!(error.contains(&named), "{error}");
            assert!(error.contains("crash of the host"), "{error}");
            assert!(!error.contains("nothing was written"), "{error}");
            assert_eq!(searchable(&snapshot), 4);
        }
    }
}

struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn test_stdout_that_cannot_be_written() {
    let home = Home::new();
    let error = home
        .run_to(&mut Closed, true, Hooks::default())
        .unwrap_err();
    assert!(error.contains("cannot print the plan"), "{error}");
    assert!(!home.archive.exists());

    let error = home
        .run_to(&mut Closed, false, Hooks::default())
        .unwrap_err();
    let snapshot = home.slug_dir.join(names(&home.slug_dir).remove(0));
    let named = format!("the snapshot '{}' is complete", snapshot.display());
    assert!(error.contains(&named), "{error}");
    assert_eq!(searchable(&snapshot), 4);
}

/// The modes at every stage, also of the files that exist only for a moment (AC-15).
#[test]
fn test_everything_is_private_at_every_stage() {
    if ran_with_umask_0("snapshot::slug::tests::test_everything_is_private_at_every_stage") {
        return;
    }
    let home = Home::new();
    let seen = RefCell::new(Vec::new());
    let on_stage = |stage| {
        let entries = tree(&home.archive);
        for (path, mode, ..) in &entries {
            let expected = if path.is_dir() { 0o700 } else { 0o600 };
            assert_eq!(mode & 0o7777, expected, "{stage:?} {}", path.display());
        }
        seen.borrow_mut().push((stage, entries.len()));
    };
    home.run(Hooks {
        on_stage: &on_stage,
        ..Hooks::default()
    })
    .unwrap();
    assert_eq!(
        *seen.borrow(),
        [
            (Stage::Reserved, 3),
            (Stage::IndexCopied, 7),
            (Stage::DatabaseWritten, 8),
            (Stage::BeforeRename, 8),
        ]
    );
    on_stage(Stage::BeforeRename);
}

// --- Free space ---

#[test]
fn test_free_space_limit() {
    let home = Home::new();
    let store = home.slug_paths();
    let files = [
        "unimatrix-vector.meta",
        "unimatrix.hnsw.graph",
        "unimatrix.hnsw.data",
    ];
    let size = |path: PathBuf| fs::metadata(path).unwrap().len();
    let index: u64 = files.map(|f| size(store.vector_dir.join(f))).iter().sum();
    let needed = size(home.db()) + index;
    let asked = RefCell::new(Vec::new());

    for (free, needle) in [
        (
            Some(needed - 1),
            format!("{needed} bytes needed, {} bytes available", needed - 1),
        ),
        (None, "cannot determine the free space of".to_string()),
    ] {
        let free_space = |dir: &Path| {
            asked.borrow_mut().push(dir.to_path_buf());
            free.ok_or_else(|| io::Error::other("no answer"))
        };
        for dry_run in [true, false] {
            let hooks = Hooks {
                free_space: &free_space,
                ..Hooks::default()
            };
            let (result, stdout) = home.run_as(dry_run, hooks);
            let error = result.unwrap_err();
            assert!(error.contains(&needle), "{error}");
            assert!(error.ends_with("nothing was written"), "{error}");
            assert_eq!(stdout.contains(&needle), dry_run);
            assert!(!home.archive.exists());
        }
    }
    assert!(asked.borrow().iter().all(|dir| *dir == home.home));

    // The nearest directory that exists is asked, and exactly enough is enough.
    for (existing, expected) in [
        (None, &home.home),
        (Some(&home.archive), &home.archive),
        (Some(&home.slug_dir), &home.slug_dir),
    ] {
        let _ = fs::remove_dir_all(&home.archive);
        if let Some(dir) = existing {
            fs::create_dir_all(dir).unwrap();
            set_mode(&home.archive, 0o700);
            set_mode(dir, 0o700);
        }
        let free_space = |dir: &Path| {
            assert_eq!(dir, expected);
            Ok(needed)
        };
        home.run(Hooks {
            free_space: &free_space,
            ..Hooks::default()
        })
        .unwrap();
    }
}

#[test]
fn test_bytes_needed() {
    let home = Home::new();
    let mut store = home.slug_paths();
    let database = fs::metadata(home.db()).unwrap().len();
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(
        bytes_needed(&store.db_path, &store.vector_dir, &[]).unwrap(),
        database
    );
    assert_eq!(
        bytes_needed(&store.db_path, &store.vector_dir, &names(&["gone"])).unwrap(),
        database
    );
    fs::write(store.vector_dir.join("x"), [0; 10]).unwrap();
    assert_eq!(
        bytes_needed(&store.db_path, &store.vector_dir, &names(&["x"])).unwrap(),
        database + 10
    );

    // The `-wal` beside the target of a linked database, not the one beside the link.
    let disk = home.root.join("disk.db");
    fs::rename(home.db(), &disk).unwrap();
    symlink(&disk, home.db()).unwrap();
    fs::write(home.root.join("disk.db-wal"), [0; 5000]).unwrap();
    fs::write(home.base.join("acme/unimatrix.db-wal"), [0; 7]).unwrap();
    assert_eq!(
        bytes_needed(&store.db_path, &store.vector_dir, &[]).unwrap(),
        database + 5000
    );

    // A plain file in place of `vector` (D-087).
    store.vector_dir = home.root.join("file");
    fs::write(&store.vector_dir, "file").unwrap();
    assert_eq!(
        bytes_needed(&store.db_path, &store.vector_dir, &names(&["x"])).unwrap(),
        database + 5000
    );
}

/// The disk fills up although the check passed (R-12.5). Then the store still works.
#[test]
fn test_disk_that_fills_up() {
    let home = Home::without_store();
    let store = home.root.join("store");
    fs::create_dir_all(store.join("vector")).unwrap();
    fill_store(&store.join("unimatrix.db"), &store.join("vector"));
    let kib = |path: &str| fs::metadata(store.join(path)).unwrap().len() / 1024;
    let index = kib("vector/unimatrix.hnsw.graph") + kib("vector/unimatrix.hnsw.data");
    let database = kib("unimatrix.db");
    // Store base and archive on one filesystem, with room for less than the first or second copy.
    for (spare, needle) in [
        (index / 2, "cannot write"),
        (index + 40 + database / 2, "VACUUM INTO"),
    ] {
        home.mount(&home.home, 2 * (database + index) + 1024);
        fs::create_dir_all(home.base.join("acme/vector")).unwrap();
        for file in std::iter::once("unimatrix.db".to_string()).chain(
            names(&store.join("vector"))
                .iter()
                .map(|n| format!("vector/{n}")),
        ) {
            fs::copy(store.join(&file), home.base.join("acme").join(&file)).unwrap();
        }
        // SQLite creates these for a reader; they are not part of the copy.
        let _: i64 = query(&home.db(), "SELECT count(*) FROM vector_map");
        let free = fs2::available_space(&home.home).unwrap();
        fs::write(
            home.home.join("ballast"),
            vec![1; (free - spare * 1024) as usize],
        )
        .unwrap();
        let before = names(&home.home);

        let error = home
            .run(Hooks {
                free_space: &|_| Ok(u64::MAX),
                ..Hooks::default()
            })
            .unwrap_err();

        assert!(error.contains(needle), "{needle}: {error}");
        names_removed_partial(&error);
        assert_eq!(names(&home.home), before);
        if needle == "cannot write" {
            // This little room is not enough for any write.
            fs::remove_file(home.home.join("ballast")).unwrap();
        }
        block_export_sync(async {
            let options = sqlx::sqlite::SqliteConnectOptions::new().filename(home.db());
            let pool = sqlx::SqlitePool::connect_with(options).await?;
            sqlx::query("CREATE TABLE later (x)").execute(&pool).await?;
            pool.close().await;
            Ok(())
        })
        .unwrap();

        sudo(&["umount"], &home.home);
        home.mounts.borrow_mut().pop();
    }
}
