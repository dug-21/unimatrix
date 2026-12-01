# nan-025-agent-11-c9-size-ratchet — C9 W0 size ratchet

## Files
- scripts/ci/check-rust-file-size.js (151 lines)
- scripts/ci/size-ratchet/classify.js (258), findings.js (123), git.js (65)
- scripts/ci/rust-size-baseline.json (generated on HEAD d03d3a21; 100 entries, 15 test; `--write-baseline` twice byte-identical)
- scripts/ci/test/ratchet.test.js (316)

Uncommitted per instructions. gate-lib.js (C11) consumed, not authored. justfile untouched.

## Tests
`node --test scripts/ci/test/ratchet.test.js`: 35 pass, 0 fail. Covers test-plan classifier, T1 warn/enforce/error, feature-gate (incl. AC-11b split: exit 1 without approved_raises, 0 with), baseline determinism, tighten.

Local on HEAD:
- `--mode warn`: WARN, exit 0. 2 findings: `test-module-name` for `crates/unimatrix-server/src/model_guard.rs` and `uds/parity_corpus_gen.rs` (cfg(test) targets without a test name).
- `--feature-gate auto --mode enforce` (SR-2): **FAIL exit 1** — `crates/unimatrix-store/src/cycle_review_index.rs prod 2574 > 500 (grew from 2568)`. The Wave 1 lint remediation (commit d03d3a21) added 6 lines to this file.

## SR-2 resolution
I added `approved_raises` {path: crates/unimatrix-store/src/cycle_review_index.rs, issue: 1071, lines: 2574} to the baseline, as the Delivery Leader decided. `just size-ratchet-gate` on merge-base f6901acc now gives PASS, exit 0. `graph_queries_ranked_tests.rs` is 941 lines, which is under the test limit, so it needs no entry. Regenerating the baseline gives byte-identical output, and the ratchet tests still pass 35/35.

## Issues
1. (Resolved, see above) SR-2: Gate 3b will fail until cycle_review_index.rs is back to ≤2568 lines or an approved_raises entry with a GH issue is added (D-023). Needs a Delivery Leader decision.
2. isTestNamed widened beyond the pseudocode regex. Files under a `tests/` dir, or with a `test`/`tests` word in the stem, now count as test-named. Without this, 10 false WARNs for `uds/listener/tests/*.rs`.
3. Extra classifier coverage: out-of-line mods inside inline `#[cfg(test)] mod {}` blocks resolve via the inline frame stack (Rust reference rule).

## Knowledge Stewardship
- Queried: context_briefing failed (DB pool timeout); context_search decision/nan-025 returned ADR-004/009/010/011/014; ADR-012 #6020 used via ADR-INDEX.
- Stored: entry #6027 "Rust mod-graph classifier: lex, don't regex; track inline mod frames" via context_store (pattern).
