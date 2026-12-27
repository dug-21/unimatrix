---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
---

# Rust Workspace


## Build Commands

```bash
# Build: first error + summary (truncate to prevent context bloat)
cargo build --workspace 2>&1 | grep -A5 "^error" | head -20
cargo build --workspace 2>&1 | tail -3

# CI commands (the only CI method; same recipes as T1). Each prints a final `T1-GATE <gate> <result>` line.
just rust-fmt        # formatting
just rust-clippy     # clippy, -D warnings, pinned 1.89.0
just rust-test       # nextest + quarantine + doctests; hardened timeout/setsid inside (scripts/ci/rust-test.sh)
just deny            # cargo-deny advisories/bans/licenses (warn-only)
just ci-pr           # whole Linux subset; prints the gate table + NOT RUN LOCALLY list

# Full-workspace LINK smoke (#878 regression guard) — run for any Rust change / pre-PR gate.
# Links every workspace test binary (--no-run) at the configured `jobs` cap; NO test run.
# Exit 0 = link holds; 1 = link failed (an OOM signature = the #878 link-step OOM is BACK —
# do NOT salvage with `--lib` or `-j1`; re-derive [profile.dev] debug + .cargo jobs cap);
# 3 = self-skipped (no cargo). `--lib` salvage skips integration links and masked #878 thrice.
bash product/test/infra-002/check-workspace-link-smoke.sh
```

## Build-memory guardrails (#878)

The workspace test build OOM-killed `ld` at the LINK step: cumulative N-parallel-link RSS
summed past the memory ceiling (swap exhausted). Two config-only levers keep it off the wall
(release profile UNTOUCHED — the shipped `--release` binary is unchanged):

- Root `Cargo.toml` `[profile.dev]`: `debug = "line-tables-only"` (keeps file:line panic
  backtraces, drops variable DWARF) + `split-debuginfo = "unpacked"` (keeps DWARF out of the
  linker's relocation path). Set on `dev`, not `test` — `cargo test` builds deps under `dev`.
- `.cargo/config.toml` `[build] jobs`: an empirically-derived cap bounding concurrent-link
  RSS. Default `-j nproc` still OOMs post-profile (measured); the cap is what delivers safety.

Do NOT restore `debug = 2` on dev, remove `split-debuginfo`, or raise `jobs` toward `nproc`
without re-measuring peak `ld` RSS. The link smoke above trips if any of these regress.

## Hardened workspace test run

`just rust-test` (`scripts/ci/rust-test.sh`) is the single source of the hardened invocation
(own session via `setsid -w`, hard `timeout`, file not pipe, rc captured). Never run the workspace
test suite as a bare pipe or in the background. Quarantine flaky tests via `scripts/ci/quarantine.json`
(schema in `scripts/ci/quarantine.js` header; issue link mandatory).

Why each piece of the hardened workspace run exists (`just rust-test` implements it; do NOT rewrite it as a pipeline):

- **`setsid -w`** runs `cargo` (and its `rustc`/test-binary descendants) in a NEW session
  and process group. If the Bash tool call is interrupted/timed-out, the harness can
  signal the whole group instead of orphaning the cargo subtree to PID 1 (root cause
  of #122 — orphans hold `target/.cargo-lock` and test `.db` handles, hanging later runs).
  The **`-w` flag is mandatory**: bare `setsid` forks and returns the *fork's* status
  (always 0), so `rc=$?` would capture 0 even when `cargo test` FAILS or is killed at the
  ceiling — a silent false-green that INVERTS the gate-integrity guarantee #122 exists to
  protect (GH#709). `-w` makes `setsid` wait for the child and propagate its real exit code.
- **`timeout` + named constant** `CARGO_TEST_TIMEOUT_SECS` (default **600s**, NOT a bare
  magic number) imposes a hard ceiling and kills the entire child tree on expiry. 600s
  fits a cold full-workspace build+test; integration-heavy crates may approach it on a
  cold cache. Tune in ONE place via the env var.
- **`log="$(mktemp -t uni-test.XXXXXX.log)"` + `> "$log" 2>&1`** writes to a private temp
  file, NOT a live pipe. A pipe makes `cargo` the upstream writer of a pipeline the harness
  cannot kill as a unit; a file removes that orphan-writer problem while preserving output
  truncation. `mktemp` creates the file atomically (`O_EXCL`) with a 0600, unpredictable
  name. The earlier predictable form `> /tmp/uni-test.$$.log` (DON'T use it) used the shell
  PID `$$`, which a local attacker or stale file can pre-plant as a symlink at the
  guessable path so `>` clobbers the symlink target — `mktemp` removes that TOCTOU surface.
- **EXIT-CODE GUARD (load-bearing — gate integrity):** the capture+report is a SINGLE
  NON-PIPELINED statement. `rc=$?` captures the status of `cargo test` (via `timeout`),
  NOT `tail`. NEVER rewrite this as a pipeline into `tail` and NEVER background it (`&`) — either
  makes `$rc` the wrong process's status and gates read FALSE-GREEN. `tail` runs AFTER
  `rc` is captured, so it cannot clobber the result; `exit $rc` propagates the real status.
- **`rm -f "$log"`** cleans the temp log on every success/failure path before `exit`. An
  interrupted run may leave at most one `mktemp`-named file (acceptable); files do not
  accumulate per successful run.

### rc=124 means KILLED at the ceiling — not a test failure

`timeout` returns exit code **124** when it kills the run at `CARGO_TEST_TIMEOUT_SECS`.
Treat **124 as "the run was killed for hanging" (investigate the hang)** — it is FAIL,
but it is NOT an ordinary parseable red suite and MUST NOT be auto-retried as if a test
flaked. On 124: investigate the hang (likely an orphan/lock from a prior run), then
re-run per-crate (`cargo test -p {crate} --lib`) rather than blindly retrying `--workspace`.

### Routine vs pre-PR — default to per-crate

For **routine / iterative** validation while developing, default to a **per-crate** run:

```bash
cargo test -p {crate} --lib
```

It is faster and avoids the cross-crate `target/.cargo-lock` contention and shared-state
parallelism that the full-workspace run triggers (the very condition under which the
known flake class surfaces). Run `just rust-test` (the hardened workspace run)
**only for pre-PR / gate runs**, where full cross-crate integration coverage is required.
This is guidance on *when* to run the workspace suite; the hardened invocation itself lives
only in `just rust-test` and the regression scanner `product/test/infra-002/check-cargo-test-convention.sh`.

## Naming Conventions

| Element | Convention | Example |
|---------|------------|---------|
| Modules | snake_case | `http_polling_source.rs` |
| Structs | PascalCase | `HttpPollingSource` |
| Functions | snake_case | `fetch_data()` |
| Constants | SCREAMING_SNAKE | `DEFAULT_TIMEOUT` |
| Traits | PascalCase | `ResponseParser` |

## Code Quality

- `just rust-fmt` / `just rust-clippy` before commit
- Error handling uses the project error type with `.map_err()` context
- Logging uses `tracing` macros (info!, error!, debug!)
- No `.unwrap()` in non-test code
- No hardcoded secrets (use env vars)
- **Modular files** — You must check modularity requirements: `context_get({"id": 6020, "format": "markdown"})`. Focused, single-responsibility files over monolithic ones.

## Dependencies

- Minimal dependency footprint — prefer std where possible
- `just deny` must report no new advisories before merge (warn-only in T1; review WARNs)
- Pin major versions for security-sensitive crates (serde, bincode, redb)
- No `unsafe` in dependencies without explicit review and ADR justification
Canary: cargo clippy --workspace
