//! `project delete`: de-register (default) or `--purge` (vnc-034 D4, #1089, #1121).

use super::{ProjectRegistry, config_write, per_slug_data_dir, slug_guard, slug_lock, slug_tokens};
use crate::error::ServerError;
use crate::http::ProjectSlug;
use crate::http::token_table::EntryView;

impl ProjectRegistry {
    /// De-register (default) or purge (`--purge --confirm <slug>`) a project (D4).
    pub(super) fn delete(
        &self,
        raw_slug: &str,
        purge: bool,
        confirm: Option<&str>,
    ) -> Result<(), ServerError> {
        // Parse edge again (R-03) — validate before any path join.
        let slug = Self::validate_slug(raw_slug)?;
        if purge {
            self.purge(&slug, confirm)
        } else {
            self.deregister(&slug)
        }
    }

    /// Remove the routing intent only. PRESERVES the on-disk data dir (DB, vector,
    /// HASH CHAIN, analytics), which is what makes register's State-B re-attach
    /// possible. Accepts any valid slug, so a hash name registered by mistake can
    /// be undone (#1123).
    fn deregister(&self, slug: &ProjectSlug) -> Result<(), ServerError> {
        let dir = per_slug_data_dir(&self.base_dir, slug);
        let removed = config_write::remove_project_stanza(&self.config_data_dir, slug)?;
        let data = if dir.exists() {
            format!("data preserved at {}", dir.display())
        } else if removed {
            format!("it has no on-disk data at {}", dir.display())
        } else {
            return Err(ServerError::Config(format!(
                "project '{slug}' has no on-disk data at {} and no [[projects]] stanza in {} \
                 — nothing to de-register",
                dir.display(),
                self.config_data_dir.join("config.toml").display()
            )));
        };
        if removed {
            println!("de-registered project '{slug}' ({data})");
        } else {
            println!("project '{slug}' was already de-registered: no [[projects]] stanza ({data})");
        }
        eprintln!(
            "a running server keeps serving '{slug}' until it restarts.\n\
             `project register {slug}` re-attaches preserved data; after the restart,\n\
             `project delete {slug} --purge --confirm {slug}` destroys it permanently"
        );
        self.warn_if_still_declared(slug);
        Ok(())
    }

    /// DESTROY the on-disk store + hash chain: the ONE operation that destroys
    /// integrity (drops the unrollbackable chain).
    ///
    /// The lock comes before anything is read or changed (#1121) and is held
    /// through the destroy. The stanza goes before the tokens because `register`
    /// can restore it, while a revoke is permanent. Every failure up to the destroy
    /// leaves the data intact, and purge can always be run again.
    fn purge(&self, slug: &ProjectSlug, confirm: Option<&str>) -> Result<(), ServerError> {
        let dir = per_slug_data_dir(&self.base_dir, slug);
        slug_guard::ensure_slug_dir("purge", slug, &dir)?;
        // The operator must RE-TYPE the slug; a bare --purge is NOT enough.
        if confirm != Some(slug.as_str()) {
            return Err(ServerError::Config(format!(
                "refusing to purge project '{slug}': re-type the slug to confirm.\n\
                 this PERMANENTLY destroys {} including its hash chain (unrollbackable).\n\
                 run: project delete {slug} --purge --confirm {slug}",
                dir.display()
            )));
        }

        let lock = slug_lock::lock_for_purge(&dir, slug)?;
        let tables = slug_tokens::find_active(&self.base_dir, &self.config_data_dir, slug)?;
        let removed = config_write::remove_project_stanza(&self.config_data_dir, slug)?;
        let note = if removed {
            "\nits [[projects]] stanza is already removed from config.toml"
        } else {
            ""
        };
        let revoked = slug_tokens::revoke_all(&tables, slug, &mut |token| {
            println!("{}", revoked_line(token, slug));
        })
        .map_err(|e| match e {
            ServerError::Config(msg) => ServerError::Config(format!("{msg}{note}")),
            other => other,
        })?;

        if lock.is_none() {
            if !removed && revoked.is_empty() {
                // Loud, so the operator is not misled into thinking a chain was destroyed.
                return Err(ServerError::Config(format!(
                    "project '{slug}' has no on-disk data to purge at {}",
                    dir.display()
                )));
            }
            println!(
                "project '{slug}' has no on-disk data; its leftover config stanza and \
                 client tokens are now removed"
            );
        } else {
            std::fs::remove_dir_all(&dir).map_err(|e| {
                ServerError::Config(format!(
                    "failed to purge project '{slug}' at {}: {e}\n\
                     any client tokens are revoked, but some or all of its data remains; \
                     fix the error and run the purge again{note}",
                    dir.display()
                ))
            })?;
            println!("purged project '{slug}' — data dir and hash chain permanently destroyed");
        }
        self.warn_if_still_declared(slug);
        Ok(())
    }

    /// Never fails the command: the change is already made.
    fn warn_if_still_declared(&self, slug: &ProjectSlug) {
        if let Some(warning) = self.still_declared_warning(slug) {
            eprintln!("{warning}");
        }
    }

    pub(super) fn still_declared_warning(&self, slug: &ProjectSlug) -> Option<String> {
        // `base_dir` is `{HOME}/.unimatrix`.
        let home = self.base_dir.parent().unwrap_or(&self.base_dir);
        config_write::still_declared_warning(home, &self.config_data_dir, slug)
    }
}

/// Label only, never the hash. Names the other projects a multi-slug token loses.
pub(super) fn revoked_line(token: &EntryView, slug: &ProjectSlug) -> String {
    let others: Vec<&str> = token
        .allowed_slugs
        .iter()
        .filter(|s| *s != slug)
        .map(ProjectSlug::as_str)
        .collect();
    if others.is_empty() {
        format!("revoked client token '{}'", token.label)
    } else {
        format!(
            "revoked client token '{}' (it also loses access to: {})",
            token.label,
            others.join(", ")
        )
    }
}
