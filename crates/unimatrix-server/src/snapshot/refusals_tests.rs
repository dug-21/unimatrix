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
    let names: [&[u8]; 8] = [
        b"with space",
        b"it's",
        b"a\"b",
        b"$(touch x)`id`",
        b"new\nline'\\",
        b"\x1b[31mred",
        b"not utf-8 \xff",
        "\u{9b}31m".as_bytes(),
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
    let link = format!("is a link to {}", quote(&disk.join("real.db")));
    let text = owners_differ(root, me, &store("beta"));
    assert!(
        text.contains(&format!(
            "{link}, which this command does not change; check"
        )),
        "{text}"
    );
    let text = owners_differ(me, root, &store("beta"));
    assert!(text.contains(&format!("{link}; check")), "{text}");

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
