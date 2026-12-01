# C7 — init-temp-home + projectHash read-back — ADR-009 #5990

## Purpose
Real `init` (leg L: built binary; leg C: `init --bundle` against HTTPS stub) into one temp HOME, then read-back with the release-shared `read_back_project_hash` sourced unmodified. Never touches the real `~/.unimatrix`.

## Recipes (C1)
- `init-temp-home` → `init-temp-home-verify.sh --full` (creates tmp, runs setup, verifies, cleans up)
- `init-temp-home-setup <dir>` → `node scripts/ci/init-temp-home.js <dir>`
- `init-temp-home-verify <dir>` → `init-temp-home-verify.sh <dir>`
The setup/verify split exists for the negative proof (C8 injects between them).

## scripts/ci/init-temp-home.js <dir> (~200 lines)
```
require e2e-harness.js {loadCert, startStub, initBundle, run}, wire-fixture.js {gitEnv}, lib/resolve-runtime.js {PLATFORMS}, lib/hook-client/config.js {computeProjectHash}
main(dir):
  bin = process.env.UNIMATRIX_BINARY; !bin || !exists -> error(2, "UNIMATRIX_BINARY")
  dir = fs.realpathSync(dir)                      # symlinked TMPDIR safe (FR-35)
  home = dir/home; projL = dir/projL; projC = dir/projC; mkdir all; git init projL, projC (`.git` dir as makeFixture does)
  assert home startsWith os tmp or RUNNER_TEMP (reuse assertTmpHome semantics: refuse if home == os.homedir())
  pkgRoot = stagePackage(dir/pkg, bin)
  env = gitEnv({HOME: home, USERPROFILE: home}); delete every UNIMATRIX_* key except none; keep PATH
  # Leg L — local init, built binary
  r = await run(process.execPath, [pkgRoot/bin/unimatrix.js, "init", "--project-dir", projL], {spawn:{cwd: projL, env}, timeoutMs: 180000})
  r.code != 0 -> fail("leg-L", r.out+r.err)       # exit 1 with T1-GATE init-temp-home FAIL leg-l
  # Leg C — cloud init against stub (same HOME)
  cert = loadCert(); !cert -> error(2, "no TLS cert material (openssl / E2E_CERT_DIR)")
  stub = await startStub(cert)
  r = await initBundle(pkgRoot/bin/unimatrix.js, {stub, cert}, projC, home, {args: ["--project-dir", projC]})
  await stub.close()
  r.status != 0 -> fail("leg-C", r.out)
  write dir/expect.json {projC, hash: computeProjectHash(projC), version: workspaceVersion(), home}
  log "legs L + C complete"; print "T1-GATE init-temp-home-setup PASS"; exit 0

stagePackage(root, bin):  (mirrors wire-fixture stagedCli, but with the REAL binary)
  src = packages/unimatrix; copy bin, lib, skills, protocols, package.json -> root (dereference)
  name = PLATFORMS["linux-x64"]; d = root/node_modules/<name>
  write d/package.json {name, version: <packages/unimatrix/package.json version>}
  copyFile(bin, d/bin/unimatrix); chmod 0755
  return root
```
`fail(check,msg)` → stdout `T1-GATE init-temp-home FAIL <check> <ghEscape(first line)>`, exit 1. `error` → ERROR, exit 2. Use `gate-lib.js`.
Confirm during implementation whether leg L needs `--project-dir` or cwd only (bin/unimatrix.js:102 reads `--project-dir`), and whether `computeProjectHash` expects the realpath (use realpath for both).

## scripts/ci/init-temp-home-verify.sh <dir> | --full (~110 lines)
```
set -uo pipefail     # not -e: assertions handle their own failures
source scripts/ci/gate-lib.sh
log()  { echo "[init-temp-home] $*"; }
fail() { echo "T1-GATE init-temp-home FAIL ${CHECK:-read-back} $(gh_escape "$*")"; exit 1; }   # defined BEFORE sourcing lib
REAL_HOME_SNAP=snapshot of real "$HOME/.unimatrix": "absent" or `ls -la --time-style=full-iso` + stat mtime (taken before anything)
if --full:
   base="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"; dir=$(mktemp -d "$base/t1-init.XXXXXX"); trap 'rm -rf "$dir"' EXIT
   node scripts/ci/init-temp-home.js "$dir"; rc=$?   # relay its marker on failure
   [ $rc -eq 0 ] || exit $rc
else dir="$1"; [ -f "$dir/expect.json" ] || gate_error init-temp-home setup "expect.json missing"
H="$dir/home"; read hash, version, projC from expect.json (node -e)
set +u; source product/test/infra-001/scripts/cloud-cycle-lib.sh; set -u   # UNMODIFIED. Top level only sets path vars (REPO_ROOT_DEFAULT, INFRA_DIR, ...) and sources cloud-bundle-lib.sh; +u guards that chain
CHECK=read-back
read_back_project_hash "$H/.unimatrix"          # fail() on 0 or >1 markers ("ambiguous")
[ "$PROJECT_HASH" = "$hash" ] || fail "read back $PROJECT_HASH, expected $hash"
CHECK=install-layout
inst="$H/.unimatrix/install.json"
[ -f "$inst" ] || fail "install.json absent"
node -e 'j=JSON.parse(fs.readFileSync(p)); ok = j.packageRoot && fs.statSync(j.packageRoot).isDirectory()' || fail "install.json invalid or packageRoot missing"
[ -d "$H/.unimatrix/bin" ] && [ -d "$H/.unimatrix/pkg" ] || fail "bin/ or pkg/ missing"   # adjust to actual nan-024 layout names
CHECK=cred-mode
m=$(stat -c %a "$H/.unimatrix/$hash/remote.json"); [ "$m" = 600 ] || fail "remote.json mode $m"
CHECK=installed-version
ib = installed binary path (from install.json packageRoot → node_modules/<platform>/bin/unimatrix, or the path init records; implementer reads lib/resolve-runtime.js for the exact rule)
out=$("$ib" version 2>&1) || fail "installed binary 'version' failed"
grep -qF "$version" <<<"$out" || fail "installed version '$out' != $version"
CHECK=home-isolation
compare snapshot of real ~/.unimatrix now vs REAL_HOME_SNAP (absent→absent, or identical listing+mtime) else fail "real ~/.unimatrix touched"
gate_pass init-temp-home "read-back install-layout cred-mode installed-version (hash=$hash)"
```
Real-home check never skipped (both present and absent cases asserted).

## Error handling
Setup errors (no binary, no cert) → exit 2; any assertion → exit 1 with named check id (`read-back`, `install-layout`, `cred-mode`, `installed-version`, plus `leg-l`/`leg-c`/`home-isolation`).

## Key test scenarios
- GH-RUN: legs L and C logged; four check ids pass.
- LOCAL: real `~/.unimatrix` present → unchanged; absent → still absent.
- LOCAL: `TMPDIR` symlinked → hash matches.
- C8 b1 (extra `<16hex>/remote.json`) → `FAIL read-back … ambiguous`; b2 (delete install.json) → `FAIL install-layout`.
- Canary 15: #1060 regression in real install code → `t1 / init-temp-home` red.
