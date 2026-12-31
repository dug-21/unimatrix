//! Tests for [`super`]: caller check, lock and replace. The chown paths need
//! root and are covered by the container smoke (`docker exec -u 0`). The user switch
//! is process-wide, so it runs only in a child process.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::Command;

use super::*;

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn only_owner_or_root_may_write() {
    let owner = StateOwner {
        uid: 65532,
        gid: 65532,
    };
    assert!(!owner.needs_chown(65532).unwrap(), "the server's own user");
    assert!(owner.needs_chown(0).unwrap(), "root hands files over");
    let err = owner.needs_chown(1000).unwrap_err().to_string();
    assert!(err.contains("65532") && err.contains("1000"), "{err}");
}

#[test]
fn wrong_user_is_refused_before_touching_anything() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("tokens.json"), "x").unwrap();
    let other = StateOwner::of(dir.path()).unwrap().uid + 1;
    assert!(StateWriter::acquire_as(dir.path(), other).is_err());
    assert_eq!(names(dir.path()), ["tokens.json"], "nothing created");
}

#[test]
fn replace_is_0600_and_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    std::fs::write(&path, "old").unwrap();
    std::fs::write(dir.path().join("f.tmp"), "stale").unwrap();
    let w = StateWriter::acquire(dir.path()).unwrap();
    w.replace("f", b"new").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"new");
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(names(dir.path()), ["f"]);
}

/// A failed chown (here: a non-root process acting as root) must not leave a
/// temp file behind, and must leave the existing file alone.
#[test]
fn failed_chown_removes_what_it_created() {
    if nix::unistd::geteuid().is_root() {
        return; // root may chown to anyone, so the failure cannot be produced
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("tokens.json"), "old").unwrap();
    let root = StateOwner { uid: 0, gid: 0 };
    let w = StateWriter {
        give_to: Some(root),
        ..StateWriter::acquire(dir.path()).unwrap()
    };
    assert!(w.replace("tokens.json", b"new").is_err());
    assert_eq!(names(dir.path()), ["tokens.json"]);
    assert_eq!(
        std::fs::read(dir.path().join("tokens.json")).unwrap(),
        b"old"
    );
}

const SHORT: Duration = Duration::from_millis(120);

/// A server holds a shared lock on every directory it serves as a project.
#[test]
fn lock_dir_gives_up_while_the_lock_is_held_and_works_after_release() {
    let dir = tempfile::tempdir().unwrap();
    let shared = File::open(dir.path()).unwrap();
    fs2::FileExt::lock_shared(&shared).unwrap();
    let exclusive = || lock_dir(dir.path(), SHORT);

    let err = exclusive().unwrap_err().to_string();
    let name = dir.path().file_name().unwrap().to_str().unwrap();
    assert!(err.contains(&dir.path().display().to_string()), "{err}");
    assert!(err.contains("another credential command"), "{err}");
    assert!(err.contains(&format!("project delete {name}`")), "{err}");

    drop(shared);
    let held = exclusive().unwrap();
    assert!(exclusive().is_err());
    drop(held);
    exclusive().unwrap();
}

#[test]
fn a_writer_waits_for_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let held = lock_dir(dir.path(), SHORT).unwrap();
    let path = dir.path().to_path_buf();
    let waiting = std::thread::spawn(move || StateWriter::acquire(&path).map(drop));
    std::thread::sleep(SHORT);
    assert!(!waiting.is_finished());
    drop(held);
    waiting.join().unwrap().unwrap();
}

#[test]
fn lock_errors_other_than_held_fail_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();
    for path in [file, dir.path().join("missing")] {
        let start = Instant::now();
        let err = lock_dir(&path, LOCK_WAIT).unwrap_err().to_string();
        assert!(start.elapsed() < LOCK_WAIT);
        assert!(err.contains(&path.display().to_string()), "{err}");
    }
}

#[test]
fn a_symlinked_data_dir_and_its_target_exclude_each_other() {
    let tmp = tempfile::tempdir().unwrap();
    let (dir, link) = (tmp.path().join("dir"), tmp.path().join("link"));
    std::fs::create_dir(&dir).unwrap();
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    for (first, second) in [(&dir, &link), (&link, &dir)] {
        let _held = lock_dir(first, SHORT).unwrap();
        assert!(lock_dir(second, SHORT).is_err());
    }
}

/// #1117, D-003: operators edit both `config.toml` files by hand.
#[test]
fn the_lock_does_not_block_editing_config_toml() {
    let base = tempfile::tempdir().unwrap();
    let (data_dir, slug) = (base.path().join("hash"), base.path().join("alpha"));
    for dir in [&data_dir, &slug] {
        std::fs::create_dir(dir).unwrap();
        std::fs::write(dir.join("config.toml"), "old").unwrap();
    }
    let _held = StateWriter::acquire(&data_dir).unwrap();
    for dir in [&data_dir, &slug] {
        let config = dir.join("config.toml");
        std::fs::write(&config, "in place").unwrap();
        assert_eq!(std::fs::read(&config).unwrap(), b"in place");
        let tmp = dir.join("config.toml.swp");
        std::fs::write(&tmp, "renamed").unwrap();
        std::fs::rename(&tmp, &config).unwrap();
        assert_eq!(std::fs::read(&config).unwrap(), b"renamed");
    }
}

#[test]
fn of_path_gives_the_owner_of_a_file_or_directory() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();
    for path in [dir.path(), &file] {
        let meta = std::fs::symlink_metadata(path).unwrap();
        let owner = StateOwner::of_path(path).unwrap();
        assert_eq!((owner.uid(), owner.gid()), (meta.uid(), meta.gid()));
    }
    assert_eq!(
        StateOwner::of_path(Path::new("/etc/passwd")).unwrap().uid(),
        0
    );
}

#[test]
fn of_path_follows_links_to_the_target() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("link");
    symlink("/etc/passwd", &link).unwrap();
    // Give the link another owner than its target, also when the tests run as root.
    if nix::unistd::geteuid().is_root() {
        std::os::unix::fs::lchown(&link, Some(65532), Some(65532)).unwrap();
    }
    assert_ne!(std::fs::symlink_metadata(&link).unwrap().uid(), 0);
    assert_eq!(StateOwner::of_path(&link).unwrap().uid(), 0);
}

#[test]
fn of_path_fails_for_a_dangling_link_and_a_loop() {
    let dir = tempfile::tempdir().unwrap();
    let (dangling, looped) = (dir.path().join("dangling"), dir.path().join("loop"));
    symlink("missing", &dangling).unwrap();
    symlink("loop", &looped).unwrap();
    let err = StateOwner::of_path(&dangling).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::NotFound);
    let err = StateOwner::of_path(&looped).unwrap_err();
    assert_eq!(err.raw_os_error(), Some(nix::libc::ELOOP));
}

#[test]
fn check_caller_decides_who_the_command_runs_as() {
    let user = |uid| StateOwner { uid, gid: uid };
    let (root, server, other) = (user(0), user(65532), user(1000));
    let not_server = |required| Err(CallerRefusal::NotServerUser { required });
    let differ = |database, base| Err(CallerRefusal::OwnersDiffer { database, base });
    for (database, base, euid, expected) in [
        (server, server, server.uid, Ok(server)),
        (server, server, 0, Ok(server)),
        (server, server, other.uid, not_server(server)),
        (other, server, 0, differ(other, server)),
        (other, server, server.uid, differ(other, server)),
        (root, root, 0, Ok(root)),
        (root, root, server.uid, not_server(root)),
        (server, root, 0, differ(server, root)),
        (server, root, server.uid, Ok(server)),
        // Root whose ID equals the owner of the database is refused all the same.
        (root, server, 0, differ(root, server)),
    ] {
        assert_eq!(
            check_caller(database, base, euid),
            expected,
            "database {database:?}, base {base:?}, euid {euid}"
        );
    }
}

#[test]
fn check_caller_ignores_the_group() {
    let database = StateOwner { uid: 7, gid: 7 };
    let base = StateOwner { uid: 7, gid: 8 };
    for euid in [0, 7] {
        assert_eq!(check_caller(database, base, euid), Ok(database));
    }
}

/// Set in the child process: `<mode>:<uid>:<gid>`.
const ASSUME_CHILD: &str = "UNIMATRIX_TEST_ASSUME_CHILD";

/// The values of `field` in the status of the process and of the calling thread,
/// which must agree.
fn status_ids(field: &str) -> Vec<u32> {
    let read = |file: &str| -> Vec<u32> {
        let text = std::fs::read_to_string(file).unwrap();
        let line = text.lines().find_map(|l| l.strip_prefix(field)).unwrap();
        line.split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect()
    };
    let ids = read("/proc/self/status");
    assert_eq!(ids, read("/proc/thread-self/status"), "{field}");
    ids
}

/// The user to switch to: whoever runs the tests, or some other user if that is root.
fn switch_target() -> StateOwner {
    match (nix::unistd::geteuid(), nix::unistd::getegid()) {
        (uid, _) if uid.is_root() => StateOwner {
            uid: 65532,
            gid: 65532,
        },
        (uid, gid) => StateOwner {
            uid: uid.as_raw(),
            gid: gid.as_raw(),
        },
    }
}

/// Run `test` again as root in a child process, with `mode` and [`switch_target`] in
/// [`ASSUME_CHILD`], through `setpriv` with `privileges`. Fails without root.
fn run_child_as_root(test: &str, mode: &str, privileges: &[&str]) {
    let target = switch_target();
    let mut cmd = if nix::unistd::geteuid().is_root() {
        Command::new("env")
    } else {
        let mut sudo = Command::new("sudo");
        sudo.args(["-n", "env"]);
        sudo
    };
    // sudo drops the environment.
    if let Ok(libs) = std::env::var("LD_LIBRARY_PATH") {
        cmd.arg(format!("LD_LIBRARY_PATH={libs}"));
    }
    let out = cmd
        .arg(format!(
            "{ASSUME_CHILD}={mode}:{}:{}",
            target.uid, target.gid
        ))
        .arg("setpriv")
        .args(privileges)
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "--nocapture", "--test-threads=1"])
        .arg(format!("http::state_owner::tests::{test}"))
        .output()
        .expect("sudo or env must start");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    // The marker proves that the child ran the checks and not zero tests.
    assert!(
        out.status.success() && stdout.contains(&format!("child done: {mode}")),
        "child {mode} (needs root or passwordless sudo): {}\n{stdout}\n{stderr}",
        out.status
    );
}

/// In the child process: the mode and the user to switch to.
fn child_mode() -> Option<(String, StateOwner)> {
    let value = std::env::var(ASSUME_CHILD).ok()?;
    let mut parts = value.split(':');
    let mode = parts.next().unwrap().to_string();
    let mut id = || parts.next().unwrap().parse().unwrap();
    let owner = StateOwner {
        uid: id(),
        gid: id(),
    };
    Some((mode, owner))
}

#[test]
fn assume_switches_root_to_the_user_for_good() {
    let Some((mode, target)) = child_mode() else {
        // Extra groups, so that dropping them can be seen.
        return run_child_as_root(
            "assume_switches_root_to_the_user_for_good",
            "switch",
            &["--groups", "0,4,6"],
        );
    };
    assert_eq!(status_ids("Uid:"), [0; 4]);
    assert_eq!(status_ids("Groups:"), [0, 4, 6]);

    target.assume().unwrap();

    assert_eq!(status_ids("Uid:"), [target.uid; 4], "all four user IDs");
    assert_eq!(status_ids("Gid:"), [target.gid; 4], "all four group IDs");
    assert_eq!(status_ids("Groups:"), [target.gid]);
    let root = nix::unistd::Uid::from_raw(0);
    assert!(nix::unistd::setuid(root).is_err(), "no way back");
    assert!(nix::unistd::seteuid(root).is_err(), "no way back");
    assert!(StateOwner { uid: 0, gid: 0 }.assume().is_err());
    target.assume().expect("already that user");
    println!("child done: {mode}");
}

#[test]
fn assume_fails_without_the_capabilities() {
    let Some((mode, target)) = child_mode() else {
        for (mode, set) in [("no-setuid", "-setuid"), ("no-setgid", "-setgid")] {
            run_child_as_root(
                "assume_fails_without_the_capabilities",
                mode,
                &["--bounding-set", set],
            );
        }
        return;
    };
    let err = target.assume().unwrap_err().to_string();
    let uid = format!("(uid {})", target.uid);
    assert!(
        err.contains("cannot continue as the server's user") && err.contains(&uid),
        "{err}"
    );
    assert!(err.contains("nothing was written"), "{err}");
    assert_eq!(status_ids("Uid:"), [0; 4]);
    println!("child done: {mode}");
}

/// The IDs stay as they are, so this may run in the test process.
#[test]
fn assume_as_the_user_itself_changes_nothing() {
    let ids = || ["Uid:", "Gid:", "Groups:"].map(status_ids);
    let before = ids();
    let me = StateOwner {
        uid: nix::unistd::geteuid().as_raw(),
        gid: nix::unistd::getegid().as_raw(),
    };
    me.assume().unwrap();
    assert_eq!(ids(), before);
}
