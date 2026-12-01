'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { verdict } = require('../t1-verdict.js');

const SCRIPT = path.join(__dirname, '..', 't1-verdict.js');
const REGISTRY = require('../t1-registry.json');
const counted = REGISTRY.jobs.filter((j) => (j.mode === 'gating' || j.mode === 'warn') && j.id !== 't1-verdict');

function allSuccess() {
  const needs = {};
  for (const j of counted) needs[j.id] = { result: 'success', outputs: {} };
  return needs;
}

function runVerdict(env) {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 't1-verdict-'));
  const base = { ...process.env, T1_OUT: out, GITHUB_SHA: 'abc123', GITHUB_RUN_ID: '42', GITHUB_EVENT_NAME: 'push' };
  delete base.T1_NEEDS;
  delete base.T1_REGISTRY;
  const r = spawnSync(process.execPath, [SCRIPT], { env: { ...base, ...env }, encoding: 'utf8' });
  const manifestPath = path.join(out, 't1-gates.json');
  const manifest = fs.existsSync(manifestPath) ? JSON.parse(fs.readFileSync(manifestPath, 'utf8')) : null;
  const lines = r.stdout.trim().split('\n');
  return { code: r.status, stdout: r.stdout, last: lines[lines.length - 1], manifest };
}

test('V-1 all gating+warn success -> 0 and full manifest', () => {
  const r = runVerdict({ T1_NEEDS: JSON.stringify(allSuccess()) });
  assert.strictEqual(r.code, 0, r.stdout);
  assert.match(r.last, /^T1-GATE t1-verdict PASS/);
  assert.deepStrictEqual(
    { version: r.manifest.version, sha: r.manifest.sha, run_id: r.manifest.run_id, event: r.manifest.event },
    { version: 1, sha: 'abc123', run_id: '42', event: 'push' },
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
  fs.writeFileSync(bad, '{"version":1,');
  assert.strictEqual(runVerdict({ T1_NEEDS: JSON.stringify(allSuccess()), T1_REGISTRY: bad }).code, 2);
  fs.writeFileSync(bad, '{"version":1}');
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
