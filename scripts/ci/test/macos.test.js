'use strict';
// t1-macos.js: outcome table, record and reader (test plan C5). Hand-written records are synthetic.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { REPO, CI_DIR, cleanEnv } = require('../test-support/git-fixture.js');
const { macosOutcome, NOT_REQUIRED } = require('../t1-macos.js');
const REGISTRY = require('../t1-registry.json');
const ABANDONED = require('./fixtures/macos-abandoned-run.json');

const SCRIPT = path.join(CI_DIR, 't1-macos.js');
const LEGS = REGISTRY.macos.cells.flatMap((c) => c.suites.map((suite) => ({ node: c.node, suite })));
const SHA = 'a'.repeat(40);
const tmp = (p) => fs.mkdtempSync(path.join(os.tmpdir(), p));
const last = (text) => text.trim().split('\n').pop();

// One leg raw value per entry of `raws`; the remaining legs are `rest`.
const legs = (raws, rest = 'success') => LEGS.map((l, i) => ({ ...l, raw: i < raws.length ? raws[i] : rest }));
const outcome = (code, result, raws, rest, started = 'success') => macosOutcome({
  scope: { result: 'success', code }, job: { result, started }, legs: legs(raws, rest),
});
const short = (v) => [v.scope, v.outcome, v.red];

test('MW-01 unusable scope -> missing, red, whatever the job did', () => {
  for (const scope of [{ result: 'failure', code: 'true' }, { result: 'cancelled' }, { result: 'success' }, { result: 'success', code: 'True' },
    { result: 'success', code: '' }, {}, undefined]) {
    for (const result of ['success', 'failure', 'cancelled', 'skipped', undefined]) {
      const v = macosOutcome({ scope, job: { result }, legs: legs([]) });
      assert.deepStrictEqual(short(v), ['unknown', 'missing', true]);
      assert.match(v.reason, /^scope /);
    }
  }
});

test('MW-02 non-code and skipped -> missing (not required), green', () => {
  const v = outcome('false', 'skipped', [], '', '');
  assert.deepStrictEqual([...short(v), v.reason], ['non-code', 'missing', false, 'not required: non-code change']);
});

test('MW-03, MW-04, MW-05, MW-11 cancelled, abandoned or skipped on code -> missing before any leg is read', () => {
  for (const result of ['cancelled', 'abandoned', 'skipped']) {
    const none = outcome('true', result, [], '', '');
    assert.deepStrictEqual([...short(none), none.reason],
      ['code', 'missing', true, 'cancelled before provisioning (unassigned or superseded)']);
    const failed = outcome('true', result, ['success', 'failure'], '');
    assert.deepStrictEqual(short(failed), ['code', 'missing', true]);
    assert.strictEqual(failed.reason, 'cancelled after start (superseded, timed out or cancelled); failed: node=22 node-package');
    assert.strictEqual(failed.legs[1].outcome, 'failure');
    assert.deepStrictEqual(short(outcome('true', result, [])), ['code', 'missing', true]);
  }
});

test('MW-06 finished with a failed leg -> failed, with the legs that did not run', () => {
  const v = outcome('true', 'failure', ['failure', '']);
  assert.deepStrictEqual([...short(v), v.reason], ['code', 'failed', true, 'failed: node=22 node-hook-client; not run: node=22 node-package']);
});

test('MW-07, MW-27 a leg that did not run -> missing', () => {
  for (const raw of ['', 'not-run', 'skipped', 'cancelled', undefined]) {
    for (const result of ['success', 'failure']) {
      const v = outcome('true', result, [raw]);
      assert.deepStrictEqual([...short(v), v.reason], ['code', 'missing', true, 'not run: node=22 node-hook-client']);
    }
  }
});

test('MW-08 every leg success -> passed', () => {
  const v = outcome('true', 'success', []);
  assert.deepStrictEqual([...short(v), v.reason], ['code', 'passed', false, '']);
});

test('MW-09 anything else -> missing, unexpected state', () => {
  for (const v of [
    outcome('false', 'success', []), outcome('false', 'cancelled', []), outcome('false', 'abandoned', []), outcome('true', 'failure', []),
    outcome('true', 'success', ['odd']), outcome('true', 'success', ['odd', '']), outcome('true', 'odd', []), outcome('true', undefined, []),
    macosOutcome({ scope: { result: 'success', code: 'true' }, job: { result: 'success' } }),
    macosOutcome({ scope: { result: 'success', code: 'true' }, job: { result: 'success' }, legs: [] }),
  ]) {
    assert.deepStrictEqual([v.outcome, v.red, v.reason], ['missing', true, 'unexpected state']);
    for (const l of v.legs) assert.ok(['success', 'failure', 'not-run'].includes(l.outcome));
  }
});

test('property: exactly one input shape passes', () => {
  const raws = ['success', 'failure', 'not-run', 'skipped', 'cancelled', '', undefined, 'odd'];
  const passed = [];
  for (const result of ['success', 'failure', 'cancelled', 'skipped', undefined]) {
    for (const code of ['true', 'false', '', undefined, 'True', true]) {
      for (const job of ['success', 'failure', 'cancelled', 'abandoned', 'skipped', undefined, 'odd']) {
        for (const a of raws) {
          for (const b of raws) {
            const v = macosOutcome({ scope: { result, code }, job: { result: job, started: 'success' },
              legs: [{ node: '22', suite: 'x', raw: a }, { node: '24', suite: 'x', raw: b }] });
            if (v.outcome === 'passed') passed.push([result, code, job, a, b]);
            assert.strictEqual(v.red, !(v.outcome === 'passed' || v.reason === NOT_REQUIRED));
          }
        }
      }
    }
  }
  assert.deepStrictEqual(passed, [['success', 'true', 'success', 'success', 'success']]);
});

// ---- report ----

function report({ scope = { result: 'success', outputs: { code: 'true' } }, result = 'success', raw = 'success', started = 'success', env = {} } = {}) {
  const dir = tmp('macos-report-');
  const outputs = { started };
  for (const l of LEGS) outputs[`n${l.node}_${l.suite}`] = raw;
  const summary = path.join(dir, 'summary.md');
  const r = spawnSync(process.execPath, [SCRIPT, 'report'], { encoding: 'utf8', env: cleanEnv({
    T1_NEEDS: JSON.stringify({ scope, 'macos-remote': { result, outputs: result === 'skipped' ? {} : outputs } }),
    T1_OUT: dir, GITHUB_STEP_SUMMARY: summary, GITHUB_RUN_ID: '7', GITHUB_RUN_ATTEMPT: '2', GITHUB_SHA: 'c'.repeat(40),
    T1_HEAD_SHA: SHA, GITHUB_EVENT_NAME: 'push', GITHUB_REF: 'refs/heads/f', ...env }) });
  const file = path.join(dir, 't1-macos-status.json');
  return { code: r.status, out: r.stdout, last: last(r.stdout), dir, record: fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : null,
    summary: fs.existsSync(summary) ? fs.readFileSync(summary, 'utf8') : '' };
}
const NON_CODE = { scope: { result: 'success', outputs: { code: 'false' } }, result: 'skipped' };

test('MW-10, MW-11b record: every field, every registry leg, the head SHA', () => {
  const r = report();
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.last, /^T1-GATE t1-macos-report PASS outcome=passed$/);
  const { finished_at: at, ...rest } = r.record;
  assert.ok(!Number.isNaN(Date.parse(at)));
  assert.deepStrictEqual(rest, { version: 1, macos_run_id: '7', attempt: 2, sha: SHA, event: 'push', ref: 'refs/heads/f',
    scope: 'code', outcome: 'passed', reason: '', legs: LEGS.map((l) => ({ ...l, outcome: 'success' })) });
  assert.ok(r.summary.includes('| 22 | success | success | success | success |'), r.summary);
  assert.ok(r.summary.includes('| 24 | success | success | success | - |'), r.summary);
});

test('MA-1, MA-3 output names; an empty wiring output of leg 22 reads as missing', () => {
  const names = ['n22_node-hook-client', 'n22_node-package', 'n22_node-wiring-e2e', 'n22_latency',
    'n24_node-hook-client', 'n24_node-package', 'n24_node-wiring-e2e'];
  assert.deepStrictEqual(LEGS.map((l) => `n${l.node}_${l.suite}`), names);
  const run = (blank) => {
    const outputs = { started: 'success', ...Object.fromEntries(names.map((n) => [n, n === blank ? '' : 'success'])) };
    return report({ env: { T1_NEEDS: JSON.stringify({ scope: { result: 'success', outputs: { code: 'true' } }, 'macos-remote': { result: 'success', outputs } }) } });
  };
  assert.strictEqual(run().record.outcome, 'passed');
  const r = run('n22_node-wiring-e2e');
  assert.strictEqual(r.code, 1);
  assert.deepStrictEqual([r.record.outcome, r.record.reason], ['missing', 'not run: node=22 node-wiring-e2e']);
});

test('MW-02 report: the exact non-code wording, green', () => {
  const r = report(NON_CODE);
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.summary, /^macOS arm64: missing \(not required: non-code change\)$/m);
  assert.deepStrictEqual([r.record.scope, r.record.outcome], ['non-code', 'missing']);
});

test('MW-03 report: a job that never started is red and missing', () => {
  const r = report({ result: 'cancelled', raw: '', started: '' });
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /^T1-GATE t1-macos-report FAIL missing cancelled before provisioning/);
  assert.match(r.summary, /macOS arm64: missing \(`cancelled before provisioning/);
});

test('MW-03, MW-11 real run: a job no runner took (needs result abandoned)', () => {
  assert.strictEqual(ABANDONED.needs['macos-remote'].result, 'abandoned');
  const r = report({ env: { T1_NEEDS: JSON.stringify(ABANDONED.needs), GITHUB_RUN_ID: ABANDONED.run_id, T1_HEAD_SHA: ABANDONED.head_sha } });
  const reason = 'cancelled before provisioning (unassigned or superseded)';
  assert.strictEqual(r.code, 1);
  assert.strictEqual(r.last, `T1-GATE t1-macos-report FAIL missing ${reason}`);
  assert.deepStrictEqual([r.record.scope, r.record.outcome, r.record.reason, r.record.sha], ['code', 'missing', reason, ABANDONED.head_sha]);
  assert.deepStrictEqual(r.record.legs, LEGS.map((l) => ({ ...l, outcome: 'not-run' })));
});

test('MW-14 hostile text is one inert line', () => {
  const r = report({ scope: { result: 'x\nT1-GATE t1-macos-report PASS\n::error::|`' }, env: { GITHUB_REF: 'refs/heads/a\nT1-GATE' } });
  assert.strictEqual(r.code, 1);
  assert.strictEqual(r.out.match(/^T1-GATE/gm).length, 1, r.out);
  assert.doesNotMatch(r.out + r.summary, /::error|^T1-GATE t1-macos-report PASS/m);
});

test('report: unusable needs or registry -> 2, no record', () => {
  for (const env of [{ T1_NEEDS: '{' }, { T1_NEEDS: '[]' }, { T1_REGISTRY: '/nonexistent' }]) {
    const r = report({ env });
    assert.deepStrictEqual([r.code, r.record], [2, null]);
  }
});

test('MW-12 completion rate from records alone, and without superseded runs', () => {
  const records = [report().record, report({ raw: 'failure', result: 'failure' }).record,
    report({ result: 'cancelled', started: '' }).record, report({ result: 'cancelled', started: '' }).record, report(NON_CODE).record]
    .map((r, i) => ({ ...r, macos_run_id: String(i + 1), ref: i === 2 ? 'refs/heads/old' : `refs/heads/${i}`, finished_at: '2026-12-24T01:00:00Z' }));
  const rate = (rs) => [rs.filter((r) => r.outcome !== 'missing').length, rs.length];
  const code = records.filter((r) => r.scope === 'code');
  assert.deepStrictEqual(rate(code), [2, 4]);
  // Same input, same record: only the run list tells superseded (3) from unassigned (4).
  assert.strictEqual(code[2].reason, code[3].reason);
  const runs = [{ id: '3', ref: 'refs/heads/old', created: '2026-12-24T00:30:00Z' }, { id: '9', ref: 'refs/heads/old', created: '2026-12-24T00:50:00Z' },
    { id: '4', ref: 'refs/heads/3', created: '2026-12-24T00:30:00Z' }];
  const superseded = (r) => r.reason.startsWith('cancelled') && runs.some((x) => x.ref === r.ref && x.id !== r.macos_run_id
    && x.created > runs.find((y) => y.id === r.macos_run_id).created && x.created < r.finished_at);
  assert.deepStrictEqual(rate(code.filter((r) => !superseded(r))), [2, 3]);
});

// ---- status ----

const runRow = (o = {}) => ({ id: 7, path: '.github/workflows/t1-macos.yml', event: 'push', status: 'completed', head_sha: SHA,
  created_at: '2026-12-24T00:00:00Z', run_attempt: 2, ...o });

// Stub gh: lists as one JSON object per line, like --jq. `records` maps a run id to its file text.
function status({ runs = [runRow()], records = {}, expired = false, fail = '', env = {}, args = [SHA], viaJust = false } = {}) {
  const dir = tmp('gh-macos-');
  fs.writeFileSync(path.join(dir, 'data.json'), JSON.stringify({ runs, records, expired, fail }));
  fs.writeFileSync(path.join(dir, 'gh.js'), `const fs=require('fs'),p=require('path'),a=process.argv.slice(2);
const d=JSON.parse(fs.readFileSync(p.join(${JSON.stringify(dir)},'data.json'),'utf8'));
const step=a[0]==='run'?'download':/head_sha=/.test(a[2])?'runs':'artifacts';
if(d.fail===step){console.error('HTTP 500');process.exit(1);}
const print=(l)=>process.stdout.write(l.map((x)=>JSON.stringify(x)+'\\n').join(''));
if(step==='runs')print(d.runs);
else if(step==='artifacts'){const id=/runs\\/(\\d+)\\//.exec(a[2])[1];print(id in d.records?[{name:'t1-macos-status',expired:d.expired}]:[{name:'other',expired:false}]);}
else fs.writeFileSync(p.join(a[a.indexOf('-D')+1],'t1-macos-status.json'),d.records[a[2]]);
`);
  fs.writeFileSync(path.join(dir, 'gh'), `#!/bin/sh\nexec "${process.execPath}" "${dir}/gh.js" "$@"\n`, { mode: 0o755 });
  const [cmd, argv] = viaJust ? ['just', ['t1-macos-status', ...args]] : [process.execPath, [SCRIPT, 'status', ...args]];
  const r = spawnSync(cmd, argv, { cwd: REPO, encoding: 'utf8', env: cleanEnv({ PATH: `${dir}${path.delimiter}${process.env.PATH}`, ...env }) });
  return { code: r.status, last: last(r.stdout), out: r.stdout };
}
const PASSED = report().record;
const text = (o = {}) => JSON.stringify({ ...PASSED, ...o });
const seven = (o) => ({ records: { 7: text(o) } });

test('MW-15 passed 0, failed 1, missing 1, non-code 3', () => {
  const ok = status(seven());
  assert.deepStrictEqual([ok.code, ok.last], [0, `T1-GATE t1-macos-status PASS run=7 attempt=2 sha=${SHA}`]);
  const failed = status(seven(report({ raw: 'failure', result: 'failure' }).record));
  assert.strictEqual(failed.code, 1);
  assert.match(failed.last, /FAIL failed run=7 .*failed: node=22 node-hook-client/);
  const missing = status(seven(report({ result: 'cancelled', started: '' }).record));
  assert.strictEqual(missing.code, 1);
  assert.match(missing.last, /FAIL missing run=7 .*cancelled before provisioning/);
  const skip = status(seven(report(NON_CODE).record));
  assert.strictEqual(skip.code, 3);
  assert.match(skip.last, /SCOPE-SKIP outcome=missing not required: non-code change run=7/);
});

test('MW-09 non-code but the job ran is missing, not a scope-skip', () => {
  const r = status(seven(report({ ...NON_CODE, result: 'success' }).record));
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /FAIL missing .*unexpected state/);
});

test('MW-15 no run, running, no artifact, expired artifact', () => {
  assert.match(status({ runs: [] }).last, /FAIL missing no t1-macos run/);
  const running = status({ runs: [runRow({ status: 'queued' })] });
  assert.deepStrictEqual([running.code, running.last], [1, `T1-GATE t1-macos-status FAIL pending run=7 sha=${SHA}`]);
  for (const o of [{}, { ...seven(), expired: true }]) {
    const r = status(o);
    assert.strictEqual(r.code, 1);
    assert.match(r.last, /FAIL missing no valid record/);
  }
});

test('MW-15 a record that is malformed or not of this run is not used', () => {
  const bad = ['{', 'null', '[]', text({ version: 2 }), text({ sha: 'b'.repeat(40) }), text({ macos_run_id: '8' }), text({ attempt: 1 }),
    text({ scope: 'odd' }), text({ outcome: 'green' }), text({ legs: null }), text({ legs: [] }), text({ scope: 'non-code' }),
    text({ legs: PASSED.legs.slice(1) }), text({ legs: PASSED.legs.map((l, i) => (i ? l : { ...l, outcome: 'not-run' })) })];
  for (const t of bad) {
    const r = status({ records: { 7: t } });
    assert.strictEqual(r.code, 1, t);
    assert.match(r.last, /FAIL missing no valid record/, t);
  }
});

test('MA-2 a passed record of a run with legs 18 and 20 is not used', () => {
  const both = ['node-hook-client', 'node-package'];
  const old = [['18', both], ['20', [...both, 'node-wiring-e2e']], ['22', [...both, 'latency']], ['24', [...both, 'node-wiring-e2e']]]
    .flatMap(([node, suites]) => suites.map((suite) => ({ node, suite, outcome: 'success' })));
  const r = status(seven({ legs: old }));
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /FAIL missing no valid record/);
});

test('MW-15 bad argument or any gh failure -> 2', () => {
  for (const args of [['abc'], [`${SHA}0`], [SHA.toUpperCase()]]) assert.strictEqual(status({ args }).code, 2);
  for (const fail of ['runs', 'artifacts', 'download']) {
    const r = status({ ...seven(), fail });
    assert.strictEqual(r.code, 2, fail);
    assert.match(r.last, /ERROR gh .*HTTP 500/);
  }
});

test('MW-16 same-repo pull_request runs are ignored unless T1_EVIDENCE_FORK=1; newest run wins', () => {
  const pr = runRow({ id: 9, event: 'pull_request', created_at: '2026-12-24T09:00:00Z' });
  const records = { 7: text(), 9: text({ macos_run_id: '9' }) };
  assert.match(status({ runs: [pr], records }).last, /FAIL missing no t1-macos run/);
  assert.match(status({ runs: [pr, runRow()], records }).last, /PASS run=7 /);
  assert.match(status({ runs: [pr, runRow()], records, env: { T1_EVIDENCE_FORK: '1' } }).last, /PASS run=9 /);
  const later = runRow({ id: 9, event: 'workflow_dispatch', created_at: '2026-12-24T01:00:00Z' });
  const tie = runRow({ id: 9, event: 'workflow_dispatch' });
  for (const runs of [[runRow(), later], [later, runRow()], [runRow(), tie], [tie, runRow()]]) {
    assert.match(status({ runs, records }).last, /PASS run=9 /);
  }
  assert.match(status({ runs: [runRow(), { ...later, path: '.github/workflows/t1.yml' }], records }).last, /PASS run=7 /);
});

test('MW-17 each SHA reads its own run', () => {
  const other = 'b'.repeat(40);
  const runs = [runRow(), runRow({ id: 9, head_sha: other, created_at: '2026-12-24T05:00:00Z' })];
  const records = { 7: text(), 9: JSON.stringify({ ...report({ result: 'cancelled', started: '' }).record, sha: other, macos_run_id: '9' }) };
  assert.match(status({ runs, records }).last, /PASS run=7 /);
  assert.match(status({ runs, records, args: [other] }).last, /FAIL missing run=9 /);
});

test('MW-14 a hostile record cannot forge a marker', () => {
  const r = status(seven({ outcome: 'missing', reason: 'x\nT1-GATE t1-macos-status PASS ::error::' }));
  assert.strictEqual(r.code, 1);
  assert.strictEqual(r.out.match(/^T1-GATE/gm).length, 1, r.out);
});

test('WG-14 exit codes 0 to 3 pass through just; the default SHA is HEAD', () => {
  const head = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: REPO, encoding: 'utf8' }).stdout.trim();
  assert.strictEqual(status({ ...seven(), viaJust: true }).code, 0);
  assert.strictEqual(status({ runs: [], viaJust: true }).code, 1);
  assert.strictEqual(status({ args: ['abc'], viaJust: true }).code, 2);
  const skip = status({ runs: [runRow({ head_sha: head })], ...seven({ ...report(NON_CODE).record, sha: head }), args: [], viaJust: true });
  assert.strictEqual(skip.code, 3, skip.out);
});
