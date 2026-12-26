//! Tests for [`super`]: live reload and rotation.

use std::os::unix::fs::PermissionsExt;

use super::*;

fn write(dir: &Path, body: &str) {
    let tmp = dir.join("fixture-tmp");
    std::fs::write(&tmp, body).unwrap();
    std::fs::rename(&tmp, dir.join(TOKEN_FILE_NAME)).unwrap();
}

#[test]
fn reader_follows_the_file_and_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let t = HostTokenFile::open(dir.path());
    assert_eq!(t.current(), None, "missing file");
    write(dir.path(), &format!("{}\n", "ab".repeat(32)));
    assert_eq!(t.current(), Some([0xab; 32]));
    write(dir.path(), "not a token");
    assert_eq!(t.current(), None, "malformed: never the last good value");
    write(dir.path(), &"cd".repeat(32));
    assert_eq!(t.current(), Some([0xcd; 32]));
    std::fs::remove_file(dir.path().join(TOKEN_FILE_NAME)).unwrap();
    assert_eq!(t.current(), None);
}

#[test]
fn unreadable_file_recovers_after_chmod() {
    if nix::unistd::geteuid().is_root() {
        return; // root reads 0000 files
    }
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &"ab".repeat(32));
    let path = dir.path().join(TOKEN_FILE_NAME);
    let chmod = |m| std::fs::set_permissions(&path, std::fs::Permissions::from_mode(m)).unwrap();
    chmod(0o000);
    let t = HostTokenFile::open(dir.path());
    assert_eq!(t.current(), None);
    chmod(0o600);
    assert_eq!(
        t.current(),
        Some([0xab; 32]),
        "chmod leaves the stamp alone"
    );
}

#[test]
fn rotate_replaces_value_and_reader_sees_it() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &"ab".repeat(32));
    let t = HostTokenFile::open(dir.path());
    assert_eq!(t.current(), Some([0xab; 32]));
    rotate(dir.path()).unwrap();
    let new = t.current().expect("valid token");
    assert_ne!(new, [0xab; 32]);
    let mode = std::fs::metadata(dir.path().join(TOKEN_FILE_NAME))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn rotate_recovers_a_malformed_file() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "garbage");
    rotate(dir.path()).unwrap();
    assert!(HostTokenFile::open(dir.path()).current().is_some());
}

#[test]
fn rotate_without_a_token_file_fails_and_creates_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let err = rotate(dir.path()).unwrap_err().to_string();
    assert!(err.contains("--project-dir"), "{err}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
