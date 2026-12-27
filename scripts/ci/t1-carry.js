'use strict';
// The lookup behind t1-carry.sh (nan-033 ADR-001 #6303), which gives it a time limit and publishes its
// answer. stdout is that answer and nothing else: one line of JSON {run_id, attempt, sha, decided_attempt}
// with exit 0, or one line with the reason for a full run and exit 1. The log goes to stderr.
const fs = require('fs');
const lib = require('./gate-lib.js');
const { T1_MAIN } = require('./t1-runs.js');
const { reader } = require('./t1-gh.js');
const { earlierAttemptRanGates } = require('./t1-source.js');
const { pathsTouched, runList, findSource } = require('./t1-source-io.js');

const CALL_LIMIT_MS = 30000;
const MAX_PATHS = 20;

// gate-lib helpers may log to stdout.
console.log = console.error;

// A check that cannot be made ends the lookup: a full run, never an answer.
const unanswered = (check, detail) => { throw new Error(`${check}: ${detail}`); };

function finish(code, text) {
  fs.writeSync(1, `${text}\n`);
  process.exit(code);
}

function intEnv(name) {
  const text = process.env[name] || '';
  const n = Number(text);
  return /^[1-9][0-9]*$/.test(text) && Number.isSafeInteger(n) ? n : unanswered('env', `${name} is not a run number`);
}

// ADR-005 #6309, D-033: information only. The run list is already read.
function warnColdCaches(ctx, base) {
  const before = runList(ctx).find((r) => r.headSha === base);
  if (!before || (before.status === 'completed' && before.conclusion === 'success')) return;
  const text = `Caches of ${T1_MAIN} may be cold: run ${before.databaseId} on the previous push did not succeed. Fix: dispatch T1 on ${T1_MAIN}.`;
  console.error(text);
  lib.appendSummary([text]);
}

// {carry} or {reason}.
function lookup() {
  const gh = reader('t1-carry', { timeoutMs: CALL_LIMIT_MS, onError: unanswered });
  const sha = gh.run('git', ['rev-parse', 'HEAD']).trim();
  const base = process.env.T1_BASE;
  const selfId = intEnv('GITHUB_RUN_ID');
  const attempt = intEnv('GITHUB_RUN_ATTEMPT');
  const onMain = process.env.T1_REF === `refs/heads/${T1_MAIN}`;
  const registry = gh.registry();

  // ADR-003 #6277: a run that once started gates stays full.
  if (attempt > 1 && earlierAttemptRanGates(gh.allJobs(selfId), attempt, registry)) {
    return { reason: 'an earlier attempt of this run started gates' };
  }
  // ADR-005 #6309: branches restore the caches of main, so main has to save them again.
  if (onMain) {
    const keys = pathsTouched(gh, 'rust-cache-paths.txt', base, sha);
    if (keys.length) {
      for (const file of keys.slice(0, MAX_PATHS)) console.error(`cache-key input: ${lib.escName(file)}`);
      if (keys.length > MAX_PATHS) console.error(`... and ${keys.length - MAX_PATHS} more`);
      return { reason: `${keys.length} cache-key input(s) changed` };
    }
  }
  const needsProof = pathsTouched(gh, 'negative-proof-paths.txt', base, sha).length > 0;

  const ctx = { gh, registry, sha, asOfMs: Date.now(), selfId, needsProof };
  const found = findSource(ctx);
  if (!found.source) return { reason: found.reason };
  if (onMain) warnColdCaches(ctx, base);
  return { carry: { ...found.carry, decided_attempt: attempt } };
}

let result;
try {
  result = lookup();
} catch (e) {
  result = { reason: `lookup error: ${e.message}` };
}
if (result.carry) finish(0, JSON.stringify(result.carry));
else finish(1, lib.oneLine(result.reason));
