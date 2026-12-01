#!/usr/bin/env bash
# toolchain-guard <pin>: prove the exported RUSTUP_TOOLCHAIN pin matches the
# release toolchain (ADR-002 #5983). Read-only; never edits; needs no rustup.
# Exit 0 parity, 1 override file / mismatch, 2 missing arg or unparsable source.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

G=toolchain-guard
need_cmd "$G" git

pin="${1:-}"
[ -n "$pin" ] || gate_error "$G" args "pin missing"
mm() { printf '%s' "$1" | grep -oE '^[0-9]+\.[0-9]+'; }
pin_mm="$(mm "$pin")"
[ -n "$pin_mm" ] || gate_error "$G" args "pin not a version: $(gh_escape "$pin")"

# 1. No tracked rust-toolchain override file anywhere (it would override release.yml).
over="$(git ls-files --cached --others --exclude-standard | grep -E '(^|/)rust-toolchain(\.toml)?$' || true)"
[ -z "$over" ] || gate_fail "$G" override-file "$(gh_escape "$(echo "$over" | tr '\n' ' ')")"

# 2. Parity sources. A source that fails to parse is ERROR, never a pass.
for f in Cargo.toml .github/workflows/release.yml Dockerfile product/test/infra-001/Dockerfile; do
  [ -f "$f" ] || gate_error "$G" parse "$f missing"
done

names=() values=()
add() { # name value
  [ -n "$2" ] || gate_error "$G" parse "$1 not found"
  names+=("$1"); values+=("$2")
}

add "Cargo.toml:rust-version" \
  "$(sed -n 's/^rust-version *= *"\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)"

rel="$(grep -oE 'dtolnay/rust-toolchain@[0-9]+\.[0-9]+(\.[0-9]+)?' .github/workflows/release.yml \
  | sed 's/.*@//')"
[ -n "$rel" ] || gate_error "$G" parse "release.yml dtolnay/rust-toolchain@X not found"
rel_n=0
while IFS= read -r v; do
  rel_n=$((rel_n + 1))
  add "release.yml#$rel_n" "$v"
done <<<"$rel"

add "Dockerfile:ARG RUST_VERSION" \
  "$(sed -n 's/^ARG RUST_VERSION=\([0-9.]*\).*/\1/p' Dockerfile | head -1)"

add "infra-001/Dockerfile:FROM rust" \
  "$(grep -oE '^FROM rust:[0-9]+\.[0-9]+(\.[0-9]+)?' product/test/infra-001/Dockerfile \
    | head -1 | sed 's/^FROM rust://')"

mismatch=""
printf '%-34s %s\n' "source" "value"
printf '%-34s %s\n' "pin" "$pin"
for i in "${!names[@]}"; do
  printf '%-34s %s\n' "${names[$i]}" "${values[$i]}"
  [ "$(mm "${values[$i]}")" = "$pin_mm" ] || mismatch+="${names[$i]}=${values[$i]} "
done

[ -z "$mismatch" ] || gate_fail "$G" parity "pin=$pin_mm $(gh_escape "$mismatch")"
gate_pass "$G" "pin=$pin parity=$pin_mm (Cargo.toml, release.yml x$rel_n, Dockerfile, infra-001)"
