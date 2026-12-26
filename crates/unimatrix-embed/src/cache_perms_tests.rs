//! Model cache permissions (#1113). Modes are set by hand here, because the umask
//! is process-wide; `tests/client_bundle_issue_e2e.rs` in the server crate runs
//! `model-download` under umask 0000.

use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

use super::*;

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn test_create_dirs_sets_modes_and_keeps_existing() {
    let tmp = tempfile::tempdir().unwrap();
    chmod(tmp.path(), 0o700);
    let dir = tmp.path().join("a/b/c");
    create_dirs(&dir, 0o700).unwrap();
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&tmp.path().join("a/b")) & 0o022, 0);
    assert_eq!(mode(tmp.path()), 0o700);
    create_dirs(&dir, 0o755).unwrap();
    assert_eq!(mode(&dir), 0o700, "existing directory unchanged");
}

#[test]
fn test_install_replaces_writable_target_without_leftovers() {
    let tmp = tempfile::tempdir().unwrap();
    let (from, dir) = (tmp.path().join("blob"), tmp.path().join("m"));
    fs::write(&from, "new").unwrap();
    chmod(&from, 0o666);
    fs::create_dir(&dir).unwrap();
    let to = dir.join("model.onnx");
    fs::write(&to, "").unwrap();
    chmod(&to, 0o666);

    install(tmp.path(), &from, &to).unwrap();

    assert_eq!(fs::read_to_string(&to).unwrap(), "new");
    assert_eq!(mode(&to) & 0o022, 0);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);

    install(tmp.path(), &tmp.path().join("absent"), &to).unwrap_err();
    assert_eq!(fs::read_to_string(&to).unwrap(), "new");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
}

#[test]
fn test_secure_tree_strips_write_and_does_not_follow_symlinks() {
    let tmp = tempfile::tempdir().unwrap();
    let outside = tmp.path().join("outside");
    fs::write(&outside, "x").unwrap();
    chmod(&outside, 0o666);
    let root = tmp.path().join("repo");
    let blobs = root.join("blobs");
    fs::create_dir_all(&blobs).unwrap();
    let blob = blobs.join("b");
    fs::write(&blob, "x").unwrap();
    symlink(&outside, root.join("link")).unwrap();
    for path in [&root, &blobs] {
        chmod(path, 0o777);
    }
    chmod(&blob, 0o666);

    secure_tree(&root);

    assert_eq!(mode(&root), 0o755);
    assert_eq!(mode(&blobs), 0o755);
    assert_eq!(mode(&blob), 0o644);
    assert_eq!(mode(&outside), 0o666, "symlink target untouched");
}

#[test]
fn test_mode_changes_do_not_follow_symlinks() {
    let tmp = tempfile::tempdir().unwrap();
    let (outside, link) = (tmp.path().join("outside"), tmp.path().join("link"));
    fs::create_dir(&outside).unwrap();
    chmod(&outside, 0o777);
    symlink(&outside, &link).unwrap();
    secure_dir(&link);
    make_private(&link);
    assert_eq!(mode(&outside), 0o777);
    secure_dir(&outside);
    assert_eq!(mode(&outside), 0o755);
    make_private(&outside);
    assert_eq!(mode(&outside), 0o700);
}

#[test]
#[tracing_test::traced_test]
fn test_warn_if_exposed_covers_model_cache_and_hub_copy() {
    let tmp = tempfile::tempdir().unwrap();
    chmod(tmp.path(), 0o700);
    let model = tmp.path().join("models/m");
    let hub = tmp.path().join(".cache/huggingface/hub/repo");
    create_dirs(&model, 0o755).unwrap();
    create_dirs(&hub.join("blobs"), 0o755).unwrap();
    fs::write(hub.join("blobs/b"), "x").unwrap();
    chmod(&hub.join("blobs/b"), 0o644);
    for path in [&model, &hub] {
        for dir in path.ancestors().take_while(|d| *d != tmp.path()) {
            chmod(dir, 0o755);
        }
    }

    warn_if_exposed(&model, &hub);
    warn_if_exposed(&tmp.path().join("no/m"), &tmp.path().join("no/hub/repo"));
    assert!(!logs_contain("writable by other users"), "control");

    chmod(&tmp.path().join("models"), 0o1777);
    warn_if_exposed(&model, &hub);
    assert!(!logs_contain("writable by other users"), "sticky directory");
    chmod(&tmp.path().join("models"), 0o755);

    for (path, loose, strict) in [
        (tmp.path().join("models"), 0o777, 0o755),
        (model.clone(), 0o775, 0o755),
        (tmp.path().join(".cache"), 0o777, 0o755),
        (hub.join("blobs/b"), 0o666, 0o644),
    ] {
        chmod(&path, loose);
        warn_if_exposed(&model, &hub);
        chmod(&path, strict);
        logs_assert(|lines| {
            let field = format!("path={}", path.display());
            let found = lines.iter().any(|l| l.ends_with(&field));
            found.then_some(()).ok_or(field)
        });
    }
}

/// Needs root: hands files to the parent directory's owner.
#[test]
fn test_files_created_by_root_belong_to_the_parent_owner() {
    let tmp = tempfile::tempdir().unwrap();
    if fs::metadata(tmp.path()).unwrap().uid() != 0 {
        eprintln!("SKIP: not root");
        return;
    }
    std::os::unix::fs::chown(tmp.path(), Some(65532), Some(65532)).unwrap();
    let dir = tmp.path().join("a/b");
    create_dirs(&dir, 0o755).unwrap();
    let from = tmp.path().join("blob");
    fs::write(&from, "x").unwrap();
    install(tmp.path(), &from, &dir.join("model.onnx")).unwrap();
    for path in ["a", "a/b", "a/b/model.onnx"] {
        assert_eq!(fs::metadata(tmp.path().join(path)).unwrap().uid(), 65532);
    }
}
