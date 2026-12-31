#!/usr/bin/env bash
# snapshot-slug-cases-lib.sh (vnc-051): the cases of the snapshot gate, in the order in which
# they run. SOURCED by snapshot-slug-lib.sh, which has the helpers; it only DEFINES functions.
# Every fault is repaired or undone before the next case.
# shellcheck disable=SC2154  # SNAP_* come from snapshot-slug-lib.sh

# Steps 1 to 6: the server runs.
_snap_serving() {
  local before checks
  expect_dry_ok "AC-32 dry run without an archive"
  snap_says out "create $SNAP_ARCHIVE (0700)" "AC-32"
  before="$(snap_look ls -A "$SNAP_BASE")"
  expect_ok "AC-01"
  snap_write s-snap-second "AC-01, after the snapshot"
  SNAP_PROJECT="" expect_ok "AC-30 without --project-dir"
  [ "$(snap_look ls -A "$SNAP_BASE")" = "$before" ] || fail "AC-30: new entry in $SNAP_BASE"
  snap_private "AC-15"
  log "AC-01, AC-15, AC-30: snapshot of a served project"

  expect_dry_ok "AC-32"
  checks="$(sed -n '/^Checks:/,$p' "$TMP/snap.out")"
  before="$(snap_tree)"
  doc_command dry-run; snap_dry_accepted "AC-23 dry-run"; snap_unchanged "$before" "AC-23 dry-run"
  doc_command snapshot; snap_accepted "AC-23 snapshot"
  log "AC-23, AC-32: dry run and the documented commands"

  expect_dry_ok "AC-21 dry run as root" -u 0
  [ "$(sed -n '/^Checks:/,$p' "$TMP/snap.out")" = "$checks" ] \
    || snap_fail "AC-21: root's dry run shows other results than the default user's"
  expect_ok "AC-21 as root" -u 0
  snap_private "AC-21"
  before="$SNAP_PATH"
  expect_ok "AC-21 default user after root"
  docker run --rm -u 65532:65532 -v "$SNAP_VOL:/data" busybox rm -r "$before" \
    || fail "AC-21: the server's user cannot delete the snapshot of a root run"
  log "AC-21: root run in the serving container"
}

# Steps 7 and 8: root with the server stopped, then the server again.
_snap_stopped_root() {
  local before wrong
  snap_stop
  snap_change mv "$SNAP_HASH" /data/hash-aside
  before="$(snap_look ls -A "$SNAP_BASE")"
  SNAP_PROJECT="" expect_dry_ok "AC-21 no hash directory, no --project-dir, dry run" -u 0
  SNAP_PROJECT="" expect_ok "AC-21 no hash directory, no --project-dir" -u 0
  expect_dry_ok "AC-21 no hash directory, dry run" -u 0
  expect_ok "AC-21 no hash directory" -u 0
  [ "$(snap_look ls -A "$SNAP_BASE")" = "$before" ] || fail "AC-21: the hash directory was created"
  snap_change mv /data/hash-aside "$SNAP_HASH"
  snap_private "AC-21 server stopped"
  wrong="$(snap_look find "$SNAP_BASE" ! -user 65532)"
  [ -z "$wrong" ] || fail "AC-38: root left files that are not the server's: $wrong"
  docker start "$SNAP_CNAME" >/dev/null
  snap_wait_active "AC-38 after a root run"
  snap_write s-snap-after-root "AC-38"
  snap_stop
  log "AC-21, AC-38: root run with the server stopped"
}

# snap_give_store <owner> <mode>: the directory of acme and its database.
snap_give_store() { snap_change sh -c "chown -hR $1:$1 $SNAP_STORE && chmod $2 $SNAP_STORE"; }
# snap_link_db <target>, snap_unlink_db <target>: replace acme's database by a link, and back.
snap_link_db() {
  # shellcheck disable=SC2016
  snap_change sh -c 'mkdir -p "${2%/*}" && cd "$1" && for s in "" -wal -shm; do
    [ ! -e "unimatrix.db$s" ] || mv "unimatrix.db$s" "$2$s" || exit 1; done; ln -s "$2" unimatrix.db' \
    sh "$SNAP_STORE" "$1"
}
snap_unlink_db() {
  # shellcheck disable=SC2016
  snap_change sh -c 'cd "$1" && rm unimatrix.db && for s in "" -wal -shm; do
    [ ! -e "$2$s" ] || mv "$2$s" "unimatrix.db$s" || exit 1; done' sh "$SNAP_STORE" "$1"
  snap_give_store 65532 0700
}

# Step 9: who may run it (AC-43), and a store of root.
_snap_callers() {
  local db_root="'$SNAP_STORE/unimatrix.db' belongs to uid 0, but the store base '$SNAP_BASE' to uid 65532"
  expect_refused "AC-43 other user" "-u 12345" "must run as the server's user (uid 65532) or as root, not as uid 12345"

  snap_link_db "$SNAP_STORE/real.db"
  [ "$(snap_look stat -c %u "$SNAP_STORE/unimatrix.db")" = 0 ] || fail "AC-43: the link is not root's"
  both_ok "AC-43 root's link to a database of 65532"
  snap_unlink_db "$SNAP_STORE/real.db"

  snap_give_store 0 0755
  expect_refused "AC-43 store of root" "" "$db_root" "chown -hR 65532:65532 '$SNAP_STORE'"
  snap_give_store 0 0700
  expect_refused "R-05.10 closed store of root, root" "-u 0" "$db_root" "chown -hR 65532:65532 '$SNAP_STORE'"
  expect_refused "R-05.10 closed store of root, default user" "" "cannot examine '$SNAP_STORE'"
  snap_says_not "project register" "R-05.10"
  printed_repair "R-05.10 first repair" "chown -h 65532:65532"
  expect_refused "R-05.10 after the first repair" "" "$db_root"
  printed_repair "R-05.10 second repair" "chown -hR 65532:65532"
  both_ok "R-05.10 after both repairs"

  expect_refused "R-05.6 root without SETUID" "--cap-drop SETUID -u 0" \
    "cannot continue as the server's user (uid 65532)"
  snap_says out "  refused  caller is" "R-05.6"
  log "AC-43: callers"
}

# Step 10: root, if the database and the store base have different owners (AC-44).
_snap_owners() {
  local mode away=/data/elsewhere
  local db_root="unimatrix.db' belongs to uid 0, but the store base '$SNAP_BASE' to uid 65532"
  snap_give_store 0 0700
  expect_refused "AC-44 store of root" "-u 0" "$db_root"
  printed_repair "AC-44 store of root" "chown -hR 65532:65532"
  both_ok "AC-44 after the repair"

  mode="$(snap_look stat -c %a "$SNAP_BASE")"
  snap_change sh -c "chown 0:0 $SNAP_BASE && chmod 0755 $SNAP_BASE"
  expect_refused "AC-44 base of root" "-u 0" "belongs to uid 65532, but the store base '$SNAP_BASE' to uid 0" "without \`-u 0\`"
  no_repair "AC-44 base of root"
  expect_ok "AC-44 base of root, default user"
  snap_change sh -c "chown 65532:65532 $SNAP_BASE && chmod $mode $SNAP_BASE"

  snap_link_db "$away/real.db"
  snap_change chown 0:0 "$away/real.db"
  expect_refused "AC-44 linked database outside" "-u 0" "$db_root" \
    "is a link to '$away/real.db', which this command does not change"
  snap_unlink_db "$away/real.db"
  snap_link_db "$SNAP_STORE/real.db"
  snap_change chown 0:0 "$SNAP_STORE/real.db"
  expect_refused "D-095 linked database inside" "-u 0" "$db_root"
  snap_says_not "does not change" "D-095"
  printed_repair "D-095" "chown -hR 65532:65532"
  both_ok "D-095 after the repair"
  snap_unlink_db "$SNAP_STORE/real.db"

  snap_change sh -c "chown 0:0 $SNAP_STORE/unimatrix.db && mv $SNAP_STORE $away/acme && ln -s $away/acme $SNAP_STORE"
  expect_refused "D-089 linked store" "-u 0" "$db_root" "the store is at '$away/acme', outside the store base"
  no_repair "D-089"
  snap_change sh -c "rm $SNAP_STORE && mv $away/acme $SNAP_STORE && mv $SNAP_BASE $away/base && ln -s $away/base $SNAP_BASE"
  expect_refused "D-098 linked store base" "-u 0" "$db_root" "no command is given, because the store base is a link"
  no_repair "D-098"
  snap_change sh -c "rm $SNAP_BASE && mv $away/base $SNAP_BASE && rmdir $away"
  snap_give_store 65532 0700
  both_ok "AC-44 restored"
  log "AC-44: different owners"
}

# Step 11: archive directories of others, or without the permissions needed (AC-45).
_snap_archive() {
  local dir slug_dir="$SNAP_ARCHIVE/acme"
  # snap_archive_case <what> <directory> <owner> <mode> <text>: refused, repaired, accepted.
  snap_archive_case() {
    snap_change sh -c "chown $3:$3 $2 && chmod $4 $2"
    both_refused "AC-45 $1" "$5"
    printed_repair "AC-45 $1" "chown -h 65532:65532"
    both_ok "AC-45 $1, repaired"
    snap_change chmod 0700 "$2"
  }
  for dir in "$SNAP_ARCHIVE" "$slug_dir"; do
    snap_archive_case "$dir of another user" "$dir" 12345 0755 "others can write to '$dir' (mode 0755, owner uid 12345)"
  done
  snap_change rm -r "$slug_dir"
  snap_archive_case "archive of root, no acme" "$SNAP_ARCHIVE" 0 0755 "cannot write to '$SNAP_ARCHIVE'"
  snap_change chown 0:0 "$SNAP_ARCHIVE"; snap_change chmod 0755 "$SNAP_ARCHIVE"
  both_ok "AC-45 archive of root, writable acme"
  snap_archive_case "archive of root, 0711" "$SNAP_ARCHIVE" 0 0711 "cannot read '$SNAP_ARCHIVE'"
  snap_archive_case "acme of root" "$slug_dir" 0 0755 "cannot write to '$slug_dir'"
  log "AC-45: archive owners and permissions"
}

# Step 12: directories that the server's user cannot read (AC-46).
_snap_unreadable() {
  local before added odd="$SNAP_BASE/"$'odd\nname' line slug
  before="$(snap_look ls -A "$SNAP_BASE")"
  # The way in which such a directory comes about: any command as root for another project.
  snap_do -u 0 -- --project-dir /usr health
  added="$(diff <(printf '%s\n' "$before") <(snap_look ls -A "$SNAP_BASE") | sed -n 's/^> //p')" || true
  [ -n "$added" ] || snap_fail "AC-46: health as root made no hash directory"
  added="$SNAP_BASE/$added"
  [ "$(snap_look stat -c %u:%a "$added")" = 0:700 ] || fail "AC-46: $added is not root's 0700 directory"
  # snap_closed_case <directory>: refused for both slugs, repaired, accepted.
  snap_closed_case() {
    for slug in beta acme; do
      SNAP_SLUG=$slug both_refused "AC-46 $slug, unreadable $1" "cannot examine '$1'" "permission denied"
      snap_says_not "project register" "AC-46"
    done
    printed_repair "AC-46 $1" "chown -h 65532:65532"
    for slug in beta acme; do SNAP_SLUG=$slug both_ok "AC-46 $slug, repaired $1"; done
  }
  snap_closed_case "$added"
  snap_change sh -c "chown 0:0 $SNAP_STORE && chmod 0700 $SNAP_STORE"
  snap_closed_case "$SNAP_STORE"
  snap_change rm -r "$added"

  # D-097: the quoting of a control character has to work in the shell of busybox too.
  snap_change mkdir -m 0700 "$odd"
  expect_refused "D-097 control character" "" "odd\\012name'"
  line="$(sed -n 's/^ *for a container: .* busybox //p' "$TMP/snap.err")"
  snap_change sh -c "$line" || snap_fail "D-097: busybox sh cannot run: $line"
  [ "$(snap_look stat -c %u "$odd")" = 65532 ] || snap_fail "D-097: busybox sh changed something else"
  expect_ok "D-097 repaired"
  snap_change rmdir "$odd"
  log "AC-46: unreadable directories"
}

# Step 13: a store mounted at the archive (AC-10 d).
_snap_mounts() {
  local at mount form="volume-subpath"
  mount="type=volume,src=$SNAP_VOL,volume-subpath=.unimatrix/beta"
  docker run --rm --mount "$mount,dst=/probe" busybox test -f /probe/unimatrix.db 2>"$TMP/snap.probe" \
    || form="a store at that path (this Docker has no volume-subpath)"
  snap_change mv "$SNAP_ARCHIVE" /data/archive-aside
  for at in "$SNAP_ARCHIVE/acme" "$SNAP_ARCHIVE"; do
    # The mount points exist and belong to the server, or their owner is refused first.
    snap_change sh -c "mkdir -p -m 0700 $SNAP_ARCHIVE $at && chown 65532:65532 $SNAP_ARCHIVE $at"
    if [ "$form" = volume-subpath ]; then
      expect_refused "AC-10 store mounted at $at" "--mount $mount,dst=$at" "'$at' holds a project database"
      snap_says out "'$at' is the same directory as '$SNAP_BASE/beta'" "AC-10"
    else
      snap_change sh -c "cp -p $SNAP_BASE/beta/unimatrix.db $at/"
      expect_refused "AC-10 store at $at" "" "'$at' holds a project database"
    fi
    snap_change rm -r "$SNAP_ARCHIVE"
  done
  snap_change mv /data/archive-aside "$SNAP_ARCHIVE"
  both_ok "AC-10 without the mount"
  log "AC-10 (d): store in place of the archive, form: $form"
}

# Step 14: the documented repairs and deletions (AC-23).
_snap_docs() {
  local partial="$SNAP_ARCHIVE/acme/20200101T000000.000Z.partial" before after gone
  snap_change chown 0:0 "$SNAP_STORE"
  expect_refused "AC-23 unreadable directory" "" "cannot examine '$SNAP_STORE'"
  doc_repair repair-dir "$SNAP_STORE"; both_ok "AC-23 repair-dir"
  snap_change chmod 0770 "$SNAP_ARCHIVE"
  both_refused "AC-23 writable archive" "others can write to '$SNAP_ARCHIVE' (mode 0770"
  doc_repair repair-mode "$SNAP_ARCHIVE"; both_ok "AC-23 repair-mode"
  snap_change chmod 0700 "$SNAP_ARCHIVE"

  # Only the named entries go: everything else in the volume stays as it was.
  before="$(snap_tree)"
  # shellcheck disable=SC2016
  snap_change sh -c 'mkdir -p "$1/vector" && echo x >"$1/unimatrix.db"' sh "$partial"
  doc_repair delete-partial; snap_unchanged "$before" "AC-23 delete-partial"
  expect_ok "AC-23 snapshot to delete"; gone="$SNAP_PATH"
  before="$(snap_tree | grep -vF "$gone")"
  doc_repair delete-snapshot "" "${gone##*/}"; snap_unchanged "$before" "AC-23 delete-snapshot"

  snap_give_store 0 0700
  expect_refused "AC-23 store of root" "-u 0" "belongs to uid 0"
  doc_repair repair-store
  snap_wait_active "AC-23 repair-store"
  after="s-snap-repaired"; snap_write "$after" "AC-23 repair-store"
  both_ok "AC-23 repair-store"
  log "AC-23: documented repairs and deletions"
}
