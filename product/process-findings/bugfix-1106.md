# Process findings — bugfix-1106

- [x] `uni-bugfix-protocol.md:370,636`, `uni-validator.md:188,195,357`, `uni-zero-reviewer.md:64`, `gh pr view --comments` in uni-review-pr + delivery/bugfix protocols — 10 Bash failures: gh 2.23 in the devcontainer fails `view` (plain or `--comments`) on the retired classic-Projects GraphQL field → use `--json body,comments` / `--json comments,reviews`.
