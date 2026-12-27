'use strict';
// Shared git fixtures for scripts/ci selftests. Outside test/ because `node --test <dir>` runs
// every .js file below that directory.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { T1_MAIN } = require('../t1-runs.js');

const CI_DIR = path.join(__dirname, '..');
const REPO = path.resolve(CI_DIR, '..', '..');
const ORIGIN_MAIN = `refs/remotes/origin/${T1_MAIN}`;

const GIT_ENV = {
  GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t',
  GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null',
};
const SCRUB = ['CI', 'GITHUB_ACTIONS', 'GITHUB_OUTPUT', 'GITHUB_STEP_SUMMARY', 'GITHUB_ENV', 'GITHUB_JOB', 'NODE_TEST_CONTEXT'];

// Child environment without anything a real CI job sets (T1_*, NP_* and the names above).
function cleanEnv(extra = {}) {
  const env = { ...process.env };
  for (const k of Object.keys(env)) {
    if (SCRUB.includes(k) || k.startsWith('T1_') || k.startsWith('NP_')) delete env[k];
  }
  return { ...env, ...GIT_ENV, ...extra };
}

function git(dir, ...args) {
  const r = spawnSync('git', args, { cwd: dir, encoding: 'utf8', env: cleanEnv() });
  if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`);
  return r.stdout.trim();
}

function write(dir, rel, body) {
  const p = path.join(dir, rel);
  fs.mkdirSync(path.dirname(p), { recursive: true });
  fs.writeFileSync(p, body);
}

function commit(dir, msg = 'c') {
  git(dir, 'add', '-A');
  git(dir, 'commit', '-q', '--allow-empty', '-m', msg);
}

// Main has `files` ({path: text}); HEAD is a feature branch. origin/<main> is a ref to the main
// commit (no remote needed). `main` overrides the branch name, for a script copy with another name.
function repo({ files = {}, withOrigin = true, main = T1_MAIN, prefix = 'ci-fixture-' } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  git(dir, 'init', '-q', '-b', main);
  // Before the first commit: a detached repack would race a clone or the cleanup (#6313).
  git(dir, 'config', 'gc.auto', '0');
  git(dir, 'config', 'maintenance.auto', 'false');
  for (const [f, text] of Object.entries(files)) write(dir, f, text);
  commit(dir, 'base');
  if (withOrigin) git(dir, 'update-ref', `refs/remotes/origin/${main}`, 'HEAD');
  git(dir, 'checkout', '-q', '-b', 'feature');
  return dir;
}

// Scripts that delete files may only run in a repository outside this one.
function assertDisposable(dir) {
  const top = fs.realpathSync(git(dir, 'rev-parse', '--show-toplevel'));
  const rel = path.relative(fs.realpathSync(REPO), top);
  if (!rel || !(rel.startsWith('..') || path.isAbsolute(rel))) throw new Error(`refusing to run inside ${REPO}`);
}

function cleanup(dir) { fs.rmSync(dir, { recursive: true, force: true }); }

module.exports = { CI_DIR, REPO, ORIGIN_MAIN, T1_MAIN, cleanEnv, git, write, commit, repo, assertDisposable, cleanup };
