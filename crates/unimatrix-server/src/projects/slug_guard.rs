//! Names and directories `register` and purge must not touch (#1123).
//!
//! Slug directories share `{base}` with the servers' own data directories (named
//! by a 16-character hex hash) and with client files such as `bin/`. This is not
//! part of `validate_slug`, because `export` and `import` accept hash names.

use std::io::ErrorKind;
use std::path::Path;

use super::{PROJECT_CONFIG_NAME, PROJECT_DB_NAME, PROJECT_VECTOR_DIR};
use crate::error::ServerError;
use crate::http::ProjectSlug;

/// Entries found only in a server's own data directory.
const SERVER_ENTRIES: [&str; 3] = ["token", "tokens.json", "tls"];

fn is_data_dir_name(slug: &str) -> bool {
    slug.len() == 16
        && slug
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A slug store entry: the DB with its WAL, journal and migration backups (all
/// share the DB's name as prefix), the vector index, or the per-slug config.
fn is_store_entry(name: &str) -> bool {
    name.starts_with(PROJECT_DB_NAME) || name == PROJECT_VECTOR_DIR || name == PROJECT_CONFIG_NAME
}

/// Refuse `action` ("register" or "purge") unless `dir` is absent, empty, or
/// looks like a slug store. Changes nothing.
pub(super) fn ensure_slug_dir(
    action: &str,
    slug: &ProjectSlug,
    dir: &Path,
) -> Result<(), ServerError> {
    let refuse = |why: String| {
        Err(ServerError::Config(format!(
            "refusing to {action} '{slug}': {why}\nnothing was changed"
        )))
    };
    if is_data_dir_name(slug.as_str()) {
        return refuse(format!(
            "names of 16 hex characters belong to the servers' own data directories, which \
             hold tokens, config and certificates. If it was registered as a project, \
             'project delete {slug}' removes it from the config"
        ));
    }
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return refuse(format!("cannot check {}: {e}", dir.display())),
        Ok(meta) if !meta.is_dir() => {
            return refuse(format!(
                "{} is a symlink or a file, not a project directory",
                dir.display()
            ));
        }
        Ok(_) => {}
    }
    let names: Vec<String> = match std::fs::read_dir(dir)
        .and_then(|entries| entries.map(|e| e.map(|e| e.file_name())).collect())
    {
        Ok(names) => {
            let names: Vec<std::ffi::OsString> = names;
            names
                .iter()
                .map(|n| n.to_string_lossy().into_owned())
                .collect()
        }
        Err(e) => return refuse(format!("cannot list {}: {e}", dir.display())),
    };
    if let Some(found) = names.iter().find(|n| SERVER_ENTRIES.contains(&n.as_str())) {
        return refuse(format!(
            "{} holds a server's own files ('{found}')",
            dir.display()
        ));
    }
    if !names.is_empty() && !names.iter().any(|n| is_store_entry(n)) {
        return refuse(format!(
            "{} is not empty and does not look like a project store. If its contents are \
             not needed, remove it by hand",
            dir.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "slug_guard_tests.rs"]
mod tests;
