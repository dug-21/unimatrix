# C1 scope-classifier — Test Plan

Covers R-03, R-04, R-05, R-20; AC-01, 03, 04, 07, 08. Files: `change-base.sh`, `t1-scope.sh`, `noncode-paths.txt`, `negative-proof-scope.sh`.
Tests extend `scripts/ci/test/scope.test.js`. Every case runs the real script in a real temporary git repository, never a reimplemented matcher.

Each `t1-scope` case asserts exit 0, `code=`, `base=`, `reason=` in both stdout and `$GITHUB_OUTPUT`, and the final marker `T1-GATE t1-scope PASS code=<value>`.

## Base selection, both callers

One table drives `t1-scope` and `negative-proof-scope` over the same repository, asserting each caller's own policy.

| ID | Situation | `t1-scope` | `negative-proof-scope` |
|---|---|---|---|
| SC-01 | Branch, docs-only change | `false`, base = merge-base | `run=false` |
| SC-02 | Branch: code commit, then docs-only tip | `true`, code path logged | by its own paths |
| SC-03 | Branch force-pushed (amended) with a zero, stale or missing `before` | merge-base used, `before` ignored | same |
| SC-04 | No `origin/<main>` | `true`, base `none` | `run=true` |
| SC-05 | Unrelated history, no merge-base | `true` | `run=true` |
| SC-06 | Main push, zero `before`; unset; SHA not present | `true` each | `run=true` each |
| SC-07 | Main push, valid `before`, docs-only | `false`, base = `before` | `run=false` |
| SC-08 | Main push, `before` exists but is not an ancestor of HEAD | `true` | `run=true` (**changed**, D-030) |
| SC-09 | Empty diff: same SHA; `--allow-empty` commit; branch already merged | `true`, reason `empty diff` | `run=false` (unchanged) |
| SC-10 | `workflow_dispatch` on a branch, and on main with a docs-only tip | `true` each | merge-base diff; no-op on main |
| SC-11 | Shallow clone without a merge-base | `true` | `run=true` |
| SC-12 | HEAD is a PR merge commit (fork path), docs-only PR while main moved on with code | `false`, main's code not counted | `run=false` |
| SC-13 | No event variables (local run) | branch rules; uncommitted changes reported as not classified | unchanged |
| SC-14 | `git diff` itself fails (stub `git` on PATH) | `true`, reason names git | `run=true` |

Existing NP-S1 to NP-S11 stay green unmodified in expectation. Only the source of the main-branch name changes.

## Always-code paths and the real allowlist

- SC-15: one change each to `scripts/ci/x`, `.github/x`, `justfile`: code, even when the allowlist covers it with `scripts/**` or `.github/**`.
- SC-16: change only `scripts/ci/noncode-paths.txt`, adding `crates/**`: code.
- SC-17: always-code change plus an invalid allowlist: code, and the reason is the always-code path, not the allowlist.
- SC-18: the **real** allowlist matches no `git ls-files` entry under `CODE_ROOTS`. Control: adding `scripts/ci/test/**` to a copy makes the comparison report files.
- SC-19: the real file holds exactly the 22 lines of SCOPE Background 1 (literal list in the test, as the existing FR-48 case does).

## Allowlist format (FR-05)

- SC-20: accepted noise: blank line, whitespace-only line, trailing newline, no final newline, `#` comment, CRLF. A `crates/a.rs` change is still code **and** a docs-only change is still non-code, so the case cannot pass by rejecting everything.
- SC-21: one invalid line among valid ones: code, line number logged. Lines: `.`, `*`, `**`, `/`, `**/*.md`, `:(top)x`, `crates`, `crates/`, `../x/**`, `a/./b/**`, `x/** # note`, `docs/*.txt`, `a b/**`, `/abs/**`, `!x/**`.
- SC-22: the file is missing or unreadable: code, reason `allowlist unreadable`. It is empty or comment-only: `allowlist no patterns`. It has a bad line: `allowlist line <n> invalid` (SC-21). Three reasons, no more. Skip the no-permission case when run as root, as `ratchet.test.js` does.
- **Fixture rule for SC-20 to SC-23 and SC-25:** the allowlist under test is already in the **base** commit, and only another path changes. A bad list committed on the branch is itself an always-code change, and the reason would be `always-code path changed`. One case asserts exactly that.
- SC-23: per allowlist line, one positive path; for `<dir>/*.md` and exact paths, a negative: `product/test/infra-001/USAGE-PROTOCOL.md`, `product/v3/x.md`, `docs/client-setup.md`, `sub/CLAUDE.md`, `skillsx/a`.
- SC-24: every "code" row of SCOPE Background 1, alone and mixed with an allowlisted path: code. At least: `product/test/infra-001/x`, `product/test/other/x`, `README.md`, `CHANGELOG.md`, `.gemini/settings.json`, `docs/client-setup.md`, `.claude/settings.json`, `.claude/hooks/x`, `Dockerfile`, `patches/x`, `.cargo/config.toml`, `scripts/x.sh`, `packages/unimatrix/skills/x.md`, `packages/unimatrix/protocols/x.md`, `packages/a/README.md`, plus an unknown new top-level path.
- SC-25: `t1-scope.sh`, `t1-range.sh` and `noncode-prune.sh` agree on each SC-20 and SC-21 file.
- SC-26: REV: only `change-base.sh` parses the file.

## Diff content

- SC-27: rename from `crates/` to `docs/research/`, deletion only of a code file, mode change only, submodule or symlink change outside the allowlist: code.
- SC-28: deletion only of allowlisted files; allowlisted symlink change: non-code.
- SC-29: names with spaces, quotes, non-ASCII, invalid UTF-8, a leading `-` or `:`: classified by path. An allowlisted one stays non-code; one under `crates/` is code.

## Untrusted names (R-20)

- SC-30: names containing newline + `code=false`, newline + `T1-GATE t1-verdict PASS`, `::set-output`, backticks, `$(touch pwned)`, an ANSI escape, Markdown. `$GITHUB_OUTPUT` holds exactly the expected keys, once each; no stdout line starts with a forged `code=` or `T1-GATE`; `pwned` does not exist; no raw ESC byte.
- SC-31: outputs never contain a file name, for code and non-code results.
- SC-32: `esc_path` (bash) and `escName` (JS) give identical output over one shared table of **valid UTF-8** names. U+0001 to U+001F and U+007F print as `\xNN`; U+0080 to U+009F, U+2028 and U+2029 as `\uNNNN`; both in lower-case hex. Everything else is unchanged: spaces, quotes, backslash, other non-ASCII text, and characters that share a lead byte with the escaped ones (such as U+00A0 and U+2014). Then `::` is broken. Expected strings are literals in the table, so both sides cannot be wrong together. Run the bash side under `C`, a UTF-8 locale and the CI default. `oneLine` also cuts to 300 characters. Invalid UTF-8 is outside parity: SC-29 only requires correct classification and one safe line.
- SC-32a: `gh_escape` and `ghEscape` are unchanged, so NP-S8 and the deny cases stay green. REV: every place that prints a file name in a new or changed script uses `esc_path` or `escName`.

## No override

- SC-33: `T1_MAIN`, `CB_BASE`, `CB_KIND`, `ALWAYS_CODE`, `CODE_ROOTS` set in the environment have no effect.
- SC-34: a main-branch name with a slash works (script copy with the constant replaced), covering base, push check and range.
- SC-35: REV: no `mapfile`, `readarray`, `declare -A`, `${x,,}` in the bash 3.2 scripts, and no `"${arr[@]}"` on a possibly empty array under `set -u`. CHK: run SC-01, SC-02, SC-21 in a `bash:3.2` container if Docker is available; otherwise state that only a real macOS run covers it.
- SC-36: `just ci-pr` prints the classification row and still runs every gate on a non-code tree; exit codes stay 0/1/2 (stub `just` on PATH).

Real runs: FB-3, FB-4, FB-7, STEP 1, 2, 3, 5.
