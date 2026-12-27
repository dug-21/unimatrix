'use strict';
// Facts for the source rules in t1-source.js, and the three questions asked of them: findSource (lookup),
// checkSource and checkShortened (readers). nan-033 ADR-002 #6308, ADR-003 #6277, ADR-004 #6278.
// "Rule not met" is a returned reason. "Cannot be checked" goes to gh.fail, which does not return.
// ctx: {gh, registry, sha: commit under test, asOfMs: moment of judging, selfId: the current run (lookup)
// or the shortened run (readers), needsProof}.
const path = require('path');
const lib = require('./gate-lib.js');
const { T1_MAIN, SHA_RE, parseCarry, manifestAgrees } = require('./t1-runs.js');
const rules = require('./t1-source.js');

const MAX_SHOWN = 20;
const ORIGIN_MAIN = `refs/remotes/origin/${T1_MAIN}`;
const NEGATIVE_PROOF_LIST = 'negative-proof-paths.txt';

const refuse = (reason, extra = {}) => ({ ok: false, reason, ...extra });
const newestFirst = (a, b) => String(b.createdAt).localeCompare(String(a.createdAt)) || b.databaseId - a.databaseId;

function hasCommit(gh, sha) {
  const r = gh.exec('git', ['cat-file', '-e', `${sha}^{commit}`]);
  if (r.error) return gh.fail('git', 'git cat-file failed');
  return r.status === 0;
}

// Fetches the commits that are not in the clone. `missing`: those the remote says it does not have. Any
// other failure is an error: it must never read as "does not exist".
function fetchCommits(shas, gh) {
  for (const sha of shas) {
    if (typeof sha !== 'string' || !SHA_RE.test(sha)) return gh.fail('git', 'malformed commit id');
  }
  const want = [...new Set(shas)].filter((sha) => !hasCommit(gh, sha));
  const missing = [];
  if (!want.length) return { missing };
  console.error(`fetching ${want.length} commit(s) not in the clone: ${want.join(' ')}`);
  // Never --depth: it would make the clone shallow. maintenance.auto: no detached process stays behind.
  const fetch = (list) => gh.exec('git', ['-c', 'maintenance.auto=false', 'fetch', '--no-tags', '--no-write-fetch-head', 'origin', ...list],
    { env: { ...process.env, LC_ALL: 'C', GIT_TERMINAL_PROMPT: '0' } });
  const ok = (r) => !r.error && r.status === 0;
  if (!ok(fetch(want))) {
    // One unknown commit fails the whole batch.
    for (const sha of want.filter((s) => !hasCommit(gh, s))) {
      const r = fetch([sha]);
      if (ok(r)) continue;
      const text = String(r.stderr || '');
      if (!r.error && new RegExp(`(^|\\s)not our ref ${sha}(\\s|$)`).test(text)) missing.push(sha);
      else return gh.fail('fetch', lib.oneLine(`cannot fetch ${sha}: ${r.error ? r.error.code : text.trim().split('\n')[0]}`));
    }
  }
  for (const sha of want) {
    if (!missing.includes(sha) && !hasCommit(gh, sha)) return gh.fail('fetch', `${sha} is not in the clone after its fetch`);
  }
  return { missing };
}

// Runs an internal script that prints NUL-ended records: `yes` and the paths, or `no` alone.
function nulAnswer(gh, check, script, args, yes, no) {
  const r = gh.exec('bash', [path.join(__dirname, script), ...args]);
  const [first, ...rest] = String(r.stdout || '').split('\0');
  // Without the final NUL the output was cut off.
  if (r.error || r.status !== 0 || rest.pop() !== '') return gh.fail(check, `${script} failed`);
  if (first === no && !rest.length) return [];
  if (first === yes && rest.length) return rest;
  return gh.fail(check, `unexpected ${script} output`);
}

// Code paths changed between two commits; [] if none.
const codePaths = (gh, from, to) => nulAnswer(gh, 'range', 't1-range.sh', [from, to], 'code=true', 'code=false');

// Paths of a list in scripts/ci that changed between two commits; [] if none.
const pathsTouched = (gh, listName, base, sha) => nulAnswer(gh, 'paths', 't1-paths.sh', [listName, base, sha], 'hit=true', 'hit=false');

// Facts already read for one ctx.
const facts = new WeakMap();
function known(ctx) {
  if (!facts.has(ctx)) facts.set(ctx, { rows: null, missing: new Set(), same: new Map() });
  return facts.get(ctx);
}

// Runs created from 7 days before the moment of judging until now, newest first.
function runList(ctx) {
  const k = known(ctx);
  if (!k.rows) {
    const rows = ctx.gh.runRows({ from: ctx.asOfMs - rules.MAX_AGE_MS, to: Date.now() });
    // A list without the run that is known to exist is not complete.
    if (!rows.some((r) => r.databaseId === ctx.selfId)) return ctx.gh.fail('list', `run ${ctx.selfId} is not in the run list`);
    k.rows = rows.sort(newestFirst);
  }
  return k.rows;
}

// Makes the commits readable, except those that isMissing then names.
function prepare(ctx, shas) {
  const { missing } = known(ctx);
  for (const sha of fetchCommits(shas.filter((s) => !missing.has(s)), ctx.gh).missing) missing.add(sha);
}
const isMissing = (ctx, sha) => known(ctx).missing.has(sha);

function sameCode(ctx, sha) {
  const { same } = known(ctx);
  if (!same.has(sha)) same.set(sha, codePaths(ctx.gh, sha, ctx.sha).length === 0);
  return same.get(sha);
}

// Q6: the first run on the same code that voids a source whose gates started at sinceMs, or null.
function disqualifyingRun(ctx, source, sinceMs) {
  const tree = ctx.gh.run('git', ['rev-parse', `${ctx.sha}^{tree}`]).trim();
  const open = runList(ctx).filter((r) => {
    if (r.databaseId === source.databaseId || r.databaseId === ctx.selfId) return false;
    if (r.status !== 'completed') return true;
    // A run whose latest attempt passed does not count (D-029). No attempt ends after the run's last
    // update, so an older run needs no further call; an unusable time keeps it.
    return r.conclusion !== 'success' && !(Date.parse(r.updatedAt) < sinceMs);
  });
  prepare(ctx, open.filter((r) => r.treeId !== tree).map((r) => r.headSha));
  for (const row of open) {
    const equal = row.treeId === tree;
    // Nobody can show that a commit that is gone had other code.
    const gone = !equal && isMissing(ctx, row.headSha);
    if (!equal && !gone && !sameCode(ctx, row.headSha)) continue;
    if (rules.disqualifies(ctx.gh.attempts(row.databaseId, row.attempt), ctx.registry, sinceMs)) return { id: row.databaseId, gone };
  }
  return null;
}

// Is this run a source for ctx.sha? {ok: true, source, jobs, manifest, start}, or {ok: false, reason} with
// stop: older candidates fail for the same reason; unreadable: its record could not be downloaded.
function judge(ctx, row) {
  const { gh, registry } = ctx;
  if (row.databaseId === ctx.selfId) return refuse('a run is not its own source');
  let reason = rules.originProblem(row) || rules.statusProblem(row);
  if (reason) return refuse(reason);

  // Q4. An equal tree id does not replace a readable commit (D-025).
  prepare(ctx, [row.headSha]);
  if (isMissing(ctx, row.headSha)) return refuse('source commit does not exist');
  if (!sameCode(ctx, row.headSha)) return refuse('code differs');

  const jobs = gh.jobs(row.databaseId);
  if (jobs.some((j) => j.run_attempt !== row.attempt)) return refuse('source was re-run while it was read');
  reason = rules.resultProblem(jobs, registry) || rules.ageProblem(jobs, registry, ctx.asOfMs);
  if (reason) return refuse(reason);
  const start = rules.earliestGateStart(jobs, registry);

  const bad = disqualifyingRun(ctx, row, start);
  if (bad) {
    return refuse(`run ${bad.id} failed on the same code${bad.gone ? ', its commit could not be read' : ''}`, { stop: true });
  }

  const found = gh.manifest(row.databaseId);
  if (found.error) return refuse(lib.oneLine(found.error), { unreadable: true });
  reason = rules.recordProblem(found.manifest, row, ctx.needsProof);
  if (reason) return refuse(reason);
  return { ok: true, reason: null, source: row, jobs, manifest: found.manifest, start };
}

// Lookup: the newest run that qualifies, {source, carry}, or {reason}. The caller adds decided_attempt.
function findSource(ctx) {
  const rows = runList(ctx).filter((r) => r.databaseId !== ctx.selfId);
  // One fetch for all candidates.
  prepare(ctx, rows.filter((r) => !rules.originProblem(r) && !rules.statusProblem(r)).map((r) => r.headSha));
  const rejected = [];
  let found = null;
  for (const row of rows) {
    let j = judge(ctx, row);
    if (j.ok && j.start > ctx.asOfMs) j = refuse('gate start is in the future');
    if (j.ok) {
      found = row;
      break;
    }
    rejected.push({ row, reason: j.reason });
    if (j.stop) break;
  }
  for (const { row, reason } of rejected.slice(0, MAX_SHOWN)) {
    console.error(lib.oneLine(`run ${row.databaseId} attempt ${row.attempt} sha=${row.headSha}: ${reason}`));
  }
  if (rejected.length > MAX_SHOWN) console.error(`... and ${rejected.length - MAX_SHOWN} more`);
  if (found) return { source: found, carry: { run_id: found.databaseId, attempt: found.attempt, sha: found.headSha } };
  return { reason: rejected.length ? `no source among ${rows.length} run(s); newest: ${rejected[0].reason}` : 'no earlier run in 7 days' };
}

// Readers: does the named run still qualify? {ok, reason, source, jobs, manifest}. source.attempt is the
// live attempt, which may be newer than the recorded one (D-029).
function checkSource(ctx, carry) {
  const row = runList(ctx).find((r) => r.databaseId === carry.run_id);
  if (!row) return refuse('the named source is not a t1.yml run of the 7 days before the shortened run');
  if (row.headSha !== carry.sha) return refuse('the named source has another commit');
  if (row.attempt < carry.attempt) return refuse(`the named source has no attempt ${carry.attempt}`);
  const j = judge(ctx, row);
  if (j.unreadable) return ctx.gh.fail('manifest', j.reason);
  return j.ok ? { ok: true, reason: null, source: row, jobs: j.jobs, manifest: j.manifest } : refuse(j.reason, { source: row });
}

// ADR-004: may the diff base that the shortened run recorded be used to ask whether it needs the full
// negative proof? null, or the reason why not.
function baseProblem(ctx, run, base) {
  const { gh, sha } = ctx;
  // The diff would be empty and read as "no proof needed".
  if (base === sha) return 'recorded base is the commit itself';
  if (fetchCommits([base, sha], gh).missing.length) return 'recorded base or commit does not exist';
  const r = gh.exec('git', ['merge-base', '--is-ancestor', base, sha]);
  if (r.error || ![0, 1].includes(r.status)) return gh.fail('git', 'git merge-base failed');
  if (r.status === 1) return 'recorded base is not an ancestor';
  if (run.event === 'push' && run.headBranch === T1_MAIN) return null;
  const hint = `run: git fetch origin ${T1_MAIN}`;
  const mb = gh.exec('git', ['merge-base', ORIGIN_MAIN, sha]);
  if (mb.error || mb.status !== 0) return gh.fail('git', `no merge-base; ${hint}`);
  const found = mb.stdout.trim();
  // The commit itself: it has reached the main branch since.
  if (found !== sha && found !== base) return `recorded base differs from the merge-base; ${hint}`;
  return null;
}

// Readers: is this shortened run proven by the source it names? run: a `gh run list` row plus {attempt:
// live attempt, jobs, manifest}. ctx: {gh, registry, sha: run.headSha, selfId: its id}.
function checkShortened(ctx, run) {
  const { gh, registry } = ctx;
  const m = run.manifest;
  const carry = parseCarry(m?.carry);
  if (!manifestAgrees(m, run, 'carried') || !carry) return refuse('job list and t1-gates.json disagree');
  if (m.run_attempt !== run.attempt || carry.decided_attempt !== run.attempt) return refuse('the source was chosen in another attempt');

  const reason = baseProblem(ctx, run, m.scope.base);
  if (reason) return refuse(reason);
  const needsProof = pathsTouched(gh, NEGATIVE_PROOF_LIST, m.scope.base, ctx.sha).length > 0;

  if (run.attempt > 1 && rules.earlierAttemptRanGates(gh.allJobs(run.databaseId), run.attempt, registry)) {
    return refuse('an earlier attempt of the run on HEAD started gates');
  }
  const asOfMs = rules.scopeStart(run.jobs, registry);
  if (asOfMs === null) return refuse('scope job has no start time');
  return checkSource({ ...ctx, asOfMs, needsProof }, carry);
}

module.exports = { fetchCommits, codePaths, pathsTouched, runList, findSource, checkSource, checkShortened };
