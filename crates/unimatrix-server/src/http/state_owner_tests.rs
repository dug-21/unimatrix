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
    assert_eq!(names(dir.path()), ["tokens.json"], "no lock file created");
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
    assert_eq!(names(dir.path()), ["f", TOKENS_LOCK]);
}

/// A failed chown (here: a non-root process acting as root) must not leave a
/// lock or temp file behind, and must leave the existing file alone.
#[test]
fn failed_chown_removes_what_it_created() {
    if nix::unistd::geteuid().is_root() {
        return; // root may chown to anyone, so the failure cannot be produced
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("tokens.json"), "old").unwrap();
    let root = StateOwner { uid: 0, gid: 0 };
    assert!(open_lock(&dir.path().join(TOKENS_LOCK), Some(root)).is_err());
    assert_eq!(names(dir.path()), ["tokens.json"]);

    let w = StateWriter {
        give_to: Some(root),
        ..StateWriter::acquire(dir.path()).unwrap()
    };
    assert!(w.replace("tokens.json", b"new").is_err());
    assert_eq!(names(dir.path()), ["tokens.json", TOKENS_LOCK]);
    assert_eq!(
        std::fs::read(dir.path().join("tokens.json")).unwrap(),
        b"old"
    );
}
