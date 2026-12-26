# Security Review: bugfix-1083-security-reviewer-2

**Risk level: low. No blocking findings.** Scope: `client_type_from`, `warn_on_client_name` and their unit tests in `crates/unimatrix-server/src/mcp/client_type.rs`, at local commit `0eb26bfd`, which was not yet pushed when I reviewed it. The rest of the PR was not reviewed.

The change addresses finding 3 of the earlier security review (control characters stored as sent). `char::is_control` covers C0, DEL and C1, so ESC and the single-byte CSI (U+009B) are both removed. Stripping happens before the 256-char cap, so padding with control characters cannot push out the visible name. Warnings log counts only, never the name.

### Findings (all non-blocking)

**1. Invisible and text-reordering Unicode characters are still recorded** (low)
- Location: `client_type.rs:21`.
- `is_control` matches only category Cc. Bidi overrides (U+202A-202E, U+2066-2069), zero-width characters (U+200B-200D, U+FEFF) and line separators (U+2028, U+2029) pass through. A client could declare a name that displays like another client's, or one made only of zero-width characters, which looks blank but is recorded as non-empty with no warning.
- Impact is limited: the name is self-declared, so a client can already copy another name exactly, and nothing authorizes on it.
- Recommendation: no change needed here. ADR #6239 specifies `char::is_control`, so a wider filter needs an ADR correction. Decide before any audit viewer ships.

**2. `warn_on_client_name` has no direct test** (low)
- Location: `client_type.rs:29`.
- The new tests cover `client_type_from` only. The function repeats the strip and cap rules separately, so the two could drift and log a wrong or missing warning. Recorded data would not be affected.
- Recommendation: optional; assert the warning for the stripped, all-control and over-long cases.

**3. A name made mostly of control characters is rescanned in full on every tool call** (informational)
- Location: `client_type.rs:17-23`.
- Before this commit the read stopped after 256 characters. Now it continues until 256 non-control characters are found. On HTTP the length is bounded by the request body limit (1 MiB by default), and the caller needs a valid session. The output stays capped at 256 characters. I did not measure the cost.
- Recommendation: none.

### OWASP checks
| Check | Result |
|---|---|
| Input validation | Stricter than before; the length cap is kept |
| Injection | Control characters removed; log output has counts only |
| Error handling | No panic path; `count - stripped` cannot underflow |
| Access control | Not involved; the value is attribution only |
| Deserialization, dependencies, secrets | Nothing new in scope |

### Blast radius and regression risk
- Worst case: a wrong or blank client name on audit rows for that session. The log is append-only, so those rows could not be corrected.
- Names without control characters are recorded exactly as before. A name made only of control characters is now recorded blank, as decided in D-010.

### Verification
Ran `cargo test -p unimatrix-server --lib client_type`: 14 passed, 0 failed. I did not run the full suite.

## PR Comments
- Posted 1 review comment on PR #1141
- Blocking findings: no

## Knowledge Stewardship
- Stored: nothing novel to store -- findings are specific to this function

Unimatrix entries consulted: #6196, #6239, #6240 (read in full); #3103, #3105, #6189, #6200 (index only)
