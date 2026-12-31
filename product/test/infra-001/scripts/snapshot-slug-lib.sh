#!/usr/bin/env bash
# snapshot-slug-lib.sh (vnc-051): `snapshot --slug` in the shipped image, whose user, umask, HOME
# and missing shell exist nowhere else. SOURCED by docker-http-posture-smoke.sh; it only DEFINES
# functions and sources snapshot-slug-cases-lib.sh, which holds the cases. The parent provides $IMAGE, $TMP, $REPO_ROOT, log(), fail() and vol(), and
# gate-credentials-lib.sh.
#
# The gate has its own container, volume and port, because it stops the server and changes
# owners. Volumes only: the Docker daemon may not see the paths of this machine.
#
# The parent's cleanup trap reads $VOL, $CNAME, $PORT and $TMP. A function that needs other
# values runs in a subshell, `f() ( ... )`: a `local` would still be visible to the trap if the
# script exits in that function, and the trap would then remove the wrong volume.

# shellcheck source=product/test/infra-001/scripts/snapshot-slug-cases-lib.sh
. "$(dirname "${BASH_SOURCE[0]}")/snapshot-slug-cases-lib.sh"

SNAP_CNAME="uni-snap-$$"
SNAP_VOL="uni-snap-data-$$"
SNAP_PORT=18445
SNAP_BASE=/data/.unimatrix
SNAP_STORE="$SNAP_BASE/acme"
SNAP_ARCHIVE=/data/archive
SNAP_RUNNING=0                       # 1: use `docker exec` in the server, 0: a one-off container
SNAP_SLUG=acme
SNAP_PROJECT="--project-dir /data"   # split into words; empty: leave the flag out
SNAP_MARKER=s-snap-marker            # session ID that the server writes to acme
SNAP_CHECKS=("slug and store" "caller is the server's user" "vector directory"
  "index files are regular files" "store protection" "archive permissions" "free space")

# --- Access to the volume and the server ---

# snap_look <cmd..>: read-only. snap_change <cmd..>: every write.
snap_look() ( VOL="$SNAP_VOL"; vol "$@" )
snap_change() { docker run --rm -v "$SNAP_VOL:/data" busybox "$@"; }
# snap_client <function> <args..>: a function of the credentials library, on this server.
snap_client() ( CNAME="$SNAP_CNAME" PORT="$SNAP_PORT" TMP="$TMP/snap"; "$@" )

# Names, link targets, owners, modes and checksums under /data. The server owns -wal and -shm,
# and while it runs it may write to its databases at any time.
snap_tree() {
  local skip='*-shm'
  [ "$SNAP_RUNNING" = 0 ] || skip=unimatrix.db
  # shellcheck disable=SC2016  # expanded by the busybox shell
  snap_look sh -c '
    find /data ! -name "*-wal" ! -name "*-shm" -exec stat -c "%N %u:%g %a" {} + | sort
    find /data -type f ! -name "*-wal" ! -name "*-shm" ! -name "$1" -exec sha256sum {} + | sort
  ' sh "$skip"
}

# snap_do <docker flags..> -- <unimatrix args..>: status in SNAP_RC, output in snap.out, snap.err.
snap_do() {
  local flags=()
  while [ "$1" != -- ]; do flags+=("$1"); shift; done
  shift
  SNAP_RC=0
  if [ "$SNAP_RUNNING" = 1 ]; then
    docker exec "${flags[@]}" "$SNAP_CNAME" unimatrix "$@"
  else
    docker run --rm "${flags[@]}" -v "$SNAP_VOL:/data" "$IMAGE" "$@"
  fi >"$TMP/snap.out" 2>"$TMP/snap.err" || SNAP_RC=$?
}

# snap_shot <docker flags..> -- <snapshot flags..>
snap_shot() {
  local flags=()
  while [ "$1" != -- ]; do flags+=("$1"); shift; done
  shift
  # shellcheck disable=SC2086
  snap_do "${flags[@]}" -- $SNAP_PROJECT snapshot --slug "$SNAP_SLUG" "$@"
}

# snap_fail <text>: fail, with the output of the last command. No command here prints a token.
snap_fail() {
  { echo "---- stdout (exit $SNAP_RC) ----"; cat "$TMP/snap.out"
    echo "---- stderr ----"; cat "$TMP/snap.err"; echo "----"; } >&2
  fail "$1"
}

# --- Expectations ---

snap_says() { grep -qF -- "$2" "$TMP/snap.$1" || snap_fail "$3: std$1 does not contain: $2"; }
snap_says_not() { ! grep -qF -- "$1" "$TMP/snap.err" || snap_fail "$2: stderr must not contain: $1"; }

# snap_unchanged <tree before> <what>
snap_unchanged() {
  local now
  now="$(snap_tree)" || fail "$2: cannot list the volume"
  [ -n "$now" ] || fail "$2: the listing of the volume is empty"
  [ "$now" = "$1" ] && return
  diff <(printf '%s\n' "$1") <(printf '%s\n' "$now") >&2 || true
  snap_fail "$2: the command changed the volume"
}

# snap_accepted <what>: the last command took a snapshot, now in SNAP_PATH.
snap_accepted() {
  local marker="" wrong
  [ "$SNAP_RC" -eq 0 ] || snap_fail "$1: exit $SNAP_RC, expected 0"
  SNAP_PATH="$(cat "$TMP/snap.out")"
  [ "$(wc -l <"$TMP/snap.out")" -eq 1 ] || snap_fail "$1: stdout is not exactly one line"
  [[ "$SNAP_PATH" =~ ^$SNAP_ARCHIVE/$SNAP_SLUG/[0-9]{8}T[0-9]{6}\.[0-9]{3}Z$ ]] \
    || snap_fail "$1: stdout is not a snapshot path under $SNAP_ARCHIVE/$SNAP_SLUG/"
  [ "$SNAP_SLUG" != acme ] || marker="$SNAP_MARKER"
  # shellcheck disable=SC2016
  wrong="$(snap_look sh -c '
    [ -d "$1/vector" ] || echo "vector/ is missing"
    [ -f "$1/unimatrix.db" ] || echo "unimatrix.db is missing"
    [ -z "$2" ] || grep -q "$2" "$1/unimatrix.db" \
      || echo "the copy does not hold the session that the server wrote"
  ' snapshot "$SNAP_PATH" "$marker")" || fail "$1: cannot look at $SNAP_PATH"
  [ -z "$wrong" ] || snap_fail "$1: $wrong"
}

# expect_ok <what> [docker flags..]
expect_ok() {
  local what="$1"; shift
  snap_shot "$@" --
  snap_accepted "$what"
}

# snap_dry_accepted <what>: the last command was an accepted dry run.
snap_dry_accepted() {
  local check
  [ "$SNAP_RC" -eq 0 ] || snap_fail "$1: exit $SNAP_RC, expected 0"
  for check in "Dry run: nothing was written." "source store:  $SNAP_BASE/$SNAP_SLUG" \
    "archive:       $SNAP_ARCHIVE" "snapshot:      $SNAP_ARCHIVE/$SNAP_SLUG/" \
    "a real run uses its own timestamp" "copy the database to unimatrix.db (0600)" "rename "; do
    snap_says out "$check" "$1"
  done
  for check in "${SNAP_CHECKS[@]}"; do snap_says out "  ok       $check" "$1"; done
}

# expect_dry_ok <what> [docker flags..]
expect_dry_ok() {
  local what="$1" before; shift
  before="$(snap_tree)" || fail "$what: cannot list the volume"
  snap_shot "$@" -- --dry-run
  snap_dry_accepted "$what"
  snap_unchanged "$before" "$what"
}

# expect_refused <what> <docker flags, one string> <text in stderr..>: the real run, then the
# dry run, refuse for the same reason and change nothing. Leaves the output of the dry run.
expect_refused() {
  local what="$1" flags=() before text reason; read -ra flags <<<"$2"; shift 2
  before="$(snap_tree)" || fail "$what: cannot list the volume"
  snap_shot "${flags[@]}" --
  [ "$SNAP_RC" -eq 1 ] || snap_fail "$what: exit $SNAP_RC, expected the refusal (1)"
  [ ! -s "$TMP/snap.out" ] || snap_fail "$what: a refused run wrote to stdout"
  for text in "$@"; do snap_says err "$text" "$what"; done
  [ "$(tail -n 1 "$TMP/snap.err")" = "  nothing was written" ] \
    || snap_fail "$what: the last line is not 'nothing was written'"
  snap_unchanged "$before" "$what"
  reason="$(grep -m 1 '^Error: ' "$TMP/snap.err")" || snap_fail "$what: no line with the error"

  snap_shot "${flags[@]}" -- --dry-run
  [ "$SNAP_RC" -eq 1 ] || snap_fail "$what (dry run): exit $SNAP_RC, expected the refusal (1)"
  snap_says err "$reason" "$what (dry run)"
  snap_says out "  refused  " "$what (dry run)"
  # D-090: the permissions of a refused caller say nothing about the server's user.
  ! grep -qF "  refused  caller is" "$TMP/snap.out" \
    || snap_says out "  not determined  archive permissions" "$what (dry run)"
  snap_unchanged "$before" "$what (dry run)"
}

# For the default user and for root.
both_refused() {
  local what="$1"; shift
  expect_refused "$what, default user" "" "$@"
  expect_refused "$what, root" "-u 0" "$@"
}
both_ok() { expect_ok "$1, default user"; expect_ok "$1, root" -u 0; }

# printed_repair <what> <command..>: the last refusal prints exactly these commands for a
# container (without the directory). Run them as printed, with the volume for <mount>.
printed_repair() {
  local what="$1" line lines=() want; shift
  mapfile -t lines < <(sed -n 's/^ *for a container: *//p' "$TMP/snap.err")
  [ "${#lines[@]}" -eq $# ] || snap_fail "$what: ${#lines[@]} printed repair commands, expected $#"
  for line in "${lines[@]}"; do
    want="docker run --rm -v <mount>:/data busybox $1 "; shift
    [[ "$line" == "$want"* ]] || snap_fail "$what: the printed repair is not: $want"
    bash -c "${line//<mount>/$SNAP_VOL}" || snap_fail "$what: the printed repair failed: $line"
  done
}
no_repair() {
  snap_says_not "chown" "$1"
  snap_says_not "chmod" "$1"
}

# doc_command <name> [directory] [timestamp]: run a marked block of docs/client-setup.md as it
# is written there, with values for the placeholders. The output goes where snap_do puts it.
doc_command() {
  local text placeholder='<[a-z-]+>'
  text="$(awk -v mark="<!-- smoke:$1 -->" '
    $0 == mark { found = 1; next }
    found && /^```/ { if (open) exit; open = 1; next }
    found && open { print }
  ' "${SNAP_DOC:-$REPO_ROOT/docs/client-setup.md}")" || fail "AC-23: cannot read docs/client-setup.md"
  [ -n "$text" ] || fail "AC-23: docs/client-setup.md has no block smoke:$1"
  text="${text//<container>/$SNAP_CNAME}"; text="${text//<volume>/$SNAP_VOL}"
  text="${text//<slug>/$SNAP_SLUG}"
  text="${text//<directory>/${2:-}}"; text="${text//<timestamp>/${3:-}}"
  [[ ! "$text" =~ $placeholder ]] || fail "AC-23: unknown placeholder in smoke:$1: ${BASH_REMATCH[0]}"
  SNAP_RC=0
  bash -ec "$text" >"$TMP/snap.out" 2>"$TMP/snap.err" || SNAP_RC=$?
}
doc_repair() { doc_command "$@"; [ "$SNAP_RC" -eq 0 ] || snap_fail "AC-23: smoke:$1 failed"; }

# snap_private <what>: everything in the archive belongs to the server's user, and is private.
snap_private() {
  local wrong
  wrong="$(snap_look find "$SNAP_ARCHIVE" \( -type f ! -perm 600 \) -o \( -type d ! -perm 700 \) \
    -o ! -type f ! -type d)" || fail "$1: cannot list the archive"
  [ -z "$wrong" ] || fail "$1: not a 0600 file or 0700 directory: $wrong"
  wrong="$(snap_look find "$SNAP_ARCHIVE" ! -user 65532 -o ! -group 65532)" || fail "$1: cannot list the archive"
  [ -z "$wrong" ] || fail "$1: not owned by 65532:65532: $wrong"
}

# --- The server ---

# Wait for one more "active" line in the log than after the last start.
snap_wait_active() {
  local deadline count; deadline=$(( $(date +%s) + 90 ))
  while :; do
    docker logs "$SNAP_CNAME" >"$TMP/snap.log" 2>&1 || fail "snapshot gate: docker logs failed"
    count="$(grep -c "HTTP transport active" "$TMP/snap.log" || true)"
    [ "$count" -le "${SNAP_ACTIVE:-0}" ] || break
    [ "$(date +%s)" -le "$deadline" ] || fail "$1: the server did not become active"
    sleep 1
  done
  SNAP_ACTIVE="$count"; SNAP_RUNNING=1
}
snap_stop() { docker stop "$SNAP_CNAME" >/dev/null || fail "snapshot gate: cannot stop the server"; SNAP_RUNNING=0; }

# snap_write <session> <what>: the server accepts a session for acme, and it reaches the store.
snap_write() {
  local code deadline; deadline=$(( $(date +%s) + 20 ))
  code="$(snap_client observe_status acme "$SNAP_TOKEN" "$1")"
  [ "$code" = 204 ] || fail "$2: the server answered HTTP $code to a write (expected 204)"
  # shellcheck disable=SC2016
  until snap_look sh -c 'cat "$1"/unimatrix.db* | grep -q "$2"' sh "$SNAP_STORE" "$1"; do
    [ "$(date +%s)" -le "$deadline" ] || fail "$2: the write did not reach the store"
    sleep 1
  done
}

snap_boot() {
  local slug
  mkdir -p "$TMP/snap"
  docker volume create "$SNAP_VOL" >/dev/null
  docker run -d --name "$SNAP_CNAME" -v "$SNAP_VOL:/data" -p "$SNAP_PORT:8443" \
    -e UNIMATRIX_PUBLIC_URL="https://localhost:$SNAP_PORT" "$IMAGE" >/dev/null
  snap_wait_active "first boot"
  for slug in acme beta; do
    docker run --rm -v "$SNAP_VOL:/data" "$IMAGE" --project-dir /data project register "$slug" \
      >/dev/null 2>&1 || fail "snapshot gate: project register $slug failed"
  done
  docker restart "$SNAP_CNAME" >/dev/null
  snap_wait_active "restart with two projects"
  # shellcheck disable=SC2016
  SNAP_HASH="$(snap_look sh -c 'for d in "$1"/*; do [ ! -f "$d/token" ] || echo "$d"; done' sh "$SNAP_BASE")"
  [ -n "$SNAP_HASH" ] || fail "snapshot gate: no hash directory"
  snap_look cat "$SNAP_HASH/tls/cert.pem" >"$TMP/snap/cert.pem"
  SNAP_TOKEN="$(snap_client issue_token acme snap)" || fail "snapshot gate: client-bundle failed"
  [ -n "$SNAP_TOKEN" ] || fail "snapshot gate: client-bundle issued no token"
  snap_write "$SNAP_MARKER" "snapshot gate"
}

snapshot_slug_gate() {
  local dirty=""
  SNAP_UP=1  # read by the parent's cleanup trap
  [ -z "$(git -C "$REPO_ROOT" status --porcelain 2>/dev/null)" ] || dirty=" (dirty)"
  log "snapshot gate at commit $(git -C "$REPO_ROOT" rev-parse HEAD 2>/dev/null || echo unknown)$dirty"
  snap_boot
  _snap_serving
  _snap_stopped_root
  _snap_callers
  _snap_owners
  _snap_archive
  _snap_unreadable
  _snap_mounts
  _snap_docs
  snapshot_slug_teardown
  SNAP_UP=0
  log "snapshot --slug works in the shipped image. PASS snapshot gate"
}

snapshot_slug_teardown() {
  docker rm -f -v "$SNAP_CNAME" >/dev/null 2>&1 || true
  docker volume rm "$SNAP_VOL" >/dev/null 2>&1 || true
}
