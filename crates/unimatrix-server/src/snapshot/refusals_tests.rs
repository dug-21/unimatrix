//! Tests of the refusal texts and the printed repairs (vnc-051 C3). A child of the guard tests,
//! to use their `Home`.

use std::os::unix::ffi::OsStrExt;

use super::super::super::refusals::{Need, commands_for_mode, repair};
use super::*;
use crate::projects::slug_store::SlugStorePaths;

#[test]
fn test_repair_is_limited_to_base_and_archive() {
    let home = Home::with_archive();
    let outside = home.outside("disk");
    symlink(&outside, home.store("out")).unwrap();
    symlink(home.store("beta"), home.root.join("in")).unwrap();
    symlink("loop", home.store("loop")).unwrap();
    for name in ["archive-old", ".unimatrix2"] {
        fs::create_dir(home.root.join(name)).unwrap();
    }
    let command = |dir: &Path| repair(dir, &home.base, "chmod u+rx");
    for dir in [
        home.base.clone(),
        home.paths.archive.clone(),
        home.paths.slug_dir.clone(),
        home.store("beta/vector"),
        home.root.join("in"),
    ] {
        let text = command(&dir).unwrap();
        let path = quote(&fs::canonicalize(&dir).unwrap());
        let root = home.root.display();
        assert_eq!(
            text,
            format!(
                "    on this host:       sudo chmod u+rx {path}\n    \
                 for a container:    docker run --rm -v <mount>:{root} busybox chmod u+rx {path}\n  \
                 <mount> is the volume name or host path behind {root}, see docs/client-setup.md"
            )
        );
    }
    for dir in [
        home.root.clone(),
        PathBuf::from("/etc"),
        home.root.join("archive-old"),
        home.root.join(".unimatrix2"),
        home.store("out"),
        home.store("loop"),
        outside,
    ] {
        assert_eq!(command(&dir), None, "{dir:?}");
    }
    assert_eq!(repair(&home.base, &home.base, ""), None);
}

/// D-098: the base and the archive count only where they are configured, and not as links.
#[test]
fn test_repair_does_not_follow_a_linked_base_or_archive() {
    let command = |home: &Home, dir: &Path| repair(dir, &home.base, "chmod u+rx");
    // Also when the link leads to another place in HOME.
    for target in ["../disk", "stores"] {
        let home = Home::with_archive();
        let real = home.root.join(target);
        fs::rename(&home.base, &real).unwrap();
        symlink(&real, &home.base).unwrap();
        for dir in [&home.base, &real, &home.store("beta"), &real.join("beta")] {
            assert_eq!(command(&home, dir), None, "{dir:?}");
        }
        assert!(command(&home, &home.paths.slug_dir).is_some());

        let root = StateOwner::of_path(Path::new("/")).unwrap();
        let store = SlugStorePaths {
            db_path: home.store("beta").join("unimatrix.db"),
            vector_dir: home.store("beta").join("vector"),
            base: home.base.clone(),
            slug: ProjectSlug::try_from("beta").unwrap(),
        };
        let text = owners_differ(root, home.owner(), &store);
        let at = |dir: &Path| {
            let dir = quote(&fs::canonicalize(dir).unwrap());
            format!("the store is at {dir}; no command is given, because the store base is a link")
        };
        assert!(text.contains(&at(&real.join("beta"))), "{text}");
        assert!(!text.contains("outside"), "{text}");
        assert_no_command(&text);
        // Also true if the store is a link that leads out of the linked base.
        let elsewhere = home.outside("elsewhere");
        fs::remove_dir_all(real.join("beta")).unwrap();
        symlink(&elsewhere, real.join("beta")).unwrap();
        let text = owners_differ(root, home.owner(), &store);
        assert!(text.contains(&at(&elsewhere)), "{text}");
        assert_no_command(&text);

        let home = Home::with_archive();
        let real = home.root.join(target);
        fs::rename(&home.paths.archive, &real).unwrap();
        symlink(&real, &home.paths.archive).unwrap();
        for dir in [&home.paths.archive, &real, &home.paths.slug_dir] {
            assert_eq!(command(&home, dir), None, "{dir:?}");
        }
        assert!(command(&home, &home.store("beta")).is_some());
    }
}

/// D-116: no command if `HOME` or a directory above it is a link, or if it is written with `..`.
#[test]
fn test_no_repair_if_home_is_not_its_resolved_path() {
    let home = Home::with_archive();
    let root = StateOwner::of_path(Path::new("/")).unwrap();
    let parent = home.root.parent().unwrap();
    symlink(&home.root, parent.join("home-link")).unwrap();
    fs::create_dir(parent.join("dir")).unwrap();
    symlink(parent, parent.join("dir/up")).unwrap();
    set_mode(&home.paths.slug_dir, 0o775);
    set_mode(&home.store("beta"), 0o300);
    // `HOME`, and whether its path contains a link or `..`.
    for (path, linked) in [
        ("home", false),
        ("home/", false),
        ("./home", false),
        ("dir/../home", true),
        ("home-link", true),
        ("dir/up/home", true),
        // Leads to the same place as without the link.
        ("home-link/../home", true),
    ] {
        let base = parent.join(path).join(".unimatrix");
        for dir in ["beta", "../archive", "../archive/acme"] {
            for dir in [base.join(dir), home.base.join(dir)] {
                let text = repair(&dir, &base, "chmod u+rx");
                assert_eq!(text.is_none(), linked, "{path}: {dir:?}");
            }
        }

        let slug = ProjectSlug::try_from("acme").unwrap();
        let paths = ArchivePaths::new(&base, &slug, NAME).unwrap();
        let text = refusals(&check(&paths, &base, home.owner(), false), STORE_PROTECTION);
        let beta = quote(&home.store("beta"));
        assert!(text.contains("others can write to"), "{path}: {text}");
        if linked {
            let error = format!("cannot examine {beta}: Permission denied");
            assert!(text.contains(&error), "{path}: {text}");
            assert_no_command(&text);
        } else {
            assert!(text.contains(&format!("chmod u+rx {beta}")), "{text}");
            assert!(text.contains("chmod go-w"), "{text}");
        }

        let store = SlugStorePaths {
            db_path: base.join("acme/unimatrix.db"),
            vector_dir: base.join("acme/vector"),
            base,
            slug,
        };
        let text = owners_differ(root, home.owner(), &store);
        assert!(!text.contains("outside"), "{text}");
        if linked {
            let reason = "no command is given, because the path of HOME contains a link or `..`";
            assert!(text.contains(reason), "{text}");
            assert_no_command(&text);
        } else {
            assert!(text.contains("chown -hR"), "{text}");
        }
    }
}

#[test]
fn test_commands_for_every_owner_and_mode() {
    let home = Home::new();
    let me = home.owner();
    let chown = format!("chown -h {}:{}", me.uid(), me.gid());
    let foreign = me.uid() + 1;
    let both = |chmod: &str| format!("{chown}\n{chmod}");
    for (need, uid, mode, expected) in [
        (Need::Examine, me.uid(), 0o500, String::new()),
        (Need::Examine, me.uid(), 0o300, "chmod u+rx".into()),
        (Need::Examine, 0, 0o700, chown.clone()),
        (Need::Examine, foreign, 0o077, both("chmod u+rx")),
        (Need::Use, me.uid(), 0o700, String::new()),
        (Need::Use, me.uid(), 0o500, "chmod u+rwx".into()),
        (Need::Use, 0, 0o755, chown.clone()),
        (Need::Use, foreign, 0o500, both("chmod u+rwx")),
        (Need::OthersWrite, me.uid(), 0o1777, "chmod go-w".into()),
        (Need::OthersWrite, 0, 0o775, "chmod go-w".into()),
        (Need::OthersWrite, foreign, 0o755, chown.clone()),
        (Need::OthersWrite, foreign, 0o702, both("chmod go-w")),
    ] {
        assert_eq!(
            commands_for_mode(uid, mode, me, need),
            expected,
            "{need:?} {uid} {mode:o}"
        );
    }
}

/// Every printed command gets the path as exactly one argument, and it repairs the directory.
#[test]
fn test_printed_commands_survive_hostile_names() {
    let names: [&[u8]; 10] = [
        b"with space",
        b"it's",
        b"a\"b",
        b"$(touch x)`id`",
        b"new\nline'\\",
        b"\x1b[31mred",
        b"not utf-8 \xff",
        "\u{9b}31m".as_bytes(),
        "a\u{202e}b\u{2066}c\u{200b}d\u{feff}e\u{2028}f\u{61c}\u{ad}\u{2061}\u{e0041}".as_bytes(),
        "\u{600}\u{6dd}\u{70f}\u{890}\u{8e2}\u{115f}\u{180e}\u{206a}\u{3164}\
          \u{fe00}\u{ffa0}\u{fff9}\u{110bd}\u{110cd}\u{13430}\u{1bca0}\u{1d173}\u{e0100}\u{34f}\u{17b4}\u{180b}\u{180f}"
            .as_bytes(),
    ];
    for name in names {
        let home = Home::with_archive();
        let dir = home.base.join(OsStr::from_bytes(name));
        fs::create_dir(&dir).unwrap();
        set_mode(&dir, 0);
        let text = home.refused(STORE_PROTECTION, &quote(&dir));
        assert!(
            !text.chars().any(|c| c.is_control() && c != '\n'),
            "{text:?}"
        );
        // No other case has a character outside ASCII that is shown as it is.
        assert!(text.is_ascii(), "{text:?}");
        assert_eq!(
            text.lines().count(),
            6,
            "no line break from the name: {text}"
        );
        let mut commands = 0;
        for line in text.lines() {
            let Some((_, command)) = line.split_once(":  ") else {
                continue;
            };
            let command = command.replace("<mount>", "volume");
            let stubs = "sudo() { printf '%s\\0' \"$@\"; }; docker() { sudo \"$@\"; }\n";
            let out = Command::new("bash")
                .args(["-c", &format!("{stubs}{command}")])
                .output()
                .unwrap();
            let args: Vec<_> = out
                .stdout
                .strip_suffix(b"\0")
                .unwrap()
                .split(|b| *b == 0)
                .collect();
            assert_eq!(args.last(), Some(&dir.as_os_str().as_bytes()), "{command}");
            assert_eq!(args[args.len() - 2], b"u+rx", "{command}");
            commands += 1;
        }
        assert_eq!(commands, 2, "{text}");
        run_host_repair(&text);
        home.accepted();
    }
}

#[test]
fn test_caller_refusals_name_the_users() {
    let home = Home::new();
    let root = StateOwner::of_path(Path::new("/")).unwrap();
    let me = home.owner();
    let (uid, gid) = (me.uid(), me.gid());
    let text = not_server_user(me, 4242);
    assert!(
        text.contains(&format!("(uid {uid}) or as root, not as uid 4242")),
        "{text}"
    );

    let store = |name: &str| SlugStorePaths {
        db_path: home.store(name).join("unimatrix.db"),
        vector_dir: home.store(name).join("vector"),
        base: home.base.clone(),
        slug: ProjectSlug::try_from(name).unwrap(),
    };
    let beta = home.store("beta");
    let text = owners_differ(root, me, &store("beta"));
    assert!(
        text.contains("belongs to uid 0, but the store base")
            && text.contains(&format!("sudo chown -hR {uid}:{gid} {}", quote(&beta))),
        "{text}"
    );
    assert!(!text.contains("is a link"), "{text}");

    // The base belongs to root: a chown would hand the store to root.
    let text = owners_differ(me, root, &store("beta"));
    assert!(
        text.contains(&format!("(uid {uid}), without `-u 0`")),
        "{text}"
    );
    assert_no_command(&text);

    let disk = home.outside("disk");
    fs::rename(beta.join("unimatrix.db"), disk.join("real.db")).unwrap();
    symlink(disk.join("real.db"), beta.join("unimatrix.db")).unwrap();
    // D-123: the link can be planted and lead to any file of the system.
    const HINT: &str = "the link may be wrong: change the owner of its target only if that file \
                        really is this project's database";
    let link = format!("is a link to {}", quote(&disk.join("real.db")));
    let text = owners_differ(root, me, &store("beta"));
    assert!(
        text.contains(&format!(
            "{link}, which this command does not change\n  {HINT}"
        )),
        "{text}"
    );
    let text = owners_differ(me, root, &store("beta"));
    assert!(text.contains(&format!("{link}\n  {HINT}")), "{text}");

    // No command is printed behind a linked `HOME` or a linked store base.
    let linked_home = home.outside("links").join("home");
    symlink(&home.root, &linked_home).unwrap();
    let linked_base = home.outside("other").join(".unimatrix");
    symlink(&home.base, &linked_base).unwrap();
    for base in [linked_home.join(".unimatrix"), linked_base] {
        let text = owners_differ(
            root,
            me,
            &SlugStorePaths {
                db_path: base.join("beta/unimatrix.db"),
                vector_dir: base.join("beta/vector"),
                base,
                slug: ProjectSlug::try_from("beta").unwrap(),
            },
        );
        assert!(text.contains(&format!("{link}\n  {HINT}")), "{text}");
        assert_no_command(&text);
    }

    // D-095: the command reaches a target in the store directory.
    let acme = home.store("acme");
    fs::rename(acme.join("unimatrix.db"), acme.join("real.db")).unwrap();
    symlink("real.db", acme.join("unimatrix.db")).unwrap();
    let text = owners_differ(root, me, &store("acme"));
    assert!(text.contains("sudo chown -hR"), "{text}");
    assert!(
        !text.contains("does not change") && !text.contains("is a link"),
        "{text}"
    );
    // A sibling whose name starts the same is not in the store directory.
    fs::create_dir(home.store("acme2")).unwrap();
    fs::rename(acme.join("real.db"), home.store("acme2").join("real.db")).unwrap();
    fs::remove_file(acme.join("unimatrix.db")).unwrap();
    symlink("../acme2/real.db", acme.join("unimatrix.db")).unwrap();
    let text = owners_differ(root, me, &store("acme"));
    assert!(
        text.contains("which this command does not change"),
        "{text}"
    );

    // The store leads outside the base: both owners, but no command.
    symlink(&disk, home.store("gamma")).unwrap();
    let text = owners_differ(root, me, &store("gamma"));
    assert!(
        text.contains(&format!(
            "the store is at {}, outside the store base",
            quote(&disk)
        )),
        "{text}"
    );
    assert!(
        text.contains("uid 0") && text.contains(&format!("to uid {uid}")),
        "{text}"
    );
    assert_no_command(&text);
}

/// `HOME` cannot be searched, so the look at the base fails there.
#[test]
fn test_cannot_examine_home_names_the_permission() {
    let home = Home::new();
    set_mode(&home.root, 0o600);
    let u = resolve_missing_ok(&home.base).unwrap_err();
    let text = cannot_examine(&u, &home.base, home.owner());
    assert!(
        text.contains(&quote(&home.root)) && text.contains("cannot search it"),
        "{text}"
    );
    assert_no_command(&text);
}

/// D-096, with the cleanup that slug mode uses.
#[test]
fn test_outcome_says_what_the_cleanup_did() {
    use crate::snapshot::files::Created;

    assert_eq!(nothing_written("cause"), "cause\n  nothing was written");
    let once = "cause; nothing was written";
    assert_eq!(nothing_written(once), once, "not said twice");

    let home = Home::with_archive();
    let partial = &home.paths.partial;
    let run = |leftover: bool| {
        let mut created = Created::new();
        created.dir(partial).unwrap();
        if leftover {
            fs::write(partial.join("foreign"), "").unwrap();
        }
        let error = created.undo("cause".into()).to_string();
        after_cleanup(&error, partial)
    };
    let path = quote(partial);
    assert_eq!(
        run(false),
        format!("cause\n  the unfinished snapshot {path} was removed")
    );
    let text = run(true);
    assert!(partial.exists());
    assert!(text.starts_with("cause\n  cannot remove"), "{text}");
    assert!(text.ends_with(&format!("is left at {path}")), "{text}");

    set_mode(&home.paths.slug_dir, 0o600);
    let text = after_cleanup("cause", partial);
    assert!(text.contains("it is not known whether"), "{text}");
}
