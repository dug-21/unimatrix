'use strict';
// nan-033 C2: what the push itself decides in `just t1-carry`: earlier attempts (ADR-003 #6277), cache-key
// inputs and cold caches of the main branch (ADR-005 #6309), the negative proof (D-015).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { git, T1_MAIN } = require('../test-support/git-fixture.js');
const { SELF, carriedRun, carryRepo } = require('../test-support/gh-stub.js');

const HOUR = 3600 * 1000;
const DAY = 24 * HOUR;
const GATE = 't1 / rust-test';
const MAIN = `refs/heads/${T1_MAIN}`;
const iso = (t) => new Date(t).toISOString();

let w;
test.before(() => { w = carryRepo(); });
test.after(() => w && w.close());

const failedRun = (o, ago) => {
  const r = w.run({ id: 6, conclusion: 'failure', ...o }, ago);
  r.jobs.find((j) => j.name === GATE).conclusion = 'failure';
  return r;
};
// A full green run with the negative proof.
const proven = (o, ago) => {
  const r = w.run(o, ago);
  r.manifest.full_proof = true;
  return r;
};

// ---- CY-10: this run is a re-run ----

// The run that asks, on attempt 2 or later. edit(earlier) changes the jobs of attempt 1.
function again({ attempt = 2, edit = () => {} } = {}) {
  const r = carriedRun({ sha: w.head, id: SELF, base: w.base, attempt, startedAt: iso(Date.now() - HOUR / 2),
    source: { id: 5, attempt: 1, sha: w.source } });
  Object.assign(r.run, { status: 'in_progress', conclusion: null });
  r.attempts.forEach((a, i) => a.jobs.forEach((j) => { j.run_attempt = i + 1; }));
  edit(r.attempts[0]);
  return r;
}

test('CY-10 a shortened run is run again: the source is chosen anew', () => {
  w.hit({ self: again() }, { decided_attempt: 2 });
  w.hit({ self: again({ attempt: 3 }) }, { decided_attempt: 3 });
  w.full({ self: again(), records: [w.run({}, 8 * DAY)] }, /^no earlier run in 7 days$/);
  const r = w.full({ self: again(), records: [w.run(), failedRun({}, HOUR)] }, /^no source among 2 run/);
  assert.match(r.err, /^run 5 .*: run 6 failed on the same code$/m);
});

test('CY-10 an earlier attempt that started a gate, or is not listed: full run, whatever source exists', () => {
  const ran = (conclusion) => (a) => { a.jobs.find((j) => j.name === GATE).conclusion = conclusion; };
  for (const edit of [ran('failure'), ran('cancelled'), ran('success'), ran(null), (a) => { a.jobs = []; }]) {
    for (const attempt of [2, 3]) w.full({ self: again({ attempt, edit }) }, /^an earlier attempt of this run started gates$/);
  }
});

// ---- CY-11: cache keys ----

const KEYS = {
  '**/Cargo.toml': 'crates/a/Cargo.toml', '**/Cargo.lock': 'Cargo.lock', '**/.cargo/**': '.cargo/config.toml',
  '**/rust-toolchain': 'rust-toolchain', '**/rust-toolchain.toml': 'rust-toolchain.toml', justfile: 'justfile',
  '.github/workflows/t1-jobs.yml': '.github/workflows/t1-jobs.yml', '.github/actions/**': '.github/actions/t1-provision/action.yml',
  'scripts/ci/ci-env.sh': 'scripts/ci/ci-env.sh', 'scripts/ci/model.lock': 'scripts/ci/model.lock',
};
for (const [pattern, file] of Object.entries(KEYS)) {
  test(`CY-11 ${pattern} changed by a push to the main branch: full run although a source has equal content`, () => {
    const head = w.step(w.head, (d) => {
      fs.mkdirSync(path.dirname(path.join(d, file)), { recursive: true });
      fs.appendFileSync(path.join(d, file), '# x\n');
    });
    const o = { head, base: w.head, records: [proven({ sha: head })] };
    const r = w.full({ ...o, ref: MAIN }, /^1 cache-key input\(s\) changed$/);
    assert.ok(r.err.includes(`cache-key input: ${file}\n`), r.err);
    w.hit(o, { sha: head });
  });
}

test('CY-11 every pattern of the list has a case', () => {
  const list = fs.readFileSync(path.join(__dirname, '../rust-cache-paths.txt'), 'utf8').split('\n').filter((l) => l && !l.startsWith('#'));
  assert.deepStrictEqual(Object.keys(KEYS).sort(), list.sort());
});

test('CY-11 at most 20 cache-key inputs are printed', () => {
  const head = w.step(w.head, Object.fromEntries(Array.from({ length: 23 }, (_, i) => [`crates/c${i}/Cargo.toml`, 'x\n'])));
  const r = w.full({ head, base: w.head, ref: MAIN }, /^23 cache-key input\(s\) changed$/);
  assert.strictEqual(r.err.match(/^cache-key input: /gm).length, 20);
  assert.match(r.err, /^\.\.\. and 3 more$/m);
});

// ---- CY-12: cold caches ----

test('CY-12 the previous push to the main branch did not succeed: warned once, still shortened', () => {
  const before = w.step(w.source, { 'crates/a.rs': 'before\n' });
  const head = w.step(before, { 'crates/a.rs': 'b\n' });
  const push = (records, o = {}) => w.hit({ head, base: before, ref: MAIN, records: [w.run(), ...records], ...o });
  const warned = (r) => {
    const text = `Caches of ${T1_MAIN} may be cold: run 6 on the previous push did not succeed. Fix: dispatch T1 on ${T1_MAIN}.\n`;
    assert.ok(r.err.includes(text), r.err);
    assert.strictEqual(r.summary, text);
  };
  const silent = (r) => {
    assert.doesNotMatch(r.log, /cold/);
    assert.strictEqual(r.summary, '');
  };
  const failed = () => failedRun({ sha: before }, HOUR);
  warned(push([failed()]));
  warned(push([w.run({ id: 6, sha: before, status: 'in_progress', conclusion: null }, HOUR)]));
  // The warning that the summary cannot be written goes to the log, not into the answer.
  assert.match(push([failed()], { env: { GITHUB_STEP_SUMMARY: w.tmp } }).err, /run summary not written/);
  // Only the newest run on that commit counts.
  warned(push([failed(), w.run({ id: 7, sha: before }, 3 * HOUR)]));
  silent(push([failed(), w.run({ id: 7, sha: before }, HOUR / 2)]));
  silent(push([w.run({ id: 6, sha: before }, HOUR)]));
  silent(push([]));
  silent(push([failed()], { ref: 'refs/heads/feature' }));

  // The next push follows a shortened run.
  const next = w.doc(head, 'next\n');
  const short = carriedRun({ sha: head, id: 8, base: before, startedAt: iso(Date.now() - HOUR / 2), source: { id: 5, attempt: 1, sha: w.source } });
  silent(push([failed(), short], { head: next, base: head }));
});

// ---- CY-13, CY-25: the negative proof ----

test('CY-13 a change that needs the negative proof needs a source that has it', () => {
  const sha = w.step(w.source, { 'scripts/ci/x.sh': 'x\n' });
  const head = w.doc(sha);
  w.hit({ head, records: [proven({ sha })] }, { sha });
  for (const value of [false, null, undefined]) {
    const source = w.run({ sha });
    source.manifest.full_proof = value;
    w.full({ head, records: [source] }, /newest: source has no full negative proof$/);
  }
});

test('CY-13 a path question that cannot be answered: full run, also with a proven source', () => {
  for (const [script, reason] of [
    ['exit 2', /^lookup error: paths: t1-paths\.sh failed$/],
    ["printf 'hit=false'", /^lookup error: paths: t1-paths\.sh failed$/],
    ["printf 'hit=true\\0scripts/ci/x'", /^lookup error: paths: t1-paths\.sh failed$/],
    ["printf 'hit=true\\0'", /^lookup error: paths: unexpected t1-paths\.sh output$/],
  ]) {
    for (const source of [w.run(), proven()]) {
      for (const ref of [undefined, MAIN]) w.full({ ref, records: [source], files: { 't1-paths.sh': `${script}\n` } }, reason);
    }
  }
});

test('CY-25 a push of two commits, the first of which touches T1 machinery: the proof is needed', () => {
  const first = w.step(w.source, { 'scripts/ci/x.sh': 'x\n' });
  const head = w.doc(first);
  const o = { head, base: w.source, ref: MAIN };
  w.full({ ...o, records: [w.run({ sha: head })] }, /newest: source has no full negative proof$/);
  w.hit({ ...o, records: [proven({ sha: head })] }, { sha: head });
  // The last commit alone does not need it.
  w.hit({ ...o, base: first, records: [w.run({ sha: head })] }, { sha: head });
  assert.strictEqual(git(w.local, 'rev-parse', 'HEAD'), head);
});
