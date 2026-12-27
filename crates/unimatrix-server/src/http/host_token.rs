//! The host token: live reader and rotation (#1088, ADR-001 bugfix-1088).
//!
//! `{data_dir}/token` is an operator credential valid on every project. The
//! server refuses it unless `[http] legacy_token_enabled = true`, and no
//! command emits it. `rotate-host-token` replaces it; the server re-reads the
//! file when its stamp changes, so the old value dies on the next request.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use rand::TryRngCore;

use crate::error::ServerError;
use crate::http::file_stamp::Stamp;
use crate::http::state_owner::StateWriter;
use crate::http::token::{TOKEN_FILE_NAME, parse_token};
use crate::project;

#[derive(Debug, Default)]
struct Snapshot {
    /// `None` = nothing cached: missing file or a stat/read error. Never cached
    /// under a stamp, so a repaired file is picked up on the next request.
    stamp: Option<Stamp>,
    token: Option<[u8; 32]>,
    error_logged: bool,
}

/// Reads `{data_dir}/token`, reloading when the file changes. A missing,
/// unreadable or malformed file yields `None`: no host token matches.
#[derive(Debug)]
pub(crate) struct HostTokenFile {
    path: PathBuf,
    snap: RwLock<Snapshot>,
}

impl HostTokenFile {
    pub(crate) fn open(data_dir: &Path) -> Self {
        HostTokenFile {
            path: data_dir.join(TOKEN_FILE_NAME),
            snap: RwLock::new(Snapshot::default()),
        }
    }

    /// The token as of now.
    pub(crate) fn current(&self) -> Option<[u8; 32]> {
        let stamp = Stamp::of(&self.path);
        if let Ok(s) = &stamp {
            let r = self.snap.read().unwrap_or_else(|p| p.into_inner());
            if s.is_some() && r.stamp == *s {
                return r.token;
            }
        }
        let mut w = self.snap.write().unwrap_or_else(|p| p.into_inner());
        let loaded = stamp.and_then(|s| match s {
            None => Ok(None),
            Some(st) => std::fs::read(&self.path).map(|b| Some((st, b))),
        });
        *w = match loaded {
            Ok(None) => Snapshot::default(),
            Ok(Some((st, bytes))) => {
                let token = std::str::from_utf8(&bytes)
                    .ok()
                    .and_then(|s| parse_token(s).ok());
                if token.is_none() {
                    // Once per stamp: only reached on a stamp change.
                    tracing::error!("host token file is malformed; the host token is refused");
                }
                Snapshot {
                    stamp: Some(st),
                    token,
                    error_logged: false,
                }
            }
            Err(e) => {
                if !w.error_logged {
                    tracing::error!(error = %e, "host token file unreadable; the host token is refused");
                }
                Snapshot {
                    error_logged: true,
                    ..Snapshot::default()
                }
            }
        };
        w.token
    }
}

/// Run the `rotate-host-token` subcommand. Sync, no tokio (C-10).
///
/// Prints nothing on stdout and never the token value.
///
/// # Errors
///
/// [`ServerError`] when no token file exists in the resolved data directory,
/// the caller is not the server's user or root, or the file cannot be replaced.
pub fn run_rotate_host_token(project_dir: Option<&Path>) -> Result<(), ServerError> {
    let init_err = |e: std::io::Error| ServerError::ProjectInit(e.to_string());
    let data_dir = project::resolve_paths(project_dir, None)
        .map_err(init_err)?
        .data_dir;
    // Before anything is created, so a wrong --project-dir leaves no directory (#1112).
    existing_token_file(&data_dir)?;
    project::ensure_data_directory(project_dir, None).map_err(init_err)?;
    let path = rotate(&data_dir)?;
    eprintln!(
        "host token rotated: {}\n\
         The previous value stops working on the next request; no restart is needed. \
         Scoped tokens are not affected.",
        path.display()
    );
    Ok(())
}

/// The path of the token file, which must exist.
fn existing_token_file(data_dir: &Path) -> Result<PathBuf, ServerError> {
    let path = data_dir.join(TOKEN_FILE_NAME);
    match std::fs::metadata(&path) {
        Ok(meta) if meta.is_file() => Ok(path),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            Err(ServerError::Config(format!(
                "cannot access the host token at {}: {e}; nothing was rotated",
                path.display()
            )))
        }
        _ => Err(ServerError::Config(format!(
            "no host token at {}; nothing was rotated. Check --project-dir \
             (in the container: --project-dir /data), or start the server once to create it.",
            path.display()
        ))),
    }
}

fn rotate(data_dir: &Path) -> Result<PathBuf, ServerError> {
    let path = existing_token_file(data_dir)?;
    let mut secret = [0u8; 32];
    rand::rngs::OsRng
        .try_fill_bytes(&mut secret)
        .map_err(|e| ServerError::Config(format!("OS RNG unavailable: {e}")))?;
    StateWriter::acquire(data_dir)?.replace(TOKEN_FILE_NAME, hex::encode(secret).as_bytes())?;
    Ok(path)
}

#[cfg(test)]
#[path = "host_token_tests.rs"]
mod tests;
