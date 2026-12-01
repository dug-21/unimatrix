# C9 W0 size ratchet + Gate 3b `size-ratchet-gate` — Test Plan

ADR-012 #6020, D-018, D-023, D-028. Risks: R-15, R-32. ACs: AC-11, AC-11b. UOs: UO-02, UO-09.

## SELFTEST — `scripts/ci/test/ratchet.test.js` (fixture repos in tmp)

### Classifier (R-15 s1)
| Case | Expect kind |
|---|---|
| file under `crates/x/tests/`, `benches/`, `examples/` | test |
| `#[cfg(test)] mod foo;` -> `foo.rs` | test |
| `#[cfg(all(test, feature = "x"))] mod m;` | test |
| `#[cfg(any(test, fuzzing))] mod m;` | test |
| attribute between `#[cfg(test)]` and `mod m;` | test |
| `#[cfg(test)] #[path = "t/x.rs"] mod m;` from `foo.rs` parent and from `foo/mod.rs` parent | test, resolved to correct path in each |
| transitive: test module declares `mod inner;` | inner = test |
| `mod m;` inside `macro_rules!` | prod (documented) |
| `tests_helpers.rs` with no cfg(test) decl | prod (names not used) |

### T1 warn mode
| Case | Expect |
|---|---|
| unlisted prod file 501 lines | `::warning file=...` naming file/kind/count/limit, exit 0, `T1-GATE size-ratchet WARN` |
| baselined file grown by 1 | WARN, exit 0 |
| cfg(test) out-of-line module 1,001 | WARN (test limit), exit 0 |
| prod 500 / test 1,000 exactly | no finding |
| stale entry (deleted file / now under limit) | WARN, not ERROR |
| shrank not tightened | WARN |
| kind changed | WARN |
| R1 inline `#[cfg(test)] mod x {` count grew | WARN |
| baseline entry raised vs merge-base without `approved_raises` | WARN |
| pure `-M` rename with entry moved | no raise WARN (R-32 s2) |
| `size_ratchet_mode=enforce` with finding | exit 1 |
| malformed baseline JSON | exit 2 both modes |
| shallow clone / no merge-base | exit 2 with reason |
| unreadable file | exit 2 |

### `--feature-gate <base>` (AC-11b, R-32 s1)
| Case | Expect |
|---|---|
| created prod file 600 lines | 1 |
| baselined file grown by 1 | 1 |
| same two with `approved_raises {path, issue:1234, lines}` | 0 |
| untouched over-limit baselined file | 0 |
| pure `git mv` of baselined over-limit file | 0 |
| split: one created file over limit, no raise | 1; with raise -> 0 |
| new file under limit | 0 |
| `approved_raises.issue` non-integer | 2 |
| bad base SHA | 2 |

### Baseline determinism
`--write-baseline` twice into tmp -> byte-identical.

## LOCAL
| ID | Assert |
|---|---|
| SR-1 (AC-11) | `--write-baseline` on HEAD == committed `rust-size-baseline.json` byte-for-byte |
| SR-2 (R-32 s3) | `just size-ratchet-gate` prints fetched base SHA + commit date; exit 0 on HEAD (feature creates/grows no `.rs` over limit) |
| SR-3 (R-32 s3) | `git remote set-url` to unreachable URL in a scratch clone -> exit 2, never PASS on stale `origin/main` |
| SR-4 | `just size-ratchet` on HEAD exit 0 |

## REPO
`size_ratchet_mode := "warn"`; `uni-validator.md` Gate 3b runs `git fetch origin main` + `just size-ratchet-gate`, states network + git auth precondition, subjective 500-line rule removed; no size-driven splits in diff.

## GH-RUN
`t1 / size-ratchet` checkout `fetch-depth: 0`, green (WARN allowed).

## CANARY
- #6 grow baselined file +1: annotation names file, kind, count, baseline; job + verdict green.
- #7 `git mv` module + `mod` path fix: T1 green; `just size-ratchet-gate` run locally on canary SHA exits 0 (R-32 s4).
