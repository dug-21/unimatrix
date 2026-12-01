# C10 — cargo-deny — ADR-013 #5994

## Purpose
Three independently reported checks (advisories, bans, licenses), each with its own warn/deny mode; findings vs tool errors classified from JSON output.

## Files
`scripts/ci/deny.toml`, `scripts/ci/deny.sh` (~60), `scripts/ci/deny-classify.js` (~90, pure `classify()` exported).

## deny.toml (cargo-deny 0.21 schema; config path is not repo root)
```toml
[graph]
all-features = true
[advisories]
version = 2
yanked = "warn"
[bans]
multiple-versions = "allow"      # no ban policy yet; canary 13 adds a deny entry temporarily
deny = []
[licenses]
version = 2
allow = [ <every license present today; derive from `cargo deny list` at delivery> ]
confidence-threshold = 0.8
[sources]
unknown-registry = "warn"
unknown-git = "warn"
```
`patches/` path deps: confirm they are not flagged; if they are, add `[licenses] private = { ignore = true }` or explicit exceptions with comments. The `allow` list is an inventory of today, not a policy decision (warn-only anyway).

## deny.sh <adv_mode> <bans_mode> <lic_mode>
```
source gate-lib.sh
cargo deny --version >/dev/null 2>&1 || gate_error deny prereq "cargo-deny missing"
for m in "$@": case m in warn|deny) ;; *) gate_error deny args "mode '$m'";; esac
modes=(advisories:$1 bans:$2 licenses:$3); worst=0
for pair: check=${pair%%:*}; mode=${pair#*:}
   cargo deny --format json --log-level warn check --config scripts/ci/deny.toml "$check" > $T1_OUT/deny-$check.json 2> $T1_OUT/deny-$check.err; rc=$?
   node scripts/ci/deny-classify.js "$check" "$mode" "$rc" $T1_OUT/deny-$check.json $T1_OUT/deny-$check.err; c=$?
   (classifier prints annotations + "T1-GATE deny-<check> <RESULT> ...")
   worst = precedence(worst, c)           # 2 > 1 > 0
exit worst
```
Per-check markers appear on separate lines; overall exit is the worst. The final marker line is `T1-GATE deny <PASS|WARN|FAIL|ERROR> advisories=<r> bans=<r> licenses=<r>` so the "last line" contract holds while `ci-pr` also scrapes the three `deny-*` lines.

## deny-classify.js
cargo-deny `--format json` writes one JSON object per line on **stderr** (diagnostics) — verify stream at implementation and read whichever file holds them.
```
classify({check, mode, rc, lines}):
  diags = lines.map(JSON.parse, skip non-JSON).filter(d => d.type == "diagnostic")
  findings = diags.filter(d => d.fields.severity in ["error","warning"] && d.fields.code is a check code (not a config/parse code))
  toolErrors = diags with codes for config/parse failures, or any "failed to fetch advisory database" message; any non-JSON fatal line on stderr when rc != 0
  if toolErrors.length                      -> ERROR exit 2
  if rc != 0 and findings.length == 0       -> ERROR exit 2 "non-zero exit with no diagnostics"
  if findings.length == 0                   -> PASS 0
  for f: "::warning::" or "::error::" + ghEscape(`${check}: ${f.fields.code} ${f.fields.message}`)
  mode == warn                              -> WARN exit 0
  mode == deny                              -> FAIL exit 1
```
Implementer builds the code→class table from a real run (advisories: `vulnerability`, `unmaintained`, `unsound`, `yanked`; bans: `banned`, `duplicate`, ...; licenses: `rejected`, `unlicensed`, ...); unknown codes on a non-zero exit with severity error are findings, unknown codes with rc!=0 and no message fields are ERROR.

## Key test scenarios (`test/deny.test.js`)
- diagnostics present, warn → WARN 0; deny → FAIL 1.
- rc 1, no diagnostics → ERROR 2; DB fetch failure line → ERROR 2; config parse error → ERROR 2; rc 0 no diags → PASS.
- GH-RUN: three `T1-GATE deny-<check>` markers, job green. Canary 13: ban a present crate → `deny-bans` WARN, green.
