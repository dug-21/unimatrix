'use strict';
// Stub `gh` for the run readers, and run records to serve from it.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { CI_DIR, cleanEnv } = require('./git-fixture.js');

const FIXTURES = path.join(CI_DIR, 'test', 'fixtures');
const load = (name) => JSON.parse(fs.readFileSync(path.join(FIXTURES, name), 'utf8'));
const clone = (x) => JSON.parse(JSON.stringify(x));

// The scope-skip run, with only its SHA, run ID and base replaced. The originals come from the
// fixture, so a capture that contradicts itself stays contradictory.
function skipRun({ sha, id = 7001, base }) {
  const raw = load('scope-skip-run.json');
  const swaps = [[raw.run.headSha, sha], [String(raw.run.databaseId), String(id)], [raw.manifest.scope.base, base]];
  const text = swaps.reduce((t, [from, to]) => t.split(from).join(to), JSON.stringify(raw));
  return JSON.parse(text);
}

// A full green run (synthetic manifest over the full-run fixture).
function fullRun({ sha, id = 1, ...run }) {
  const event = run.event || 'push';
  return {
    run: { databaseId: id, status: 'completed', conclusion: 'success', headSha: sha, event, headBranch: 'b',
      createdAt: '2026-12-01T10:00:00Z', url: 'u', ...run },
    info: { run_attempt: 1, run_started_at: '2026-12-01T20:05:00Z' },
    jobs: load('gh-run-view-jobs.json').jobs,
    manifest: { version: 2, outcome: 'full', sha, run_id: String(id), event,
      scope: { result: 'success', code: 'true', base: 'b'.repeat(40), reason: '1 code path(s)', guard: '' }, cache: 'warm', gates: [] },
  };
}

// Installs `gh` in a new directory and returns it. `records` are {run, info, jobs, manifest}; a manifest
// may be a string (served as is) or undefined (no such artifact). Lists print one object per line,
// like --jq. Without --paginate only 30 jobs are served. fail: a step name that errors.
// macos: 'none' (no run), 'error' or 'hang'.
function stubGh({ records = [], auth = 0, fail = '', macos = 'none', rawRuns }) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gh-stub-'));
  fs.writeFileSync(path.join(dir, 'data.json'), JSON.stringify({ records, auth, fail, macos, rawRuns }));
  fs.writeFileSync(path.join(dir, 'gh.js'), `const fs=require('fs'),p=require('path'),a=process.argv.slice(2);
const d=JSON.parse(fs.readFileSync(p.join(__dirname,'data.json'),'utf8'));
fs.appendFileSync(p.join(__dirname,'calls'),JSON.stringify(a)+'\\n');
const url=a[0]==='api'?a.find((x)=>x.startsWith('repos/')):'';
const step=a[0]==='auth'?'auth':a[0]==='run'?a[1]:/head_sha=/.test(url)?'macos':/\\/jobs\\?/.test(url)?'jobs':'info';
if(step==='auth')process.exit(d.auth);
if(step==='macos'){
  if(d.macos==='hang')setTimeout(()=>{},300000);
  else process.exit(d.macos==='error'?1:0);
}else{
  if(d.fail===step){console.error('HTTP 403: API rate limit exceeded');process.exit(1);}
  const by=(id)=>d.records.find((r)=>String(r.run.databaseId)===id);
  if(step==='list')process.stdout.write(d.rawRuns!==undefined?d.rawRuns:JSON.stringify(d.records.map((r)=>r.run).slice(0,100)));
  else if(step==='download'){
    const r=by(a[2]);
    if(!r||r.manifest===undefined||a[a.indexOf('-n')+1]!=='t1-gates'){console.error('no valid artifacts found to download');process.exit(1);}
    fs.writeFileSync(p.join(a[a.indexOf('-D')+1],'t1-gates.json'),typeof r.manifest==='string'?r.manifest:JSON.stringify(r.manifest));
  }else{
    const r=by(/runs\\/(\\d+)/.exec(url)[1]);
    if(step==='info')process.stdout.write(JSON.stringify(r.info)+'\\n');
    else for(const j of a.includes('--paginate')?r.jobs:r.jobs.slice(0,30))process.stdout.write(JSON.stringify(j)+'\\n');
  }
}
`);
  if (process.platform === 'win32') {
    fs.writeFileSync(path.join(dir, 'gh.cmd'), `@"${process.execPath}" "%~dp0gh.js" %*\r\n`);
  } else {
    fs.writeFileSync(path.join(dir, 'gh'), `#!/bin/sh\nexec "${process.execPath}" "${dir}/gh.js" "$@"\n`, { mode: 0o755 });
  }
  return dir;
}

// Runs a reader with the stub first on PATH. `ciDir` is the scripts/ci copy to run; viaJust names the
// recipe to run in its repository instead.
function runReader(name, stub, { ciDir = CI_DIR, env = {}, viaJust } = {}) {
  const dir = stubGh(stub);
  try {
    const [cmd, args] = viaJust ? ['just', [viaJust]] : [process.execPath, [path.join(ciDir, name)]];
    const r = spawnSync(cmd, args, {
      cwd: path.resolve(ciDir, '..', '..'), encoding: 'utf8', env: cleanEnv({ PATH: `${dir}${path.delimiter}${process.env.PATH}`, ...env }),
    });
    const calls = path.join(dir, 'calls');
    return { code: r.status, out: r.stdout, err: r.stderr, last: r.stdout.trim().split('\n').pop(),
      calls: fs.existsSync(calls) ? fs.readFileSync(calls, 'utf8').trim().split('\n').map((l) => JSON.parse(l)) : [] };
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

// Repository files holding the real scripts/ci, for a test that needs its own HEAD.
function ciFiles() {
  const files = {};
  for (const e of fs.readdirSync(CI_DIR, { withFileTypes: true })) {
    if (e.isFile()) files[`scripts/ci/${e.name}`] = fs.readFileSync(path.join(CI_DIR, e.name), 'utf8');
  }
  return files;
}

module.exports = { clone, load, skipRun, fullRun, runReader, ciFiles };
