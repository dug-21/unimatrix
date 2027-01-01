//! `unimatrix snapshot` through the built binary (vnc-051): both modes, the help texts, and the
//! commands that share code with it. Refusals are in `snapshot_slug_refusals.rs`, what needs root
//! in `snapshot_slug_root.rs`, and the index in `snapshot_slug_index.rs`.

mod snapshot_common;

use std::fs;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use snapshot_common::{
    Home, INDEX_FILES, Outcome, assert_same, check_database, command, execute, insert_entries,
    loaded_entries, mode, names, query, set_mode, strace, tree,
};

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

/// The database does not fit into the file size limit, the index does. An older `-shm` survives
/// that failed write (D-126).
#[test]
fn test_out_retry_after_failure() {
    let home = Home::new();
    let dir = new_dir(&home, "out");
    fs::write(dir.join("neighbour"), b"neighbour").unwrap();
    fs::write(dir.join("s.db-shm"), b"older").unwrap();
    let args = ["snapshot", "--out", "s.db"];

    let (code, stdout, stderr) = home.run_after("trap '' XFSZ; ulimit -f 64", &dir, &args);

    assert_eq!(code, 1, "{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("VACUUM INTO"), "{stderr}");
    // No advice to delete something, and no text about free space.
    assert!(!stderr.contains("delete"), "{stderr}");
    assert!(!stderr.contains("space"), "{stderr}");
    assert_eq!(names(&dir), ["neighbour", "s.db-shm"]);
    assert_eq!(fs::read(dir.join("s.db-shm")).unwrap(), b"older");

    assert_success(&home.run_in(&dir, &args));
    assert_eq!(names(&dir), ["neighbour", "s.db", "s.db-shm", "vector"]);
    assert_eq!(fs::read(dir.join("neighbour")).unwrap(), b"neighbour");
}

/// The space check does not turn an index that cannot be looked at into a refusal (D-113).
#[test]
fn test_out_with_unsearchable_vector() {
    let home = Home::new();
    let dir = new_dir(&home, "out");
    set_mode(&home.local.vector_dir, 0o000);

    let (code, stdout, stderr) = home.run_in(&dir, &["snapshot", "--out", "s.db"]);

    set_mode(&home.local.vector_dir, 0o700);
    assert_eq!((code, stdout.as_str()), (0, ""), "{stderr}");
    assert!(stderr.contains("WARNING"), "{stderr}");
    assert_eq!(names(&dir), ["s.db", "vector"]);
    assert_eq!(names(&dir.join("vector")), [""; 0]);
    assert_eq!(check_database(&dir.join("s.db")), ("ok".to_string(), 4));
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
    assert_success(&home.run_with(home.sudo(&[]), &dir, &["snapshot", "--out", "s.db"]));
    for file in ["s.db", "vector"] {
        let owner = fs::symlink_metadata(dir.join(file)).unwrap().uid();
        assert_eq!(owner, 0, "{file}");
    }
    home.as_root(&["chmod", "-R", "a+rX"], &dir);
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

#[test]
fn test_snapshot_help_describes_slug_mode() {
    let help = help("snapshot");
    for text in [
        "--slug <SLUG>",
        "--dry-run",
        "$HOME/archive/<slug>/<UTC time>/",
        "/data/archive/<slug>/",
        "--slug cannot be combined with --out",
        "--project-dir selects neither the store nor the archive",
    ] {
        assert!(help.contains(text), "{text}: {help}");
    }
}

// --- Slug mode ---

const SLUG: [&str; 3] = ["snapshot", "--slug", "acme"];

/// The finished snapshot of a successful run without a warning.
#[track_caller]
fn finished(outcome: &Outcome) -> PathBuf {
    let (code, stdout, stderr) = outcome;
    assert_eq!((*code, stderr.as_str()), (0, ""));
    let path = stdout.strip_suffix('\n').unwrap();
    assert!(!path.contains('\n'), "one line: {stdout}");
    PathBuf::from(path)
}

fn is_name(name: &str) -> bool {
    name.len() == 20
        && name.char_indices().all(|(i, c)| match i {
            8 => c == 'T',
            15 => c == '.',
            19 => c == 'Z',
            _ => c.is_ascii_digit(),
        })
}

/// AC-06, AC-34: the store exists, so only the usage can be wrong.
#[test]
fn test_usage_errors_create_nothing() {
    let home = Home::with_slugs();
    let out = home.root.join("s.db");
    let out = out.to_str().unwrap();
    let before = home.tree();
    for args in [
        &["--slug", "acme", "--out", out][..],
        &["--slug", "acme", "--out", out, "--dry-run"],
        &[],
        &["--dry-run"],
        &["--out", out, "--dry-run"],
    ] {
        let (code, stdout, stderr) = home.run(&[&["snapshot"], args].concat());
        assert_eq!((code, stdout.as_str()), (2, ""), "{args:?}: {stderr}");
        assert!(home.tree() == before, "{args:?}");
    }
    finished(&home.run(&SLUG));
}

/// AC-03 and AC-09: the named store, wherever the command runs.
#[test]
fn test_slug_snapshot_holds_named_store() {
    let home = Home::new();
    home.seed("acme");
    home.seed("beta");
    let snapshot = finished(&home.run_in(Path::new("/"), &SLUG));

    assert_eq!(snapshot.parent().unwrap(), home.archive.join("acme"));
    assert!(is_name(snapshot.file_name().unwrap().to_str().unwrap()));
    assert_eq!(names(&snapshot), ["unimatrix.db", "vector"]);
    assert_eq!(names(&snapshot.join("vector")), INDEX_FILES);
    let marker = "SELECT group_concat(name) FROM marker";
    assert_eq!(query(&snapshot.join("unimatrix.db"), marker), "acme");
    assert_eq!(loaded_entries(&snapshot), 4);
    assert_eq!(names(&home.archive), ["acme"]);
}

/// AC-08: the name is in UTC.
#[test]
fn test_name_is_utc() {
    let home = Home::with_slugs();
    let utc = || {
        let out = Command::new("date").args(["-u", "+%Y%m%dT%H%M%S"]).output();
        String::from_utf8(out.unwrap().stdout)
            .unwrap()
            .trim()
            .to_string()
    };
    let start = utc();
    let snapshot = finished(&home.run_after("export TZ=Asia/Tokyo", &home.root, &SLUG));
    let end = utc();
    let name = snapshot.file_name().unwrap().to_str().unwrap();
    assert!(
        (start.as_str()..=end.as_str()).contains(&&name[..15]),
        "{name}"
    );
}

/// AC-07: each stands on its own, also without the store.
#[test]
fn test_two_runs_give_two_snapshots() {
    let home = Home::with_slugs();
    let first = finished(&home.run(&SLUG));
    let before = tree(&first);
    let second = finished(&home.run(&SLUG));
    assert!(first < second);
    assert!(tree(&first) == before);
    fs::remove_dir_all(home.store("acme")).unwrap();
    for snapshot in [first, second] {
        assert_eq!(loaded_entries(&snapshot), 4);
    }
    assert_eq!(home.snapshots().len(), 2);
}

/// AC-37: also when all of them have to create the archive.
#[test]
fn test_parallel_runs() {
    let home = Home::with_slugs();
    for round in 0..10 {
        let outcomes: Vec<Outcome> = std::thread::scope(|scope| {
            let runs: Vec<_> = (0..8).map(|_| scope.spawn(|| home.run(&SLUG))).collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        let mut paths: Vec<_> = outcomes.iter().map(finished).collect();
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), 8, "round {round}");
        for path in &paths {
            assert_eq!(loaded_entries(path), 4);
        }
        assert_eq!(home.snapshots().len(), 8, "a .partial is left");
        fs::remove_dir_all(&home.archive).unwrap();
    }
}

/// `HOME` in unusual forms: the archive is beside the store base that is used.
#[test]
fn test_home_variants() {
    let home = Home::with_slugs();
    let alias = home.root.join("alias");
    symlink(&home.home, &alias).unwrap();
    let (real, linked) = (home.home.display(), alias.display());
    for (value, shown) in [
        ("home".to_string(), &real),
        (format!("{real}/"), &real),
        (format!("{linked}"), &linked),
    ] {
        let mut env = Command::new("env");
        env.arg(format!("HOME={value}"));
        let snapshot = finished(&home.run_with(env, &home.root, &SLUG));
        let archive = format!("{shown}/archive/acme/");
        assert!(snapshot.to_str().unwrap().starts_with(&archive), "{value}");
        assert_eq!(loaded_entries(&snapshot), 4, "{value}");
    }
    // Then the home directory of the user counts, as for every other command.
    let before = home.tree();
    for args in [["-u", "HOME"], ["HOME=", "A=b"]] {
        let mut env = Command::new("env");
        env.args(args);
        let args = ["snapshot", "--slug", "absent-vnc-051", "--dry-run"];
        let (code, _, stderr) = home.run_with(env, &home.root, &args);
        assert_eq!(code, 1, "{stderr}");
        assert!(stderr.contains("no store found"), "{stderr}");
        assert!(!stderr.contains(home.root.to_str().unwrap()), "{stderr}");
    }
    assert!(home.tree() == before);
}

#[test]
fn test_slug_of_maximum_length_and_like_a_hash() {
    let home = Home::with_slugs();
    for slug in ["a".repeat(63).as_str(), "c39bdf6073b535c2"] {
        home.seed(slug);
        let snapshot = finished(&home.run(&["snapshot", "--slug", slug]));
        assert_eq!(snapshot.parent().unwrap(), home.archive.join(slug));
    }
}

/// AC-15 and NFR-03, in both modes: another process looks at the modes while the files are
/// written. `main` raises the umask, so in-process tests cover umask 0000.
#[test]
fn test_files_are_private_while_they_are_written() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let home = Home::new();
    let filler = "CREATE TABLE filler AS WITH RECURSIVE n(i) AS
        (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 65536)
        SELECT randomblob(1024) AS data FROM n";
    execute(&home.local.db_path, filler);
    execute(&home.seed("acme").join("unimatrix.db"), filler);
    let out = new_dir(&home, "out");
    let args: [(&[&str], PathBuf); 2] = [
        (&SLUG, home.archive.clone()),
        (&["snapshot", "--out", "out/s.db"], out.clone()),
    ];
    for (args, target) in args {
        let stop = AtomicBool::new(false);
        let (outcome, seen) = std::thread::scope(|scope| {
            let poller = scope.spawn(|| {
                let mut seen = Vec::new();
                while !stop.load(Ordering::Relaxed) {
                    let entries = fs::read_dir(&target).into_iter().flatten().flatten();
                    let mut todo: Vec<_> = entries.map(|e| e.path()).collect();
                    while let Some(path) = todo.pop() {
                        let Ok(meta) = fs::symlink_metadata(&path) else {
                            continue;
                        };
                        if meta.is_dir() {
                            let inside = fs::read_dir(&path).into_iter().flatten().flatten();
                            todo.extend(inside.map(|e| e.path()));
                        }
                        seen.push((path, meta.mode(), meta.len()));
                    }
                }
                seen
            });
            let outcome = home.run_after("umask 0000", &home.root, args);
            stop.store(true, Ordering::Relaxed);
            (outcome, poller.join().unwrap())
        });
        assert_eq!(outcome.0, 0, "{}", outcome.2);
        let db = |path: &Path| path.extension().is_some_and(|e| e == "db");
        let sizes: std::collections::BTreeSet<_> = seen
            .iter()
            .filter(|(p, ..)| db(p))
            .map(|(.., len)| len)
            .collect();
        assert!(sizes.len() > 1, "never seen while it was written");
        for (path, mode, _) in seen {
            assert_eq!(mode & 0o077, 0, "{mode:o} {}", path.display());
        }
    }
}

/// AC-47: a pipe that nobody reads. With a closed stderr, the warning is lost, not the snapshot.
#[test]
fn test_closed_stdout_and_stderr() {
    let home = Home::with_slugs();
    // `false` ends at once; the FIFO makes sure that the reader is gone.
    let setup = "mkfifo pipe; exec 3<>pipe 4>pipe 3<&-; exec >&4 4>&-";
    let (code, _, stderr) = home.run_after(setup, &home.root, &SLUG);
    assert_eq!(code, 1, "{stderr}");
    assert!(!stderr.contains("PANIC"), "{stderr}");
    let snapshot = home.archive.join("acme").join(&home.snapshots()[0]);
    let named = format!("the snapshot '{}' is complete", snapshot.display());
    assert!(stderr.contains(&named), "{stderr}");
    assert_eq!(loaded_entries(&snapshot), 4);

    fs::remove_file(home.store("acme").join("vector/unimatrix-vector.meta")).unwrap();
    for setup in [
        "exec 2>&-",
        "rm pipe; mkfifo pipe; exec 3<>pipe 4>pipe 3<&-; exec 2>&4 4>&-",
    ] {
        let snapshot = finished(&home.run_after(setup, &home.root, &SLUG));
        assert_eq!(names(&snapshot.join("vector")), [""; 0]);
        assert_eq!(check_database(&snapshot.join("unimatrix.db")).1, 4);
    }
}

/// AC-29: SIGKILL at a system call. Only `.partial` stays, and the next run leaves it alone.
#[test]
fn test_sigkill_leaves_only_partial() {
    let index = |done: usize| {
        let mut files = INDEX_FILES.map(String::from).to_vec();
        files.rotate_left(1); // the order in which they get their final names
        files.truncate(done);
        files
    };
    for (stage, call, database, indexed) in [
        // The first file of the index gets its final name.
        ("index copy", "renameat2:signal=KILL:when=1", false, 0),
        // The first write of SQLite: no other thread uses this call.
        ("database copy", "pwrite64:signal=KILL:when=1", true, 3),
        // After three files of the index.
        ("rename", "renameat2:signal=KILL:when=4", true, 3),
    ] {
        let home = Home::with_slugs();
        let log = home.root.join("log");
        let trace = strace(&log, "trace=renameat2,pwrite64");
        let mut trace = command(&trace);
        trace.args(["-e", &format!("inject={call}")]);
        let (code, stdout, stderr) = home.run_with(trace, &home.root, &SLUG);

        assert_eq!((code, stdout.as_str()), (-1, ""), "{stage}: {stderr}");
        let log = fs::read_to_string(&log).unwrap();
        assert!(log.contains("+++ killed by SIGKILL +++"), "{stage}: {log}");
        let left = home.snapshots();
        assert_eq!(left.len(), 1, "{stage}");
        assert!(is_name(left[0].strip_suffix(".partial").unwrap()));
        let partial = home.archive.join("acme").join(&left[0]);
        assert_eq!(partial.join("unimatrix.db").exists(), database, "{stage}");
        let vector = names(&partial.join("vector"));
        let done: Vec<_> = vector.iter().filter(|n| !n.starts_with('.')).collect();
        assert_eq!(done.len(), index(indexed).len(), "{stage}: {vector:?}");

        let before = tree(&partial);
        let snapshot = finished(&home.run(&SLUG));
        assert_eq!(loaded_entries(&snapshot), 4, "{stage}");
        assert!(tree(&partial) == before, "{stage}");
    }
}

/// AC-41: sync, rename, sync, output, in this order. AC-28: the source is never opened for
/// writing. Fails without strace (D-088).
#[test]
fn test_sync_order_in_trace() {
    let home = Home::with_slugs();
    // First without `archive`, then with it.
    for run in 0..2 {
        let log = home.root.join(format!("log{run}"));
        let calls = "trace=fsync,fdatasync,?rename,?renameat,renameat2,write,openat,?open";
        let trace = strace(&log, calls);
        let snapshot = finished(&home.run_with(command(&trace), &home.root, &SLUG));
        let log = fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = log.lines().collect();
        let partial = format!("{}.partial", snapshot.display());
        let position = |what: &str, found: &dyn Fn(&str) -> bool| {
            let mut found = lines.iter().enumerate().filter(|(_, line)| found(line));
            let first = found.next().unwrap_or_else(|| panic!("no {what}: {log}"));
            assert!(found.next().is_none(), "two of {what}: {log}");
            first.0
        };

        let rename = position("rename", &|line| {
            line.contains("rename") && line.contains(&format!("\"{}\"", snapshot.display()))
        });
        assert!(lines[rename].contains(&format!("\"{partial}\"")), "{log}");
        let output = position("output", &|line| {
            line.contains("write(1<") && line.contains(snapshot.to_str().unwrap())
        });
        let synced = |range: &[&str], path: &str| {
            let end = format!("<{path}>");
            let is_sync = |line: &&str| line.contains("sync(") && line.contains(&end);
            range.iter().any(is_sync)
        };
        let mut before: Vec<String> = vec![
            partial.clone(),
            home.archive.display().to_string(),
            home.home.display().to_string(),
        ];
        for (path, ..) in tree(&snapshot).iter().skip(1) {
            let path = path.strip_prefix(&snapshot).unwrap();
            before.push(format!("{partial}/{}", path.display()));
        }
        assert_eq!(before.len(), 3 + 5, "vector/, database, index");
        for path in &before {
            assert!(synced(&lines[..rename], path), "{path}: {log}");
        }
        let slug_dir = home.archive.join("acme");
        let slug_dir = slug_dir.to_str().unwrap();
        assert!(synced(&lines[rename..output], slug_dir), "{log}");

        let source = format!("\"{}\"", home.store("acme").join("unimatrix.db").display());
        let opened: Vec<_> = lines.iter().filter(|l| l.contains(&source)).collect();
        assert!(!opened.is_empty(), "{log}");
        for line in opened {
            assert!(line.contains("O_RDONLY"), "{line}");
            assert!(!line.contains("O_CREAT"), "{line}");
        }
    }
}

// --- Commands that share code with slug mode ---

/// AC-20 for the hash store: the text names the link and says that the target is missing.
/// `snapshot --slug` is in `snapshot_slug_refusals.rs`.
#[test]
fn test_dangling_vector_of_the_local_project() {
    let home = Home::new();
    let vector = &home.local.vector_dir;
    let target = home.root.join("gone");
    fs::rename(vector, home.root.join("moved")).unwrap();
    symlink(&target, vector).unwrap();
    let dir = new_dir(&home, "out");
    let text = format!(
        "'{}' is a link, but its target '{}' is missing",
        vector.display(),
        target.display()
    );
    let before = home.tree();
    let commands: [&[&str]; 4] = [
        &["snapshot", "--out", "s.db"],
        &["export", "--output", "e.jsonl"],
        &["health"],
        &["serve", "--stdio"],
    ];
    for args in commands {
        let (code, stdout, stderr) = home.run_in(&dir, args);
        assert_eq!((code, stdout.as_str()), (1, ""), "{args:?}: {stderr}");
        assert!(stderr.contains(&text), "{args:?}: {stderr}");
        assert_same(&home.tree(), &before, args[0]);
    }
    fs::rename(home.root.join("moved"), &target).unwrap();
    assert_success(&home.run_in(&dir, commands[0]));
    let (code, _, stderr) = home.run_in(&dir, commands[1]);
    assert_eq!(code, 0, "{stderr}");
}

/// AC-48. The exit codes are those of a binary built from the merge base ac711b71, before the
/// change of `resolve_slug_store`, recorded with this same test.
#[test]
fn test_export_and_import_exit_codes_are_unchanged() {
    struct State {
        name: &'static str,
        setup: fn(&Path, &Path),
        /// `export`, `import`.
        baseline: [i32; 2],
        needle: &'static str,
    }
    let states = [
        State {
            name: "present",
            setup: |_, _| (),
            baseline: [0, 0],
            needle: "",
        },
        State {
            name: "missing",
            setup: |store, moved| fs::rename(store, moved).unwrap(),
            baseline: [1, 1],
            needle: "no store found",
        },
        State {
            name: "without a database",
            setup: |store, moved| fs::rename(store.join("unimatrix.db"), moved).unwrap(),
            baseline: [1, 1],
            needle: "no store found",
        },
        State {
            name: "dangling link",
            setup: |store, moved| {
                fs::rename(store, moved).unwrap();
                symlink("gone", store).unwrap();
            },
            baseline: [1, 1],
            needle: "no store found",
        },
        State {
            name: "plain file",
            setup: |store, moved| {
                fs::rename(store, moved).unwrap();
                fs::write(store, "file").unwrap();
            },
            baseline: [1, 1],
            needle: "no store found",
        },
        State {
            name: "unreadable",
            setup: |store, _| set_mode(store, 0),
            baseline: [1, 1],
            needle: "Permission denied",
        },
        State {
            name: "link loop",
            setup: |store, moved| {
                fs::rename(store.join("unimatrix.db"), moved).unwrap();
                symlink("unimatrix.db", store.join("unimatrix.db")).unwrap();
            },
            baseline: [1, 1],
            needle: "Too many levels",
        },
    ];
    for state in states {
        for (command, baseline) in ["export", "import"].into_iter().zip(state.baseline) {
            let case = format!("{command}, {}", state.name);
            let home = Home::with_slugs();
            let count = "SELECT CAST(count(*) AS TEXT) FROM entries";
            let (acme, beta) = (home.store("acme"), home.store("beta"));
            insert_entries(&beta.join("unimatrix.db"));
            if command == "export" {
                insert_entries(&acme.join("unimatrix.db"));
            }
            let input = home.root.join("in.jsonl");
            let (code, _, stderr) = home.run(&[
                "export",
                "--slug",
                "beta",
                "--output",
                input.to_str().unwrap(),
            ]);
            assert_eq!(code, 0, "{stderr}");
            (state.setup)(&acme, &home.root.join("moved"));
            // The hash directory may be created (ADR #5693), and nothing else.
            let state_of = || {
                let mut entries = home.tree();
                entries.retain(|(path, ..)| !path.starts_with(&home.local.data_dir));
                entries
            };
            let before = state_of();

            let output = home.root.join("out.jsonl");
            let file = if command == "export" { &output } else { &input };
            let option = if command == "export" {
                "--output"
            } else {
                "--input"
            };
            let args = [command, "--slug", "acme", option, file.to_str().unwrap()];
            let (code, _, stderr) = home.run(&args);

            assert_eq!(code, baseline, "{case}: {stderr}");
            if code == 0 {
                if command == "export" {
                    let text = fs::read_to_string(&output).unwrap();
                    assert!(text.contains("tokio"), "{text}");
                } else {
                    assert_eq!(query(&acme.join("unimatrix.db"), count), "3");
                }
                continue;
            }
            assert!(state_of() == before, "{case}");
            assert!(stderr.contains(state.needle), "{case}: {stderr}");
            let missing = state.needle == "no store found";
            let mut absent = vec!["check --project-dir", "links into", "nothing was written"];
            absent.extend(["chown", "chmod"]);
            if missing {
                assert!(stderr.contains("comes from HOME"), "{case}: {stderr}");
                assert!(stderr.contains("project register"), "{case}: {stderr}");
            } else {
                assert!(stderr.contains("cannot examine"), "{case}: {stderr}");
                absent.extend(["no store found", "project register"]);
            }
            let path = acme.join("unimatrix.db");
            assert!(stderr.contains(path.to_str().unwrap()), "{case}: {stderr}");
            for text in absent {
                assert!(!stderr.contains(text), "{case}: {text} in {stderr}");
            }
        }
    }
}
