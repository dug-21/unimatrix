'use strict';
// Which T1 run counts as proof for another commit (nan-033 ADR-002 #6308). Pure rules: no process, file
// or clock access. The facts are collected by t1-source-io.js. The lookup and both readers use these.
// A rule returns null if it is met, else a fixed text that names it.
const { gateIds, jobId, runKind, classifyJobs, manifestAgrees } = require('./t1-runs.js');

const MAX_AGE_MS = 7 * 24 * 3600 * 1000;
const WORKFLOW = '.github/workflows/t1.yml';
// Results of a gate job that are no failure of the code.
const HARMLESS = new Set(['success', 'skipped', 'cancelled']);

const ms = (text) => (typeof text === 'string' ? Date.parse(text) : NaN);
const isSkipped = (job) => job.conclusion === 'skipped';
const finished = (attempt) => attempt.status === 'completed';

// Map from every gate id to its listed jobs; [] if none is listed.
function gateJobs(jobs, registry) {
  const groups = new Map(gateIds(registry).map((id) => [id, []]));
  for (const job of jobs || []) groups.get(jobId(job.name))?.push(job);
  return groups;
}

const cellCount = (registry, id) => registry.jobs.find((j) => j.id === id).cells.length;

// Q1: a run of t1.yml in this repository, from a push or a dispatch.
function originProblem(row) {
  if (row.path !== WORKFLOW) return 'not a t1.yml run';
  if (!row.repo || row.headRepo !== row.repo) return 'run is from another repository';
  if (row.event !== 'push' && row.event !== 'workflow_dispatch') return 'event is not push or workflow_dispatch';
  return null;
}

// Q2, the part that the run list answers.
function statusProblem(row) {
  if (row.status !== 'completed') return 'run is still running';
  if (row.conclusion !== 'success') return 'latest attempt did not succeed';
  return null;
}

// Q2, from the job list. A scope-skip and a shortened run end here: none of their gates ran.
function resultProblem(jobs, registry) {
  if (runKind(jobs, registry) !== 'full') return 'not a full run';
  if (classifyJobs(jobs, registry).blockers.length) return 'job list has blockers';
  return null;
}

// Earliest start of any gate job in ms, or null if one is missing or has no usable time. A partial
// re-run keeps the start of the jobs it did not repeat (D-020).
function earliestGateStart(jobs, registry) {
  const times = [];
  for (const list of gateJobs(jobs, registry).values()) {
    if (!list.length) return null;
    times.push(...list.map((j) => ms(j.started_at)));
  }
  return times.length && times.every(Number.isFinite) ? Math.min(...times) : null;
}

// The moment of a shortened run (ADR-003 #6277): the start of its scope job in ms, or null.
function scopeStart(jobs, registry) {
  const scope = registry.jobs.find((j) => j.mode === 'scope').id;
  const time = ms((jobs || []).find((j) => jobId(j.name) === scope)?.started_at);
  return Number.isFinite(time) ? time : null;
}

// Q5. A start after asOfMs is no problem here: a cited source may be re-run later (D-029). The lookup
// refuses it itself.
function ageProblem(jobs, registry, asOfMs) {
  const start = earliestGateStart(jobs, registry);
  if (start === null) return 'a gate job has no usable start time';
  // Negated, so that an unusable asOfMs is refused.
  if (!(asOfMs - start <= MAX_AGE_MS)) return 'older than 7 days';
  return null;
}

// Q3 and Q7. The record's run_attempt is not compared: a re-run of latency alone leaves it at 1 (D-038).
function recordProblem(manifest, row, needsProof) {
  if (!manifestAgrees(manifest, row, 'full')) return 't1-gates.json does not agree with the run';
  if (needsProof && manifest.full_proof !== true) return 'source has no full negative proof';
  return null;
}

// Did this attempt fail on the code? An unknown conclusion counts unless no gate ran (D-021, D-023, D-027).
function failed(attempt, registry) {
  const groups = [...gateJobs(attempt.jobs, registry).values()];
  if (finished(attempt) && attempt.conclusion === 'success') return false;
  if (!finished(attempt) || attempt.conclusion === 'cancelled') {
    // A gate job without a conclusion has not failed yet.
    return groups.flat().some((j) => j.conclusion && !HARMLESS.has(j.conclusion));
  }
  return !groups.every((list) => list.length && list.every(isSkipped));
}

// When the attempt's gates ended, in ms; NaN if unknown. The attempt's last update is never before its
// real end, so it stands in for anything the job list does not say.
function endOf(attempt, registry) {
  const ends = [];
  for (const [id, list] of gateJobs(attempt.jobs, registry)) {
    // A matrix that was never expanded is one skipped job.
    if (list.length && list.every(isSkipped)) continue;
    if (list.length < cellCount(registry, id)) return ms(attempt.updatedAt);
    ends.push(...list.filter((j) => !isSkipped(j)).map((j) => ms(j.completed_at)));
  }
  return ends.length && ends.every(Number.isFinite) ? Math.max(...ends) : ms(attempt.updatedAt);
}

// Q6: does one of these attempts of another run on the same code void a source whose first gate started
// at sinceMs? A failed attempt counts unless it is shown to have ended before (D-028).
function disqualifies(attempts, registry, sinceMs) {
  // NaN < x is false, so an unknown end counts.
  return attempts.some((a) => failed(a, registry) && !(finished(a) && endOf(a, registry) < sinceMs));
}

// ADR-003 #6277: did a gate of an attempt before `attempt` run? True if an attempt is not listed.
function earlierAttemptRanGates(allJobs, attempt, registry) {
  for (let n = 1; n < attempt; n++) {
    const jobs = allJobs.filter((j) => j.run_attempt === n);
    if (!jobs.length || ![...gateJobs(jobs, registry).values()].flat().every(isSkipped)) return true;
  }
  return false;
}

module.exports = {
  MAX_AGE_MS, WORKFLOW, originProblem, statusProblem, resultProblem, earliestGateStart, scopeStart, ageProblem,
  recordProblem, disqualifies, earlierAttemptRanGates,
};
