//! Atomic, idempotent `[[projects]]` routing-intent writes: `register` adds the
//! slug's stanza to `config.toml`, `project delete` removes it (ADR-007, #1122).
//!
//! - **Atomic** (SR-07 / R-06): a temp file in the SAME dir + `fsync` + atomic
//!   `rename` over `config.toml`. A crash before the rename leaves the OLD complete
//!   file; after it, the NEW complete file — never a partial/corrupt config.
//! - **Idempotent**: nothing is written when the stanza is already present (add) or
//!   absent (remove).
//! - **Preserving**: a read-modify-write round-trip of the whole TOML document keeps
//!   every other section and stanza intact. Comments are lost.
//! - **Writable by its owner only** (#1113): `docker exec` can run with umask 0000
//!   or as root, and the server refuses a world-writable config. Files are created
//!   [`CONFIG_MODE`] and belong to the server's user. `tokens.lock` is not taken, so
//!   a root-owned lock file cannot break `register`.
//! - **Distroless-safe** (C-05): `std::fs` + the in-tree `toml` lib only — no shell.
//!
//! The `slug` is the `ProjectSlug` newtype (charset-constrained
//! `^[a-z0-9][a-z0-9-]{0,62}$`), so no TOML metacharacter (quote, newline, bracket)
//! can survive into the stanza value — the write side carries no injection surface.

use std::io::{ErrorKind, Write as _};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::ServerError;
use crate::http::ProjectSlug;
use crate::http::state_owner::{StateOwner, create_exclusive, give};
use crate::infra::config::load_config;

/// Readable by all: operators edit these files by hand, and `docker cp` copies them
/// back with the same mode but another owner. They hold no secrets (D-H15).
const CONFIG_MODE: u32 = 0o644;
const CONFIG_FILE: &str = "config.toml";

/// Temp-file prefix for the atomic config write. Same-dir sibling of `config.toml`
/// so the rename is intra-filesystem (atomic). Dotted so it is hidden, and tagged
/// with PID and time because PIDs repeat across containers sharing a volume.
const TMP_PREFIX: &str = ".config.toml.";

/// Ensure a `[[projects]] slug = "<slug>"` stanza exists in `config.toml` under
/// `config_data_dir`, written atomically. Idempotent and additive (ADR-007 / R-06).
///
/// A missing `config.toml` starts from an empty document (NOT an error) so the first
/// `register` on a clean deployment writes the first stanza exactly as the Nth does.
/// An unreadable or malformed one is a loud error — it is never blindly clobbered.
pub(super) fn ensure_project_stanza(
    config_data_dir: &Path,
    slug: &ProjectSlug,
) -> Result<(), ServerError> {
    let config_path = config_data_dir.join(CONFIG_FILE);
    let mut doc = read_document(&config_path)?;
    let projects = doc
        .entry("projects")
        .or_insert_with(|| toml::Value::Array(Vec::new()));
    let array = stanzas(projects)?;
    if array.iter().any(|entry| is_for(entry, slug)) {
        // Idempotent no-op: re-register of an already-listed slug duplicates
        // nothing and rewrites nothing (R-05/R-06).
        return Ok(());
    }
    let mut stanza = toml::value::Table::new();
    stanza.insert(
        "slug".to_string(),
        toml::Value::String(slug.as_str().to_string()),
    );
    array.push(toml::Value::Table(stanza));
    write_document(config_data_dir, &config_path, &doc)
}

/// Remove every `[[projects]]` stanza for `slug`; returns whether there was one.
/// Without one, nothing is written, so this also passes on a read-only config.
pub(super) fn remove_project_stanza(
    config_data_dir: &Path,
    slug: &ProjectSlug,
) -> Result<bool, ServerError> {
    let config_path = config_data_dir.join(CONFIG_FILE);
    let result = (|| {
        let mut doc = read_document(&config_path)?;
        let Some(projects) = doc.get_mut("projects") else {
            return Ok(false);
        };
        let array = stanzas(projects)?;
        let before = array.len();
        array.retain(|entry| !is_for(entry, slug));
        if array.len() == before {
            return Ok(false);
        }
        if array.is_empty() {
            doc.remove("projects");
        }
        write_document(config_data_dir, &config_path, &doc)?;
        Ok(true)
    })();
    result.map_err(|e: ServerError| {
        ServerError::Config(format!(
            "cannot remove project '{slug}' from its config: {}\n\
             nothing was changed. Fix that error and run the command again; or remove the \
             [[projects]] stanza with slug = \"{slug}\" from {} by hand, restart the \
             server, then run the command again",
            message(&e),
            config_path.display()
        ))
    })
}

/// Check the merged config, as the next boot will read it. `Some` is a warning:
/// another file still declares the slug, or the check could not be done.
pub(super) fn still_declared_warning(
    home_dir: &Path,
    config_data_dir: &Path,
    slug: &ProjectSlug,
) -> Option<String> {
    match load_config(home_dir, config_data_dir) {
        Ok(loaded) if !loaded.projects.contains(slug) => None,
        Ok(_) => Some(format!(
            "WARNING: '{slug}' is still declared in [[projects]] and will be served or \
             reported missing after a restart. Remove its stanza from {} or from the file \
             named by UNIMATRIX_CONFIG",
            home_dir.join(".unimatrix").join(CONFIG_FILE).display()
        )),
        Err(e) => Some(format!(
            "WARNING: could not check whether another config file still declares '{slug}': {e}"
        )),
    }
}

/// Create `path` with `body` unless it exists. Best-effort: a failure is logged
/// and never fails the command.
pub(super) fn seed_if_absent(config_data_dir: &Path, path: &Path, body: &str) {
    let warn = |error: &dyn std::fmt::Display| {
        tracing::warn!(path = %path.display(), error = %error, "config seed not written");
    };
    let owner = match StateOwner::recipient(config_data_dir) {
        Ok(owner) => owner,
        Err(e) => return warn(&e),
    };
    let mut file = match create_exclusive(path, CONFIG_MODE) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return,
        Err(e) => return warn(&e),
    };
    if let Err(e) = give(&file, owner).and_then(|()| file.write_all(body.as_bytes())) {
        let _ = std::fs::remove_file(path);
        warn(&e);
    }
}

fn message(e: &ServerError) -> String {
    match e {
        ServerError::Config(msg) => msg.clone(),
        other => other.to_string(),
    }
}

fn is_for(entry: &toml::Value, slug: &ProjectSlug) -> bool {
    entry.get("slug").and_then(toml::Value::as_str) == Some(slug.as_str())
}

fn stanzas(projects: &mut toml::Value) -> Result<&mut Vec<toml::Value>, ServerError> {
    projects.as_array_mut().ok_or_else(|| {
        ServerError::Config(
            "config.toml `projects` is not an array-of-tables; refusing to write".to_string(),
        )
    })
}

/// Only a missing file is an empty document.
fn read_document(path: &Path) -> Result<toml::value::Table, ServerError> {
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        other => other.map_err(|e| {
            ServerError::Config(format!(
                "config.toml at {} cannot be read; refusing to write over it: {e}",
                path.display()
            ))
        })?,
    };
    toml::from_str(&text).map_err(|e| {
        ServerError::Config(format!(
            "config.toml at {} is malformed; refusing to write over it: {e}",
            path.display()
        ))
    })
}

/// Atomically replace `target`: a uniquely-named temp file in `dir` (the SAME
/// directory as `target`), owner, `fsync` (durability before the rename), then
/// `rename` over `target`. The temp file is removed on any failure.
fn write_document(dir: &Path, target: &Path, doc: &toml::value::Table) -> Result<(), ServerError> {
    let text = toml::to_string_pretty(doc)
        .map_err(|e| ServerError::Config(format!("failed to serialize config.toml: {e}")))?;
    let owner = StateOwner::recipient(dir)?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let tmp = dir.join(format!("{TMP_PREFIX}{}.{nanos}.tmp", std::process::id()));
    let mut file = create_exclusive(&tmp, CONFIG_MODE).map_err(|e| {
        ServerError::Config(format!(
            "failed to create temp config at {}: {e}",
            tmp.display()
        ))
    })?;
    give(&file, owner)
        .and_then(|()| file.write_all(text.as_bytes()))
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&tmp, target))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            ServerError::Config(format!(
                "failed to atomically install config at {}: {e}",
                target.display()
            ))
        })
}

#[cfg(test)]
#[path = "config_write_tests.rs"]
mod tests;
