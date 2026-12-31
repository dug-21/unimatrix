//! Tests of store protection and the link resolver (vnc-051 C3).
//!
//! Tests with reduced modes or other owners fail as root or without `sudo -n`; they never skip.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use tempfile::TempDir;

use super::*;

#[path = "refusals_tests.rs"]
mod refusal_texts;

const NAME: &str = "20261231T152833.123Z";

/// A `HOME` with two stores: `acme`, which is the source, and `beta`.
struct Home {
    tmp: TempDir,
    root: PathBuf,
    base: PathBuf,
    paths: ArchivePaths,
}

impl Home {
    fn new() -> Self {
        assert!(
            !nix::unistd::geteuid().is_root(),
            "permissions mean nothing as root; run the tests as a normal user"
        );
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap().join("home");
        let base = root.join(".unimatrix");
        for store in ["acme", "beta"] {
            fs::create_dir_all(base.join(store).join("vector")).unwrap();
            fs::write(base.join(store).join("unimatrix.db"), store).unwrap();
            fs::write(base.join(store).join("vector/x.hnsw.graph"), store).unwrap();
        }
        let slug = ProjectSlug::try_from("acme").unwrap();
        let paths = ArchivePaths::new(&base, &slug, NAME).unwrap();
        Home {
            tmp,
            root,
            base,
            paths,
        }
    }

    /// With an archive for `acme` that has mode 0700 at both levels.
    fn with_archive() -> Self {
        let home = Self::new();
        fs::create_dir_all(&home.paths.slug_dir).unwrap();
        set_mode(&home.paths.archive, 0o700);
        set_mode(&home.paths.slug_dir, 0o700);
        home
    }

    fn store(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    /// A directory outside `HOME`.
    fn outside(&self, name: &str) -> PathBuf {
        let dir = self.root.parent().unwrap().join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn owner(&self) -> StateOwner {
        StateOwner::of_path(self.tmp.path()).unwrap()
    }

    fn check_as(&self, caller_refused: bool) -> Vec<Guard> {
        let before = tree(self.tmp.path());
        let guards = check(&self.paths, &self.base, self.owner(), caller_refused);
        // The same check runs after something was written (D-096).
        assert!(!format!("{guards:?}").contains("written"), "{guards:?}");
        assert_eq!(tree(self.tmp.path()), before, "the check only reads");
        guards
    }

    fn check(&self) -> Vec<Guard> {
        self.check_as(false)
    }

    fn accepted(&self) {
        let ok = |name| Guard {
            name,
            refusal: None,
        };
        assert_eq!(
            self.check(),
            [ok(STORE_PROTECTION), ok(ARCHIVE_PERMISSIONS)]
        );
    }

    /// The refusals under `name`, which must contain `needle`.
    #[track_caller]
    fn refused(&self, name: &str, needle: &str) -> String {
        let guards = self.check();
        let text = refusals(&guards, name);
        assert!(text.contains(needle), "no {needle:?} in {guards:#?}");
        text
    }
}

impl Drop for Home {
    /// Restore modes, so that `TempDir` can remove everything.
    fn drop(&mut self) {
        let mut todo = vec![self.tmp.path().to_path_buf()];
        while let Some(dir) = todo.pop() {
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    todo.push(entry.path());
                }
            }
        }
    }
}

fn refusals(guards: &[Guard], name: &str) -> String {
    let texts: Vec<_> = guards
        .iter()
        .filter(|g| g.name == name)
        .filter_map(|g| g.refusal.clone())
        .collect();
    texts.join("\n")
}

fn has(guards: &[Guard], name: &str) -> bool {
    guards.iter().any(|g| g.name == name)
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Path, mode, owner, link target and content.
type Entry = (PathBuf, u32, u32, Option<PathBuf>, Vec<u8>);

/// Everything under `dir` that can be read.
fn tree(dir: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(path) = todo.pop() {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let content = if meta.is_file() {
            fs::read(&path).unwrap_or_default()
        } else {
            Vec::new()
        };
        if meta.is_dir() {
            todo.extend(
                fs::read_dir(&path)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path()),
            );
        }
        let link = fs::read_link(&path).ok();
        out.push((path, meta.mode(), meta.uid(), link, content));
    }
    out.sort();
    out
}

fn assert_no_command(text: &str) {
    for word in ["chown", "chmod", "sudo", "docker", "busybox", "to repair"] {
        assert!(!text.contains(word), "{word:?} in {text}");
    }
}

fn sudo(args: &[&str], path: &Path) {
    let status = Command::new("sudo")
        .arg("-n")
        .args(args)
        .arg(path)
        .status()
        .expect("sudo must start");
    assert!(status.success(), "needs passwordless sudo");
}

/// Run the host commands of `text` as printed. Bash, because `$'...'` is not known to dash.
fn run_host_repair(text: &str) {
    let commands: Vec<_> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("on this host:"))
        .map(|l| l.trim().replacen("sudo ", "sudo -n ", 1))
        .collect();
    assert!(!commands.is_empty(), "no repair in {text}");
    for command in commands {
        let status = Command::new("bash")
            .args(["-c", &command])
            .status()
            .unwrap();
        assert!(status.success(), "{command}");
    }
}

// --- Resolver ---

fn resolve(path: &Path) -> Option<PathBuf> {
    resolve_missing_ok(path).unwrap()
}

#[test]
fn test_resolver_follows_links_like_the_kernel() {
    let tmp = TempDir::new().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    fs::create_dir_all(dir.join("a/b")).unwrap();
    fs::create_dir(dir.join("c")).unwrap();
    symlink("a/b", dir.join("relative")).unwrap();
    symlink(dir.join("relative"), dir.join("chain")).unwrap();
    symlink("../c", dir.join("a/up")).unwrap();
    symlink("a", dir.join("parent")).unwrap();
    for path in [
        "a/b",
        "relative",
        "chain",
        "a/up",
        "parent/b",
        "parent/up",
        // The parent of the target, not of the link.
        "relative/..",
        "relative/../../c",
        "./a/./b",
    ] {
        let path = dir.join(path);
        assert_eq!(
            resolve(&path),
            Some(fs::canonicalize(&path).unwrap()),
            "{path:?}"
        );
    }
    assert_eq!(resolve(Path::new("/../..")), Some(PathBuf::from("/")));
}

#[test]
fn test_resolver_appends_missing_components() {
    let tmp = TempDir::new().unwrap();
    let dir = fs::canonicalize(tmp.path()).unwrap();
    fs::create_dir(dir.join("a")).unwrap();
    symlink("a", dir.join("link")).unwrap();
    symlink("a/gone/x", dir.join("relative")).unwrap();
    symlink(dir.join("a/gone"), dir.join("absolute")).unwrap();
    symlink("relative", dir.join("chain")).unwrap();
    symlink("gone/../link/y", dir.join("back")).unwrap();
    for (path, expected) in [
        ("link/x", "a/x"),
        ("link/x/y/z", "a/x/y/z"),
        ("relative", "a/gone/x"),
        ("absolute/y", "a/gone/y"),
        ("chain", "a/gone/x"),
        // Out of a missing directory, then through an existing link.
        ("back", "a/y"),
    ] {
        assert_eq!(resolve(&dir.join(path)), Some(dir.join(expected)), "{path}");
    }
    assert!(!dir.join("a/gone").exists(), "nothing is created");
}

#[test]
fn test_resolver_reports_loops_and_unreadable_paths() {
    let home = Home::new();
    let dir = &home.root;
    symlink("two", dir.join("one")).unwrap();
    symlink("one", dir.join("two")).unwrap();
    assert_eq!(resolve(&dir.join("one/x")), None);

    let closed = home.store("beta");
    symlink(&closed, dir.join("closed")).unwrap();
    set_mode(&closed, 0o600);
    let u = resolve_missing_ok(&dir.join("closed/vector/x")).unwrap_err();
    assert_eq!(
        (u.dir, u.error.kind()),
        (closed, io::ErrorKind::PermissionDenied)
    );

    let long = dir.join("n".repeat(256));
    let u = resolve_missing_ok(&long.join("x")).unwrap_err();
    assert_eq!(u.dir, long);
    assert!(u.error.to_string().contains("too long"), "{}", u.error);
}

// --- Links and mounts ---

#[test]
fn test_check_accepts_harmless_archives_and_stores() {
    Home::new().accepted();
    let home = Home::with_archive();
    home.accepted();
    // As in the second and third check.
    fs::create_dir(&home.paths.partial).unwrap();
    home.accepted();
    fs::create_dir(&home.paths.finished).unwrap();
    home.accepted();
    set_mode(&home.paths.archive, 0o755);
    set_mode(&home.paths.slug_dir, 0o755);
    home.accepted();

    // Other disks: a whole store, a `vector`, an index file, and a file in the base.
    let disk = home.outside("disk");
    fs::create_dir_all(disk.join("gamma/vector")).unwrap();
    symlink(disk.join("gamma"), home.store("gamma")).unwrap();
    for store in ["acme", "beta"] {
        let vector = home.store(store).join("vector");
        fs::remove_dir_all(&vector).unwrap();
        fs::create_dir(disk.join(store)).unwrap();
        symlink(disk.join(store), &vector).unwrap();
        symlink(disk.join("missing"), vector.join("x")).unwrap();
    }
    fs::write(home.base.join("notes.txt"), "").unwrap();
    home.accepted();
}

#[test]
fn test_check_accepts_a_base_on_another_disk() {
    let home = Home::with_archive();
    let real = home.outside("disk").join("stores");
    fs::rename(&home.base, &real).unwrap();
    symlink(&real, &home.base).unwrap();
    home.accepted();
    // Refused, but D-098: no command for what is behind a linked base.
    let beta = real.join("beta");
    set_mode(&beta, 0);
    let text = home.refused(
        STORE_PROTECTION,
        &format!("cannot examine {}: Permission denied", quote(&beta)),
    );
    assert_no_command(&text);
}

/// D-098: a linked archive is refused, and must not widen where commands are printed.
#[test]
fn test_no_command_behind_a_linked_archive() {
    let home = Home::new();
    let system = home.outside("system");
    let private = system.join("private");
    fs::create_dir(&private).unwrap();
    symlink(&system, &home.paths.archive).unwrap();
    symlink(&private, home.store("gamma")).unwrap();
    set_mode(&private, 0);
    let text = home.refused(
        STORE_PROTECTION,
        &format!("cannot examine {}: Permission denied", quote(&private)),
    );
    assert!(text.contains("is a link"), "{text}");
    assert_no_command(&text);
    // The store base is not a link, so its own directories still get one.
    set_mode(&home.store("beta"), 0);
    let beta = quote(&home.store("beta"));
    home.refused(STORE_PROTECTION, &format!("chmod u+rx {beta}"));
}

#[test]
fn test_check_refuses_an_archive_that_is_no_directory() {
    for level in ["archive", "slug_dir"] {
        for target in ["store", "harmless", "dangling", "loop", "file"] {
            let home = Home::with_archive();
            let dir = match level {
                "archive" => home.paths.archive.clone(),
                _ => home.paths.slug_dir.clone(),
            };
            fs::remove_dir_all(&dir).unwrap();
            match target {
                "store" => symlink(home.store("beta"), &dir).unwrap(),
                "harmless" => symlink(home.outside("disk"), &dir).unwrap(),
                "dangling" => symlink("missing", &dir).unwrap(),
                "loop" => symlink(&dir, &dir).unwrap(),
                _ => fs::write(&dir, "").unwrap(),
            }
            let what = if target == "file" {
                "is not a directory"
            } else {
                "is a link"
            };
            let text = home.refused(STORE_PROTECTION, what);
            assert!(text.contains(&quote(&dir)), "{level} {target}: {text}");
            assert!(text.contains("bind mount"), "{text}");
            assert!(!has(&home.check(), ARCHIVE_PERMISSIONS), "not determined");
            if target == "store" {
                assert!(text.contains("would be inside"), "{text}");
            }
        }
    }
}

#[test]
fn test_check_refuses_a_base_that_contains_the_archive() {
    for target in ["", "archive", "archive/acme"] {
        let home = Home::with_archive();
        fs::rename(&home.base, home.root.join("old")).unwrap();
        symlink(home.root.join(target), &home.base).unwrap();
        home.refused(
            STORE_PROTECTION,
            &format!("would be inside {}", quote(&home.base)),
        );
    }
}

#[test]
fn test_check_refuses_stores_that_lead_to_the_target() {
    let targets = [
        "",
        "archive",
        "archive/acme",
        "archive/acme/20261231T152833.123Z.partial",
        "archive/acme/20261231T152833.123Z",
        "archive/acme/20261231T152833.123Z/vector",
    ];
    for archive_exists in [true, false] {
        for target in targets {
            for link in ["gamma", "beta/vector", "acme/vector"] {
                for shape in ["absolute", "relative", "chain"] {
                    let home = if archive_exists {
                        Home::with_archive()
                    } else {
                        Home::new()
                    };
                    let link = home.base.join(link);
                    let _ = fs::remove_dir_all(&link);
                    let to = home.root.join(target);
                    match shape {
                        "absolute" => symlink(&to, &link).unwrap(),
                        "relative" => {
                            let up = if link.ends_with("vector") {
                                "../.."
                            } else {
                                ".."
                            };
                            symlink(Path::new(up).join(target), &link).unwrap();
                        }
                        _ => {
                            symlink(&to, home.root.join("hop")).unwrap();
                            symlink(home.root.join("hop"), &link).unwrap();
                        }
                    }
                    let text = home.refused(
                        STORE_PROTECTION,
                        &format!(
                            "{} leads to {}",
                            quote(&link),
                            quote(&resolve(&to).unwrap())
                        ),
                    );
                    assert_no_command(&text);
                }
            }
        }
    }
}

#[test]
fn test_check_refuses_file_links_into_the_target() {
    for dir in ["beta", "beta/vector", "acme/vector"] {
        for target_exists in [true, false] {
            let home = Home::with_archive();
            let target = home.paths.finished.join("unimatrix.db");
            if target_exists {
                fs::create_dir(&home.paths.finished).unwrap();
                fs::write(&target, "").unwrap();
            }
            let link = home.base.join(dir).join("file");
            symlink(&target, &link).unwrap();
            home.refused(
                STORE_PROTECTION,
                &format!("{} leads to {}", quote(&link), quote(&target)),
            );
        }
    }
}

#[test]
fn test_check_refuses_a_store_at_the_target() {
    for level in 0..2 {
        let home = Home::with_archive();
        let dir = [&home.paths.archive, &home.paths.slug_dir][level];
        fs::write(dir.join("unimatrix.db"), "").unwrap();
        home.refused(
            STORE_PROTECTION,
            &format!("{} holds a project database", quote(dir)),
        );
    }
}

/// A bind mount needs privileges, so the archive's marks are replaced by those of a store.
#[test]
fn test_look_refuses_the_same_directory_under_another_path() {
    let home = Home::with_archive();
    let beta = home.store("beta");
    let meta = fs::metadata(&beta).unwrap();
    for (role, refused) in [
        (Role::Base, true),
        (Role::Store, true),
        (Role::Vector, true),
        (Role::Link, false),
    ] {
        let mut check = Check {
            paths: &home.paths,
            base: &home.base,
            owner: home.owner(),
            caller_refused: false,
            guards: Vec::new(),
        };
        let mut targets = check.targets().unwrap();
        assert_eq!(targets.marks.len(), 2, "both levels exist");
        targets.marks[1] = (meta.dev(), meta.ino(), &home.paths.slug_dir);
        check.look(&beta, role, false, &targets);
        let text = refusals(&check.guards, STORE_PROTECTION);
        assert_eq!(text.contains("is the same directory as"), refused, "{text}");
    }
}

#[test]
fn test_loop_is_skipped_only_in_other_stores() {
    let home = Home::with_archive();
    symlink("aaa", home.store("aaa")).unwrap();
    symlink("loop", home.store("beta").join("loop")).unwrap();
    home.accepted();
    // The entries after the loop are still checked.
    let bad = home.store("beta").join("vector/bad");
    symlink(&home.paths.finished, &bad).unwrap();
    symlink(&home.paths.archive, home.store("zzz")).unwrap();
    let text = home.refused(STORE_PROTECTION, &quote(&bad));
    assert!(text.contains(&quote(&home.store("zzz"))), "{text}");

    let home = Home::with_archive();
    let own = home.store("acme").join("loop");
    symlink("loop", &own).unwrap();
    let text = home.refused(STORE_PROTECTION, &quote(&own));
    assert!(text.to_lowercase().contains("symbolic links"), "{text}");
    assert_no_command(&text);
}

#[test]
fn test_check_tolerates_a_running_server() {
    let home = Home::with_archive();
    let stop = AtomicBool::new(false);
    let vector = home.store("beta").join("vector");
    std::thread::scope(|s| {
        s.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                fs::write(vector.join("new.tmp"), "x").unwrap();
                fs::rename(vector.join("new.tmp"), vector.join("new")).unwrap();
                fs::remove_file(vector.join("new")).unwrap();
                symlink("gone", vector.join("link")).unwrap();
                fs::remove_file(vector.join("link")).unwrap();
                fs::create_dir(home.store("temp")).unwrap();
                fs::remove_dir(home.store("temp")).unwrap();
            }
        });
        let results: Vec<_> = (0..500)
            .map(|_| check(&home.paths, &home.base, home.owner(), false))
            .collect();
        stop.store(true, Ordering::Relaxed);
        for guards in results {
            assert!(guards.iter().all(|g| g.refusal.is_none()), "{guards:?}");
        }
    });
}

// --- Permissions of the archive ---

#[test]
fn test_check_refuses_an_archive_others_can_write_to() {
    for level in 0..2 {
        for mode in [0o770, 0o775, 0o707, 0o777, 0o1777] {
            let home = Home::with_archive();
            let dir = [&home.paths.archive, &home.paths.slug_dir][level];
            set_mode(dir, mode);
            let text = home.refused(
                STORE_PROTECTION,
                &format!("others can write to {}", quote(dir)),
            );
            assert!(
                text.contains(&format!("chmod go-w {}", quote(dir))),
                "{text}"
            );
            assert!(!text.contains("chown"), "{text}");
            run_host_repair(&text);
            home.accepted();
        }
    }
}

#[test]
fn test_check_refuses_an_archive_the_server_cannot_use() {
    // Mode of `archive`, mode of `archive/acme` or none, directory at fault, what is missing.
    for (archive, slug_dir, at_slug_dir, what) in [
        (0o700, Some(0o500), true, "cannot write to '"),
        (0o700, Some(0o300), true, "cannot read '"),
        (
            0o700,
            Some(0o000),
            true,
            "cannot read, write to and search '",
        ),
        (0o500, None, false, "cannot write to '"),
        (0o300, None, false, "cannot read '"),
        (0o300, Some(0o700), false, "cannot read '"),
    ] {
        let home = Home::with_archive();
        match slug_dir {
            Some(mode) => set_mode(&home.paths.slug_dir, mode),
            None => fs::remove_dir(&home.paths.slug_dir).unwrap(),
        }
        set_mode(&home.paths.archive, archive);
        let dir = if at_slug_dir {
            &home.paths.slug_dir
        } else {
            &home.paths.archive
        };
        let text = home.refused(ARCHIVE_PERMISSIONS, what);
        assert!(
            text.contains(&format!("chmod u+rwx {}", quote(dir))),
            "{text}"
        );
        assert_eq!(
            home.check()
                .iter()
                .filter(|g| g.name == ARCHIVE_PERMISSIONS)
                .count(),
            1,
            "one refusal for each directory"
        );
        run_host_repair(&text);
        home.accepted();
    }
    let home = Home::with_archive();
    set_mode(&home.paths.archive, 0o500);
    home.accepted();
}

/// D-093: nothing behind the directory can be looked at.
#[test]
fn test_unsearchable_archive_leaves_store_protection_undetermined() {
    let home = Home::with_archive();
    set_mode(&home.paths.archive, 0o600);
    let text = home.refused(ARCHIVE_PERMISSIONS, "cannot search");
    assert!(
        text.contains(&format!("chmod u+rwx {}", quote(&home.paths.archive))),
        "{text}"
    );
    assert!(!has(&home.check(), STORE_PROTECTION));
    assert_eq!(home.check_as(true), [], "neither can be determined");
    run_host_repair(&text);
    home.accepted();
}

#[test]
fn test_check_names_home_without_a_command() {
    for (mode, archive_exists, what) in [
        (0o300, true, "cannot read '"),
        (0o300, false, "cannot read '"),
        (0o600, true, "cannot search '"),
        (0o555, false, "cannot write to '"),
    ] {
        let home = if archive_exists {
            Home::with_archive()
        } else {
            Home::new()
        };
        set_mode(&home.root, mode);
        let guards = home.check();
        let text = refusals(&guards, ARCHIVE_PERMISSIONS);
        assert!(
            text.contains(&format!("{what}{}'", home.root.display())),
            "{mode:o}: {text}"
        );
        assert_no_command(&text);
    }
    let home = Home::with_archive();
    set_mode(&home.root, 0o555);
    home.accepted();
}

/// D-090: also when the caller has the ID of the owner.
#[test]
fn test_refused_caller_skips_only_the_permission_checks() {
    let home = Home::with_archive();
    let ok = Guard {
        name: STORE_PROTECTION,
        refusal: None,
    };
    assert_eq!(home.check_as(true), [ok]);
    set_mode(&home.paths.slug_dir, 0o500);
    symlink(&home.paths.archive, home.store("gamma")).unwrap();
    set_mode(&home.store("beta"), 0);
    let guards = home.check_as(true);
    assert!(!has(&guards, ARCHIVE_PERMISSIONS), "{guards:?}");
    let text = refusals(&guards, STORE_PROTECTION);
    assert!(
        text.contains("leads to") && text.contains("cannot examine"),
        "{text}"
    );
    let all = home.check();
    assert_eq!(text, refusals(&all, STORE_PROTECTION));
    assert!(has(&all, ARCHIVE_PERMISSIONS));
}

// --- Directories that cannot be examined ---

#[test]
fn test_unreadable_directories_are_refused_with_a_repair_that_works() {
    for dir in ["", "beta", "acme", "beta/vector", "acme/vector"] {
        for mode in [0o000, 0o300, 0o600] {
            let home = Home::with_archive();
            let link = home.store("beta").join("link");
            symlink("vector/x.hnsw.graph", link).unwrap();
            // Without the trailing slash that joining "" gives.
            let dir: PathBuf = home.base.join(dir).components().collect();
            // 0600 can be listed, and an index without links needs no more than that.
            if mode == 0o600 && dir.ends_with("vector") {
                continue;
            }
            set_mode(&dir, mode);
            let text = home.refused(STORE_PROTECTION, &format!("cannot examine {}", quote(&dir)));
            assert!(
                text.contains("permission denied")
                    && text.contains(&format!("uid {}", home.owner().uid()))
                    && text.contains(&format!("chmod u+rx {}", quote(&dir)))
                    && !text.contains("project register"),
                "{text}"
            );
            run_host_repair(&text);
            home.accepted();
        }
    }
}

/// D-089: a link in a store must not make us name a system directory in a root command.
#[test]
fn test_no_command_for_a_directory_outside_the_base() {
    for link in ["acme/vector", "beta/vector", "gamma", "beta/link"] {
        for sibling in [true, false] {
            let home = Home::with_archive();
            let outside = if sibling {
                let dir = home.root.join(".unimatrix-old");
                fs::create_dir(&dir).unwrap();
                dir
            } else {
                home.outside("disk")
            };
            let link = home.base.join(link);
            let _ = fs::remove_dir_all(&link);
            // A link in a store is only resolved, so it must lead through the directory.
            let target = if link.ends_with("link") {
                outside.join("x")
            } else {
                outside.clone()
            };
            symlink(target, &link).unwrap();
            set_mode(&outside, 0);
            let text = home.refused(
                STORE_PROTECTION,
                &format!("cannot examine {}: Permission denied", quote(&outside)),
            );
            assert_no_command(&text);
        }
    }
    // The same through a link to a directory of another store: its resolved path.
    let home = Home::with_archive();
    let vector = home.store("acme").join("vector");
    fs::remove_dir_all(&vector).unwrap();
    let real = home.store("beta").join("vector");
    symlink(&real, &vector).unwrap();
    set_mode(&real, 0);
    let text = home.refused(STORE_PROTECTION, &format!("chmod u+rx {}", quote(&real)));
    assert!(!text.contains(&quote(&vector)), "{text}");
}

/// D-076: any other error refuses too, in every store.
#[test]
fn test_other_errors_are_refused_without_a_repair() {
    let home = Home::with_archive();
    let long = "n".repeat(256);
    symlink(&long, home.store("beta").join("link")).unwrap();
    let text = home.refused(STORE_PROTECTION, "too long");
    assert!(
        text.contains(&quote(&home.store("beta").join(long))),
        "{text}"
    );
    assert_no_command(&text);
}

#[test]
fn test_targets_that_cannot_be_resolved_are_refused() {
    let home = Home::with_archive();
    symlink(&home.paths.finished, &home.paths.finished).unwrap();
    home.refused(STORE_PROTECTION, &quote(&home.paths.finished));
}

#[test]
fn test_foreign_owners_get_a_chown_that_works() {
    for (dir, name, mode, chmod) in [
        ("beta", STORE_PROTECTION, 0o700, None),
        ("beta", STORE_PROTECTION, 0o000, Some("chmod u+rx ")),
        ("archive", ARCHIVE_PERMISSIONS, 0o700, None),
        ("archive", STORE_PROTECTION, 0o775, Some("chmod go-w ")),
    ] {
        let home = Home::with_archive();
        let dir = if dir == "archive" {
            home.paths.slug_dir.clone()
        } else {
            home.store(dir)
        };
        set_mode(&dir, mode);
        sudo(&["chown", "65532:65532"], &dir);
        let owner = home.owner();
        let chown = format!("chown -h {}:{} {}", owner.uid(), owner.gid(), quote(&dir));
        let text = home.refused(name, &chown);
        assert!(!text.contains("-R") && !text.contains("-hR"), "{text}");
        match chmod {
            Some(chmod) => assert!(text.find(&chown) < text.find(chmod), "{text}"),
            None => assert!(!text.contains("chmod"), "{text}"),
        }
        run_host_repair(&text);
        home.accepted();
    }
    // Root is trusted, so its archive is fine once the server's user has its own directory.
    let home = Home::with_archive();
    set_mode(&home.paths.archive, 0o755);
    sudo(&["chown", "0:0"], &home.paths.archive);
    home.accepted();
    sudo(&["rmdir"], &home.paths.slug_dir);
    let text = home.refused(ARCHIVE_PERMISSIONS, "cannot write to");
    assert!(refusals(&home.check(), STORE_PROTECTION).is_empty());
    run_host_repair(&text);
    home.accepted();
}
