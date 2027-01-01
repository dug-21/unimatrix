//! Everything that refuses `unimatrix snapshot --slug`, through the built binary, as a dry run
//! and as a real run (vnc-051 AC-33), and the output of the dry run.
//!
//! Each case has a success twin: the same tree without the defect. Cases that need root to run
//! the command are in `snapshot_slug_root.rs`. Links to one exact snapshot name, which holds the
//! time, are in `src/snapshot/slug_tests.rs`.

mod snapshot_common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use snapshot_common::{
    Home, archive_with, assert_succeeds, refused_alike, refused_alike_by, set_basename, set_mode,
};

const COMMAND_WORDS: [&str; 5] = ["chown", "chmod", "sudo", "busybox", "to repair"];

/// Whether the error may contain a repair command.
#[derive(Clone, Copy, PartialEq)]
enum Repair {
    /// With this command.
    Command(&'static str),
    None,
}
use Repair::{Command as Run, None as NoRepair};

struct Case {
    name: &'static str,
    slug: &'static str,
    setup: fn(&Home),
    /// A part of the error. `{home}` stands for `HOME`, `{root}` for the directory above.
    needle: &'static str,
    repair: Repair,
    /// Undo `setup`, if the same tree must then be accepted. `None`: the case has no twin.
    undo: Option<fn(&Home)>,
}

const fn case(
    name: &'static str,
    setup: fn(&Home),
    needle: &'static str,
    repair: Repair,
    undo: fn(&Home),
) -> Case {
    Case {
        name,
        slug: "acme",
        setup,
        needle,
        repair,
        undo: Some(undo),
    }
}

const fn invalid(name: &'static str, slug: &'static str, needle: &'static str) -> Case {
    Case {
        name,
        slug,
        setup: |_| (),
        needle,
        repair: NoRepair,
        undo: None,
    }
}

/// Mode 0700 for the archive and what is in it.
fn open_archive(home: &Home) {
    set_mode(&home.archive, 0o700);
    if home.archive.join("acme").exists() {
        set_mode(&home.archive.join("acme"), 0o700);
    }
}

fn link_archive(home: &Home, target: &Path) {
    symlink(target, &home.archive).unwrap();
}

fn unlink_archive(home: &Home) {
    fs::remove_file(&home.archive).unwrap();
}

/// `beta/vector` becomes a link to `target`.
fn link_beta_vector(home: &Home, target: impl AsRef<Path>) {
    let vector = home.store("beta").join("vector");
    fs::rename(&vector, home.root.join("moved")).unwrap();
    symlink(target, vector).unwrap();
}

fn restore_beta_vector(home: &Home) {
    let vector = home.store("beta").join("vector");
    fs::remove_file(&vector).unwrap();
    fs::rename(home.root.join("moved"), vector).unwrap();
}

/// A directory outside `HOME` that cannot be read, and a link to it.
fn link_to_closed(home: &Home, link: &Path) {
    let closed = home.root.join("closed");
    fs::create_dir(&closed).unwrap();
    set_mode(&closed, 0);
    if link.is_dir() {
        fs::remove_dir_all(link).unwrap();
    }
    symlink(&closed, link).unwrap();
}

fn open_closed(home: &Home) {
    set_mode(&home.root.join("closed"), 0o755);
}

/// The store base moves to another disk and becomes a link.
fn link_base(home: &Home) {
    let disk = home.root.join("disk");
    fs::rename(&home.base, &disk).unwrap();
    symlink(&disk, &home.base).unwrap();
}

/// `HOME` moves to another place and becomes a link.
fn link_home(home: &Home) {
    let real = home.root.join("real");
    fs::rename(&home.home, &real).unwrap();
    symlink(&real, &home.home).unwrap();
}

const TOO_LONG: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// A new check adds a row here.
const CASES: &[Case] = &[
    // --- AC-04, AC-05: the slug ---
    Case {
        slug: "gamma",
        ..case(
            "unknown slug",
            |_| (),
            "no store found for slug 'gamma' at {home}/.unimatrix/gamma/unimatrix.db",
            NoRepair,
            |home| drop(home.seed("gamma")),
        )
    },
    invalid("reserved v1", "v1", "'v1' is reserved"),
    invalid("reserved health", "health", "'health' is reserved"),
    invalid("reserved observe", "observe", "'observe' is reserved"),
    invalid("reserved tools", "tools", "'tools' is reserved"),
    invalid("traversal", "../x", "invalid project slug '../x'"),
    invalid("upper case", "ACME", "invalid project slug 'ACME'"),
    invalid("empty", "", "invalid project slug ''"),
    invalid("too long", TOO_LONG, "invalid project slug 'aaa"),
    // --- AC-46, D-057: the store itself ---
    case(
        "plain file as store",
        |home| {
            fs::rename(home.store("acme"), home.root.join("moved")).unwrap();
            fs::write(home.store("acme"), "file").unwrap();
        },
        "no store found for slug 'acme'",
        NoRepair,
        |home| {
            fs::remove_file(home.store("acme")).unwrap();
            fs::rename(home.root.join("moved"), home.store("acme")).unwrap();
        },
    ),
    case(
        "link loop at the database",
        |home| {
            let db = home.store("acme").join("unimatrix.db");
            fs::rename(&db, home.root.join("moved")).unwrap();
            symlink("unimatrix.db", db).unwrap();
        },
        "cannot examine '{home}/.unimatrix/acme/unimatrix.db': Too many levels",
        NoRepair,
        |home| {
            let db = home.store("acme").join("unimatrix.db");
            fs::remove_file(&db).unwrap();
            fs::rename(home.root.join("moved"), db).unwrap();
        },
    ),
    case(
        "unreadable source store",
        |home| set_mode(&home.store("acme"), 0),
        "cannot examine '{home}/.unimatrix/acme' for links",
        Run("chmod u+rx '{home}/.unimatrix/acme'"),
        |home| set_mode(&home.store("acme"), 0o700),
    ),
    // --- AC-49 as a normal user (D-070) ---
    case(
        "link loop at the store base",
        |home| {
            fs::rename(&home.base, home.root.join("moved")).unwrap();
            symlink(".unimatrix", &home.base).unwrap();
        },
        "cannot examine '{home}/.unimatrix': Too many levels",
        NoRepair,
        |home| {
            fs::remove_file(&home.base).unwrap();
            fs::rename(home.root.join("moved"), &home.base).unwrap();
        },
    ),
    // --- AC-20, D-027, D-031: vector and the index files ---
    case(
        "dangling vector",
        |home| {
            let vector = home.store("acme").join("vector");
            fs::rename(&vector, home.root.join("moved")).unwrap();
            symlink(home.root.join("gone"), vector).unwrap();
        },
        "'{home}/.unimatrix/acme/vector' is a link, but its target '{root}/gone' is missing",
        NoRepair,
        |home| fs::rename(home.root.join("moved"), home.root.join("gone")).unwrap(),
    ),
    case(
        "link loop at vector",
        |home| {
            let vector = home.store("acme").join("vector");
            fs::rename(&vector, home.root.join("moved")).unwrap();
            symlink("vector", vector).unwrap();
        },
        "cannot examine '{home}/.unimatrix/acme/vector': Too many levels",
        NoRepair,
        |home| {
            let vector = home.store("acme").join("vector");
            fs::remove_file(&vector).unwrap();
            fs::rename(home.root.join("moved"), vector).unwrap();
        },
    ),
    case(
        "unreadable vector",
        |home| set_mode(&home.store("acme").join("vector"), 0),
        "cannot examine '{home}/.unimatrix/acme/vector' for links",
        Run("chmod u+rx '{home}/.unimatrix/acme/vector'"),
        |home| set_mode(&home.store("acme").join("vector"), 0o700),
    ),
    case(
        "linked index file",
        |home| {
            let graph = home.store("acme").join("vector/unimatrix.hnsw.graph");
            fs::rename(&graph, home.root.join("moved")).unwrap();
            symlink(home.root.join("moved"), graph).unwrap();
        },
        "'{home}/.unimatrix/acme/vector/unimatrix.hnsw.graph' is not a regular file",
        NoRepair,
        |home| {
            let graph = home.store("acme").join("vector/unimatrix.hnsw.graph");
            fs::remove_file(&graph).unwrap();
            fs::rename(home.root.join("moved"), graph).unwrap();
        },
    ),
    case(
        "basename in another directory",
        |home| set_basename(home, "unimatrix", "../x"),
        "names a file outside the index directory",
        NoRepair,
        |home| set_basename(home, "../x", "unimatrix"),
    ),
    case(
        "absolute basename",
        |home| set_basename(home, "unimatrix", "/tmp/x"),
        "names a file outside the index directory",
        NoRepair,
        |home| set_basename(home, "/tmp/x", "unimatrix"),
    ),
    // --- AC-10 (a): the archive is no real directory ---
    case(
        "archive leads to a store",
        |home| link_archive(home, &home.store("beta")),
        "'{home}/archive' is a link",
        NoRepair,
        unlink_archive,
    ),
    case(
        "archive leads to a harmless directory",
        |home| link_archive(home, &home.project),
        "'{home}/archive' is a link",
        NoRepair,
        unlink_archive,
    ),
    case(
        "archive leads to a directory of root",
        |home| link_archive(home, Path::new("/etc")),
        "'{home}/archive' is a link",
        NoRepair,
        unlink_archive,
    ),
    case(
        "archive is a dangling link",
        |home| link_archive(home, &home.root.join("gone")),
        "'{home}/archive' is a link",
        NoRepair,
        unlink_archive,
    ),
    case(
        "archive is a file",
        |home| fs::write(&home.archive, "file").unwrap(),
        "'{home}/archive' is not a directory",
        NoRepair,
        unlink_archive,
    ),
    case(
        "archive/<slug> is a link",
        |home| {
            archive_with(home, 0o700, None);
            symlink(&home.project, home.archive.join("acme")).unwrap();
        },
        "'{home}/archive/acme' is a link",
        NoRepair,
        |home| fs::remove_file(home.archive.join("acme")).unwrap(),
    ),
    // --- AC-10 (b), (d): a store at the target ---
    case(
        "the base leads into the archive",
        |home| {
            archive_with(home, 0o700, None);
            fs::rename(&home.base, home.archive.join("acme")).unwrap();
            set_mode(&home.archive.join("acme"), 0o700);
            symlink("archive/acme", &home.base).unwrap();
        },
        "would be inside '{home}/.unimatrix'",
        NoRepair,
        |home| {
            fs::remove_file(&home.base).unwrap();
            fs::rename(home.archive.join("acme"), &home.base).unwrap();
        },
    ),
    case(
        "archive holds a database",
        |home| {
            archive_with(home, 0o700, None);
            fs::write(home.archive.join("unimatrix.db"), "").unwrap();
        },
        "'{home}/archive' holds a project database",
        NoRepair,
        |home| fs::remove_file(home.archive.join("unimatrix.db")).unwrap(),
    ),
    case(
        "archive/<slug> holds a database",
        |home| {
            archive_with(home, 0o700, Some(0o700));
            fs::write(home.archive.join("acme/unimatrix.db"), "").unwrap();
        },
        "'{home}/archive/acme' holds a project database",
        NoRepair,
        |home| fs::remove_file(home.archive.join("acme/unimatrix.db")).unwrap(),
    ),
    // --- AC-10 (c), (e): a link into the target, present and missing ---
    case(
        "a store leads to the archive",
        |home| symlink(&home.archive, home.store("linked")).unwrap(),
        "would be inside '{home}/.unimatrix/linked'",
        NoRepair,
        |home| fs::remove_file(home.store("linked")).unwrap(),
    ),
    case(
        "a vector leads to the missing archive/<slug>",
        |home| link_beta_vector(home, home.archive.join("acme")),
        "'{home}/.unimatrix/beta/vector' leads to '{home}/archive/acme'",
        NoRepair,
        restore_beta_vector,
    ),
    case(
        "a vector leads to the existing archive/<slug>",
        |home| {
            archive_with(home, 0o700, Some(0o700));
            link_beta_vector(home, home.archive.join("acme"));
        },
        "'{home}/.unimatrix/beta/vector' leads to '{home}/archive/acme'",
        NoRepair,
        restore_beta_vector,
    ),
    case(
        "a relative link",
        |home| link_beta_vector(home, "../../archive"),
        "'{home}/.unimatrix/beta/vector' leads to '{home}/archive'",
        NoRepair,
        restore_beta_vector,
    ),
    case(
        "a chain of links",
        |home| {
            symlink(home.archive.join("acme"), home.root.join("hop")).unwrap();
            link_beta_vector(home, home.root.join("hop"));
        },
        "'{home}/.unimatrix/beta/vector' leads to '{home}/archive/acme'",
        NoRepair,
        restore_beta_vector,
    ),
    case(
        "a vector leads to HOME",
        |home| link_beta_vector(home, &home.home),
        "'{home}/.unimatrix/beta/vector' leads to '{home}'",
        NoRepair,
        restore_beta_vector,
    ),
    // --- AC-45: others can write ---
    case(
        "archive 0770",
        |home| archive_with(home, 0o770, None),
        "others can write to '{home}/archive' (mode 0770",
        Run("chmod go-w '{home}/archive'"),
        open_archive,
    ),
    case(
        "archive 0775",
        |home| archive_with(home, 0o775, None),
        "others can write to '{home}/archive' (mode 0775",
        Run("chmod go-w '{home}/archive'"),
        open_archive,
    ),
    case(
        "archive 0707",
        |home| archive_with(home, 0o707, None),
        "others can write to '{home}/archive' (mode 0707",
        Run("chmod go-w '{home}/archive'"),
        open_archive,
    ),
    case(
        "archive 0777",
        |home| archive_with(home, 0o777, None),
        "others can write to '{home}/archive' (mode 0777",
        Run("chmod go-w '{home}/archive'"),
        open_archive,
    ),
    case(
        "archive 1777",
        |home| archive_with(home, 0o1777, None),
        "others can write to '{home}/archive' (mode 1777",
        Run("chmod go-w '{home}/archive'"),
        open_archive,
    ),
    case(
        "archive/<slug> 0770",
        |home| archive_with(home, 0o755, Some(0o770)),
        "others can write to '{home}/archive/acme' (mode 0770",
        Run("chmod go-w '{home}/archive/acme'"),
        open_archive,
    ),
    case(
        "archive/<slug> 0707",
        |home| archive_with(home, 0o755, Some(0o707)),
        "others can write to '{home}/archive/acme' (mode 0707",
        Run("chmod go-w '{home}/archive/acme'"),
        open_archive,
    ),
    case(
        "archive/<slug> 0777",
        |home| archive_with(home, 0o755, Some(0o777)),
        "others can write to '{home}/archive/acme' (mode 0777",
        Run("chmod go-w '{home}/archive/acme'"),
        open_archive,
    ),
    case(
        "archive/<slug> 1777",
        |home| archive_with(home, 0o755, Some(0o1777)),
        "others can write to '{home}/archive/acme' (mode 1777",
        Run("chmod go-w '{home}/archive/acme'"),
        open_archive,
    ),
    // --- AC-45, AC-50: not usable by the server's user ---
    case(
        "archive/<slug> 0500",
        |home| archive_with(home, 0o700, Some(0o500)),
        "cannot write to '{home}/archive/acme'",
        Run("chmod u+rwx '{home}/archive/acme'"),
        open_archive,
    ),
    case(
        "archive/<slug> 0300",
        |home| archive_with(home, 0o700, Some(0o300)),
        "cannot read '{home}/archive/acme'",
        Run("chmod u+rwx '{home}/archive/acme'"),
        open_archive,
    ),
    case(
        "archive 0500",
        |home| archive_with(home, 0o500, None),
        "cannot write to '{home}/archive'",
        Run("chmod u+rwx '{home}/archive'"),
        open_archive,
    ),
    case(
        "archive 0300",
        |home| archive_with(home, 0o300, None),
        "cannot read '{home}/archive'",
        Run("chmod u+rwx '{home}/archive'"),
        open_archive,
    ),
    case(
        "archive 0600",
        |home| archive_with(home, 0o600, Some(0o700)),
        "cannot search '{home}/archive'",
        Run("chmod u+rwx '{home}/archive'"),
        open_archive,
    ),
    case(
        "HOME 0300",
        |home| set_mode(&home.home, 0o300),
        "cannot read '{home}'",
        NoRepair,
        |home| set_mode(&home.home, 0o700),
    ),
    case(
        "HOME 0555 without archive",
        |home| set_mode(&home.home, 0o555),
        "cannot write to '{home}'",
        NoRepair,
        // The same HOME with a usable archive is accepted.
        |home| {
            set_mode(&home.home, 0o700);
            archive_with(home, 0o700, None);
            set_mode(&home.home, 0o555);
        },
    ),
    // --- AC-46: cannot be examined ---
    case(
        "unreadable neighbour",
        |home| {
            fs::create_dir(home.store("closed")).unwrap();
            set_mode(&home.store("closed"), 0);
        },
        "cannot examine '{home}/.unimatrix/closed' for links",
        Run("chmod u+rx '{home}/.unimatrix/closed'"),
        |home| set_mode(&home.store("closed"), 0o700),
    ),
    case(
        "unreadable vector of a neighbour",
        |home| set_mode(&home.store("beta").join("vector"), 0),
        "cannot examine '{home}/.unimatrix/beta/vector' for links",
        Run("chmod u+rx '{home}/.unimatrix/beta/vector'"),
        |home| set_mode(&home.store("beta").join("vector"), 0o700),
    ),
    case(
        "unreadable store base",
        |home| set_mode(&home.base, 0o300),
        "cannot examine '{home}/.unimatrix' for links",
        Run("chmod u+rx '{home}/.unimatrix'"),
        |home| set_mode(&home.base, 0o700),
    ),
    case(
        "the source's vector leads to an unreadable directory outside",
        |home| link_to_closed(home, &home.store("acme").join("vector")),
        "cannot examine '{root}/closed': Permission denied",
        NoRepair,
        |home| {
            open_closed(home);
            let index = home.store("beta").join("vector");
            for name in snapshot_common::INDEX_FILES {
                fs::copy(index.join(name), home.root.join("closed").join(name)).unwrap();
            }
        },
    ),
    case(
        "a neighbour's vector leads to an unreadable directory outside",
        |home| link_to_closed(home, &home.store("beta").join("vector")),
        "cannot examine '{root}/closed': Permission denied",
        NoRepair,
        open_closed,
    ),
    case(
        "a store leads to an unreadable directory outside",
        |home| link_to_closed(home, &home.store("linked")),
        "cannot examine '{root}/closed': Permission denied",
        NoRepair,
        open_closed,
    ),
    case(
        "a vector leads to an unreadable directory inside the base",
        |home| {
            fs::create_dir_all(home.store("gamma/closed")).unwrap();
            link_beta_vector(home, home.store("gamma/closed"));
            set_mode(&home.store("gamma/closed"), 0);
        },
        "cannot examine '{home}/.unimatrix/gamma/closed' for links",
        Run("chmod u+rx '{home}/.unimatrix/gamma/closed'"),
        |home| set_mode(&home.store("gamma/closed"), 0o700),
    ),
    // D-098: no command behind a linked base.
    case(
        "unreadable store in a linked base",
        |home| {
            link_base(home);
            set_mode(&home.root.join("disk/beta"), 0);
        },
        "cannot examine '{root}/disk/beta': Permission denied",
        NoRepair,
        |home| set_mode(&home.root.join("disk/beta"), 0o700),
    ),
    case(
        "unreadable linked base",
        |home| {
            link_base(home);
            set_mode(&home.root.join("disk"), 0o300);
        },
        "cannot examine '{root}/disk': Permission denied",
        NoRepair,
        |home| set_mode(&home.root.join("disk"), 0o700),
    ),
    // D-116: nor if `HOME` is a link.
    case(
        "unreadable neighbour, HOME is a link",
        |home| {
            link_home(home);
            set_mode(&home.store("beta"), 0);
        },
        "cannot examine '{root}/real/.unimatrix/beta': Permission denied",
        NoRepair,
        |home| set_mode(&home.store("beta"), 0o700),
    ),
    case(
        "archive 0775, HOME is a link",
        |home| {
            link_home(home);
            archive_with(home, 0o775, None);
        },
        "others can write to '",
        NoRepair,
        |home| set_mode(&home.archive, 0o700),
    ),
    // D-076: any other error.
    case(
        "a neighbour's link has a target name that is too long",
        |home| symlink("n".repeat(256), home.store("beta").join("x")).unwrap(),
        "File name too long",
        NoRepair,
        |home| fs::remove_file(home.store("beta").join("x")).unwrap(),
    ),
];

#[test]
fn test_dry_run_and_real_run_refuse_alike() {
    for case in CASES {
        eprintln!("case: {}", case.name);
        let home = Home::with_slugs();
        (case.setup)(&home);
        let expand = |text: &str| {
            text.replace("{home}", home.home.to_str().unwrap())
                .replace("{root}", home.root.to_str().unwrap())
        };

        let (plan, error) = refused_alike(&home, &["snapshot", "--slug", case.slug]);

        let needle = expand(case.needle);
        assert!(error.contains(&needle), "no {needle:?} in {error}");
        match case.repair {
            Run(command) => {
                let host = format!("on this host:       sudo {}\n", expand(command));
                assert!(error.contains(&host), "no {host:?} in {error}");
                assert!(error.contains("docker run --rm -v <mount>:"), "{error}");
                assert!(!error.contains("project register"), "{error}");
            }
            NoRepair => {
                let found = COMMAND_WORDS.iter().find(|word| error.contains(*word));
                assert_eq!(found, None, "{error}");
            }
        }
        assert!(plan.contains("\n  refused  "), "{plan}");
        if let Some(undo) = case.undo {
            undo(&home);
            assert_succeeds(&home, case.slug);
        }
    }
}

/// D-122: whoever can write to a store chooses the target of its `vector`. The name must not
/// reach the terminal as it is, and must not look like a repair of ours.
#[test]
fn test_hostile_target_of_dangling_vector() {
    const PLANTED: &str =
        "gone\x1b[2J\x07\u{9b}31m\n  to repair it, run\n    on this host:       sudo x";
    const SHOWN: &str =
        r"gone\033[2J\007\302\23331m\012  to repair it, run\012    on this host:       sudo x";
    let home = Home::with_slugs();
    let vector = home.store("acme").join("vector");
    fs::rename(&vector, home.root.join("moved")).unwrap();
    let absolute = home.root.join(PLANTED);
    let relative = Path::new("..").join(PLANTED);
    for (target, shown) in [
        (absolute, format!("$'{}/{SHOWN}'", home.root.display())),
        (
            relative,
            format!("$'{}/../{SHOWN}'", home.store("acme").display()),
        ),
    ] {
        symlink(&target, &vector).unwrap();
        let (plan, error) = refused_alike(&home, &["snapshot", "--slug", "acme"]);
        let text = format!(
            "'{}' is a link, but its target {shown} is missing; restore the target or correct \
             the link",
            vector.display()
        );
        assert_eq!(error, format!("Error: {text}\n  nothing was written\n"));
        assert!(
            plan.contains(&format!("  refused  vector directory: {text}\n")),
            "{plan}"
        );
        for output in [&plan, &error] {
            assert!(
                !output.contains(|c: char| c.is_control() && c != '\n'),
                "{output:?}"
            );
            let planted = |line: &str| {
                let line = line.trim_start();
                line.starts_with("to repair") || line.starts_with("on this host")
            };
            assert!(!output.lines().any(planted), "{output}");
        }
        fs::remove_file(&vector).unwrap();
    }
    fs::rename(home.root.join("moved"), &vector).unwrap();
    assert_succeeds(&home, "acme");
}

/// AC-04 and AC-39.
#[test]
fn test_unknown_slug_text() {
    let home = Home::with_slugs();
    let (_, error) = refused_alike(&home, &["snapshot", "--slug", "gamma"]);
    assert!(error.contains("store base comes from HOME"), "{error}");
    assert!(
        error.contains("--project-dir does not select it"),
        "{error}"
    );
    assert!(!error.contains("check --project-dir"), "{error}");
}

/// AC-30: without the option, with another project, and with a directory that does not exist.
#[test]
fn test_project_dir_selects_nothing() {
    let home = Home::with_slugs();
    let gone = home.root.join("gone");
    let run = |args: &[&str]| home.run_raw(Command::new("env"), &home.root, args);
    for project in [None, Some(&home.project), Some(&home.home)] {
        let mut args = Vec::new();
        if let Some(dir) = project {
            args.extend(["--project-dir", dir.to_str().unwrap()]);
        }
        args.extend(["snapshot", "--slug", "acme"]);
        let (code, stdout, error) = run(&args);
        assert_eq!(code, 0, "{error}");
        let archive = home.archive.join("acme");
        assert!(stdout.starts_with(archive.to_str().unwrap()), "{stdout}");
        assert_eq!(snapshot_common::names(&home.base), ["acme", "beta"]);
    }

    let args = [
        "--project-dir",
        gone.to_str().unwrap(),
        "snapshot",
        "--slug",
        "acme",
    ];
    let (plan, error) = refused_alike_by(&home, &args, run);
    assert_eq!(plan, "", "no plan without a project directory");
    let named = format!("cannot use --project-dir '{}'", gone.display());
    assert!(error.contains(&named), "{error}");
}

/// AC-42 on a real filesystem that is too small.
#[test]
fn test_too_little_space() {
    let home = Home::with_slugs();
    fs::create_dir(&home.archive).unwrap();
    let options = "size=64k,mode=700,uid=$,gid=$".replace('$', &nix::unistd::getuid().to_string());
    home.as_root(
        &["mount", "-t", "tmpfs", "-o", &options, "tmpfs"],
        &home.archive,
    );
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        refused_alike(&home, &["snapshot", "--slug", "acme"])
    }));
    home.as_root(&["umount"], &home.archive);
    let (plan, error) = result.unwrap();
    let text = format!("not enough free space in '{}': ", home.archive.display());
    assert!(error.contains(&text), "{error}");
    assert!(error.contains(" 65536 bytes available"), "{error}");
    assert!(plan.contains("  refused  free space: "), "{plan}");
    set_mode(&home.archive, 0o700);
    assert_succeeds(&home, "acme");
}

/// D-114: the name of a linked database leaves no room for `-wal`, so the size of that file cannot
/// be determined. Both forms refuse. (A `-wal` that is a link loop is refused earlier, as a store
/// entry.)
#[test]
fn test_needed_space_unknown() {
    let home = Home::with_slugs();
    let db = home.store("acme").join("unimatrix.db");
    let disk = home.root.join("d".repeat(253));
    fs::rename(&db, &disk).unwrap();
    symlink(&disk, &db).unwrap();

    let (plan, error) = refused_alike(&home, &["snapshot", "--slug", "acme"]);

    let reason = fs::metadata(format!("{}-wal", disk.display())).unwrap_err();
    let text = format!("cannot determine the space needed: {reason}");
    assert!(error.contains(&text), "{error}");
    let line = format!("  refused  free space: {text}");
    assert!(plan.contains(&line), "{plan}");
    assert!(!home.archive.exists());

    fs::remove_file(&db).unwrap();
    fs::rename(&disk, &db).unwrap();
    assert_succeeds(&home, "acme");
}

/// D-110, R-12.6: as above for `--out`, whose directory is asked. The same command works later.
#[test]
fn test_out_too_little_space() {
    let home = Home::new();
    let dir = home.root.join("out");
    fs::create_dir(&dir).unwrap();
    let options = "size=64k,mode=700,uid=$,gid=$".replace('$', &nix::unistd::getuid().to_string());
    home.as_root(&["mount", "-t", "tmpfs", "-o", &options, "tmpfs"], &dir);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fs::write(dir.join("neighbour"), b"neighbour").unwrap();
        let args = ["snapshot", "--out", "s.db"];
        let before = home.tree();

        let (code, stdout, error) = home.run_in(&dir, &args);

        assert_eq!((code, stdout.as_str()), (1, ""), "{error}");
        let text = format!("not enough free space in '{}': ", dir.display());
        assert!(error.contains(&text), "{error}");
        assert!(error.contains(" bytes needed, "), "{error}");
        // One page holds the neighbour.
        assert!(error.contains(" 61440 bytes available"), "{error}");
        assert!(error.contains("nothing was written"), "{error}");
        snapshot_common::assert_same(&home.tree(), &before, "refused --out");

        home.as_root(&["mount", "-o", "remount,size=64m"], &dir);
        let (code, stdout, error) = home.run_in(&dir, &args);
        assert_eq!((code, stdout.as_str()), (0, ""), "{error}");
        let names = snapshot_common::names(&dir);
        assert_eq!(names, ["neighbour", "s.db", "vector"]);
        assert_eq!(fs::read(dir.join("neighbour")).unwrap(), b"neighbour");
    }));
    home.as_root(&["umount"], &dir);
    result.unwrap();
}

/// R-08.10: "read-only" is no missing permission, so only the real run finds it.
#[test]
fn test_read_only_filesystem() {
    let home = Home::with_slugs();
    fs::create_dir(&home.archive).unwrap();
    set_mode(&home.archive, 0o700);
    let options = "ro,mode=700,uid=$,gid=$".replace('$', &nix::unistd::getuid().to_string());
    home.as_root(
        &["mount", "-t", "tmpfs", "-o", &options, "tmpfs"],
        &home.archive,
    );
    let dry = home.run(&["snapshot", "--slug", "acme", "--dry-run"]);
    let real = home.run(&["snapshot", "--slug", "acme"]);
    let left = snapshot_common::names(&home.archive);
    home.as_root(&["umount"], &home.archive);
    assert_eq!(dry.0, 0, "{}\n{}", dry.1, dry.2);
    assert_eq!((real.0, real.1.as_str()), (1, ""), "{}", real.2);
    assert!(real.2.contains("Read-only file system"), "{}", real.2);
    assert_eq!(left, [""; 0]);
}

// --- What is accepted ---

/// AC-45, AC-46, ADR-002: the neighbours of the refused cases.
#[test]
fn test_accepted_trees() {
    type Setup = fn(&Home);
    let cases: &[(&str, Setup)] = &[
        ("archive 0755", |home| archive_with(home, 0o755, None)),
        ("both 0755", |home| archive_with(home, 0o755, Some(0o755))),
        ("archive 0500, usable archive/<slug>", |home| {
            archive_with(home, 0o500, Some(0o700))
        }),
        ("unknown entries in archive/<slug>", |home| {
            archive_with(home, 0o700, Some(0o700));
            fs::create_dir(home.archive.join("acme/20200101T000000.000Z.partial")).unwrap();
            fs::write(home.archive.join("acme/notes"), "notes").unwrap();
        }),
        ("linked base", link_base),
        ("linked store", |home| {
            fs::rename(home.store("acme"), home.root.join("disk")).unwrap();
            symlink(home.root.join("disk"), home.store("acme")).unwrap();
        }),
        ("link loop in another store", |home| {
            link_beta_vector(home, "vector");
        }),
        ("file in the base", |home| {
            fs::write(home.store("notes"), "notes").unwrap()
        }),
    ];
    for (name, setup) in cases {
        eprintln!("case: {name}");
        let home = Home::with_slugs();
        setup(&home);
        assert_succeeds(&home, "acme");
    }
}

/// R-01.5: a dangerous link beside a loop is still found.
#[test]
fn test_link_loop_does_not_hide_a_dangerous_link() {
    let home = Home::with_slugs();
    link_beta_vector(&home, "vector");
    for name in ["aaa", "zzz"] {
        symlink(&home.archive, home.store(name)).unwrap();
        let (_, error) = refused_alike(&home, &["snapshot", "--slug", "acme"]);
        assert!(error.contains(&format!("/{name}'")), "{error}");
        fs::remove_file(home.store(name)).unwrap();
    }
}

/// D-116: a link above `HOME`, as with `/home` -> `/usr/home`. The twin is the same `HOME` without
/// the link.
#[test]
fn test_no_command_if_a_link_is_above_home() {
    let home = Home::with_slugs();
    symlink(&home.root, home.root.join("above")).unwrap();
    let beta = home.store("beta");
    set_mode(&beta, 0);
    for (value, linked) in [("above/home", true), ("home", false)] {
        let value = home.root.join(value);
        let (_, error) = refused_alike_by(&home, &["snapshot", "--slug", "acme"], |args| {
            let mut env = Command::new("env");
            env.arg(format!("HOME={}", value.display()));
            home.run_with(env, &home.root, args)
        });
        let path = format!("cannot examine '{}'", beta.display());
        assert!(error.contains(&path), "{error}");
        let found = COMMAND_WORDS.iter().any(|word| error.contains(word));
        assert_eq!(found, !linked, "{error}");
        assert_eq!(error.contains(": Permission denied"), linked, "{error}");
    }
}

/// The host commands as printed. The next snapshot succeeds (R-13.2).
#[test]
fn test_printed_repairs_work() {
    for (dir, broken) in [
        (".unimatrix/beta", 0o000),
        ("archive", 0o775),
        ("archive", 0o500),
    ] {
        let home = Home::with_slugs();
        archive_with(&home, 0o700, None);
        let dir = home.home.join(dir);
        set_mode(&dir, broken);
        let (_, error) = refused_alike(&home, &["snapshot", "--slug", "acme"]);
        let line = error
            .lines()
            .find_map(|l| l.trim().strip_prefix("on this host:"))
            .expect(&error);
        let line = line.replacen("sudo ", "sudo -n ", 1);
        let status = Command::new("bash").args(["-c", &line]).status().unwrap();
        assert!(status.success(), "{line}");
        assert_succeeds(&home, "acme");
    }
}
