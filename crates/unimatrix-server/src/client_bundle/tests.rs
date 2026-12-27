//! Unit tests for the PRIVATE helpers in [`crate::client_bundle`] (output split,
//! route-url composition, field validators).
//!
//! Public-API tests (encode/decode/guard ordering/schema) + the C1 golden oracle
//! live in `tests/bundle_codec.rs` (integration), mirroring the FingerprintComputer
//! oracle precedent (`tests/fingerprint_parity.rs`). Split into this sibling file
//! (via `#[path]`) so `client_bundle.rs` stays under the 500-line cap (C-06).

use super::emit::render_output;
use super::*;

const TEST_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const TEST_FP: &str = "sha256:abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
const TEST_MCP_URL: &str = "https://cloud.example:8443/v1/alpha";
const TEST_OBSERVE_URL: &str = "https://cloud.example:8443/v1/alpha/observe";

const CLIENT: Issued<'static> = Issued {
    label: "laptop-alpha",
    mode: TokenMode::Admin,
    headless: false,
    project_dir: None,
};

fn alpha() -> ProjectSlug {
    ProjectSlug::try_from("alpha").unwrap()
}

// --- compose_route_urls (route grammar owner, ADR-002) ---

#[test]
fn test_compose_route_urls_uses_route_grammar() {
    let slug = ProjectSlug::try_from("alpha").unwrap();
    let (mcp, obs) = compose_route_urls("https://h", &slug);
    assert_eq!(mcp, "https://h/v1/alpha");
    assert_eq!(obs, "https://h/v1/alpha/observe");
}

#[test]
fn test_compose_route_urls_strips_trailing_slash() {
    let slug = ProjectSlug::try_from("alpha").unwrap();
    let (mcp, obs) = compose_route_urls("https://h:8443/", &slug);
    assert_eq!(mcp, "https://h:8443/v1/alpha");
    assert_eq!(obs, "https://h:8443/v1/alpha/observe");
}

// --- stdout/stderr split + token redaction (AC-11, NFR-06) ---

#[test]
fn test_client_bundle_stdout_is_opaque_blob_only() {
    let blob = encode_bundle(
        BUNDLE_VERSION,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        TEST_TOKEN,
        Some(TEST_FP),
    )
    .unwrap();
    let (stdout, _stderr) = render_output(
        &blob,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        Some(TEST_FP),
        &CLIENT,
        &alpha(),
    );
    // stdout is EXACTLY the blob — no prose, no extra lines, pipeable.
    assert_eq!(stdout, blob);
    assert!(stdout.starts_with("unimatrix-bundle:"));
    assert!(!stdout.contains('\n'), "stdout blob must be a single line");
}

#[test]
fn test_client_bundle_stderr_echoes_urls_and_fp_only() {
    let blob = encode_bundle(
        BUNDLE_VERSION,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        TEST_TOKEN,
        Some(TEST_FP),
    )
    .unwrap();
    let (_stdout, stderr) = render_output(
        &blob,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        Some(TEST_FP),
        &CLIENT,
        &alpha(),
    );
    assert!(stderr.contains(TEST_MCP_URL), "stderr must echo mcp-url");
    assert!(
        stderr.contains(TEST_OBSERVE_URL),
        "stderr must echo observe-url"
    );
    assert!(
        stderr.contains(TEST_FP),
        "stderr must echo cert fingerprint"
    );
}

#[test]
fn test_client_bundle_token_absent_from_stdout_and_stderr() {
    // LOAD-BEARING (ADR-008): the token hex must appear in NEITHER stdout NOR
    // stderr — it lives ONLY inside the base64url blob payload on stdout.
    let blob = encode_bundle(
        BUNDLE_VERSION,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        TEST_TOKEN,
        Some(TEST_FP),
    )
    .unwrap();
    let (stdout, stderr) = render_output(
        &blob,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        Some(TEST_FP),
        &CLIENT,
        &alpha(),
    );
    assert!(
        !stdout.contains(TEST_TOKEN),
        "token must not be plaintext in stdout"
    );
    assert!(
        !stderr.contains(TEST_TOKEN),
        "token must not appear in stderr"
    );
    // But it IS recoverable from inside the encoded blob (sanity check).
    let decoded = decode_bundle(&stdout).unwrap();
    assert_eq!(decoded.token, TEST_TOKEN);
}

#[test]
fn test_revoke_command_repeats_project_dir() {
    let cmd = |d: &'static str| {
        Issued {
            project_dir: Some(Path::new(d)),
            ..CLIENT
        }
        .revoke_command(&alpha())
    };
    assert_eq!(
        cmd("/data"),
        "unimatrix --project-dir /data client-bundle alpha --revoke laptop-alpha"
    );
    assert!(cmd("/my data/x").contains("--project-dir '/my data/x' client-bundle"));
}

#[test]
fn test_client_bundle_edit_me_placeholder_visible_on_stderr() {
    let mcp = "https://<EDIT-ME>:8443/v1/alpha";
    let obs = "https://<EDIT-ME>:8443/v1/alpha/observe";
    let blob = encode_bundle(BUNDLE_VERSION, mcp, obs, TEST_TOKEN, Some(TEST_FP)).unwrap();
    let (_stdout, stderr) = render_output(&blob, mcp, obs, Some(TEST_FP), &CLIENT, &alpha());
    assert!(
        stderr.contains("<EDIT-ME>"),
        "placeholder must be visible on stderr"
    );
    assert!(
        stderr.contains("WARNING"),
        "placeholder must carry a warning"
    );
    let warning = stderr.lines().find(|l| l.contains("WARNING")).unwrap();
    assert!(
        warning.contains("unimatrix client-bundle alpha --revoke laptop-alpha"),
        "the warning says how to revoke the issued token: {warning}"
    );
}

#[test]
fn test_run_client_bundle_rejects_invalid_slug() {
    // Invalid slug → loud Config error; no blob emitted (ADR-001/004).
    let args = ClientBundleArgs {
        slug: "badslug!".to_string(),
        headless: false,
        mode: None,
        label: None,
        trust: None,
        list: false,
        revoke: None,
    };
    let err = run_client_bundle(None, args).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("slug"),
        "error must name the slug problem: {msg}"
    );
    // The error path returns BEFORE any data-dir / token / cert read.
}

/// The errors are built, not provoked: root bypasses permission bits (#1112).
#[test]
fn test_require_directory_permission_error_is_not_reported_as_missing() {
    use std::io::{Error, ErrorKind};
    let dir = Path::new("/srv/.unimatrix/0123456789abcdef");
    let message = |stat| require_directory(dir, stat).unwrap_err().to_string();

    let denied = message(Err(Error::from(ErrorKind::PermissionDenied)));
    assert!(denied.contains("cannot access the data directory"));
    assert!(denied.contains(&dir.display().to_string()), "{denied}");
    assert!(denied.contains("permission denied"), "{denied}");
    assert!(!denied.contains("no data directory") && !denied.contains("to create it"));

    for missing in [Err(Error::from(ErrorKind::NotFound)), Ok(false)] {
        let msg = message(missing);
        assert!(msg.contains("no data directory at"), "{msg}");
    }
    assert!(require_directory(dir, Ok(true)).is_ok());
}

// --- field validators (is_token / is_fingerprint) ---

#[test]
fn test_is_token_and_is_fingerprint() {
    assert!(is_token(TEST_TOKEN));
    assert!(!is_token(&"A".repeat(64)), "uppercase is not lowercase-hex");
    assert!(!is_token(&"a".repeat(63)), "wrong length rejects");
    assert!(is_fingerprint(TEST_FP));
    assert!(!is_fingerprint("md5:abc"), "wrong algo prefix rejects");
    assert!(!is_fingerprint(TEST_TOKEN), "missing prefix rejects");
}

// --- vnc-050 C7: nullable fp + headless echo ---

#[test]
fn test_render_output_ca_trust_and_minted_echo() {
    let blob = encode_bundle(
        BUNDLE_VERSION,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        TEST_TOKEN,
        None,
    )
    .unwrap();
    let (stdout, stderr) = render_output(
        &blob,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        None,
        &Issued {
            label: "ci-bot",
            mode: TokenMode::Read,
            headless: true,
            project_dir: None,
        },
        &alpha(),
    );
    assert_eq!(stdout, blob);
    assert!(stderr.contains("trust       : ca"), "{stderr}");
    assert!(!stderr.contains("cert-fp"), "{stderr}");
    assert!(stderr.contains("label       : ci-bot"));
    assert!(stderr.contains("mode        : read"));
    assert!(stderr.contains("slug        : alpha"));
    assert!(stderr.contains("shown once"));
    assert!(!stderr.contains(TEST_TOKEN));
    assert_eq!(decode_bundle(&stdout).unwrap().fp, None);
}

#[test]
fn test_encode_bundle_fp_none_serializes_null_key_present() {
    let blob = encode_bundle(
        BUNDLE_VERSION,
        TEST_MCP_URL,
        TEST_OBSERVE_URL,
        TEST_TOKEN,
        None,
    )
    .unwrap();
    let body = blob.strip_prefix(BUNDLE_SCHEME).unwrap();
    let json = String::from_utf8(URL_SAFE_NO_PAD.decode(body).unwrap()).unwrap();
    assert!(json.ends_with(",\"fp\":null}"), "{json}");
}
