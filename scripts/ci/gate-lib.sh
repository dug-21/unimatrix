#!/usr/bin/env bash
# Shared T1 gate result contract (ADR-010): last stdout line is
# "T1-GATE <gate> <PASS|WARN|FAIL|ERROR> [check] [detail]"; exit 0 PASS/WARN, 1 FAIL, 2 ERROR.
# Exit 3 SCOPE-SKIP belongs to the Node readers t1-evidence and t1-macos-status; no bash gate uses it.
# Sourced by every bash gate script under scripts/ci/.

_gate_line() {
  local gate="$1" verdict="$2"; shift 2
  local rest="$*"
  if [ -n "$rest" ]; then
    echo "T1-GATE $gate $verdict $rest"
  else
    echo "T1-GATE $gate $verdict"
  fi
}

gate_pass()  { local g="$1"; shift; _gate_line "$g" PASS "$@"; exit 0; }
gate_warn()  { local g="$1"; shift; _gate_line "$g" WARN "$@"; exit 0; }
gate_fail()  { local g="$1"; shift; _gate_line "$g" FAIL "$@"; exit 1; }
gate_error() { local g="$1"; shift; _gate_line "$g" ERROR "$@"; exit 2; }

# need_cmd <gate> <cmd>: missing prerequisite is an ERROR, never a skip.
need_cmd() {
  command -v "$2" >/dev/null 2>&1 || gate_error "$1" prereq "missing $2"
}

# gh_escape <text>: break "::" so printed text cannot inject workflow commands (R-24).
gh_escape() {
  printf '%s' "$*" | sed 's/::/:\xE2\x80\x8B:/g'
}

# annotate <level> <file> <msg>: GitHub annotation with escaped file and message.
annotate() {
  echo "::$1 file=$(gh_escape "$2")::$(gh_escape "$3")"
}

# workspace_version: first version = "x" inside [workspace.package] of Cargo.toml.
workspace_version() {
  local root
  root="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
  awk '
    /^\[/ { in_ws = ($0 == "[workspace.package]") ; next }
    in_ws && /^[[:space:]]*version[[:space:]]*=/ {
      if (match($0, /"[^"]*"/)) { print substr($0, RSTART + 1, RLENGTH - 2); exit }
    }
  ' "$root/Cargo.toml"
}
