#!/usr/bin/env bash
# init-temp-home verify (ADR-009 #5990): release projectHash read-back over the real
# init layout written by init-temp-home.js, plus install-layout, cred-mode,
# installed-version and real-home isolation checks.
# Usage: init-temp-home-verify.sh <dir>   (dir prepared by init-temp-home.js)
#        init-temp-home-verify.sh --full  (temp dir + setup + verify + cleanup)
set -uo pipefail   # not -e: every assertion handles its own failure
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
REPO="$PWD"
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

GATE=init-temp-home
CHECK=read-back
# log()/fail() must exist before cloud-cycle-lib.sh is sourced (its helpers call them).
log()  { echo "[init-temp-home] $*"; }
fail() { echo "T1-GATE $GATE FAIL ${CHECK:-read-back} $(gh_escape "$*")"; exit 1; }

need_cmd "$GATE" node
need_cmd "$GATE" stat

# Real-home snapshot: presence + what init writes at the top level (install.json, bin/, pkg/).
# Not the whole dir: a live local server legitimately touches <hash>/ dirs concurrently.
# Hash dirs init would create are checked by name after the run.
real_snap() {
  local r="$HOME/.unimatrix" f
  if [ ! -e "$r" ] && [ ! -L "$r" ]; then echo absent; return; fi
  echo present
  for f in install.json bin pkg; do
    if [ -e "$r/$f" ]; then
      printf '%s %s\n' "$f" "$(stat -c '%Y %a %s %i' "$r/$f")"
      [ -d "$r/$f" ] && ls -la --time-style=full-iso "$r/$f" 2>&1
    else
      echo "$f absent"
    fi
  done
}
REAL_HOME_SNAP="$(real_snap)"

if [ "${1:-}" = "--full" ]; then
  base="${TMPDIR:-/tmp}"
  dir="$(mktemp -d "$base/t1-init.XXXXXX")" || gate_error "$GATE" setup "mktemp failed under $base"
  trap 'rm -rf "$dir"' EXIT
  node scripts/ci/init-temp-home.js "$dir"
  rc=$?
  [ "$rc" -eq 0 ] || exit "$rc"   # setup already printed its marker
elif [ -n "${1:-}" ]; then
  dir="$1"
else
  gate_error "$GATE" usage "usage: init-temp-home-verify.sh <dir> | --full"
fi
[ -f "$dir/expect.json" ] || gate_error "$GATE" setup "expect.json missing (run init-temp-home-setup first)"

H="$dir/home"
fields="$(EXPECT="$dir/expect.json" node -e '
const j = JSON.parse(require("fs").readFileSync(process.env.EXPECT, "utf8"));
const hx = /^[0-9a-f]{16}$/;
if (!hx.test(j.hash) || !hx.test(j.hashL) || !j.version) process.exit(3);
process.stdout.write(j.hash + " " + j.hashL + " " + j.version);
')" || gate_error "$GATE" setup "expect.json unreadable"
read -r hash hashL version <<<"$fields"
log "legs L + C setup present; expected projectHash $hash, version $version"

# Release-shared library, sourced UNMODIFIED. +u guards its top-level sourcing chain.
set +u
# shellcheck source=product/test/infra-001/scripts/cloud-cycle-lib.sh
source "$REPO/product/test/infra-001/scripts/cloud-cycle-lib.sh"
set -u

CHECK=read-back
PROJECT_HASH=""
read_back_project_hash "$H/.unimatrix"
[ "$PROJECT_HASH" = "$hash" ] || fail "read back $PROJECT_HASH, expected $hash"
log "PASS read-back ($PROJECT_HASH)"

CHECK=install-layout
inst="$H/.unimatrix/install.json"
[ -f "$inst" ] || fail "install.json absent"
pkgroot="$(INST="$inst" node -e '
const fs = require("fs");
const j = JSON.parse(fs.readFileSync(process.env.INST, "utf8"));
if (typeof j.packageRoot !== "string" || !fs.statSync(j.packageRoot).isDirectory()) process.exit(3);
process.stdout.write(j.packageRoot);
' 2>/dev/null)" || fail "install.json invalid or packageRoot missing"
[ -d "$H/.unimatrix/bin" ] && [ -d "$H/.unimatrix/pkg" ] || fail "bin/ or pkg/ missing"
[ -x "$H/.unimatrix/bin/unimatrix" ] || fail "shim bin/unimatrix missing or not executable"
log "PASS install-layout"

CHECK=cred-mode
m="$(stat -c %a "$H/.unimatrix/$hash/remote.json" 2>/dev/null)" || fail "remote.json unreadable"
[ "$m" = 600 ] || fail "remote.json mode $m, expected 600"
log "PASS cred-mode"

CHECK=installed-version
ib="$(PKGROOT="$pkgroot" node -e '
const { PLATFORMS } = require(process.env.PKGROOT + "/lib/resolve-runtime.js");
const name = PLATFORMS[process.platform + "-" + process.arch];
process.stdout.write(require("fs").realpathSync(require.resolve(name + "/bin/unimatrix", { paths: [process.env.PKGROOT] })));
' 2>/dev/null)" || fail "installed platform binary not resolvable from packageRoot"
out="$(HOME="$H" USERPROFILE="$H" "$ib" version 2>&1)" || fail "installed binary 'version' failed"
grep -qF "$version" <<<"$out" || fail "installed version '$out' != $version"
log "PASS installed-version"

CHECK=home-isolation
now="$(real_snap)"
[ "$now" = "$REAL_HOME_SNAP" ] || fail "real ~/.unimatrix touched (install.json/bin/pkg changed)"
for h in "$hash" "$hashL"; do
  [ ! -e "$HOME/.unimatrix/$h" ] || fail "real ~/.unimatrix touched (test project dir $h present)"
done
if [ "$now" = absent ]; then log "PASS home-isolation (real ~/.unimatrix absent before, absent after)"
else log "PASS home-isolation (real ~/.unimatrix present, unchanged)"; fi

gate_pass "$GATE" "read-back install-layout cred-mode installed-version (hash=$hash)"
