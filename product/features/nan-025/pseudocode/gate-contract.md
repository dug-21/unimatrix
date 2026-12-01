# C11 — Gate result contract, verdict, slots, selftest, one-method-guard — ADR-010 #6015, ADR-014 #6018, D-024

## Purpose
Shared marker/exit contract; `t1-verdict` (registry-driven aggregator + `t1-gates.json`); `contract` slot; `ci-selftest`; strict `one-method-guard`; `t1-evidence` (Gate 3c run citation).

## Files
`scripts/ci/gate-lib.sh` (~50), `scripts/ci/gate-lib.js` (~40), `scripts/ci/gate-run.sh` (~25), `t1-verdict.js` (~140), `t1-evidence.js` (~160), `one-method-guard.js` (~100), `scripts/ci/test/{quarantine,ratchet,scope,deny,infra-smoke,verdict,evidence,guard}.test.js` (8 files), `scripts/ci/test/fixtures/gh-run-view-jobs.json` (captured Wave 4).

## gate-lib.sh / gate-lib.js
As OVERVIEW. `gh_escape` = `sed 's/::/:\xE2\x80\x8B:/g'` (zero-width space). `workspace_version` = awk: in `[workspace.package]` section, first `version = "x"`.

## gate-run.sh <gate> <cmd...>
```
source gate-lib.sh
command -v "$2" >/dev/null || gate_error "$1" prereq "missing $2"
"${@:2}"; rc=$?
[ $rc -eq 0 ] && gate_pass "$1"; gate_fail "$1" exit "rc=$rc"
```

## contract (justfile recipe body)
`contract: binary-verify` then `@echo "T1-GATE contract PASS 0 contract checks registered"`. nan-026 replaces only this body.

## t1-verdict.js
```
needs = JSON.parse(process.env.T1_NEEDS || "")   (missing/invalid -> ERROR 2 "T1_NEEDS missing")
reg = load scripts/ci/t1-registry.json (invalid -> ERROR 2)
expected = reg.jobs.filter(j => j.mode in {gating, warn} && j.id != "t1-verdict").map(id)
actual = Object.keys(needs)
missing = expected - actual; extra = actual - expected
if missing or extra -> print both; ERROR exit 2 "needs != registry"
gates = expected.map(id => ({name: id, result: needs[id].result, mode: mode(id)}))
report-only jobs (latency) are not in needs and are omitted from t1-gates.json (result enum is success|failure|cancelled|skipped).
write $T1_OUT/t1-gates.json {version:1, sha: GITHUB_SHA, run_id: GITHUB_RUN_ID, event: GITHUB_EVENT_NAME, gates}
bad = gates.filter(g => g.result != "success")
print table name/mode/result; if build bad: also list its skipped consumers explicitly ("build failed: consumers skipped: …")
bad.length ? FAIL exit 1 "failing: <names>" : PASS exit 0
```
Pure core `verdict(needs, registry)` exported for tests. `GITHUB_SHA` etc. are default runner env vars (no `${{` needed). Locally (no GITHUB_*), fields are `git rev-parse HEAD`, "local", "local".

## t1-evidence.js (Gate 3c; local)
```
need gh: spawnSync("gh", ["auth","status"]) != 0 -> BLOCKER "gh unavailable or unauthenticated" exit 2
head = git rev-parse HEAD
fork = env T1_EVIDENCE_FORK == "1"    (validator sets it for fork PRs) -> workflow = fork ? "t1-pr.yml" : "t1.yml"
runs = gh run list --workflow <wf> --commit <head> --limit 50 --json databaseId,attempt,status,conclusion,headSha,event,headBranch,createdAt
pure select(runs, head):
   runs = runs.filter(r => r.headSha == head)
   none -> blocker "no T1 run on HEAD <sha> (push the branch; 'will run on PR' is not evidence)"
   any status in {in_progress, queued, waiting, pending, requested} -> blocker "T1 still running on HEAD"
   newest = max by createdAt; others listed with conclusions
jobs = gh run view <newest.id> --json jobs  (latest attempt)
pure classifyJobs(jobs, registry):
   re = /^t1 \/ ([a-z0-9-]+)(?: \(os=([^,]+), node=([^)]+)\))?$/
   map each job name: no "t1 / " prefix -> ignore (not ours); prefix but no match / unknown id -> blocker "unmapped job <name>"
   key = id|os|node   (non-matrix single-cell job: os/node taken from registry's single cell)
   for registry job, cell: count matches; 0 -> blocker "missing cell"; >1 -> blocker "duplicate cell"
   gating|warn: conclusion != success -> blocker "<name> <conclusion>"
   report-only: shown, never blocks
   t1-verdict must be success
print run id, attempt, url, table of every job/cell conclusion
blockers -> print "BLOCKER: …" lines; exit 1 ; else "T1-GATE t1-evidence PASS run=<id> attempt=<n> sha=<head>"; exit 0
```
Exit 2 for tool errors (gh missing, JSON parse), 1 for blockers.

## one-method-guard.js
```
SCOPE = ["CLAUDE.md", "README.md", ".github/workflows/", ".claude/agents/uni/", ".claude/protocols/uni/",
         ".claude/rules/", ".claude/skills/uni-*/", "product/test/infra-001/USAGE-PROTOCOL.md"]
files = git ls-files -- <scope pathspecs>   (glob for skills via ":(glob).claude/skills/uni-*/**")
EXEMPT prefixes: "justfile", "scripts/ci/"  (not in scope anyway; assert excluded)
PATTERNS = [
  /cargo test (--workspace|--lib)\b/,
  /cargo clippy --workspace\b/,
  /\bpytest\b.*\s-m\s*smoke\b/,
  /PYTEST_ARGS=-m smoke/,
  /cargo audit\b/ ]
normalize(line) = line.replace(/["'`]/g, "").replace(/\s+/g, " ")
for f, each line i: n = normalize; for p: if p.test(n) -> hit {f, i+1, p, line.trim()}
hits -> print "<file>:<line>: retired CI form /<p>/: <text>" each; FAIL exit 1 (count)
unreadable file -> ERROR 2
PASS "0 retired forms in <n> files"
```
Pure `scanText(text) -> hits` exported for the mutation table. No allow marker.

## ci-selftest
`node --test scripts/ci/test/` running the 8 files. Contents (FR-57):
- `quarantine.test.js`: entry validation table, filterset, override validation, `classifyNextestExit`.
- `ratchet.test.js`: C9 scenarios incl. feature-gate fixture repo.
- `scope.test.js`: C8 scope scenarios on a tmp git repo (spawn `bash scripts/ci/negative-proof-scope.sh` with cwd = fixture repo copy holding the script + paths file; set `origin/main` via `git update-ref refs/remotes/origin/main`).
- `deny.test.js`: C10 classifier table.
- `verdict.test.js`: needs==registry → by results; mismatch → 2; `failure`/`cancelled`/`skipped` → 1; all success → 0.
- `infra-smoke.test.js`: C6 smoke classifier table (FR-28): rc0+collected>0 PASS; rc0+0 ERROR; rc1 with failed or error ≥1 FAIL; rc1 with none ERROR; rc 2–5 ERROR; missing report ERROR.
- `evidence.test.js`: on real-run fixture: newest failed while older passed → blocker; re-run attempt → latest used; `in_progress` → blocker; delete a cell from fixture → missing cell; add `t1 / bogus` → unmapped blocker.
- `guard.test.js`: mutation table, each must hit: `cargo test --workspace`, `cargo  test   --workspace` (spaces), `cargo test --lib`, `` `cargo test --workspace --no-run` ``, `cargo clippy --workspace -- -D warnings`, `pytest -m smoke`, `pytest -m "smoke"`, `python -m pytest suites/ -v -m smoke --timeout=60`, `python3 -m pytest … -m 'smoke'`, `PYTEST_ARGS="-m smoke"`, `cargo audit`; must not hit: `cargo test -p unimatrix-store`, `just rust-test`, `just infra-smoke`, `cargo testing`.
No tests of YAML, the shim or `just` (D-024).

## Key test scenarios
- GH-RUN: `t1 / contract` green with marker; `t1-gates` artifact lists every gating/warn gate with mode.
- Canary 8 (break build): verdict FAIL names `build` + skipped consumers. Canary 9: failing contract body → verdict red.
- LOCAL: `t1-evidence` on unpushed commit → exit 1 "no T1 run on HEAD".
- LOCAL: re-insert a retired form into `.claude/rules/rust-workspace.md` → guard exit 1.
