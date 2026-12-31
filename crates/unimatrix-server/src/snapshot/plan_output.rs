//! What `snapshot --slug --dry-run` prints (vnc-051 ADR-006).

use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::Path;

use super::guards::{ARCHIVE_PERMISSIONS, ArchivePaths, STORE_PROTECTION, resolve_missing_ok};
use super::plan::{CALLER, FREE_SPACE, INDEX_FILES, Plan, SLUG_AND_STORE, VECTOR_DIRECTORY};
use super::refusals::quote_if_needed;

/// Every check, in the order in which it is printed.
const CHECKS: [&str; 7] = [
    SLUG_AND_STORE,
    CALLER,
    VECTOR_DIRECTORY,
    INDEX_FILES,
    STORE_PROTECTION,
    ARCHIVE_PERMISSIONS,
    FREE_SPACE,
];

const NOT_DETERMINED: &str = "not determined";

/// Print where the snapshot would go, the actions of a real run, and the result of each check.
pub(super) fn print(plan: &Plan, out: &mut dyn Write) -> io::Result<()> {
    out.write_all(text(plan).as_bytes())?;
    out.flush()
}

fn text(plan: &Plan) -> String {
    let (mut store, mut archive, mut snapshot) = (
        NOT_DETERMINED.to_string(),
        NOT_DETERMINED.to_string(),
        NOT_DETERMINED.to_string(),
    );
    let mut actions = String::new();
    if let Some((source, paths)) = &plan.resolved {
        let dir = source.db_path.parent().unwrap_or(&source.db_path);
        store = quote_if_needed(dir);
        let resolved = resolve_missing_ok(&paths.archive).ok().flatten();
        archive = quote_if_needed(resolved.as_deref().unwrap_or(&paths.archive));
        snapshot = quote_if_needed(&paths.finished);
        actions = actions_of(paths, &plan.index_files);
    }
    let mut text = format!(
        "Dry run: nothing was written.\n  \
         source store:  {store}\n  \
         archive:       {archive}\n  \
         snapshot:      {snapshot}  (a real run uses its own timestamp)\n\
         {actions}Checks:\n"
    );
    for name in CHECKS {
        let mut found = false;
        for guard in plan.guards.iter().filter(|guard| guard.name == name) {
            found = true;
            // Writing to a `String` cannot fail.
            let _ = match &guard.refusal {
                None => writeln!(text, "  ok       {name}"),
                Some(refusal) => writeln!(text, "  refused  {name}: {refusal}"),
            };
        }
        if !found {
            let _ = writeln!(text, "  {NOT_DETERMINED}  {name}");
        }
    }
    text.push_str(
        "Not checked: whether the database can be opened, whether the index is complete,\n\
         whether the target is writable.\n",
    );
    text
}

fn actions_of(paths: &ArchivePaths, index_files: &[String]) -> String {
    let mut text = String::from("Actions:\n");
    let missing = |dir: &Path| {
        std::fs::symlink_metadata(dir).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
    };
    for dir in [&paths.archive, &paths.slug_dir] {
        if missing(dir) {
            let _ = writeln!(text, "  create {} (0700)", quote_if_needed(dir));
        }
    }
    text.push_str(if index_files.is_empty() {
        "  create an empty vector/ (no saved index)\n"
    } else {
        "  copy the saved index to vector/\n"
    });
    text.push_str("  copy the database to unimatrix.db (0600)\n");
    let name = |path: &Path| path.file_name().unwrap_or_default().display().to_string();
    let _ = writeln!(
        text,
        "  rename {} to {}",
        name(&paths.partial),
        name(&paths.finished)
    );
    text
}
