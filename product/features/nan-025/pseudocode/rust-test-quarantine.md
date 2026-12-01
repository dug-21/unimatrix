# C5 — Rust unit tests + quarantine (nextest) — ADR-007 #6023, D-032

## Purpose
`just rust-test`: validate quarantine + serial overrides, run workspace tests under nextest minus validated quarantine, then doctests. JUnit for nan-029.

## scripts/ci/nextest.toml
```toml
[test-groups]
serial = { max-threads = 1 }

[profile.ci]
fail-fast = false
retries = 0
slow-timeout = { period = "60s", terminate-after = 5 }

[profile.ci.junit]
path = "junit.xml"            # -> target/nextest/ci/junit.xml

# Overrides added only by Wave 1 triage. Each MUST be preceded by:
# shared: <path|static|port> <what is shared>
# [[profile.ci.overrides]]
# filter = 'binary_id(=unimatrix-store) & test(=foo::bar)'
# test-group = 'serial'
```
(Commented example only if Wave 1 finds no shared-state test; the example uses `#` so it is not an override.)

## scripts/ci/quarantine.json
```json
{"version":1,"entries":[]}
```
Entries `{binary_id, test, issue:int>0, reason:non-empty, added:"YYYY-MM-DD"}`. No new doc file: put the schema doc (incl. "doctests cannot be quarantined; a renamed test needs its entry updated"; nan-029 consumes this + JUnit) as the top comment of `quarantine.js` and reference it from `.claude/rules/rust-workspace.md` (C12 edit). FR-23 satisfied by that comment.

## scripts/ci/quarantine.js (~200 lines; pure functions exported for tests)
```
exports: loadQuarantine(path) -> {entries} | throws ConfigError
         validateEntries(entries, listJson) -> {errors[], filterset}
         parseOverrides(tomlText) -> [{filter, group, line}]          # minimal: [[profile.ci.overrides]] blocks, filter = '...' / "..." , test-group = ...
         validateOverrides(overrides, countFn) -> errors[]
         buildFilterset(entries) -> string
CLI: node quarantine.js validate <quarantine.json> <nextest-list.json>  -> prints filterset on stdout last line "FILTERSET <expr>"; exit 0 / 2
     node quarantine.js overrides <nextest.toml>                         -> prints JSON array of serial filters; exit 0 / 2

validateEntries:
  for i, e in entries:
     typeof e.issue !== "number" || !Number.isInteger(e.issue) || e.issue <= 0 -> err "entry i: issue must be integer > 0"
     typeof e.reason !== "string" || !e.reason.trim() -> err "entry i: reason empty"
     !e.binary_id || !e.test -> err
     !/^\d{4}-\d{2}-\d{2}$/.test(e.added) -> err
     matches = count of (bin in listJson["rust-suites"] where bin.binary-id == e.binary_id, testname in bin.testcases where name == e.test)
     matches != 1 -> err "entry i: (binary_id,test) matches <n> tests (need exactly 1)"
  duplicates (same pair twice) -> err
  filterset = entries.length ? entries.map(e => `not (binary_id(=${e.binary_id}) & test(=${e.test}))`).join(" & ") : "all()"
buildFilterset quoting: nextest `=` matchers take raw text up to ')'; reject (ConfigError) any binary_id/test containing ')' , '&', '|' or whitespace rather than escape.

parseOverrides: line scan; on "[[profile.ci.overrides]]" start block; capture filter and test-group; ignore commented lines.
validateOverrides(ovs, countFn): for o where o.group == "serial": n = countFn(o.filter); n == 0 -> err "override filter <f> matches 0 tests"; n < 0 (tool error) -> err
```

## scripts/ci/rust-test.sh (~140 lines)
```
source gate-lib.sh
need_cmd rust-test cargo; cargo nextest --version >/dev/null || gate_error rust-test prereq "cargo-nextest missing"
[ -e /usr/local/lib/libonnxruntime.so ] || gate_error rust-test prereq "ORT missing"
CFG=scripts/ci/nextest.toml; Q=scripts/ci/quarantine.json
out=$T1_OUT/rust-test; mkdir -p out
export ORT_LIB_LOCATION=/usr/local/lib ORT_PREFER_DYNAMIC_LINK=1   # match clippy/build env so cache is shared

# 1. list (builds test binaries)
cargo nextest list --workspace --profile ci --config-file $CFG --message-format json > out/list.json 2> out/list.err \
   || { tail -50 out/list.err; gate_fail rust-test build "test build failed" }      # compile error = finding (FAIL)
# 2. quarantine validation (exit 2 before any test)
node scripts/ci/quarantine.js validate $Q out/list.json > out/q.txt || { cat out/q.txt; gate_error rust-test quarantine "invalid quarantine.json" }
FILTER=$(sed -n 's/^FILTERSET //p' out/q.txt)
# 3. override validation (D-032)
node scripts/ci/quarantine.js overrides $CFG > out/ov.json || gate_error rust-test overrides "nextest.toml unparsable"
for f in $(node -e 'for (const o of require(process.argv[1])) console.log(Buffer.from(o.filter).toString("base64"))' out/ov.json):
   filt=$(base64 -d <<<"$f")
   n=$(cargo nextest list --workspace --profile ci --config-file $CFG -E "$filt" --message-format json | node -e '<count testcases>') \
        || gate_error rust-test overrides "nextest list failed for $filt"
   [ "$n" -ge 1 ] || gate_error rust-test overrides "serial filter matches 0 tests: $filt"
# 4. run (hardened form; rc must be cargo's, never a pipeline)
log=out/nextest.log
setsid -w timeout "${CARGO_TEST_TIMEOUT_SECS:-1200}" cargo nextest run --workspace --profile ci --config-file $CFG --no-fail-fast -E "$FILTER" > "$log" 2>&1; rc=$?
tail -60 "$log"
classify rc:
   0          -> ok
   124        -> gate_error rust-test timeout "whole-run timeout ${CARGO_TEST_TIMEOUT_SECS:-1200}s"
   100 | 101  -> fail_tests=1          # nextest: 100 = test failures (incl. slow-timeout kills), 101 = build failure
   other      -> gate_error rust-test nextest "nextest infrastructure exit $rc"
# 5. doctests
setsid -w timeout "${CARGO_TEST_TIMEOUT_SECS:-1200}" cargo test --workspace --doc > out/doc.log 2>&1; drc=$?
tail -30 out/doc.log
drc == 124 -> gate_error ; drc != 0 -> fail_doc=1
[ -f target/nextest/ci/junit.xml ] || gate_error rust-test junit "junit.xml missing"
fail_tests||fail_doc -> gate_fail rust-test tests "nextest rc=$rc doc rc=$drc (see $log)"
gate_pass rust-test "quarantined=<count> wall_s=<s>"
```
Exit classification is a small pure function `classify_rc` (bash case) mirrored in `quarantine.js` export `classifyNextestExit(rc)` so `ci-selftest` covers 100/101→FAIL, 124→ERROR, other→ERROR (FR-57).

Note: the `cargo test --workspace --doc` literal lives only in `scripts/ci/` (guard-exempt).

## Wave 1 triage (process, recorded in testing report)
Run `just rust-test` 3× (cold + warm model cache), diff failing set vs the workspace cargo-test run; resolve each delta via serial override (`# shared:` comment), model-cache fix, or quarantine entry citing "nextest-only"/"pre-existing flake". Never raise slow-timeout.

## Key test scenarios (`test/quarantine.test.js`)
- issue missing / 0 / "12" / reason "" → errors; zero matches; two matches → errors (exit 2).
- valid lib-test entry + integration-test entry → filterset excludes both; `[]` → `all()`.
- override with serial filter count 0 → error; count ≥1 → ok; commented example ignored.
- `classifyNextestExit`: 0 ok, 100/101 FAIL, 124 ERROR, 3 ERROR.
