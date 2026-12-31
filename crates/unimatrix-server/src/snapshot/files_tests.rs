//! Tests of private creation, cleanup, sync and rename (vnc-051 C4).

use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::Command;

use tempfile::TempDir;

use super::*;
use crate::test_support::skip_if_root;

/// Set in the child process that runs with umask 0000.
const UMASK_CHILD: &str = "UNIMATRIX_TEST_FILES_UMASK_CHILD";

type Rename = fn(&Path, &Path) -> io::Result<()>;
const RENAMES: [(&str, Rename); 2] = [
    ("rename_no_replace", rename_no_replace),
    ("rename_checked", rename_checked),
];

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Whether anything is at `path`, also a dangling link.
fn present(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn undo(created: Created) -> String {
    created.undo("the cause".into()).to_string()
}

#[test]
fn test_files_are_private_under_umask_0() {
    if std::env::var_os(UMASK_CHILD).is_none() {
        // The umask is process-wide, so it is changed in a child process only.
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture", "--test-threads=1"])
            .arg("snapshot::files::tests::test_files_are_private_under_umask_0")
            .env(UMASK_CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        // The marker proves that the child ran the checks and not zero tests.
        assert!(
            out.status.success() && stdout.contains("child done"),
            "{}\n{stdout}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        return;
    }
    nix::sys::stat::umask(nix::sys::stat::Mode::empty());
    let tmp = TempDir::new().unwrap();
    let control = tmp.path().join("control");
    File::create(&control).unwrap();
    assert_eq!(mode(&control), 0o666, "the umask is not 0000");

    let (archive, partial) = (tmp.path().join("archive"), tmp.path().join("archive/p"));
    let mut created = Created::new();
    created.shared_dir(&archive).unwrap();
    created.dir(&partial).unwrap();
    let file = created.file(&partial.join("unimatrix.db")).unwrap();
    assert_eq!(mode(&archive), 0o700);
    assert_eq!(mode(&partial), 0o700);
    assert_eq!(file.metadata().unwrap().mode() & 0o7777, 0o600);
    println!("child done");
}

#[test]
fn test_create_is_exclusive() {
    let tmp = TempDir::new().unwrap();
    let at = |name: &str| tmp.path().join(name);
    fs::write(at("file"), "kept").unwrap();
    symlink(at("file"), at("link")).unwrap();
    symlink(at("missing"), at("dangling")).unwrap();
    let mut created = Created::new();
    for name in ["file", "link", "dangling"] {
        let error = created.file(&at(name)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "file {name}");
        let error = created.dir(&at(name)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "dir {name}");
    }
    assert!(!present(&at("missing")));
    assert_eq!(undo(created), "the cause");
    assert_eq!(fs::read_to_string(at("file")).unwrap(), "kept");
    assert!(present(&at("link")) && present(&at("dangling")));
}

#[test]
fn test_dir_does_not_create_parents() {
    let tmp = TempDir::new().unwrap();
    let error = Created::new().dir(&tmp.path().join("a/b")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(!present(&tmp.path().join("a")));
}

#[test]
fn test_undo_after_each_creation_removes_only_paths_of_the_run() {
    for steps in 0..=6 {
        let tmp = TempDir::new().unwrap();
        let at = |name: &str| tmp.path().join(name);
        fs::write(at("beside"), "kept").unwrap();
        fs::create_dir(at("other")).unwrap();
        fs::write(at("other/file"), "kept").unwrap();

        let mut created = Created::new();
        let creations: [&dyn Fn(&mut Created) -> io::Result<()>; 6] = [
            &|c| c.shared_dir(&at("archive")),
            &|c| c.shared_dir(&at("archive/slug")),
            &|c| c.dir(&at("archive/slug/t.partial")),
            &|c| c.dir(&at("archive/slug/t.partial/vector")),
            &|c| c.file(&at("archive/slug/t.partial/vector/x")).map(drop),
            &|c| c.file(&at("archive/slug/t.partial/unimatrix.db")).map(drop),
        ];
        for create in &creations[..steps] {
            create(&mut created).unwrap();
        }
        assert_eq!(undo(created), "the cause", "after {steps} steps");
        assert!(!present(&at("archive")), "after {steps} steps");
        assert_eq!(fs::read_to_string(at("beside")).unwrap(), "kept");
        assert_eq!(fs::read_to_string(at("other/file")).unwrap(), "kept");
    }
}

#[test]
fn test_shared_dir_that_existed_survives_undo() {
    let tmp = TempDir::new().unwrap();
    let archive = tmp.path().join("archive");
    fs::create_dir(&archive).unwrap();
    set_mode(&archive, 0o750);
    let mut created = Created::new();
    created.shared_dir(&archive).unwrap();
    assert_eq!(undo(created), "the cause");
    assert!(archive.is_dir());
    assert_eq!(mode(&archive), 0o750);
}

#[test]
fn test_shared_dir_used_by_another_run_survives_undo() {
    let tmp = TempDir::new().unwrap();
    let archive = tmp.path().join("archive");
    let mut created = Created::new();
    created.shared_dir(&archive).unwrap();
    fs::create_dir(archive.join("other-run")).unwrap();
    assert_eq!(undo(created), "the cause", "not a leftover");
    assert!(archive.join("other-run").is_dir());
}

#[test]
fn test_sidecars_created_later_are_removed_and_older_ones_survive() {
    for existing in SIDECAR_SUFFIXES {
        let tmp = TempDir::new().unwrap();
        // Appended to the whole name, not in place of an extension.
        let db = tmp.path().join("copy.v1.db");
        let sidecar = |suffix: &str| tmp.path().join(format!("copy.v1.db{suffix}"));
        fs::write(sidecar(existing), "older").unwrap();
        let mut created = Created::new();
        created.sidecars_of(&db).unwrap();
        created.file(&db).unwrap();
        for suffix in SIDECAR_SUFFIXES.iter().filter(|s| **s != existing) {
            fs::write(sidecar(suffix), "new").unwrap();
        }
        assert_eq!(undo(created), "the cause");
        let left: Vec<_> = fs::read_dir(tmp.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(left, [sidecar(existing)]);
        assert_eq!(fs::read_to_string(sidecar(existing)).unwrap(), "older");
    }
}

#[test]
fn test_dangling_link_at_sidecar_name_survives() {
    let tmp = TempDir::new().unwrap();
    let link = tmp.path().join("s.db-wal");
    symlink(tmp.path().join("missing"), &link).unwrap();
    let mut created = Created::new();
    created.sidecars_of(&tmp.path().join("s.db")).unwrap();
    assert_eq!(undo(created), "the cause");
    assert!(present(&link));
}

#[test]
fn test_undo_does_not_report_paths_already_gone() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("vector");
    let mut created = Created::new();
    created.dir(&dir).unwrap();
    created.file(&dir.join("x")).unwrap();
    created.file(&tmp.path().join("y")).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_file(tmp.path().join("y")).unwrap();
    assert_eq!(undo(created), "the cause");
}

#[test]
fn test_undo_removes_link_in_place_of_file_not_its_target() {
    let tmp = TempDir::new().unwrap();
    let at = |name: &str| tmp.path().join(name);
    fs::write(at("target"), "kept").unwrap();
    fs::create_dir(at("target_dir")).unwrap();
    fs::write(at("target_dir/inner"), "kept").unwrap();
    let mut created = Created::new();
    for (name, target) in [("a", "target"), ("b", "target_dir")] {
        created.file(&at(name)).unwrap();
        fs::remove_file(at(name)).unwrap();
        symlink(at(target), at(name)).unwrap();
    }
    assert_eq!(undo(created), "the cause");
    assert!(!present(&at("a")) && !present(&at("b")));
    assert_eq!(fs::read_to_string(at("target")).unwrap(), "kept");
    assert_eq!(fs::read_to_string(at("target_dir/inner")).unwrap(), "kept");
}

/// The planted directory has files of the same names, also below a second level.
#[test]
fn test_undo_does_not_follow_link_in_place_of_directory() {
    let tmp = TempDir::new().unwrap();
    let at = |name: &str| tmp.path().join(name);
    let mut created = Created::new();
    created.dir(&at("partial")).unwrap();
    created.dir(&at("partial/vector")).unwrap();
    created.file(&at("partial/vector/x")).unwrap();
    fs::rename(at("partial"), at("moved")).unwrap();
    fs::create_dir_all(at("store/vector")).unwrap();
    fs::write(at("store/vector/x"), "kept").unwrap();
    symlink(at("store"), at("partial")).unwrap();

    let message = undo(created);
    assert_eq!(fs::read_to_string(at("store/vector/x")).unwrap(), "kept");
    assert!(message.starts_with("the cause\n"), "{message}");
    for name in ["partial/vector/x", "partial/vector"] {
        let line = format!(
            "\n  cannot remove '{}': its directory was replaced",
            at(name).display()
        );
        assert!(message.contains(&line), "{message}");
    }
    let link = format!("\n  cannot remove '{}': ", at("partial").display());
    assert!(message.contains(&link), "{message}");
}

#[test]
fn test_undo_keeps_unknown_file_and_names_its_directory() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("partial");
    let mut created = Created::new();
    created.dir(&dir).unwrap();
    created.file(&dir.join("ours")).unwrap();
    fs::write(dir.join("unknown"), "kept").unwrap();
    let message = undo(created);
    assert_eq!(fs::read_to_string(dir.join("unknown")).unwrap(), "kept");
    assert!(!present(&dir.join("ours")));
    let start = format!("the cause\n  cannot remove '{}': ", dir.display());
    assert!(message.starts_with(&start), "{message}");
    assert_eq!(message.lines().count(), 2, "{message}");
}

#[test]
fn test_undo_names_cause_first_then_what_is_left() {
    if skip_if_root("test_undo_names_cause_first_then_what_is_left") {
        return;
    }
    let tmp = TempDir::new().unwrap();
    let parent = tmp.path().join("parent");
    fs::create_dir(&parent).unwrap();
    let mut created = Created::new();
    created.file(&parent.join("a")).unwrap();
    created.file(&tmp.path().join("b")).unwrap();
    set_mode(&parent, 0o500);
    let message = undo(created);
    set_mode(&parent, 0o700);
    assert!(present(&parent.join("a")) && !present(&tmp.path().join("b")));
    let denied = io::Error::from(Errno::EACCES);
    // Exact, so there is no other path and no advice to delete anything.
    let expected = format!(
        "the cause\n  cannot remove '{}': {denied}",
        parent.join("a").display()
    );
    assert_eq!(message, expected);
}

#[test]
fn test_drop_removes_nothing() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("partial");
    let mut created = Created::new();
    created.dir(&dir).unwrap();
    created.file(&dir.join("x")).unwrap();
    drop(created);
    assert!(dir.join("x").is_file());
}

#[test]
fn test_rename_records_the_new_name() {
    let tmp = TempDir::new().unwrap();
    let at = |name: &str| tmp.path().join(name);
    let mut created = Created::new();
    created.file(&at("tmp")).unwrap();
    created.rename(&at("tmp"), &at("final")).unwrap();
    assert!(present(&at("final")));
    // The old name is free again, and belongs to somebody else.
    fs::write(at("tmp"), "kept").unwrap();
    assert_eq!(undo(created), "the cause");
    assert!(!present(&at("final")));
    assert_eq!(fs::read_to_string(at("tmp")).unwrap(), "kept");
}

#[test]
fn test_failed_rename_keeps_the_old_name_recorded() {
    let tmp = TempDir::new().unwrap();
    let at = |name: &str| tmp.path().join(name);
    fs::write(at("final"), "kept").unwrap();
    let mut created = Created::new();
    created.file(&at("tmp")).unwrap();
    let error = created.rename(&at("tmp"), &at("final")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(undo(created), "the cause");
    assert!(!present(&at("tmp")));
    assert_eq!(fs::read_to_string(at("final")).unwrap(), "kept");
}

#[test]
fn test_remove_frees_the_name_for_the_same_run() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("x");
    let mut created = Created::new();
    created.file(&path).unwrap();
    created.remove(&path).unwrap();
    assert!(!present(&path));
    created.file(&path).unwrap();
    fs::remove_file(&path).unwrap();
    created.remove(&path).unwrap();
    // Forgotten, so a later file of somebody else is not removed.
    fs::write(&path, "kept").unwrap();
    assert_eq!(undo(created), "the cause");
    assert_eq!(fs::read_to_string(&path).unwrap(), "kept");
}

#[test]
fn test_rename_and_remove_refuse_paths_not_recorded() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("foreign");
    fs::write(&path, "kept").unwrap();
    let mut created = Created::new();
    assert!(created.remove(&path).is_err());
    assert!(created.rename(&path, &tmp.path().join("new")).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "kept");
}

#[test]
fn test_failed_remove_keeps_the_path_recorded() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("dir");
    let mut created = Created::new();
    created.dir(&dir).unwrap();
    fs::write(dir.join("unknown"), "").unwrap();
    assert!(created.remove(&dir).is_err());
    fs::remove_file(dir.join("unknown")).unwrap();
    assert_eq!(undo(created), "the cause");
    assert!(!present(&dir));
}

#[test]
fn test_rename_moves_to_a_missing_target() {
    for (name, rename) in RENAMES {
        let tmp = TempDir::new().unwrap();
        let (from, to) = (tmp.path().join("t.partial"), tmp.path().join("t"));
        fs::create_dir(&from).unwrap();
        fs::write(from.join("x"), "moved").unwrap();
        rename(&from, &to).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!present(&from), "{name}");
        assert_eq!(fs::read_to_string(to.join("x")).unwrap(), "moved", "{name}");
    }
}

#[test]
fn test_rename_replaces_nothing() {
    for (name, rename) in RENAMES {
        for case in [
            "empty directory",
            "filled directory",
            "file",
            "dangling link",
        ] {
            let tmp = TempDir::new().unwrap();
            let (from, to) = (tmp.path().join("t.partial"), tmp.path().join("t"));
            fs::create_dir(&from).unwrap();
            fs::write(from.join("x"), "source").unwrap();
            match case {
                "empty directory" => fs::create_dir(&to).unwrap(),
                "filled directory" => {
                    fs::create_dir(&to).unwrap();
                    fs::write(to.join("x"), "target").unwrap();
                }
                "file" => fs::write(&to, "target").unwrap(),
                _ => symlink(tmp.path().join("missing"), &to).unwrap(),
            }
            let before = fs::symlink_metadata(&to).unwrap();
            let error = rename(&from, &to).unwrap_err();
            assert_eq!(
                error.kind(),
                io::ErrorKind::AlreadyExists,
                "{name}, {case}: {error}"
            );
            let after = fs::symlink_metadata(&to).unwrap();
            assert_eq!(before.ino(), after.ino(), "{name}, {case}");
            if case == "filled directory" {
                assert_eq!(fs::read_to_string(to.join("x")).unwrap(), "target");
            }
            assert_eq!(fs::read_to_string(from.join("x")).unwrap(), "source");
            assert!(!present(&tmp.path().join("missing")), "{name}, {case}");
        }
    }
}

/// On a file source a plain rename would replace the target file without an error.
#[test]
fn test_rename_of_a_file_keeps_the_target_file() {
    for (name, rename) in RENAMES {
        let tmp = TempDir::new().unwrap();
        let (from, to) = (tmp.path().join("from"), tmp.path().join("to"));
        fs::write(&from, "source").unwrap();
        fs::write(&to, "target").unwrap();
        let error = rename(&from, &to).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "{name}");
        assert_eq!(fs::read_to_string(&from).unwrap(), "source", "{name}");
        assert_eq!(fs::read_to_string(&to).unwrap(), "target", "{name}");
    }
}

#[test]
fn test_sync_dir_error_is_returned() {
    let tmp = TempDir::new().unwrap();
    sync_dir(tmp.path()).unwrap();
    let error = sync_dir(&tmp.path().join("missing")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}

#[test]
fn test_sync_file_error_is_returned() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("x");
    fs::write(&path, "x").unwrap();
    sync_file(&path).unwrap();
    let error = sync_file(&tmp.path().join("missing")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}
