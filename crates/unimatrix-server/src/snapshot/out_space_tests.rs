//! Tests of the free-space check of `snapshot --out` (vnc-051 D-110, AC-42).

use std::cell::RefCell;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::process::Command;

use tempfile::TempDir;

use super::tests::Project;
use super::*;

/// A project, and a canonical directory for `--out`.
struct Setup {
    base: TempDir,
    project: Project,
    _tmp: TempDir,
    dir: PathBuf,
    out: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let base = TempDir::new().unwrap();
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().canonicalize().unwrap().join("out");
        fs::create_dir(&dir).unwrap();
        Setup {
            project: Project::new(&base),
            base,
            out: dir.join("s.db"),
            dir,
            _tmp: tmp,
        }
    }

    fn run(&self, out: &Path, free_space: &dyn Fn(&Path) -> io::Result<u64>) -> Result<(), String> {
        let project = Some(self.project.dir.path());
        run_snapshot_inner(project, out, Some(self.base.path()), free_space)
            .map_err(|e| e.to_string())
    }

    /// Sizes of the database and of the index.
    fn sizes(&self) -> (u64, u64) {
        let size = |path: &Path| fs::metadata(path).unwrap().len();
        let index = fs::read_dir(&self.project.paths.vector_dir).unwrap();
        (
            size(&self.project.paths.db_path),
            index.map(|file| size(&file.unwrap().path())).sum(),
        )
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[test]
fn test_out_free_space_limit() {
    let setup = Setup::new();
    let wal = format!("{}-wal", setup.project.paths.db_path.display());
    fs::write(wal, [0; 5000]).unwrap();
    let (database, index) = setup.sizes();
    let needed = database + 5000 + index;
    let link = setup.dir.with_file_name("link");
    symlink(&setup.dir, &link).unwrap();
    let asked = RefCell::new(Vec::new());
    let free_space = |free: u64| {
        let asked = &asked;
        move |dir: &Path| {
            asked.borrow_mut().push(dir.to_path_buf());
            Ok(free)
        }
    };

    for out in [&setup.out, &link.join("s.db")] {
        let error = setup.run(out, &free_space(needed - 1)).unwrap_err();
        let text = format!(
            "snapshot --out: not enough free space in '{}': {needed} bytes needed, {} bytes \
             available\n  nothing was written",
            setup.dir.display(),
            needed - 1
        );
        assert_eq!(error, text);
        assert_eq!(setup.names(), [""; 0]);
    }

    setup.run(&setup.out, &free_space(needed)).unwrap();
    assert_eq!(setup.names(), ["s.db", "vector"]);
    assert_eq!(*asked.borrow(), [(); 3].map(|()| setup.dir.clone()));
}

#[test]
fn test_out_space_unknown() {
    let setup = Setup::new();
    let error = setup
        .run(&setup.out, &|_| Err(io::Error::other("no answer")))
        .unwrap_err();
    let text = format!(
        "snapshot --out: cannot determine the free space of '{}': no answer\n  nothing was written",
        setup.dir.display()
    );
    assert_eq!(error, text);
    assert_eq!(setup.names(), [""; 0]);
}

/// The size of a `-wal` that is a link to itself cannot be determined (D-114). Without the link
/// the same command works.
#[test]
fn test_out_needed_space_unknown() {
    let setup = Setup::new();
    let wal = PathBuf::from(format!("{}-wal", setup.project.paths.db_path.display()));
    symlink(&wal, &wal).unwrap();

    let error = setup.run(&setup.out, &|_| Ok(u64::MAX)).unwrap_err();

    let reason = fs::metadata(&wal).unwrap_err();
    let text = format!(
        "snapshot --out: cannot determine the space needed: {reason}\n  nothing was written"
    );
    assert_eq!(error, text);
    assert_eq!(setup.names(), [""; 0]);

    fs::remove_file(&wal).unwrap();
    setup.run(&setup.out, &|_| Ok(u64::MAX)).unwrap();
}

/// The project's index directory is missing and gets created before the refusal (D-103).
#[test]
fn test_out_space_refusal_says_what_was_written() {
    let setup = Setup::new();
    let vector = &setup.project.paths.vector_dir;
    fs::remove_dir_all(vector).unwrap();

    let error = setup.run(&setup.out, &|_| Ok(0)).unwrap_err();
    let created = format!(
        "only the missing directory '{}' was created",
        vector.display()
    );
    assert!(error.contains("not enough free space"), "{error}");
    assert!(error.ends_with(&created), "{error}");

    let error = setup.run(&setup.out, &|_| Ok(0)).unwrap_err();
    assert!(error.ends_with("nothing was written"), "{error}");
}

#[test]
fn test_out_that_exists_is_reported_before_the_space() {
    let setup = Setup::new();
    fs::write(&setup.out, "other").unwrap();
    let error = setup.run(&setup.out, &|_| Ok(0)).unwrap_err();
    assert!(error.contains("already exists"), "{error}");
    assert!(!error.contains("space"), "{error}");
}

/// A tmpfs of `kib` KiB. Unmounted on drop, also if the test panics.
struct Mount<'a>(&'a Path);

impl<'a> Mount<'a> {
    fn new(dir: &'a Path, kib: u64) -> Self {
        let uid = nix::unistd::getuid();
        let options = format!("size={kib}k,mode=700,uid={uid}");
        assert!(
            sudo(&["mount", "-t", "tmpfs", "-o", &options, "tmpfs"], dir),
            "needs passwordless sudo"
        );
        Mount(dir)
    }
}

impl Drop for Mount<'_> {
    fn drop(&mut self) {
        // No assertion: the test may be panicking already.
        sudo(&["umount"], self.0);
    }
}

fn sudo(args: &[&str], path: &Path) -> bool {
    let mut sudo = Command::new("sudo");
    let status = sudo.arg("-n").args(args).arg(path).status();
    status.is_ok_and(|status| status.success())
}

/// The disk fills up although the check passed. The same command then works (R-12.5).
#[test]
fn test_out_disk_that_fills_up() {
    let setup = Setup::new();
    let (database, index) = setup.sizes();
    let (database, index) = (database / 1024, index / 1024);
    for (room, needle) in [
        (index / 2, "cannot write"),
        (index + 40 + database / 2, "VACUUM INTO"),
    ] {
        // One page of 4 KiB more, for `s.db-shm`.
        let _mount = Mount::new(&setup.dir, room + 4);
        fs::write(setup.dir.join("neighbour"), "neighbour").unwrap();
        // Older than the run, so not ours to remove, and SQLite leaves it too (D-126).
        let shm = setup.dir.join("s.db-shm");
        fs::write(&shm, "older").unwrap();

        let error = setup.run(&setup.out, &|_| Ok(u64::MAX)).unwrap_err();

        assert!(error.contains(needle), "{needle}: {error}");
        assert_eq!(setup.names(), ["neighbour", "s.db-shm"]);
        assert_eq!(fs::read(&shm).unwrap(), b"older");

        assert!(sudo(&["mount", "-o", "remount,size=64m"], &setup.dir));
        setup
            .run(&setup.out, &|dir| fs2::available_space(dir))
            .unwrap();
        assert_eq!(setup.names(), ["neighbour", "s.db", "s.db-shm", "vector"]);
    }
}
