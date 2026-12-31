#!/usr/bin/env bash
# gate-credentials-lib.sh (#1088) — credentials for the Docker smokes, plus the
# credential gates. SOURCED; it only DEFINES functions. The parent provides $CNAME
# (running container), $PORT, $TMP (holding cert.pem) and vol()/log()/fail().
#
# Every smoke authenticates the way a client does: with a token issued by
# `client-bundle <slug>` inside the running container. The host token is refused by
# default, so a smoke that read it from the volume would not test the shipped default.
# No function prints a token except on stdout for the caller to capture.

# bundle_field <name>: one field of the `unimatrix-bundle:` blob on stdin.
bundle_field() {
  node -e 'let b="";process.stdin.on("data",c=>b+=c).on("end",()=>{const j=JSON.parse(Buffer.from(b.trim().slice("unimatrix-bundle:".length),"base64url").toString("utf8"));process.stdout.write(String(j[process.argv[1]]||""))})' "$1"
}

# server_cli <args...>: the documented operator form, in the running container.
server_cli() { docker exec "$CNAME" unimatrix --project-dir /data "$@"; }

# issue_token <slug> <label>: token of a new default bundle, on stdout.
issue_token() { server_cli client-bundle "$1" --label "$2" 2>/dev/null | bundle_field token; }

# observe_status <slug> <token> [session]: HTTP status of one observe POST (000 = transport error).
# The header goes through stdin so the token never appears in a process list.
observe_status() {
  printf 'Authorization: Bearer %s\n' "$2" \
    | curl -sS --cacert "$TMP/cert.pem" -o /dev/null -w '%{http_code}' \
        -X POST "https://localhost:${PORT}/v1/$1/observe" \
        -H @- -H "Content-Type: application/json" \
        -d '{"type":"SessionRegister","session_id":"'"${3:-s-1088}"'","cwd":"/x","agent_role":null,"feature":null}' || true
}

_expect_status() {
  local want="$1" what="$2" got="$3"
  [ "$got" = "$want" ] || fail "$what: HTTP $got (expected $want)"
}

_owner_mode() { vol stat -c '%u:%a' "$1"; }

# credential_gates <slug> <hash_dir> <working token> (#1088). Runs after Gate 4: it
# writes to the hash dir, whose size Gate 4 compares.
credential_gates() {
  local slug="$1" hash_dir="$2" scoped="$3" host root_token before after out
  host="$(vol cat "$hash_dir/token" | tr -d '\r\n')"
  [ -n "$host" ] || fail "empty host token file"
  _expect_status 401 "host token on a default server" "$(observe_status "$slug" "$host")"
  [ -n "$scoped" ] || fail "empty scoped token"
  # The captured log may hold a token: NEVER print it, not even on failure (smoke output
  # goes to the CI job log). It lives in $TMP, which the smoke's exit trap removes.
  # Captured, not piped: under pipefail `docker logs | grep -q` can miss a match (#1211).
  local clog="$TMP/container.log" rc=0
  docker logs "$CNAME" >"$clog" 2>&1 || fail "docker logs failed; cannot check for leaked tokens"
  grep -qF "host token refused for project '$slug'" "$clog" \
    || fail "refused host token was not logged for $slug"
  grep -qF -e "$host" -e "$scoped" "$clog" || rc=$?
  case "$rc" in
    0) fail "a token appears in the container log" ;;
    1) ;;
    *) fail "token-leak grep failed (rc=$rc)" ;;
  esac
  log "host token refused (401) and logged by default. PASS credential gate 1"

  before="$(vol sha256sum "$hash_dir/token")"
  out="$(server_cli rotate-host-token 2>"$TMP/rotate.err")" || fail "rotate-host-token failed"
  [ -z "$out" ] || fail "rotate-host-token wrote to stdout"
  after="$(vol sha256sum "$hash_dir/token")"
  [ "$before" != "$after" ] || fail "rotate-host-token did not change the token file"
  if grep -qE '[0-9a-f]{64}' "$TMP/rotate.err"; then fail "rotate-host-token printed a token"; fi
  [ "$(_owner_mode "$hash_dir/token")" = "65532:600" ] || fail "rotated token owner/mode is wrong"
  _expect_status 204 "scoped token after rotation" "$(observe_status "$slug" "$scoped")"
  log "rotate-host-token works by docker exec; scoped token unaffected. PASS credential gate 2"

  root_token="$(docker exec -u 0 "$CNAME" unimatrix --project-dir /data \
    client-bundle "$slug" --label "smoke-root-$slug" 2>/dev/null | bundle_field token)" \
    || fail "client-bundle as root failed"
  docker exec -u 0 "$CNAME" unimatrix --project-dir /data rotate-host-token 2>/dev/null \
    || fail "rotate-host-token as root failed"
  local f
  for f in tokens.json token; do
    [ "$(_owner_mode "$hash_dir/$f")" = "65532:600" ] \
      || fail "$f is $(_owner_mode "$hash_dir/$f") after a root run (expected 65532:600)"
  done
  local lock
  lock="$(vol find "$hash_dir" -maxdepth 1 -name tokens.lock)" || fail "could not list $hash_dir"
  [ -z "$lock" ] || fail "tokens.lock exists after the credential commands (#1117)"
  _expect_status 204 "existing token after a root run" "$(observe_status "$slug" "$scoped")"
  _expect_status 204 "token issued as root" "$(observe_status "$slug" "$root_token")"
  log "docker exec -u 0 keeps credential files readable by the server. PASS credential gate 3"
}
