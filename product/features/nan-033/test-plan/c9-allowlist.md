# C9 Allowlist line `product/process-findings/**`

Risks R-19 s1, R-22. AC-23.

| ID | File | Case | Expect |
|---|---|---|---|
| SC-19 | `scope.test.js` | one line added to the approved list `B1`, nothing else in the file | the real list equals `B1`. SC-23 then covers the new line without an edit |
| PR-11 | `prune.test.js` | fixture with the **real** list, `product/process-findings/x.md` and `product/process-findings/sub/x.json`, changed together with a document | `t1-scope.sh` says `code=false`; `noncode-prune.sh` removes both files, exit 0, count correct; the refusal for code roots does not fire |
| PR-11 | same | the same change plus `crates/x/a.rs` | `code=true` |

Existing cases of `prune.test.js` stay unmodified. SC-18 (no tracked file under a code root matches) must stay green.

## Checks

- `git diff origin/main...HEAD -- scripts/ci/noncode-paths.txt` is exactly one added line.
- `git diff --numstat origin/main...HEAD -- scripts/ci/test/scope.test.js` shows one added line, or one changed line if the list shares a line.
- No T1 job reads the path: `git grep -n process-findings -- .github scripts packages crates product/test justfile` lists only the allowlist and tests.
- `git ls-files product/process-findings` holds no test or executable file.

macOS and `just ci-pr` use the same classifier. PR-11 therefore covers the one accepted change of the macOS scope (D-036); there is no separate macOS case.
