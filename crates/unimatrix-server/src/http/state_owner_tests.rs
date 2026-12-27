//! Tests for [`super`]: caller check, lock and replace. The chown paths need
//! root and are covered by the container smoke (`docker exec -u 0`).

use std::os::unix::fs::PermissionsExt;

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
