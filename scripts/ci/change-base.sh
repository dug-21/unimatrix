#!/usr/bin/env bash
# Shared change-set logic (nan-031 ADR-002 #6101): main branch name, diff base, allowlist parser,
# classifier and file-name escaping. Source after gate-lib.sh; defines only, runs nothing.
# Also runs on macOS: bash 3.2 (no mapfile, no associative arrays, no expansion of an empty array).
# shellcheck disable=SC2034  # the variables are read by the sourcing scripts

# Plain assignment, so a value in the environment is overwritten. t1-runs.js holds the JS copy.
T1_MAIN=canary/nan-033-main
ZERO_SHA=0000000000000000000000000000000000000000
# Always code, decided before the allowlist is read: the allowlist cannot exempt its own change.
ALWAYS_CODE=('.github/**' 'scripts/ci/**' 'justfile')
# Literal prefixes the allowlist may never match (ADR-003 #6099). Add new top-level code directories.
CODE_ROOTS=('crates/' 'packages/' 'patches/' 'scripts/' '.github/' '.cargo/' 'product/test/')
# These change what a pathspec means.
unset GIT_LITERAL_PATHSPECS GIT_GLOB_PATHSPECS GIT_NOGLOB_PATHSPECS GIT_ICASE_PATHSPECS

# change_names <base> <head> [-- pathspec...]: changed paths, NUL-separated. Redirect to a file:
# a pipe or process substitution would lose the git exit code.
change_names() {
  git diff --name-only --no-renames --no-ext-diff --ignore-submodules=none -z "$@"
}

# change_base <event> <ref> <before>: sets CB_KIND (base | none | unresolved), CB_BASE, CB_REASON.
# Decides no policy; always returns 0.
change_base() {
  local event="${1:-}" ref="${2:-}" before="${3:-}" rc=0
  local sha_re='^([0-9a-f]{40}|[0-9a-f]{64})$'
  CB_KIND=unresolved CB_BASE="" CB_REASON=""
  if [ "$event" = workflow_dispatch ]; then
    CB_KIND=none CB_REASON="workflow_dispatch"
    return 0
  fi
  if [ "$event" = push ] && [ "$ref" = "refs/heads/$T1_MAIN" ]; then
    if [ -z "$before" ] || [ "$before" = "$ZERO_SHA" ]; then
      CB_REASON="no before sha on $T1_MAIN push"; return 0
    fi
    [[ "$before" =~ $sha_re ]] || { CB_REASON="malformed before sha"; return 0; }
    git cat-file -e "$before^{commit}" 2>/dev/null || { CB_REASON="before sha not present"; return 0; }
    git merge-base --is-ancestor "$before" HEAD 2>/dev/null || rc=$?
    case "$rc" in
      0) ;;
      1) CB_REASON="before is not an ancestor of HEAD"; return 0 ;;
      *) CB_REASON="git merge-base failed"; return 0 ;;
    esac
    CB_BASE="$before" CB_REASON="event.before"
  else
    # Branch push, fork PR, local run (no event). The branch's own `before` is ignored.
    git rev-parse --verify -q "refs/remotes/origin/$T1_MAIN" >/dev/null 2>&1 \
      || { CB_REASON="origin/$T1_MAIN unavailable (shallow clone?)"; return 0; }
    CB_BASE="$(git merge-base "refs/remotes/origin/$T1_MAIN" HEAD 2>/dev/null)" || CB_BASE=""
    [ -n "$CB_BASE" ] || { CB_REASON="no merge-base"; return 0; }
    CB_REASON="merge-base with origin/$T1_MAIN"
  fi
  CB_KIND=base
  return 0
}

# read_noncode_patterns <file>: the only allowlist parser. Sets NC_PATTERNS; on failure NC_ERROR
# and returns non-zero. One invalid line invalidates the whole file.
read_noncode_patterns() {
  local LC_ALL=C file="$1" line n=0
  local seg='[A-Za-z0-9._-]+'
  local re_tree="^($seg/)+\\*\\*\$" re_md="^($seg/)+\\*\\.md\$" re_exact="^($seg/)*$seg\\.md\$"
  NC_PATTERNS=() NC_ERROR=""
  if [ ! -f "$file" ] || [ ! -r "$file" ]; then NC_ERROR="unreadable"; return 2; fi
  while IFS= read -r line || [ -n "$line" ]; do
    n=$((n + 1))
    line="${line%$'\r'}"
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line%"${line##*[![:space:]]}"}"
    case "$line" in ''|'#'*) continue ;; esac
    if [[ "$line" =~ $re_tree || "$line" =~ $re_md || "$line" =~ $re_exact ]]; then
      case "/$line/" in
        */./*|*/../*) ;;
        *) NC_PATTERNS+=("$line"); continue ;;
      esac
    fi
    NC_PATTERNS=() NC_ERROR="line $n invalid"
    return 1
  done < "$file"
  [ "${#NC_PATTERNS[@]}" -gt 0 ] || { NC_ERROR="no patterns"; return 2; }
  return 0
}

# esc_path <name>: one safe line, for printing an untrusted file name. Same output as escName
# (gate-lib.js) for valid UTF-8: control characters become \xNN or \uNNNN, then "::" is broken.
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

# count_names <file>: number of NUL-separated names.
count_names() {
  echo "$(($(LC_ALL=C tr -cd '\000' < "$1" | wc -c)))"
}

# read_path_specs <list-file>: sets MP_SPECS (one ":(glob)<line>" per pattern). On failure sets
# MP_REASON and returns non-zero.
read_path_specs() {
  local file="$1" line
  MP_SPECS=() MP_REASON=""
  if [ ! -r "$file" ]; then MP_REASON="path file unreadable"; return 2; fi
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line%"${line##*[![:space:]]}"}"
    case "$line" in ''|'#'*) continue ;; esac
    MP_SPECS+=(":(glob)$line")
  done < "$file"
  [ "${#MP_SPECS[@]}" -gt 0 ] || { MP_REASON="empty path file"; return 2; }
  return 0
}

# match_paths <list-file> <base> <head> <out-file>: did a path of this list change? Run from the repo
# top. Sets MP_KIND (hit | none | error) and MP_REASON; writes the matching paths, NUL-separated, to
# <out-file>. Decides no policy; always returns 0.
match_paths() {
  local list="$1" base="$2" head="$3" out="$4"
  MP_KIND=error
  read_path_specs "$list" || return 0
  change_names "$base" "$head" -- "${MP_SPECS[@]}" > "$out" || { MP_REASON="git diff failed"; return 0; }
  if [ -s "$out" ]; then MP_KIND=hit; else MP_KIND=none; fi
  return 0
}

# classify_range <base> <head> <pattern-file> <out-file>: run from the repo top. Sets CL_KIND
# (empty | always-code | allowlist-bad | code | non-code | error) and CL_REASON; writes the deciding
# paths, NUL-separated, to <out-file>. Callers treat every kind they do not name as code.
classify_range() {
  local base="$1" head="$2" patterns="$3" out="$4" total p specs
  CL_KIND=error CL_REASON="git diff failed"
  change_names "$base" "$head" -- > "$out" || return 0
  if [ ! -s "$out" ]; then CL_KIND=empty CL_REASON="empty diff"; return 0; fi
  total="$(count_names "$out")"

  specs=()
  for p in "${ALWAYS_CODE[@]}"; do specs+=(":(glob)$p"); done
  change_names "$base" "$head" -- "${specs[@]}" > "$out" || return 0
  if [ -s "$out" ]; then CL_KIND=always-code CL_REASON="always-code path changed"; return 0; fi

  if ! read_noncode_patterns "$patterns"; then
    change_names "$base" "$head" -- > "$out" || return 0
    CL_KIND=allowlist-bad CL_REASON="allowlist $NC_ERROR"
    return 0
  fi

  specs=(.)
  for p in "${NC_PATTERNS[@]}"; do specs+=(":(exclude,glob)$p"); done
  change_names "$base" "$head" -- "${specs[@]}" > "$out" || return 0
  if [ -s "$out" ]; then
    CL_KIND=code CL_REASON="$(count_names "$out") code path(s)"
  else
    CL_KIND=non-code CL_REASON="all $total path(s) allowlisted"
  fi
  return 0
}
