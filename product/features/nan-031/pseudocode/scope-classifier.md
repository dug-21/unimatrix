# C1 scope-classifier (bash)

**Purpose:** choose the diff base, classify the change set, emit `code`, `base`, `reason`. ADR-002 (#6101), FR-01 to FR-10.

Files: `scripts/ci/change-base.sh` (new, sourced), `scripts/ci/t1-scope.sh` (new), `scripts/ci/noncode-paths.txt` (new), `scripts/ci/negative-proof-scope.sh`, `scripts/ci/ci-pr.sh`, `scripts/ci/test/scope.test.js`. Recipe: `t1-scope` (`[linux]`).

## change-base.sh

Sourced after `gate-lib.sh`. Sets constants and functions, runs nothing. bash 3.2.

```
T1_MAIN=main                       # plain assignment: an environment value is overwritten
ZERO_SHA=0000...0 (40)
ALWAYS_CODE=('.github/**' 'scripts/ci/**' 'justfile')
CODE_ROOTS=('crates/' 'packages/' 'patches/' 'scripts/' '.github/' '.cargo/' 'product/test/')
unset GIT_LITERAL_PATHSPECS GIT_GLOB_PATHSPECS GIT_NOGLOB_PATHSPECS GIT_ICASE_PATHSPECS
      # these change what a pathspec means

DIFF = git diff --name-only --no-renames --no-ext-diff --ignore-submodules=none -z
```

### change_base <event> <ref> <before>

Decides no policy. Always returns 0; the result is in the variables.

```
CB_KIND=unresolved CB_BASE= CB_REASON=
if event == workflow_dispatch:
    CB_KIND=none; CB_REASON="workflow_dispatch"; return
if event == push and ref == refs/heads/$T1_MAIN:
    before empty or ZERO_SHA            -> CB_REASON="no before sha on $T1_MAIN push"; return
    before not 40 (or 64) hex           -> CB_REASON="malformed before sha"; return
    git cat-file -e "$before^{commit}"  fails -> CB_REASON="before sha not present"; return
    git merge-base --is-ancestor before HEAD:
        rc 0 -> continue
        rc 1 -> CB_REASON="before is not an ancestor of HEAD"; return
        else -> CB_REASON="git merge-base failed"; return
    CB_BASE = before
else:                                   # branch push, fork PR, local run (no event)
    git rev-parse --verify -q refs/remotes/origin/$T1_MAIN fails
                                        -> CB_REASON="origin/$T1_MAIN unavailable (shallow clone?)"; return
    CB_BASE = git merge-base origin/$T1_MAIN HEAD
        fails or empty                  -> CB_BASE=; CB_REASON="no merge-base"; return
CB_KIND=base; CB_REASON="..."           # "merge-base with origin/<main>" or "event.before"
```

Keep the reason texts `origin/main unavailable`, `no merge-base`, `no before sha`: existing tests match them.

### read_noncode_patterns <file>

The only parser. Sets `NC_PATTERNS` (array) and, on failure, `NC_ERROR`.

```
local LC_ALL=C                          # so A-Z a-z are byte ranges
NC_PATTERNS=(); NC_ERROR=
file not a readable regular file (missing included) -> NC_ERROR="unreadable"; return 2
SEG='[A-Za-z0-9._-]+'
n=0
for each line, including a last line without newline:
    n++
    strip one trailing CR, then surrounding whitespace
    empty or starts with '#' -> continue
    valid if it matches one of
        ^(SEG/)+\*\*$        ^(SEG/)+\*\.md$        ^(SEG/)*SEG\.md$
      and no segment of it is '.' or '..'           # test "/$line/" against */./* and */../*
    not valid -> NC_PATTERNS=(); NC_ERROR="line $n invalid"; return 1
    append line
no patterns (empty or only comments) -> NC_ERROR="no patterns"; return 2
return 0
```

Three reasons, no more: ARCH 4 and FR-04 require only that each case is code, and the line number for an invalid line. The `t1-scope` reasons are `allowlist unreadable`, `allowlist no patterns` and `allowlist line <n> invalid`.

Keep the regexes in variables: bash 3.2 treats a quoted regex as a literal.

### esc_path <name>

Prints one line and gives **the same output as `escName`** (C3) for any valid UTF-8 text:

| Character | Printed as |
|---|---|
| U+0001 to U+001F, U+007F | `\xNN`, 2 lower-case hex digits |
| U+0080 to U+009F, U+2028, U+2029 | `\uNNNN`, 4 lower-case hex digits |
| everything else, including spaces, quotes, backslash and non-ASCII | unchanged |

Then `gh_escape`, which breaks `::`. Not `printf %q`: it rewrites plain names (`a b.md` becomes `a\ b.md`).

```bash
esc_path() {
  local LC_ALL=C s="$1" out="" c h i=0 n
  n=${#s}
  while [ "$i" -lt "$n" ]; do
    c="${s:$i:1}"
    case "$c" in
      [$'\001'-$'\037']|$'\177') printf -v h '\\x%02x' "'$c"; out="$out$h" ;;
      $'\302')
        case "${s:$((i+1)):1}" in
          [$'\200'-$'\237'])
            printf -v h '%d' "'${s:$((i+1)):1}"; printf -v h '\\u%04x' "$((h & 255))"
            out="$out$h"; i=$((i+1)) ;;
          *) out="$out$c" ;;
        esac ;;
      $'\342')
        case "${s:$((i+1)):2}" in
          $'\200\250') out="$out\\u2028"; i=$((i+2)) ;;
          $'\200\251') out="$out\\u2029"; i=$((i+2)) ;;
          *) out="$out$c" ;;
        esac ;;
      *) out="$out$c" ;;
    esac
    i=$((i+1))
  done
  gh_escape "$out"
}
```

Given as code because the byte handling is exact. Run against the JS rule on bash 5.2 (173 names, three locales, no difference). The same loop, without `gh_escape`, gave the expected text on bash 3.2.57 for every ASCII character and the Unicode cases.

Invalid UTF-8 is outside the parity rule: bash keeps the raw bytes, JS has already decoded them to U+FFFD.

### classify_range <base> <head> <pattern-file> <out-file>

The rules shared by `t1-scope.sh` and `t1-range.sh`. Current directory must be the repo top. Writes deciding paths, NUL-separated, to `<out-file>`.

```
CL_KIND = empty | always-code | allowlist-bad | code | non-code | error ; CL_REASON
all = DIFF base head                    -> temp file; git rc != 0 -> error "git diff failed"
all is empty                            -> empty "empty diff"
hits = DIFF base head -- ':(glob)<each ALWAYS_CODE>'
    rc != 0 -> error; non-empty -> always-code "always-code path changed"; out = hits; return
read_noncode_patterns file fails        -> allowlist-bad "allowlist <NC_ERROR>"; out = all; return
left = DIFF base head -- . ':(exclude,glob)<each pattern>'
    rc != 0 -> error
    non-empty -> code "<n> code path(s)"; out = left
    empty     -> non-code "all <n> path(s) allowlisted"
```

Never use process substitution or a pipe for the diff: the git exit code is lost. Every caller treats every kind except its named exceptions as code.

## t1-scope.sh

```
set -uo pipefail; source gate-lib.sh, change-base.sh

emit(code, base, reason, kind-of-marker):
    # reason is fixed text built above; it never contains a file name
    print "code=..", "base=..", "reason=.."
    if GITHUB_OUTPUT set: append the three lines; append fails -> gate_error t1-scope output
    print deciding paths as "  path: <esc_path>" (first 50, then "... and N more")
    gate_pass t1-scope "code=<code> base=<base> reason=<reason>"

code_out(reason): emit true <CB_BASE or none> reason

cd to git top level                     fails -> code_out "not a git work tree"
if no T1_EVENT and git status --porcelain is non-empty:
    print "note: uncommitted changes are not classified"
change_base "$T1_EVENT" "$T1_REF" "$T1_BEFORE"
CB_KIND != base                         -> code_out CB_REASON
mktemp fails                            -> code_out "mktemp failed"
classify_range CB_BASE HEAD scripts/ci/noncode-paths.txt out
CL_KIND == non-code                     -> emit false
otherwise                               -> emit true, CL_REASON
```

- Exit 0 for every classification error (FR-15). Exit 2 only when outputs cannot be written: a missing `code` is red in the verdict.
- `base` is `none` when `CB_KIND` is not `base`.

## noncode-paths.txt

The 22 lines of SCOPE Background 1, one per line, with a `#` header stating the three valid forms. No other line.

## negative-proof-scope.sh

Keep its output, markers, path file and that file's parser. Replace only the base block:

```
source change-base.sh
ev=NP_EVENT
[ ev == workflow_dispatch ] && ev=""    # own policy: dispatch diffs against the merge-base; no-op on main
change_base "$ev" "$NP_REF" "$NP_BEFORE"
CB_KIND != base -> fail_safe CB_REASON  # run=true. Non-ancestor before now runs (D-030)
base=CB_BASE
```

The empty diff stays `run=false`. State both policies in a comment so nobody merges them with `t1-scope`.

## ci-pr.sh

Add `t1-scope` to `GATES` after `tools-check`, and print `t1-scope is information only: ci-pr runs every gate regardless`. Its row shows `code=`. `one-method-guard` stays in the list. Exit codes stay 0/1/2. Update the `NOT RUN LOCALLY` text: macOS cells now come from `just t1-macos-status`.

## Errors

| Failure | Result |
|---|---|
| Any git, base or allowlist problem | `code=true`, reason logged, exit 0 |
| Cannot write `$GITHUB_OUTPUT` | exit 2, scope job red |

## Key test scenarios (extend `scope.test.js`)

- One fixture per row of ARCH 4, run through both callers with each caller's own expectation. NP-S1 to NP-S11 stay green; only the non-ancestor case changes.
- Every SCOPE B1 code path is code, alone and mixed. Each allowlist line has a positive case; `product/*.md` does not match `product/test/infra-001/USAGE-PROTOCOL.md`.
- Every invalid form: `.`, `*`, `**`, `/`, `**/*.md`, `:(top)x`, `crates`, `crates/`, `../x/**`, trailing comment. Blank, whitespace-only, CRLF and comment lines are skipped.
- Allowlist edited to cover `scripts/**`: still code. Always-code change with a broken allowlist: the reason is always-code.
- `esc_path` and `escName` over one shared table of names: identical output, plain names unchanged.
- Rename out of `crates/`, deletion only, mode change only, submodule or symlink change; names with newline plus `code=false`, `T1-GATE`, `$(..)`, leading `:` or `-`, non-UTF-8.
- `T1_MAIN` in the environment has no effect. A main name with a slash works.
- The real allowlist matches no tracked file under `CODE_ROOTS`.
- Pinning case (lands in step 3 with C2 and C5, when all four places exist): the four places name `main`; both `group` and `cancel-in-progress` are checked in each `concurrency` block. The expected name is one constant in this one file.
