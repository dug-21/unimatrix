'use strict';
// nan-033 source rules (SQ-): the pure functions of t1-source.js with fixed times. The same rules against
// a git remote and the stub `gh` are in source-lookup.test.js. Job lists are a real full run whose results
// and times the tests change (synthetic); the captures are named with their run id.
const test = require('node:test');
const assert = require('node:assert');
const rules = require('../t1-source.js');
const { gateIds, jobId } = require('../t1-runs.js');
const { load, clone, fullRun, skipRun } = require('../test-support/gh-stub.js');

const REGISTRY = require('../t1-registry.json');
const SECOND = 1000;
const DAY = 24 * 3600 * SECOND;
// The source's earliest gate start.
const T0 = Date.parse('2026-12-20T12:00:00Z');
const GATE = 't1 / rust-test';
const OTHER = 't1 / node-package (os=ubuntu-latest, node=24)';
const WARN = 't1 / deny';
const LATENCY = 't1 / latency (os=ubuntu-latest, node=22)';
const IDS = new Set(gateIds(REGISTRY));

const iso = (t) => new Date(t).toISOString();
const isGate = (j) => IDS.has(jobId(j.name));

// The job list of a full run with every gate at `result`, from `start` to `end`. `edit` maps a job name to
// changed fields, or to null to leave the job out.
function jobList({ result = 'success', start = T0, end = T0 + 600 * SECOND, edit = {} } = {}) {
  return load('gh-run-view-jobs.json').jobs.filter((j) => edit[j.name] !== null).map((j) => ({
    ...j, started_at: iso(start), completed_at: iso(end), ...(isGate(j) ? { conclusion: result } : {}), ...edit[j.name],
  }));
}
const attempt = ({ status = 'completed', conclusion = 'failure', updatedAt = iso(T0 + 700 * SECOND), jobs, ...list } = {}) => (
  { status, conclusion, updatedAt, jobs: jobs || jobList(list) });
const voids = (...attempts) => rules.disqualifies(attempts, REGISTRY, T0);
const fail = (conclusion) => ({ [GATE]: { conclusion } });

const INVENTED = 'exploded';
const UNFINISHED = ['in_progress', 'queued', 'waiting', 'pending', 'requested', INVENTED];

test('SQ-01 origin: the control passes; each broken field is named', () => {
  const row = { path: rules.WORKFLOW, repo: 'o/r', headRepo: 'o/r', event: 'push' };
  assert.strictEqual(rules.originProblem(row), null);
  assert.strictEqual(rules.originProblem({ ...row, event: 'workflow_dispatch' }), null);
  for (const headRepo of ['fork/r', null, undefined]) assert.match(rules.originProblem({ ...row, headRepo }), /another repository/);
  assert.match(rules.originProblem({ ...row, repo: null, headRepo: null }), /another repository/, 'both unknown');
  for (const path of ['.github/workflows/t1-pr.yml', '.github/workflows/t1.yml@x', undefined]) {
    assert.match(rules.originProblem({ ...row, path }), /not a t1.yml run/);
  }
  for (const event of ['pull_request', 'pull_request_target', 'schedule', undefined]) assert.match(rules.originProblem({ ...row, event }), /event/);
});

test('SQ-02 result: only a completed success, whatever the other value', () => {
  assert.strictEqual(rules.statusProblem({ status: 'completed', conclusion: 'success' }), null);
  for (const status of UNFINISHED) assert.match(rules.statusProblem({ status, conclusion: 'success' }), /still running/);
  for (const conclusion of ['failure', 'cancelled', 'timed_out', 'neutral', 'skipped', INVENTED, null, '']) {
    assert.match(rules.statusProblem({ status: 'completed', conclusion }), /did not succeed/);
  }
});

test('SQ-02 result: every gating and warn cell must be green, one at a time', () => {
  assert.strictEqual(rules.resultProblem(jobList(), REGISTRY), null);
  const cells = jobList().filter(isGate);
  assert.ok(cells.length > IDS.size, 'has matrix cells');
  for (const { name } of cells) {
    assert.ok(rules.resultProblem(jobList({ edit: { [name]: { conclusion: 'failure' } } }), REGISTRY), `${name} failed`);
    assert.ok(rules.resultProblem(jobList({ edit: { [name]: null } }), REGISTRY), `${name} missing`);
  }
  assert.ok(rules.resultProblem([], REGISTRY));
  assert.strictEqual(rules.resultProblem(jobList({ edit: { [LATENCY]: { conclusion: 'failure' } } }), REGISTRY), null, 'latency is no gate');
});

test('SQ-07 record: needs full_proof true only if HEAD needs the proof', () => {
  const { run, manifest } = fullRun({ sha: 'a'.repeat(40) });
  assert.strictEqual(rules.recordProblem({ ...manifest, full_proof: true }, run, true), null);
  assert.strictEqual(rules.recordProblem(manifest, run, false), null);
  for (const full_proof of [false, null, undefined, 'true', 1]) {
    assert.match(rules.recordProblem({ ...manifest, full_proof }, run, true), /no full negative proof/);
  }
  assert.strictEqual(rules.recordProblem({ ...manifest, run_attempt: 1 }, { ...run, attempt: 2 }, false), null, 'D-038');
  for (const g of [null, undefined, [], 'x']) assert.match(rules.recordProblem(g, run, false), /does not agree/);
});

test('SQ-10 no failed gate: a cancelled or unfinished run does not disqualify', () => {
  const real = load('cancelled-run.json');
  assert.strictEqual(real.run.conclusion, 'cancelled');
  assert.strictEqual(real.jobs.find((j) => j.name === 't1 / t1-verdict').conclusion, 'failure');
  const before = Date.parse(real.run.createdAt);
  assert.strictEqual(rules.disqualifies(real.attempts, REGISTRY, before), false, 'real run 51985862965');

  const verdict = { 't1 / t1-verdict': { conclusion: 'failure' } };
  for (const result of ['success', 'skipped', 'cancelled']) assert.strictEqual(voids(attempt({ conclusion: 'cancelled', result, edit: verdict })), false);
  // A failure in the scope job alone (D-021).
  const scope = { 't1 / scope': { conclusion: 'failure' }, ...verdict };
  assert.strictEqual(voids(attempt({ result: 'skipped', edit: scope })), false);
  assert.strictEqual(voids(attempt({ conclusion: 'cancelled', result: 'skipped', edit: scope })), false);
  for (const status of UNFINISHED) {
    assert.strictEqual(voids(attempt({ status, conclusion: null, result: null })), false, status);
    assert.strictEqual(voids(attempt({ status, conclusion: null, result: null, edit: { [GATE]: { conclusion: '' } } })), false, status);
    assert.strictEqual(voids(attempt({ status, conclusion: null, jobs: [] })), false, `${status}, no jobs yet`);
  }
});

test('SQ-11 a cancelled or unfinished run with a failed gate disqualifies', () => {
  for (const gate of ['failure', 'timed_out', 'abandoned', 'startup_failure', 'action_required', INVENTED]) {
    assert.strictEqual(voids(attempt({ conclusion: 'cancelled', result: 'cancelled', edit: fail(gate) })), true, `cancelled, ${gate}`);
    for (const status of UNFINISHED) {
      assert.strictEqual(voids(attempt({ status, conclusion: null, result: null, edit: fail(gate) })), true, `${status}, ${gate}`);
    }
  }
  assert.strictEqual(voids(attempt({ conclusion: 'cancelled', result: 'cancelled', edit: { [WARN]: { conclusion: 'failure' } } })), true, 'a warn gate');
  assert.strictEqual(voids(attempt({ conclusion: 'cancelled', edit: { [LATENCY]: { conclusion: 'failure' } } })), false, 'latency is no gate');
});

test('SQ-12 every other conclusion counts, known or not, unless all gates were skipped', () => {
  for (const conclusion of ['failure', 'timed_out', 'action_required', 'stale', 'neutral', 'startup_failure', 'skipped', null, '', undefined, INVENTED]) {
    const a = { ...attempt({ result: 'skipped', edit: { [GATE]: { conclusion: 'success' } } }), conclusion };
    assert.strictEqual(voids(a), true, `${conclusion}, one gate ran`);
    assert.strictEqual(voids({ ...a, jobs: jobList({ result: 'skipped' }) }), false, `${conclusion}, all skipped`);
    assert.strictEqual(voids({ ...a, jobs: jobList({ result: 'skipped', edit: { [GATE]: null } }) }), true, `${conclusion}, one gate not listed`);
  }
  // The matrix of a skipped job is not expanded: one job for all cells, as in the scope-skip capture.
  const unexpanded = skipRun({ sha: 'a'.repeat(40), base: 'b'.repeat(40) }).jobs;
  assert.strictEqual(voids(attempt({ jobs: unexpanded })), false);
});

test('SQ-12 scope timed out and the gates are listed as cancelled (#6249): counts', () => {
  assert.strictEqual(voids(attempt({ result: 'cancelled', edit: { 't1 / scope': { conclusion: 'cancelled' } } })), true);
});

test('SQ-13 startup_failure lists no jobs: its last update decides (synthetic)', () => {
  const start = (updatedAt) => voids({ status: 'completed', conclusion: 'startup_failure', updatedAt, jobs: [] });
  assert.strictEqual(start(iso(T0 - SECOND)), false);
  assert.strictEqual(start(iso(T0)), true);
  assert.strictEqual(start(iso(T0 + SECOND)), true);
  for (const unusable of [undefined, null, '', 'soon', 0]) assert.strictEqual(start(unusable), true, String(unusable));
});

const failedOne = (o = {}) => attempt({ edit: fail('failure'), ...o });
const cancelledOne = (o = {}) => attempt({ conclusion: 'cancelled', result: 'cancelled', ...o });

const running = (status) => attempt({ status, conclusion: null, result: null });

test('SQ-20 failed, then cancelled before any gate ended: counts', () => {
  assert.strictEqual(voids(failedOne(), cancelledOne()), true);
});

test('SQ-21 failed, then running or queued: counts', () => {
  for (const status of ['in_progress', 'queued']) assert.strictEqual(voids(failedOne(), running(status)), true, status);
});

test('SQ-23 failed, cancelled, cancelled: counts; three times cancelled without a failed gate: does not', () => {
  assert.strictEqual(voids(failedOne(), cancelledOne(), cancelledOne()), true);
  assert.strictEqual(voids(cancelledOne(), failedOne(), cancelledOne()), true);
  assert.strictEqual(voids(cancelledOne(), cancelledOne(), cancelledOne()), false);
});

test('SQ-24 result and time come from the same attempt', () => {
  const early = { start: T0 - 900 * SECOND, end: T0 - 300 * SECOND };
  assert.strictEqual(voids(failedOne(early), cancelledOne({ start: T0 + SECOND })), false);
  assert.strictEqual(voids(cancelledOne(early), failedOne({ start: T0 + SECOND })), true, 'the other way round');
});

test('SQ-26 earlierAttemptRanGates: any gate that was not skipped, or an attempt that is not listed', () => {
  const list = (n, result) => jobList({ result }).map((j) => ({ ...j, run_attempt: n }));
  const ran = (jobs, n) => rules.earlierAttemptRanGates(jobs, n, REGISTRY);
  for (const result of ['success', 'failure', 'cancelled', null, INVENTED]) assert.strictEqual(ran([...list(1, result), ...list(2, 'skipped')], 2), true, String(result));
  const one = list(1, 'skipped').map((j) => (j.name === OTHER ? { ...j, conclusion: 'cancelled' } : j));
  assert.strictEqual(ran([...one, ...list(2, 'skipped')], 2), true, 'one cell');
  assert.strictEqual(ran([...list(1, 'skipped'), ...list(2, 'success')], 2), false, 'its own gates do not count');
  assert.strictEqual(ran(list(2, 'skipped'), 2), true, 'attempt 1 is not listed');
  assert.strictEqual(ran([...list(1, 'skipped'), ...list(3, 'skipped')], 3), true, 'attempt 2 is not listed');
  assert.strictEqual(ran([], 1), false, 'attempt 1 has none before it');
});

test('SQ-30 a partial re-run keeps the age of its oldest gate', () => {
  const jobs = jobList({ start: T0 + 6 * DAY, edit: { [GATE]: { started_at: iso(T0) } } });
  assert.strictEqual(rules.earliestGateStart(jobs, REGISTRY), T0);
  assert.strictEqual(rules.ageProblem(jobs, REGISTRY, T0 + 6.5 * DAY), null);
  assert.match(rules.ageProblem(jobs, REGISTRY, T0 + 7 * DAY + SECOND), /older than 7 days/);
  const real = load('rerun-run.json').jobs;
  const starts = new Set(real.filter(isGate).map((j) => j.started_at));
  assert.ok(real.every((j) => j.run_attempt === 2) && starts.size > 1, 'real run 52004967031: the re-run shows old starts');
});

test('SQ-31 age: exactly 7 days is accepted; the oldest gating or warn job decides', () => {
  assert.strictEqual(rules.MAX_AGE_MS, 7 * DAY);
  for (const name of [GATE, WARN, OTHER]) {
    const jobs = jobList({ start: T0 + DAY, edit: { [name]: { started_at: iso(T0) } } });
    assert.strictEqual(rules.ageProblem(jobs, REGISTRY, T0 + 7 * DAY), null, name);
    assert.match(rules.ageProblem(jobs, REGISTRY, T0 + 7 * DAY + SECOND), /older than 7 days/, name);
  }
  for (const name of [LATENCY, 't1 / scope', 't1 / t1-verdict']) {
    const jobs = jobList({ edit: { [name]: { started_at: iso(T0 - DAY) } } });
    assert.strictEqual(rules.ageProblem(jobs, REGISTRY, T0 + 7 * DAY), null, `${name} is ignored`);
  }
  assert.ok(rules.ageProblem(jobList(), REGISTRY, NaN), 'no usable moment of judging');
});

test('SQ-32 a gate without a usable start: no age, refused', () => {
  for (const started_at of [null, undefined, '', 'soon', 0]) {
    const jobs = jobList({ edit: { [OTHER]: { started_at } } });
    assert.strictEqual(rules.earliestGateStart(jobs, REGISTRY), null, String(started_at));
    assert.match(rules.ageProblem(jobs, REGISTRY, T0), /no usable start time/);
  }
  assert.strictEqual(rules.earliestGateStart(jobList({ edit: { [GATE]: null } }), REGISTRY), null, 'gate not listed');
  assert.strictEqual(rules.earliestGateStart([], REGISTRY), null);
});

test('SQ-34 a failed attempt that ended before the source started is older; at the same moment it is not', () => {
  const ends = (end) => voids(failedOne({ start: T0 - DAY, end, updatedAt: iso(T0 + DAY) }));
  assert.strictEqual(ends(T0 - SECOND), false);
  assert.strictEqual(ends(T0 - 1), false);
  assert.strictEqual(ends(T0), true);
  assert.strictEqual(ends(T0 + SECOND), true);
});

test('SQ-35 the last gate to end decides, not the failed one', () => {
  const gates = { start: T0 - DAY, end: T0 - 60 * SECOND, updatedAt: iso(T0 - DAY) };
  assert.strictEqual(voids(failedOne(gates)), false);
  assert.strictEqual(voids(failedOne({ ...gates, edit: { ...fail('failure'), [OTHER]: { completed_at: iso(T0 + SECOND) } } })), true);
});

test('SQ-36 a gate without an end, or a cell not listed: the last update decides', () => {
  const gates = { start: T0 - DAY, end: T0 - 60 * SECOND };
  for (const [name, change] of [['no end', { completed_at: null }], ['bad end', { completed_at: 'soon' }], ['not listed', null]]) {
    const a = (updatedAt) => voids({ ...failedOne({ ...gates, edit: { ...fail('failure'), [OTHER]: change } }), updatedAt });
    assert.strictEqual(a(iso(T0 - SECOND)), false, name);
    assert.strictEqual(a(iso(T0 + SECOND)), true, name);
    for (const unusable of [undefined, 'soon']) assert.strictEqual(a(unusable), true, name);
  }
  // A skipped gate has no end that matters.
  const skipped = { ...fail('failure'), [WARN]: { conclusion: 'skipped', completed_at: iso(T0 + DAY) } };
  assert.strictEqual(voids(failedOne({ ...gates, edit: skipped, updatedAt: iso(T0 + DAY) })), false);
});

test('SQ-37 an unfinished attempt with a failed gate counts, however old the gate is', () => {
  const old = { start: T0 - DAY, end: T0 - 60 * SECOND, updatedAt: iso(T0 - SECOND) };
  assert.strictEqual(voids(failedOne({ ...old, status: 'in_progress', conclusion: null })), true);
});

test('scopeStart (ADR-003): the moment of a shortened run, or null', () => {
  const jobs = jobList({ edit: { 't1 / scope': { started_at: iso(T0 - SECOND) } } });
  assert.strictEqual(rules.scopeStart(jobs, REGISTRY), T0 - SECOND);
  for (const started_at of [null, 'soon']) assert.strictEqual(rules.scopeStart(jobList({ edit: { 't1 / scope': { started_at } } }), REGISTRY), null);
  assert.strictEqual(rules.scopeStart(jobList({ edit: { 't1 / scope': null } }), REGISTRY), null);
  assert.strictEqual(rules.scopeStart(undefined, REGISTRY), null);
});

test('the rules change nothing they are given', () => {
  const jobs = Object.freeze(jobList().map(Object.freeze));
  const copy = clone(jobs);
  rules.resultProblem(jobs, REGISTRY);
  rules.ageProblem(jobs, REGISTRY, T0);
  voids(attempt({ jobs }));
  assert.deepStrictEqual(clone(jobs), copy);
});
