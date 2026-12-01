# nan-025-agent-12-c10-cargo-deny report

## Files created
- scripts/ci/deny.toml
- scripts/ci/deny.sh
- scripts/ci/deny-classify.js
- scripts/ci/test/deny.test.js

No justfile / Cargo.toml / Cargo.lock edits. Not committed (per instructions).

## Tests
`node --test scripts/ci/test/deny.test.js`: 13 pass / 0 fail (D-1..D-10 plus escape/cap, all-warn, promoted-deny). deny.sh tested end-to-end with a fake `cargo` on PATH.

## Real run (`just deny`, cargo-deny 0.21.0 prebuilt musl binary installed to /usr/local/cargo/bin)
```
T1-GATE deny-advisories WARN findings=24   (20 errors: vulnerabilities/unmaintained/unsound; 4 yanked warnings)
T1-GATE deny-bans PASS findings=0
T1-GATE deny-licenses WARN findings=6
T1-GATE deny WARN advisories=WARN bans=PASS licenses=WARN
exit 0
```

## Deviations / issues
1. Pseudocode put `--config` after `check`; in 0.21 it is a global flag (`cargo deny --format json --log-level warn --config scripts/ci/deny.toml check <c>`). Placed accordingly.
2. Tool errors arrive as `type:"log", level:"ERROR"` lines (config parse, DB fetch), config key errors also as diagnostic codes `unexpected-keys`/`custom`; classifier treats both as ERROR. Verified against real failing runs.
3. licenses WARN = unimatrix-engine and unimatrix-server have no `license` field in their manifests (not `publish = false`, so `private.ignore` does not cover them). Left as real findings; fixing needs a Cargo.toml edit (out of scope). Follow-up: add `license` or `publish = false`.
4. Advisories include real vulnerabilities (h2, rustls, libsqlite3-sys, url, crossbeam...) — dependency track, not nan-025.
5. Annotations capped at 50 per check (+ one overflow line).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADR-013 #5994, ADR-010 #6015; no prior cargo-deny patterns.
- Stored: entry #6025 "cargo-deny 0.21 JSON output and CLI traps for CI classification" (pattern).

Unimatrix entries consulted: #5994, #6015
