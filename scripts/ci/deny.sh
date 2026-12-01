#!/usr/bin/env bash
# just deny — cargo-deny advisories / bans / licenses as three independent checks (ADR-013, C10).
# Usage: deny.sh <advisories_mode> <bans_mode> <licenses_mode>   (each warn|deny)
# Prints one "T1-GATE deny-<check>" marker per check, then a final
# "T1-GATE deny <PASS|WARN|FAIL|ERROR> advisories=.. bans=.. licenses=..". Exit = worst (2 > 1 > 0).
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
# shellcheck source=gate-lib.sh
source "$here/gate-lib.sh"

[ "$#" -eq 3 ] || gate_error deny args "expected 3 modes, got $#"
for m in "$@"; do
  case "$m" in warn|deny) ;; *) gate_error deny args "mode '$m'" ;; esac
done
need_cmd deny node
cargo deny --version >/dev/null 2>&1 || gate_error deny prereq "cargo-deny missing"

out="${T1_OUT:-$root/target/t1-out}"
mkdir -p "$out" || gate_error deny prereq "cannot create $out"

checks=(advisories bans licenses)
modes=("$1" "$2" "$3")
worst=0
summary=""
for i in 0 1 2; do
  check="${checks[$i]}"
  mode="${modes[$i]}"
  (cd "$root" && cargo deny --format json --log-level warn --config scripts/ci/deny.toml check "$check") \
    >"$out/deny-$check.json" 2>"$out/deny-$check.err"
  rc=$?
  marker="$(node "$here/deny-classify.js" "$check" "$mode" "$rc" "$out/deny-$check.json" "$out/deny-$check.err")"
  c=$?
  printf '%s\n' "$marker"
  result="$(printf '%s\n' "$marker" | awk '/^T1-GATE deny-/ { r = $3 } END { print r }')"
  [ -n "$result" ] || { result=ERROR; c=2; }
  summary="$summary $check=$result"
  if [ "$c" -gt 2 ] || [ "$c" -lt 0 ]; then c=2; fi
  [ "$c" -gt "$worst" ] && worst="$c"
done

case "$worst" in
  0)
    case "$summary" in
      *=WARN*) gate_warn deny "${summary# }" ;;
      *) gate_pass deny "${summary# }" ;;
    esac ;;
  1) gate_fail deny "${summary# }" ;;
  *) gate_error deny "${summary# }" ;;
esac
