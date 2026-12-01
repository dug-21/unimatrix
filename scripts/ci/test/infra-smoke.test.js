'use strict';
// Selftest for smoke-classify.js (C6). Cases S-1..S-7 from test-plan/infra-smoke-model-cache.md.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { classify, timing } = require('../smoke-classify.js');

const rep = (summary, tests) => ({ summary, tests: tests || [] });

test('S-1 rc0 + collected -> PASS', () => {
  const r = classify({ rc: 0, report: rep({ collected: 15, passed: 15 }) });
  assert.strictEqual(r.verdict, 'PASS');
  assert.strictEqual(r.code, 0);
});

test('S-2 rc1 + failed -> FAIL', () => {
  const r = classify({ rc: 1, report: rep({ collected: 15, passed: 13, failed: 2 }) });
  assert.strictEqual(r.verdict, 'FAIL');
  assert.strictEqual(r.code, 1);
  assert.match(r.detail, /failed=2/);
});

test('S-3 rc1 + fixture errors only -> FAIL (R-31)', () => {
  const r = classify({ rc: 1, report: rep({ collected: 15, failed: 0, error: 3 }) });
  assert.strictEqual(r.verdict, 'FAIL');
  assert.match(r.detail, /error=3/);
});

test('S-4 rc1 with no failed/error (session abort) -> ERROR', () => {
  const r = classify({ rc: 1, report: rep({ collected: 15 }) });
  assert.strictEqual(r.verdict, 'ERROR');
  assert.strictEqual(r.code, 2);
});

test('S-5 collected 0 -> ERROR for rc 0 and rc 5', () => {
  for (const rc of [0, 5]) {
    const r = classify({ rc, report: rep({ collected: 0 }) });
    assert.strictEqual(r.verdict, 'ERROR', `rc=${rc}`);
    assert.strictEqual(r.code, 2);
  }
});

test('S-5b all deselected -> ERROR (IS-6)', () => {
  const r = classify({ rc: 0, report: rep({ collected: 733, deselected: 733 }) });
  assert.strictEqual(r.verdict, 'ERROR');
});

test('S-6 pytest internal/usage exits -> ERROR', () => {
  for (const rc of [2, 3, 4]) {
    const r = classify({ rc, report: rep({ collected: 15, failed: 1 }) });
    assert.strictEqual(r.verdict, 'ERROR', `rc=${rc}`);
    assert.match(r.detail, new RegExp(`pytest exit ${rc}`));
  }
});

test('S-7 missing report -> ERROR', () => {
  const r = classify({ rc: 1, report: null });
  assert.strictEqual(r.verdict, 'ERROR');
  assert.strictEqual(r.code, 2);
});

test('timing sums setup/call/teardown and sorts desc', () => {
  const t = timing({
    report: rep({ collected: 2, passed: 1, xfailed: 1 }, [
      { nodeid: 'a', setup: { duration: 0.1 }, call: { duration: 0.2 }, teardown: { duration: 0.1 } },
      { nodeid: 'b', setup: { duration: 1 }, call: { duration: 2 } },
    ]),
    wall: 7, sha: 'abc', mark: 'smoke',
  });
  assert.deepStrictEqual(Object.keys(t),
    ['sha', 'mark', 'collected', 'passed', 'failed', 'xfailed', 'wall_s', 'durations']);
  assert.strictEqual(t.durations[0].nodeid, 'b');
  assert.strictEqual(t.durations[0].s, 3);
  assert.strictEqual(t.durations[1].s, 0.4);
  assert.strictEqual(t.xfailed, 1);
});

test('CLI: exit code and marker match verdict; timing file written', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'smoke-classify-'));
  try {
    const report = path.join(dir, 'r.json');
    const out = path.join(dir, 't.json');
    fs.writeFileSync(report, JSON.stringify(rep({ collected: 3, failed: 1, passed: 2 })));
    const cli = path.join(__dirname, '..', 'smoke-classify.js');
    const env = { ...process.env };
    delete env.GITHUB_STEP_SUMMARY;
    const p = spawnSync(process.execPath, [cli, report, '1', 'infra-smoke', '5', out], { encoding: 'utf8', env });
    assert.strictEqual(p.status, 1);
    assert.match(p.stdout.trim().split('\n').pop(), /^T1-GATE infra-smoke FAIL/);
    assert.strictEqual(JSON.parse(fs.readFileSync(out, 'utf8')).failed, 1);
    const m = spawnSync(process.execPath, [cli, path.join(dir, 'none.json'), '0', 'infra-smoke', '1', out], { encoding: 'utf8', env });
    assert.strictEqual(m.status, 2);
    assert.match(m.stdout.trim().split('\n').pop(), /^T1-GATE infra-smoke ERROR/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
