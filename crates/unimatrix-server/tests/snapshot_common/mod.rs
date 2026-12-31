//! Shared helpers for the `snapshot_slug_*` CLI tests (vnc-051, D-085).
//!
//! Every test runs the built binary in a child process with its own `HOME`. The store base is
//! `<tmp>/home/.unimatrix`, so that no archive can land in the shared temporary directory.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;
use unimatrix_server::project::{ProjectPaths, ensure_data_directory};
use unimatrix_store::{PoolConfig, SqlxStore};
use unimatrix_vector::test_helpers::seeded_unit_vectors;
use unimatrix_vector::{VectorConfig, VectorIndex};

/// Exit code, stdout and stderr.
pub type Outcome = (i32, String, String);

pub struct Home {
    /// Canonical. Holds `home`, `project` and what a test adds.
    pub root: PathBuf,
    /// `HOME` of the child processes.
    pub home: PathBuf,
    project: PathBuf,
    /// The store of the hashed project directory.
    pub local: ProjectPaths,
    _tmp: TempDir,
}

impl Home {
    /// A home with a local project that has a database and a saved index of 4 vectors.
    pub fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let (home, project) = (root.join("home"), root.join("project"));
        fs::create_dir(&home).unwrap();
        fs::create_dir_all(project.join(".git")).unwrap();
        let local = ensure_data_directory(Some(&project), Some(&home.join(".unimatrix"))).unwrap();
        fill_store(&local.db_path, &local.vector_dir);
        Home {
            root,
            home,
            project,
            local,
            _tmp: tmp,
        }
    }

    /// Run `unimatrix --project-dir <project> <args>` in the directory `cwd`.
    pub fn run_in(&self, cwd: &Path, args: &[&str]) -> Outcome {
        self.run_after(":", cwd, args)
    }

    /// As [`Home::run_in`], after the bash commands `setup` in the same process.
    pub fn run_after(&self, setup: &str, cwd: &Path, args: &[&str]) -> Outcome {
        let mut bash = Command::new("bash");
        bash.args(["-c", &format!("{setup}; exec \"$@\""), "bash"]);
        self.run_with(bash, cwd, args)
    }

    /// As [`Home::run_in`], as root. Everything in `root` belongs to the caller again
    /// afterwards; `check` runs before that.
    pub fn run_as_root(&self, cwd: &Path, args: &[&str], check: impl FnOnce(&Outcome)) {
        // sudo drops the environment.
        let libraries = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
        let mut sudo = Command::new("sudo");
        sudo.args(["-n", "env"])
            .arg(format!("HOME={}", self.home.display()))
            .arg(format!("LD_LIBRARY_PATH={libraries}"));
        let outcome = self.run_with(sudo, cwd, args);
        let owner = fs::metadata(&self.root).unwrap();
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&outcome)));
        let restored = Command::new("sudo")
            .args(["-n", "chown", "-hR"])
            .arg(format!("{}:{}", owner.uid(), owner.gid()))
            .arg(&self.root)
            .status()
            .expect("sudo -n is required");
        if let Err(panic) = checked {
            std::panic::resume_unwind(panic);
        }
        assert!(restored.success(), "sudo -n is required");
    }

    fn run_with(&self, mut wrapper: Command, cwd: &Path, args: &[&str]) -> Outcome {
        let out = wrapper
            .arg(env!("CARGO_BIN_EXE_unimatrix"))
            .arg("--project-dir")
            .arg(&self.project)
            .args(args)
            .current_dir(cwd)
            .env("HOME", &self.home)
            .env_remove("RUST_LOG")
            .output()
            .unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    }

    /// Path, type and mode, owner, link target and content of everything in `root`.
    pub fn tree(&self) -> Vec<(PathBuf, u32, u32, PathBuf, Vec<u8>)> {
        let mut entries = Vec::new();
        let mut open = vec![self.root.clone()];
        while let Some(path) = open.pop() {
            let meta = fs::symlink_metadata(&path).unwrap();
            let (mut target, mut content) = (PathBuf::new(), Vec::new());
            if meta.is_dir() {
                open.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            } else if meta.is_symlink() {
                target = fs::read_link(&path).unwrap();
            } else {
                content = fs::read(&path).unwrap();
            }
            entries.push((path, meta.mode(), meta.uid(), target, content));
        }
        entries.sort();
        entries
    }
}

/// Create the database `db` and save an index of 4 vectors in `vector_dir`.
fn fill_store(db: &Path, vector_dir: &Path) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let store = SqlxStore::open(db, PoolConfig::default()).await.unwrap();
        let store = std::sync::Arc::new(store);
        let index = VectorIndex::new(store.clone(), VectorConfig::default()).unwrap();
        for (id, vector) in (1..).zip(seeded_unit_vectors(1, 4, 384)) {
            index.insert(id, &vector).await.unwrap();
        }
        index.dump(vector_dir).unwrap();
        // So that no connection changes the files of the store during a test.
        store.write_pool_server().close().await;
    });
}

/// `PRAGMA integrity_check` of `db`, and the number of rows in its `vector_map`.
pub fn check_database(db: &Path) -> (String, i64) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(db)
            .read_only(true);
        let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
        let integrity = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&pool)
            .await
            .unwrap();
        let rows = sqlx::query_scalar("SELECT count(*) FROM vector_map")
            .fetch_one(&pool)
            .await
            .unwrap();
        pool.close().await;
        (integrity, rows)
    })
}
