# Security Review: vnc-051-security-reviewer-r2

PR #1247, commit 9da3a723. Scope: the fix for findings 5 and 6 of the r1 review (D-131, D-132, D-133), other paths by which text from the store or the disk reaches the output, and whether printed commands stay correct.

## Risk Level: medium

## Summary
Findings 5 and 6 are fixed for valid UTF-8. The fix for 5 adds a new defect (finding 7): an SQLite error text that is not valid UTF-8 makes `escape` read past the end of the string, and the release binary crashes with SIGSEGV. It should be fixed before merge; the change is confined to `escape`.

## Earlier findings

| # | Verdict | Evidence |
|---|---|---|
| 5. SQLite error texts (D-131) | **Fixed for valid UTF-8; the fix causes finding 7** | All four places call `escape`. With `--slug`, a hostile collation, function and `vector_map` view come out on one line, with ESC, U+202E and the newline as octal. I found no fifth place that prints an SQLite error |
| 6. `quote` and invisible characters (D-132, D-133) | **Fixed as FR-40 specifies** | `is_deceptive` covers every code point listed in FR-40. Other invisible characters still pass, see finding 8. Runs of spaces are accepted and not raised again |

## Findings

### 7. `escape` has undefined behaviour on SQLite errors that are not valid UTF-8
- **Severity**: medium
- **Location**: `crates/unimatrix-engine/src/state_dirs.rs`, `escape` (`text.chars()`); reached from `crates/unimatrix-server/src/snapshot/database.rs` and `crates/unimatrix-server/src/snapshot/index_copy.rs`
- **Description**: sqlx-sqlite 0.8.6 builds the error text with `str::from_utf8_unchecked` (`src/error.rs:42`), and SQLite accepts names that are not valid UTF-8. `chars()` relies on valid UTF-8. If the name ends in an incomplete sequence, for example `abc\xF0`, it reads past the end of the string.
- **Reproduced** with the release binary that the gate run built from this commit, and with a debug binary:
  - Collation, generated column and `vector_map` view: SIGSEGV with empty stderr in release; "unsafe precondition(s) violated" and an abort in debug. The collation and the view were also run with `--out`, in release, with the same crash.
  - There is no cleanup. `.partial/unimatrix.db`, or the `--out` file, stays behind. In the view case it is the finished database copy.
  - In the view case the snapshot should succeed with a warning and exit 0 (AC-51).
  - Names with a surrogate or an out-of-range sequence abort in debug. In release they are printed as invalid bytes.
- **New or old**: for `--slug` it is new, judging by the code at a2db8e6c, which copies the bytes without decoding them. I did not run that commit. `--out` already had undefined behaviour, because `main` prints the error in `Debug` form: 0.13.2 panics with exit code 101 on the same database.
- **Impact**: whoever can write to the store can crash the command. I saw only crashes, no memory content in the output, but undefined behaviour gives no guarantee. Nothing is written out of bounds in the cases I looked at.
- **Recommendation**: let `escape` work on bytes: go through `text.as_bytes().utf8_chunks()`, treat the valid parts as now, and print invalid bytes as octal. That covers all four places and makes the `Debug` form of `--out` safe too. Add names that end in `\xC3` and `\xF0`, and one with `\xED\xA0\x80`, to `test_hostile_names_in_sqlite_errors`. The comment should say that sqlx does not guarantee UTF-8 here.
- **Blocking**: yes

### 8. Some invisible characters are not in FR-40
- **Severity**: low
- **Location**: `crates/unimatrix-engine/src/state_dirs.rs`, `is_deceptive`
- **Description**: U+206A to U+206F, U+180E, U+FFF9 to U+FFFB, U+034F, the Hangul fillers (U+115F, U+1160, U+3164, U+FFA0) and the variation selectors (U+FE00 to U+FE0F, U+E0100 to U+E01EF) are not in the set. I ran U+206A, U+3164, U+180E and U+FE0F: they are printed as they are. None of the listed characters is a bidi control, they stay inside the quotes, and the printed command repaired the right directory. Only the displayed name can mislead.
- **Recommendation**: add them in the same commit as finding 7, or record them as an accepted gap beside the runs of spaces.
- **Blocking**: no

## Other paths to the output

Read: `snapshot.rs`, all non-test files in `snapshot/`, `slug_store.rs`, `state_owner.rs`, `saved_index.rs`, `dump_check.rs`, `metadata.rs`.

- Errors of the index metadata and dump checks hold fixed texts, numbers and paths, no text from the files. `basename` is limited to `unimatrix` or `unimatrix-<digits>`.
- Plain `display()` in `--slug` texts is used only for paths made from `HOME` and the validated slug, and for names made from the time.
- `--out` prints a directory name from the store base with `display()`, but in `Debug` form. I checked that this form escapes every character of FR-40 except the ASCII controls, which I did not run.

## Printed commands

I ran the binary with three hostile directory names under the store base: bidi and zero-width characters with `'`, `\`, `!` and a digit after an escape; bytes that are not UTF-8 with ESC and a newline; and the characters of finding 8. The printed `chmod`, run in bash without `sudo`, repaired the right directory each time. The busybox form has the same path word; I did not run it. An interactive bash does not expand `!` inside `$'...'`.

## OWASP Checks for 9da3a723

| Area | Result |
|---|---|
| Injection | Terminal injection through SQLite errors and names is closed for the FR-40 set |
| Input validation | Finding 7: text from the database is taken as valid UTF-8 |
| Error handling | Finding 7: a crash in place of an error, without cleanup |
| Path traversal, access control, deserialization | No change |
| Dependencies, secrets | None added |

## Blast Radius Assessment
- `escape` runs only on snapshot errors and the `vector_map` warning. Worst case is finding 7: a crash that leaves a copy of the database behind. The server does not call it.
- `quote` is also used through `missing_link_target` when the server creates directories. Only the text changes there.

## Regression Risk
- Low apart from finding 7. Paths with FR-40 characters now appear as `$'...'`, which `dash` does not read.
- I ran no test suite, because another agent runs the gates. Several T1 jobs for 9da3a723 were still pending when I looked. No test covers names that are not valid UTF-8 in SQLite errors, so green gates say nothing about finding 7.

Not covered: the rest of the PR was not reviewed again.

## Human decisions
- Finding 8: extend the set, or accept the gap (H4).
- Finding 7 only if it is not to be fixed before merge (H1).

## PR Comments
- Posted 1 comment review on PR #1247
- Blocking findings: yes (7)

Unimatrix entries consulted: #6541, #6555, #6556

## Knowledge Stewardship
- Stored: nothing stored -- found in one PR so far. The retrospective should extend #6541: error texts from sqlx-sqlite are not guaranteed to be UTF-8, so handle them as bytes
