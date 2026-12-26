'use strict';
// GitHub Actions cache clean-up (nan-032 D-035, ADR-004 #6233).
// Usage: node scripts/ci/ci-cache.js usage | purge [apply] | pr-close
// Exit 0 done, 1 an entry to delete is left, 2 bad input or failed request. Every list a deletion
// depends on is read completely before the first delete.
const lib = require('./gate-lib.js');
const { reader, spawn } = require('./t1-gh.js');
const { T1_MAIN } = require('./t1-runs.js');

const API = 'repos/{owner}/{repo}'; // placeholders of gh
const REPO_RE = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;
const CACHE_JQ = 'if (.actions_caches|type)=="array" then .actions_caches[] | {id, ref, key, size_in_bytes} else error("not a list") end';
const PR_JQ = 'if type=="array" then .[] | {number, head_ref: .head.ref, head_repo: .head.repo.full_name} else error("not a list") end';

const isText = (x) => typeof x === 'string' && x !== '';
const sameRepo = (a, b) => isText(a) && isText(b) && a.toLowerCase() === b.toLowerCase();
const branchRef = (name) => `refs/heads/${name}`;
const mergeRef = (n) => `refs/pull/${n}/merge`;
const bytesOf = (caches) => caches.reduce((sum, c) => sum + c.size_in_bytes, 0);

// Pure: the exact refs whose caches a closed PR leaves behind. None if the PR is open again.
function planPrClose({ number, headRef, headRepo, repo, openPrs, main }) {
  if (openPrs.some((p) => p.number === number)) {
    return { refs: [], notes: [`PR ${number} is open again; nothing deleted`] };
  }
  const refs = [mergeRef(number)];
  const sharing = openPrs.find((p) => p.head_ref === headRef && sameRepo(p.head_repo, repo));
  if (!sameRepo(headRepo, repo)) return { refs, notes: ['head repository is another one; branch ref kept'] };
  if (headRef === main) return { refs, notes: [`head branch is ${main}; branch ref kept`] };
  if (sharing) return { refs, notes: [`branch is also the head of open PR ${sharing.number}; branch ref kept`] };
  return { refs: [...refs, branchRef(headRef)], notes: [] };
}

// Pure: keep only entries of the main branch and of open PRs. A fork's branch name protects nothing.
function planPurge({ caches, openPrs, repo, main }) {
  const kept = new Set([branchRef(main)]);
  for (const p of openPrs) {
    kept.add(mergeRef(p.number));
    if (sameRepo(p.head_repo, repo)) kept.add(branchRef(p.head_ref));
  }
  return { keep: caches.filter((c) => kept.has(c.ref)), drop: caches.filter((c) => !kept.has(c.ref)) };
}

// Rows printed by --jq, one JSON object per line. Any row that is not `valid` ends the gate.
function ghLines(gate, path, jq, valid) {
  const text = reader(gate).run('gh', ['api', '--paginate', path, '--jq', jq]);
  let rows;
  try {
    rows = text.split('\n').filter((l) => l.trim()).map((l) => JSON.parse(l));
  } catch (_) {
    return lib.error(gate, 'json', 'unparsable gh api output');
  }
  if (!rows.every((r) => r && typeof r === 'object' && valid(r))) lib.error(gate, 'json', 'malformed row in gh api output');
  return rows;
}

const validCache = (c) => Number.isInteger(c.id) && isText(c.ref) && typeof c.key === 'string'
  && Number.isFinite(c.size_in_bytes) && c.size_in_bytes >= 0;
const validPr = (p) => Number.isInteger(p.number) && isText(p.head_ref) && (p.head_repo === null || isText(p.head_repo));
const validRepo = (r) => isText(r.full_name) && isText(r.default_branch);

function listCaches(gate, ref) {
  const filter = ref ? `&ref=${encodeURIComponent(ref)}` : '';
  const rows = ghLines(gate, `${API}/actions/caches?per_page=100${filter}`, CACHE_JQ, validCache);
  return ref ? rows.filter((c) => c.ref === ref) : rows; // the API filter alone is not trusted
}

// Every open PR or exit 2: a PR missing from the list would lose its protection.
function listOpenPrs(gate) {
  const pulls = `${API}/pulls?state=open`;
  const rows = ghLines(gate, `${pulls}&per_page=100`, PR_JQ, validPr);
  const extra = ghLines(gate, `${pulls}&per_page=1&page=${rows.length + 1}`, PR_JQ, validPr);
  if (extra.length) lib.error(gate, 'pulls', 'list of open PRs is incomplete');
  return rows;
}

// Deletes by id and returns what it deleted. HTTP 404: the entry is already gone.
function deleteCaches(gate, caches) {
  const deleted = [];
  for (const c of caches) {
    const r = spawn('gh', ['api', '-X', 'DELETE', `${API}/actions/caches/${c.id}`]);
    if (!r.error && r.status === 0) {
      deleted.push(c);
    } else if (!r.error && /\bHTTP 404\b/.test(r.stderr)) {
      console.log(`gone id=${c.id}`);
    } else {
      const why = String(r.stderr || r.error || '').trim().split('\n')[0];
      lib.error(gate, 'delete', lib.oneLine(`id=${c.id} failed after ${deleted.length} deleted: ${why}`));
    }
  }
  return deleted;
}

function show(label, caches) {
  for (const c of caches) {
    console.log(`${label} id=${c.id} ref=${lib.oneLine(c.ref)} bytes=${c.size_in_bytes} key=${lib.oneLine(c.key)}`);
  }
}

function failIfLeft(gate, left) {
  show('left', left);
  if (left.length) lib.fail(gate, 'left', `${left.length} entries to delete`);
}

function usage() {
  const gate = 'ci-cache-usage';
  const caches = listCaches(gate);
  const refs = [...new Set(caches.map((c) => c.ref))].map((ref) => {
    const own = caches.filter((c) => c.ref === ref);
    return { ref, entries: own.length, bytes: bytesOf(own) };
  });
  refs.sort((a, b) => b.bytes - a.bytes);
  for (const r of refs) console.log(`${lib.oneLine(r.ref)} entries=${r.entries} bytes=${r.bytes}`);
  const total = `entries=${caches.length} bytes=${bytesOf(caches)}`;
  console.log(`caches ${total}`);
  lib.pass(gate, total);
}

function purge(apply) {
  const gate = 'ci-cache-purge';
  const info = ghLines(gate, API, '{full_name, default_branch}', validRepo);
  if (info.length !== 1) lib.error(gate, 'json', 'repository is not one object');
  const [{ full_name: repo, default_branch: branch }] = info;
  if (branch !== T1_MAIN) lib.error(gate, 'default-branch', lib.oneLine(`default branch is ${branch}, not ${T1_MAIN}`));

  const caches = listCaches(gate); // before the PRs: a PR opened in between still protects its entries
  const openPrs = listOpenPrs(gate);
  for (const p of openPrs) console.log(`open PR ${p.number} ${lib.oneLine(p.head_repo || 'none')} ${lib.oneLine(p.head_ref)}`);
  if (!openPrs.length) console.log('open PRs none');

  const plan = (list) => planPurge({ caches: list, openPrs, repo, main: T1_MAIN });
  const { keep, drop } = plan(caches);
  show('keep', keep);
  show('delete', drop);
  console.log(`keep entries=${keep.length} bytes=${bytesOf(keep)}`);
  console.log(`delete entries=${drop.length} bytes=${bytesOf(drop)}`);
  if (!apply) lib.pass(gate, `listed keep=${keep.length} delete=${drop.length}; nothing deleted`);

  const deleted = deleteCaches(gate, drop);
  failIfLeft(gate, plan(listCaches(gate)).drop);
  lib.pass(gate, `deleted=${deleted.length} bytes=${bytesOf(deleted)} kept=${keep.length}`);
}

function prClose() {
  const gate = 'ci-cache-pr-close';
  const { PR_NUMBER = '', PR_HEAD_REF: headRef, PR_HEAD_REPO: headRepo = '', GITHUB_REPOSITORY: repo = '' } = process.env;
  if (!/^[1-9]\d{0,9}$/.test(PR_NUMBER)) lib.error(gate, 'input', 'PR_NUMBER is not a PR number');
  if (!headRef) lib.error(gate, 'input', 'PR_HEAD_REF is empty');
  if (!REPO_RE.test(repo)) lib.error(gate, 'input', 'GITHUB_REPOSITORY is not owner/name');

  const number = Number(PR_NUMBER);
  const { refs, notes } = planPrClose({ number, headRef, headRepo, repo, openPrs: listOpenPrs(gate), main: T1_MAIN });
  notes.forEach((n) => console.log(n));
  const find = () => refs.flatMap((ref) => listCaches(gate, ref));
  const found = find();
  show('delete', found);
  const deleted = deleteCaches(gate, found);
  failIfLeft(gate, find());
  lib.pass(gate, `pr=${number} deleted=${deleted.length} bytes=${bytesOf(deleted)}`);
}

function main([command, mode = '', ...rest]) {
  if (!rest.length) {
    if (command === 'usage' && !mode) return usage();
    if (command === 'purge' && ['', 'apply'].includes(mode)) return purge(mode === 'apply');
    if (command === 'pr-close' && !mode) return prClose();
  }
  const gate = ['usage', 'purge', 'pr-close'].includes(command) ? `ci-cache-${command}` : 'ci-cache';
  return lib.error(gate, 'usage', 'ci-cache.js usage | purge [apply] | pr-close');
}

if (require.main === module) {
  // Node writes to a pipe without blocking. If the reader falls behind, the rest is queued, and the
  // process.exit in gate-lib drops it: list and marker cut off, exit code still 0.
  process.stdout._handle?.setBlocking?.(true);
  main(process.argv.slice(2));
}
module.exports = { planPrClose, planPurge };
