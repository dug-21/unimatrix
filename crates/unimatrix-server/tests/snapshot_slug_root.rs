//! `unimatrix snapshot --slug` as root and as a user who does not own the store (vnc-051 AC-43,
//! AC-49, D-065, D-070, D-090, D-093), through the built binary.
//!
//! Only the child process is elevated, with `sudo -n`. Without it, or without strace, these tests
//! fail (D-088).

mod snapshot_common;

use std::fs;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::Path;

use snapshot_common::{
    Home, INDEX_FILES, Outcome, assert_checks, assert_same, loaded_entries, mode, refused_alike,
    refused_alike_by, set_mode, strace, tree,
};
use tempfile::TempDir;

const SLUG: [&str; 3] = ["snapshot", "--slug", "acme"];
const NOT: &str = "not determined";
const FOREIGN: [&str; 6] = [
    "setpriv",
    "--reuid",
    "12345",
    "--regid",
    "12345",
    "--clear-groups",
];

/// Every call that changes the user or the groups.
const SWITCH: &str = "trace=setuid,setgid,setgroups,setreuid,setregid,setresuid,setresgid,\
                      setfsuid,setfsgid";

/// The lines of the trace of `calls` in a run as root, and the outcome.
fn traced(home: &Home, calls: &str, args: &[&str]) -> (Vec<String>, Outcome) {
    let tmp = TempDir::new().unwrap();
    let log = tmp.path().join("log");
    let trace = strace(&log, calls);
    let trace: Vec<&str> = trace.iter().map(String::as_str).collect();
    let outcome = home.run_with(home.sudo(&trace), &home.root, args);
    let log = fs::read_to_string(&log).expect("strace must write its log");
    assert!(log.contains("+++ exited with "), "{log}");
    (log.lines().map(String::from).collect(), outcome)
}

fn is_switch(line: &&String) -> bool {
    let calls = SWITCH.strip_prefix("trace=").unwrap();
    calls
        .split(',')
        .any(|call| line.contains(&format!(" {call}(")))
}

#[track_caller]
fn assert_no_command(error: &str) {
    for word in ["chown", "chmod", "project register"] {
        assert!(!error.contains(word), "{word} in {error}");
    }
}

/// AC-49: without an owner that is known, root does not become anyone.
#[test]
fn test_root_without_known_owner_does_not_switch() {
    let home = Home::with_slugs();
    fs::rename(&home.base, home.root.join("moved")).unwrap();
    symlink(".unimatrix", &home.base).unwrap();
    let reason = format!("cannot examine '{}': Too many levels", home.base.display());

    let (_, error) = refused_alike_by(&home, &SLUG, |args| {
        let (trace, outcome) = traced(&home, SWITCH, args);
        let switched: Vec<_> = trace.iter().filter(is_switch).collect();
        assert!(switched.is_empty(), "{args:?}: {switched:?}");
        outcome
    });
    assert!(error.contains(&reason), "{error}");
    assert_no_command(&error);
    // As a normal user: the same, and no refusal of the caller (D-070).
    let (plan, error) = refused_alike(&home, &SLUG);
    assert!(error.contains(&reason), "{error}");
    assert_checks(&plan, ["refused", NOT, NOT, NOT, NOT, NOT, NOT]);

    // The control: the same trace finds the switch if the owner is known.
    fs::remove_file(&home.base).unwrap();
    fs::rename(home.root.join("moved"), &home.base).unwrap();
    let calls = format!("{SWITCH},?mkdir,mkdirat,openat,?open");
    let (trace, (code, stdout, error)) = traced(&home, &calls, &SLUG);
    assert_eq!(code, 0, "{error}");
    let first = |what: &str| {
        let position = trace.iter().position(|line| line.contains(what));
        position.unwrap_or_else(|| panic!("no {what} in {trace:#?}"))
    };
    let switch = [" setgroups(", " setgid(", " setuid("].map(first);
    assert!(switch.is_sorted(), "{switch:?} {trace:#?}");
    let archive = format!("\"{}", home.archive.display());
    for write in [archive.as_str(), "/unimatrix.db\""] {
        assert!(switch[2] < first(write), "{write}: {trace:#?}");
    }

    // Everything belongs to the server's user, with private modes.
    let me = nix::unistd::getuid().as_raw();
    for (path, _, uid, ..) in tree(&home.root) {
        assert_eq!(uid, me, "{}", path.display());
    }
    for (path, ..) in tree(&home.archive) {
        assert_eq!(mode(&path) & 0o077, 0, "{}", path.display());
    }
    assert_eq!(loaded_entries(Path::new(stdout.trim_end())), 4);
}

/// D-065: the owner of the base stands in for the owner of a database that cannot be examined.
#[test]
fn test_stand_in_owner() {
    let home = foreign_home();
    let db = home.store("acme").join("unimatrix.db");
    fs::remove_file(&db).unwrap();
    symlink("unimatrix.db", &db).unwrap();
    let reason = format!("cannot examine '{}': Too many levels", db.display());

    let (plan, error) = refused_alike_by(&home, &SLUG, |args| {
        let (trace, outcome) = traced(&home, SWITCH, args);
        let setuid = format!(" setuid({})", nix::unistd::getuid());
        assert!(
            trace.iter().any(|line| line.contains(&setuid)),
            "{trace:#?}"
        );
        outcome
    });
    assert!(error.contains(&reason), "{error}");
    assert_no_command(&error);
    assert_checks(&plan, ["refused", "ok", NOT, NOT, NOT, NOT, NOT]);

    let (plan, error) = refused_alike_by(&home, &SLUG, |args| run_foreign(&home, args));
    assert_not_server_user(&error);
    assert_checks(&plan, [NOT, "refused", NOT, NOT, NOT, NOT, NOT]);
}

/// Everything can be searched and read by everyone, and `archive` has mode 0555.
fn foreign_home() -> Home {
    let mut home = Home::with_slugs();
    // A foreign user may not reach the build directory.
    let binary = home.root.join("unimatrix");
    fs::copy(&home.binary, &binary).unwrap();
    home.binary = binary;
    fs::create_dir(&home.archive).unwrap();
    for (path, mode, ..) in home.tree() {
        let dir = path.is_dir() || path == home.binary;
        assert_ne!(mode & 0o170000, 0o120000, "no links yet");
        set_mode(&path, if dir { 0o755 } else { 0o644 });
    }
    set_mode(&home.archive, 0o555);
    home
}

fn run_foreign(home: &Home, args: &[&str]) -> Outcome {
    home.run_with(home.sudo(&FOREIGN), &home.root, args)
}

#[track_caller]
fn assert_not_server_user(error: &str) {
    assert!(error.contains("not as uid 12345"), "{error}");
    let required = format!("uid {}", nix::unistd::getuid());
    assert!(error.contains(&required), "{error}");
}

/// AC-32, D-090, D-093: the permissions are judged only for the user who would write.
#[test]
fn test_refused_caller_skips_permission_checks() {
    // 1: a foreign user.
    let home = foreign_home();
    let (plan, error) = refused_alike_by(&home, &SLUG, |args| run_foreign(&home, args));
    assert_not_server_user(&error);
    assert_checks(&plan, ["ok", "refused", "ok", "ok", "ok", NOT, "ok"]);

    // 4 and 5: the server's user on the same tree.
    let (plan, error) = refused_alike(&home, &SLUG);
    let repair = format!("sudo chmod u+rwx '{}'", home.archive.display());
    assert!(error.contains(&repair), "{error}");
    assert_checks(&plan, ["ok", "ok", "ok", "ok", "ok", "refused", "ok"]);
    set_mode(&home.archive, 0o755);
    let (code, plan, error) = home.run(&["snapshot", "--slug", "acme", "--dry-run"]);
    assert_eq!(code, 0, "{error}");
    assert_checks(&plan, ["ok"; 7]);

    // 3: the foreign user cannot look into `archive`.
    set_mode(&home.archive, 0o700);
    let (plan, error) = refused_alike_by(&home, &SLUG, |args| run_foreign(&home, args));
    assert_not_server_user(&error);
    assert_checks(&plan, ["ok", "refused", "ok", "ok", NOT, NOT, NOT]);

    // 2: root, with a database and an archive of root in a base of the server's user.
    let home = foreign_home();
    home.as_root(&["chown", "0:0"], &home.store("acme").join("unimatrix.db"));
    home.as_root(&["chown", "0:0"], &home.archive);
    let run = |args: &[&str]| home.run_with(home.sudo(&[]), &home.root, args);
    let (plan, error) = refused_alike_by(&home, &SLUG, run);
    let me = nix::unistd::getuid();
    assert!(error.contains(&format!("uid {me}")), "{error}");
    assert!(error.contains("uid 0"), "{error}");
    assert_checks(&plan, ["ok", "refused", "ok", "ok", "ok", NOT, "ok"]);
}

/// Root without CAP_SETUID cannot become the server's user.
#[test]
fn test_failed_switch_is_a_refused_caller() {
    let home = foreign_home();
    set_mode(&home.archive, 0o755);
    let run = |args: &[&str]| {
        let wrapper = home.sudo(&["setpriv", "--bounding-set", "-setuid"]);
        home.run_with(wrapper, &home.root, args)
    };
    let (plan, error) = refused_alike_by(&home, &SLUG, run);
    assert!(
        error.contains("cannot continue as the server's user"),
        "{error}"
    );
    assert_checks(&plan, ["ok", "refused", "ok", "ok", "ok", NOT, "ok"]);
    // With the capability, the same tree is accepted.
    let (code, _, error) = home.run_with(home.sudo(&[]), &home.root, &SLUG);
    assert_eq!(code, 0, "{error}");
}

/// D-098, D-089: a link to a directory of another user is refused as a link, with no command.
#[test]
fn test_archive_link_to_directory_of_root() {
    let home = Home::with_slugs();
    let target = home.root.join("system");
    fs::create_dir(&target).unwrap();
    set_mode(&target, 0o777);
    home.as_root(&["chown", "0:0"], &target);
    symlink(&target, &home.archive).unwrap();
    let before = tree(&target);
    let (_, error) = refused_alike(&home, &SLUG);
    assert!(error.contains("/archive' is a link"), "{error}");
    assert_no_command(&error);
    assert_same(&tree(&target), &before, "target");
    assert_eq!(fs::metadata(&target).unwrap().uid(), 0);
    assert_eq!(
        snapshot_common::names(&home.store("acme").join("vector")),
        INDEX_FILES
    );
}
