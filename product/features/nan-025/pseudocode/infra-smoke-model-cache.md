# C6 — infra-001 native smoke + model cache + timing — ADR-008 #5989, D-009

## Purpose
Native pytest smoke against the build-once binary; model restored by lock-hash key and verified; timing artifact; T1/T2 split lever.

## scripts/ci/requirements-infra.txt
Exact pins (choose current releases at delivery, Python 3.11 compatible): `pytest==X`, `pytest-timeout==Y`, `pytest-json-report==Z`. Plus any import the harness needs beyond stdlib — implementer verifies by `python3 -I -c "import harness.conftest"` from `product/test/infra-001` in a clean venv and pins each missing module exactly.

## scripts/ci/infra-smoke.sh [--suites "<names>"] (~120 lines)
```
source gate-lib.sh
GATE=infra-smoke; [ "$1" = --suites ] && { GATE=infra-suite; SUITES="$2"; }
need_cmd $GATE python3
python3 -c 'import sys; sys.exit(sys.version_info < (3,11))' || gate_error $GATE prereq "python>=3.11 required"
python3 -c 'import pytest, pytest_timeout, pytest_jsonreport' || gate_error $GATE prereq "run just py-deps"
[ -n "$UNIMATRIX_BINARY" ] || gate_error $GATE env "UNIMATRIX_BINARY unset"   # binary-verify ran as recipe dep
bash model-ensure.sh --verify-only || gate_error $GATE model "<reason>"   # read-only; never downloads (FR-29/30, R-26; Stage 3c rework 1)
OUT=$T1_OUT; mkdir -p $OUT; R=$OUT/smoke-report.json; rm -f $R
sel=( suites/ -m "$INFRA_SMOKE_MARK" )
[ -f scripts/ci/infra-smoke-deselect.txt ] && for id in non-comment lines: sel+=( --deselect "$id" )
[ $GATE = infra-suite ] && sel=( $(for s in $SUITES: echo suites/test_$s.py or as given) )
t0=now
( cd product/test/infra-001 && python3 -m pytest "${sel[@]}" --timeout=60 -p no:cacheprovider \
      --json-report --json-report-file="$R" ); rc=$?
wall=now-t0
node scripts/ci/smoke-classify.js "$R" "$rc" "$GATE" "$wall" "$OUT/smoke-timing.json"   # prints marker, exits 0/1/2
```
`smoke-classify.js` (pure fn `classify({rc, report})`, exported for selftest; ~80 lines):
```
if report missing/unparsable:            ERROR "no json report (rc=<rc>)"
s = report.summary; collected = s.collected||0; failed = s.failed||0; error = s.error||0
rc==0 && collected>0                    -> PASS
rc==0 && collected==0                   -> ERROR "0 collected"
rc==1 && collected>0 && failed+error>=1 -> FAIL  "failed=<f> error=<e>"
rc==1 (otherwise)                       -> ERROR "session abort (no failed/errored test)"
rc in 2,3,4,5 or other                  -> ERROR "pytest exit <rc>"
write smoke-timing.json {sha: git HEAD, mark: INFRA_SMOKE_MARK, collected, passed, failed, xfailed,
                         wall_s, durations: tests.map(t=>({nodeid, s: sum of setup/call/teardown duration})) sorted desc}
if GITHUB_STEP_SUMMARY: append markdown table (counts, wall_s, top 10 durations)
print marker; exit 0/1/2
```
(`smoke-classify.js` is an additional file; Open Question 1.)

Since `harness/conftest.py` reads `UNIMATRIX_BINARY` already (`get_binary_path`), no harness edit. Docker is never invoked.

## T1/T2 split (FR-32)
Only if warm smoke > ~10 min: set `INFRA_SMOKE_MARK` default in justfile to a narrower expression and/or add `scripts/ci/infra-smoke-deselect.txt` (one pytest node id per line, `#` comments). No suite edits.

## scripts/ci/model.lock
```json
{"version":1,"models":[{"dir":"sentence-transformers_all-MiniLM-L6-v2",
  "source":"sentence-transformers/all-MiniLM-L6-v2",
  "files":{"model.onnx":"<sha256>","tokenizer.json":"<sha256>"}}]}
```
Implementer: obtain hashes by running `unimatrix model-download` into an empty `UNIMATRIX_MODEL_CACHE`, then `sha256sum`; confirm `dir` equals the directory name the embed crate creates (check `crates/unimatrix-embed/src/config.rs`/download code), and list every file the server loads.

## scripts/ci/model-ensure.sh (~90 lines)
```
source gate-lib.sh
C="$UNIMATRIX_MODEL_CACHE"; [ -n "$C" ] || gate_error model-ensure env "UNIMATRIX_MODEL_CACHE unset"
L=${MODEL_LOCK:-scripts/ci/model.lock}   # override: selftests only
--verify-only: no mkdir, no download; any miss -> gate_error model-ensure verify (exit 2)
verify(): node -e over L: for each model, file: compute sha256 of C/dir/file;
          prints "ok" / "missing <f>" / "mismatch <f>"; exit 0 all ok, 1 any miss/mismatch, 2 lock invalid
verify; v=$?
[ $v -eq 2 ] && gate_error model-ensure lock "model.lock invalid"
[ $v -eq 0 ] && gate_pass model-ensure "cache hit (no network)"
echo "::warning::model cache miss ($(gh_escape "<first reason>"))"
remove mismatched files
dl(): if UNIMATRIX_BINARY set and executable: timeout 120 "$UNIMATRIX_BINARY" model-download
      else (Linux, rust job): timeout 120 cargo run --quiet -p unimatrix-server --bin unimatrix -- model-download   # dev profile; ORT env exported
for a in 1 2 3: dl && break; sleep $((a*5))
verify || gate_error model-ensure verify "hash mismatch after download (upstream change or tampered lock)"
gate_pass model-ensure "downloaded + verified"
```
Verify bin name `unimatrix` for `-p unimatrix-server` (`Cargo.toml [[bin]]`). Cache key/path: see C2.

## Key test scenarios
- Selftest in `test/infra-smoke.test.js` (8th selftest file; tests `smoke-classify.js` `classify()`):
  - rc0+collected 5 → PASS; rc0+0 → ERROR; rc1+failed1 → FAIL; rc1+error1 (fixture error) → FAIL; rc1+0 failed/error → ERROR; rc2..5 → ERROR; missing report → ERROR.
- LOCAL: unset `UNIMATRIX_BINARY` → exit 2; stale-SHA binary → exit 2 (binary-verify); forced preflight abort → ERROR.
- LOCAL: corrupt a cached model file → miss warning, re-download, PASS; edit a hash in lock → exit 2.
- GH-RUN: first run miss + download; second run `t1-model-v1-<hash>` hit with no model-download.
