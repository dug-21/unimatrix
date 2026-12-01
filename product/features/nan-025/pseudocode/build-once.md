# C4 — Build-once + binary identity — ADR-005 #5986, ADR-006 #6005

## Purpose
One release build per run; artifact = binary + `build-info.json`; every consumer requires `UNIMATRIX_BINARY` and verifies identity via `binary-verify`.

## scripts/ci/build-release.sh (~50 lines)
```
source gate-lib.sh
need_cmd build-release cargo; need_cmd build-release git
[ -e /usr/local/lib/libonnxruntime.so ] || gate_error build-release prereq "ORT missing: run just ort-install"
export ORT_LIB_LOCATION=/usr/local/lib ORT_PREFER_DYNAMIC_LINK=1
export RUSTFLAGS='-C link-arg=-Wl,-rpath,$ORIGIN'      # literal $ORIGIN, same as release.yml
start=$(date +%s)
cargo build --release --locked || gate_fail build-release cargo "cargo build --release failed"
bin=target/release/unimatrix; [ -x "$bin" ] || gate_error build-release output "no $bin"
sha=$(git rev-parse HEAD); dirty=$( [ -n "$(git status --porcelain)" ] && echo true || echo false )
version=$(workspace_version)
write target/release/build-info.json via node -e (JSON.stringify, 2-space):
  {sha, dirty, version, toolchain: "$RUSTUP_TOOLCHAIN", profile: "release",
   rustflags: "$RUSTFLAGS", built_at: date -u +%Y-%m-%dT%H:%M:%SZ}
gate_pass build-release "sha=$sha version=$version wall_s=$(( $(date +%s)-start ))"
```
`--locked` added vs release.yml (no Cargo.lock drift); otherwise flags identical.

## scripts/ci/binary-verify.sh (~60 lines)
```
source gate-lib.sh
B="${UNIMATRIX_BINARY:-}"
[ -n "$B" ]   || gate_error binary-verify env "UNIMATRIX_BINARY unset"
[ -f "$B" ]   || gate_error binary-verify missing "$(gh_escape "$B") not a file"
chmod +x "$B" || gate_error binary-verify chmod
info="$(dirname "$B")/build-info.json"
[ -f "$info" ] || gate_error binary-verify build-info "missing beside binary"
read sha,dirty from info (node -e; parse failure -> gate_error parse)
head=$(git rev-parse HEAD)
[ "$sha" = "$head" ] || gate_error binary-verify sha "build-info sha=$sha HEAD=$head"
if dirty == true:
   if CI set: gate_error binary-verify dirty "dirty build in CI"
   else echo "::warning::binary built from a dirty tree (local only)"
want=$(workspace_version)
out=$("$B" version 2>&1) || gate_error binary-verify version "'version' failed"
grep -qF "$want" <<<"$out" || gate_error binary-verify version "binary reports '$out', workspace $want"
gate_pass binary-verify "sha=$sha version=$want"
```
Mismatch is ERROR (exit 2): it is a provisioning/identity fault, not a test finding. No bypass env var. No fallback to `target/release`.

Negative-proof shim passes because it is staged with a copied `build-info.json` and passes `version` through (C8).

## real-server.js edit (`packages/unimatrix/test/helpers/real-server.js`, `resolveServerBinary`)
```
function resolveServerBinary() {
  const envBin = process.env.UNIMATRIX_BINARY;
  if (envBin) {
    if (!fs.existsSync(envBin)) throw new Error("UNIMATRIX_BINARY is set but does not exist: " + envBin);
    return envBin;
  }
  ... existing candidate logic unchanged ...
}
```
Update the leading comment to mention `UNIMATRIX_BINARY` first; error text "Run `cargo build --release`" stays (not a retired form).

## Artifact (in C2)
Upload name `t1-server-linux-x64`, files `target/release/unimatrix`, `target/release/build-info.json`; retention 3; `if-no-files-found: error`. Consumers download to `$GITHUB_WORKSPACE/target/t1-server/` (both files land flat because both share parent dir `target/release`; confirm upload-artifact's least-common-ancestor rule keeps them flat).

## Rust caches (in C2 `t1-provision`)
`Swatinem/rust-cache@<SHA>`, `shared-key` = class (`t1-release` build, `t1-dev` rust-test/rust-fmt/deny, `t1-clippy` rust-clippy), `key: ${{ env.RUSTUP_TOOLCHAIN }}`; `CARGO_INCREMENTAL=0` exported by `ci-env`; saved on all refs.

## Key test scenarios
- `UNIMATRIX_BINARY` unset → exit 2 `env`; path missing → exit 2 `missing`.
- `build-info.json` from older commit → exit 2 `sha`.
- Binary of other version → exit 2 `version`.
- Artifact exec bit dropped → chmod restores; consumer PASS.
- `real-server.js` with `UNIMATRIX_BINARY=/nope` throws; unset → old resolution.
- GH-RUN: exactly one job log contains `cargo build --release`.
