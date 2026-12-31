//! Shared helpers for the `snapshot_slug_*` CLI tests (vnc-051, D-085).
//!
//! Every test runs the built binary in a child process with its own `HOME`. The store base is
//! `<tmp>/home/.unimatrix`, so that no archive can land in the shared temporary directory.

// Each test binary uses only a part of this.
#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use tempfile::TempDir;
use unimatrix_server::project::{ProjectPaths, ensure_data_directory};
use unimatrix_store::{PoolConfig, SqlxStore};
use unimatrix_vector::test_helpers::seeded_unit_vectors;
use unimatrix_vector::{VectorConfig, VectorIndex};

/// Exit code (-1 after a signal), stdout and stderr.
pub type Outcome = (i32, String, String);

/// Path, type and mode, owner, link target and content.
pub type Entry = (PathBuf, u32, u32, PathBuf, Vec<u8>);

pub const INDEX_FILES: [&str; 3] = [
    "unimatrix-vector.meta",
    "unimatrix.hnsw.data",
    "unimatrix.hnsw.graph",
];

pub struct Home {
    /// Canonical. Holds `home`, `project` and what a test adds.
    pub root: PathBuf,
    /// `HOME` of the child processes.
    pub home: PathBuf,
    /// The store base.
    pub base: PathBuf,
    /// Does not exist yet.
    pub archive: PathBuf,
    pub project: PathBuf,
    /// The store of the hashed project directory.
    pub local: ProjectPaths,
    /// The binary to run.
    pub binary: PathBuf,
    /// Root may have changed something in `root`.
    elevated: AtomicBool,
    _tmp: TempDir,
}

impl Home {
    /// A home with a local project that has a database and a saved index of 4 vectors.
    pub fn new() -> Self {
        let home = Self::empty();
        ensure_data_directory(Some(&home.project), Some(&home.base)).unwrap();
        fill_store(&home.local.db_path, &home.local.vector_dir, "local");
        home
    }

    /// With the slug stores `acme` and `beta`. The store of the local project does not exist.
    pub fn with_slugs() -> Self {
        let home = Self::empty();
        fs::create_dir(&home.base).unwrap();
        home.seed("acme");
        home.seed("beta");
        home
    }

    fn empty() -> Self {
        assert!(
            !nix::unistd::geteuid().is_root(),
            "permissions mean nothing as root; run the tests as a normal user"
        );
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let (home, project) = (root.join("home"), root.join("project"));
        fs::create_dir(&home).unwrap();
        fs::create_dir_all(project.join(".git")).unwrap();
        let base = home.join(".unimatrix");
        let local = unimatrix_server::project::resolve_paths(Some(&project), Some(&base)).unwrap();
        Home {
            archive: home.join("archive"),
            binary: env!("CARGO_BIN_EXE_unimatrix").into(),
            elevated: AtomicBool::new(false),
            root,
            home,
            base,
            project,
            local,
            _tmp: tmp,
        }
    }

    /// Create the store `slug`, whose table `marker` holds its name.
    pub fn seed(&self, slug: &str) -> PathBuf {
        let store = self.store(slug);
        fs::create_dir_all(store.join("vector")).unwrap();
        fill_store(&store.join("unimatrix.db"), &store.join("vector"), slug);
        store
    }

    pub fn store(&self, slug: &str) -> PathBuf {
        self.base.join(slug)
    }

    /// The names in `archive/acme`.
    pub fn snapshots(&self) -> Vec<String> {
        names(&self.archive.join("acme"))
    }

    /// Run `unimatrix --project-dir <project> <args>`.
    pub fn run(&self, args: &[&str]) -> Outcome {
        self.run_in(&self.root, args)
    }

    /// As [`Home::run`], in the directory `cwd`.
    pub fn run_in(&self, cwd: &Path, args: &[&str]) -> Outcome {
        self.run_after(":", cwd, args)
    }

    /// As [`Home::run_in`], after the bash commands `setup` in the same process.
    pub fn run_after(&self, setup: &str, cwd: &Path, args: &[&str]) -> Outcome {
        let mut bash = Command::new("bash");
        bash.args(["-c", &format!("{setup}; exec \"$@\""), "bash"]);
        self.run_with(bash, cwd, args)
    }

    /// The start of a command line that runs `wrapper` and what follows as root.
    pub fn sudo(&self, wrapper: &[&str]) -> Command {
        self.elevated.store(true, Ordering::Relaxed);
        // sudo drops the environment.
        let libraries = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
        let mut sudo = Command::new("sudo");
        sudo.args(["-n", "env"])
            .arg(format!("HOME={}", self.home.display()))
            .arg(format!("LD_LIBRARY_PATH={libraries}"))
            .args(wrapper);
        sudo
    }

    /// Run `command` on `path` as root. `Drop` gives everything in `root` back to the caller. For a mount, unmount it before the test ends.
    pub fn as_root(&self, command: &[&str], path: &Path) {
        self.elevated.store(true, Ordering::Relaxed);
        let mut sudo = Command::new("sudo");
        let status = sudo.arg("-n").args(command).arg(path).status();
        assert!(
            status.expect("sudo must start").success(),
            "sudo -n is required: {command:?}"
        );
    }

    /// Run `<wrapper> unimatrix --project-dir <project> <args>`.
    pub fn run_with(&self, wrapper: Command, cwd: &Path, args: &[&str]) -> Outcome {
        let project = self.project.to_str().unwrap();
        self.run_raw(wrapper, cwd, &[&["--project-dir", project], args].concat())
    }

    /// Run `<wrapper> unimatrix <args>`.
    pub fn run_raw(&self, mut wrapper: Command, cwd: &Path, args: &[&str]) -> Outcome {
        let models = unimatrix_embed::EmbedConfig::default().resolve_cache_dir();
        let out = wrapper
            .arg(&self.binary)
            .args(args)
            .current_dir(cwd)
            .env("HOME", &self.home)
            .env("UNIMATRIX_MODEL_CACHE", models)
            .env_remove("UNIMATRIX_CONFIG")
            .env_remove("RUST_LOG")
            .output()
            .expect("the wrapper must start");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    }

    /// Everything in `root`. What the caller may not read is empty.
    pub fn tree(&self) -> Vec<Entry> {
        tree(&self.root)
    }
}

impl Drop for Home {
    /// Restore owners and modes, so that `TempDir` can remove everything.
    fn drop(&mut self) {
        if self.elevated.load(Ordering::Relaxed) {
            // No assertion: the test may be panicking already.
            let owner = format!("{}:{}", nix::unistd::getuid(), nix::unistd::getgid());
            let mut chown = Command::new("sudo");
            chown.args(["-n", "chown", "-hR", &owner]).arg(&self.root);
            let _ = chown.status();
        }
        let mut todo = vec![self.root.clone()];
        while let Some(dir) = todo.pop() {
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    todo.push(entry.path());
                }
            }
        }
    }
}

/// The start of a command line that traces `calls` of what follows into the file `log`.
///
/// A missing strace fails the test (D-088). A call that not every architecture has needs a `?`.
pub fn strace(log: &Path, calls: &str) -> Vec<String> {
    let version = Command::new("strace").arg("-V").output();
    assert!(
        version.is_ok_and(|out| out.status.success()),
        "strace is required"
    );
    let log = log.to_str().unwrap();
    // Long strings, and the paths of file descriptors.
    ["strace", "-f", "-y", "-s", "4096", "-o", log, "-e", calls]
        .map(String::from)
        .to_vec()
}

pub fn command(line: &[String]) -> Command {
    let mut command = Command::new(&line[0]);
    command.args(&line[1..]);
    command
}

/// `text` with every snapshot name replaced, because each run has its own (D-034).
pub fn without_times(text: &str) -> String {
    const PATTERN: &str = "00000000T000000.000Z";
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let window = chars.get(i..i + PATTERN.len());
        let is_name = window.is_some_and(|window| {
            let mut pairs = window.iter().zip(PATTERN.chars());
            pairs.all(|(c, p)| {
                if p == '0' {
                    c.is_ascii_digit()
                } else {
                    *c == p
                }
            })
        });
        if is_name {
            out.push_str("<time>");
            i += PATTERN.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Run `args` as a dry run and as a real run on the same tree. Both must refuse with the same
/// reason and change nothing. Returns the output of the dry run and the error.
#[track_caller]
pub fn refused_alike(home: &Home, args: &[&str]) -> (String, String) {
    refused_alike_by(home, args, |args| home.run(args))
}

#[track_caller]
pub fn refused_alike_by(
    home: &Home,
    args: &[&str],
    run: impl Fn(&[&str]) -> Outcome,
) -> (String, String) {
    let before = home.tree();
    let (dry_code, plan, dry_error) = run(&[args, &["--dry-run"]].concat());
    assert_same(&home.tree(), &before, "dry run");
    let (code, stdout, error) = run(args);
    assert_same(&home.tree(), &before, "real run");

    assert_eq!((dry_code, code), (1, 1), "{plan}\n{dry_error}\n{error}");
    assert_eq!(stdout, "");
    assert_eq!(without_times(&dry_error), without_times(&error));
    // `main` prints the `Debug` form.
    assert!(!error.contains("\\n") && !error.contains("\\\""), "{error}");
    let reason = error.strip_prefix("Error: ").expect(&error);
    let reason = reason
        .strip_suffix("\n  nothing was written\n")
        .expect(&error);
    assert!(!reason.contains("nothing was written"), "{error}");
    if !plan.is_empty() {
        assert!(plan.starts_with("Dry run: nothing was written.\n"));
        let reason = without_times(reason);
        assert!(without_times(&plan).contains(&reason), "{reason}\n{plan}");
    }
    (plan, error)
}

#[track_caller]
pub fn assert_succeeds(home: &Home, slug: &str) {
    let (code, plan, error) = home.run(&["snapshot", "--slug", slug, "--dry-run"]);
    assert_eq!(code, 0, "{plan}\n{error}");
    let (code, stdout, error) = home.run(&["snapshot", "--slug", slug]);
    assert_eq!(code, 0, "{error}");
    assert_eq!(loaded_entries(Path::new(stdout.trim_end())), 4);
}

/// Create `archive`, and `archive/acme` if it has a mode.
pub fn archive_with(home: &Home, archive: u32, slug_dir: Option<u32>) {
    fs::create_dir(&home.archive).unwrap();
    if let Some(mode) = slug_dir {
        fs::create_dir(home.archive.join("acme")).unwrap();
        set_mode(&home.archive.join("acme"), mode);
    }
    set_mode(&home.archive, archive);
}

/// Change the `basename` in the index metadata of the store `acme`.
pub fn set_basename(home: &Home, from: &str, to: &str) {
    let meta = home.store("acme").join("vector/unimatrix-vector.meta");
    let text = fs::read_to_string(&meta).unwrap();
    let edited = text.replace(&format!("basename={from}\n"), &format!("basename={to}\n"));
    assert_ne!(edited, text);
    fs::write(meta, edited).unwrap();
}

const CHECKS: [&str; 7] = [
    "slug and store",
    "caller is the server's user",
    "vector directory",
    "index files are regular files",
    "store protection",
    "archive permissions",
    "free space",
];

/// The states of all checks in a dry run, in order.
#[track_caller]
pub fn assert_checks(plan: &str, expected: [&str; 7]) {
    for (check, state) in CHECKS.iter().zip(expected) {
        let lines = || plan.lines().filter(|line| line.contains(check));
        // A refusal goes on with its text.
        let found = lines().any(|line| {
            line == format!("  {state:<8} {check}") // "ok" and "refused" are aligned
                || line == format!("  {state}  {check}")
                || line.starts_with(&format!("  {state}  {check}: "))
        });
        assert!(found, "{check} is not {state}: {plan}");
    }
}

/// Fails with the names of the entries that differ, not their content.
#[track_caller]
pub fn assert_same(after: &[Entry], before: &[Entry], case: &str) {
    let only_in = |a: &[Entry], b: &[Entry]| -> Vec<String> {
        let only = a.iter().filter(|entry| !b.contains(entry));
        only.map(|(path, mode, uid, _, content)| {
            format!("{} {mode:o} {uid} {}", path.display(), content.len())
        })
        .collect()
    };
    let (new, gone) = (only_in(after, before), only_in(before, after));
    assert!(
        new.is_empty() && gone.is_empty(),
        "{case}: new {new:#?}, gone {gone:#?}"
    );
}

/// Everything at and under `dir`, sorted.
pub fn tree(dir: &Path) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(path) = open.pop() {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let (mut target, mut content) = (PathBuf::new(), Vec::new());
        if meta.is_dir() {
            let inside = fs::read_dir(&path).into_iter().flatten().flatten();
            open.extend(inside.map(|entry| entry.path()));
        } else if meta.is_symlink() {
            target = fs::read_link(&path).unwrap();
        } else if meta.is_file() {
            content = fs::read(&path).unwrap_or_default();
        }
        entries.push((path, meta.mode(), meta.uid(), target, content));
    }
    entries.sort();
    entries
}

pub fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

pub fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

pub fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Create the database `db` with `name` in the table `marker`, and save an index of 4 vectors in
/// `vector_dir`.
fn fill_store(db: &Path, vector_dir: &Path, name: &str) {
    block_on(async {
        let store = SqlxStore::open(db, PoolConfig::default()).await.unwrap();
        let store = std::sync::Arc::new(store);
        let index = VectorIndex::new(store.clone(), VectorConfig::default()).unwrap();
        for (id, vector) in (1..).zip(seeded_unit_vectors(1, 4, 384)) {
            index.insert(id, &vector).await.unwrap();
        }
        index.dump(vector_dir).unwrap();
        // All of it in the database file, and no connection that changes the store in a test.
        drop(index);
        sqlx::query("CREATE TABLE marker (name TEXT)")
            .execute(store.write_pool_server())
            .await
            .unwrap();
        sqlx::query("INSERT INTO marker VALUES (?)")
            .bind(name)
            .execute(store.write_pool_server())
            .await
            .unwrap();
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(store.write_pool_server())
            .await
            .unwrap();
        std::sync::Arc::into_inner(store)
            .unwrap()
            .close()
            .await
            .unwrap();
    });
    // The connections above close in threads of their own, and a read-only one that closes last
    // leaves these files. So close a read-write one until it was the last.
    let sidecars =
        ["-wal", "-shm"].map(|suffix| PathBuf::from(format!("{}{suffix}", db.display())));
    let start = std::time::Instant::now();
    while sidecars.iter().any(|path| path.exists()) {
        assert!(start.elapsed().as_secs() < 30, "the store is still open");
        execute(db, "SELECT count(*) FROM marker");
    }
}

/// `PRAGMA integrity_check` of `db`, and the number of rows in its `vector_map`.
pub fn check_database(db: &Path) -> (String, i64) {
    let rows = query(db, "SELECT CAST(count(*) AS TEXT) FROM vector_map");
    (query(db, "PRAGMA integrity_check"), rows.parse().unwrap())
}

/// The first value of the result of `sql`, which must be text. Opens `db` read-only.
pub fn query(db: &Path, sql: &str) -> String {
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(db)
        .read_only(true);
    block_on(async {
        let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
        let value = sqlx::query_scalar(sql).fetch_one(&pool).await.unwrap();
        pool.close().await;
        value
    })
}

/// Change the database `db`.
pub fn execute(db: &Path, sql: &str) {
    let options = sqlx::sqlite::SqliteConnectOptions::new().filename(db);
    block_on(async {
        let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
        sqlx::raw_sql(sql).execute(&pool).await.unwrap();
        pool.close().await;
    });
}

/// How many of the entries of the finished `snapshot` its index holds. Loads a copy of the
/// database, because opening a store changes it, and asserts that it is intact.
pub fn loaded_entries(snapshot: &Path) -> usize {
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("s.db");
    fs::copy(snapshot.join("unimatrix.db"), &db).unwrap();
    assert_eq!(query(&db, "PRAGMA integrity_check"), "ok");
    block_on(async {
        let store = SqlxStore::open(&db, PoolConfig::default()).await.unwrap();
        let vector = snapshot.join("vector");
        let index = VectorIndex::load(std::sync::Arc::new(store), VectorConfig::default(), &vector);
        let index = index.await.unwrap();
        (0..100).filter(|id| index.contains(*id)).count()
    })
}

/// Replace the index in `vector_dir` by one that was saved without any vector.
pub fn empty_index(vector_dir: &Path) {
    fs::remove_dir_all(vector_dir).unwrap();
    fs::create_dir(vector_dir).unwrap();
    let tmp = TempDir::new().unwrap();
    block_on(async {
        let db = tmp.path().join("s.db");
        let store = SqlxStore::open(&db, PoolConfig::default()).await.unwrap();
        let store = std::sync::Arc::new(store);
        let index = VectorIndex::new(store, VectorConfig::default()).unwrap();
        index.dump(vector_dir).unwrap();
    });
}

/// Add the entries 1 to 3, which are about different subjects, to the database `db`.
pub fn insert_entries(db: &Path) {
    let entries = [
        (1, "Async runtime", "tokio runs concurrent Rust tasks"),
        (2, "Sourdough bread", "flour, water and salt rise overnight"),
        (3, "Volcanoes", "magma reaches the surface as lava"),
    ];
    for (id, title, content) in entries {
        let hash = unimatrix_store::compute_content_hash(title, content);
        execute(
            db,
            &format!(
                "INSERT INTO entries (id, title, content, topic, category, source, status,
                    confidence, created_at, updated_at, last_accessed_at, access_count,
                    correction_count, embedding_dim, created_by, modified_by, content_hash,
                    previous_hash, version, feature_cycle, trust_source, helpful_count,
                    unhelpful_count)
                 VALUES ({id}, '{title}', '{content}', 'testing', 'pattern', 'test', 0, 0.5,
                    1700000000, 1700000001, 0, 0, 0, 384, 'agent', 'agent', '{hash}', '', 1, '',
                    'direct', 0, 0);
                 INSERT OR REPLACE INTO counters (name, value) VALUES ('next_entry_id', 4);"
            ),
        );
    }
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}
