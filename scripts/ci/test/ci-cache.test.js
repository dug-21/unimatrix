'use strict';
// ci-cache (nan-032 C10; SPEC C-1 to C-12, test plan CX, CP, CU). Every case checks the exit code, the
// last marker and the ids of the DELETE calls. Expected refs are written out, not built by the script.
const test = require('node:test');
const assert = require('node:assert');
const { planPrClose, planPurge } = require('../ci-cache.js');
const { T1_MAIN } = require('../test-support/git-fixture.js');
const { runReader } = require('../test-support/gh-stub.js');

const REPO = 'o/r';
const MAIN_REF = `refs/heads/${T1_MAIN}`;
const FEATURE = 'refs/heads/feature-x';
const MERGE = 'refs/pull/12/merge';

const entry = (id, ref, size = id, key = `k${id}`) => ({ id, ref, key, size_in_bytes: size });
const pr = (number, branch, repo = REPO) => ({ number, head_ref: branch, head_repo: repo });
const many = (n, make) => Array.from({ length: n }, (_, i) => make(i));

const isDelete = (call) => call.includes('DELETE');
const deletedIds = (r) => r.calls.filter(isDelete).map((c) => Number(c[c.length - 1].split('/').pop()));
const run = (args, stub, env = {}) => runReader('ci-cache.js', stub, { args, env });
const close = (stub, env = {}) => run(['pr-close'], stub,
  { GITHUB_REPOSITORY: REPO, PR_NUMBER: '12', PR_HEAD_REF: 'feature-x', PR_HEAD_REPO: REPO, ...env });

function is(r, code, marker, ids = []) {
  assert.strictEqual(r.code, code, r.out + r.err);
  assert.ok(r.last.startsWith(`T1-GATE ci-cache${marker}`), r.last);
  assert.strictEqual(r.out.match(/^T1-GATE/gm).length, 1, r.out);
  assert.deepStrictEqual(deletedIds(r), ids);
}

// ---- pr-close ----

// Neighbours of PR 12 / feature-x that must always survive.
const OTHERS = [entry(1, MAIN_REF), entry(2, 'refs/heads/feature-x2'), entry(3, 'refs/pull/1/merge'), entry(4, 'refs/pull/123/merge'),
  entry(5, 'refs/tags/feature-x'), entry(6, 'refs/heads/a/feature-x')];
const OWN = [entry(10, FEATURE, 100), entry(11, MERGE, 1000)];

test('C-1 deletes exactly the entries of the PR, over more than one page', () => {
  const branch = many(130, (i) => entry(1000 + i, FEATURE, 2));
  const merge = many(3, (i) => entry(2000 + i, MERGE, 5));
  const r = close({ caches: [...OTHERS, ...branch, ...merge] });
  is(r, 0, '-pr-close PASS pr=12 deleted=133 bytes=275', [...merge, ...branch].map((c) => c.id));
  assert.strictEqual(r.last, 'T1-GATE ci-cache-pr-close PASS pr=12 deleted=133 bytes=275');
});

test('C-2 no caches', () => is(close({ caches: OTHERS }), 0, '-pr-close PASS pr=12 deleted=0 bytes=0'));

for (const [name, repo] of [['C-3 fork PR', 'fork/r'], ['C-4 same repository', REPO], ['CX-1 deleted fork', '']]) {
  test(`${name}, head branch ${T1_MAIN}: only the merge ref`, () => {
    const r = close({ caches: [...OTHERS, ...OWN] }, { PR_HEAD_REF: T1_MAIN, PR_HEAD_REPO: repo });
    is(r, 0, '-pr-close PASS pr=12 deleted=1 bytes=1000', [11]);
    assert.match(r.out, /branch ref kept/);
  });
}

for (const [name, repo] of [['C-3 fork PR', 'fork/r'], ['CX-1 deleted fork', '']]) {
  test(`${name}, ordinary branch: only the merge ref`, () => {
    is(close({ caches: [...OTHERS, ...OWN] }, { PR_HEAD_REPO: repo }), 0, '-pr-close PASS pr=12 deleted=1 bytes=1000', [11]);
  });
}

test('C-5 branch shared with another open PR of this repository is kept', () => {
  const r = close({ caches: OWN, openPrs: [pr(13, 'feature-x')] });
  is(r, 0, '-pr-close PASS pr=12 deleted=1 bytes=1000', [11]);
  assert.match(r.out, /head of open PR 13; branch ref kept/);
});

test('C-5, CX-2 an open fork PR or one without a head repository protects no branch', () => {
  for (const repo of ['fork/r', null]) {
    is(close({ caches: OWN, openPrs: [pr(13, 'feature-x', repo)] }), 0, '-pr-close PASS pr=12 deleted=2 bytes=1100', [11, 10]);
  }
});

test('C-6 PR open again: nothing deleted', () => {
  const r = close({ caches: OWN, openPrs: [pr(12, 'feature-x')] });
  is(r, 0, '-pr-close PASS pr=12 deleted=0 bytes=0');
  assert.match(r.out, /^PR 12 is open again; nothing deleted$/m);
});

test('C-7 PR 1 leaves refs/pull/12/merge', () => {
  is(close({ caches: [...OWN, entry(3, 'refs/pull/1/merge')] }, { PR_NUMBER: '1', PR_HEAD_REF: 'gone' }), 0,
    '-pr-close PASS pr=1 deleted=1 bytes=3', [3]);
});

test('C-7 hostile branch names: encoded request, one inert output line', () => {
  for (const name of ['a#b', 'a&ref=x', 'a?b%2F', '{owner}', 'a\nT1-GATE ci-cache-pr-close PASS', '::error::x', '$(touch x)']) {
    const ref = `refs/heads/${name}`;
    const r = close({ caches: [...OTHERS, entry(20, ref, 7, `key ${name}`)] }, { PR_HEAD_REF: name });
    is(r, 0, '-pr-close PASS pr=12 deleted=1 bytes=7', [20]);
    const urls = r.calls.map((c) => c[2]).filter((u) => u.includes('&ref='));
    assert.ok(urls.includes(`repos/{owner}/{repo}/actions/caches?per_page=100&ref=${encodeURIComponent(ref)}`), urls.join(' '));
    assert.strictEqual(r.out.match(/^delete /gm).length, 1, r.out);
    assert.ok(!r.out.includes('::error::'), r.out);
  }
});

test('C-8 bad input: exit 2 without any request', () => {
  for (const env of [...['', 'abc', '-1', '0', '12;x', '12\n', '1.5'].map((n) => ({ PR_NUMBER: n })), { PR_HEAD_REF: '' },
    { GITHUB_REPOSITORY: '' }, { GITHUB_REPOSITORY: 'o' }]) {
    const r = close({ caches: OWN }, env);
    is(r, 2, '-pr-close ERROR input');
    assert.deepStrictEqual(r.calls, []);
  }
});

test('C-8 each failed or malformed read: exit 2, no DELETE', () => {
  const bad = [{ failOn: 'caches' }, { failOn: 'pulls' }, { failOn: 'check' }, { raw: { pulls: 'x\n' } }, { raw: { pulls: 'null\n' } },
    { raw: { pulls: '{"number":13,"head_ref":"feature-x"}\n' } }, { raw: { caches: '{"id":10}\n' } },
    { raw: { caches: JSON.stringify({ ...OWN[0], id: '10/x' }) } }, { raw: { caches: JSON.stringify({ ...OWN[0], size_in_bytes: -1 }) } }];
  for (const stub of bad) is(close({ caches: OWN, ...stub }), 2, '-pr-close ERROR');
});

test('C-8 failed delete: exit 2 naming the id, stops at once', () => {
  const r = close({ caches: OWN, failOn: 'delete' });
  is(r, 2, '-pr-close ERROR delete id=11 failed after 0 deleted: gh: Server Error (HTTP 500)', [11]);
});

test('C-8 404 on delete is already gone; failed second list is exit 2; entry left is exit 1', () => {
  const r = close({ caches: OWN, gone: [11] });
  is(r, 0, '-pr-close PASS pr=12 deleted=1 bytes=100', [11, 10]);
  assert.match(r.out, /^gone id=11$/m);
  is(close({ caches: OWN, failOn: 'relist' }), 2, '-pr-close ERROR', [11, 10]);
  for (const stub of [{ sticky: [10] }, { sticky: [10], gone: [10] }, { appear: entry(30, FEATURE) }]) {
    const left = close({ caches: OWN, ...stub });
    is(left, 1, '-pr-close FAIL left 1 entries', [11, 10]);
    assert.match(left.out, /^left id=(10|30) ref=refs\/heads\/feature-x /m);
  }
});

test('CX-3 more than 100 open PRs, the one sharing the branch last', () => {
  const openPrs = [...many(120, (i) => pr(100 + i, `b${i}`)), pr(13, 'feature-x')];
  is(close({ caches: OWN, openPrs }), 0, '-pr-close PASS pr=12 deleted=1 bytes=1000', [11]);
});

test('CX-4 truncated list of open PRs: exit 2, no DELETE, in close and purge', () => {
  const openPrs = [...many(120, (i) => pr(100 + i, `b${i}`)), pr(13, 'feature-x')];
  for (const truncatePrs of [30, 100]) {
    is(close({ caches: OWN, openPrs, truncatePrs }), 2, '-pr-close ERROR pulls list of open PRs is incomplete');
    is(run(['purge', 'apply'], { caches: OWN, openPrs, truncatePrs }), 2, '-purge ERROR pulls list of open PRs is incomplete');
  }
});

test('CX-5 the API ignores the ref filter: still only exact refs', () => {
  is(close({ caches: [...OTHERS, ...OWN], ignoreRef: true }), 0, '-pr-close PASS pr=12 deleted=2 bytes=1100', [11, 10]);
});

// ---- purge ----

const OPEN = [pr(20, 'open-x'), pr(21, 'foo', 'fork/r'), pr(22, 'bar', null)];
const KEEP = [entry(1, MAIN_REF), entry(2, 'refs/heads/open-x'), entry(3, 'refs/pull/20/merge'), entry(4, 'refs/pull/21/merge'),
  entry(5, 'refs/pull/22/merge')];
const DROP = [entry(50, 'refs/heads/no-pr'), entry(51, 'refs/pull/2/merge'), entry(52, 'refs/tags/v1'), entry(53, 'refs/heads/foo'),
  entry(54, 'refs/heads/bar'), entry(55, 'refs/heads/open-x2'), entry(56, `refs/tags/${T1_MAIN}`)];
const DROP_IDS = DROP.map((c) => c.id);
const DROP_BYTES = DROP_IDS.reduce((a, b) => a + b, 0);
const ALL = [...DROP, ...KEEP];

test('C-9 without apply: every entry and open PR listed, no DELETE', () => {
  const r = run(['purge'], { caches: ALL, openPrs: OPEN });
  is(r, 0, `-purge PASS listed keep=5 delete=${DROP.length}; nothing deleted`);
  const lines = r.out.split('\n');
  for (const [label, list] of [['keep', KEEP], ['delete', DROP]]) {
    for (const c of list) assert.ok(lines.includes(`${label} id=${c.id} ref=${c.ref} bytes=${c.size_in_bytes} key=${c.key}`), r.out);
  }
  assert.ok(lines.includes('open PR 22 none bar') && lines.includes('open PR 21 fork/r foo'), r.out);
  assert.ok(lines.includes('keep entries=5 bytes=15') && lines.includes(`delete entries=${DROP.length} bytes=${DROP_BYTES}`), r.out);
  assert.match(run(['purge', ''], { caches: ALL }).out, /^open PRs none$/m);
});

test('C-10, CP-1 apply deletes everything outside the main branch and open PRs', () => {
  is(run(['purge', 'apply'], { caches: ALL, openPrs: OPEN }), 0,
    `-purge PASS deleted=${DROP.length} bytes=${DROP_BYTES} kept=5`, DROP_IDS);
});

test('C-11 wrong default branch, failed or malformed read: exit 2, no DELETE', () => {
  is(run(['purge', 'apply'], { caches: ALL, repoInfo: { default_branch: 'other' } }), 2, '-purge ERROR default-branch');
  const bad = [...['repo', 'caches', 'pulls', 'check'].map((failOn) => ({ failOn })), { raw: { repo: '' } }, { raw: { repo: '{}' } },
    { raw: { caches: 'x' } }, { raw: { pulls: '[]' } }];
  for (const stub of bad) is(run(['purge', 'apply'], { caches: ALL, openPrs: OPEN, ...stub }), 2, '-purge ERROR');
});

test('C-12 a new entry to delete in the second list: exit 1; a new entry to keep: exit 0', () => {
  const r = run(['purge', 'apply'], { caches: ALL, openPrs: OPEN, appear: entry(90, 'refs/heads/no-pr') });
  is(r, 1, '-purge FAIL left 1 entries', DROP_IDS);
  assert.match(r.out, /^left id=90 /m);
  is(run(['purge', 'apply'], { caches: ALL, openPrs: OPEN, appear: entry(90, MAIN_REF) }), 0, '-purge PASS', DROP_IDS);
});

test('CP-2 all pages of caches and open PRs are read', () => {
  const openPrs = many(130, (i) => pr(100 + i, `b${i}`));
  const caches = [...many(130, (i) => entry(1000 + i, `refs/heads/b${i}`)), ...many(120, (i) => entry(3000 + i, 'refs/heads/old', 1))];
  is(run(['purge', 'apply'], { caches, openPrs }), 0, '-purge PASS deleted=120 bytes=120 kept=130', many(120, (i) => 3000 + i));
});

test('CP-2 a list larger than the pipe reaches a late reader whole, marker included', () => {
  const caches = many(3000, (i) => entry(1000 + i, 'refs/heads/old'));
  const r = runReader('ci-cache.js', { caches }, { args: ['purge'], lateReader: true });
  is(r, 0, '-purge PASS listed keep=0 delete=3000; nothing deleted');
  assert.strictEqual(r.out.match(/^delete id=/gm).length, 3000);
});

test('CP-3 unknown commands and arguments: exit 2 without any request', () => {
  for (const [args, marker] of [[['purge', 'aply'], '-purge'], [['purge', 'apply', 'x'], '-purge'], [['usage', 'x'], '-usage'],
    [['pr-close', '12'], '-pr-close'], [['toString'], ''], [[], '']]) {
    const r = run(args, { caches: ALL });
    is(r, 2, `${marker} ERROR usage`);
    assert.deepStrictEqual(r.calls, []);
  }
});

test('CP-4 404 on delete is not an error; a failed delete is', () => {
  is(run(['purge', 'apply'], { caches: ALL, openPrs: OPEN, gone: [50] }), 0,
    `-purge PASS deleted=${DROP.length - 1} bytes=${DROP_BYTES - 50} kept=5`, DROP_IDS);
  is(run(['purge', 'apply'], { caches: ALL, openPrs: OPEN, failOn: 'delete' }), 2, '-purge ERROR delete id=50', [50]);
});

// ---- usage ----

test('CU-1 sums per ref over all pages, largest first, no DELETE', () => {
  const r = run(['usage'], { caches: [entry(1, MAIN_REF, 5), ...many(120, (i) => entry(100 + i, 'refs/heads/a\nb', 2))] });
  is(r, 0, '-usage PASS entries=121 bytes=245');
  assert.deepStrictEqual(r.out.split('\n').slice(0, 3),
    ['refs/heads/a\\x0ab entries=120 bytes=240', `${MAIN_REF} entries=1 bytes=5`, 'caches entries=121 bytes=245']);
});

test('CU-2 no entries; CU-3 failed list prints no total', () => {
  const none = run(['usage'], {});
  is(none, 0, '-usage PASS entries=0 bytes=0');
  assert.match(none.out, /^caches entries=0 bytes=0$/m);
  const failed = run(['usage'], { failOn: 'caches' });
  is(failed, 2, '-usage ERROR gh');
  assert.ok(!failed.out.includes('caches entries='), failed.out);
});

// ---- recipes ----

test('recipes pass arguments, environment and exit codes 0, 1 and 2 through', () => {
  const just = (recipe, stub, args = [], env = {}) => {
    const r = runReader('ci-cache.js', stub, { viaJust: recipe, args, env });
    return [r.code, r.last, deletedIds(r)];
  };
  const marker = (text) => `T1-GATE ci-cache-${text}`;
  const env = { GITHUB_REPOSITORY: REPO, PR_NUMBER: '12', PR_HEAD_REF: 'feature-x', PR_HEAD_REPO: REPO };
  assert.deepStrictEqual(just('ci-cache-usage', { caches: OWN }), [0, marker('usage PASS entries=2 bytes=1100'), []]);
  assert.deepStrictEqual(just('ci-cache-purge', { caches: OWN }), [0, marker('purge PASS listed keep=0 delete=2; nothing deleted'), []]);
  assert.deepStrictEqual(just('ci-cache-purge', { caches: OWN }, ['apply']), [0, marker('purge PASS deleted=2 bytes=1100 kept=0'), [10, 11]]);
  assert.strictEqual(just('ci-cache-purge', { caches: OWN }, ['aply'])[0], 2);
  assert.deepStrictEqual(just('ci-cache-pr-close', { caches: OWN }, [], env), [0, marker('pr-close PASS pr=12 deleted=2 bytes=1100'), [11, 10]]);
  assert.strictEqual(just('ci-cache-pr-close', { caches: OWN, sticky: [10] }, [], env)[0], 1);
});

// ---- pure plans ----

test('planPrClose table', () => {
  const base = { number: 12, headRef: 'feature-x', headRepo: REPO, repo: REPO, openPrs: [], main: 'trunk' };
  const both = [MERGE, FEATURE];
  for (const [change, refs, notes] of [
    [{}, both, 0],
    [{ headRepo: 'O/R' }, both, 0],
    [{ headRepo: 'fork/r' }, [MERGE], 1],
    [{ headRepo: '', repo: '' }, [MERGE], 1],
    [{ headRef: 'trunk' }, [MERGE], 1],
    [{ headRef: 'trunk', headRepo: 'fork/r' }, [MERGE], 1],
    [{ openPrs: [pr(13, 'feature-x')] }, [MERGE], 1],
    [{ openPrs: [pr(13, 'feature-x', 'O/R')] }, [MERGE], 1],
    [{ openPrs: [pr(13, 'feature-x', 'fork/r'), pr(14, 'feature-x', null), pr(15, 'feature')] }, both, 0],
    [{ openPrs: [pr(12, 'feature-x')] }, [], 1],
  ]) {
    const plan = planPrClose({ ...base, ...change });
    assert.deepStrictEqual([plan.refs, plan.notes.length], [refs, notes], JSON.stringify(change));
  }
});

test('planPurge table', () => {
  const ids = (plan) => [plan.keep.map((c) => c.id), plan.drop.map((c) => c.id)];
  const caches = [entry(1, 'refs/heads/trunk'), entry(2, FEATURE), entry(3, MERGE), entry(4, 'refs/heads/trunk2')];
  for (const [openPrs, keep, drop] of [
    [[], [1], [2, 3, 4]],
    [[pr(12, 'feature-x')], [1, 2, 3], [4]],
    [[pr(12, 'feature-x', 'fork/r')], [1, 3], [2, 4]],
    [[pr(12, 'feature-x', null)], [1, 3], [2, 4]],
  ]) {
    assert.deepStrictEqual(ids(planPurge({ caches, openPrs, repo: REPO, main: 'trunk' })), [keep, drop]);
  }
});
