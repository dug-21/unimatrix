'use strict';
// t1-evidence on a shortened run (nan-033 test plan C7, EK-): `just t1-evidence` in a clone of a bare
// remote. Unless a case says otherwise the shortened run on HEAD is green, so a refusal can only come from
// the reader's own check. Run records are synthetic unless a run id is named.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { REPO, git, write, commit, repo, cleanup, T1_MAIN, ORIGIN_MAIN } = require('../test-support/git-fixture.js');
const { clone, load, skipRun, fullRun, carriedRun, at, brokenSources, runReader, ciFiles } = require('../test-support/gh-stub.js');
const { classifyJobs } = require('../t1-runs.js');
const { earliestGateStart } = require('../t1-source.js');

const REGISTRY = require('../t1-registry.json');
const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const GATE = 't1 / rust-test';
const LATENCY = 't1 / latency (os=ubuntu-latest, node=22)';
const DOC = 'docs/research/a.txt';
const PROOF_LIST = 'scripts/ci/negative-proof-paths.txt';

// old - base (origin/main) - source - head is the usual case; the other commits branch off base. `code`
// has other code. The twins have the source's code; each is only on the remote, on no branch.
const W = { gone: 'e'.repeat(40) };
test.before(() => {
  const work = repo({ files: { ...ciFiles(), justfile: fs.readFileSync(path.join(REPO, 'justfile'), 'utf8'), 'crates/a.rs': 'a\n' }, prefix: 'evidence-carry-' });
  const local = `${work}.clone`;
  const remote = `${work}.git`;
  Object.assign(W, { work, local, remote, old: git(work, 'rev-parse', 'HEAD') });
  git(work, 'config', 'maintenance.auto', 'false');
  const step = (file, text = 'b\n') => {
    if (text === null) fs.rmSync(path.join(work, file));
    else write(work, file, text);
    commit(work, file);
    return git(work, 'rev-parse', 'HEAD');
  };
  const from = (name) => git(work, 'checkout', '-q', '-b', name, W.base);
  W.base = step('docs/research/base.txt');
  W.source = step('crates/a.rs');
  W.head = step(DOC);
  W.tree = git(work, 'rev-parse', 'HEAD^{tree}');
  from('code');
  W.code = step('crates/a.rs', 'c\n');
  from('docs');
  W.docs = step(DOC);
  from('machinery');
  W.machinery = step('.github/x.txt');
  W.machineryDoc = step(DOC);
  from('no-list');
  W.noList = step(PROOF_LIST, null);
  W.noListDoc = step(DOC);
  git(work, 'clone', '-q', '--bare', work, remote);
  git(remote, 'config', 'maintenance.auto', 'false');
  W.twins = ['one', 'two'].map((name) => {
    const sha = git(work, 'commit-tree', W.tree, '-p', W.base, '-m', name);
    git(work, 'push', '-q', remote, `${sha}:refs/heads/${name}`);
    git(remote, 'update-ref', '-d', `refs/heads/${name}`);
    return sha;
  });
  git(work, 'clone', '-q', `file://${remote}`, local);
  git(local, 'config', 'maintenance.auto', 'false');
  git(local, 'update-ref', ORIGIN_MAIN, W.base);
});
test.after(() => [W.work, W.remote, W.local].filter(Boolean).forEach(cleanup));

const iso = (t) => new Date(t).toISOString();
const scopeStart = (r) => Date.parse(r.jobs.find((j) => j.name === 't1 / scope').started_at);
const back = (r, ms) => at(r, scopeStart(r) - ms);
// A full green run whose scope job started `ago` ms ago. Its number is 5 unless given.
const full = (o = {}, ago = 2 * HOUR) => at(fullRun({ id: 5, sha: W.source, createdAt: '2026-12-26T15:05:10Z', ...o }), Date.now() - ago);
const job = (r, name) => r.jobs.find((j) => j.name === name);
function failedRun(o, ago) {
  const r = full({ id: 6, conclusion: 'failure', ...o }, ago);
  job(r, GATE).conclusion = 'failure';
  return r;
}
// Gives a run several attempts; the last one is live.
function attempts(...records) {
  const live = clone(records[records.length - 1]);
  live.attempts = records.map((r, i) => ({ status: r.run.status, conclusion: r.run.conclusion, updatedAt: r.run.updatedAt,
    jobs: r.jobs.map((j) => ({ ...j, run_attempt: i + 1 })) }));
  live.info.run_attempt = records.length;
  live.jobs = live.attempts[records.length - 1].jobs;
  return live;
}
// The shortened run 7002, one hour ago, citing `source`.
const shortened = (source, o = {}) => carriedRun({ sha: W.head, base: W.base, startedAt: iso(Date.now() - HOUR), headBranch: 'feature',
  source: { id: source.run.databaseId, attempt: source.info.run_attempt, sha: source.run.headSha }, ...o });

// Runs the recipe with the clone at `head`. `originMain` stands in for origin/main while it runs.
function evidence(records, { head = W.head, originMain, url, env, ...stub } = {}) {
  git(W.local, 'checkout', '-q', '--detach', head);
  if (originMain) git(W.local, 'update-ref', ORIGIN_MAIN, originMain);
  if (url) git(W.local, 'remote', 'set-url', 'origin', url);
  try {
    const r = runReader('t1-evidence.js', { records, ...stub }, { ciDir: path.join(W.local, 'scripts/ci'), viaJust: 't1-evidence', env });
    assert.strictEqual(r.out.split('\n').filter((l) => l.startsWith('T1-GATE ')).length, 1, r.out);
    for (const line of [/^CI machinery /gm, /^macOS \(not part of T1\): /gm]) assert.strictEqual(r.out.match(line)?.length, 1, r.out);
    return r;
  } finally {
    git(W.local, 'update-ref', ORIGIN_MAIN, W.base);
    git(W.local, 'remote', 'set-url', 'origin', `file://${W.remote}`);
  }
}
const cites = (r, { id = 5, attempt = 1, sha = W.source, head = W.head } = {}) => {
  assert.strictEqual(r.code, 0, r.out + r.err);
  assert.match(r.last, new RegExp(`^T1-GATE t1-evidence PASS run=${id} attempt=${attempt} sha=${sha} head=${head} confirmed_by=7002 ci_machinery=(changed|unchanged|unknown)$`));
};
const refuses = (r, reason, { id = 5, head = W.head } = {}) => {
  assert.strictEqual(r.code, 1, r.out + r.err);
  assert.match(r.last, /^T1-GATE t1-evidence FAIL source /);
  assert.match(r.last, reason);
  assert.ok(r.last.endsWith(`; source=${id} confirmed_by=7002 sha=${head}; dispatch T1`), r.last);
};
const cannot = (r, check, reason) => {
  assert.strictEqual(r.code, 2, r.out + r.err);
  assert.match(r.last, new RegExp(`^T1-GATE t1-evidence ERROR ${check} .*dispatch T1$`));
  assert.match(r.last, reason);
};
// The run on HEAD, green, plus its source and further runs.
const read = (source, { others = [], run, ...o } = {}) => evidence([shortened(source, run), source, ...others], o);

test('EK-01 a valid shortened run: exit 0, cites the source, its cells and its duration', () => {
  const source = full();
  const r = read(source);
  cites(r);
  assert.match(r.last, /ci_machinery=unchanged$/);
  assert.ok(r.out.includes(`\nrun 7002 on HEAD ran no gate; the evidence is run 5 attempt 1 sha=${W.source}\n`), r.out);
  const rows = r.out.split('\n').filter((l) => l.startsWith('t1 / '));
  assert.deepStrictEqual(rows, classifyJobs(source.jobs, REGISTRY).rows.map((x) => `${x.name.padEnd(62)} ${x.mode.padEnd(11)} ${x.conclusion}`));
  assert.ok(!rows.some((l) => l.endsWith('skipped')));
  assert.match(r.out, /^T1 (\d+\.\d|\?) min \(limit 15\), cache warm \(build warm, build-arm64 warm\), attempt 1( OVER)?$/m);
  assert.doesNotMatch(r.out, /^cited attempt/m);
});

test('EK-02 HEAD on the main branch, base recorded from event.before', () => {
  // With origin/main up to date, and not fetched since: event.before is not compared with the merge-base.
  for (const originMain of [W.head, W.base]) cites(read(full(), { run: { headBranch: T1_MAIN, base: W.source }, originMain }));
});

// The test() calls run before the clone exists; the rows only hold edits.
for (const row of brokenSources()) {
  test(`EK-03, EK-07 ${row.id} ${row.rule} ${row.name}: never PASS`, () => {
    const w = { source: full(), others: [], code: W.code, gone: W.gone, tree: W.tree, needsProof: false };
    row.edit(w);
    const head = w.needsProof ? W.machineryDoc : W.head;
    if (w.needsProof) {
      w.source.run.headSha = W.machinery;
      w.source.manifest.sha = W.machinery;
    }
    const r = read(w.source, { others: w.others, run: { sha: head }, head });
    if (w.source.manifest === undefined) cannot(r, 'manifest', /cannot download t1-gates of run 5/);
    else refuses(r, row.reason, { head });
  });
}

test('EK-07 HEAD needs the proof, full_proof true: exit 0', () => {
  const source = full({ sha: W.machinery });
  source.manifest.full_proof = true;
  const r = read(source, { run: { sha: W.machineryDoc }, head: W.machineryDoc });
  cites(r, { sha: W.machinery, head: W.machineryDoc });
  assert.match(r.last, /ci_machinery=changed$/);
});

test('EK-04 a disqualifying run that ended after the shortened run, on another branch', () => {
  refuses(read(full(), { others: [failedRun({ headBranch: 'z' }, HOUR / 2)] }), /run 6 failed on the same code/);
});

// The further run 6 after a failed attempt.
const again = (conclusion, status = 'completed') => {
  const r = full({ id: 6, status, conclusion }, HOUR / 2);
  r.jobs.forEach((j) => { j.conclusion = conclusion; });
  return attempts(failedRun({}, 90 * MINUTE), r);
};

test('EK-05 SQ-20 failed, then cancelled: exit 1', () => refuses(read(full(), { others: [again('cancelled')] }), /run 6 failed/));
for (const status of ['in_progress', 'queued']) {
  test(`EK-05 SQ-21 failed, then ${status}: exit 1`, () => refuses(read(full(), { others: [again(null, status)] }), /run 6 failed/));
}
test('EK-05 SQ-22 failed, then passed (real run 52004967031): exit 0', () => {
  const real = at(load('rerun-run.json'), Date.now() - HOUR);
  Object.assign(real.run, { headSha: W.source, treeId: null });
  assert.deepStrictEqual(real.attempts.map((a) => a.conclusion), ['failure', 'success']);
  cites(read(full(), { others: [real] }));
});

test('EK-06 the answer follows a later run on the same code', () => {
  const source = full();
  const with6 = (r) => read(source, { others: [r] });
  cites(read(source));
  refuses(with6(failedRun({}, HOUR / 2)), /run 6 failed/);
  refuses(with6(again(null, 'in_progress')), /run 6 failed/);
  refuses(with6(again('cancelled')), /run 6 failed/);
  cites(with6(again('success')));
  // Or a dispatch on HEAD: that run is the evidence itself.
  const dispatch = full({ id: 8, sha: W.head, event: 'workflow_dispatch' }, 10 * MINUTE);
  const r = read(source, { others: [failedRun({}, HOUR / 2), dispatch] });
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.last, new RegExp(`^T1-GATE t1-evidence PASS run=8 attempt=1 sha=${W.head} ci_machinery=unchanged$`));
});

for (const [name, base, reason, o = {}] of [
  ['equal to HEAD', 'head', /recorded base is the commit itself/],
  ['equal to HEAD, which is on the main branch', 'head', /recorded base is the commit itself/, { run: { headBranch: T1_MAIN } }],
  ['not an ancestor', 'code', /recorded base is not an ancestor/],
  ['unknown to the remote', 'gone', /recorded base or commit does not exist/],
  ['not the merge-base', 'source', /recorded base differs from the merge-base/],
  ['not the local merge-base, because origin/main is stale', 'base', new RegExp(`run: git fetch origin ${T1_MAIN};`), { originMain: 'old' }],
]) {
  test(`EK-08 recorded base is ${name}: exit 1`, () => {
    refuses(read(full(), { run: { base: W[base], ...o.run }, originMain: W[o.originMain] }), reason);
  });
}

test('EK-08 a malformed recorded base: exit 1', () => {
  for (const base of ['b'.repeat(39), 'none', null, '--all']) {
    const r = read(full(), { run: { base } });
    assert.strictEqual(r.code, 1, r.out);
    assert.match(r.last, /FAIL manifest job list and t1-gates\.json disagree run=7002$/);
  }
});

test('EK-08 HEAD on the main branch, event.before before a machinery change, source without the proof: exit 1', () => {
  const o = { run: { sha: W.machineryDoc, headBranch: T1_MAIN }, head: W.machineryDoc, originMain: W.machineryDoc };
  refuses(read(full({ sha: W.machinery }), o), /no full negative proof/, { head: W.machineryDoc });
});

test('EK-08 t1-paths.sh fails: exit 2', () => {
  const r = read(full({ sha: W.noList }), { run: { sha: W.noListDoc }, head: W.noListDoc });
  cannot(r, 'paths', /t1-paths\.sh failed/);
});

test('EK-09 the commit is not in the clone: fetched; remote unreachable: exit 2', () => {
  const [one, two] = W.twins;
  const url = `file://${W.remote}.none`;
  cites(read(full({ sha: one })), { sha: one });
  cannot(read(full({ sha: two }), { url }), 'fetch', /cannot fetch/);
  cannot(read(full(), { run: { base: W.gone }, url }), 'fetch', /cannot fetch/);
});

test('EK-10 shortened when the source was one minute short of 7 days old, read 30 days later: exit 0', () => {
  const source = full();
  const me = shortened(source);
  const start = earliestGateStart(source.jobs, REGISTRY);
  const oldest = scopeStart(me) - 7 * DAY + MINUTE;
  const old = back(source, start - oldest);
  old.run.createdAt = iso(oldest - MINUTE / 2);
  cites(evidence([back(me, 30 * DAY), back(old, 30 * DAY)]));
  // Control: two minutes older is too old. The run list still holds it.
  const late = back(old, 2 * MINUTE);
  late.run.createdAt = old.run.createdAt;
  refuses(evidence([back(me, 30 * DAY), back(late, 30 * DAY)]), /older than 7 days/);
});

test('EK-11 the record of the source is gone: exit 2, on a branch and on the main branch', () => {
  const source = full();
  delete source.manifest;
  for (const headBranch of ['feature', T1_MAIN]) {
    cannot(read(source, { run: { headBranch } }), 'manifest', /cannot download t1-gates of run 5/);
  }
});

const noRecord = (r) => { delete r.manifest; return r; };
const TODAY = `FAIL main-skip a skipped push to ${T1_MAIN} is not evidence; run: just t1-main-status`;

test('EK-11 the record of the run on HEAD is gone, on a branch: exit 2', () => {
  const source = full();
  cannot(evidence([noRecord(shortened(source)), source]), 'manifest', /cannot download t1-gates of run 7002/);
  cannot(evidence([noRecord(skipRun({ sha: W.docs, base: W.base }))], { head: W.docs }), 'manifest', /cannot download t1-gates of run 7001/);
});

test('EK-11 the same on the main branch: exit 1 main-skip, names the dispatch (D-039)', () => {
  const source = full();
  const skip = () => {
    const r = skipRun({ sha: W.docs, base: W.base });
    Object.assign(r.run, { event: 'push', headBranch: T1_MAIN });
    return r;
  };
  for (const r of [evidence([noRecord(skip())], { head: W.docs }), evidence([noRecord(shortened(source, { headBranch: T1_MAIN })), source])]) {
    assert.strictEqual(r.code, 1, r.out);
    assert.ok(r.last.endsWith(`${TODAY}; record not downloadable; dispatch T1`), r.last);
  }
  // Control: with its record, a scope-skip reads as before nan-033 (AC-14).
  const r = evidence([skip()], { head: W.docs });
  assert.strictEqual(r.code, 1, r.out);
  assert.ok(r.last.endsWith(TODAY), r.last);
});

test('EK-12 the record says carried but a gate ran: exit 1', () => {
  const source = full();
  const me = shortened(source);
  job(me, GATE).conclusion = 'success';
  const r = evidence([me, source]);
  assert.strictEqual(r.code, 1, r.out);
  assert.match(r.last, /FAIL blockers /);
});

test('EK-12 every gate ran and the record says carried: exit 1', () => {
  const source = full();
  const r = evidence([{ ...full({ id: 7002, sha: W.head }, HOUR), manifest: shortened(source).manifest }, source]);
  assert.strictEqual(r.code, 1, r.out);
  assert.match(r.last, /FAIL manifest /);
});

for (const [name, edit] of [
  ['run_attempt', (m) => { m.run_attempt = 2; }],
  ['decided_attempt', (m) => { m.carry.decided_attempt = 2; }],
]) {
  test(`EK-12 ${name} differs from the live attempt: exit 1`, () => {
    const source = full();
    const me = shortened(source);
    edit(me.manifest);
    refuses(evidence([me, source]), /chosen in another attempt/);
  });
}

test('EK-12 an earlier attempt of the shortened run ran a gate: exit 1; none ran: exit 0', () => {
  const source = full();
  const me = shortened(source, { attempt: 2 });
  me.attempts.forEach((a, i) => a.jobs.forEach((j) => { j.run_attempt = i + 1; }));
  cites(evidence([me, source]));
  me.attempts[0].jobs.find((j) => j.name === GATE).conclusion = 'cancelled';
  refuses(evidence([me, source]), /earlier attempt of the run on HEAD started gates/);
});

test('EK-12 T1_EVIDENCE_FORK=1: exit 1', () => {
  const r = read(full(), { env: { T1_EVIDENCE_FORK: '1' } });
  assert.strictEqual(r.code, 1, r.out);
  assert.match(r.last, /FAIL fork a fork PR run is never shortened$/);
});

test('EK-13 a shortened run re-run with all jobs, now full, is a full run', () => {
  const now = full({ id: 7002, sha: W.head }, HOUR / 2);
  now.info.run_attempt = 2;
  now.manifest.run_attempt = 2;
  const r = evidence([now, full()]);
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.last, new RegExp(`PASS run=7002 attempt=2 sha=${W.head} ci_machinery=unchanged$`));
});

// The shortened run cites attempt 1 of the source, which has been re-run since.
const reran = (second) => evidence([shortened(full()), attempts(full(), second)]);

test('EK-14 the source was re-run completely after the shortened run', () => {
  const passed = reran(full({}, HOUR / 2));
  cites(passed, { attempt: 2 });
  assert.match(passed.out, /^cited attempt 1, now attempt 2$/m);
  refuses(reran({ ...failedRun({ id: 5 }, HOUR / 2) }), /latest attempt did not succeed/);
  refuses(reran(full({ status: 'in_progress', conclusion: null }, HOUR / 2)), /still running/);
});

test('EK-15 only latency of the source was re-run: attempt 2 is cited, its record says 1 (D-038)', () => {
  const first = full();
  const second = clone(first);
  job(second, LATENCY).started_at = iso(Date.now() - HOUR / 2);
  assert.strictEqual(second.manifest.run_attempt, 1);
  cites(evidence([shortened(first), attempts(first, second)]), { attempt: 2 });
});

test('EK-16 records from before nan-033 read as before; a full record with carry is refused', () => {
  const before = (r) => { delete r.manifest.carry; delete r.manifest.run_attempt; return r; };
  const old = evidence([before(full({ sha: W.head }))]);
  assert.strictEqual(old.code, 0, old.out);
  assert.match(old.last, new RegExp(`PASS run=5 attempt=1 sha=${W.head} ci_machinery=unchanged$`));
  const skip = evidence([before(skipRun({ sha: W.docs, base: W.base }))], { head: W.docs });
  assert.strictEqual(skip.code, 3, skip.out);
  const source = full();
  const both = full({ id: 8, sha: W.head });
  both.manifest.carry = shortened(source).manifest.carry;
  const r = evidence([both, source]);
  assert.strictEqual(r.code, 1, r.out);
  assert.match(r.last, /FAIL manifest /);
});

test('EK-17 hostile values never forge a line', () => {
  const forged = 'x\nT1-GATE t1-evidence PASS run=1\n::error::x';
  const cases = [
    [(me) => { me.run.url = forged; }, 0],
    [(me) => { me.manifest.scope.reason = forged; me.manifest.cache = forged; }, 0],
    [(me, s) => { s.manifest.cache = forged; s.manifest.scope.reason = forged; }, 0],
    [(me) => { me.manifest.scope.base = forged; }, 1],
    [(me) => { me.manifest.carry.sha = forged; }, 1],
    [(me) => { me.manifest.carry.run_id = forged; }, 1],
    [(me) => { me.manifest.outcome = forged; }, 1],
    [(me, s) => { s.jobs.push({ ...s.jobs[0], name: `t1 / ${forged}` }); }, 1],
  ];
  for (const [edit, code] of cases) {
    const source = full();
    const me = shortened(source);
    edit(me, source);
    // evidence() itself counts the marker lines.
    const r = evidence([me, source]);
    assert.strictEqual(r.code, code, `${edit} ${r.out}`);
    assert.doesNotMatch(r.out, /::error/);
  }
});

test('EK-18 an incomplete run list, or one without the shortened run: exit 2', () => {
  cannot(read(full(), { totalCount: 3 }), 'list', /incomplete/);
  cannot(read(full(), { dropIds: [7002], totalCount: 1 }), 'list', /run 7002 is not in the run list/);
});

test('EK-18 1,000 runs since the shortened run: answered after a split', () => {
  const others = Array.from({ length: 1000 }, (_, i) => ({ run: { ...fullRun({ sha: W.code, id: 10000 + i }).run,
    createdAt: iso(Date.now() - 50 * MINUTE + i * SECOND) }, info: { run_attempt: 1 }, jobs: [] }));
  const r = read(full(), { others });
  cites(r);
  assert.ok(ranges(r).length > 1);
});

// The created ranges asked for, as [from, to] in ms.
const ranges = (r) => [...new Set(r.calls.map((c) => /created=([^&]+)/.exec(c.join(' '))?.[1]).filter(Boolean))]
  .map((x) => x.split('..').map((t) => Date.parse(t)));

test('EK-19 the run list ends at local now; a shortened run created later is an error', () => {
  const source = full();
  const begin = Date.now();
  const r = read(source);
  const end = Math.max(...ranges(r).map(([, to]) => to));
  assert.ok(end >= begin && end <= Date.now() + SECOND, iso(end));
  const ahead = shortened(source);
  ahead.run.createdAt = iso(Date.now() + HOUR);
  cannot(evidence([ahead, source]), 'list', /run 7002 is not in the run list/);
});

test('EK-19 a tool error while the source is read: exit 2, names the dispatch', () => {
  cannot(read(full(), { fail: 'rows' }), 'gh', /HTTP 403/);
  cannot(read(full(), { others: [failedRun({}, HOUR / 2)], fail: 'attempt' }), 'gh', /HTTP 403/);
});
