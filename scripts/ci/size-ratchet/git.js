'use strict';
// Git helpers for the size ratchet. Every failure throws; the CLI maps throws to ERROR (exit 2).
const { spawnSync } = require('child_process');

const RS_SPEC = ':(glob)crates/**/*.rs';

function git(cwd, args, { allowFail = false } = {}) {
  const r = spawnSync('git', args, { cwd, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
  if (r.error) throw new Error(`git ${args[0]} failed: ${r.error.message}`);
  if (r.status !== 0) {
    if (allowFail) return null;
    throw new Error(`git ${args[0]} failed: ${(r.stderr || '').trim().split('\n')[0]}`);
  }
  return r.stdout;
}

const toplevel = (cwd) => git(cwd, ['rev-parse', '--show-toplevel']).trim();

const lsFiles = (cwd) => git(cwd, ['ls-files', '-z', '--', RS_SPEC]).split('\0').filter(Boolean).sort();

// File content at rev, or null when the path does not exist there.
function showAt(cwd, rev, file) {
  return git(cwd, ['show', `${rev}:${file}`], { allowFail: true });
}

function verifyCommit(cwd, rev) {
  const out = git(cwd, ['rev-parse', '--verify', '--quiet', `${rev}^{commit}`], { allowFail: true });
  if (!out) throw new Error(`base ${rev} is not a commit`);
  return out.trim();
}

function mergeBase(cwd, a, b) {
  const out = git(cwd, ['merge-base', a, b], { allowFail: true });
  if (!out) throw new Error(`no merge-base between ${a} and ${b}`);
  return out.trim();
}

const isShallow = (cwd) => git(cwd, ['rev-parse', '--is-shallow-repository']).trim() === 'true';

function fetchMain(cwd) {
  const r = spawnSync('git', ['fetch', '--quiet', 'origin', 'main'], { cwd, encoding: 'utf8', timeout: 120000 });
  if (r.error || r.status !== 0) throw new Error('fetch failed: network/git auth required at Gate 3b');
}

const commitDate = (cwd, rev) => git(cwd, ['show', '-s', '--format=%cI', rev]).trim();

// Rows of `git diff --name-status -M <base> <head>` over crates/**/*.rs:
// {status: 'A'|'M'|'D'|'R'|..., path, old}
function nameStatusM(cwd, base, head) {
  const parts = git(cwd, ['diff', '--name-status', '-z', '-M', base, head, '--', RS_SPEC]).split('\0');
  const rows = [];
  for (let i = 0; i < parts.length && parts[i];) {
    const st = parts[i][0];
    if (st === 'R' || st === 'C') {
      rows.push({ status: st, old: parts[i + 1], path: parts[i + 2] });
      i += 3;
    } else {
      rows.push({ status: st, old: null, path: parts[i + 1] });
      i += 2;
    }
  }
  return rows;
}

module.exports = { git, toplevel, lsFiles, showAt, verifyCommit, mergeBase, isShallow, fetchMain, commitDate, nameStatusM };
