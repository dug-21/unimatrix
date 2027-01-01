# Security Review: vnc-051-security-reviewer-r5

PR #1247, commit a1c8f0b4, `crates/` only (D-138). `crates/` is the same at HEAD b1b64d02.

## Risk Level: low

## Summary
D-138 is implemented as decided, no character lost its escaping, and printed commands still name the right path. No findings; nothing blocks the merge.

## Character set
I compiled `state_dirs.rs` from before and after the commit on its own and ran `quote` and `escape` on every Unicode character except NUL, which a path cannot contain.

| Check | Result |
|---|---|
| Added | Exactly U+034F, U+17B4, U+17B5, U+180B, U+180C, U+180D, U+180F |
| Dropped | None. U+180E, until now listed alone, is in the new range U+180B-180F |
| Whole set, 534 characters | Equals D-136 plus D-138, computed from `DerivedGeneralCategory.txt` 18.0.0 |
| `quote` and `escape` agree | For every character |
| Default_Ignorable_Code_Point 18.0.0 | Every assigned character with this property is now escaped. 3738 unassigned code points are not, in line with D-138 (no switch to the property) |

The doc comment, FR-40 and AC-51 describe the same set.

## Printed commands

| Check | Result |
|---|---|
| `quote` of 666 names, read back by bash, `bash --posix` and zsh (C and C.UTF-8 locales) and by busybox `sh`. Names: each character of the set beside digits, quotes, backslashes, `$(...)`, backticks and `!`; each byte from 0x80 to 0xFF; ordinary names | All read back unchanged |
| Built binary, `--slug --dry-run`, unreadable directory whose name has all seven characters, `'` and `\` | Output is ASCII only |
| The printed host command, run without `sudo` | Repaired the right directory |
| The printed `docker run ... busybox chmod`, with `<mount>` filled in and `--pull never --network none` added | Repaired the right directory |
| Built binary, `--slug`, collation name with all seven characters and ESC | Exit 1, all in octal, `.partial` removed |

The binary is the debug build of 18:41, built after the last change to `state_dirs.rs` (18:40). I did not run ksh, the release binary, or the hostile collation with `--out`.

## Tests in the commit
Read, not run. `test_quote_hides_nothing_and_stays_correct` covers all seven characters; the two server tests use one of each added range. They would fail without the change. The Stage 3c report records 7719 passed and 0 failed on this commit. CI for HEAD was still running when I looked.

## Findings
None.

## OWASP Checks

| Area | Result |
|---|---|
| Injection | Set extended; shell quoting unchanged and correct |
| Input validation, error handling | No other change |
| Path traversal, access control, deserialization | No change |
| Dependencies, secrets | None added |

## Blast Radius Assessment
Callers are the snapshot messages and `missing_link_target`, which also runs when the server creates directories. Only texts change. Worst case of a mistake in `quote`: an operator runs a printed `sudo chmod` or `chown` on the wrong path. The checks above found no such case.

## Regression Risk
Low. Mongolian and Khmer names with these characters now appear as `$'...'`, which `dash` does not read; this was already so for the earlier set. A later Unicode version can add characters that the fixed list does not have.

## Human decisions
None.

## PR Comments
- Posted 1 comment review on PR #1247
- Blocking findings: no

Unimatrix entries consulted: #6555

## Knowledge Stewardship
- Stored: nothing novel to store -- no finding, and no anti-pattern that recurs
