# C8 server-user: `http/state_owner.rs`

## Purpose

Find the user the server runs as from a slug store, judge the caller, and switch root to that user for the rest of the process (ADR-003). Existing functions stay unchanged.

## New functions

```
impl StateOwner {
    /// Owner of the file or directory at `path`, links followed (D-055).
    pub(crate) fn of_path(path: &Path) -> io::Result<Self>:   std::fs::metadata(path) -> { uid, gid }
    pub(crate) fn uid(self) -> u32
    pub(crate) fn gid(self) -> u32

    /// Continue as this user, permanently. Nothing happens if the caller already is that user.
    pub(crate) fn assume(self) -> Result<(), ServerError>:
        if geteuid() == self.uid -> Ok
        setgroups(&[self.gid])       // supplementary groups first, while still root
        setgid(self.gid)
        setuid(self.uid)             // as root sets real, effective and saved IDs, so it cannot be undone
        any failure -> Config("cannot continue as the server's user (uid {uid}): {e}; nothing was written")
}

pub(crate) enum CallerRefusal {
    NotServerUser { required: StateOwner },
    OwnersDiffer { database: StateOwner, base: StateOwner },
}

/// Who the snapshot runs as. Compares user IDs only.
pub(crate) fn check_caller(database: StateOwner, base: StateOwner, euid: u32) -> Result<StateOwner, CallerRefusal>:
    if euid == 0:
        if database.uid != base.uid -> OwnersDiffer
        else Ok(database)
    else if euid == database.uid -> Ok(database)              // also if the base has another owner
    else if database.uid != base.uid -> OwnersDiffer
    else NotServerUser { required: database }
```

A failure after `setgroups` leaves a process with fewer groups. It only refuses and exits, so nothing has to be restored.

## Who calls what

| Database can be examined | Base can be examined | Call (C2) |
|---|---|---|
| Yes | Yes | `check_caller(of_path(db), of_path(base), euid)` |
| No | Yes | `check_caller(base, base, euid)` (D-065) |
| No | No | Neither check nor switch (D-070) |

Any refusal, also a failed `assume`, makes C2 pass `caller_refused = true` to `guards::check` (D-090). The texts are in `store-protection.md`; their `chown -hR` goes through `guards::repair` and its limit (D-089, D-098, D-116).

There is no platform-specific code: the binary is built for Linux only (D-091).

## Error handling

`of_path` returns the plain `io::Error`. `assume` and `check_caller` never write anything.

## Key test scenarios

- `check_caller` table: root with equal owners; root with different owners; root with both root; owner; owner with foreign base; third user with equal and with different owners.
- `of_path` through a link gives the target's owner; dangling link and loop give `Err`.
- `assume` as the current user: no change. **Never test the switch in the test process**: container or child process. After it: real, effective and saved uid/gid and the group list are the server's user, `setuid(0)` fails (R-05).
- AC-49 and the positive control for the switch: `tests/snapshot_slug_refusals.rs`, run as root through `sudo -n`, see `container-proof.md`.
- Existing tests in `state_owner_tests.rs` unchanged.

Size: about 280 lines.
