//! Tests of the modes of state directories, and of printing names from the disk.

use super::*;
use std::fs;
use std::os::unix::fs::symlink;

fn mode(dir: &Path) -> u32 {
    fs::metadata(dir).unwrap().permissions().mode() & 0o7777
}

#[test]
fn test_deny_others_write_keeps_the_other_bits() {
    let tmp = tempfile::TempDir::new().unwrap();
    for (before, after, changed) in [
        (0o777, 0o755, OthersWrite::Removed),
        (0o1775, 0o1755, OthersWrite::Removed),
        (0o700, 0o700, OthersWrite::Denied),
        (0o755, 0o755, OthersWrite::Denied),
    ] {
        fs::set_permissions(tmp.path(), fs::Permissions::from_mode(before)).unwrap();
        assert_eq!(deny_others_write(tmp.path()).unwrap(), changed);
        assert_eq!(mode(tmp.path()), after);
    }
}

#[test]
fn test_deny_others_write_does_not_follow_symlinks() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (dir, file) = (tmp.path().join("dir"), tmp.path().join("file"));
    fs::create_dir(&dir).unwrap();
    fs::write(&file, "x").unwrap();
    for target in [&dir, &file] {
        let link = target.with_extension("link");
        symlink(target, &link).unwrap();
        for (loose, found) in [
            (0o777, OthersWrite::BehindLink),
            (0o700, OthersWrite::Denied),
        ] {
            fs::set_permissions(target, fs::Permissions::from_mode(loose)).unwrap();
            assert_eq!(deny_others_write(&link).unwrap(), found);
            assert_eq!(mode(target), loose, "target untouched");
        }
    }
}

/// `~/.unimatrix` on another disk.
#[test]
fn test_ensure_data_directory_works_behind_a_symlink() {
    let project = tempfile::TempDir::new().unwrap();
    let home = tempfile::TempDir::new().unwrap();
    let (disk, base) = (home.path().join("disk"), home.path().join(".unimatrix"));
    fs::create_dir(&disk).unwrap();
    fs::set_permissions(&disk, fs::Permissions::from_mode(0o775)).unwrap();
    symlink(&disk, &base).unwrap();
    let paths = crate::project::ensure_data_directory(Some(project.path()), Some(&base)).unwrap();
    assert!(paths.vector_dir.is_dir());
    assert_eq!(mode(&paths.data_dir), 0o700);
    assert_eq!(mode(&disk), 0o775);
    assert_eq!(
        paths.warnings,
        [OthersWrite::BehindLink.message(&base).unwrap()]
    );
}

#[test]
fn test_ensure_data_directory_tightens_existing_directories() {
    let project = tempfile::TempDir::new().unwrap();
    let home = tempfile::TempDir::new().unwrap();
    let base = home.path().join(".unimatrix");
    let ensure =
        || crate::project::ensure_data_directory(Some(project.path()), Some(&base)).unwrap();
    let paths = ensure();
    assert!(paths.warnings.is_empty(), "nothing existed before");
    let dirs = [&base, &paths.data_dir, &paths.vector_dir];
    for dir in dirs {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o777)).unwrap();
    }
    let warnings = ensure().warnings;
    let expected = dirs.map(|dir| OthersWrite::Removed.message(dir).unwrap());
    assert_eq!(warnings, expected);
    assert!(ensure().warnings.is_empty(), "reported once");
    assert_eq!(mode(&base), 0o755);
    assert_eq!(mode(&paths.data_dir), 0o700);
    assert_eq!(mode(&paths.vector_dir), 0o755);
}

/// What `create` returned for a dangling link before it had its own text (#1204).
const DANGLING_KIND: io::ErrorKind = io::ErrorKind::AlreadyExists;

fn entries(dir: &Path) -> Vec<std::ffi::OsString> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    names
}

fn assert_names_missing_target(error: &io::Error, link: &Path, target: &Path) {
    assert_eq!(error.kind(), DANGLING_KIND);
    let text = error.to_string();
    for part in [
        format!("'{}' is a link", link.display()),
        format!("target '{}' is missing", target.display()),
    ] {
        assert!(text.contains(&part), "{part:?} not in {text:?}");
    }
}

#[test]
fn test_missing_link_target_only_for_dangling_links() {
    let tmp = tempfile::TempDir::new().unwrap();
    let at = |name: &str| tmp.path().join(name);
    fs::create_dir(at("dir")).unwrap();
    fs::write(at("file"), "x").unwrap();
    for (target, link) in [
        (at("dir"), "to_dir"),
        (at("file"), "to_file"),
        (at("loop"), "loop"),
        (at("gone"), "absolute"),
        ("gone".into(), "relative"),
        (at("absolute"), "chain"),
    ] {
        symlink(target, at(link)).unwrap();
    }
    for name in ["nothing", "dir", "file", "to_dir", "to_file", "loop"] {
        assert!(missing_link_target(&at(name)).is_none(), "{name}");
    }
    for (name, target) in [
        ("absolute", "gone"),
        ("relative", "gone"),
        ("chain", "absolute"),
    ] {
        let error = missing_link_target(&at(name)).unwrap();
        assert_names_missing_target(&error, &at(name), &at(target));
    }
    assert!(!at("gone").exists());
}

/// A name from the disk must not reach the terminal as it is (vnc-051 D-122).
#[test]
fn test_missing_link_target_escapes_hostile_names() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir = tmp.path().display();
    for (target, shown) in [
        (
            "gone\x1b[31m\n  sudo x",
            format!(r"$'{dir}/gone\033[31m\012  sudo x'"),
        ),
        ("it's", format!(r"'{dir}/it'\''s'")),
    ] {
        let link = tmp.path().join("link\u{7}");
        symlink(target, &link).unwrap();
        for error in [
            missing_link_target(&link).unwrap(),
            create(&link).unwrap_err(),
        ] {
            let text = error.to_string();
            let start =
                format!(r"$'{dir}/link\007' is a link, but its target {shown} is missing; ");
            assert!(text.starts_with(&start), "{text:?}");
        }
        fs::remove_file(&link).unwrap();
    }
}

/// The shown word has no deceptive character, and a shell reads the real name (D-132).
#[test]
fn test_quote_hides_nothing_and_stays_correct() {
    // The lines of category Cf in DerivedGeneralCategory-18.0.0.txt, without U+E0001 and
    // U+E0020-E007F, and the other ranges of FR-40.
    let classes = [
        '\u{ad}'..='\u{ad}',
        '\u{600}'..='\u{605}',
        '\u{61c}'..='\u{61c}',
        '\u{6dd}'..='\u{6dd}',
        '\u{70f}'..='\u{70f}',
        '\u{890}'..='\u{891}',
        '\u{8e2}'..='\u{8e2}',
        '\u{180e}'..='\u{180e}',
        '\u{200b}'..='\u{200f}',
        '\u{202a}'..='\u{202e}',
        '\u{2060}'..='\u{2064}',
        '\u{2066}'..='\u{206f}',
        '\u{feff}'..='\u{feff}',
        '\u{fff9}'..='\u{fffb}',
        '\u{110bd}'..='\u{110bd}',
        '\u{110cd}'..='\u{110cd}',
        '\u{13430}'..='\u{1343f}',
        '\u{1bca0}'..='\u{1bca3}',
        '\u{1d173}'..='\u{1d17a}',
        // Not Cf.
        '\u{34f}'..='\u{34f}',
        '\u{17b4}'..='\u{17b5}',
        '\u{180b}'..='\u{180d}',
        '\u{180f}'..='\u{180f}',
        '\u{1}'..='\u{1f}',
        '\u{7f}'..='\u{9f}',
        '\u{115f}'..='\u{1160}',
        '\u{3164}'..='\u{3164}',
        '\u{ffa0}'..='\u{ffa0}',
        '\u{fe00}'..='\u{fe0f}',
        '\u{e0100}'..='\u{e01ef}',
        '\u{e0000}'..='\u{e007f}',
        '\u{2028}'..='\u{2029}',
    ];
    let names: Vec<String> = classes
        .into_iter()
        .flatten()
        .map(|c| format!("/é/it's \\{c}7  x"))
        .collect();
    let mut command = String::from("printf '%s\\0'");
    for name in &names {
        let shown = quote(Path::new(name));
        assert!(shown.starts_with("$'") && shown.is_ascii(), "{shown:?}");
        assert!(!shown.contains(char::is_control), "{shown:?}");
        let c = name.chars().nth(9).unwrap();
        let escaped = escape(c.to_string().as_bytes());
        assert!(escaped.starts_with('\\') && escaped.is_ascii(), "{c:?}");
        command.push_str(&format!(" {shown}"));
    }
    let read = std::process::Command::new("bash")
        .args(["-c", &command])
        .output()
        .unwrap();
    let read = String::from_utf8(read.stdout).unwrap();
    assert!(read.split_terminator('\0').eq(&names), "{read:?}");
    assert_eq!(quote(Path::new("/a\u{202e}b")), r"$'/a\342\200\256b'");
    for plain in ["/a  b", "/é/日本/שלום/🦀"] {
        assert_eq!(quote(Path::new(plain)), format!("'{plain}'"));
    }
}

#[test]
fn test_escape_changes_only_deceptive_characters() {
    assert_eq!(
        escape("no: \x1b[2J\x07\r\n\u{9b}\u{202e}\u{200b}\u{2028}x".as_bytes()),
        r"no: \033[2J\007\015\012\302\233\342\200\256\342\200\213\342\200\250x"
    );
    let plain = r"it's a \ in  é 日本 🦀";
    assert_eq!(escape(plain.as_bytes()), plain);
}

/// Security finding 7: an incomplete sequence at the end, a surrogate, and a stray byte.
#[test]
fn test_escape_shows_invalid_utf8_as_octal() {
    for (text, shown) in [
        (&b"a\xC3"[..], r"a\303"),
        (b"a\xF0", r"a\360"),
        (b"a\xF0\x9F\xA6", r"a\360\237\246"),
        (b"a\xED\xA0\x80b", r"a\355\240\200b"),
        (b"\xFF\n\xC3\xA9", "\\377\\012\u{e9}"),
    ] {
        assert_eq!(escape(text), shown);
    }
}

/// Only the text for a dangling link is new (#1204).
#[test]
fn test_ensure_data_directory_by_state_of_vector() {
    let project = tempfile::TempDir::new().unwrap();
    let home = tempfile::TempDir::new().unwrap();
    let base = home.path().join(".unimatrix");
    let ensure = || crate::project::ensure_data_directory(Some(project.path()), Some(&base));

    // Missing: created.
    let paths = ensure().unwrap();
    let vector = &paths.vector_dir;
    assert!(fs::symlink_metadata(vector).unwrap().is_dir());
    assert_eq!(mode(vector) & !0o755, 0);
    assert_eq!(entries(&paths.data_dir), ["vector"]);

    // Real directory: mode corrected.
    fs::set_permissions(vector, fs::Permissions::from_mode(0o777)).unwrap();
    let warnings = ensure().unwrap().warnings;
    assert_eq!(warnings, [OthersWrite::Removed.message(vector).unwrap()]);
    assert_eq!(mode(vector), 0o755);

    // Link to a directory: stays a link, target untouched.
    let target = home.path().join("index");
    fs::rename(vector, &target).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o775)).unwrap();
    symlink(&target, vector).unwrap();
    let warnings = ensure().unwrap().warnings;
    assert_eq!(warnings, [OthersWrite::BehindLink.message(vector).unwrap()]);
    assert_eq!(fs::read_link(vector).unwrap(), target);
    assert_eq!(mode(&target), 0o775);

    // Dangling, absolute and relative: an error, and nothing is created.
    fs::remove_dir(&target).unwrap();
    assert_names_missing_target(&ensure().unwrap_err(), vector, &target);
    fs::remove_file(vector).unwrap();
    symlink("gone", vector).unwrap();
    let gone = paths.data_dir.join("gone");
    assert_names_missing_target(&ensure().unwrap_err(), vector, &gone);
    assert_eq!(entries(&paths.data_dir), ["vector"]);
    assert_eq!(entries(home.path()), [".unimatrix"]);

    // The target is back: works again.
    fs::create_dir(&gone).unwrap();
    assert!(ensure().unwrap().warnings.is_empty());
}

#[test]
fn test_ensure_data_directory_names_other_dangling_links() {
    let project = tempfile::TempDir::new().unwrap();
    let home = tempfile::TempDir::new().unwrap();
    let base = home.path().join(".unimatrix");
    let missing = home.path().join("missing");
    let ensure = || crate::project::ensure_data_directory(Some(project.path()), Some(&base));

    let data_dir = ensure().unwrap().data_dir;
    fs::remove_dir_all(&data_dir).unwrap();
    symlink(&missing, &data_dir).unwrap();
    assert_names_missing_target(&ensure().unwrap_err(), &data_dir, &missing);

    fs::remove_dir_all(&base).unwrap();
    symlink(&missing, &base).unwrap();
    assert_names_missing_target(&ensure().unwrap_err(), &base, &missing);
    assert_eq!(entries(home.path()), [".unimatrix"]);
}

#[test]
fn test_create_keeps_the_error_of_a_link_loop() {
    let tmp = tempfile::TempDir::new().unwrap();
    let link = tmp.path().join("loop");
    symlink(&link, &link).unwrap();
    let error = create(&link).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert!(error.raw_os_error().is_some(), "not replaced: {error}");
}
