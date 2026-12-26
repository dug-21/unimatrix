# C10 — Cache clean-up

Commit P. Files: `scripts/ci/ci-cache.js`, `.github/workflows/pr-cache-clean.yml`, `justfile`, `scripts/ci/test/ci-cache.test.js`, `scripts/ci/test-support/gh-stub.js`. ADR #6233, D-035 to D-037.

## justfile

```
# Actions cache entries and bytes per ref (read only)
[linux]
ci-cache-usage:
    node scripts/ci/ci-cache.js usage

# List caches to keep and delete; delete them with `apply` (never run by CI)
[linux]
ci-cache-purge mode="":
    node scripts/ci/ci-cache.js purge "{{mode}}"

# Delete the caches of a closed PR (pr-cache-clean.yml only)
[linux]
ci-cache-pr-close:
    node scripts/ci/ci-cache.js pr-close
```

## pr-cache-clean.yml

Exactly the YAML in ARCH 9.6. Pins: checkout `11d5960a326750d5838078e36cf38b85af677262` (v4.4.0), install-action `b1bff72f9b577aab3eca17ec2d85fb5926c2c457` (v2.90.19), `just@1.59.0`. `GITHUB_REPOSITORY` is set by the runner. No `node` setup: the script runs on the image's Node, so keep to plain CommonJS.

## ci-cache.js

`T1_MAIN` comes from `t1-runs.js`; no literal `main` (four-places rule, #6105). `spawn` and `reader(gate).run` come from `t1-gh.js`. `reader.auth()` is not called: whether `gh auth status` accepts an Actions token in every gh version is unverified, and a failing request is exit 2 anyway.

### Pure functions

```
sameRepo(a, b): both non-empty strings, equal ignoring case
headRef(name): 'refs/heads/' + name
mergeRef(n):   'refs/pull/' + n + '/merge'

planPrClose({number, headRef, headRepo, repo, openPrs, main}) -> {refs, notes}:
    if any openPrs.number === number:
        return {refs: [], notes: ['PR <n> is open again; nothing deleted']}
    refs = [mergeRef(number)]
    branch = 'refs/heads/' + headRef
    if not sameRepo(headRepo, repo):       note 'head repository is another one; branch ref kept'
    else if headRef === main:              note 'head branch is <main>; branch ref kept'
    else if openPrs has p with p.head_ref === headRef and sameRepo(p.head_repo, repo):
                                           note 'branch is also the head of open PR <p.number>; branch ref kept'
    else refs.push(branch)
    return {refs, notes}

planPurge({caches, openPrs, repo, main}) -> {keep, drop}:
    kept = Set(refs/heads/<main>)
    for p of openPrs:
        kept.add(mergeRef(p.number))
        if sameRepo(p.head_repo, repo): kept.add('refs/heads/' + p.head_ref)
    split caches by kept.has(c.ref), exact match
```

The parameter `headRef` of `planPrClose` shadows the helper; name the helper `branchRef` in code.

### I/O (all failures exit 2 through gate-lib)

```
ghLines(gate, path, jq):
    text = reader(gate).run('gh', ['api', '--paginate', path, '--jq', jq])      # non-zero exit -> exit 2
    parse each non-empty line as JSON; parse error -> exit 2 'json'

CACHE_JQ = if (.actions_caches|type)=="array" then .actions_caches[] | {id, ref, key, size_in_bytes} else error("not a list") end
PR_JQ    = if type=="array" then .[] | {number, head_ref: .head.ref, head_repo: .head.repo.full_name} else error("not a list") end

listCaches(gate, ref?):
    path = repos/{owner}/{repo}/actions/caches?per_page=100 + (ref ? '&ref=' + encodeURIComponent(ref) : '')
    rows must have integer id, string ref, string key, number size_in_bytes >= 0, else exit 2
    return ref ? rows.filter(r => r.ref === ref) : rows               # never trust the API filter

listOpenPrs(gate):
    rows = ghLines(repos/{owner}/{repo}/pulls?state=open&per_page=100)
    rows must have integer number, string head_ref, head_repo string or null, else exit 2
    extra = ghLines(repos/{owner}/{repo}/pulls?state=open&per_page=1&page=<rows.length + 1>)
    if extra.length: exit 2 'list of open PRs is incomplete'
    return rows

deleteCache(gate, cache) -> 'deleted' | 'gone':
    r = spawn('gh', ['api', '-X', 'DELETE', 'repos/{owner}/{repo}/actions/caches/' + cache.id])
    status 0 -> 'deleted'; stderr matches /\bHTTP 404\b/ -> 'gone'; else exit 2 naming the id
```

`{owner}/{repo}` are gh's own placeholders. `encodeURIComponent` also encodes `{` and `}`, so a branch name cannot inject a placeholder. No shell is involved.

### Commands

```
usage():
    caches = listCaches; group by ref; print "<oneLine(ref)> entries=<n> bytes=<b>" sorted by bytes descending
    print "caches entries=<n> bytes=<b>"
    PASS "entries=<n> bytes=<b>"

purge(mode):
    mode not in ('', 'apply') -> exit 2 usage
    info = one object {full_name, default_branch} from repos/{owner}/{repo}; malformed -> exit 2
    info.default_branch !== T1_MAIN -> exit 2 'default branch is not <T1_MAIN>'
    caches = listCaches()                       # before the PRs: a PR opened in between still protects
    openPrs = listOpenPrs()
    print "open PR <number> <head_repo or none> <head_ref>" for each, or "open PRs none"
    {keep, drop} = planPurge(...)
    print "<keep|delete> id=<id> ref=<ref> bytes=<b> key=<key>" for each (oneLine on ref and key)
    print totals of both
    if mode is '': PASS "listed keep=<k> delete=<d>; nothing deleted"
    delete each of drop; count deleted and bytes ('gone' is printed, not counted)
    left = planPurge({caches: listCaches(), openPrs, ...}).drop
    print each of left; if left.length: exit 1 "left <n> entries to delete"
    PASS "deleted=<k> bytes=<b> kept=<keep.length>"

prClose():                                      # reads no input but env
    PR_NUMBER must match /^[1-9]\d{0,9}$/; PR_HEAD_REF non-empty; GITHUB_REPOSITORY must match owner/name
        else exit 2 before any request
    headRepo = PR_HEAD_REPO || ''               # missing: another repository, not an error
    openPrs = listOpenPrs()
    plan = planPrClose({number, headRef, headRepo, repo, openPrs, main: T1_MAIN}); print notes
    found = union over plan.refs of listCaches(ref)
    print and delete each by id
    left = union over plan.refs of listCaches(ref); if left.length: exit 1 naming them
    PASS "pr=<n> deleted=<k> bytes=<b>"

main(argv): usage | purge [apply] | pr-close; anything else exit 2
exports: planPrClose, planPurge
```

Gate names: `ci-cache-usage`, `ci-cache-purge`, `ci-cache-pr-close`. ARCH 12 fixes the PASS text of pr-close only; the other PASS texts are proposed here. The `caches entries=... bytes=...` line is contract text and precedes the marker.

## State: PR close

```
closed event -> job if (same repo) -> list PRs -> open again? -> PASS deleted=0
                                               -> plan refs -> list -> delete -> list again -> PASS | FAIL left | ERROR
```

Known limit: if GitHub's open-PR list still contains the PR just after it closed, the script treats it as open again and deletes nothing, with exit 0 and the note. The AC-26 proof compares the lists, so it would show there.

## Error handling

| Condition | Exit |
|---|---|
| Bad argument or env, any failed or malformed read, incomplete PR list, delete error other than 404 | 2; for reads no delete call has been made |
| Entry left after deletion | 1 |
| No entries | 0 |

A failed delete stops at once; repeating the command is safe.

## Key test scenarios

C-1 to C-12 and the ARCH 9.6 list, through `gh-stub.js`, always asserting the DELETE calls. Fixtures take the branch name from `T1_MAIN`, otherwise the suite fails on the stand-in main. Additional: a PR on page 2 protects its branch; truncated PR list -> exit 2 and no DELETE; `refs/pull/12/merge` and `refs/heads/feature-x2` kept for PR 1 and `feature-x`; stub ignores the `ref` filter in one case, to prove the exact comparison; hostile branch name encoded in the call and printed as one inert line; usage makes no DELETE and sums over all pages.

Size: about 190 lines; stays one file.
