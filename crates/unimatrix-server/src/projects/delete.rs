//! `project delete`: de-register (default) or `--purge` (vnc-034 D4, #1089).

use super::{ProjectRegistry, per_slug_data_dir, slug_tokens};
use crate::error::ServerError;
use crate::http::ProjectSlug;
use crate::http::token_table::EntryView;

impl ProjectRegistry {
    /// De-register (default) or purge (`--purge --confirm <slug>`) a project (D4).
    ///
    /// Purge revokes before it destroys: every failure up to the destroy leaves the
    /// data intact, and purge can always be run again (#1089).
    pub(super) fn delete(
        &self,
        raw_slug: &str,
        purge: bool,
        confirm: Option<&str>,
    ) -> Result<(), ServerError> {
        // Parse edge again (R-03) — validate before any path join. Charset only
        // (reserved slugs were never registrable, so no data dir exists for them;
        // a reserved name here is simply an invalid target).
        let slug = ProjectSlug::try_from(raw_slug).map_err(|_| {
            ServerError::Config(format!(
                "invalid project slug '{raw_slug}': must match \
                 ^[a-z0-9][a-z0-9-]{{0,62}}$"
            ))
        })?;
        let dir = per_slug_data_dir(&self.base_dir, &slug);

        if !purge {
            // D4 DEFAULT: DE-REGISTER ONLY — non-destructive. PRESERVE the on-disk
            // data dir (DB, vector, HASH CHAIN, analytics). Drop routing intent
            // only; the surviving data dir is what makes register's State-B
            // re-attach possible. No --confirm needed: nothing destructive happens.
            if !dir.exists() {
                return Err(ServerError::Config(format!(
                    "project '{slug}' has no on-disk data at {} — nothing to de-register",
                    dir.display()
                )));
            }
            println!(
                "de-registered project '{slug}' (data preserved at {})",
                dir.display()
            );
            eprintln!(
                "remove the matching [[projects]] stanza from config.toml and restart;\n\
                 data is retained — `project register {slug}` re-attaches it,\n\
                 `project delete {slug} --purge --confirm {slug}` destroys it permanently"
            );
            return Ok(());
        }

        // D4 --purge: DESTROY the on-disk store + hash chain. LOUD. The ONE
        // operation that destroys integrity (drops the unrollbackable chain).
        // Require the operator to RE-TYPE the slug via --confirm <slug>; a bare
        // --purge is NOT enough, and the value must EQUAL the slug exactly.
        if confirm != Some(slug.as_str()) {
            return Err(ServerError::Config(format!(
                "refusing to purge project '{slug}': re-type the slug to confirm.\n\
                 this PERMANENTLY destroys {} including its hash chain (unrollbackable).\n\
                 run: project delete {slug} --purge --confirm {slug}",
                dir.display()
            )));
        }

        let tables = slug_tokens::find_active(&self.base_dir, &self.config_data_dir, &slug)?;
        let revoked = slug_tokens::revoke_all(&tables, &slug)?;
        for token in &revoked {
            println!("{}", revoked_line(token, &slug));
        }

        if !dir.exists() {
            if !revoked.is_empty() {
                println!("project '{slug}' has no on-disk data; its client tokens are now revoked");
                return Ok(());
            }
            // Nothing to purge — loud no-op error so the operator is not
            // misled into thinking a chain was destroyed.
            return Err(ServerError::Config(format!(
                "project '{slug}' has no on-disk data to purge at {}",
                dir.display()
            )));
        }

        std::fs::remove_dir_all(&dir).map_err(|e| {
            ServerError::Config(format!(
                "failed to purge project '{slug}' at {}: {e}\n\
                 any client tokens are revoked, but some or all of its data remains; \
                 fix the error and run the purge again",
                dir.display()
            ))
        })?;
        println!("purged project '{slug}' — data dir and hash chain permanently destroyed");
        eprintln!("remove the matching [[projects]] stanza from config.toml and restart");
        Ok(())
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
