# nan-031-agent-17-rate-guard

Unimatrix entries consulted: #6115

## Changed
`crates/unimatrix-server/tests/pipeline_seed_rate.rs` only (490 lines). Not committed.

- `every_rate_check_is_selected_by_the_printing_override` (P): finds `check_loss_rate(` anywhere in the code, ignoring comments and strings.
- `every_rebuilt_fixture_has_a_rate_check` (R), new: every point set passed to `build_reachable` with anything but `SINGLE_BUILD`, in any `tests/*.rs` that uses `pipeline_common`, must be passed to `check_loss_rate`.
- `call_scan_finds_calls_anywhere_but_not_in_comments_or_strings`, new: selftest of the scan.

A separate test is needed because P compares callers with listed tests; both lose a wholly deleted test.

## Mutations (each reverted; file compared equal afterwards)

| Mutation | Failing test |
|---|---|
| Control: scratch copy of `nextest.toml`, unchanged | none (passes) |
| Call deleted | P, R |
| Call deleted and test renamed | R |
| Call commented with `//`; inside `/* */` on its own line | P, R |
| Whole test deleted, each of the three fixtures | R |
| Whole test commented out | R |
| Check runs on another fixture's points | R |
| 2-point fixture made rebuildable | R |
| New wrongly named check: one-line function; call mid-line; call at line start | P |
| Test renamed | P |
| Override prefix, binary, `success-output` changed | P |

The override mutations used scratch copies; `scripts/ci/nextest.toml` was not touched. Their first run was invalid (the control failed: the cases shared one scratch file) and was repeated.

## Tests
`cargo test -p unimatrix-server --test pipeline_seed_rate`: 13 passed, 0 failed. `rust-fmt`, `rust-clippy`, `size-ratchet-gate`: PASS. Full `rust-test` not run.

## Limits (source scan)
Not detected: a rate test marked `#[ignore]`; a call that compiles but never runs (`if false`, early return); a fixture that calls `reach_loop` directly or reaches `build_reachable` through an alias.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADR #6115 read; no entry covered this gap
- Stored: entry #6118 "A 'every check is listed' guard passes when the whole check is deleted; derive the required set from the code that needs the check" via context_store
