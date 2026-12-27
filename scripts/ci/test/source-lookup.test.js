'use strict';
// nan-033 source rules (SQ-) with their facts: t1-source-io.js against the stub `gh` and a real clone of a
// bare remote. Run records are synthetic unless a run id is named.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { git, write, commit, repo, cleanup, T1_MAIN, ORIGIN_MAIN } = require('../test-support/git-fixture.js');
const { clone, load, fullRun, carriedRun, at, brokenSources, stubGh, ciFiles } = require('../test-support/gh-stub.js');

const REGISTRY = require('../t1-registry.json');
const SECOND = 1000;
const HOUR = 3600 * SECOND;
const DAY = 24 * HOUR;
const SELF = 900;
const GATE = 't1 / rust-test';
const FILES = { ...ciFiles(), justfile: 'x\n', 'crates/a.rs': 'a\n' };
const DOC = 'docs/research/a.txt';

// A clone that holds main and HEAD's branch. `twin` has HEAD's tree and `code` other code; both are on
// branches deleted before the clone was made. `gone` was never pushed.
const W = {};
test.before(() => {
  const work = repo({ files: FILES, prefix: 'source-' });
  git(work, 'config', 'maintenance.auto', 'false');
  const remote = `${work}.git`;
  const local = `${work}.clone`;
  Object.assign(W, { work, remote, local, gone: 'e'.repeat(40), base: git(work, 'rev-parse', 'HEAD') });
  const step = (file, text = 'b\n') => {
    write(work, file, text);
    commit(work, file);
    return git(work, 'rev-parse', 'HEAD');
  };
  W.source = step('crates/a.rs');
  W.head = step(DOC);
  W.tree = git(work, 'rev-parse', 'HEAD^{tree}');
  W.twin = git(work, 'commit-tree', W.tree, '-p', W.base, '-m', 'twin');
  git(work, 'checkout', '-q', '-b', 'other', W.source);
  W.code = step('crates/a.rs', 'c\n');
  git(work, 'checkout', '-q', '-b', 'machinery', W.base);
  step('justfile', 'y\n');
  W.machinery = step(DOC);
  git(work, 'clone', '-q', '--bare', work, remote);
  git(remote, 'config', 'maintenance.auto', 'false');
  git(work, 'push', '-q', remote, `${W.twin}:refs/heads/twin`);
  git(remote, 'update-ref', '-d', 'refs/heads/twin');
  git(remote, 'update-ref', '-d', 'refs/heads/other');
  git(work, 'clone', '-q', `file://${remote}`, local);
  assert.strictEqual(git(local, 'rev-parse', ORIGIN_MAIN), W.base);
  W.io = require(path.join(local, 'scripts/ci/t1-source-io.js'));
  W.reader = require(path.join(local, 'scripts/ci/t1-gh.js')).reader;
});
test.after(() => [W.work, W.remote, W.local].filter(Boolean).forEach(cleanup));

const iso = (t) => new Date(t).toISOString();
const shift = (record, ms) => at(record, ms);
// A full green run whose scope job started `ago` ms ago.
const full = (o, ago = 2 * HOUR) => shift(fullRun({ sha: W.source, createdAt: '2026-12-26T15:05:10Z', ...o }), Date.now() - ago);
const editJob = (record, name, change) => {
  Object.assign(record.jobs.find((j) => j.name === name), change);
  return record;
};
const failedRun = (o, ago) => editJob(full({ conclusion: 'failure', ...o }, ago), GATE, { conclusion: 'failure' });
const self = () => ({ run: { databaseId: SELF, status: 'in_progress', conclusion: null, headSha: W.head, event: 'push',
  headBranch: 'feature', treeId: W.tree, createdAt: iso(Date.now() - 60 * SECOND), url: 'u' }, info: { run_attempt: 1 }, jobs: [] });
// Gives a record several attempts; the last one is live.
function attempts(...records) {
  const live = clone(records[records.length - 1]);
  live.attempts = records.map((r, i) => ({ status: r.run.status, conclusion: r.run.conclusion, updatedAt: r.run.updatedAt,
    jobs: r.jobs.map((j) => ({ ...j, run_attempt: i + 1 })) }));
  live.info.run_attempt = records.length;
  live.jobs = live.attempts[records.length - 1].jobs;
  return live;
}

const throwing = { onError: (check, detail) => { throw new Error(`${check}: ${detail}`); } };

// Runs fn(ctx) with the stub first on PATH. {value} or {error}, with the log and the requests.
function call(stub, over, fn) {
  const dir = stubGh(stub);
  const { PATH } = process.env;
  const log = [];
  const print = console.error;
  process.env.PATH = `${dir}${path.delimiter}${PATH}`;
  console.error = (text) => log.push(text);
  const out = {};
  try {
    const gh = W.reader('sq-gate', { ...throwing, timeoutMs: 60 * SECOND });
    out.value = fn({ gh, registry: REGISTRY, sha: W.head, asOfMs: Date.now(), selfId: SELF, needsProof: false, ...over });
  } catch (e) {
    out.error = e.message;
  } finally {
    process.env.PATH = PATH;
    console.error = print;
    const calls = path.join(dir, 'calls');
    out.calls = fs.existsSync(calls) ? fs.readFileSync(calls, 'utf8').trim().split('\n').map((l) => JSON.parse(l).join(' ')) : [];
    cleanup(dir);
  }
  return { ...out, log: log.join('\n') };
}
const lookup = (records, over = {}, stub = {}) => call({ records: [...records, self()], ...stub }, over, (ctx) => W.io.findSource(ctx));
const cite = (record) => ({ run_id: record.run.databaseId, attempt: record.info.run_attempt, sha: record.run.headSha, decided_attempt: 1 });
const check = (records, carry, over = {}, stub = {}) => call({ records: [...records, self()], ...stub }, over, (ctx) => W.io.checkSource(ctx, carry));

const picks = (r, id) => {
  assert.strictEqual(r.error, undefined, r.log);
  assert.strictEqual(r.value.source?.databaseId, id, r.value.reason + r.log);
};
const refuses = (r, reason) => {
  assert.strictEqual(r.error, undefined);
  assert.strictEqual(r.value.source, undefined);
  assert.match(r.log, reason);
};
const world = () => ({ source: full({ id: 5 }), others: [], code: W.code, gone: W.gone, tree: W.tree, needsProof: false });

test('control: the unbroken source is found, and accepted when cited', () => {
  const { source } = world();
  const found = lookup([source]);
  picks(found, 5);
  assert.deepStrictEqual(found.value.carry, { run_id: 5, attempt: 1, sha: W.source });
  const checked = check([source], cite(source));
  assert.strictEqual(checked.value.ok, true, checked.value.reason);
  assert.strictEqual(checked.value.source.databaseId, 5);
  assert.strictEqual(checked.value.manifest.run_id, '5');
  assert.ok(checked.value.jobs.length > 30);
  source.manifest.full_proof = true;
  picks(lookup([source], { needsProof: true }), 5);
});

// The test() calls run before the clone exists; the rows only hold edits.
for (const row of brokenSources()) {
  test(`${row.id} ${row.rule} ${row.name}: refused by the lookup and by a reader`, () => {
    const w = world();
    row.edit(w);
    const records = [w.source, ...w.others];
    const over = { needsProof: w.needsProof };
    const found = lookup(records, over);
    refuses(found, new RegExp(`run 5 attempt 1 .*${row.reason.source}`));
    const checked = check(records, cite(w.source), over);
    if (w.source.manifest === undefined) assert.match(checked.error, /^manifest: cannot download/);
    else {
      assert.strictEqual(checked.error, undefined);
      assert.strictEqual(checked.value.ok, false);
      assert.match(checked.value.reason, row.reason);
    }
  });
}

test('SQ-04 a source on no branch is fetched by SHA; the clone stays complete and its refs unchanged', () => {
  const refs = () => git(W.local, 'for-each-ref');
  const before = refs();
  const r = lookup([full({ id: 5, sha: W.twin })]);
  picks(r, 5);
  assert.match(r.log, new RegExp(`fetching 1 commit\\(s\\) not in the clone: ${W.twin}`));
  assert.strictEqual(refs(), before);
  assert.strictEqual(git(W.local, 'rev-parse', '--is-shallow-repository'), 'false');
  assert.strictEqual(fs.existsSync(path.join(W.local, '.git/FETCH_HEAD')), false);
});

test('SQ-05 a record that cannot be downloaded: the lookup goes on to the next candidate', () => {
  const newer = full({ id: 6 }, HOUR);
  delete newer.manifest;
  picks(lookup([full({ id: 5 }), newer]), 5);
});

test('SQ-09 a run is never its own source, also if it would qualify', () => {
  const me = full({ id: SELF });
  const only = (over, fn) => call({ records: [me] }, over, fn);
  const found = only({}, (ctx) => W.io.findSource(ctx));
  assert.deepStrictEqual(found.value, { reason: 'no earlier run in 7 days' });
  assert.match(only({}, (ctx) => W.io.checkSource(ctx, cite(me))).value.reason, /not its own source/);
});

test('SQ-14 an older run that is re-run now and fails disqualifies; created 8 days ago it is not in the list (D-030)', () => {
  const source = full({ id: 5 }, 2 * DAY);
  const rerun = (created) => attempts(full({ id: 4 }, created), { ...failedRun({ id: 4 }, HOUR) });
  const old = (days) => {
    const r = rerun(days * DAY);
    r.run.createdAt = iso(Date.now() - days * DAY);
    return r;
  };
  refuses(lookup([source, old(6)]), /run 5 .*: run 4 failed on the same code/);
  picks(lookup([source, old(8)]), 5);
});

test('SQ-15 a failure on other code does not disqualify; on the same tree or same code it does', () => {
  const source = full({ id: 5 });
  picks(lookup([source, failedRun({ id: 6, sha: W.code }, HOUR)]), 5);
  for (const o of [{ sha: W.head, treeId: W.tree }, { sha: W.gone, treeId: W.tree }, { sha: W.source }, { sha: W.twin }]) {
    refuses(lookup([source, failedRun({ id: 6, ...o }, HOUR)]), /run 5 .*: run 6 failed on the same code$/m);
  }
});

test('SQ-15 the shortened run itself does not void the source it cites', () => {
  const source = full({ id: 5 });
  const me = failedRun({ id: SELF, sha: W.head }, HOUR);
  const r = call({ records: [source, me] }, {}, (ctx) => W.io.checkSource(ctx, cite(source)));
  assert.strictEqual(r.value.ok, true, r.value.reason);
});

test('SQ-12 scope timed out with the gates cancelled (#6249): counts on the same code only', () => {
  const timedOut = (sha) => {
    const r = full({ id: 6, sha, conclusion: 'failure' }, HOUR);
    r.jobs.forEach((j) => { j.conclusion = 'cancelled'; });
    return r;
  };
  refuses(lookup([full({ id: 5 }), timedOut(W.source)]), /run 6 failed on the same code/);
  picks(lookup([full({ id: 5 }), timedOut(W.code)]), 5);
});

test('RA-11 a failed run whose commit is gone counts as the same code and is named', () => {
  const r = lookup([full({ id: 5 }), failedRun({ id: 6, sha: W.gone }, HOUR)]);
  refuses(r, /run 5 .*: run 6 failed on the same code, its commit could not be read/);
});

test('SQ-22 failed, then passed on a re-run (real run 52004967031): does not disqualify (D-029)', () => {
  const real = shift(load('rerun-run.json'), Date.now() - HOUR);
  Object.assign(real.run, { headSha: W.source, treeId: null });
  assert.deepStrictEqual(real.attempts.map((a) => a.conclusion), ['failure', 'success']);
  picks(lookup([full({ id: 5 }), real]), 5);
  // Without the passing attempt the same run counts.
  Object.assign(real.run, { conclusion: 'failure', updatedAt: real.attempts[0].updatedAt });
  Object.assign(real, { attempts: real.attempts.slice(0, 1), jobs: real.attempts[0].jobs, info: { run_attempt: 1 } });
  refuses(lookup([full({ id: 5 }), real]), /run 52004967031 failed on the same code/);
});

test('SQ-20 a failed attempt counts behind a cancelled or running re-run', () => {
  const again = (o) => {
    const r = full({ id: 6, ...o }, HOUR / 2);
    r.jobs.forEach((j) => { j.conclusion = o.conclusion; });
    return r;
  };
  for (const o of [{ conclusion: 'cancelled' }, { status: 'in_progress', conclusion: null }, { status: 'queued', conclusion: null }]) {
    const r = attempts(failedRun({ id: 6 }, HOUR), again(o));
    refuses(lookup([full({ id: 5 }), r]), /run 6 failed on the same code/);
  }
});

test('SQ-37 an unfinished run with a failed gate counts, also if its last update is old', () => {
  const r = failedRun({ id: 6, status: 'in_progress', conclusion: null }, DAY);
  r.run.updatedAt = iso(Date.now() - DAY);
  refuses(lookup([full({ id: 5 }), r]), /run 6 failed on the same code/);
});

test('SQ-25 an attempt that cannot be read is an error, never an answer', () => {
  const records = [full({ id: 5 }), failedRun({ id: 6 }, HOUR)];
  for (const fail of ['attempt', 'rows', 'jobs']) {
    assert.match(lookup(records, {}, { fail }).error, /^gh: .*HTTP 403/, fail);
    assert.match(check(records, cite(records[0]), {}, { fail }).error, /^gh: .*HTTP 403/, fail);
  }
});

test('SQ-33 a gate that starts in the future: refused by the lookup, no problem for a cited source (D-029)', () => {
  const source = full({ id: 5 });
  const asOfMs = Date.now() - 3 * HOUR;
  source.run.createdAt = iso(asOfMs - HOUR);
  refuses(lookup([source], { asOfMs }), /gate start is in the future/);
  assert.strictEqual(check([source], cite(source), { asOfMs }).value.ok, true);
});

test('SQ-38 source passes, another run fails: a complete re-run of the source qualifies, a partial one does not', () => {
  const first = full({ id: 5 }, 5 * HOUR);
  const bad = failedRun({ id: 6 }, 3 * HOUR);
  const complete = full({ id: 5 }, HOUR);
  refuses(lookup([first, bad]), /run 6 failed on the same code/);
  const qualifies = attempts(first, complete);
  picks(lookup([qualifies, bad]), 5);
  assert.strictEqual(lookup([qualifies, bad]).value.carry.attempt, 2);
  const partial = attempts(first, editJob(clone(first), GATE, { started_at: complete.jobs[0].started_at }));
  refuses(lookup([partial, bad]), /run 5 attempt 2 .*: run 6 failed on the same code/);
});

test('a cited source is judged by its live attempt; the recorded attempt and commit must exist', () => {
  const real = shift(load('rerun-full-run.json'), Date.now() - HOUR);
  Object.assign(real.run, { headSha: W.source, createdAt: iso(Date.now() - 2 * HOUR) });
  // The record is synthetic.
  real.manifest = fullRun({ sha: W.source, id: real.run.databaseId }).manifest;
  const cited = { ...cite(real), attempt: 1 };
  const r = check([real], cited);
  assert.strictEqual(r.value.ok, true, `real run 51987796813: ${r.value.reason}`);
  assert.strictEqual(r.value.source.attempt, 2);
  assert.match(check([real], { ...cited, attempt: 3 }).value.reason, /no attempt 3/);
  assert.match(check([real], { ...cited, sha: W.head }).value.reason, /another commit/);
  assert.match(check([real], { ...cited, run_id: 77 }).value.reason, /not a t1.yml run of the 7 days/);
});

test('a job list of another attempt than the run list named is refused', () => {
  const source = full({ id: 5 });
  source.info.run_attempt = 2;
  refuses(lookup([source]), /source was re-run while it was read/);
});

test('the run list must hold the run that asks', () => {
  const r = call({ records: [full({ id: 5 })] }, {}, (ctx) => W.io.findSource(ctx));
  assert.match(r.error, /^list: run 900 is not in the run list/);
});

test('SQ-40 the newest candidate is taken; origin is judged before any request about a run', () => {
  const r = lookup([full({ id: 5 }), full({ id: 7 }, HOUR), full({ id: 6 }, 90 * 60 * SECOND)]);
  picks(r, 7);
  assert.ok(r.calls.every((c) => !/runs\/[56]\b/.test(c)), r.calls.join('\n'));
  const fork = lookup([full({ id: 5 }), full({ id: 7, headRepo: 'fork/r' }, HOUR)]);
  picks(fork, 5);
  assert.ok(fork.calls.every((c) => !/runs\/7\b/.test(c)), fork.calls.join('\n'));
});

test('SQ-40 of two runs created in the same second the higher id is the newer one', () => {
  const [a, b] = [full({ id: 6 }, HOUR), full({ id: 8 }, HOUR)];
  b.run.createdAt = a.run.createdAt;
  picks(lookup([a, b]), 8);
});

test('SQ-40 a failure on the same code ends the search', () => {
  const r = lookup([full({ id: 4 }, 3 * HOUR), full({ id: 5 }), failedRun({ id: 6 }, HOUR)]);
  refuses(r, /run 5 .*: run 6 failed on the same code/);
  assert.doesNotMatch(r.log, /run 4 /);
});

test('SQ-40 old failures cost no request', () => {
  const old = Array.from({ length: 5 }, (_, i) => failedRun({ id: 20 + i }, DAY));
  const r = lookup([full({ id: 5 }), ...old]);
  picks(r, 5);
  assert.ok(r.calls.every((c) => !/attempts/.test(c)), r.calls.join('\n'));
});

test('SQ-40 at most 20 refusals are printed', () => {
  const r = lookup(Array.from({ length: 23 }, (_, i) => full({ id: 100 + i, headRepo: 'fork/r' })));
  assert.match(r.value.reason, /^no source among 23 run\(s\); newest: run is from another repository$/);
  assert.strictEqual(r.log.split('\n').length, 21);
  assert.match(r.log, /\.\.\. and 3 more$/);
});

// checkShortened: the shortened run's own record, before its source is judged.
const START = () => iso(Date.now() - HOUR);
function shortened({ sha = W.head, base = W.base, source = full({ id: 5 }), attempt = 1, ...run } = {}) {
  const r = carriedRun({ sha, id: SELF, base, attempt, startedAt: START(),
    source: { id: 5, attempt: 1, sha: source.run.headSha }, headBranch: 'feature', ...run });
  return { me: r, source };
}
const confirm = ({ me, source }, others = []) => call({ records: [source, me, ...others] }, { sha: me.run.headSha }, ({ gh, registry, sha, selfId }) => (
  W.io.checkShortened({ gh, registry, sha, selfId }, { ...me.run, attempt: me.info.run_attempt, jobs: me.jobs, manifest: me.manifest })));
const unproven = (r, reason) => {
  assert.strictEqual(r.error, undefined);
  assert.strictEqual(r.value.ok, false);
  assert.match(r.value.reason, reason);
};

test('checkShortened: a valid shortened run is proven by its source', () => {
  const r = confirm(shortened());
  assert.strictEqual(r.value?.ok, true, r.error || r.value.reason);
  assert.strictEqual(r.value.source.databaseId, 5);
});

for (const [name, reason, edit] of [
  ['outcome full', /disagree/, (me) => { me.manifest.outcome = 'full'; }],
  ['no carry', /disagree/, (me) => { me.manifest.carry = null; }],
  ['no record', /disagree/, (me) => { me.manifest = null; }],
  ['run_attempt of another attempt', /another attempt/, (me) => { me.manifest.run_attempt = 2; }],
  ['decided_attempt of another attempt', /another attempt/, (me) => { me.manifest.carry.decided_attempt = 2; }],
  ['scope job not listed', /no start time/, (me) => { me.jobs = me.jobs.filter((j) => j.name !== 't1 / scope'); }],
]) {
  test(`checkShortened: ${name}: refused`, () => {
    const s = shortened();
    edit(s.me);
    unproven(confirm(s), reason);
  });
}

test('checkShortened: an earlier attempt that started a gate voids it (ADR-003)', () => {
  const s = shortened({ attempt: 2 });
  s.me.attempts.forEach((a, i) => a.jobs.forEach((j) => { j.run_attempt = i + 1; }));
  assert.strictEqual(confirm(s).value.ok, true);
  s.me.attempts[0].jobs.find((j) => j.name === GATE).conclusion = 'cancelled';
  unproven(confirm(s), /earlier attempt of the run on HEAD started gates/);
});

for (const [name, base, reason] of [
  ['the commit itself', 'head', /the commit itself/],
  ['a commit nobody has', 'gone', /does not exist/],
  ['a commit that is no ancestor', 'machinery', /not an ancestor/],
  ['an ancestor that is not the merge-base', 'source', /differs from the merge-base; run: git fetch origin/],
]) {
  test(`checkShortened: recorded base is ${name}: refused (ADR-004)`, () => unproven(confirm(shortened({ base: W[base] })), reason));
}

test('checkShortened: a push to the main branch may have any ancestor as base: event.before is not known', () => {
  assert.strictEqual(confirm(shortened({ base: W.source, headBranch: T1_MAIN })).value.ok, true);
});

test('SQ-41 checkShortened: a push to the main branch with a base that is no ancestor: refused (ADR-004)', () => {
  const source = full({ id: 5 });
  source.manifest.full_proof = true;
  unproven(confirm(shortened({ base: W.machinery, headBranch: T1_MAIN, source })), /not an ancestor/);
});

test('checkShortened: a commit that has reached the main branch; a clone without origin main', () => {
  const s = () => shortened({ base: W.source });
  try {
    git(W.local, 'update-ref', ORIGIN_MAIN, W.head);
    assert.strictEqual(confirm(s()).value.ok, true, 'its merge-base is the commit itself');
    git(W.local, 'update-ref', '-d', ORIGIN_MAIN);
    assert.match(confirm(s()).error, /^git: no merge-base; run: git fetch origin/);
  } finally {
    git(W.local, 'update-ref', ORIGIN_MAIN, W.base);
  }
});

test('SQ-07 checkShortened: a change that needs the proof needs a source with full_proof', () => {
  const source = (full_proof) => {
    const r = full({ id: 5, sha: W.machinery });
    r.manifest.full_proof = full_proof;
    return r;
  };
  unproven(confirm(shortened({ sha: W.machinery, source: source(false) })), /no full negative proof/);
  assert.strictEqual(confirm(shortened({ sha: W.machinery, source: source(true) })).value.ok, true);
});

test('checkShortened: age as of its scope job, failures as of now (D-022)', () => {
  const s = shortened();
  const late = failedRun({ id: 6 }, HOUR / 4);
  unproven(confirm(s, [late]), /run 6 failed on the same code/);
  // Read 30 days later: the source was one hour old when the run was shortened.
  const ago = (r) => shift(r, Date.parse(r.jobs.find((j) => j.name === 't1 / scope').started_at) - 30 * DAY);
  const old = { me: ago(s.me), source: ago(s.source) };
  assert.strictEqual(confirm(old).value.ok, true);
});
