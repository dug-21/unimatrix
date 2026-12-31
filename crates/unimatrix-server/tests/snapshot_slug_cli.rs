//! `unimatrix snapshot` through the built binary (vnc-051): local mode and the help texts.

mod snapshot_common;

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use snapshot_common::{Home, check_database};

const INDEX_FILES: [&str; 3] = [
    "unimatrix-vector.meta",
    "unimatrix.hnsw.data",
    "unimatrix.hnsw.graph",
];

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn new_dir(home: &Home, name: &str) -> PathBuf {
    let dir = home.root.join(name);
    fs::create_dir(&dir).unwrap();
    dir
}

fn assert_success(outcome: &(i32, String, String)) {
    let (code, stdout, stderr) = outcome;
    assert_eq!(*code, 0, "{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("snapshot written to "), "{stderr}");
    assert!(!stderr.contains("WARNING"), "{stderr}");
}

#[test]
fn test_out_success_is_private() {
    let home = Home::new();
    for file in INDEX_FILES {
        set_mode(&home.local.vector_dir.join(file), 0o644);
    }
    let dir = new_dir(&home, "out");
    let out = dir.join("s.db");

    let outcome = home.run_after(
        "umask 0000",
        &dir,
        &["snapshot", "--out", out.to_str().unwrap()],
    );

    assert_success(&outcome);
    assert!(outcome.2.contains(out.to_str().unwrap()), "{}", outcome.2);
    assert_eq!(names(&dir), ["s.db", "vector"]);
    assert_eq!(names(&dir.join("vector")), INDEX_FILES);
    assert_eq!(mode(&out), 0o600);
    assert_eq!(mode(&dir.join("vector")), 0o700);
    for file in INDEX_FILES {
        assert_eq!(mode(&dir.join("vector").join(file)), 0o600, "{file}");
    }
    assert_eq!(check_database(&out), ("ok".to_string(), 4));
}

#[test]
fn test_out_refuses_anything_that_exists() {
    let home = Home::new();
    let elsewhere = new_dir(&home, "elsewhere");
    fs::write(elsewhere.join("target"), b"target").unwrap();
    for case in ["file", "empty file", "directory", "link", "dangling link"] {
        let dir = new_dir(&home, case);
        let out = dir.join("s.db");
        match case {
            "file" => fs::write(&out, b"content").unwrap(),
            "empty file" => fs::write(&out, b"").unwrap(),
            "directory" => fs::create_dir(&out).unwrap(),
            "link" => symlink(elsewhere.join("target"), &out).unwrap(),
            _ => symlink(elsewhere.join("missing"), &out).unwrap(),
        }
        let inode = || fs::symlink_metadata(&out).unwrap().ino();
        let before = (home.tree(), inode());

        let (code, stdout, stderr) =
            home.run_in(&dir, &["snapshot", "--out", out.to_str().unwrap()]);

        assert_eq!(code, 1, "{case}: {stderr}");
        assert_eq!(stdout, "", "{case}");
        let expected = format!("'{}' already exists", out.display());
        assert!(stderr.contains(&expected), "{case}: {stderr}");
        assert!(stderr.contains("nothing was written"), "{case}: {stderr}");
        assert!((home.tree(), inode()) == before, "{case}");

        // The twin: only the name is different.
        assert_success(&home.run_in(&dir, &["snapshot", "--out", "free.db"]));
    }
}

#[test]
fn test_out_link_to_missing_database_of_another_project() {
    let home = Home::new();
    let other = home.home.join(".unimatrix/other");
    fs::create_dir(&other).unwrap();
    let dir = new_dir(&home, "out");
    symlink(other.join("unimatrix.db"), dir.join("s.db")).unwrap();
    let before = home.tree();

    let (code, _, stderr) = home.run_in(&dir, &["snapshot", "--out", "s.db"]);

    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(home.tree() == before);
    assert_eq!(names(&other), [""; 0]);
}

#[test]
fn test_out_bare_name() {
    let home = Home::new();
    for (dir, out) in [("bare", "s.db"), ("dot", "./s.db")] {
        let dir = new_dir(&home, dir);
        assert_success(&home.run_in(&dir, &["snapshot", "--out", out]));
        assert_eq!(names(&dir), ["s.db", "vector"], "{out}");
        assert_eq!(names(&dir.join("vector")), INDEX_FILES, "{out}");
        assert_eq!(check_database(&dir.join("s.db")), ("ok".to_string(), 4));
    }
}

#[test]
fn test_out_names_are_literal() {
    let home = Home::new();
    for (dir, name) in [
        ("uri", "file:x.db?mode=memory"),
        ("query", "a?b.db"),
        ("percent", "a%20b.db"),
    ] {
        let dir = new_dir(&home, dir);
        assert_success(&home.run_in(&dir, &["snapshot", "--out", name]));
        assert_eq!(names(&dir), [name, "vector"]);
        // A plain name, so that this check does not depend on how the name is opened.
        let plain = home.root.join("plain.db");
        fs::copy(dir.join(name), &plain).unwrap();
        assert_eq!(check_database(&plain), ("ok".to_string(), 4), "{name}");
    }
}

/// The database does not fit into the file size limit, the index does.
#[test]
fn test_out_retry_after_failure() {
    let home = Home::new();
    let dir = new_dir(&home, "out");
    fs::write(dir.join("neighbour"), b"neighbour").unwrap();
    let args = ["snapshot", "--out", "s.db"];

    let (code, stdout, stderr) = home.run_after("trap '' XFSZ; ulimit -f 64", &dir, &args);

    assert_eq!(code, 1, "{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("VACUUM INTO"), "{stderr}");
    // No advice to delete something, and no text about free space.
    assert!(!stderr.contains("delete"), "{stderr}");
    assert!(!stderr.contains("space"), "{stderr}");
    assert_eq!(names(&dir), ["neighbour"]);

    assert_success(&home.run_in(&dir, &args));
    assert_eq!(names(&dir), ["neighbour", "s.db", "vector"]);
    assert_eq!(fs::read(dir.join("neighbour")).unwrap(), b"neighbour");
}

/// An archive that others can write to and an unreadable store refuse `--slug` only.
#[test]
fn test_out_has_no_slug_mode_checks() {
    let home = Home::new();
    let archive = home.home.join("archive");
    fs::create_dir(&archive).unwrap();
    set_mode(&archive, 0o777);
    let unreadable = home.home.join(".unimatrix/unreadable");
    fs::create_dir(&unreadable).unwrap();
    set_mode(&unreadable, 0o000);
    let dir = new_dir(&home, "out");

    let outcome = home.run_in(&dir, &["snapshot", "--out", "s.db"]);

    set_mode(&unreadable, 0o700);
    assert_success(&outcome);
    assert_eq!(names(&dir), ["s.db", "vector"]);
    assert_eq!(names(&archive), [""; 0]);
}

/// Root stays root, although the store belongs to another user.
#[test]
fn test_out_as_root_does_not_switch_users() {
    let home = Home::new();
    let dir = new_dir(&home, "out");
    home.run_as_root(&dir, &["snapshot", "--out", "s.db"], |outcome| {
        assert_success(outcome);
        for file in ["s.db", "vector"] {
            assert_eq!(
                fs::symlink_metadata(dir.join(file)).unwrap().uid(),
                0,
                "{file}"
            );
        }
    });
    assert_eq!(names(&dir.join("vector")), INDEX_FILES);
}

#[test]
fn test_snapshot_without_target_is_a_usage_error() {
    let home = Home::new();
    let before = home.tree();
    let (code, stdout, stderr) = home.run_in(&home.root, &["snapshot"]);
    assert_eq!(code, 2, "{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("--out"), "{stderr}");
    assert!(home.tree() == before);
}

/// The long help of `command`, with single spaces.
fn help(command: &str) -> String {
    let home = Home::new();
    let (code, stdout, _) = home.run_in(&home.root, &[command, "--help"]);
    assert_eq!(code, 0);
    stdout.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn test_snapshot_help_keeps_the_warning() {
    let help = help("snapshot");
    for text in [
        "Take a full-fidelity snapshot of the active database",
        "ALL tables",
        "WARNING: The snapshot contains all database content including agent_id, session_id, \
         and query history.",
        "Nothing may exist at this path",
    ] {
        assert!(help.contains(text), "{text}: {help}");
    }
}

#[test]
fn test_slug_help_names_home_as_the_base() {
    for command in ["export", "import"] {
        let help = help(command);
        assert!(help.contains("$HOME/.unimatrix"), "{command}: {help}");
        assert!(
            help.contains("--project-dir does not select it"),
            "{command}: {help}"
        );
        assert!(!help.contains("derived from"), "{command}: {help}");
    }
}
