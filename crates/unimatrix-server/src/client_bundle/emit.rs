//! Bundle output for `client-bundle` (ADR-008 vnc-038): stdout is the opaque
//! blob only; stderr is a token-free echo.

use std::io::Write as _;
use std::path::Path;

use super::{BUNDLE_VERSION, compose_route_urls, encode_bundle};
use crate::error::ServerError;
use crate::http::ProjectSlug;
use crate::http::principal::TokenMode;
use crate::http::public_url::{Env, derive_public_url};

/// The token a bundle carries, as echoed on stderr. Never holds the secret.
#[derive(Debug, Clone, Copy)]
pub(super) struct Issued<'a> {
    pub(super) label: &'a str,
    pub(super) mode: TokenMode,
    /// `--headless` (UNIMATRIX_BUNDLE) rather than the default `init --bundle`.
    pub(super) headless: bool,
    /// The `--project-dir` the command ran with, repeated in the revoke command.
    pub(super) project_dir: Option<&'a Path>,
}

impl Issued<'_> {
    /// The command that revokes this token, ready to paste.
    pub(super) fn revoke_command(&self, slug: &ProjectSlug) -> String {
        let dir = self
            .project_dir
            .map(|d| format!(" --project-dir {}", shell_quote(&d.display().to_string())))
            .unwrap_or_default();
        format!(
            "unimatrix{dir} client-bundle {slug} --revoke {}",
            self.label
        )
    }
}

fn shell_quote(s: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+=:@%,".contains(c);
    if !s.is_empty() && s.chars().all(plain) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// Compose URLs, encode, and emit one bundle.
pub(super) fn emit_for(
    slug: &ProjectSlug,
    token_hex: &str,
    fp: Option<&str>,
    issued: &Issued<'_>,
) -> Result<(), ServerError> {
    let public_base = derive_public_url(&Env::from_process()).base_url;
    let (mcp_url, observe_url) = compose_route_urls(&public_base, slug);
    let blob = encode_bundle(BUNDLE_VERSION, &mcp_url, &observe_url, token_hex, fp)?;
    let (stdout_line, stderr_block) =
        render_output(&blob, &mcp_url, &observe_url, fp, issued, slug);
    // stdout: the opaque blob, nothing else (pipeable). The token is inside it only.
    // Not `println!`: it panics on a closed pipe, and the caller must still say how
    // to revoke the token (#1112).
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{stdout_line}")
        .and_then(|()| stdout.flush())
        .map_err(|e| ServerError::Config(format!("cannot write to stdout: {e}")))?;
    // stderr: human echo. Token never printed. The bundle is already delivered, so a
    // failed echo is no error.
    let _ = std::io::stderr().write_all(stderr_block.as_bytes());
    Ok(())
}

/// Build the exact `(stdout, stderr)` text the subcommand emits — the testable
/// core of the ADR-008 / NFR-06 output contract.
///
/// - stdout is EXACTLY the opaque blob (one line, no prose, pipeable).
/// - stderr is the URL, trust and token-metadata echo; the token is never placed
///   in it. Each stderr line ends in `\n`.
pub(super) fn render_output(
    blob: &str,
    mcp_url: &str,
    observe_url: &str,
    fp: Option<&str>,
    issued: &Issued<'_>,
    slug: &ProjectSlug,
) -> (String, String) {
    let mut stderr = String::new();
    stderr.push_str(if issued.headless {
        "unimatrix headless bundle (set as UNIMATRIX_BUNDLE; shown once — store it now)\n"
    } else {
        "unimatrix connection bundle (paste into: unimatrix init --bundle <bundle>)\n"
    });
    stderr.push_str(&format!("  mcp-url     : {mcp_url}\n"));
    stderr.push_str(&format!("  observe-url : {observe_url}\n"));
    match fp {
        Some(fp) => stderr.push_str(&format!("  cert-fp     : {fp}\n")),
        None => {
            stderr.push_str("  trust       : ca (no pin; server cert must chain to a trusted CA)\n")
        }
    }
    let revoke = issued.revoke_command(slug);
    stderr.push_str(&format!("  label       : {}\n", issued.label));
    stderr.push_str(&format!("  mode        : {}\n", issued.mode.as_wire()));
    stderr.push_str(&format!("  slug        : {slug}\n"));
    stderr.push_str(&format!("  revoke      : {revoke}\n"));
    if mcp_url.contains("<EDIT-ME>") {
        stderr.push_str(&format!(
            "  WARNING     : UNIMATRIX_PUBLIC_URL is unset — the URLs carry a placeholder. \
             Set it and re-run before distributing this bundle. A token was issued for this \
             bundle; revoke it with: {revoke}\n"
        ));
    }
    (blob.to_string(), stderr)
}
