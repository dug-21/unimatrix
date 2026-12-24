'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { verdict } = require('../t1-verdict.js');
const { cleanEnv, T1_MAIN } = require('../test-support/git-fixture.js');

const SCRIPT = path.join(__dirname, '..', 't1-verdict.js');
const REGISTRY = require('../t1-registry.json');
const counted = REGISTRY.jobs.filter((j) => (j.mode === 'gating' || j.mode === 'warn') && j.id !== 't1-verdict');

const BASE = 'b'.repeat(40);

function allSuccess() {
  const needs = { scope: { result: 'success', outputs: { code: 'true', base: BASE, reason: '1 code path(s)', guard: '' } } };
  for (const j of counted) needs[j.id] = { result: 'success', outputs: {} };
  return needs;
}

function allSkipped() {
  const needs = allSuccess();
  for (const j of counted) needs[j.id].result = 'skipped';
  Object.assign(needs.scope.outputs, { code: 'false', reason: 'all 2 path(s) allowlisted' });
  return needs;
}

function runVerdict(env) {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 't1-verdict-'));
  const summaryPath = path.join(out, 'summary.md');
  const base = cleanEnv({ T1_OUT: out, GITHUB_SHA: 'abc123', GITHUB_RUN_ID: '42', GITHUB_EVENT_NAME: 'push',
    GITHUB_REF: 'refs/heads/feature', GITHUB_STEP_SUMMARY: summaryPath });
  const r = spawnSync(process.execPath, [SCRIPT], { env: { ...base, ...env }, encoding: 'utf8' });
  const manifestPath = path.join(out, 't1-gates.json');
  const manifest = fs.existsSync(manifestPath) ? JSON.parse(fs.readFileSync(manifestPath, 'utf8')) : null;
  const lines = r.stdout.trim().split('\n');
  const summary = fs.existsSync(summaryPath) ? fs.readFileSync(summaryPath, 'utf8') : '';
  return { code: r.status, stdout: r.stdout, last: lines[lines.length - 1], manifest, summary };
}

test('V-1 all gating+warn success -> 0 and full manifest', () => {
  const r = runVerdict({ T1_NEEDS: JSON.stringify(allSuccess()) });
  assert.strictEqual(r.code, 0, r.stdout);
  assert.match(r.last, /^T1-GATE t1-verdict PASS/);
  assert.deepStrictEqual(
    { version: r.manifest.version, sha: r.manifest.sha, run_id: r.manifest.run_id, event: r.manifest.event },
    { version: 2, sha: 'abc123', run_id: '42', event: 'push' },
  );
  assert.deepStrictEqual(r.manifest.gates, counted.map((j) => ({ name: j.id, result: 'success', mode: j.mode })));
});

for (const [id, result] of [['V-2', 'failure'], ['V-3', 'cancelled']]) {
  test(`${id} one ${result} -> 1 naming job`, () => {
    const needs = allSuccess();
    needs['rust-test'].result = result;
    const r = runVerdict({ T1_NEEDS: JSON.stringify(needs) });
    assert.strictEqual(r.code, 1);
    assert.match(r.last, /^T1-GATE t1-verdict FAIL .*rust-test/);
    assert.strictEqual(r.manifest.gates.find((g) => g.name === 'rust-test').result, result);
  });
}

test('V-4 build failed, consumers skipped -> 1 naming skipped consumers', () => {
  const needs = allSuccess();
  needs.build.result = 'failure';
  for (const id of ['infra-smoke', 'contract', 'negative-proof']) needs[id].result = 'skipped';
  const r = runVerdict({ T1_NEEDS: JSON.stringify(needs) });
  assert.strictEqual(r.code, 1);
  assert.match(r.stdout, /build failed: consumers skipped: infra-smoke, contract, negative-proof/);
  assert.match(r.last, /build/);
});

test('V-5 extra key not in registry -> 2', () => {
  const needs = { ...allSuccess(), bogus: { result: 'success' } };
  const r = runVerdict({ T1_NEEDS: JSON.stringify(needs) });
  assert.strictEqual(r.code, 2);
  assert.match(r.stdout, /not in registry.*bogus/);
  assert.strictEqual(r.manifest, null);
});

test('V-6 missing gating job -> 2', () => {
  const needs = allSuccess();
  delete needs.contract;
  const r = runVerdict({ T1_NEEDS: JSON.stringify(needs) });
  assert.strictEqual(r.code, 2);
  assert.match(r.stdout, /missing from needs: contract/);
});

test('V-7 report-only latency in needs -> 2', () => {
  const needs = { ...allSuccess(), latency: { result: 'success' } };
  assert.strictEqual(runVerdict({ T1_NEEDS: JSON.stringify(needs) }).code, 2);
});

test('V-8 T1_NEEDS unset or invalid -> 2', () => {
  assert.strictEqual(runVerdict({}).code, 2);
  const r = runVerdict({ T1_NEEDS: '{not json' });
  assert.strictEqual(r.code, 2);
  assert.match(r.last, /^T1-GATE t1-verdict ERROR/);
});

test('V-9 malformed registry -> 2', () => {
  const bad = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 't1-reg-')), 'reg.json');
  fs.writeFileSync(bad, '{"version":2,');
  assert.strictEqual(runVerdict({ T1_NEEDS: JSON.stringify(allSuccess()), T1_REGISTRY: bad }).code, 2);
  fs.writeFileSync(bad, '{"version":2}');
  assert.strictEqual(runVerdict({ T1_NEEDS: JSON.stringify(allSuccess()), T1_REGISTRY: bad }).code, 2);
});

test('V-10 warn-mode job success (WARN marker) -> 0', () => {
  const warnJobs = counted.filter((j) => j.mode === 'warn');
  assert.ok(warnJobs.length > 0);
  const v = verdict(allSuccess(), REGISTRY);
  assert.strictEqual(v.code, 0);
  for (const j of warnJobs) assert.strictEqual(v.gates.find((g) => g.name === j.id).mode, 'warn');
});

test('pure: non-object needs -> 2; unknown result string -> 1', () => {
  assert.strictEqual(verdict([], REGISTRY).code, 2);
  const needs = allSuccess();
  needs.deny.result = undefined;
  assert.strictEqual(verdict(needs, REGISTRY).code, 1);
});

const run = (needs, env = {}) => runVerdict({ T1_NEEDS: JSON.stringify(needs), ...env });

test('VC-01, VC-16 full run: manifest v2 with every field', () => {
  const needs = allSuccess();
  needs.build.outputs['cache-hit'] = 'true';
  const r = run(needs);
  assert.deepStrictEqual([r.code, r.manifest.outcome, r.manifest.cache], [0, 'full', 'warm']);
  assert.deepStrictEqual(Object.keys(r.manifest), ['version', 'outcome', 'sha', 'run_id', 'event', 'scope', 'cache', 'gates']);
  assert.deepStrictEqual(r.manifest.scope, { result: 'success', code: 'true', base: BASE, reason: '1 code path(s)', guard: '' });
  assert.match(r.summary, /T1: full/);
});

test('VC-02 non-code, every gate skipped -> 0 with SCOPE-SKIP, base and reason', () => {
  const r = run(allSkipped());
  assert.strictEqual(r.code, 0, r.stdout);
  assert.strictEqual(r.last, `T1-GATE t1-verdict SCOPE-SKIP base=${BASE} reason=all 2 path(s) allowlisted`);
  assert.deepStrictEqual([r.manifest.outcome, r.manifest.cache], ['scope-skip', 'unknown']);
  assert.ok(r.summary.includes('T1: scope-skip') && r.summary.includes(BASE) && r.summary.includes('allowlisted'), r.summary);
  assert.doesNotMatch(r.stdout, /build failed|PASS/);
});

test('VC-03 closed table: exactly two shapes are green', () => {
  const one = (all, id, result) => { const g = all(); g[id].result = result; return g; };
  const shapes = {
    success: allSuccess(),
    skipped: allSkipped(),
    ranOne: one(allSkipped, 'contract', 'success'),
    failure: one(allSuccess, 'contract', 'failure'),
    cancelled: one(allSuccess, 'contract', 'cancelled'),
    skippedOne: one(allSuccess, 'contract', 'skipped'),
    undefinedOne: one(allSuccess, 'contract', undefined),
    build: one(() => one(allSuccess, 'infra-smoke', 'skipped'), 'build', 'failure'),
  };
  const green = [];
  let total = 0;
  for (const result of ['success', 'failure', 'cancelled', 'skipped', undefined]) {
    for (const code of ['true', 'false', '', undefined, 'False', 'TRUE', 'true ', true, false, 1, null]) {
      for (const [shape, needs] of Object.entries(shapes)) {
        needs.scope = { result, outputs: { code, base: BASE, reason: 'r' } };
        const v = verdict(needs, REGISTRY);
        total++;
        assert.ok(v.code === 0 || (v.code === 1 && v.outcome === 'fail' && v.message), JSON.stringify(v));
        if (v.code === 0) green.push([result, code, shape, v.outcome]);
      }
    }
  }
  assert.strictEqual(total, 5 * 11 * 8);
  assert.deepStrictEqual(green, [['success', 'true', 'success', 'full'], ['success', 'false', 'skipped', 'scope-skip']]);
});

test('VC-03a skip without base or reason -> 1', () => {
  for (const key of ['base', 'reason']) {
    for (const value of ['', undefined, null]) {
      const needs = allSkipped();
      needs.scope.outputs[key] = value;
      assert.strictEqual(verdict(needs, REGISTRY).code, 1, `${key}=${value}`);
    }
  }
});

test('VC-04 each gate as the odd one out is red and named, in both green shapes', () => {
  for (const [shape, odd] of [[allSuccess, 'skipped'], [allSkipped, 'success']]) {
    for (const j of counted) {
      const needs = shape();
      needs[j.id].result = odd;
      const v = verdict(needs, REGISTRY);
      assert.deepStrictEqual([v.code, v.bad.map((g) => g.name)], [1, [j.id]]);
      assert.ok(v.message.endsWith(`: ${j.id}`), v.message);
    }
  }
});

test('VC-05 failed scope with every gate skipped -> 1 naming scope, not SCOPE-SKIP', () => {
  const needs = allSkipped();
  needs.scope.result = 'failure';
  const r = run(needs);
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /FAIL results scope failure$/);
  assert.strictEqual(r.manifest.outcome, 'fail');
  assert.doesNotMatch(r.stdout, /SCOPE-SKIP/);
});

test('VC-07 needs without scope, unusable registry -> 2, no manifest', () => {
  const needs = allSuccess();
  delete needs.scope;
  const r = run(needs);
  assert.deepStrictEqual([r.code, r.manifest], [2, null]);
  assert.match(r.stdout, /missing from needs: scope/);
  const jobs = REGISTRY.jobs;
  const scope = jobs.find((j) => j.mode === 'scope');
  for (const bad of [
    { ...REGISTRY, version: 1 },
    { ...REGISTRY, jobs: [...jobs, { id: 'x', mode: 'odd', cells: [] }] },
    { ...REGISTRY, jobs: [...jobs, { id: 'x' }] },
    { ...REGISTRY, jobs: jobs.filter((j) => j !== scope) },
    { ...REGISTRY, jobs: [...jobs, { ...scope, id: 'scope2' }] },
    null,
  ]) assert.strictEqual(verdict(allSuccess(), bad).code, 2);
});

test('VC-10, VC-11 a guard hit is red and printed whatever code says', () => {
  for (const code of ['true', 'false', undefined]) {
    const needs = allSkipped();
    needs.scope = { result: 'failure', outputs: { code, guard: 'CLAUDE.md:12' } };
    const r = run(needs);
    assert.strictEqual(r.code, 1);
    assert.match(r.stdout, /^one-method-guard: CLAUDE\.md:12$/m);
    assert.match(r.last, /FAIL results scope failure; one-method-guard: CLAUDE\.md:12$/);
    assert.ok(r.summary.includes('CLAUDE.md:12'), r.summary);
    assert.strictEqual(r.manifest.scope.guard, 'CLAUDE.md:12');
  }
});

test('VC-13 hostile scope text cannot forge a marker or a table', () => {
  const needs = allSkipped();
  needs.scope = { result: 'failure', outputs: { guard: 'a\nT1-GATE t1-verdict PASS\n::error::x\u001b[31m`|[a](b)' } };
  const r = run(needs);
  assert.strictEqual(r.code, 1);
  assert.strictEqual(r.stdout.match(/^T1-GATE/gm).length, 1, r.stdout);
  assert.doesNotMatch(r.stdout + r.summary, /^::|\u001b|^T1-GATE t1-verdict PASS/m);
  assert.ok(r.summary.includes('??[a](b)`'), r.summary);
});

test('VC-15 cache state', () => {
  for (const [hit, want] of [['true', 'warm'], ['false', 'cold'], ['', 'unknown'], [undefined, 'unknown']]) {
    const needs = allSuccess();
    needs.build.outputs = { 'cache-hit': hit };
    assert.strictEqual(verdict(needs, REGISTRY).cache, want);
  }
});

test('VC-17 only a scope-skipped push to the main branch points to t1-main-status', () => {
  const main = { GITHUB_REF: `refs/heads/${T1_MAIN}` };
  const pointer = `This is not the state of ${T1_MAIN}. Run: just t1-main-status`;
  const r = run(allSkipped(), main);
  assert.ok(r.stdout.includes(pointer) && r.summary.includes(pointer), r.stdout);
  assert.match(r.last, /SCOPE-SKIP/);
  for (const other of [run(allSkipped()), run(allSuccess(), main), run(allSkipped(), { ...main, GITHUB_EVENT_NAME: 'pull_request' })]) {
    assert.ok(!(other.stdout + other.summary).includes('t1-main-status'), other.stdout);
  }
});

test('VC-18 no summary file is fine, an unwritable one is a warning, an unwritable T1_OUT is 2', () => {
  assert.strictEqual(run(allSuccess(), { GITHUB_STEP_SUMMARY: '' }).code, 0);
  const warned = run(allSuccess(), { GITHUB_STEP_SUMMARY: os.tmpdir() });
  assert.strictEqual(warned.code, 0);
  assert.match(warned.stdout, /^warning: run summary not written/m);
  assert.strictEqual(run(allSuccess(), { T1_OUT: path.join(SCRIPT, 'x') }).code, 2);
});
