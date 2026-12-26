//! Process umask (#1113, ADR-004).

use nix::sys::stat::{Mode, umask};

/// Deny group and others write access to everything this process creates, and
/// keep a stricter umask as it is. `docker exec` can start it with umask 0000.
///
/// The umask is process-wide and can only be read by setting it, so call this
/// before the first thread starts and the first file is created.
pub fn deny_others_write() {
    let denied = Mode::S_IWGRP | Mode::S_IWOTH;
    // Setting `denied` first leaves no moment with a looser umask than wanted.
    let inherited = umask(denied);
    umask(inherited | denied);
}
