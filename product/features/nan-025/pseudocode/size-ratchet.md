# C9 — W0 size ratchet + Gate 3b `size-ratchet-gate` — ADR-012 #6020, D-018, D-023, D-028

## Purpose
Measure `crates/**/*.rs` raw lines against prod 500 / test 1,000 limits with a committed no-grow baseline (only exemption). T1: warn-only. Gate 3b: `--feature-gate` FAILs created/grown over-limit files lacking an issue-linked `approved_raises`. No refactors.

## Files (split to stay well under 500 lines each)
- `scripts/ci/check-rust-file-size.js` — CLI + mode handling (~150)
- `scripts/ci/size-ratchet/classify.js` — kind classifier (~180)
- `scripts/ci/size-ratchet/findings.js` — T1 findings + feature-gate findings (~180)
- `scripts/ci/size-ratchet/git.js` — git helpers (ls-files, show at rev, merge-base, name-status) (~80)
- `scripts/ci/rust-size-baseline.json` — data

Zero npm deps. All functions pure where possible; git access injected (`gitFn`) for tests.

## Data
`rust-size-baseline.json`: `{"version":1,"limits":{"prod":500,"test":1000},"files":{<path>:{"kind","lines","inline_test_mods"}},"approved_raises":[{"path","issue","lines"}]}`. `files` lists only files over their limit (no-grow exemptions, ADR-012/R5; ≈150 entries). `inline_test_mods` (R1) is tracked for listed files; for unlisted files R1 is not tracked. Keys sorted; 2-space JSON + trailing newline (deterministic).

## classify.js
```
rawLines(text) = text === "" ? 0 : text.split("\n").length - (text.endsWith("\n") ? 1 : 0)      # == wc -l for newline-terminated files; implement exactly as wc -l: count of "\n"
classifyAll(paths, readFn) -> Map path -> kind
  testSet = new Set()
  for p in paths: if /^crates\/[^/]+\/(tests|benches|examples)\//.test(p) -> testSet.add(p)
  # declaration graph from crate roots
  for p in paths (all files, prod or test): for decl in outOfLineMods(readFn(p)):
       if decl.cfgTest: for t in resolveMod(p, decl, pathsSet): markTransitive(t)
  markTransitive(t): if testSet has t return; testSet.add(t); for d in outOfLineMods(read t): for r in resolveMod(t,d): markTransitive(r)   # children of a test module are test
  kind(p) = testSet.has(p) ? "test" : "prod"
outOfLineMods(src):
  strip block comments and line comments (keep line structure); skip content inside macro_rules! { ... } bodies (brace-matched) -> documented: mods in macros classify prod (R-15)
  scan tokens: collect pending attributes `#[...]` (bracket-matched, may span lines, may interleave with doc comments/other attrs)
  on `mod <ident> ;` (optionally `pub`/`pub(crate)` before): emit {name, attrs: pending, cfgTest: attrs.some(isCfgTest), path: attr path("...") if any}; reset pending
  on `mod <ident> {` (inline): if attrs cfgTest -> inlineTestCount++ ; reset
  any other item resets pending
isCfgTest(attr): /^cfg\s*\(/ and the predicate tree contains bare `test` under any(...)/all(...) or at top: cfg(test), cfg(all(test, feature="x")), cfg(any(test, ...)); NOT cfg(not(test))
resolveMod(parent, decl, pathsSet):
  if decl.path: return [normalize(dirname(parent) + '/' + decl.path)].filter(in pathsSet)   # out-of-line #[path] is relative to the parent file's directory
  dir = isModRs(parent) ? dirname(parent) : dirname(parent) + '/' + stem(parent)
        candidates [dir/name.rs, dir/name/mod.rs]
  return candidates.filter(in pathsSet)
isModRs(p) = basename in {mod.rs, lib.rs, main.rs} or it is a crate/bin root under src/bin/
countInlineTestMods(src) = inlineTestCount from outOfLineMods scan
isTestNamed(path) = /(^|\/)(tests?|.*_tests?|tests_[a-z0-9_]+|test_[a-z0-9_]+)\.rs$|\/tests?\/mod\.rs$/ — used only for the "out-of-line test module not test-named" warning
```
Verify the `#[path]` resolution rule against the Rust reference at implementation (for non-mod-rs parents, `#[path]` on an out-of-line `mod` is relative to the parent file's directory); FR-41 fixtures pin both cases.

## findings.js
```
measure(paths, readFn) -> {path: {kind, lines, inline_test_mods}} for every path
t1Findings(cur, baseline, baseBaseline /*baseline at merge-base or null*/, renames /*Map old->new*/) -> [{file, rule, msg}]
  L = baseline.limits
  for p in cur:
     e = baseline.files[p]; c = cur[p]; lim = L[c.kind]
     if !e and c.lines > lim                -> "over-limit" (R2/R3)  "<p> <kind> <lines> > <lim> (unlisted)"
     if e and e.kind != c.kind              -> "kind-changed"
     if e and c.lines > e.lines             -> "grew"  "<p> <lines> > baseline <e.lines>"
     if e and c.lines <= lim                -> "stale"  (now within limit; remove entry)
     else if e and c.lines < e.lines        -> "not-tightened" (run --tighten)
     if e and c.inline_test_mods > e.inline_test_mods -> "r1-grew" (R1)
     if c.kind=="test" and reached via cfg(test) out-of-line mod and !isTestNamed(p) -> "test-module-name"
  for p in baseline.files not in cur        -> "stale" (deleted)
  if baseBaseline: for p,e in baseline.files:
     old = baseBaseline.files[p] ?? baseBaseline.files[renameSource(p)]
     raised = !old || e.lines > old.lines
     raised and !approved(baseline, p, e.lines) -> "unapproved-raise"
approved(b, p, lines) = b.approved_raises.some(a => a.path==p && Number.isInteger(a.issue) && a.issue>0 && a.lines >= lines)

featureGate(base, git, cur, baseline) -> {fail: [...], info: [...]}
  ns = git.nameStatusM(base, "HEAD", "crates/**/*.rs")     # `git diff --name-status -M <base> HEAD -- 'crates/**/*.rs'`
  for row in ns:
     A path            -> created; baseLines = 0
     R<score> old new  -> renamed; baseLines = git.linesAt(base, old)   # same file
     M path            -> baseLines = git.linesAt(base, path)
     D                 -> skip
     c = cur[path]; lim = limits[c.kind]
     created  = status A (split products included; no conservation exemption, D-028)
     grew     = c.lines > baseLines
     if (created or grew) and c.lines > lim and !approved(baseline, path, c.lines) -> fail
        msg "<path> <kind> <lines> > <lim> (created|grew from <baseLines>) — needs approved_raises with GH issue"
     renamed and c.lines <= baseLines -> info "rename, not a raise"
```

## check-rust-file-size.js CLI
```
args: --mode warn|enforce (default warn) | --write-baseline | --tighten | --feature-gate <sha|auto> [--mode enforce]
try:
  paths = git ls-files 'crates/**/*.rs' (sorted)
  baseline = JSON.parse(read baseline)  (missing/invalid/schema mismatch -> ERROR 2)
  cur = measure(paths)
  --write-baseline: files = {p: cur[p] for p where cur[p].lines > limits[kind]}; keep approved_raises; write deterministic; exit 0
  --tighten: for listed p with cur.lines < e.lines and still over limit: e.lines = cur.lines; e.inline_test_mods = min; drop stale; write; exit 0
  --feature-gate X:
      if X == auto: git fetch origin main (fail -> ERROR "fetch failed: network/git auth required at Gate 3b"); base = git merge-base origin/main HEAD (fail -> ERROR)
      print "base: <sha> <commit date (git show -s --format=%cI)>"
      r = featureGate(base, ...); print each fail/info
      r.fail.length ? FAIL exit 1 : PASS exit 0          # gate name "size-ratchet-gate"
  default (T1):
      base = git merge-base origin/main HEAD (no origin/main or shallow (git rev-parse --is-shallow-repository == true) -> ERROR 2)
      baseBaseline = git show <base>:scripts/ci/rust-size-baseline.json (absent at base -> null: first introduction, no raise findings)
      renames = from nameStatusM(base, HEAD)
      f = t1Findings(...)
      for each: console.log(`::warning file=${f.file}::${ghEscape(msg)}`) (warn) ; summary table to stdout + GITHUB_STEP_SUMMARY
      warn mode: marker WARN if f.length else PASS; exit 0
      enforce:   FAIL exit 1 if f.length
catch (any unexpected: unreadable file, git error) -> ERROR exit 2
```
Exit 2 errors are never folded into WARN (NFR-04).

## Baseline generation (Wave 2, after C3 remediation)
`node scripts/ci/check-rust-file-size.js --write-baseline`; run twice → byte-identical; commit. Regenerate if `main` moves before merge.

## Key test scenarios (`test/ratchet.test.js`; in-memory readFn + fixture git repo for feature-gate)
- unlisted prod 501 → WARN exit 0; baselined grown by 1 → WARN; cfg(test) out-of-line mod at 1,001 → test kind WARN; at 999 → no finding.
- FR-41: `#[cfg(all(test, feature="x"))]`, attrs interleaved (`#[cfg(test)] #[allow(..)] mod x;`), `#[path="t/x.rs"]` from `foo.rs` and from `foo/mod.rs`, `tests_foo` module, mod in `macro_rules!` → prod, `cfg(not(test))` → prod.
- malformed baseline → exit 2; shallow clone → exit 2; enforce mode with finding → exit 1.
- feature-gate: created over-limit → 1; grown baselined → 1; same with approved_raises issue → 0; untouched over-limit → 0; pure `git mv` of baselined → 0; split leaving created file over limit → 1; same with approved_raises → 0; bad input → 2; unreachable origin → 2.
- `--write-baseline` twice identical.
