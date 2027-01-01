# Security Review: vnc-051-security-reviewer-r4

PR #1247, commit 788ab854. Scope: the extended character set of D-136 (finding 8), and whether printed commands stay correct.

## Risk Level: low

## Summary
D-136 is implemented completely, and printed commands still name the right path. No new findings; nothing blocks the merge.

## Earlier findings

| # | Verdict | Evidence |
|---|---|---|
| 8. Invisible characters (D-136) | **Fixed** | See below |
| 7. `escape` on text that is not UTF-8 | Still fixed | `escape` and its callers are unchanged; only `is_deceptive` and tests changed |
| 9. sqlx error text in other commands | Accepted (D-137, #1248) | Not raised again |

## Character set
I compiled `state_dirs.rs` on its own and ran `escape` and `quote` on every Unicode character. The expected set came from `DerivedGeneralCategory.txt` 18.0.0, which I downloaded from unicode.org, not from the test in the commit:

- Expected: all 170 Cf characters, control characters, U+2028, U+2029, both ranges of variation selectors, the four Hangul fillers and U+E0000 to U+E007F. 528 characters in all.
- `escape` and `quote` change exactly these 528 and no others.

FR-40 and AC-51 describe the same set.

## Printed commands

| Check | Result |
|---|---|
| `quote` of 658 names, read back by bash, `bash --posix` and zsh, in the C and C.UTF-8 locales. Names: each character of the set except NUL, next to a digit, quotes, backslashes, `$(...)` and `!`; each byte from 0x80 to 0xFF; ordinary names | All read back unchanged |
| Built binary, unreadable directories in the store base with D-136 characters: the printed host command, run without `sudo` | Repaired the right directory, both times |
| The printed `docker run ... busybox chmod`, with `<mount>` filled in, and `--pull never --network none` added | Repaired the right directory |
| The path word read by busybox `sh` | Same path |
| Built binary with `--slug`, collation name with D-136 characters and ESC | Exit 1, these characters in octal, `.partial` removed |

The binary was the debug build of 13:25. It is older than the commit, but newer than the last change to `state_dirs.rs`, and it shows the D-136 behaviour. I did not run ksh, the release binary, or `--out`.

## Findings
None.

Outside D-136, for information: other characters that Unicode lists as ignorable are still printed as they are, for example U+034F, U+180B to U+180D, U+180F and U+17B4 to U+17B5. I ran the first two groups: the characters stay inside the quotes, and the printed command repaired the right directory. Only the displayed name can mislead.

## OWASP Checks for 788ab854

| Area | Result |
|---|---|
| Injection | Set extended; shell quoting correct |
| Input validation, error handling | No change |
| Path traversal, access control, deserialization | No change |
| Dependencies, secrets | None added |

## Blast Radius Assessment
`escape` is used only by snapshot errors. `quote` is also used through `missing_link_target` when the server creates directories; only the text changes. Worst case of a mistake in `quote`: an operator runs a printed `sudo chmod` or `chown` on the wrong path. The checks above found no such case.

## Regression Risk
Low. More ordinary paths now appear as `$'...'`, for example names with an emoji and U+FE0F, or with the Arabic signs U+0600 to U+0605. `dash` does not read that form; this was already so for the earlier set. A later Unicode version can add format characters that the list does not have.

I ran no test suite, because another agent runs the gates. Many T1 jobs for this commit were still pending when I looked.

## Human decisions
None.

## PR Comments
- Posted 1 comment review on PR #1247
- Blocking findings: no

Unimatrix entries consulted: #6541, #6555

## Knowledge Stewardship
- Stored: nothing novel to store -- the shell-quoting pattern is already in #6541
