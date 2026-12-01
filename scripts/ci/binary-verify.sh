#!/usr/bin/env bash
# binary-verify: identity check for the build-once artifact (ADR-005 #5986).
# Requires UNIMATRIX_BINARY; build-info.json must sit beside it. Any mismatch is
# ERROR (provisioning fault). No bypass, no fallback to target/release.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

need_cmd binary-verify git
need_cmd binary-verify node

B="${UNIMATRIX_BINARY:-}"
[ -n "$B" ] || gate_error binary-verify env "UNIMATRIX_BINARY unset"
[ -f "$B" ] || gate_error binary-verify missing "$(gh_escape "$B") not a file"
# Artifact download drops the exec bit.
chmod +x "$B" || gate_error binary-verify chmod "chmod +x $(gh_escape "$B") failed"

info="$(dirname "$B")/build-info.json"
[ -f "$info" ] || gate_error binary-verify build-info "build-info.json missing beside binary"

fields=$(INFO="$info" node -e '
const j = JSON.parse(require("fs").readFileSync(process.env.INFO, "utf8"));
if (typeof j.sha !== "string" || typeof j.dirty !== "boolean") process.exit(3);
process.stdout.write(j.sha + " " + j.dirty);
') || gate_error binary-verify parse "build-info.json unreadable or missing sha/dirty"
sha=${fields% *}
dirty=${fields#* }

head=$(git rev-parse HEAD) || gate_error binary-verify git "git rev-parse HEAD failed"
[ "$sha" = "$head" ] || gate_error binary-verify sha "expected HEAD=$head found build-info sha=$sha"

if [ "$dirty" = true ]; then
  [ -z "${CI:-}" ] || gate_error binary-verify dirty "dirty build in CI"
  echo "::warning::binary built from a dirty tree (local only)"
fi

want=$(workspace_version)
[ -n "$want" ] || gate_error binary-verify version "workspace version not found in Cargo.toml"
out=$("$B" version 2>&1) || gate_error binary-verify version "'version' subcommand failed"
grep -qF -- "$want" <<<"$out" \
  || gate_error binary-verify version "expected $want found '$(gh_escape "$(head -n1 <<<"$out")")'"

gate_pass binary-verify "sha=$sha version=$want"
