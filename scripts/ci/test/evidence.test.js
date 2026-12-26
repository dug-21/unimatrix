'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { spawnSync } = require('child_process');
const { select, classifyJobs } = require('../t1-evidence.js');
const { load, fullRun, runReader } = require('../test-support/gh-stub.js');

const REGISTRY = require('../t1-registry.json');
const HEAD = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: __dirname, encoding: 'utf8' }).stdout.trim();

const view = () => load('gh-run-view-jobs.json');
const runRow = (o) => fullRun({ sha: HEAD, ...(o.databaseId ? { id: o.databaseId } : {}), ...o }).run;

// Every run in `runs` serves the same jobs, attempt and a manifest that agrees with it.
function runEvidence({ runs, jobs, attempt = 1, ...stub }) {
  const records = runs.map((run) => ({ ...fullRun({ sha: run.headSha, id: run.databaseId, event: run.event }), run, jobs: jobs.jobs }));
  records.forEach((r) => { r.info.run_attempt = attempt; });
  return runReader('t1-evidence.js', { records, ...stub });
}

const blockers = (v) => classifyJobs(v.jobs, REGISTRY).blockers;

test('E-1, SF-1 fixture: every registry cell maps to exactly one job; exit 0', () => {
  const cells = REGISTRY.jobs.reduce((n, j) => n + j.cells.length, 0);
  assert.strictEqual(view().jobs.length, cells, 'fixture must hold every cell (gh run view truncates at 30)');
  assert.deepStrictEqual(blockers(view()), []);
  const r = runEvidence({ runs: [runRow({})], jobs: view() });
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.out, new RegExp(`T1-GATE t1-evidence PASS run=1 attempt=1 sha=${HEAD} ci_machinery=(changed|unchanged|unknown)\n$`));
});

test('E-2 newest run failed while older passed (same SHA) -> blocker', () => {
  const runs = [runRow({ databaseId: 1 }), runRow({ databaseId: 2, conclusion: 'failure', createdAt: '2026-12-01T11:00:00Z' })];
  const s = select(runs, HEAD);
  assert.strictEqual(s.run.databaseId, 2);
  assert.match(s.blockers.join(), /newest T1 run 2 .*failure/);
  const v = view();
  v.jobs[3].conclusion = 'failure';
  assert.strictEqual(runEvidence({ runs, jobs: v }).code, 1);
});

test('E-3 re-run attempt 2 green over attempt 1 red -> latest attempt used, counted once', () => {
  const r = runEvidence({ runs: [runRow({})], jobs: view(), attempt: 2 });
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.out, /attempt=2/);
});

test('E-4 newest in_progress -> blocker', () => {
  const runs = [runRow({}), runRow({ databaseId: 2, status: 'in_progress', conclusion: '', createdAt: '2026-12-01T11:00:00Z' })];
  assert.match(select(runs, HEAD).blockers.join(), /still running/);
  const r = runEvidence({ runs, jobs: view() });
  assert.strictEqual(r.code, 1);
  assert.match(r.out, /BLOCKER: T1 still running/);
});

test('E-5 missing cell -> blocker naming cell', () => {
  const v = view();
  v.jobs = v.jobs.filter((j) => j.name !== 't1 / node-hook-client (os=windows-latest, node=24)');
  assert.deepStrictEqual(blockers(v), ['missing cell node-hook-client (os=windows-latest, node=24)']);
});

test('E-6 unmapped t1 / job -> blocker; non-t1 job ignored', () => {
  const v = view();
  v.jobs.push({ ...v.jobs[0], name: 't1 / foo' }, { ...v.jobs[0], name: 'other / thing' });
  assert.deepStrictEqual(blockers(v), ['unmapped job t1 / foo']);
});

test('E-7 report-only latency failure does not block', () => {
  const v = view();
  for (const j of v.jobs) if (j.name.startsWith('t1 / latency')) j.conclusion = 'failure';
  assert.deepStrictEqual(blockers(v), []);
});

test('E-8 gating cell cancelled -> blocker', () => {
  const v = view();
  v.jobs.find((j) => j.name === 't1 / contract').conclusion = 'cancelled';
  assert.deepStrictEqual(blockers(v), ['t1 / contract cancelled']);
});

test('E-9 no run for SHA -> blocker "no T1 run on HEAD"', () => {
  const r = runEvidence({ runs: [runRow({ headSha: 'deadbeef' })], jobs: view() });
  assert.strictEqual(r.code, 1);
  assert.match(r.out, /BLOCKER: no T1 run on HEAD/);
});

test('E-10 two completed runs same SHA -> newest selected, older named', () => {
  const runs = [runRow({ databaseId: 7, event: 'push' }), runRow({ databaseId: 8, event: 'workflow_dispatch', createdAt: '2026-12-01T12:00:00Z' })];
  const r = runEvidence({ runs, jobs: view() });
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.out, /older run 7 \(push\) success/);
  assert.match(r.out, /PASS run=8/);
});

test('duplicate cell and warn-mode failure -> blockers', () => {
  const v = view();
  const dep = v.jobs.find((j) => j.name === 't1 / deny');
  v.jobs.push({ ...dep });
  assert.deepStrictEqual(blockers(v), ['duplicate cell deny (os=ubuntu-22.04, node=null)']);
  v.jobs.pop();
  dep.conclusion = 'failure';
  assert.deepStrictEqual(blockers(v), ['t1 / deny failure']);
});

test('gh unauthenticated -> exit 2; t1-verdict must be success', () => {
  assert.strictEqual(runEvidence({ runs: [], jobs: view(), auth: 1 }).code, 2);
  const v = view();
  v.jobs.find((j) => j.name === 't1 / t1-verdict').conclusion = 'failure';
  assert.deepStrictEqual(blockers(v), ['t1 / t1-verdict failure']);
});
