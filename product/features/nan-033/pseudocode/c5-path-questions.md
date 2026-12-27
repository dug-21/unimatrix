# C5 — Path questions

Files: `scripts/ci/change-base.sh`, `t1-paths.sh` (new), `negative-proof-scope.sh`, `t1-range.sh` (comment), `rust-cache-paths.txt` (new). ADR-004 #6278, ADR-005 #6309.

## Purpose

One answer to "did a path of this list change between these two commits?". The allowlist parser and `classify_range` do not change.

## `change-base.sh`: two functions (bash 3.2, no expansion of an empty array)

```
# read_path_specs <list-file>: sets MP_SPECS (":(glob)<line>" each) and, on failure, MP_REASON.
read_path_specs(file):
  MP_SPECS=() MP_REASON=""
  not a readable file -> MP_REASON="path file unreadable"; return 2
  for each line (last one may lack a newline): strip CR and surrounding whitespace as read_noncode_patterns does,
    skip blank and '#' lines, append ":(glob)$line"
  no entry -> MP_REASON="empty path file"; return 2

# match_paths <list-file> <base> <head> <out-file>: run from the repo top. Sets MP_KIND (hit | none | error)
# and MP_REASON; writes the matching paths, NUL-separated, to <out-file>. Always returns 0.
match_paths(list, base, head, out):
  MP_KIND=error
  read_path_specs "$list" || return 0
  change_names "$base" "$head" -- "${MP_SPECS[@]}" > "$out" || { MP_REASON="git diff failed"; return 0; }
  if [ -s "$out" ]; then MP_KIND=hit; else MP_KIND=none; fi
```

`read_path_specs` is separate because `negative-proof-scope.sh` must report a bad list before it looks at the base, as it does today.

## `negative-proof-scope.sh`

```
top, cd: unchanged
read_path_specs "$P" || fail_safe "$MP_REASON"          # "path file unreadable" | "empty path file", as today
event policy and change_base: unchanged
tmp = mktemp, removed by an EXIT trap                    || fail_safe "mktemp failed"
match_paths "$P" "$base" HEAD "$tmp"
case MP_KIND: error -> fail_safe "$MP_REASON"
print base, "patterns:" and MP_SPECS: unchanged lines
none -> emit false "0 machinery paths", same marker, exit 0
hit  -> for each NUL-separated name: "  path: $(esc_path name)"; n = count_names
        emit true "$n machinery paths", same marker, exit 0
*    -> fail_safe "unexpected match result"
```

Outputs, reasons, markers and policy stay as they are. Names that git quotes today are printed by `esc_path` from the raw name instead (D-040): only those `path:` lines may differ.

## `t1-paths.sh <list-name> <base> <head>` (new, internal)

```
header: internal to t1-source-io.js; no recipe or workflow calls it. Prints NUL-separated hit=true|false, then the
        matching paths, raw. Exit 0, or 2 on error. Uses the list of <head>.
set -uo pipefail; source gate-lib.sh, change-base.sh; G=t1-paths; EXIT trap for tmp

[ $# -eq 3 ]                                               || gate_error args
case "$1" in negative-proof-paths.txt|rust-cache-paths.txt) ;; *) gate_error args "unknown list" ;; esac
top = git rev-parse --show-toplevel; cd                     || gate_error git
for sha in "$2" "$3": ^[0-9a-f]{40}$ || gate_error args; git cat-file -e "$sha^{commit}" || gate_error git
tmp = mktemp -d                                             || gate_error mktemp
git show "$3:scripts/ci/$1" > "$tmp/list"                   || gate_error list "cannot read the list"
match_paths "$tmp/list" "$2" "$3" "$tmp/paths"
case MP_KIND:
  none) printf 'hit=false\0' ;;
  hit)  printf 'hit=true\0'; cat "$tmp/paths" || gate_error output ;;
  *)    gate_error G list "$MP_REASON"
exit 0
```

A missing list is an error here, unlike the allowlist in `t1-range.sh`: "not touched" must never come from a failure.

## `t1-range.sh`

Header comment only: "Internal to t1-main-status.js and t1-source-io.js (nan-033 ADR-002 #6308): no recipe or workflow may call it. Its SHAs come only from GitHub's run list and the commit under test."

## `rust-cache-paths.txt` (new)

```
# Inputs of the cache keys that main saves (nan-033 ADR-005 #6309). A push to main that touches one runs T1 in
# full. One git :(glob) pattern per line. Derived from Swatinem/rust-cache v2.9.3 (d1527c8f); the last line is the
# model cache key (t1-provision). Raising the action's version: read its key rules again first.
**/Cargo.toml
**/Cargo.lock
**/.cargo/**
**/rust-toolchain
**/rust-toolchain.toml
justfile
.github/workflows/t1-jobs.yml
.github/actions/**
scripts/ci/ci-env.sh
scripts/ci/model.lock
```

## Error handling

`match_paths` reports, callers decide: `negative-proof-scope.sh` says `run=true`; `t1-paths.sh` exits 2, which is a full run in the lookup and exit 2 in a reader.

## Key test scenarios

- All `NP-*` cases of `scope.test.js` pass unchanged; same output for hit, none, empty list, unreadable list, git error.
- `t1-paths.sh`: hit, none, equal commits, root-level and nested `Cargo.toml`, rename out of a listed path (both sides count), file name with a newline.
- Exit 2: unknown list name, a path as list name, `HEAD`, short or unknown SHA, list missing in `<head>`, comment-only list.
- `change-base.sh` still parses under bash 3.2 rules (existing macOS leg).
