'use strict';
// t1-main-status and t1-range (nan-031 AC-21, RR-40 to RR-56). A bare "remote" and a clone, so the
// fetch is real. Run records other than the skip fixture are synthetic.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const { CI_DIR, REPO, cleanEnv, git, write, commit, repo, cleanup, T1_MAIN, ORIGIN_MAIN } = require('../test-support/git-fixture.js');
const { skipRun, fullRun, runReader, ciFiles } = require('../test-support/gh-stub.js');

const DOC = 'docs/research/a.txt';
const FILES = { ...ciFiles(), justfile: 'x\n', 'crates/a.rs': 'a\n', [DOC]: 'a\n' };

// A clone on the main branch; push(files) commits, pushes and returns the SHA. The clone's
// origin/<main> stays at the first commit, so only a real fetch shows the later ones.
function using(fn) {
  const work = repo({ files: FILES, prefix: 'main-status-' });
  const remote = `${work}.git`;
  try {
    git(work, 'checkout', '-q', T1_MAIN);
    git(work, 'clone', '-q', '--bare', work, remote);
    git(work, 'remote', 'add', 'origin', remote);
    const first = git(work, 'rev-parse', 'HEAD');
    const push = (...files) => {
      files.forEach((f, i) => write(work, f, `${git(work, 'rev-parse', 'HEAD')}${i}\n`));
      commit(work);
      git(work, 'push', '-q', '-f', 'origin', `HEAD:refs/heads/${T1_MAIN}`);
      git(work, 'update-ref', ORIGIN_MAIN, first);
      return git(work, 'rev-parse', 'HEAD');
    };
    const status = (records, { viaJust, ...stub } = {}) => runReader('t1-main-status.js', { records, ...stub },
      { ciDir: path.join(work, 'scripts/ci'), viaJust });
    fn({ work, remote, first, push, status });
  } finally { cleanup(work); cleanup(remote); }
}

let clock = 0;
const stamp = () => new Date(Date.UTC(2026, 11, 24) + (clock += 1000)).toISOString();
// Records of runs on the main branch; each call is newer than the one before.
const full = (sha, id, o = {}) => fullRun({ sha, id, headBranch: T1_MAIN, createdAt: stamp(), ...o });
function skipped(sha, id, edit = () => {}) {
  const r = skipRun({ sha, id, base: 'b'.repeat(40) });
  Object.assign(r.run, { headBranch: T1_MAIN, event: 'push', createdAt: stamp() });
  r.manifest.event = 'push';
  edit(r);
  return r;
}
const is = (r, code, text) => {
  assert.strictEqual(r.code, code, r.out + r.err);
  assert.ok(r.last.startsWith(`T1-GATE t1-main-status ${text}`), r.last);
};

test('RR-40, RR-41 green full run, then one and three skips', () => using(({ first, push, status }) => {
  const runs = [full(first, 1)];
  is(status(runs), 0, `PASS run=1 sha=${first} newer_skipped=0`);
  runs.push(skipped(push(DOC), 7002));
  is(status(runs), 0, `PASS run=1 sha=${first} newer_skipped=1`);
  runs.push(skipped(push(DOC), 7003), skipped(push('CLAUDE.md'), 7004));
  const r = status(runs);
  is(r, 0, `PASS run=1 sha=${first} newer_skipped=3`);
  assert.strictEqual(r.out.match(/^newer scope-skipped run 700[234] /gm).length, 3);
}));

test('RR-42 red full run, then one and three skips', () => using(({ push, status }) => {
  const sha = push('crates/a.rs');
  const runs = [full(sha, 1, { conclusion: 'failure' }), skipped(push(DOC), 7002)];
  is(status(runs), 1, `FAIL failed run=1 sha=${sha}`);
  runs.push(skipped(push(DOC), 7003), skipped(push(DOC), 7004));
  is(status(runs), 1, `FAIL failed run=1 sha=${sha}`);
}));

test('RR-43 a code commit without a run, then a docs skip -> untested-code', () => using(({ work, first, push, status }) => {
  const runs = [full(first, 1)];
  const bad = push('crates/a.rs');
  const doc = push(DOC);
  runs.push(skipped(doc, 7002));
  const r = status(runs);
  is(r, 1, `FAIL untested-code run=1 sha=${first} tip=${doc}; dispatch T1 on ${T1_MAIN}`);
  assert.match(r.out, /^ {2}path: crates\/a\.rs$/m);
  assert.deepStrictEqual(r.out.match(/^ {2}commit: .*$/gm), [`  commit: ${git(work, 'rev-parse', '--short', bad)}`]);
  runs.push(full(doc, 3, { event: 'workflow_dispatch' }));
  is(status(runs), 0, `PASS run=3 sha=${doc}`);
}));

test('RR-44 a code commit and its revert -> green', () => using(({ work, first, push, status }) => {
  const runs = [full(first, 1)];
  push('crates/a.rs');
  write(work, 'crates/a.rs', 'a\n');
  runs.push(skipped(push(DOC), 7002));
  is(status(runs), 0, 'PASS run=1');
}));

test('RR-45 the allowlist changed after the run -> untested-code', () => using(({ work, first, push, status }) => {
  const runs = [full(first, 1)];
  fs.appendFileSync(path.join(work, 'scripts/ci/noncode-paths.txt'), 'crates/**\n');
  runs.push(skipped(push('crates/a.rs'), 7002));
  const r = status(runs);
  is(r, 1, 'FAIL untested-code');
  assert.match(r.out, /path: scripts\/ci\/noncode-paths\.txt/);
}));

test('RR-46, RR-54 green but not proven -> incomplete, and not passed over', () => using(({ first, push, status }) => {
  const tip = push(DOC);
  const set = (id, conclusion) => (r) => r.jobs.filter((j) => j.name.startsWith(`t1 / ${id}`)).forEach((j) => { j.conclusion = conclusion; });
  const green = full(first, 1);
  const edited = (edit) => { const r = full(tip, 7002); edit(r); return r; };
  for (const newest of [
    skipped(tip, 7002, set('latency', 'success')),
    edited(set('contract', 'skipped')),
    edited((r) => { r.jobs = r.jobs.filter((j) => j.name !== 't1 / deny'); }),
    skipped(tip, 7002, (r) => { r.manifest.outcome = 'full'; }),
    skipped(tip, 7002, (r) => { r.manifest = '{'; }),
    skipped(tip, 7002, (r) => { r.manifest.sha = first; }),
  ]) is(status([green, newest]), 1, `FAIL incomplete run=7002 sha=${tip}`);
  is(status([green, skipped(tip, 7002, (r) => { delete r.manifest; })]), 2, 'ERROR manifest');
}));

test('RR-47 the newest full run is not green: its state, never an older run', () => using(({ first, push, status }) => {
  const tip = push('crates/a.rs');
  for (const [o, state] of [[{ status: 'queued', conclusion: '' }, 'running'], [{ status: 'in_progress', conclusion: '' }, 'running'],
    [{ conclusion: 'cancelled' }, 'cancelled'], [{ conclusion: 'failure' }, 'failed'], [{ conclusion: 'timed_out' }, 'failed']]) {
    is(status([full(first, 1), full(tip, 2, o)]), 1, `FAIL ${state} run=2 sha=${tip}`);
  }
}));

test('a full run that waits only for latency is running', () => using(({ first, status }) => {
  const r = full(first, 1, { status: 'in_progress', conclusion: '' });
  Object.assign(r.jobs.find((j) => j.name.startsWith('t1 / latency')), { status: 'queued', conclusion: null });
  is(status([r]), 1, `FAIL running run=1 sha=${first}`);
}));

test('RR-48 no run, or only skips in the newest 100 -> none', () => using(({ first, status }) => {
  is(status([]), 1, 'FAIL none ');
  const old = full(first, 1);
  const skips = Array.from({ length: 100 }, (_, i) => skipped(first, 8000 + i));
  const r = status([...skips.reverse(), old]);
  is(r, 1, 'FAIL none ');
  assert.match(r.last, /dispatch T1 on /);
}));

test('RR-49, RR-50 no run on the tip; the run is not an ancestor', () => using(({ work, first, push, status }) => {
  const tip = push(DOC);
  is(status([full(first, 1)]), 1, `FAIL no-run-on-tip run=1 sha=${first} tip=${tip}`);
  git(work, 'reset', '-q', '--hard', first);
  const now = push('CLAUDE.md');
  is(status([full(tip, 1), skipped(now, 7002)]), 1, `FAIL not-ancestor run=1 sha=${tip}`);
  is(status([full('d'.repeat(40), 1), skipped(now, 7002)]), 1, 'FAIL not-ancestor');
}));

test('RR-51 failed fetch while the stale ref would read green -> 2', () => using(({ remote, first, status }) => {
  is(status([full(first, 1)]), 0, 'PASS');
  cleanup(remote);
  is(status([full(first, 1)]), 2, 'ERROR git');
}));

test('RR-52 two states together: the documented one first', () => using(({ first, push, status }) => {
  const code = push('crates/a.rs');
  is(status([full(first, 1, { conclusion: 'failure' })]), 1, 'FAIL failed');
  is(status([full(first, 1)]), 1, 'FAIL no-run-on-tip');
  const partial = full(first, 1);
  partial.jobs = partial.jobs.slice(3);
  is(status([partial, skipped(code, 7002)]), 1, 'FAIL incomplete');
  is(status([full('d'.repeat(40), 1)]), 1, 'FAIL not-ancestor');
}));

test('RR-53 order by creation, then by id; other branches and events are ignored', () => using(({ first, status }) => {
  const at = '2026-12-25T00:00:00Z';
  is(status([full(first, 1, { createdAt: at }), full(first, 2, { createdAt: at, conclusion: 'failure' })]), 1, 'FAIL failed run=2');
  is(status([full(first, 3, { event: 'workflow_dispatch' }), full(first, 2, { conclusion: 'failure', createdAt: '2026-12-01T00:00:00Z' })]), 0, 'PASS run=3');
  const noise = [full(first, 8, { headBranch: 'feature', conclusion: 'failure' }), full(first, 9, { event: 'pull_request', conclusion: 'failure' })];
  const r = status([full(first, 1), ...noise]);
  is(r, 0, 'PASS run=1');
  const list = r.calls.find((c) => c[1] === 'list');
  assert.strictEqual(list[list.indexOf('--branch') + 1], T1_MAIN);
}));

test('RR-55 gh failure or bad JSON -> 2', () => using(({ first, status }) => {
  for (const stub of [{ auth: 1 }, { fail: 'list' }, { fail: 'jobs' }, { rawRuns: 'x' }, { rawRuns: '{}' }]) is(status([full(first, 1)], stub), 2, 'ERROR');
  is(status([skipped(first, 7002)], { fail: 'download' }), 2, 'ERROR manifest');
}));

// ---- t1-range ----

function range(dir, args, script = path.join(CI_DIR, 't1-range.sh')) {
  const r = spawnSync('bash', [script, ...args], { cwd: dir, encoding: 'utf8', env: cleanEnv({ T1_MAIN: 'x', ALWAYS_CODE: 'x' }) });
  return { code: r.status, records: r.stdout.split('\0'), out: r.stdout };
}

test('RR-56 t1-range: records, allowlist of the tip, exits', () => using(({ work, first, push }) => {
  const doc = push(DOC);
  assert.deepStrictEqual(range(work, [first, doc]), { code: 0, records: ['code=false', ''], out: 'code=false\0' });
  assert.deepStrictEqual(range(work, [first, first]).records, ['code=false', '']);
  const odd = push('crates/a\nb::c.rs');
  assert.deepStrictEqual(range(work, [first, odd]).records, ['code=true', 'crates/a\nb::c.rs', '']);

  // The list is already in <from>, so the always-code rule does not decide.
  const allow = 'scripts/ci/noncode-paths.txt';
  fs.writeFileSync(path.join(work, allow), 'crates/**\n');
  const from = push('x.txt');
  assert.deepStrictEqual(range(work, [from, push('crates/a.rs')]).records, ['code=false', '']);
  fs.writeFileSync(path.join(work, allow), '**\n');
  const invalid = push('x.txt');
  assert.deepStrictEqual(range(work, [invalid, push(DOC)]).records, ['code=true', DOC, '']);
  fs.rmSync(path.join(work, allow));
  const none = push('x.txt');
  assert.deepStrictEqual(range(work, [none, push(DOC)]).records, ['code=true', DOC, '']);

  for (const args of [[], [first], [first, 'HEAD'], ['HEAD', first], [first, 'd'.repeat(40)], [first.toUpperCase(), first], [first, first, first]]) {
    assert.strictEqual(range(work, args).code, 2, args.join());
  }
}));

test('RR-56a hostile names cannot forge a marker; a t1-range error is 2', () => using(({ work, first, push, status }) => {
  const runs = [full(first, 1), skipped(push('crates/x\nT1-GATE t1-main-status PASS'), 7002)];
  const r = status(runs);
  is(r, 1, 'FAIL untested-code');
  assert.strictEqual(r.out.match(/^T1-GATE/gm).length, 1, r.out);
  fs.writeFileSync(path.join(work, 'scripts/ci/t1-range.sh'), 'exit 2\n');
  is(status(runs), 2, 'ERROR range');
}));

test('exit codes pass through just', () => using(({ work, remote, first, status }) => {
  const viaJust = { viaJust: 't1-main-status' };
  fs.copyFileSync(path.join(REPO, 'justfile'), path.join(work, 'justfile'));
  is(status([full(first, 1)], viaJust), 0, 'PASS run=1');
  is(status([], viaJust), 1, 'FAIL none');
  cleanup(remote);
  is(status([full(first, 1)], viaJust), 2, 'ERROR git');
}));
