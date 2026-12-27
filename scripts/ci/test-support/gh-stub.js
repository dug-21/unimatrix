'use strict';
// Stub `gh` for the run readers, and run records to serve from it.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const assert = require('node:assert');
const { CI_DIR, REPO, T1_MAIN, cleanEnv, git, write, commit, repo, cleanup } = require('./git-fixture.js');

const FIXTURES = path.join(CI_DIR, 'test', 'fixtures');
const load = (name) => JSON.parse(fs.readFileSync(path.join(FIXTURES, name), 'utf8'));
const clone = (x) => JSON.parse(JSON.stringify(x));
const SCOPE_JOB = 't1 / scope';

// The scope-skip run, with only its SHA, run ID and base replaced. The originals come from the
// fixture, so a capture that contradicts itself stays contradictory.
function skipRun({ sha, id = 7001, base }) {
  const raw = load('scope-skip-run.json');
  const swaps = [[raw.run.headSha, sha], [String(raw.run.databaseId), String(id)], [raw.manifest.scope.base, base]];
  const text = swaps.reduce((t, [from, to]) => t.split(from).join(to), JSON.stringify(raw));
  const out = JSON.parse(text);
  out.manifest = { ...out.manifest, run_attempt: out.manifest.run_attempt ?? 1, carry: out.manifest.carry ?? null };
  return out;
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
      scope: { result: 'success', code: 'true', base: 'b'.repeat(40), reason: '1 code path(s)', guard: '' },
      cache: 'warm', cache_builds: { build: 'warm', 'build-arm64': 'warm' }, full_proof: false, gates: [],
      run_attempt: 1, carry: null },
  };
}

// Synthetic (#6288): a `carried` run as T1 records it. Jobs and gates are the scope-skip fixture's, with
// the scope job started at startedAt. `source` is the run it cites ({id, attempt, sha}). attempt > 1 gives
// earlier attempts the same jobs; tests change them through `attempts`. Replaced by a capture after P-2.
function carriedRun({ sha, id = 7002, base, source, attempt = 1, startedAt, ...run }) {
  const raw = load('scope-skip-run.json');
  const jobs = clone(raw.jobs).map((j) => (j.name === SCOPE_JOB ? { ...j, started_at: startedAt } : j));
  const live = { status: 'completed', conclusion: 'success', updatedAt: startedAt, jobs: clone(jobs) };
  const record = {
    synthetic: true,
    run: { databaseId: id, status: 'completed', conclusion: 'success', headSha: sha, event: 'push', headBranch: 'b',
      createdAt: startedAt, url: 'u', ...run },
    info: { run_attempt: attempt, run_started_at: startedAt },
    jobs,
    manifest: { version: 2, outcome: 'carried', sha, run_id: String(id), event: 'push', run_attempt: attempt,
      scope: { result: 'success', code: 'carried', base, reason: '1 code path(s)', guard: null },
      carry: { run_id: source.id, attempt: source.attempt, sha: source.sha, decided_attempt: attempt },
      cache: 'unknown', cache_builds: { build: 'unknown', 'build-arm64': 'unknown' }, full_proof: null,
      gates: raw.manifest.gates.map((g) => ({ ...g, result: 'skipped' })) },
  };
  if (attempt > 1) record.attempts = Array.from({ length: attempt }, () => clone(live));
  return record;
}

// Moves every time of a record by one offset, so that its scope job starts at ms. The run list and the
// attempts move with it. Lookup tests use times relative to now; the fixtures are dated.
function at(record, ms) {
  const r = clone(record);
  const scope = r.jobs.find((j) => j.name === SCOPE_JOB);
  if (!scope) throw new Error('at: record has no scope job');
  const delta = ms - Date.parse(scope.started_at);
  const sh = (t) => (t ? new Date(Date.parse(t) + delta).toISOString().replace(/\.000Z$/, 'Z') : t);
  const shiftJobs = (js) => js.forEach((j) => { j.started_at = sh(j.started_at); j.completed_at = sh(j.completed_at); });
  r.run.createdAt = sh(r.run.createdAt);
  if (r.run.updatedAt) r.run.updatedAt = sh(r.run.updatedAt);
  r.info.run_started_at = sh(r.info.run_started_at);
  shiftJobs(r.jobs);
  for (const x of r.attempts || []) {
    x.updatedAt = sh(x.updatedAt);
    shiftJobs(x.jobs);
  }
  return r;
}

// Ways to break one source rule and nothing else (Q1 to Q7 of the specification), for every caller of the
// rules. Synthetic. edit(w) changes w = {source: a full green record at HEAD's code, others: records of
// further runs, code: a commit with other code, gone: a commit nobody has, tree: HEAD's tree id, needsProof}. A caller whose HEAD
// cannot be made to need the proof through needsProof sets up that commit itself.
const GATE_JOB = 't1 / rust-test';
const HOURS = 3600 * 1000;
function brokenSources() {
  const rows = [];
  const add = (id, rule, name, reason, edit) => rows.push({ id, rule, name, reason, edit });
  const on = (w, name, change) => Object.assign(w.source.jobs.find((j) => j.name === name), change);
  const run = (change) => (w) => Object.assign(w.source.run, change);
  const record = (change) => (w) => Object.assign(w.source.manifest, change);
  // The record follows, so that only the origin rule can refuse.
  const event = (name) => (w) => { w.source.run.event = name; w.source.manifest.event = name; };
  const commit = (sha, equalTree = false) => (w) => {
    Object.assign(w.source.run, { headSha: w[sha], treeId: equalTree ? w.tree : null });
    w.source.manifest.sha = w[sha];
  };

  add('SQ-01', 'Q1', 'fork head repository', /another repository/, run({ headRepo: 'fork/r' }));
  add('SQ-01', 'Q1', 'other workflow', /not a t1.yml run/, run({ path: '.github/workflows/t1-pr.yml' }));
  for (const e of ['pull_request', 'schedule', 'pull_request_target']) add('SQ-01', 'Q1', `event ${e}`, /event is not/, event(e));

  add('SQ-02', 'Q2', 'run failed', /did not succeed/, run({ conclusion: 'failure' }));
  add('SQ-02', 'Q2', 'run cancelled', /did not succeed/, run({ conclusion: 'cancelled' }));
  add('SQ-02', 'Q2', 'run in progress', /still running/, run({ status: 'in_progress', conclusion: null }));
  add('SQ-02', 'Q2', 'only latency still running', /still running/, (w) => {
    run({ status: 'in_progress', conclusion: null })(w);
    on(w, 't1 / latency (os=ubuntu-latest, node=22)', { status: 'in_progress', conclusion: null, completed_at: null });
  });
  add('SQ-02', 'Q2', 'a gating cell failed', /not a full run/, (w) => on(w, 't1 / node-package (os=ubuntu-latest, node=24)', { conclusion: 'failure' }));
  add('SQ-02', 'Q2', 'a warn cell failed', /not a full run/, (w) => on(w, 't1 / deny', { conclusion: 'failure' }));
  add('SQ-02', 'Q2', 'a cell is missing', /not a full run/, (w) => {
    w.source.jobs = w.source.jobs.filter((j) => j.name !== 't1 / node-package (os=ubuntu-latest, node=24)');
  });
  add('SQ-02', 'Q2', 'a cell is listed twice', /not a full run/, (w) => w.source.jobs.push(clone(w.source.jobs.find((j) => j.name === GATE_JOB))));
  add('SQ-02', 'Q2', 'an unmapped job', /job list has blockers/, (w) => w.source.jobs.push({ ...clone(w.source.jobs[0]), name: 't1 / no-such-gate' }));
  add('SQ-02', 'Q2', 'a matrix is not expanded', /not a full run/, (w) => {
    const cell = w.source.jobs.find((j) => j.name.startsWith('t1 / node-package ('));
    w.source.jobs = w.source.jobs.filter((j) => !j.name.startsWith('t1 / node-package ('));
    w.source.jobs.push({ ...cell, name: 't1 / node-package (os=${{ matrix.os }}, node=${{ matrix.node }})', conclusion: 'skipped' });
  });
  add('SQ-02', 'Q2', 'no t1-verdict', /not a full run/, (w) => { w.source.jobs = w.source.jobs.filter((j) => j.name !== 't1 / t1-verdict'); });

  const noGates = (w) => { w.source.jobs = load('scope-skip-run.json').jobs.map((j) => ({ ...j, run_attempt: w.source.info.run_attempt })); };
  add('SQ-03', 'Q2', 'a scope-skip', /not a full run/, (w) => {
    noGates(w);
    Object.assign(w.source.manifest, { outcome: 'scope-skip', scope: { ...w.source.manifest.scope, code: 'false' } });
  });
  add('SQ-03', 'Q2', 'a shortened run', /not a full run/, (w) => {
    noGates(w);
    const { databaseId: id, headSha: sha } = w.source.run;
    w.source.manifest = carriedRun({ sha, id, base: 'b'.repeat(40), source: { id: 5, attempt: 1, sha }, startedAt: w.source.run.createdAt }).manifest;
  });

  add('SQ-04', 'Q4', 'a code path differs', /code differs/, commit('code'));
  add('SQ-04', 'Q4', 'the commit is gone', /does not exist/, commit('gone'));
  add('SQ-04', 'Q4', 'the commit is gone, with an equal tree id (D-025)', /does not exist/, commit('gone', true));

  add('SQ-05', 'Q3', 'record not downloadable', /cannot download/, (w) => { delete w.source.manifest; });
  const disagrees = /does not agree/;
  add('SQ-05', 'Q3', 'record is not JSON', disagrees, (w) => { w.source.manifest = 'not json'; });
  for (const [name, change] of [['version 1', { version: 1 }], ['another run_id', { run_id: '4' }], ['another sha', { sha: 'c'.repeat(40) }],
    ['outcome fail', { outcome: 'fail' }], ['outcome carried', { outcome: 'carried' }],
    ['a carry in a full record', { carry: { run_id: 5, attempt: 1, sha: 'c'.repeat(40), decided_attempt: 1 } }]]) {
    add('SQ-05', 'Q3', name, disagrees, record(change));
  }
  add('SQ-05', 'Q3', 'scope.code false', disagrees, (w) => { w.source.manifest.scope.code = 'false'; });

  // GitHub lists no run this way: a gate starts after its run was created. It isolates the age rule.
  add('SQ-06', 'Q5', 'a gate older than 7 days', /older than 7 days/, (w) => on(w, GATE_JOB, {
    started_at: new Date(Date.parse(w.source.run.createdAt) - 7 * 24 * HOURS).toISOString() }));
  add('SQ-06', 'Q5', 'a gate without started_at', /no usable start time/, (w) => on(w, GATE_JOB, { started_at: null }));

  for (const value of [false, null, undefined]) {
    add('SQ-07', 'Q7', `HEAD needs the proof, full_proof ${value}`, /no full negative proof/, (w) => {
      w.needsProof = true;
      w.source.manifest.full_proof = value;
    });
  }

  add('SQ-08', 'Q6', 'a newer run on the same code with a failed gate', /failed on the same code/, (w) => {
    const r = clone(w.source);
    Object.assign(r.run, { databaseId: 9001, conclusion: 'failure', updatedAt: undefined });
    Object.assign(r.jobs.find((j) => j.name === GATE_JOB), { conclusion: 'failure' });
    // Its gates run at the same time as the source's, so it is not shown to be older.
    w.others.push(r);
  });
  return rows;
}

// Cache, open PR and repository requests of the stub. The state between calls is state.json.
const CACHE_STUB = `const fs=require('fs'),p=require('path'),file=p.join(__dirname,'state.json');
module.exports=(d,a,url,hang)=>{
  const s=fs.existsSync(file)?JSON.parse(fs.readFileSync(file,'utf8')):{deleted:[],lists:{}};
  const save=()=>fs.writeFileSync(file,JSON.stringify(s));
  const die=(text)=>{console.error('gh: '+text);process.exit(1);};
  const q=new URL(url,'http://x/').searchParams,size=Number(q.get('per_page')||30);
  const print=(rows)=>{for(const r of rows)process.stdout.write(JSON.stringify(r)+'\\n');};
  const page=(rows)=>print(a.includes('--paginate')?rows:rows.slice(0,size));
  const id=/caches\\/(\\d+)$/.exec(url);
  const check=q.get('per_page')==='1';
  const what=id?'delete':/caches/.test(url)?'caches':check?'check':/pulls/.test(url)?'pulls':'repo';
  if(d.hang===what)return hang();
  if(d.failOn===what||(d.failOn==='relist'&&what==='caches'&&s.deleted.length))die('Server Error (HTTP 500)');
  if(d.raw[what]!==undefined)return process.stdout.write(d.raw[what]);
  if(what==='delete'){
    const n=Number(id[1]);
    if(a[a.indexOf('-X')+1]!=='DELETE')die('Not a DELETE (HTTP 500)');
    if(!d.sticky.includes(n)){s.deleted.push(n);save();}
    if(d.gone.includes(n))die('Not Found (HTTP 404)');
    return;
  }
  if(what==='repo')return print([d.repoInfo]);
  if(what==='check')return print(d.openPrs.slice(Number(q.get('page'))-1).slice(0,1));
  if(what==='pulls')return page(d.openPrs.slice(0,d.truncatePrs));
  const ref=q.get('ref'),seen=s.lists[ref]||0;
  s.lists[ref]=seen+1;save();
  page([...d.caches,...(d.appear&&seen?[d.appear]:[])].filter((c)=>!s.deleted.includes(c.id)&&(!ref||d.ignoreRef||c.ref===ref)));
};
`;

// The stub `gh` itself. Answers from data.json; every request is logged to `calls`.
const GH_STUB = `const fs=require('fs'),p=require('path'),a=process.argv.slice(2);
const d=JSON.parse(fs.readFileSync(p.join(__dirname,'data.json'),'utf8'));
fs.appendFileSync(p.join(__dirname,'calls'),JSON.stringify(a)+'\\n');
const die=(t)=>{console.error(t);process.exit(1);};
const hang=()=>{
  const c=require('child_process').spawn('bash',['-c','trap "" TERM; sleep 300'],{stdio:'ignore'});
  fs.appendFileSync(p.join(__dirname,'hang.pids'),c.pid+'\\n');
  setInterval(()=>{},1000);
};
const url=a[0]==='api'?a.find((x)=>x.startsWith('repos/')):'';
if(/\\/actions\\/caches|\\/pulls\\?|^repos\\/\\{owner\\}\\/\\{repo\\}$/.test(url))return require('./cache.js')(d,a,url,hang);
const att=/runs\\/(\\d+)\\/attempts\\/(\\d+)/.exec(url);
const step=a[0]==='auth'?'auth':a[0]==='run'?a[1]:att?'attempt':/\\/actions\\/workflows\\/t1\\.yml\\/runs\\?/.test(url)?'rows':/filter=all/.test(url)?'alljobs':/head_sha=/.test(url)?'macos':/\\/jobs\\?/.test(url)?'jobs':'info';
if(d.hang===step)return hang();
if(step==='auth')process.exit(d.auth);
if(step==='macos'){
  if(d.macos==='hang')setTimeout(()=>{},300000);
  else process.exit(d.macos==='error'?1:0);
}else{
  if(d.fail===step){console.error(d.failText||'HTTP 403: API rate limit exceeded');process.exit(1);}
  const by=(id)=>d.records.find((r)=>String(r.run.databaseId)===id);
  const need=(id)=>{const r=by(String(id));if(!r)die('unexpected request: '+a.join(' '));return r;};
  const rid=(u)=>{const m=/runs\\/(\\d+)/.exec(u);if(!m)die('unexpected request: '+a.join(' '));return m[1];};
  const cap=(xs)=>a.includes('--paginate')?xs:xs.slice(0,30);
  const emit=(xs)=>{for(const x of xs)process.stdout.write(JSON.stringify(x)+'\\n');};
  const lastEnd=(js)=>(js||[]).map((j)=>j.completed_at).filter(Boolean).sort().pop();
  const attempts=(r)=>r.attempts||[{status:r.run.status,conclusion:r.run.conclusion,updatedAt:r.run.updatedAt||lastEnd(r.jobs),jobs:r.jobs}];
  const rawRun=(r)=>{const run=r.run,info=r.info||{};return {id:run.databaseId,run_attempt:info.run_attempt||1,status:run.status,
    conclusion:run.conclusion,event:run.event,head_sha:run.headSha,head_branch:run.headBranch,created_at:run.createdAt,
    run_started_at:info.run_started_at,updated_at:run.updatedAt||lastEnd(r.jobs)||run.createdAt,path:run.path||'.github/workflows/t1.yml',
    html_url:run.url,repository:{full_name:run.repo||'o/r'},head_repository:{full_name:run.headRepo||'o/r'},head_commit:{tree_id:run.treeId}};};
  if(step==='rows'){
    const q=new URL(url,'http://x/').searchParams;
    const [from,to]=(q.get('created')||'').split('..');
    const lo=from?Date.parse(from):-Infinity,hi=to?Date.parse(to):Infinity,status=q.get('status');
    let rows=d.records.filter((r)=>{const t=Date.parse(r.run.createdAt);return t>=lo&&t<=hi&&(!status||r.run.status===status);})
      .sort((x,y)=>Date.parse(y.run.createdAt)-Date.parse(x.run.createdAt));
    const total=rows.length;
    rows=rows.flatMap((r)=>{const n=Number(r.run.databaseId);if((d.dropIds||[]).includes(n))return [];return (d.dupIds||[]).includes(n)?[r,r]:[r];});
    if(d.rawRows!==undefined)return process.stdout.write(d.rawRows);
    const size=Number(q.get('per_page')||30),page=Number(q.get('page')||1);
    return process.stdout.write(JSON.stringify({total_count:d.totalCount!==undefined?d.totalCount:total,
      workflow_runs:rows.slice((page-1)*size,page*size).map(rawRun)})+'\\n');
  }
  if(step==='attempt'){
    const x=attempts(need(att[1]))[Number(att[2])-1];
    if(!x)die('HTTP 404: Not Found');
    if(/\\/jobs/.test(url))return emit(cap(x.jobs));
    return process.stdout.write(JSON.stringify({run_attempt:Number(att[2]),status:x.status,conclusion:x.conclusion,updated_at:x.updatedAt})+'\\n');
  }
  if(step==='alljobs')return emit(cap(attempts(need(rid(url))).flatMap((x)=>x.jobs)));
  if(step==='list')process.stdout.write(d.rawRuns!==undefined?d.rawRuns:JSON.stringify(d.records.map((r)=>r.run).slice(0,100)));
  else if(step==='download'){
    const r=by(a[2]);
    if(!r||r.manifest===undefined||a[a.indexOf('-n')+1]!=='t1-gates'){console.error('no valid artifacts found to download');process.exit(1);}
    fs.writeFileSync(p.join(a[a.indexOf('-D')+1],'t1-gates.json'),typeof r.manifest==='string'?r.manifest:JSON.stringify(r.manifest));
  }else{
    if(step==='info'){
      if(!/runs\\/\\d+/.test(url))die('unexpected request: '+a.join(' '));
      process.stdout.write(JSON.stringify(need(rid(url)).info)+'\\n');
    }else emit(cap(need(rid(url)).jobs));
  }
}
`;

// Installs `gh` in a new directory and returns it. `records` are {run, info, jobs, manifest}; a manifest
// may be a string (served as is) or undefined (no such artifact). Lists print one object per line,
// like --jq. Without --paginate only 30 jobs are served. fail: a step name that errors, with failText.
// macos: 'none' (no run), 'error' or 'hang'.
// Cache clean-up: `caches`, `openPrs` and `repoInfo` are served as the rows --jq would print, one page
// unless --paginate. failOn: 'caches' | 'pulls' | 'check' | 'repo' | 'delete' answers HTTP 500, and
// 'relist' fails the cache lists after a delete. gone: ids whose DELETE is a 404. sticky: ids that
// survive it. appear: an entry that exists from the second unfiltered or same-ref list on.
// truncatePrs: rows in the PR list, not in the check request. ignoreRef: the ref filter has no effect.
// raw: {caches|pulls|repo: text} served as is.
// Run list (`workflows/t1.yml/runs`): raw API pages {total_count, workflow_runs}, rows filtered by the
// `created` range (both ends included) and `status`, newest first, paged by per_page and page. totalCount
// overrides total_count; dropIds leave rows out of the pages; dupIds serve rows twice; rawRows is the text
// served as is.
// Attempts: `record.attempts` (index 0 is attempt 1), else one attempt from run, info and jobs.
// hang: a step name; that request starts a grandchild that ignores TERM and never answers. Its pid goes to
// hang.pids in the stub directory, which runReader returns as `pids`.
// Every request the stub does not know ends it with exit 1, `unexpected request`.
function stubGh({ records = [], auth = 0, fail = '', macos = 'none', rawRuns, repoInfo, ...cache }) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gh-stub-'));
  fs.writeFileSync(path.join(dir, 'data.json'), JSON.stringify({
    records, auth, fail, macos, rawRuns, caches: [], openPrs: [], failOn: '', gone: [], sticky: [], raw: {}, ...cache,
    repoInfo: { full_name: 'o/r', default_branch: T1_MAIN, ...repoInfo },
  }));
  fs.writeFileSync(path.join(dir, 'cache.js'), CACHE_STUB);
  fs.writeFileSync(path.join(dir, 'gh.js'), GH_STUB);
  if (process.platform === 'win32') {
    fs.writeFileSync(path.join(dir, 'gh.cmd'), `@"${process.execPath}" "%~dp0gh.js" %*\r\n`);
  } else {
    fs.writeFileSync(path.join(dir, 'gh'), `#!/bin/sh\nexec "${process.execPath}" "${dir}/gh.js" "$@"\n`, { mode: 0o755 });
  }
  return dir;
}

// Runs a reader with the stub first on PATH. `ciDir` is the scripts/ci copy to run; viaJust names the
// recipe to run in its repository instead; `args` follow either.
// lateReader: stdout is a pipe that nobody reads for the first two seconds.
// pids: the grandchildren a hang left behind (read before the stub directory is removed).
function runReader(name, stub, { ciDir = CI_DIR, env = {}, viaJust, args: extra = [], lateReader = false } = {}) {
  const dir = stubGh(stub);
  try {
    const command = viaJust ? ['just', viaJust, ...extra] : [process.execPath, path.join(ciDir, name), ...extra];
    const [cmd, ...args] = lateReader ? ['bash', '-c', 'set -o pipefail; "$@" | (sleep 2; cat)', '_', ...command] : command;
    const r = spawnSync(cmd, args, {
      cwd: path.resolve(ciDir, '..', '..'), encoding: 'utf8', env: cleanEnv({ PATH: `${dir}${path.delimiter}${process.env.PATH}`, ...env }),
    });
    const calls = path.join(dir, 'calls');
    const hung = path.join(dir, 'hang.pids');
    return { code: r.status, out: r.stdout, err: r.stderr, last: r.stdout.trim().split('\n').pop(),
      calls: fs.existsSync(calls) ? fs.readFileSync(calls, 'utf8').trim().split('\n').map((l) => JSON.parse(l)) : [],
      pids: fs.existsSync(hung) ? fs.readFileSync(hung, 'utf8').trim().split('\n').map(Number) : [] };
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

// A full green run of which only the report-only `latency` was run again (D-038): the live attempt is 2, the
// gates keep their times, and the record still says attempt 1.
function latencyRerun(record) {
  const r = clone(record);
  const later = (t) => new Date(Date.parse(t) + HOURS / 2).toISOString();
  const jobs = clone(r.jobs).map((j) => ({ ...j, run_attempt: 2,
    ...(j.name.startsWith('t1 / latency') ? { started_at: later(j.started_at), completed_at: later(j.completed_at) } : {}) }));
  const end = (js) => js.map((j) => j.completed_at).sort().pop();
  r.attempts = [r.jobs, jobs].map((js) => ({ status: 'completed', conclusion: 'success', updatedAt: end(js), jobs: js }));
  r.info.run_attempt = 2;
  r.jobs = jobs;
  r.run.updatedAt = end(jobs);
  return r;
}

// `just t1-carry` in a clone that holds the real scripts/ci and justfile, with a bare file:// remote.
// base: the commit HEAD's branch started from; source: code changed after it; head: a document after that. The run that asks is
// SELF, on the commit under test.
const SELF = 900;
const RECIPE = '[linux]\nt1-carry:\n    bash scripts/ci/t1-carry.sh\n';
function carryRepo() {
  const justfile = fs.readFileSync(path.join(REPO, 'justfile'), 'utf8');
  const files = { ...ciFiles(), 'crates/a.rs': 'a\n', 'crates/b.rs': 'b\n',
    justfile: justfile.includes('\nt1-carry:') ? justfile : `${justfile}\n${RECIPE}` };
  const work = repo({ prefix: 'carry-' });
  const w = { work, remote: `${work}.git`, local: `${work}.clone`, tmp: `${work}.out` };
  // Before the first commit with files: a detached repack would race the clone and the cleanup.
  git(work, 'config', 'maintenance.auto', 'false');
  for (const [f, text] of Object.entries(files)) write(work, f, text);
  commit(work, 'base');
  git(work, 'clone', '-q', '--bare', work, w.remote);
  git(work, 'clone', '-q', `file://${w.remote}`, w.local);
  for (const d of [w.remote, w.local]) git(d, 'config', 'maintenance.auto', 'false');
  fs.mkdirSync(w.tmp);
  const file = (name) => path.join(w.tmp, name);
  const read = (name) => (fs.existsSync(file(name)) ? fs.readFileSync(file(name), 'utf8') : '');

  // A commit on `from` with changed files ({path: text}) or an edit(dir). Returns its SHA.
  w.step = (from, change, msg = 'c') => {
    git(w.local, 'checkout', '-q', '-f', '--detach', from);
    if (typeof change === 'function') change(w.local);
    else for (const [f, text] of Object.entries(change)) write(w.local, f, text);
    commit(w.local, msg);
    return git(w.local, 'rev-parse', 'HEAD');
  };
  w.doc = (from, text = 'x\n') => w.step(from, { 'docs/research/a.txt': text });
  w.base = git(work, 'rev-parse', 'HEAD');
  w.source = w.step(w.base, { 'crates/a.rs': 'b\n' });
  w.head = w.doc(w.source);
  w.close = () => [work, w.remote, w.local, w.tmp].forEach(cleanup);

  // A full green run whose scope job started `ago` ms before now; by default of `source`, with id 5.
  w.run = (o = {}, ago = 2 * HOURS) => at(fullRun({ sha: w.source, id: 5, createdAt: '2026-12-26T15:05:10Z', ...o }), Date.now() - ago);
  w.self = (sha, o = {}) => ({ run: { databaseId: SELF, status: 'in_progress', conclusion: null, headSha: sha, event: 'push',
    headBranch: 'feature', createdAt: new Date(Date.now() - 60000).toISOString(), url: 'u', ...o }, info: { run_attempt: 1 }, jobs: [] });

  // self: the record of the asking run, or null. files: replacements in the work tree only. path: put in
  // front of PATH, behind the stub.
  w.carry = ({ records = [w.run()], head = w.head, base = w.base, ref = 'refs/heads/feature', self, env = {}, stub = {}, files = {}, path: front }) => {
    git(w.local, 'checkout', '-q', '-f', '--detach', head);
    for (const [f, text] of Object.entries(files)) write(w.local, `scripts/ci/${f}`, text);
    for (const f of ['output', 'summary']) fs.writeFileSync(file(f), '');
    const { PATH } = process.env;
    const me = self === undefined ? w.self(head) : self;
    try {
      if (front) process.env.PATH = `${front}${path.delimiter}${PATH}`;
      const started = Date.now();
      const r = runReader('', { records: me ? [...records, me] : records, ...stub }, { ciDir: path.join(w.local, 'scripts/ci'), viaJust: 't1-carry',
        env: { T1_EVENT: 'push', T1_REF: ref, T1_BASE: base, GITHUB_SHA: head, GITHUB_RUN_ID: String(SELF),
          GITHUB_RUN_ATTEMPT: String(me ? me.info.run_attempt : 1), GITHUB_OUTPUT: file('output'), GITHUB_STEP_SUMMARY: file('summary'), ...env } });
      return { ...r, ms: Date.now() - started, log: r.out + r.err, output: read('output'), summary: read('summary') };
    } finally {
      process.env.PATH = PATH;
    }
  };
  const oneMarker = (r) => assert.strictEqual(r.out.split('\n').filter((l) => l.startsWith('T1-GATE')).length, 1, r.log);
  // The run is shortened and names this source.
  w.hit = (o = {}, carry = {}) => {
    const r = w.carry(o);
    const want = JSON.stringify({ run_id: 5, attempt: 1, sha: w.source, decided_attempt: 1, ...carry });
    assert.strictEqual(r.code, 0, r.log);
    assert.strictEqual(r.output, `carry=${want}\n`, r.log);
    assert.strictEqual(r.last, `T1-GATE t1-carry PASS carried=true ${want}`);
    oneMarker(r);
    return r;
  };
  // The run is full, for this reason and no other, given in the marker, the log and the summary.
  w.full = (o, reason) => {
    const r = w.carry(o);
    assert.strictEqual(r.code, 0, r.log);
    assert.strictEqual(r.output, '', r.log);
    const [, text] = /^T1-GATE t1-carry PASS carried=false reason=(.+)$/.exec(r.last) || assert.fail(r.log);
    assert.match(text, reason, r.log);
    assert.ok(r.out.includes(`t1-carry: full run: ${text}\n`), r.log);
    if (!('GITHUB_STEP_SUMMARY' in (o.env || {}))) {
      assert.strictEqual(r.summary, `No earlier run stands in for this one: \`${text.replace(/[`|]/g, '?')}\`\n`);
    }
    oneMarker(r);
    return r;
  };
  return w;
}

module.exports = {
  clone, load, skipRun, fullRun, carriedRun, at, latencyRerun, brokenSources, stubGh, runReader, ciFiles, SELF, carryRepo,
};
