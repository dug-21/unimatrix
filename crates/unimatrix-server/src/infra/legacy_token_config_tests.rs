//! Tests for [`super`]: env override, layer merge, boot warnings.

use super::*;
use crate::infra::config::UnimatrixConfig;

#[test]
fn override_accepts_true_1_false_0() {
    assert_eq!(
        resolve_legacy_token_override(Some("true")).unwrap(),
        Some(true)
    );
    assert_eq!(
        resolve_legacy_token_override(Some("1")).unwrap(),
        Some(true)
    );
    assert_eq!(
        resolve_legacy_token_override(Some("false")).unwrap(),
        Some(false)
    );
    assert_eq!(
        resolve_legacy_token_override(Some("0")).unwrap(),
        Some(false)
    );
}

#[test]
fn override_empty_or_unset_is_none() {
    assert_eq!(resolve_legacy_token_override(None).unwrap(), None);
    assert_eq!(resolve_legacy_token_override(Some("")).unwrap(), None);
}

#[test]
#[allow(non_snake_case)]
fn override_rejects_yes_TRUE_space_2_off() {
    for bad in ["yes", "TRUE ", "TRUE", "2", "off", " true", "False"] {
        let err = resolve_legacy_token_override(Some(bad)).expect_err(bad);
        let msg = err.to_string();
        assert!(msg.contains(LEGACY_TOKEN_ENABLED_VAR), "{msg}");
        assert!(msg.contains("true|1|false|0"), "{msg}");
        if !bad.trim().is_empty() && bad.trim() != "true" && bad.trim() != "TRUE" {
            assert!(!msg.contains(bad.trim()), "value not echoed: {msg}");
        }
    }
}

fn parse(body: &str) -> UnimatrixConfig {
    toml::from_str(body).expect("config parses")
}

#[test]
fn config_missing_key_is_off() {
    // Boot falls back to these defaults when the config fails to load.
    assert!(!UnimatrixConfig::default().http.accepts_legacy_token());
    for (body, want) in [
        ("", None),
        ("[http]\nenabled = true\ncontent_port = 9000\n", None),
        ("[http]\nlegacy_token_enabled = false\n", Some(false)),
        ("[http]\nlegacy_token_enabled = true\n", Some(true)),
    ] {
        let http = parse(body).http;
        assert_eq!(http.legacy_token_enabled, want, "{body:?}");
        assert_eq!(http.accepts_legacy_token(), want == Some(true), "{body:?}");
    }
}

/// Every combination of unset / true / false over two layers: the higher layer
/// wins whenever it is set, and other `[http]` fields survive. `UNIMATRIX_CONFIG`
/// is a further application of the same function (`load_config` step 3b).
#[test]
fn merge_matrix_higher_layer_wins_when_set() {
    let values = [None, Some(true), Some(false)];
    for low in values {
        for high in values {
            for high_env in values {
                let layer = |v| HttpConfig {
                    legacy_token_enabled: v,
                    ..HttpConfig::default()
                };
                let global = HttpConfig {
                    content_port: 9001,
                    ..layer(low)
                };
                let merged = merge_http(merge_http(global, layer(high)), layer(high_env));
                assert_eq!(
                    merged.legacy_token_enabled,
                    high_env.or(high).or(low),
                    "{low:?} < {high:?} < {high_env:?}"
                );
                assert_eq!(merged.content_port, 9001, "other global fields survive");
            }
        }
    }
}

#[test]
fn merge_keeps_section_replace_for_other_fields() {
    let global = HttpConfig {
        content_port: 9001,
        max_concurrent_sessions: 7,
        legacy_token_enabled: Some(false),
        ..HttpConfig::default()
    };
    let project = HttpConfig {
        content_port: 9002,
        ..HttpConfig::default()
    };
    let merged = merge_http(global, project);
    assert_eq!(merged.content_port, 9002);
    assert_eq!(
        merged.max_concurrent_sessions,
        HttpConfig::default().max_concurrent_sessions
    );
    assert_eq!(merged.legacy_token_enabled, Some(false));
}

fn slug(s: &str) -> ProjectSlug {
    ProjectSlug::try_from(s).expect("slug")
}

#[test]
fn boot_warning_enabled_until_unset() {
    let (a, b) = (slug("alpha"), slug("beta"));
    let w = boot_warning(true, 2, &[&a, &b]).expect("warns while enabled");
    assert!(w.contains("accepted on every project"), "{w}");
    assert!(boot_warning(true, 2, &[]).is_some());
    assert_eq!(boot_warning(true, 0, &[]), None, "nothing is routed");
    assert_eq!(boot_warning(false, 2, &[]), None);
}

#[test]
fn boot_warning_lists_only_slugs_without_active_token() {
    use crate::http::principal::TokenMode;
    let (a, b) = (slug("alpha"), slug("beta"));
    let dir = tempfile::tempdir().expect("dir");
    let table = TokenTable::open(dir.path());
    let warning = || {
        let unissued: Vec<&ProjectSlug> = [&a, &b]
            .into_iter()
            .filter(|s| !table.has_active_token(s))
            .collect();
        boot_warning(false, 2, &unissued)
    };
    let w = warning().expect("no tokens yet");
    assert!(w.contains("alpha, beta") && w.contains("client-bundle <slug>"));

    table.mint("ta", TokenMode::Admin, &a).expect("mint");
    let w = warning().expect("beta still has none");
    assert!(w.contains("beta") && !w.contains("alpha"), "{w}");

    table.mint("tb", TokenMode::Read, &b).expect("mint");
    assert_eq!(warning(), None, "clears once every slug has a token");

    table.revoke("tb", &b).expect("revoke");
    assert!(warning().expect("revoked is not active").contains("beta"));
}
