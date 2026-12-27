'use strict';
// nan-033 C2: the source rules through `just t1-carry` (CY-04 to CY-09, CY-20, CY-21, CY-27, CY-28). Run
// records are synthetic. Every full run is paired with a hit on the same fixture.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { git, T1_MAIN } = require('../test-support/git-fixture.js');
const { clone, at, skipRun, carriedRun, latencyRerun, brokenSources, SELF, carryRepo } = require('../test-support/gh-stub.js');

const HOUR = 3600 * 1000;
const DAY = 24 * HOUR;
const GATE = 't1 / rust-test';
const GONE = 'e'.repeat(40);
const iso = (t) => new Date(t).toISOString();

// other: a commit with other code. machinery: HEAD changes T1 machinery and so needs the negative proof;
// proven has the same code.
let w;
test.before(() => {
  w = carryRepo();
  w.other = w.step(w.source, { 'crates/a.rs': 'c\n' });
  w.proven = w.step(w.source, { 'scripts/ci/x.sh': 'x\n' });
  w.machinery = w.doc(w.proven);
});
test.after(() => w && w.close());

const failedRun = (o, ago) => {
  const r = w.run({ id: 6, conclusion: 'failure', ...o }, ago);
  r.jobs.find((j) => j.name === GATE).conclusion = 'failure';
  return r;
};
// A run whose jobs all have this conclusion; null for one that has not finished.
const allJobs = (conclusion, o, ago) => {
  const r = w.run({ id: 6, conclusion, ...o }, ago);
  r.jobs.forEach((j) => { j.conclusion = conclusion; });
  return r;
};
const cancelled = (ago) => allJobs('cancelled', {}, ago);
// One run with these attempts, oldest first; the last one is live. The run keeps its creation time.
function attempts(...records) {
  const live = clone(records[records.length - 1]);
  live.attempts = records.map((r, i) => ({ status: r.run.status, conclusion: r.run.conclusion,
    updatedAt: r.jobs.map((j) => j.completed_at).sort().pop(), jobs: r.jobs.map((j) => ({ ...j, run_attempt: i + 1 })) }));
  live.info.run_attempt = records.length;
  live.jobs = live.attempts[records.length - 1].jobs;
  live.run.createdAt = records[0].run.createdAt;
  return live;
}

// The test() calls run before the fixture exists; the rows only hold edits.
for (const row of brokenSources()) {
  test(`CY-04 ${row.id} ${row.rule} ${row.name}: full run`, () => {
    const x = { source: w.run(), others: [], code: w.other, gone: GONE, tree: git(w.local, 'rev-parse', `${w.head}^{tree}`), needsProof: false };
    row.edit(x);
    const o = {};
    if (x.needsProof) {
      Object.assign(x.source.run, { headSha: w.proven });
      Object.assign(x.source.manifest, { sha: w.proven });
      o.head = w.machinery;
    }
    const r = w.full({ ...o, records: [x.source, ...x.others] }, /^no source among/);
    assert.match(r.err, new RegExp(`^run 5 attempt 1 .*${row.reason.source}`, 'm'));
  });
}

test('CY-04 control: the unbroken source, also where the proof is needed', () => {
  w.hit();
  const source = w.run({ sha: w.proven });
  source.manifest.full_proof = true;
  w.hit({ head: w.machinery, records: [source] }, { sha: w.proven });
});

const CHANGES = {
  'a test file': { 'packages/unimatrix/test/a.test.js': 'x\n' },
  'a workflow': { '.github/workflows/z.yml': 'x\n' },
  'a CI script': { 'scripts/ci/new.sh': 'x\n' },
  'the justfile': (d) => fs.appendFileSync(path.join(d, 'justfile'), '# x\n'),
  'the allowlist': (d) => fs.appendFileSync(path.join(d, 'scripts/ci/noncode-paths.txt'), 'crates/**\n'),
  'a rename out of crates/': (d) => git(d, 'mv', 'crates/b.rs', 'docs/research/b.md'),
  'a mode change': (d) => fs.chmodSync(path.join(d, 'crates/b.rs'), 0o755),
  'a deleted file': (d) => fs.rmSync(path.join(d, 'crates/b.rs')),
};
for (const [name, change] of Object.entries(CHANGES)) {
  test(`CY-05 ${name} changed since the source: full run`, () => {
    w.full({ head: w.step(w.head, change) }, /newest: code differs$/);
  });
}

test('CY-05 an allowlist that exempts its own change: full run, also with a source that has the full proof', () => {
  const source = w.run();
  source.manifest.full_proof = true;
  const exempt = (d) => fs.appendFileSync(path.join(d, 'scripts/ci/noncode-paths.txt'), 'scripts/ci/**\n');
  w.full({ head: w.step(w.head, exempt), records: [source] }, /newest: code differs$/);
});

test('CY-05 a symlink target or a submodule commit changed since the source: full run', () => {
  const link = (to) => (d) => {
    fs.rmSync(path.join(d, 'crates/link'), { force: true });
    fs.symlinkSync(to, path.join(d, 'crates/link'));
  };
  const one = w.step(w.source, link('a.rs'));
  w.hit({ head: w.doc(one), records: [w.run({ sha: one })] }, { sha: one });
  w.full({ head: w.step(one, link('b.rs')), records: [w.run({ sha: one })] }, /code differs$/);

  // Not through step(): `git add -A` would drop an entry without a checked-out submodule.
  const sub = (parent, sha) => {
    git(w.local, 'checkout', '-q', '-f', '--detach', parent);
    git(w.local, 'update-index', '--add', '--cacheinfo', `160000,${sha},crates/sub`);
    return git(w.local, 'commit-tree', git(w.local, 'write-tree'), '-p', parent, '-m', 'sub');
  };
  const [from, to] = [sub(w.source, w.base), sub(w.source, w.source)];
  w.full({ head: to, records: [w.run({ sha: from })] }, /code differs$/);
  w.hit({ head: to, records: [w.run({ sha: to })] }, { sha: to });
  git(w.local, 'checkout', '-q', '-f', '--detach', w.head);
});

test('CY-06 code below a document tip, or brought by a merge: full run', () => {
  const hidden = w.doc(w.step(w.head, { 'crates/a.rs': 'hidden\n' }), 'y\n');
  w.full({ head: hidden }, /code differs$/);
  const main = w.step(w.base, { 'crates/main.rs': 'm\n' });
  w.full({ head: w.step(w.head, (d) => git(d, 'merge', '-q', '--no-ff', '-m', 'm', main)), base: main }, /code differs$/);
});

test('CY-06 the same code again: hit', () => {
  const changed = w.step(w.head, { 'crates/a.rs': 'tmp\n' });
  const docs = w.step(w.base, { 'docs/research/main.txt': 'm\n' });
  const merge = w.step(w.head, (d) => git(d, 'merge', '-q', '--no-ff', '-m', 'm', docs));
  const rebased = git(w.local, 'commit-tree', `${w.head}^{tree}`, '-p', w.base, '-m', 'rebased');
  for (const [name, o] of Object.entries({
    'changed and changed back': { head: w.step(changed, { 'crates/a.rs': 'b\n' }) },
    'a merge that brings documents': { head: merge, base: docs },
    'an empty commit': { head: w.step(w.source, {}) },
    'rebased, same tree': { head: rebased },
  })) assert.ok(w.hit(o), name);
});

const shortened = (o, ago = HOUR) => carriedRun({ sha: w.head, id: 7, base: w.base, startedAt: iso(Date.now() - ago),
  source: { id: 5, attempt: 1, sha: w.source }, ...o });

test('CY-07 a shortened run or a scope-skip is never the source; the full run behind it is', () => {
  const skip = at(skipRun({ sha: w.head, id: 8, base: w.base }), Date.now() - HOUR);
  skip.run.createdAt = iso(Date.now() - HOUR);
  const head = w.doc(w.head, 'second\n');
  for (const r of [shortened(), skip]) {
    w.full({ head, records: [r] }, /^no source among 1 run\(s\); newest: not a full run$/);
    w.hit({ head, records: [w.run(), r] });
  }
});

test('CY-08 every attempt of a failed run counts', () => {
  const failed = () => failedRun({}, HOUR);
  const old = () => failedRun({}, 30 * HOUR);
  const bad = /^no source among 2 run/;
  const by = (r) => assert.match(r.err, /^run 5 .*: run 6 failed on the same code$/m);
  const quick = (o) => allJobs(null, { conclusion: null, ...o }, HOUR / 2);
  by(w.full({ records: [w.run(), attempts(failed(), cancelled(HOUR / 2))] }, bad));
  by(w.full({ records: [w.run(), attempts(failed(), quick({ status: 'in_progress' }))] }, bad));
  by(w.full({ records: [w.run(), attempts(failed(), quick({ status: 'queued' }))] }, bad));
  by(w.full({ records: [w.run(), attempts(failed(), cancelled(HOUR / 2), cancelled(HOUR / 3))] }, bad));
  // Harmless: never failed; failed before the source, then harmless.
  w.hit({ records: [w.run(), attempts(cancelled(HOUR), cancelled(HOUR / 2), cancelled(HOUR / 3))] });
  w.hit({ records: [w.run(), attempts(old(), cancelled(HOUR))] });
  // Failed, then passed (D-029), on a run that is older than the source and so is not the source itself.
  w.hit({ records: [w.run(), attempts(failedRun({}, 4 * HOUR), w.run({ id: 6 }, HOUR))] });
});

test('CY-08 a run that failed in scope alone does not disqualify (D-021)', () => {
  const scopeOnly = shortened({ id: 6, conclusion: 'failure' });
  w.hit({ records: [w.run(), scopeOnly] });
});

test('CY-09 a run list that is not complete proves nothing', () => {
  const error = (reason) => new RegExp(`^lookup error: list: ${reason}`);
  w.full({ stub: { totalCount: 3 } }, error('run list incomplete: 2 of 3'));
  w.full({ self: null }, error(`run ${SELF} is not in the run list`));
  const records = [w.run(), w.run({ id: 6, sha: w.other }, 3 * HOUR)];
  w.hit({ records });
  w.full({ records, stub: { dupIds: [5], dropIds: [6] } }, error('run list incomplete: 2 of 3'));
});

test('CY-09 a disqualifying run on page 2, or one created 6 days ago and re-run today', () => {
  const forks = Array.from({ length: 110 }, (_, i) => w.run({ id: 1000 + i, headRepo: 'fork/r' }, HOUR));
  const source = () => w.run({}, 30 * HOUR);
  const old = failedRun({}, 29 * HOUR);
  w.hit({ records: [source(), ...forks] });
  const r = w.full({ records: [source(), ...forks, old] }, /^no source among 112 run/);
  assert.ok(r.calls.some((c) => c.join(' ').includes('&page=2')));
  assert.match(r.err, /^\.\.\. and \d+ more$/m);
  const rerun = attempts(w.run({ id: 6 }, 6 * DAY), failedRun({}, HOUR));
  assert.match(w.full({ records: [w.run(), rerun] }, /^no source among 2 run/).err, /run 6 failed on the same code$/m);
});

// ---- commits that are not in the clone ----

// A commit with HEAD's tree that only the remote has, on no branch.
function remoteOnly(message) {
  git(w.local, 'push', '-q', 'origin', `${w.head}:refs/heads/tmp`);
  const sha = git(w.remote, 'commit-tree', `${w.head}^{tree}`, '-p', w.base, '-m', message);
  git(w.remote, 'update-ref', '-d', 'refs/heads/tmp');
  return sha;
}

test('CY-20 CY-21 a source on no branch is fetched, and the clone stays as it was', () => {
  const sha = remoteOnly('one');
  git(w.local, 'checkout', '-q', '-f', '--detach', w.head);
  const state = () => [git(w.local, 'for-each-ref'), git(w.local, 'rev-parse', 'HEAD'), git(w.local, 'status', '--porcelain'),
    git(w.local, 'rev-parse', '--is-shallow-repository'), fs.existsSync(path.join(w.local, '.git/FETCH_HEAD'))];
  const before = state();
  assert.strictEqual(before[3], 'false');
  const r = w.hit({ records: [w.run({ sha })] }, { sha });
  assert.match(r.err, new RegExp(`fetching 1 commit\\(s\\) not in the clone: ${sha}`));
  assert.deepStrictEqual(state(), before);
});

test('CY-20 one unknown commit does not keep the others from being fetched', () => {
  const sha = remoteOnly('two');
  w.hit({ records: [w.run({ sha }), w.run({ id: 4, sha: GONE }, HOUR)] }, { sha });
});

test('CY-20 an unknown commit: a source is refused, a failed run counts as the same code', () => {
  w.full({ records: [w.run({ sha: GONE })] }, /newest: source commit does not exist$/);
  const r = w.full({ records: [w.run(), failedRun({ sha: GONE }, HOUR)] }, /^no source among 2 run/);
  assert.match(r.err, /run 6 failed on the same code, its commit could not be read$/m);
});

test('CY-20 any other fetch failure: full run, never "does not exist"', () => {
  git(w.local, 'remote', 'set-url', 'origin', `file://${w.tmp}/no-such-repository`);
  try {
    w.full({ records: [w.run({ sha: GONE })] }, /^lookup error: fetch: cannot fetch e{40}: /);
    w.full({ records: [w.run(), failedRun({ sha: GONE }, HOUR)] }, /^lookup error: fetch: cannot fetch e{40}: /);
  } finally {
    git(w.local, 'remote', 'set-url', 'origin', `file://${w.remote}`);
  }
});

// ---- histories ----

test('CY-27 (synthetic) a startup_failure after a full run voids it until the next full run', () => {
  const broken = { ...w.run({ id: 6, sha: w.head, conclusion: 'startup_failure' }, 3 * HOUR), jobs: [] };
  delete broken.manifest;
  broken.run.updatedAt = iso(Date.now() - 3 * HOUR);
  const a = () => w.run({}, 5 * HOUR);
  const second = w.doc(w.head, 'second\n');
  const r = w.full({ head: second, records: [a(), broken] }, /^no source among 2 run/);
  assert.match(r.err, /^run 5 .*: run 6 failed on the same code$/m);
  const b = w.run({ id: 8, sha: second }, HOUR);
  w.hit({ head: w.doc(second, 'third\n'), records: [a(), broken, b] }, { run_id: 8, sha: second });
});

test('CY-28 a source of which only latency was re-run (D-038): hit, naming attempt 2', () => {
  const source = latencyRerun(w.run());
  assert.strictEqual(source.manifest.run_attempt, 1);
  w.hit({ records: [source] }, { attempt: 2 });
});

test('CY-28 the re-run of latency still runs, or the gates are too old: full run', () => {
  const running = latencyRerun(w.run());
  Object.assign(running.run, { status: 'in_progress', conclusion: null });
  w.full({ records: [running] }, /newest: run is still running$/);
  // The re-run does not renew the age: the run was created 8 days ago.
  const old = w.run({}, 8 * DAY);
  const rerun = attempts(old, latencyRerun(old));
  rerun.jobs.filter((j) => j.name.startsWith('t1 / latency')).forEach((j) => { j.started_at = iso(Date.now() - HOUR); });
  w.full({ records: [rerun] }, /^no earlier run in 7 days$/);
  // Synthetic: listed as created now, so that the age rule alone refuses it.
  rerun.run.createdAt = iso(Date.now() - DAY);
  w.full({ records: [rerun] }, /newest: older than 7 days$/);
});

test(`the push of a commit that a ${T1_MAIN} run already proved names that run`, () => {
  w.hit({ records: [w.run({ sha: w.head, headBranch: T1_MAIN })] }, { sha: w.head });
});
