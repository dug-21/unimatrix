//! `http.legacy_token_enabled`: layer merge, env override and boot warnings
//! (vnc-050 C5; #1088). The host token is refused unless this is `true`.
//!
//! `UNIMATRIX_LEGACY_TOKEN_ENABLED` is applied after the config-file merge
//! (`load_config` step 3d). Accepted values are exact and case-sensitive:
//! `true|1|false|0`; empty or unset means no override. Anything else is a boot
//! error — deliberately stricter than `UNIMATRIX_HTTP_ENABLED` (no trimming,
//! no lowercasing) so a typo cannot silently change whether the token works.

use std::path::Path;

use super::config::{ConfigError, HttpConfig};
use crate::http::ProjectSlug;
use crate::http::token_table::TokenTable;

/// Env var that overrides `http.legacy_token_enabled`.
pub const LEGACY_TOKEN_ENABLED_VAR: &str = "UNIMATRIX_LEGACY_TOKEN_ENABLED";

/// Pure parser for the override value; testable without `set_var`.
/// Non-UTF-8 values are mapped to `None` by the caller (`env::var(..).ok()`).
pub fn resolve_legacy_token_override(v: Option<&str>) -> Result<Option<bool>, ConfigError> {
    match v {
        None | Some("") => Ok(None),
        Some("true") | Some("1") => Ok(Some(true)),
        Some("false") | Some("0") => Ok(Some(false)),
        Some(_) => Err(ConfigError::InvalidLegacyTokenOverride {
            var: LEGACY_TOKEN_ENABLED_VAR,
        }),
    }
}

/// Apply the env override to an already-resolved config. Used by the boot
/// fallback path so a config-load failure can never bypass the override.
pub fn apply_legacy_token_env(
    config: &mut super::config::UnimatrixConfig,
) -> Result<(), ConfigError> {
    let raw = std::env::var(LEGACY_TOKEN_ENABLED_VAR).ok();
    if let Some(v) = resolve_legacy_token_override(raw.as_deref())? {
        config.http.legacy_token_enabled = Some(v);
    }
    Ok(())
}

impl HttpConfig {
    /// Whether the host token is accepted. Unset = no (#1088).
    pub fn accepts_legacy_token(&self) -> bool {
        self.legacy_token_enabled.unwrap_or(false)
    }
}

/// Merge the `[http]` section of two config layers. `project` replaces the whole
/// section when it differs from the defaults (vnc-021), except for
/// `legacy_token_enabled`, which merges on its own: a layer that sets it always
/// beats the layer below, and setting only it leaves the other fields alone.
pub(super) fn merge_http(mut global: HttpConfig, mut project: HttpConfig) -> HttpConfig {
    let below = global.legacy_token_enabled.take();
    let legacy = project.legacy_token_enabled.take().or(below);
    let mut merged = if project != HttpConfig::default() {
        project
    } else {
        global
    };
    merged.legacy_token_enabled = legacy;
    merged
}

/// Boot warning about client credentials, gone once its cause is fixed. `unissued`
/// lists routed slugs with no active scoped token. No text contains a token.
fn boot_warning(enabled: bool, routed: usize, unissued: &[&ProjectSlug]) -> Option<String> {
    if enabled && routed > 0 {
        return Some(
            "host token enabled (legacy_token_enabled = true): it is accepted on every project. \
             Unset it when the remaining clients have been re-attached"
                .to_string(),
        );
    }
    if enabled || unissued.is_empty() {
        return None;
    }
    let slugs: Vec<&str> = unissued.iter().map(|s| s.as_str()).collect();
    Some(format!(
        "no client can connect to: {}. No active token exists for them and the host token is not \
         accepted. Run `unimatrix client-bundle <slug>` for each",
        slugs.join(", ")
    ))
}

/// Log the boot warning that applies, if any.
pub fn log_boot_warnings(data_dir: &Path, http: &HttpConfig, routed: &[ProjectSlug]) {
    let table = TokenTable::open(data_dir);
    let unissued: Vec<&ProjectSlug> = routed
        .iter()
        .filter(|s| !table.has_active_token(s))
        .collect();
    if let Some(w) = boot_warning(http.accepts_legacy_token(), routed.len(), &unissued) {
        tracing::warn!("{w}");
    }
}

#[cfg(test)]
#[path = "legacy_token_config_tests.rs"]
mod tests;
