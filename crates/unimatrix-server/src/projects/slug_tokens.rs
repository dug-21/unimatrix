//! A slug's client tokens, across every token table on this host (#1089).
//!
//! A slug's store is `{base}/{slug}`, shared by every `--project-dir`, while
//! `tokens.json` is per `--project-dir` hash. A lifecycle command that consulted
//! only its own table would miss tokens issued under another one, so both
//! functions here cover every `{base}/*/tokens.json`. A directory or table that
//! cannot be read is an error, never "no tokens".

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::ServerError;
use crate::http::ProjectSlug;
use crate::http::token_table::{EntryView, TOKENS_FILE, TokenTable};

/// One data dir whose token table holds active tokens for the slug.
#[derive(Debug)]
pub(super) struct SlugTable {
    data_dir: PathBuf,
    active: Vec<EntryView>,
}

fn unreadable(path: &Path, e: impl std::fmt::Display) -> ServerError {
    ServerError::Config(format!(
        "cannot check the client tokens in {}: {e}\n\
         nothing was changed; repair that file or restore it from a backup (or, if access \
         was denied, run as the server's user or root), then run the command again",
        path.display()
    ))
}

/// The command's own data dir, plus each directory under `base` with a token table.
fn token_data_dirs(base: &Path, own: &Path) -> Result<Vec<PathBuf>, ServerError> {
    let mut dirs = vec![own.to_path_buf()];
    let entries = match std::fs::read_dir(base) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(dirs),
        other => other.map_err(|e| unreadable(base, e))?,
    };
    for entry in entries {
        let dir = entry.map_err(|e| unreadable(base, e))?.path();
        if dir == own {
            continue;
        }
        let file = dir.join(TOKENS_FILE);
        match std::fs::metadata(&file) {
            Ok(_) => dirs.push(dir),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
            Err(e) => return Err(unreadable(&file, e)),
        }
    }
    dirs.sort();
    Ok(dirs)
}

/// Read every table; return those with an active token for `slug`.
pub(super) fn find_active(
    base: &Path,
    own: &Path,
    slug: &ProjectSlug,
) -> Result<Vec<SlugTable>, ServerError> {
    let mut found = Vec::new();
    for data_dir in token_data_dirs(base, own)? {
        let mut active = TokenTable::open(&data_dir)
            .list_for_checked(slug)
            .map_err(|e| unreadable(&data_dir.join(TOKENS_FILE), e))?;
        active.retain(|t| t.revoked_at.is_none());
        if !active.is_empty() {
            found.push(SlugTable { data_dir, active });
        }
    }
    Ok(found)
}

/// Revoke every active token for `slug` in `tables`. Each table's tokens go to
/// `report` as soon as that table is written, because a re-run after a failure in
/// a later table no longer finds them (#1131). Returns what was revoked.
pub(super) fn revoke_all(
    tables: &[SlugTable],
    slug: &ProjectSlug,
    report: &mut dyn FnMut(&EntryView),
) -> Result<Vec<EntryView>, ServerError> {
    let mut revoked = Vec::new();
    for table in tables {
        match TokenTable::open(&table.data_dir).revoke_all_for(slug) {
            Ok(rows) => {
                rows.iter().for_each(&mut *report);
                revoked.extend(rows);
            }
            Err(e) => {
                return Err(ServerError::Config(format!(
                    "failed to revoke the client tokens in {}: {e}\n\
                     no project data was destroyed; tokens already revoked: {}. \
                     Fix the error and run the purge again",
                    table.data_dir.join(TOKENS_FILE).display(),
                    labels(&revoked)
                )));
            }
        }
    }
    Ok(revoked)
}

/// Refuse a fresh registration of `slug` while an earlier project's tokens for
/// it are active: they would be accepted by the new project.
pub(super) fn ensure_none_active(
    base: &Path,
    own: &Path,
    slug: &ProjectSlug,
    dir: &Path,
) -> Result<(), ServerError> {
    let active: Vec<EntryView> = find_active(base, own, slug)?
        .into_iter()
        .flat_map(|t| t.active)
        .collect();
    if active.is_empty() {
        return Ok(());
    }
    let warning = if dir.exists() {
        format!(
            "\nWARNING: that command also deletes everything in {}, including any config.toml",
            dir.display()
        )
    } else {
        String::new()
    };
    Err(ServerError::Config(format!(
        "refusing to register project '{slug}': it has no store, but client tokens issued \
         for an earlier '{slug}' are still active: {}\n\
         revoke them first: project delete {slug} --purge --confirm {slug}{warning}",
        labels(&active)
    )))
}

fn labels(tokens: &[EntryView]) -> String {
    if tokens.is_empty() {
        return "none".to_string();
    }
    let labels: Vec<&str> = tokens.iter().map(|t| t.label.as_str()).collect();
    labels.join(", ")
}
