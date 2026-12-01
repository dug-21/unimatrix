# C8 — Negative proof — ADR-011 #6021, D-004, D-008, D-015, D-024, D-029

## Purpose
When T1 machinery changes, prove T1 turns red for the right reason: (a) corrupted MCP responses via a harness-side shim, (b1) ambiguous read-back, (b2) missing `install.json`. Each case: positive control → injection → fault-specific assertion, in one job. No fault hook in the production binary.

## scripts/ci/negative-proof-paths.txt
```
# T1 machinery (D-024 broad globs + D-029). One git :(glob) pathspec per line.
.github/**
justfile
scripts/ci/**
product/test/infra-001/**
packages/unimatrix/lib/**
packages/unimatrix/bin/**
packages/unimatrix/test/helpers/**
packages/unimatrix/package.json
```

## scripts/ci/negative-proof-scope.sh (~90 lines)
Env in: `NP_EVENT`, `NP_REF`, `NP_BEFORE` (from workflow `env:`), `GITHUB_OUTPUT` (optional).
```
source gate-lib.sh
emit(run, reason): echo "run=$run"; [ -n "$GITHUB_OUTPUT" ] && echo "run=$run" >> "$GITHUB_OUTPUT"; echo "reason: $reason"
fail_safe(reason): emit true "$reason"; echo "T1-GATE negative-proof-scope PASS run=true (fail-safe: $reason)"; exit 0
P=scripts/ci/negative-proof-paths.txt
[ -r "$P" ] || fail_safe "path file unreadable"
mapfile specs < grep -vE '^\s*(#|$)' P ; prefix each with ":(glob)"; [ ${#specs[@]} -gt 0 ] || fail_safe "empty path file"
ZERO=0000000000000000000000000000000000000000
if [ "$NP_REF" = refs/heads/main ] && [ "$NP_EVENT" = push ]:
     base="$NP_BEFORE"; [ -n "$base" ] && [ "$base" != "$ZERO" ] || fail_safe "no before sha on main push"
     git cat-file -e "$base^{commit}" 2>/dev/null || fail_safe "before sha not present"
else:
     git rev-parse --verify -q origin/main >/dev/null || fail_safe "origin/main unavailable (shallow clone?)"
     base=$(git merge-base origin/main HEAD) || fail_safe "no merge-base"
     [ -n "$base" ] || fail_safe "empty merge-base"
changed=$(git diff --name-only --no-renames "$base" HEAD -- "${specs[@]}") || fail_safe "git diff failed"
echo "base: $base"
echo "patterns:"; for s: echo "  pattern: $(gh_escape "$s")"
if changed empty:
   emit false "0 machinery paths"
   echo "T1-GATE negative-proof PASS no-op (base=$base, 0 machinery paths)"; exit 0
echo "changed machinery paths:"; while read l: echo "  path: $(gh_escape "$l")"
emit true "$(count) machinery paths"
echo "T1-GATE negative-proof-scope PASS run=true"; exit 0
```
Never exits non-zero for evaluation errors (fail-safe = run). `--no-renames` makes a rename show both sides.
Locally (`ci-pr`), NP_* unset → merge-base path.

## scripts/ci/negative-proof/mcp-corrupt-shim.py (~140 lines, Python 3 stdlib)
```
REAL = env NEGATIVE_PROOF_REAL_BINARY; LOG = env NEGATIVE_PROOF_SHIM_LOG
if not REAL or not os.access(REAL, X_OK): stderr "shim: real binary missing"; exit 2
args = sys.argv[1:]
def intercept(args):
    i = 0
    while i < len(args):
        a = args[i]
        if a == "--project-dir": i += 2; continue
        if a.startswith("--") and "=" in a: i += 1; continue
        break
    rest = args[i:]
    return len(rest) >= 1 and rest[0] == "serve" and "--stdio" in rest[1:]
if not intercept(args): os.execv(REAL, [REAL] + args)        # version, serve --foreground, model-download ...
child = subprocess.Popen([REAL] + args, stdin=PIPE, stdout=PIPE, stderr=None, bufsize=0)
pending = set(); lock = threading.Lock()
def pump_in():
    for line in sys.stdin.buffer (readline loop):
        try: m = json.loads(line); 
             if isinstance(m, dict) and m.get("method") == "tools/call" and "id" in m: with lock: pending.add(json.dumps(m["id"]))
        except ValueError: pass
        child.stdin.write(line); child.stdin.flush()
    child.stdin.close()                                      # EOF propagation
def pump_out():
    for line in iter(child.stdout.readline, b""):
        out = line
        try:
            m = json.loads(line)
            key = json.dumps(m.get("id")) if isinstance(m, dict) else None
            hit = key is not None and "result" in m and key in pending (under lock; remove)
            if hit:
                m["result"] = "NEGATIVE_PROOF_CORRUPTED"
                out = (json.dumps(m) + "\n").encode()
                if LOG: append json.dumps({"id": m["id"], "method": "tools/call"}) + "\n" to LOG (open 'a', flush)
        except ValueError: pass                                # non-JSON passes through
        sys.stdout.buffer.write(out); sys.stdout.buffer.flush()
signal SIGTERM/SIGINT handler: child.send_signal(sig)
start pump_in (daemon thread), run pump_out in main thread; rc = child.wait(); sys.exit(rc if rc >= 0 else 128 - rc)
```
Byte-identical pass-through for non-matching lines (write original `line`). Harness argv form: `[bin, "--project-dir", d, "serve", "--stdio"]` (`harness/client.py:110`); verify at implementation.

## scripts/ci/negative-proof.sh (~170 lines)
```
source gate-lib.sh
G=negative-proof
REAL="$UNIMATRIX_BINARY"; [ -n "$REAL" ] || gate_error $G env "UNIMATRIX_BINARY unset"
W=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/np.XXXXXX"); trap 'rm -rf "$W"' EXIT
t0=now; results=()
last_marker(file): grep '^T1-GATE ' file | tail -1
proof_error(case, why): echo "case $case: $why"; gate_error $G "$case" "$why"
proof_fail(case, why):  gate_fail  $G "$case" "$why"

# ---- case (a) MCP ----
# control
T1_OUT=$W/a-ctl just infra-smoke > $W/a-ctl.log 2>&1; rc=$?
[ $rc -eq 0 ] && last_marker a-ctl.log matches '^T1-GATE infra-smoke PASS' || proof_error a "control did not PASS (rc=$rc)"
# inject
mkdir $W/np-bin; cp scripts/ci/negative-proof/mcp-corrupt-shim.py $W/np-bin/unimatrix; chmod 0755
cp "$(dirname "$REAL")/build-info.json" $W/np-bin/
UNIMATRIX_BINARY=$W/np-bin/unimatrix NEGATIVE_PROOF_REAL_BINARY="$REAL" NEGATIVE_PROOF_SHIM_LOG=$W/shim.log \
  T1_OUT=$W/a-inj just infra-smoke > $W/a-inj.log 2>&1; rc=$?
[ $rc -eq 0 ] && proof_fail a "injected run PASSED: MCP corruption not detected"
[ $rc -eq 1 ] || proof_error a "injected run exit $rc (wrong-reason red)"
last_marker a-inj.log matches '^T1-GATE infra-smoke FAIL' || proof_error a "marker missing"
fe=$(node -e 's=require(R).summary; print (s.failed||0)+(s.error||0)' $W/a-inj/smoke-report.json) ; [ "$fe" -ge 1 ] || proof_error a "no failed/errored test in report"
n=$(wc -l < $W/shim.log 2>/dev/null || echo 0); [ "$n" -ge 1 ] || proof_error a "shim log empty: shim never corrupted a tools/call"
results+=("a PASS failed+error=$fe shim=$n")

# ---- case b control (shared) ----
just init-temp-home-setup $W/b-ctl > log && just init-temp-home-verify $W/b-ctl > $W/b-ctl.log 2>&1 || proof_error b "control did not PASS"
last_marker b-ctl.log matches '^T1-GATE init-temp-home PASS' || proof_error b "control marker missing"

# ---- (b1) duplicate remote.json ----
just init-temp-home-setup $W/b1 > $W/b1-setup.log 2>&1 || proof_error b1 "setup failed"
fake=$(openssl rand -hex 8)   # 16 hex; ensure != existing hash dir
mkdir -p $W/b1/home/.unimatrix/$fake; echo '{}' > .../$fake/remote.json
c=$(find $W/b1/home/.unimatrix -mindepth 2 -maxdepth 2 -name remote.json -type f | wc -l); [ $c -eq 2 ] || proof_error b1 "expected 2 remote.json, found $c"
just init-temp-home-verify $W/b1 > $W/b1.log 2>&1; rc=$?
rc==0 -> proof_fail b1 "ambiguous read-back not detected"; rc!=1 -> proof_error b1 "exit $rc"
last_marker matches '^T1-GATE init-temp-home FAIL read-back' && grep -q ambiguous b1.log || proof_error b1 "wrong reason"

# ---- (b2) missing install.json ----
just init-temp-home-setup $W/b2 ...; rm $W/b2/home/.unimatrix/install.json; [ ! -e ... ] || proof_error b2
just init-temp-home-verify $W/b2; rc==0 -> proof_fail b2; rc!=1 -> proof_error b2
last_marker matches '^T1-GATE init-temp-home FAIL install-layout' || proof_error b2 "wrong reason"

print results, wall_s=now-t0 (also to GITHUB_STEP_SUMMARY)
gate_pass $G "a b1 b2 detected (wall_s=<s>)"
```
On any `proof_error`/`proof_fail`, dump the relevant log's last 40 lines (escaped) before the marker. `just` sub-invocations inherit exports; `binary-verify` runs as recipe dependency on the shim path (passes via copied build-info + `version` pass-through).

## Production-binary rule
`grep -rn "NEGATIVE_PROOF\|mcp-corrupt-shim" crates/` must be empty (FR-51).

## Key test scenarios (`test/scope.test.js`, fixture git repo in tmp)
- unrelated file change → `run=false`, no-op marker; `scripts/ci/x` change → `run=true`; rename of machinery file → `run=true`; no `origin/main` → `run=true`; NP_EVENT=push NP_REF=main NP_BEFORE=zeros → `run=true`; filename containing `::error::` logged as `:​:` (inert).
- GH-RUN: feature run `run=true`, a/b1/b2 asserted, wall time recorded.
- Canary 10 (neutered infra-smoke.sh): to hit the FAIL path the neutered body must print `T1-GATE infra-smoke PASS` and exit 0 (control passes, injection "passes" → proof FAIL exit 1). A bare `exit 0` with no marker fails the control → proof ERROR (still red, but not the AC-15 "FAIL" wording). Canary uses the marker-printing form. Canary 11 (no model): control fails → ERROR. Canary 12: control fails → ERROR.
