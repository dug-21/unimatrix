# C4 files: `snapshot/files.rs`

## Purpose

Private creation, the list of created paths that drives cleanup, sync, and a rename that replaces nothing (ADR-005).

## `Created`

```
enum Kind { Dir { dev, ino }, SharedDir, File, Sidecar }
pub(super) struct Created { entries: Vec<(PathBuf, Kind)> }      // creation order

fn new() -> Self
fn dir(&mut self, path) -> io::Result<()>
    DirBuilder(non-recursive, mode 0700).create(path)?           // exclusive: AlreadyExists also for a dangling link
    record Dir with dev/ino from symlink_metadata(path)
fn shared_dir(&mut self, path) -> io::Result<()>                 // archive, archive/<slug>
    create as above; AlreadyExists -> Ok without recording       // guards::check judges what is there
    Ok -> record SharedDir
fn file(&mut self, path) -> io::Result<File>
    f = state_owner::create_exclusive(path, 0o600)?; record File; Ok(f)
fn sidecars_of(&mut self, db) -> io::Result<()>
    for suffix in ["-journal", "-wal", "-shm"]:                  // appended to the file name, not an extension
        lstat: NotFound -> record Sidecar; exists -> skip; other error -> Err
```

**[internal]** helpers that C2 and C6 need, because names are used again within one run:

```
fn rename(&mut self, from, to) -> io::Result<()>                 // rename_no_replace, then the entry's path becomes `to`
fn remove(&mut self, path) -> io::Result<()>                     // remove one recorded path now and forget it; NotFound is Ok
                                                                 // a path that is not recorded is a bug: return Err, remove nothing
```

### `undo(self, cause: Box<dyn Error>) -> Box<dyn Error>`

```
left = []
for (path, kind) in entries.reverse():
    if a recorded Dir is an ancestor of path and lstat(ancestor) is no longer that dev/ino:
        left.push(path, "its directory was replaced"); continue  // never follow a planted link
    File | Sidecar -> remove_file(path)                          // removes a link itself, not its target
    Dir | SharedDir -> remove_dir(path)                          // never recursive
    NotFound -> ok
    SharedDir and DirectoryNotEmpty -> ok                        // another run uses it
    other error -> left.push(path, error)
if left is empty -> cause unchanged
else -> "{cause}" + for each: "\n  cannot remove {guards::quote(path)}: {error}"
```

Paths go through `guards::quote`, because names from the disk can hold control characters. `HOME` paths without such characters look the same as before: `'<path>'`.

Ancestors are compared as text. A caller must therefore record all paths of a run in one form, with links resolved; otherwise a replaced `.partial` is not noticed for the paths below it.

Cause first. Only recorded paths are named, never their parents (#6434). No `Drop` cleanup: a panic leaves `.partial`, like SIGKILL.

## Publishing

```
pub(super) fn sync_dir(dir) -> io::Result<()>:   File::open(dir)?.sync_all()
pub(super) fn sync_file(path) -> io::Result<()>: File::open(path)?.sync_all()          // [internal]

pub(super) fn rename_no_replace(from, to) -> io::Result<()>:
    match renameat2(AT_FDCWD, from, AT_FDCWD, to, RENAME_NOREPLACE):
        Ok -> return Ok
        EINVAL | ENOSYS | EOPNOTSUPP -> fall through        // filesystem without support
        e -> return Err(e)                                   // EEXIST: AlreadyExists
    rename_checked(from, to)

fn rename_checked(from, to) -> io::Result<()>:                   // [internal] fallback, tested directly
    lstat(to): NotFound -> fs::rename; Ok -> Err(AlreadyExists); other -> Err
```

A plain `rename` would replace an empty directory; that is why the fallback looks first.

## Error handling

All functions return `io::Error` without a path; callers add path and action. `undo` cannot fail.

`mode` in `create_exclusive` and `DirBuilder` is an upper bound: the umask can only remove bits. `main` sets at least 022, which leaves 0600 and 0700 unchanged.

## Key test scenarios

- Failure after each creation, with unrelated files beside and inside parents: only the run's paths go (R-06).
- `shared_dir`: existing, created and empty, created and used by another run.
- `<out>-wal` that existed before survives `undo`.
- A created file replaced by a link: link removed, target untouched. `vector/` replaced by a link to a directory with files of the same names: those files stay, and the path is reported.
- Undeletable path (parent mode 0500, non-root): cause first, then the path. With a newline or `'` in its name: printed as `guards::quote` prints it.
- `rename_no_replace` and `rename_checked` onto an empty directory, a filled directory, a file and a dangling link: `AlreadyExists`, target unchanged.
- In a child process with umask 0000, without `main`: 0600 and 0700 from the first moment (R-07).
