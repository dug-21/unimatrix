# C3 store-protection: `snapshot/guards.rs`

## Purpose

The one read-only check that keeps slug snapshots out of every store (ADR-002, #6537), and all refusal texts of slug mode. It runs in the plan, after `.partial` exists, and before the rename.

## Types

```
pub(super) struct ArchivePaths { archive, slug_dir, partial, finished: PathBuf }
pub(super) struct Guard { pub name: &'static str, pub refusal: Option<String> }
pub(super) struct Unreadable { pub dir: PathBuf, pub error: io::Error }     // for "permission denied": the directory at fault

ArchivePaths::new(base: &Path, slug: &ProjectSlug, name: &str) -> Option<Self>:     // [internal]
    home = base.parent()?                       // as written, not resolved (ADR-001); base is absolute
    archive = home/archive; slug_dir = archive/slug.as_str(); partial = slug_dir/"<name>.partial"; finished = slug_dir/name
```

`home` below is `paths.archive.parent()`.

## Resolver

```
pub(super) fn resolve_missing_ok(path: &Path) -> Result<Option<PathBuf>, Unreadable>:
    done = "/"; todo = stack of components of path (absolute); links = 0
    while let Some(part) = todo.pop():
        "."  -> continue
        ".." -> done.pop(); continue            // `done` holds no links, so this is the real parent
        next = done.join(part)
        match lstat(next):
            NotFound            -> done = next  // from here on names are appended literally; ".." can lead back out
            Ok(symlink)         -> links += 1; if links > 40 -> return Ok(None)
                                   target = read_link(next)  (error -> Unreadable as below)
                                   if target is absolute: done = "/"
                                   push the components of target on todo
            Ok(_)               -> done = next
            Err(PermissionDenied)      -> Err(Unreadable { dir: done, error })   // `done` cannot be searched
            Err(ELOOP)          -> Ok(None)
            Err(other)          -> Err(Unreadable { dir: next, error })
    Ok(Some(done))
```

It creates nothing. A dangling link resolves to where it would lead.

## `check`

```
pub(super) fn check(paths: &ArchivePaths, base: &Path, owner: StateOwner, caller_refused: bool) -> Vec<Guard>:
    list = refusals of archive_rules, then of store_rules, in the order in which they are found,
           each a Guard { name, Some(text) } under the name its rule belongs to
    STORE_PROTECTION   without a refusal: add { name, None } if every rule 1, 2, 4 to 7 could be evaluated
    ARCHIVE_PERMISSIONS without a refusal: add { name, None } if rule 3 was evaluated
    list
```

| Name | Rules of ADR-002 |
|---|---|
| `STORE_PROTECTION = "store protection"` | 1, 2, 4, 5, 6, 7 |
| `ARCHIVE_PERMISSIONS = "archive permissions"` | 3 |

- A name that is not in the list was not determined; the dry run prints it as such.
- `caller_refused` is the result of `check_caller`, passed by the plan. It is **not** a comparison of user IDs: root refused because the owners differ can have the same ID as the database's owner. If it is true, rule 3 is not evaluated and `ARCHIVE_PERMISSIONS` is not in the list (D-090). The other rules still run.
- The second and third check pass `false`: `execute` is reached only by an accepted caller.

### `archive_rules` (rules 1 to 3)

```
level(dir, parent) for archive (parent home), then slug_dir (parent archive):
    lstat(dir):
        NotFound         -> Missing
        PermissionDenied -> rule 3: refuse(cannot_use(parent, "search")), or nothing if caller_refused; stop
        other error      -> refuse(path and system error); stop
        symlink or not a directory -> refuse("'<dir>' is a link / not a directory; ... use a bind mount to put the
                                       archive on another disk"); stop      // do not look through it
        directory:
            others can write (mode & 0o022 != 0, or uid not in {owner.uid, 0}) -> refuse(others_can_write)
            Present
stop: slug_dir is not examined. If it was for permissions, store_rules do not run either, and
      STORE_PROTECTION is not determined unless it was refused already.

needs = the directory in which this run must create an entry:
        slug_dir if Present, else archive if Present, else home
if !caller_refused and no level stopped:         // rule 3; access() answers for the current user, who is the server's user here
    access(needs, W_OK | X_OK)       == EACCES -> refuse(cannot_use(needs, "write to and search"))
    for dir in [home, archive, slug_dir] as far as Present, not refused above:
        access(dir, R_OK)            == EACCES -> refuse(cannot_use(dir, "read"))
```

Only `EACCES` counts: a read-only filesystem is no guard. One refusal per directory; combine the missing permissions.

### `store_rules` (rules 4 to 7)

```
targets = [partial, finished] resolved with resolve_missing_ok
    // their parents were judged by archive_rules; if resolving fails there, skip store_rules: see `stop` above
marks   = (dev, ino) of archive and slug_dir, as far as they are real directories
rule 4a: lstat(archive/unimatrix.db) or lstat(slug_dir/unimatrix.db) exists -> refuse("holds a project database")

look(path, role, is_source):                     // role: Base, Store, Vector, Link
    match resolve_missing_ok(path):
        Ok(None)  -> if is_source or role == Base: refuse(path, "too many levels of symbolic links")
                     else skip                    // D-071
        Err(u)    -> refuse(cannot_examine(u)); None
        Ok(Some(r)):
            // rule 5: a target inside base, store or vector
            if role in {Base, Store, Vector} and any target.starts_with(r) -> refuse("'<target>' would be inside '<path>'")
            // rule 6: path leads to or into a target
            if any r.starts_with(target)                                   -> refuse("'<path>' leads to '<r>'")
            // rule 4b: the same directory, for example a bind mount
            if role != Link and (dev, ino) of metadata(r) in marks         -> refuse("'<archive dir>' is the same directory as '<path>'")
            Some(r)

base_r = look(base, Base); none -> done
for entry in read_dir(base_r)  (error -> cannot_examine(base_r); done):
    kind = entry.file_type()                     // NotFound: it is gone -> skip
    neither directory nor link -> skip
    is_source = entry name == slug
    r = look(entry.path, Store); none, missing or not a directory -> next entry
    links_in(r, is_source)
    v = r/vector: lstat NotFound -> next entry
    vr = look(v, Vector); none, missing or not a directory -> next entry
    links_in(vr, is_source)

links_in(dir, is_source):
    read_dir(dir) (error -> cannot_examine(dir))
    for child whose file_type is a link, except `vector` in a store: look(child, Link)
```

Notes:

- Path comparison is by component (`Path::starts_with`), both sides resolved.
- The live server creates and renames temporary files here. An entry that is gone between listing and looking (`NotFound`) is skipped, never refused.
- Rule 5 does not cover a link inside a store that leads to an *ancestor* of the target (ADR-002 rules 5 and 6 as written).
- The name `partial` differs from `finished` only by suffix, so both are compared.
- In checks 2 and 3 `.partial` exists; nothing special is needed.

## Refusal texts

`quote(path)` **[internal]**: `'...'` with `'` written as `'\''`. If the bytes hold control characters or are not UTF-8: `$'...'` with octal escapes. Used for every path in messages and commands, so names from the disk cannot inject shell code or terminal sequences.

```
pub(super) fn repair(dir: &Path, base: &Path, commands: &str) -> Option<String>:
    // commands: one command per line without the path, e.g. "chown -h 65532:65532\nchmod u+rx"
    home = base.parent()?; archive = home/archive                       // ADR-001
    dir, base, archive, home = each resolved with resolve_missing_ok;  any failure for dir -> None
    if commands is empty or dir == home -> None
    if !(dir.starts_with(base) or dir.starts_with(archive)) -> None     // D-089: a link can lead to a system directory
    for each command line c:
        "    on this host:       sudo {c} {quote(dir)}"
    if dir is under home:
        for each c: "    for a container:    docker run --rm -v <mount>:{home} busybox {c} {quote(dir)}"
        "  <mount> is the volume name or host path behind {home}, see docs/client-setup.md"

commands_for(dir, owner, need) -> String:        // [internal] need: Examine 0o500, Use 0o700, OthersWrite
    meta = metadata(dir); Err -> "" (no commands)
    trusted = meta.uid == owner.uid or (need == OthersWrite and meta.uid == 0)
    if !trusted: "chown -h {owner.uid}:{owner.gid}"
    Examine:     if mode & 0o500 != 0o500: "chmod u+rx"
    Use:         if mode & 0o700 != 0o700: "chmod u+rwx"
    OthersWrite: if mode & 0o022 != 0:     "chmod go-w"
```

**Every** command in a refusal goes through `repair`, also the `chown -hR` for different owners. No other function writes `chown` or `chmod`. On `None` the text has no command and no "to repair it, run"; it ends after the cause. `repair` compares the resolved path, so a store or `vector` that is a link to a directory outside gets no command, while a link to another directory inside the base does.

| Function | Text |
|---|---|
| `cannot_examine(u, base, owner)` | Permission denied: "cannot examine '<dir>' for links into the archive: permission denied", "every directory in '<base>' must be readable by the server's user (uid N)", "nothing was written; to repair it, run" + `repair` with `commands_for(Examine)`. `None`: only "cannot examine '<dir>': <system error>" and "nothing was written" (for `HOME` also the missing permission). Any other error: "cannot examine '<path>': <system error>", no repair. Never `project register` |
| `cannot_use(dir, what)` | "the server's user (uid N) cannot <what> '<dir>'" + `repair` with `commands_for(Use)`; `None` for `HOME` (D-059, D-083) |
| `others_can_write(dir)` | "others can write to '<dir>' (mode, owner), so they could replace snapshots" + `repair` with `commands_for(OthersWrite)` |
| `not_server_user(required, euid)` | "this command must run as the server's user (uid R) or as root, not as uid E; nothing was written" |
| `owners_differ(database, base, store)` | "'<db>' belongs to uid D, but the store base '<base>' to uid B; nothing was written", then see below |

`owners_differ` (D-064, D-068, D-089):

```
if base.uid == 0: "run the command as the owner of the database (uid D), without `-u 0`"     // no chown
else: match repair(store directory, base, "chown -hR {base.uid}:{base.gid}"):
          Some(text) -> text
          None       -> "the store is at '<resolved store directory>', outside the store base"     // link that leads outside
if unimatrix.db is a link: "'<db>' is a link to '<resolved target>', which this command does not change; check its owner too"
      (without a command for the target; without "which this command does not change" if no command is printed)
```

Paths are printed resolved, because `chown -h` changes only a link. No text suggests deleting anything.

## Error handling

`check` returns refusals, never `Err`. It does not write, and it does not open files.

## Key test scenarios

- Resolver: relative, chain, `..` through a missing part and back, dangling, loop, unreadable parent, 256-byte name.
- Every row of the "Store protection" table in ARCHITECTURE.md, with names, contents and modes of all stores compared (R-01). Links to `archive`, `archive/<slug>`, `.partial` and final path, target present and missing.
- Store base linked to another disk: accepted. Loop in another store: skipped, and a bad link in the next store is still found.
- Modes 0700, 0755 accepted; 0770, 0775, 0707, 0777, 1777, 0300 refused, both levels. `HOME` 0555 without `archive` refused, with a usable one accepted (AC-45, AC-50).
- Temporary files appearing and vanishing in a store during the check: no refusal.
- Printed host commands executed for names with spaces, `'` and a newline; the next check passes (R-13).
- Repair limit (D-089): unreadable `vector` that links to a directory outside: path and system error, no `chown`, `chmod`, `sudo` or `docker run`; the same directory inside the base: command with the resolved path; store directory that links outside with different owners: both owners, no `chown -hR`; link into a sibling such as `<home>/.unimatrix-old` counts as outside.
- `caller_refused = true` with `geteuid() == owner.uid()` and an unusable archive: no "archive permissions" in the list; other refusals still there. `false`: refused under that name.
- `commands_for` table: own/foreign/root owner, with and without missing bits.

Size: under 400 lines. If the texts push it over, move them to `snapshot/refusals.rs`; production and test files stay within #6020.
