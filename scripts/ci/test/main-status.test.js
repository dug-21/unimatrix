'use strict';
// t1-main-status and t1-range (nan-031 AC-21, RR-40 to RR-56; shortened runs: nan-033 AC-13, MK-). A bare "remote" and a clone, so the
// fetch is real. Run records other than the skip fixture are synthetic.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const { CI_DIR, REPO, cleanEnv, git, write, commit, repo, cleanup, T1_MAIN, ORIGIN_MAIN } = require('../test-support/git-fixture.js');
const { clone, skipRun, fullRun, carriedRun, at, brokenSources, runReader, ciFiles } = require('../test-support/gh-stub.js');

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

// ---- shortened runs (nan-033 C8). Times are relative to now: the source rules have an age limit. ----

const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const GATE_JOB = 't1 / rust-test';
const LATENCY = 't1 / latency (os=ubuntu-latest, node=22)';
const ago = (ms) => new Date(Date.now() - ms).toISOString();
// A full green run on another branch whose scope job started `ms` ago.
const source = (sha, id = 5, ms = 2 * HOUR, o = {}) => at(fullRun({ sha, id, createdAt: '2026-12-26T15:05:10Z', ...o }), Date.now() - ms);
const job = (r, name, change) => { Object.assign(r.jobs.find((j) => j.name === name), change); return r; };
const failing = (sha, id = 6, ms = HOUR / 2) => job(source(sha, id, ms, { conclusion: 'failure' }), GATE_JOB, { conclusion: 'failure' });
// A shortened push to the main branch, one hour ago.
const shortened = (sha, base, cited, id = 7100) => carriedRun({ sha, id, base, headBranch: T1_MAIN, startedAt: ago(HOUR),
  source: { id: cited.run.databaseId, attempt: cited.info.run_attempt, sha: cited.run.headSha } });
const skippedNow = (sha, id, ms) => skipped(sha, id, (r) => { r.run.createdAt = ago(ms); });
// One record with these records as its attempts; the last one is live.
function attempts(...records) {
  const live = clone(records[records.length - 1]);
  live.attempts = records.map((r, i) => ({ status: r.run.status, conclusion: r.run.conclusion, updatedAt: r.run.updatedAt,
    jobs: r.jobs.map((j) => ({ ...j, run_attempt: i + 1 })) }));
  live.info.run_attempt = records.length;
  live.jobs = live.attempts[records.length - 1].jobs;
  return live;
}

// using() with a merge to the main branch: `head` has new code, which a full run proved as `tested`, a
// commit that only the remote has and that is on no branch.
const merged = (fn) => using((f) => {
  for (const dir of [f.work, f.remote]) git(dir, 'config', 'maintenance.auto', 'false');
  const head = f.push('crates/a.rs');
  const tested = git(f.remote, 'commit-tree', `${head}^{tree}`, '-p', f.first, '-m', 'tested');
  const src = source(tested);
  fn({ ...f, head, tested, src, short: shortened(head, f.first, src) });
});
const proven = (tested, head, attempt = 1) => `PASS run=5 attempt=${attempt} sha=${tested} head=${head} confirmed_by=7100 `;
const unproven = (r, head, reason) => {
  is(r, 1, `FAIL unproven-source run=7100 sha=${head} source=5 `);
  assert.match(r.last, reason);
  assert.ok(r.last.endsWith(`; dispatch T1 on ${T1_MAIN}`), r.last);
};

test('MK-01, MK-06 a shortened push is answered by its source, a commit on no branch and not in the clone', () => merged(({ work, first, head, tested, src, short, status }) => {
  assert.throws(() => git(work, 'cat-file', '-e', tested));
  const r = status([full(first, 1), src, short]);
  is(r, 0, `${proven(tested, head)}newer_skipped=0`);
  assert.match(r.out, new RegExp(`^selected run 7100 \\(push\\) sha=${head} `, 'm'));
  assert.match(r.out, new RegExp(`^source run 5 attempt 1 \\(push\\) sha=${tested} `, 'm'));
}));

test('MK-02 one and three scope-skips on top: the shortened run stays the answer', () => merged(({ head, tested, src, short, push, status }) => {
  const runs = [src, short, skippedNow(push(DOC), 7201, 30 * MINUTE)];
  is(status(runs), 0, `${proven(tested, head)}newer_skipped=1`);
  runs.push(skippedNow(push(DOC), 7202, 20 * MINUTE), skippedNow(push(DOC), 7203, 10 * MINUTE));
  is(status(runs), 0, `${proven(tested, head)}newer_skipped=3`);
}));

test('MK-03 a source that breaks one rule: unproven-source, never the older green run', () => using(({ work, first, push, status }) => {
  git(work, 'config', 'maintenance.auto', 'false');
  // The older run has the tip's code, so passing over the shortened run would read green.
  const older = push('justfile');
  const head = push(DOC);
  git(work, 'checkout', '-q', '-b', 'other');
  write(work, 'crates/a.rs', 'other\n');
  commit(work);
  const code = git(work, 'rev-parse', 'HEAD');
  git(work, 'checkout', '-q', T1_MAIN);
  const tree = git(work, 'rev-parse', 'HEAD^{tree}');
  const runs = [full(older, 1), skippedNow(head, 7201, HOUR)];
  is(status(runs), 0, 'PASS run=1 ');
  const world = () => ({ source: source(older), others: [], code, gone: 'e'.repeat(40), tree, needsProof: false });
  // justfile is a path of the negative-proof list; the change since `first` needs the proof.
  const read = (w) => status([runs[0], w.source, ...w.others, shortened(head, w.needsProof ? first : older, source(w.source.run.headSha))]);
  const control = world();
  is(read(control), 0, proven(older, head));
  Object.assign(control, { needsProof: true }).source.manifest.full_proof = true;
  is(read(control), 0, proven(older, head));
  const rows = brokenSources();
  assert.ok(rows.length > 30);
  for (const row of rows) {
    const w = world();
    row.edit(w);
    const r = read(w);
    const label = `${row.id} ${row.rule} ${row.name}: ${r.last}`;
    if (w.source.manifest === undefined) {
      assert.strictEqual(r.code, 2, label);
      assert.match(r.last, /^T1-GATE t1-main-status ERROR manifest cannot download .*; retry, or dispatch T1 on /, label);
    } else {
      assert.strictEqual(r.code, 1, label);
      assert.ok(r.last.startsWith(`T1-GATE t1-main-status FAIL unproven-source run=7100 sha=${head} source=5 `), label);
      assert.match(r.last, row.reason, label);
    }
    assert.doesNotMatch(r.out, /run[ =]1\b/, label);
  }
}));

test('MK-04 a later failure on the same code: red until that run is re-run and passes', () => merged(({ head, tested, src, short, status }) => {
  const read = (...more) => status([src, short, ...more]);
  is(read(), 0, proven(tested, head));
  const bad = failing(tested);
  unproven(read(bad), head, /run 6 failed on the same code/);
  const rerun = (o) => source(tested, 6, 10 * MINUTE, o);
  unproven(read(attempts(bad, rerun({ status: 'in_progress', conclusion: null }))), head, /run 6 failed on the same code/);
  is(read(attempts(bad, rerun())), 0, proven(tested, head));
}));

test('MK-04 a later failure on the same code: red until a dispatch on the main branch passes', () => merged(({ head, tested, src, short, status }) => {
  const runs = [src, short, failing(tested)];
  unproven(status(runs), head, /run 6 failed on the same code/);
  const dispatch = (o) => source(head, 8, 10 * MINUTE, { headBranch: T1_MAIN, event: 'workflow_dispatch', ...o });
  is(status([...runs, dispatch({ status: 'in_progress', conclusion: '' })]), 1, `FAIL running run=8 sha=${head}`);
  is(status([...runs, dispatch()]), 0, `PASS run=8 sha=${head} newer_skipped=0`);
}));

test('MK-05 a code commit without a run after the shortened run -> untested-code', () => merged(({ work, head, src, short, push, status }) => {
  const bad = push('crates/b.rs');
  const tip = push(DOC);
  const r = status([src, short, skippedNow(tip, 7201, 30 * MINUTE)]);
  is(r, 1, `FAIL untested-code run=7100 sha=${head} tip=${tip}; dispatch T1 on ${T1_MAIN}`);
  assert.match(r.out, /^ {2}path: crates\/b\.rs$/m);
  assert.deepStrictEqual(r.out.match(/^ {2}commit: .*$/gm), [`  commit: ${git(work, 'rev-parse', '--short', bad)}`]);
}));

test('MK-06 the shortened SHA must be on the main branch and the tip must have a run', () => merged(({ work, first, head, src, short, push, status }) => {
  const tip = push(DOC);
  is(status([src, short]), 1, `FAIL no-run-on-tip run=7100 sha=${head} tip=${tip}`);
  git(work, 'reset', '-q', '--hard', first);
  const now = push(DOC);
  is(status([src, short, skippedNow(now, 7201, 30 * MINUTE)]), 1, `FAIL not-ancestor run=7100 sha=${head}`);
}));

test('a check of the source that cannot be made -> 2, never the older run', () => merged(({ work, first, src, short, status }) => {
  const runs = [full(first, 1), src, short];
  // This protocol version does not serve a commit on no branch; the fetch of the main branch still works.
  git(work, 'config', 'protocol.version', '0');
  const r = status(runs);
  is(r, 2, 'ERROR fetch cannot fetch ');
  assert.match(r.last, /; retry, or dispatch T1 on /);
  git(work, 'config', '--unset', 'protocol.version');
  for (const fail of ['rows', 'info']) is(status(runs, { fail }), 2, 'ERROR gh ');
  is(status([...runs, failing(src.run.headSha)], { fail: 'attempt' }), 2, 'ERROR gh ');
  delete short.manifest;
  const lost = status(runs);
  is(lost, 2, 'ERROR manifest cannot download t1-gates of run 7100');
  assert.ok(lost.last.endsWith(`; dispatch T1 on ${T1_MAIN}`), lost.last);
}));

test('MK-07 the recorded base: its own SHA fails; a change that needs the proof needs it from the source', () => using(({ first, push, status }) => {
  const head = push('justfile');
  const src = source(head);
  unproven(status([src, shortened(head, head, src)]), head, /recorded base is the commit itself/);
  unproven(status([src, shortened(head, first, src)]), head, /no full negative proof/);
  src.manifest.full_proof = true;
  is(status([src, shortened(head, first, src)]), 0, proven(head, head));
}));

test('MK-08 the job list of a skip and a record of neither kind -> incomplete, not passed over', () => merged(({ head, src, status, first }) => {
  // The older run has the tip's code: it would be green.
  const older = full(head, 1);
  for (const edit of [(m) => { m.outcome = 'full'; }, (m) => { m.carry = null; }, (m) => { m.scope.code = 'false'; },
    (m) => { m.outcome = 'scope-skip'; }, (m) => { m.sha = first; }, (m) => { m.run_id = '1'; }]) {
    const r = shortened(head, first, src);
    edit(r.manifest);
    is(status([older, src, r]), 1, `FAIL incomplete run=7100 sha=${head}`);
  }
}));

test('a shortened run whose record is from another attempt is unproven', () => merged(({ head, src, short, status }) => {
  short.info.run_attempt = 2;
  unproven(status([src, short]), head, /chosen in another attempt/);
}));

test('MK-10 a source whose latency alone was re-run is cited with attempt 2 (D-038)', () => merged(({ first, head, tested, src, status }) => {
  const live = attempts(src, job(clone(src), LATENCY, { started_at: ago(90 * MINUTE), completed_at: ago(80 * MINUTE) }));
  assert.strictEqual(live.manifest.run_attempt, 1);
  const r = status([live, shortened(head, first, live)]);
  is(r, 0, proven(tested, head, 2));
  assert.doesNotMatch(r.out, /cited attempt/);
  // Cited before that re-run: the live attempt is named, with the recorded one.
  const later = status([live, shortened(head, first, src)]);
  is(later, 0, proven(tested, head, 2));
  assert.match(later.out, /^cited attempt 1, now attempt 2$/m);
}));

test('MK-09 exit codes for a shortened run pass through just', () => merged(({ work, head, tested, src, short, status }) => {
  const viaJust = { viaJust: 't1-main-status' };
  fs.copyFileSync(path.join(REPO, 'justfile'), path.join(work, 'justfile'));
  is(status([src, short], viaJust), 0, proven(tested, head));
  unproven(status([src, short, failing(tested)], viaJust), head, /run 6 failed/);
  is(status([src, short], { ...viaJust, fail: 'rows' }), 2, 'ERROR gh ');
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
