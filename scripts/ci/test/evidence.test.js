'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { select, classifyJobs } = require('../t1-evidence.js');

const SCRIPT = path.join(__dirname, '..', 't1-evidence.js');
const REGISTRY = require('../t1-registry.json');
const FIXTURE = path.join(__dirname, 'fixtures', 'gh-run-view-jobs.json');
const HEAD = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: __dirname, encoding: 'utf8' }).stdout.trim();

const view = () => JSON.parse(fs.readFileSync(FIXTURE, 'utf8'));
const runRow = (o) => ({ databaseId: 1, status: 'completed', conclusion: 'success', headSha: HEAD,
  event: 'push', headBranch: 'b', createdAt: '2026-12-01T10:00:00Z', url: 'u', ...o });

// Stub `gh` on PATH: serves canned JSON per subcommand (jobs API as ndjson, like --jq) from files in its own directory.
function stubGh({ runs, jobs, attempt = '1', auth = 0 }) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gh-stub-'));
  fs.writeFileSync(path.join(dir, 'runs.json'), JSON.stringify(runs));
  fs.writeFileSync(path.join(dir, 'view.json'), JSON.stringify(jobs));
  const js = `const fs=require('fs'),p=require('path'),a=process.argv.slice(2),d=${JSON.stringify(dir)};
if(a[0]==='auth')process.exit(${auth});
if(a[0]==='run'&&a[1]==='list'){process.stdout.write(fs.readFileSync(p.join(d,'runs.json')));process.exit(0);}
if(a[0]==='api'&&a.includes('--paginate')){for(const j of JSON.parse(fs.readFileSync(p.join(d,'view.json'))).jobs)process.stdout.write(JSON.stringify(j)+'\\n');process.exit(0);}
if(a[0]==='api'){process.stdout.write(${JSON.stringify(attempt)}+'\\n');process.exit(0);}
process.exit(3);`;
  fs.writeFileSync(path.join(dir, 'gh.js'), js);
  if (process.platform === 'win32') {
    fs.writeFileSync(path.join(dir, 'gh.cmd'), `@"${process.execPath}" "%~dp0gh.js" %*\r\n`);
  } else {
    fs.writeFileSync(path.join(dir, 'gh'), `#!/bin/sh\nexec "${process.execPath}" "${dir}/gh.js" "$@"\n`, { mode: 0o755 });
  }
  return dir;
}

function runEvidence(stub) {
  const env = { ...process.env, PATH: `${stubGh(stub)}${path.delimiter}${process.env.PATH}` };
  delete env.T1_EVIDENCE_FORK;
  delete env.T1_REGISTRY;
  const r = spawnSync(process.execPath, [SCRIPT], { env, encoding: 'utf8' });
  return { code: r.status, out: r.stdout };
}

const blockers = (v) => classifyJobs(v.jobs, REGISTRY).blockers;

test('E-1 fixture: every registry cell maps to exactly one job; exit 0', () => {
  const cells = REGISTRY.jobs.reduce((n, j) => n + j.cells.length, 0);
  assert.strictEqual(view().jobs.length, cells, 'fixture must hold every cell (gh run view truncates at 30)');
  assert.deepStrictEqual(blockers(view()), []);
  const r = runEvidence({ runs: [runRow({})], jobs: view() });
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.out, new RegExp(`T1-GATE t1-evidence PASS run=1 attempt=1 sha=${HEAD}`));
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
  const r = runEvidence({ runs: [runRow({})], jobs: view(), attempt: '2' });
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
