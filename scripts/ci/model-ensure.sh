#!/usr/bin/env bash
# model-ensure: verify the embedding model cache against model.lock (ADR-008 #5989).
# Hit -> PASS without network. Miss/mismatch -> warn, bounded re-download, re-verify.
# Invalid lock or post-download mismatch -> ERROR (exit 2).
# --verify-only: read-only presence+sha256 check, never downloads; any miss -> ERROR (exit 2).
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

VERIFY_ONLY=0
[ "${1:-}" = --verify-only ] && VERIFY_ONLY=1
need_cmd model-ensure node
C="${UNIMATRIX_MODEL_CACHE:-}"
[ -n "$C" ] || gate_error model-ensure env "UNIMATRIX_MODEL_CACHE unset"
L="${MODEL_LOCK:-scripts/ci/model.lock}"  # override for selftests only
[ -f "$L" ] || gate_error model-ensure lock "model.lock missing"
[ $VERIFY_ONLY -eq 1 ] || mkdir -p "$C" || gate_error model-ensure cache "cannot create cache dir"

# Prints one line per file: "ok <f>" | "missing <f>" | "mismatch <f>".
# Exit 0 all ok, 1 any miss/mismatch, 2 lock invalid.
verify() {
  LOCK="$L" CACHE="$C" node -e '
const fs = require("fs"), path = require("path"), crypto = require("crypto");
let lock;
try { lock = JSON.parse(fs.readFileSync(process.env.LOCK, "utf8")); } catch (e) { process.exit(2); }
if (lock.version !== 1 || !Array.isArray(lock.models) || lock.models.length === 0) process.exit(2);
let bad = 0;
for (const m of lock.models) {
  if (typeof m.dir !== "string" || !m.dir || !m.files || typeof m.files !== "object") process.exit(2);
  const names = Object.keys(m.files);
  if (names.length === 0) process.exit(2);
  for (const f of names) {
    const want = m.files[f];
    if (typeof want !== "string" || !/^[0-9a-f]{64}$/.test(want)) process.exit(2);
    const p = path.join(process.env.CACHE, m.dir, f);
    if (!fs.existsSync(p)) { console.log("missing " + p); bad = 1; continue; }
    const got = crypto.createHash("sha256").update(fs.readFileSync(p)).digest("hex");
    if (got !== want) { console.log("mismatch " + p); bad = 1; } else console.log("ok " + p);
  }
}
process.exit(bad);
'
}

out=$(verify); v=$?
[ $v -eq 2 ] && gate_error model-ensure lock "model.lock invalid"
[ $v -eq 0 ] && gate_pass model-ensure "cache hit (no network)"

first=$(grep -v '^ok ' <<<"$out" | head -n1)
[ $VERIFY_ONLY -eq 1 ] && gate_error model-ensure verify "locked model not in cache ($(gh_escape "$first"))"
echo "::warning::model cache miss ($(gh_escape "$first"))"
# Remove mismatched files so the downloader refetches them.
while read -r kind f; do
  [ "$kind" = mismatch ] && rm -f -- "$f"
done <<<"$out"

dl() {
  if [ -n "${UNIMATRIX_BINARY:-}" ] && [ -x "$UNIMATRIX_BINARY" ]; then
    timeout 120 "$UNIMATRIX_BINARY" model-download
  else
    timeout 600 cargo run --quiet -p unimatrix-server --bin unimatrix -- model-download
  fi
}

for a in 1 2 3; do
  dl && break
  echo "model-download attempt $a failed" >&2
  [ $a -lt 3 ] && sleep $((a * 5))
done

out=$(verify); v=$?
[ $v -eq 0 ] || gate_error model-ensure verify "hash mismatch after download (upstream change or tampered lock): $(gh_escape "$(grep -v '^ok ' <<<"$out" | head -n1)")"
gate_pass model-ensure "downloaded + verified"
