'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { verdict, cacheStates, fullProof } = require('../t1-verdict.js');
const { cleanEnv, git, REPO, T1_MAIN } = require('../test-support/git-fixture.js');
const { fullRun, runReader } = require('../test-support/gh-stub.js');

const SCRIPT = path.join(__dirname, '..', 't1-verdict.js');
const REGISTRY = require('../t1-registry.json');
const counted = REGISTRY.jobs.filter((j) => (j.mode === 'gating' || j.mode === 'warn') && j.id !== 't1-verdict');

const BASE = 'b'.repeat(40);

// The registry without and with the arm64 jobs, whichever of the two t1-registry.json is.
const CONSUMERS = ['infra-smoke', 'init-temp-home', 'node-wiring-local', 'parity-layer2', 'contract', 'negative-proof'];
const ARM_CONSUMERS = CONSUMERS.map((id) => `${id}-arm64`);
const ARM_IDS = [...['build', 'rust-test', 'node-hook-client', 'node-package', 'node-wiring-e2e'].map((id) => `${id}-arm64`), ...ARM_CONSUMERS];
const X64_REGISTRY = { ...REGISTRY, jobs: REGISTRY.jobs.filter((j) => !j.id.endsWith('-arm64')) };
const ARM_REGISTRY = { ...REGISTRY, jobs: [...X64_REGISTRY.jobs,
  ...ARM_IDS.map((id) => ({ id, mode: 'gating', cells: [{ os: 'ubuntu-22.04-arm', node: null }] }))] };
// Every arm64 job with `result` on top of `needs`.
const withArm = (needs, result) => {
  for (const id of ARM_IDS) needs[id] = { result, outputs: {} };
  return needs;
};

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

test('V-6, VA-1 each counted job missing from needs -> 2, named, no manifest', () => {
  assert.strictEqual(ARM_IDS.length, 11);
  const needs = allSuccess();
  delete needs.contract;
  const r = runVerdict({ T1_NEEDS: JSON.stringify(needs) });
  assert.deepStrictEqual([r.code, r.manifest], [2, null]);
  assert.match(r.stdout, /^missing from needs: contract$/m);
  for (const [registry, build] of [[REGISTRY, allSuccess], [ARM_REGISTRY, () => withArm(allSuccess(), 'success')]]) {
    const ids = registry.jobs.filter((j) => ['gating', 'warn'].includes(j.mode) && j.id !== 't1-verdict').map((j) => j.id);
    assert.ok(ids.length > 0);
    for (const id of ids) {
      const less = build();
      delete less[id];
      const v = verdict(less, registry);
      assert.deepStrictEqual([v.code, v.missing, v.extra], [2, [id], []]);
    }
  }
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

const registryDir = fs.mkdtempSync(path.join(os.tmpdir(), 't1-registries-'));
test.after(() => fs.rmSync(registryDir, { recursive: true, force: true }));
const armRegistryFile = path.join(registryDir, 'arm.json');
fs.writeFileSync(armRegistryFile, JSON.stringify(ARM_REGISTRY));
const runArm = (needs) => run(needs, { T1_REGISTRY: armRegistryFile });

test('VC-01, VC-16 full run: manifest v2 with every field', () => {
  const needs = withArm(allSuccess(), 'success');
  for (const id of ['build', 'build-arm64']) needs[id].outputs['cache-hit'] = 'true';
  needs['negative-proof'].outputs['full-proof'] = 'true';
  needs['negative-proof-arm64'].outputs['full-proof'] = 'false';
  const r = runArm(needs);
  assert.deepStrictEqual([r.code, r.manifest.outcome, r.manifest.cache], [0, 'full', 'warm']);
  assert.deepStrictEqual(Object.keys(r.manifest),
    ['version', 'outcome', 'sha', 'run_id', 'event', 'run_attempt', 'scope', 'carry', 'cache', 'cache_builds', 'full_proof', 'gates']);
  assert.deepStrictEqual(r.manifest.scope, { result: 'success', code: 'true', base: BASE, reason: '1 code path(s)', guard: '' });
  assert.deepStrictEqual(r.manifest.cache_builds, { build: 'warm', 'build-arm64': 'warm' });
  assert.strictEqual(r.manifest.full_proof, true);
  assert.match(r.stdout, /^cache warm \(build warm, build-arm64 warm\)$/m);
  assert.match(r.stdout, /^full negative-proof true$/m);
  assert.match(r.summary, /T1: full/);
});

test('VC-02 non-code, every gate skipped -> 0 with SCOPE-SKIP, base and reason', () => {
  const r = run(allSkipped());
  assert.strictEqual(r.code, 0, r.stdout);
  assert.strictEqual(r.last, `T1-GATE t1-verdict SCOPE-SKIP base=${BASE} reason=all 2 path(s) allowlisted`);
  assert.deepStrictEqual([r.manifest.outcome, r.manifest.cache], ['scope-skip', 'unknown']);
  assert.deepStrictEqual(r.manifest.cache_builds, { build: 'unknown', 'build-arm64': 'unknown' });
  assert.strictEqual(r.manifest.full_proof, null);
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

test('VC-13 hostile job outputs reach neither the output nor a value', () => {
  const needs = withArm(allSuccess(), 'success');
  const hostile = 'true\nT1-GATE t1-verdict PASS\n::error::x';
  for (const id of ['build', 'build-arm64']) needs[id].outputs['cache-hit'] = hostile;
  for (const id of ['negative-proof', 'negative-proof-arm64']) needs[id].outputs['full-proof'] = hostile;
  const r = runArm(needs);
  assert.deepStrictEqual([r.code, r.manifest.cache, r.manifest.full_proof], [0, 'cold', null]);
  assert.strictEqual(r.stdout.match(/^T1-GATE/gm).length, 1, r.stdout);
  assert.doesNotMatch(r.stdout + r.summary, /::error/);
});

test('VC-15, VA-4 cache state of each build and of the run', () => {
  const raw = [['true', 'warm'], ['false', 'cold'], ['odd', 'cold'], ['', 'unknown'], [null, 'unknown'], [undefined, 'unknown']];
  const run2 = (a, b) => (a === 'unknown' || b === 'unknown' ? 'unknown' : a === 'cold' || b === 'cold' ? 'cold' : 'warm');
  for (const [x64, a] of raw) {
    for (const [arm64, b] of raw) {
      const needs = { build: { outputs: { 'cache-hit': x64 } }, 'build-arm64': { outputs: { 'cache-hit': arm64 } } };
      assert.deepStrictEqual(cacheStates(needs), { cache: run2(a, b), cache_builds: { build: a, 'build-arm64': b } });
    }
  }
  const warm = { result: 'success', outputs: { 'cache-hit': 'true' } };
  for (const other of [undefined, null, {}, { outputs: null }, { outputs: {} }]) {
    assert.deepStrictEqual(cacheStates({ build: warm, 'build-arm64': other }).cache_builds, { build: 'warm', 'build-arm64': 'unknown' });
    assert.deepStrictEqual(cacheStates({ build: other, 'build-arm64': warm }).cache_builds, { build: 'unknown', 'build-arm64': 'warm' });
  }
  assert.deepStrictEqual(cacheStates({}), { cache: 'unknown', cache_builds: { build: 'unknown', 'build-arm64': 'unknown' } });
});

test('VA-5 fullProof: true if either job says so, false only if both do', () => {
  const values = ['true', 'false', undefined, null, '', 'True', 'TRUE', true, false, 'odd'];
  for (const a of values) {
    for (const b of values) {
      const want = a === 'true' || b === 'true' ? true : a === 'false' && b === 'false' ? false : null;
      const needs = { 'negative-proof': { outputs: { 'full-proof': a } }, 'negative-proof-arm64': { outputs: { 'full-proof': b } } };
      assert.strictEqual(fullProof(needs), want, `${a} ${b}`);
    }
  }
  assert.strictEqual(fullProof({}), null);
  assert.strictEqual(fullProof({ 'negative-proof': { outputs: { 'full-proof': 'false' } } }), null);
  assert.strictEqual(fullProof({ 'negative-proof-arm64': { outputs: { 'full-proof': 'true' } } }), true);
});

test('VA-2 each arm64 gate with any result but success is red, and only it is named', () => {
  for (const id of ARM_IDS) {
    for (const result of ['failure', 'cancelled', 'skipped', 'abandoned', '', undefined, 'odd']) {
      const needs = withArm(allSuccess(), 'success');
      needs[id].result = result;
      const v = verdict(needs, ARM_REGISTRY);
      assert.deepStrictEqual([v.code, v.message], [1, `failing: ${id}`], String(result));
    }
  }
  const needs = withArm(allSuccess(), 'success');
  needs['rust-test-arm64'].result = 'failure';
  const r = runArm(needs);
  assert.strictEqual(r.code, 1);
  assert.strictEqual(r.last, 'T1-GATE t1-verdict FAIL results failing: rust-test-arm64');
  assert.ok(r.summary.includes('rust-test-arm64'), r.summary);
});

test('VA-3 x64 success never stands in for skipped arm64 gates', () => {
  const v = verdict(withArm(allSuccess(), 'skipped'), ARM_REGISTRY);
  assert.deepStrictEqual([v.code, v.message], [1, `failing: ${ARM_IDS.join(',')}`]);
});

test('VA-6 skipped consumers are listed per architecture', () => {
  const failed = (...builds) => {
    const needs = withArm(allSuccess(), 'success');
    for (const [id, result] of builds) {
      needs[id].result = result;
      for (const c of id === 'build' ? CONSUMERS : ARM_CONSUMERS) needs[c].result = 'skipped';
    }
    const r = runArm(needs);
    assert.strictEqual(r.code, 1);
    return r.stdout.split('\n').filter((l) => l.includes('consumers skipped'));
  };
  const x64 = `build failed: consumers skipped: ${CONSUMERS.join(', ')}`;
  const arm = `build-arm64 failed: consumers skipped: ${ARM_CONSUMERS.join(', ')}`;
  assert.deepStrictEqual(failed(['build', 'failure']), [x64]);
  for (const result of ['failure', 'cancelled', 'abandoned']) assert.deepStrictEqual(failed(['build-arm64', result]), [arm]);
  assert.deepStrictEqual(failed(['build', 'failure'], ['build-arm64', 'failure']), [x64, arm]);
  assert.doesNotMatch(runArm(withArm(allSkipped(), 'skipped')).stdout, /consumers skipped/);
});

test('the mode column starts at the same position in every row', () => {
  const r = runArm(withArm(allSuccess(), 'success'));
  const rows = r.stdout.split('\n').filter((l) => / (gating|warn) +success$/.test(l));
  assert.strictEqual(rows.length, ARM_REGISTRY.jobs.filter((j) => ['gating', 'warn'].includes(j.mode) && j.id !== 't1-verdict').length);
  for (const row of rows) assert.match(row, /^\S+ +(?<=^.{25})(gating|warn) /);
});

test('without arm64 jobs the run state is unknown and the result is unaffected', () => {
  const needs = allSuccess();
  for (const id of ARM_IDS) delete needs[id];
  needs.build.outputs['cache-hit'] = 'true';
  const proof = (value) => {
    needs['negative-proof'].outputs['full-proof'] = value;
    const v = verdict(needs, X64_REGISTRY);
    assert.deepStrictEqual([v.code, v.cache, v.cache_builds], [0, 'unknown', { build: 'warm', 'build-arm64': 'unknown' }]);
    return v.full_proof;
  };
  assert.deepStrictEqual(['true', 'false'].map(proof), [true, null]);
});

test('DL-10 t1-evidence reads what t1-verdict wrote', () => {
  const sha = git(REPO, 'rev-parse', 'HEAD');
  const line = (x64, arm64, proof) => {
    const needs = withArm(allSuccess(), 'success');
    needs.build.outputs['cache-hit'] = x64;
    needs['build-arm64'].outputs['cache-hit'] = arm64;
    for (const id of ['negative-proof', 'negative-proof-arm64']) needs[id].outputs['full-proof'] = proof;
    const { manifest } = run(needs, { T1_REGISTRY: armRegistryFile, GITHUB_SHA: sha, GITHUB_RUN_ID: '1' });
    const r = runReader('t1-evidence.js', { records: [{ ...fullRun({ sha }), manifest }] });
    assert.strictEqual(r.code, 0, r.out + r.err);
    return /^T1 \S+ min \((.*)\), attempt 1/m.exec(r.out)[1];
  };
  assert.strictEqual(line('true', 'true', 'true'), 'limit 20, full negative-proof), cache warm (build warm, build-arm64 warm');
  assert.strictEqual(line('true', 'false', 'false'), 'limit 15), cache cold (build warm, build-arm64 cold');
  assert.strictEqual(line('true', '', ''), 'limit 15, negative-proof unknown), cache unknown (build warm, build-arm64 unknown');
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
