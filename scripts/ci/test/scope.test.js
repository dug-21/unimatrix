'use strict';
// Selftests for the scripts that share change-base.sh, run against git repos built in tmp.
// NP-S1..NP-S11: negative-proof-scope.sh (nan-025 ADR-011 #6021).
// SC-*: t1-scope.sh and change-base.sh (nan-031 ADR-002 #6101).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const {
  CI_DIR: CI, REPO, ORIGIN_MAIN, T1_MAIN, cleanEnv, git, write, commit, repo, cleanup,
} = require('../test-support/git-fixture.js');
const ESC_NAMES = require('../test-support/esc-names.js');

const SCRIPT = path.join(CI, 'negative-proof-scope.sh');
const PATHS = path.join(CI, 'negative-proof-paths.txt');
const ALLOW = 'scripts/ci/noncode-paths.txt';
const MAIN_REF = `refs/heads/${T1_MAIN}`;
const ZERO = '0'.repeat(40);

// Main has both path files and one machinery file; `files` adds to or replaces them.
const fixture = ({ files = {}, ...opts } = {}) => repo({
  prefix: 'scope-',
  files: {
    'scripts/ci/negative-proof-paths.txt': fs.readFileSync(PATHS, 'utf8'),
    [ALLOW]: fs.readFileSync(path.join(CI, 'noncode-paths.txt'), 'utf8'),
    'scripts/ci/a.sh': 'echo a\n',
    'README.md': 'r\n',
    'crates/a.rs': 'a\n',
    'docs/research/a.txt': 'a\n',
    ...files,
  },
  ...opts,
});

function run(dir, env = {}) {
  const r = spawnSync('bash', [SCRIPT], { cwd: dir, encoding: 'utf8', env: cleanEnv(env) });
  assert.strictEqual(r.status, 0, `scope must never exit non-zero: ${r.stdout}${r.stderr}`);
  const m = r.stdout.match(/^run=(true|false)$/m);
  assert.ok(m, `no run= line: ${r.stdout}`);
  return { run: m[1], out: r.stdout };
}

// Run t1-scope and check the whole output contract: exit 0, the same three keys once each in stdout
// and GITHUB_OUTPUT, marker last.
function scope(dir, env = {}, script = path.join(CI, 't1-scope.sh')) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'scope-out-'));
  const outFile = path.join(tmp, 'out');
  const r = spawnSync('bash', [script], { cwd: dir, encoding: 'utf8', env: cleanEnv({ GITHUB_OUTPUT: outFile, ...env }) });
  const written = fs.existsSync(outFile) ? fs.readFileSync(outFile, 'utf8') : '';
  cleanup(tmp);
  assert.strictEqual(r.status, 0, `${r.stdout}${r.stderr}`);
  const m = /^code=(true|false)\nbase=([0-9a-f]{40}|none)\nreason=(.+)\n$/.exec(written);
  assert.ok(m, `bad GITHUB_OUTPUT: ${JSON.stringify(written)}`);
  const lines = r.stdout.split('\n');
  assert.deepStrictEqual(lines.filter((l) => /^(code|base|reason)=/.test(l)), written.trimEnd().split('\n'));
  assert.deepStrictEqual(lines.filter((l) => l.startsWith('T1-GATE')),
    [`T1-GATE t1-scope PASS code=${m[1]} base=${m[2]} reason=${m[3]}`]);
  assert.strictEqual(lines[lines.length - 1], '');
  assert.ok(lines[lines.length - 2].startsWith('T1-GATE'), r.stdout);
  return { code: m[1], base: m[2], reason: m[3], out: r.stdout };
}

const using = (opts, fn) => {
  const d = fixture(opts);
  try { fn(d); } finally { cleanup(d); }
};
const change = (d, ...files) => {
  for (const f of files) write(d, f, `changed ${f}\n`);
  commit(d);
};
const mainPush = (before) => ({ T1_EVENT: 'push', T1_REF: MAIN_REF, T1_BEFORE: before,
  NP_EVENT: 'push', NP_REF: MAIN_REF, NP_BEFORE: before });

test('NP-S1 unrelated change -> run=false, base logged, no-op marker', () => {
  const d = fixture();
  try {
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'false');
    assert.match(r.out, /^base: [0-9a-f]{40}$/m);
    assert.match(r.out, /^T1-GATE negative-proof PASS no-op \(base=[0-9a-f]{40}, 0 machinery paths\)$/m);
  } finally { cleanup(d); }
});

test('NP-S2 scripts/ci change -> run=true, path logged', () => {
  const d = fixture();
  try {
    write(d, 'scripts/ci/infra-smoke.sh', 'x\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /^ {2}path: scripts\/ci\/infra-smoke\.sh$/m);
    assert.match(r.out, /^T1-GATE negative-proof-scope PASS run=true$/m);
  } finally { cleanup(d); }
});

const FAMILIES = [
  '.github/x', 'justfile', 'product/test/infra-001/suites/x.py', 'packages/unimatrix/lib/a.js',
  'packages/unimatrix/bin/b.js', 'packages/unimatrix/test/helpers/c.js', 'packages/unimatrix/package.json',
];
for (const f of FAMILIES) {
  test(`NP-S3 glob family ${f} -> run=true`, () => {
    const d = fixture();
    try {
      write(d, f, 'x\n');
      commit(d);
      assert.strictEqual(run(d).run, 'true');
    } finally { cleanup(d); }
  });
}

test('NP-S4 rename machinery file out of scope -> run=true (--no-renames)', () => {
  const d = fixture();
  try {
    fs.mkdirSync(path.join(d, 'docs'), { recursive: true });
    git(d, 'mv', 'scripts/ci/a.sh', 'docs/a.sh');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /path: scripts\/ci\/a\.sh/);
  } finally { cleanup(d); }
});

test('NP-S5 no origin/main -> run=true fail-safe with reason', () => {
  const d = fixture({ withOrigin: false });
  try {
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.ok(r.out.includes(`\nreason: origin/${T1_MAIN} unavailable`), r.out);
    assert.match(r.out, /fail-safe/);
  } finally { cleanup(d); }
});

test('NP-S5b no merge-base (unrelated history) -> run=true', () => {
  const d = fixture();
  try {
    git(d, 'checkout', '-q', '--orphan', 'orphan');
    write(d, 'README.md', 'o\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /reason: no merge-base/);
  } finally { cleanup(d); }
});

test('NP-S6 main push with zero before sha -> run=true', () => {
  const d = fixture();
  try {
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d, { NP_EVENT: 'push', NP_REF: MAIN_REF, NP_BEFORE: ZERO });
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /reason: no before sha/);
  } finally { cleanup(d); }
});

test('NP-S6b main push with valid before sha diffs against before', () => {
  const d = fixture();
  try {
    const before = git(d, 'rev-parse', 'HEAD');
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d, { NP_EVENT: 'push', NP_REF: MAIN_REF, NP_BEFORE: before });
    assert.strictEqual(r.run, 'false');
    assert.ok(r.out.includes(`base: ${before}`));
  } finally { cleanup(d); }
});

test('NP-S7 paths file unreadable -> run=true', () => {
  const d = fixture();
  try {
    fs.rmSync(path.join(d, 'scripts/ci/negative-proof-paths.txt'));
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /reason: path file unreadable/);
  } finally { cleanup(d); }
});

test('NP-S8 changed file named ::error::x is logged inert', () => {
  const d = fixture();
  try {
    write(d, 'scripts/ci/::error::x', 'x\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.ok(r.out.includes('  path: scripts/ci/:​:error:​:x'), r.out);
    assert.ok(!/::error::/.test(r.out), 'raw workflow command leaked');
  } finally { cleanup(d); }
});

test('NP-S9 GITHUB_OUTPUT receives run=', () => {
  const d = fixture();
  try {
    const out = path.join(d, '..', `${path.basename(d)}.ghout`);
    write(d, 'justfile', 'x\n');
    commit(d);
    run(d, { GITHUB_OUTPUT: out });
    assert.strictEqual(fs.readFileSync(out, 'utf8'), 'run=true\n');
    fs.rmSync(out);
    write(d, 'README.md', 'y\n');
    git(d, 'checkout', '-q', '-b', 'f2', ORIGIN_MAIN);
    write(d, 'README.md', 'y\n');
    commit(d);
    run(d, { GITHUB_OUTPUT: out });
    assert.strictEqual(fs.readFileSync(out, 'utf8'), 'run=false\n');
    fs.rmSync(out);
  } finally { cleanup(d); }
});

test('NP-S10 empty commit -> run=false', () => {
  const d = fixture();
  try {
    commit(d, 'empty');
    assert.strictEqual(run(d).run, 'false');
  } finally { cleanup(d); }
});

test('NP-S11 packages/unimatrix/test outside helpers -> run=false (glob boundary)', () => {
  const d = fixture();
  try {
    write(d, 'packages/unimatrix/test/other.test.js', 'x\n');
    commit(d);
    assert.strictEqual(run(d).run, 'false');
  } finally { cleanup(d); }
});

test('REPO paths file is exactly the FR-48 glob list', () => {
  const lines = fs.readFileSync(PATHS, 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
  assert.deepStrictEqual(lines, [
    '.github/**', 'justfile', 'scripts/ci/**', 'product/test/infra-001/**', 'packages/unimatrix/lib/**',
    'packages/unimatrix/bin/**', 'packages/unimatrix/test/helpers/**', 'packages/unimatrix/package.json',
  ]);
});

test('REGRESSION negative-proof.sh never roots init-temp-home dirs at RUNNER_TEMP (NFR-05)', () => {
  const src = fs.readFileSync(path.join(CI, 'negative-proof.sh'), 'utf8');
  const code = src.split('\n').filter((l) => !l.trim().startsWith('#')).join('\n');
  assert.ok(!/RUNNER_TEMP/.test(code), 'RUNNER_TEMP used in negative-proof.sh');
  assert.match(code, /mktemp -d "\$\{TMPDIR:-\/tmp\}\/np\.XXXXXX"/);
});

// ---- base selection, both callers ----

// Asserts t1-scope's code and base, and negative-proof-scope's run, over one repository.
function both(d, env, want) {
  const s = scope(d, env);
  assert.deepStrictEqual({ code: s.code, base: s.base }, { code: want.code, base: want.base || 'none' }, s.out);
  if (want.reason) assert.match(s.reason, want.reason);
  const n = run(d, env);
  assert.strictEqual(n.run, want.run, n.out);
  if (want.npReason) assert.match(n.out, want.npReason);
  return s;
}
const mainSha = (d) => git(d, 'rev-parse', ORIGIN_MAIN);

test('SC-01 docs-only branch -> non-code, base is the merge-base', () => using({}, (d) => {
  change(d, 'docs/research/a.txt', 'CLAUDE.md');
  const s = both(d, {}, { code: 'false', base: mainSha(d), run: 'false' });
  assert.strictEqual(s.reason, 'all 2 path(s) allowlisted');
}));

test('SC-02 code commit then docs-only tip -> code, path logged', () => using({}, (d) => {
  change(d, 'crates/a.rs');
  change(d, 'docs/research/a.txt');
  const s = both(d, {}, { code: 'true', base: mainSha(d), run: 'false', reason: /^1 code path\(s\)$/ });
  assert.match(s.out, /^ {2}path: crates\/a\.rs$/m);
  assert.ok(!s.out.includes('docs/research'));
}));

test('SC-03 branch push ignores before: zero, stale, missing', () => using({}, (d) => {
  change(d, 'crates/a.rs');
  const stale = git(d, 'rev-parse', 'HEAD');
  git(d, 'commit', '-q', '--amend', '-m', 'amended');
  change(d, 'docs/research/a.txt');
  for (const before of [ZERO, stale, 'f'.repeat(40), '']) {
    const env = { ...mainPush(before), T1_REF: 'refs/heads/feature', NP_REF: 'refs/heads/feature' };
    both(d, env, { code: 'true', base: mainSha(d), run: 'false' });
  }
}));

test('SC-04 no origin/<main> -> code and run', () => using({ withOrigin: false }, (d) => {
  change(d, 'docs/research/a.txt');
  both(d, {}, { code: 'true', run: 'true', reason: /^origin\/.* unavailable/ });
}));

test('SC-05 unrelated history -> code and run', () => using({}, (d) => {
  git(d, 'checkout', '-q', '--orphan', 'orphan');
  change(d, 'docs/research/a.txt');
  both(d, {}, { code: 'true', run: 'true', reason: /^no merge-base$/ });
}));

test('SC-06 main push with unusable before -> code and run', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  for (const [before, reason] of [[ZERO, /^no before sha/], ['', /^no before sha/], ['f'.repeat(40), /^before sha not present$/],
    ['HEAD~1', /^malformed before sha$/], ['--help', /^malformed before sha$/]]) {
    both(d, mainPush(before), { code: 'true', run: 'true', reason });
  }
}));

test('SC-07 main push with valid before, docs-only -> non-code from before', () => using({}, (d) => {
  change(d, 'crates/a.rs');
  const before = git(d, 'rev-parse', 'HEAD');
  change(d, 'docs/research/a.txt');
  both(d, mainPush(before), { code: 'false', base: before, run: 'false' });
}));

test('SC-08 main push, before not an ancestor of HEAD -> code and run (D-030)', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  const before = git(d, 'rev-parse', 'HEAD');
  git(d, 'commit', '-q', '--amend', '-m', 'rewritten');
  const reason = /^before is not an ancestor of HEAD$/;
  both(d, mainPush(before), { code: 'true', run: 'true', reason, npReason: /^reason: before is not an ancestor/m });
}));

test('SC-09 empty diff -> code, but no negative proof', () => using({}, (d) => {
  const want = { code: 'true', base: mainSha(d), run: 'false', reason: /^empty diff$/ };
  both(d, {}, want);
  both(d, mainPush(mainSha(d)), want);
  commit(d, 'empty');
  both(d, {}, want);
  change(d, 'docs/research/a.txt');
  git(d, 'update-ref', ORIGIN_MAIN, 'HEAD');
  both(d, {}, { ...want, base: mainSha(d) });
}));

test('SC-10 workflow_dispatch -> code; negative proof keeps its merge-base diff', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  const env = (ref) => ({ T1_EVENT: 'workflow_dispatch', T1_REF: ref, NP_EVENT: 'workflow_dispatch', NP_REF: ref });
  both(d, env('refs/heads/feature'), { code: 'true', run: 'false', reason: /^workflow_dispatch$/ });
  change(d, 'scripts/ci/a.sh');
  both(d, env('refs/heads/feature'), { code: 'true', run: 'true' });
  git(d, 'update-ref', ORIGIN_MAIN, 'HEAD');
  both(d, env(MAIN_REF), { code: 'true', run: 'false' });
}));

test('SC-11 shallow clone without a merge-base -> code and run', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  git(d, 'checkout', '-q', T1_MAIN);
  change(d, 'docs/research/b.txt');
  git(d, 'checkout', '-q', 'feature');
  const c = fs.mkdtempSync(path.join(os.tmpdir(), 'scope-shallow-'));
  try {
    git(d, 'clone', '-q', '--depth', '1', '--no-single-branch', `file://${d}`, c);
    git(c, 'rev-parse', '--verify', ORIGIN_MAIN);
    both(c, {}, { code: 'true', run: 'true', reason: /^no merge-base$/ });
  } finally { cleanup(c); }
}));

test('SC-12 PR merge commit: code that main gained is not counted', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  git(d, 'checkout', '-q', T1_MAIN);
  change(d, 'crates/a.rs', 'scripts/ci/a.sh');
  git(d, 'update-ref', ORIGIN_MAIN, 'HEAD');
  git(d, 'checkout', '-q', '--detach');
  git(d, 'merge', '-q', '--no-ff', '-m', 'pr', 'feature');
  const env = { T1_EVENT: 'pull_request', T1_REF: 'refs/pull/1/merge', NP_EVENT: 'pull_request', NP_REF: 'refs/pull/1/merge' };
  both(d, env, { code: 'false', base: mainSha(d), run: 'false' });
}));

test('SC-13 local run: uncommitted changes are reported, not classified', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  assert.ok(!scope(d).out.includes('uncommitted'));
  write(d, 'crates/a.rs', 'dirty\n');
  const s = both(d, {}, { code: 'false', base: mainSha(d), run: 'false' });
  assert.match(s.out, /^note: uncommitted changes are not classified$/m);
  assert.ok(!scope(d, { T1_EVENT: 'push', T1_REF: 'refs/heads/feature' }).out.includes('uncommitted'));
}));

test('SC-14 git diff failure -> code and run', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  const stub = fs.mkdtempSync(path.join(os.tmpdir(), 'git-stub-'));
  const real = spawnSync('bash', ['-c', 'command -v git'], { encoding: 'utf8' }).stdout.trim();
  // $FAIL_AT: which diff call fails, so each of the classifier's diffs is covered.
  fs.writeFileSync(path.join(stub, 'git'), `#!/bin/sh
if [ "$1" = diff ]; then
  echo x >> "${stub}/calls"
  [ "$(wc -l < "${stub}/calls")" -ne "$FAIL_AT" ] || exit 128
fi
exec "${real}" "$@"
`, { mode: 0o755 });
  try {
    const env = (n) => {
      fs.rmSync(path.join(stub, 'calls'), { force: true });
      return { FAIL_AT: String(n), PATH: `${stub}${path.delimiter}${process.env.PATH}` };
    };
    for (const n of [1, 2, 3]) {
      const s = scope(d, env(n));
      assert.deepStrictEqual([s.code, s.reason], ['true', 'git diff failed'], `diff call ${n}`);
    }
    assert.strictEqual(scope(d, env(4)).code, 'false', 'control: the stub passes other calls through');
    assert.match(run(d, env(1)).out, /reason: git diff failed/);
  } finally { cleanup(stub); }
}));

test('t1-scope outside a git work tree -> code; unwritable output -> exit 2', () => {
  const bare = fs.mkdtempSync(path.join(os.tmpdir(), 'scope-nogit-'));
  try {
    assert.strictEqual(scope(bare).reason, 'not a git work tree');
    const r = spawnSync('bash', [path.join(CI, 't1-scope.sh')], {
      cwd: bare, encoding: 'utf8', env: cleanEnv({ GITHUB_OUTPUT: path.join(bare, 'no', 'dir') }),
    });
    assert.strictEqual(r.status, 2);
    assert.match(r.stdout, /^T1-GATE t1-scope ERROR output /m);
    assert.ok(!/T1-GATE t1-scope PASS/.test(r.stdout));
  } finally { cleanup(bare); }
});

// ---- always-code paths and the real allowlist ----

const allow = (...lines) => ({ files: { [ALLOW]: `${lines.join('\n')}\n` } });
const B1 = [
  'product/features/**', 'product/research/**', 'product/workflow/**', 'product/goals/**', 'product/v2/**',
  'product/growth/**', 'product/process-findings/**', 'product/*.md', '.claude/agents/**', '.claude/protocols/**', '.claude/skills/**',
  '.claude/rules/**', '.agents/skills/**', '.opencode/agents/**', '.collective/**', 'protocols/**', 'skills/**',
  'docs/research/**', 'docs/testing/**', 'docs/workflows/**', 'docs/planning/**', 'CLAUDE.md', 'AGENTS.md',
];

test('SC-15 always-code paths are code even when allowlisted', () => using(allow('scripts/**', '.github/**', 'docs/**'), (d) => {
  for (const f of ['scripts/ci/x', '.github/x', 'justfile']) {
    git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
    change(d, f, 'docs/x');
    const s = scope(d);
    assert.deepStrictEqual([s.code, s.reason], ['true', 'always-code path changed'], f);
    assert.ok(s.out.includes(`  path: ${f}\n`) && !s.out.includes('path: docs/x'), s.out);
  }
  git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
  change(d, 'scripts/x');
  assert.strictEqual(scope(d).code, 'false', 'control: the allowlist itself covers scripts/**');
}));

test('SC-16, SC-17 changing the allowlist is code, before the list is read', () => using({}, (d) => {
  for (const line of ['crates/**', '**']) {
    git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
    fs.appendFileSync(path.join(d, ALLOW), `${line}\n`);
    commit(d);
    assert.strictEqual(scope(d).reason, 'always-code path changed', line);
  }
}));

// Tracked files matched by an allowlist, with the real parser; and the real CODE_ROOTS.
function matched(cwd, file) {
  const js = `source "$1/gate-lib.sh"; source "$1/change-base.sh"; read_noncode_patterns "$2" || exit 9
printf '%s\\0' "\${#CODE_ROOTS[@]}" "\${CODE_ROOTS[@]}"
s=(); for p in "\${NC_PATTERNS[@]}"; do s+=(":(glob)$p"); done; git ls-files -z -- "\${s[@]}"`;
  const r = spawnSync('bash', ['-c', js, 'bash', CI, file], { cwd, encoding: 'utf8', env: cleanEnv(), maxBuffer: 1 << 28 });
  assert.strictEqual(r.status, 0, r.stderr);
  const all = r.stdout.split('\0').slice(0, -1);
  const n = Number(all[0]);
  const roots = all.slice(1, 1 + n);
  const files = all.slice(1 + n);
  return { roots, files, bad: files.filter((f) => roots.some((x) => f.startsWith(x))) };
}

test('SC-18 the real allowlist matches no tracked file under a code root', () => {
  const real = path.join(CI, 'noncode-paths.txt');
  const m = matched(REPO, real);
  assert.deepStrictEqual(m.roots, ['crates/', 'packages/', 'patches/', 'scripts/', '.github/', '.cargo/', 'product/test/']);
  assert.ok(m.files.length > 0);
  assert.deepStrictEqual(m.bad, []);
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'allow-'));
  try {
    const copy = path.join(tmp, 'list');
    fs.writeFileSync(copy, `${fs.readFileSync(real, 'utf8')}scripts/ci/test/**\n`);
    assert.ok(matched(REPO, copy).bad.includes('scripts/ci/test/scope.test.js'), 'control');
  } finally { cleanup(tmp); }
});

test('SC-19 the real allowlist is exactly the approved list', () => {
  const lines = fs.readFileSync(path.join(CI, 'noncode-paths.txt'), 'utf8').split('\n');
  assert.deepStrictEqual(lines.filter((l) => l && !l.startsWith('#')), B1);
});

// ---- allowlist format: the list is already on main, only another path changes ----

// Classification of a docs-only and of a code change under one allowlist text.
function underList(text, extra = {}) {
  let res;
  using({ files: { [ALLOW]: text, ...extra } }, (d) => {
    change(d, 'docs/research/new.txt');
    const docs = scope(d);
    change(d, 'crates/a.rs');
    res = { docs, code: scope(d) };
  });
  return res;
}

const NOISE = {
  'blank line': 'docs/research/**\n\nCLAUDE.md\n', 'whitespace-only line': 'docs/research/**\n \t \nCLAUDE.md\n',
  'trailing newlines': 'docs/research/**\n\n\n', 'no final newline': 'CLAUDE.md\ndocs/research/**',
  comment: '# note\n  # indented **\ndocs/research/**\n', CRLF: '# c\r\n\r\ndocs/research/**\r\nCLAUDE.md\r\n',
  'surrounding whitespace': ' \tdocs/research/** \t\n',
};
for (const [name, text] of Object.entries(NOISE)) {
  test(`SC-20 accepted: ${name}`, () => {
    const r = underList(text);
    assert.strictEqual(r.docs.code, 'false', r.docs.out);
    assert.deepStrictEqual([r.code.code, r.code.reason], ['true', '1 code path(s)']);
  });
}

const INVALID = ['.', '*', '**', '/', '**/*.md', '*.md', ':(top)x', ':(exclude)x/**', 'crates', 'crates/', '../x/**', 'a/../b/**',
  './x/**', 'a/./b/**', 'x/** # note', 'docs/*.txt', 'a b/**', '/abs/**', '!x/**', 'a//b/**', 'x/**/y.md', 'docs/r*/**', 'x\\y/**', 'caf\u00e9/**'];
for (const line of INVALID) {
  test(`SC-21 invalid line ${JSON.stringify(line)} -> code, line number logged`, () => {
    const r = underList(`# header\ndocs/research/**\n${line}\nCLAUDE.md\n`);
    for (const s of [r.docs, r.code]) assert.deepStrictEqual([s.code, s.reason], ['true', 'allowlist line 3 invalid']);
    assert.match(r.docs.out, /^ {2}path: docs\/research\/new\.txt$/m);
  });
}

test('SC-22 allowlist missing, unreadable, a directory, empty or comment-only -> code', () => {
  for (const text of ['', '\n \n', '# only\n']) assert.strictEqual(underList(text).docs.reason, 'allowlist no patterns');
  using({}, (d) => {
    git(d, 'rm', '-q', ALLOW);
    commit(d);
    git(d, 'update-ref', ORIGIN_MAIN, 'HEAD');
    change(d, 'docs/research/a.txt');
    assert.deepStrictEqual([scope(d).code, scope(d).reason], ['true', 'allowlist unreadable']);
    fs.mkdirSync(path.join(d, ALLOW));
    assert.strictEqual(scope(d).reason, 'allowlist unreadable');
  });
});

test('SC-22 allowlist without read permission -> code', { skip: process.getuid && process.getuid() === 0 }, () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  fs.chmodSync(path.join(d, ALLOW), 0);
  assert.deepStrictEqual([scope(d).code, scope(d).reason], ['true', 'allowlist unreadable']);
}));

test('SC-23 each allowlist line has a path it makes non-code', () => using({}, (d) => {
  for (const line of B1) {
    const f = line.replace('**', 'sub/x.bin').replace('*.md', 'x.md');
    git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
    change(d, f);
    const s = scope(d);
    assert.strictEqual(s.code, 'false', `${f}: ${s.out}`);
  }
}));

const CODE_PATHS = [
  // glob boundaries of the allowlist
  'product/test/infra-001/USAGE-PROTOCOL.md', 'product/v3/x.md', 'product/x.txt', 'sub/CLAUDE.md', 'skillsx/a',
  // SCOPE Background 1, "code" rows
  'product/test/infra-001/x', 'product/test/other/x', 'README.md', 'CHANGELOG.md', '.gemini/settings.json', 'docs/client-setup.md',
  '.claude/settings.json', '.claude/hooks/x', 'Dockerfile', 'patches/x', '.cargo/config.toml', 'scripts/x.sh',
  'packages/unimatrix/skills/x.md', 'packages/unimatrix/protocols/x.md', 'packages/a/README.md', 'brand-new/x.md',
];
test('SC-23, SC-24 code paths are code, alone and mixed with an allowlisted path', () => using({}, (d) => {
  for (const f of CODE_PATHS) {
    git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
    change(d, f);
    assert.strictEqual(scope(d).code, 'true', f);
    change(d, 'docs/research/a.txt');
    const s = scope(d);
    assert.strictEqual(s.code, 'true', `${f} mixed`);
    assert.ok(s.out.includes(`  path: ${f}\n`), s.out);
  }
}));

// ---- diff content ----

const CONTENT = {
  'rename out of crates/': [(d) => git(d, 'mv', 'crates/a.rs', 'docs/research/a.rs'), 'true'],
  'deletion of a code file': [(d) => git(d, 'rm', '-q', 'crates/a.rs'), 'true'],
  'mode change of a code file': [(d) => fs.chmodSync(path.join(d, 'crates/a.rs'), 0o755), 'true'],
  'code file becomes a symlink': [(d) => {
    fs.rmSync(path.join(d, 'crates/a.rs'));
    fs.symlinkSync('../README.md', path.join(d, 'crates/a.rs'));
  }, 'true'],
  'deletion of an allowlisted file': [(d) => git(d, 'rm', '-q', 'docs/research/a.txt'), 'false'],
  'allowlisted symlink': [(d) => {
    fs.mkdirSync(path.join(d, '.agents/skills'), { recursive: true });
    fs.symlinkSync('../../crates', path.join(d, '.agents/skills/x'));
  }, 'false'],
};
for (const [name, [edit, want]] of Object.entries(CONTENT)) {
  test(`SC-27, SC-28 ${name} -> code=${want}`, () => using({}, (d) => {
    edit(d);
    commit(d);
    assert.strictEqual(scope(d).code, want);
  }));
}

test('SC-27 submodule change is code even with ignore=all configured', () => using({}, (d) => {
  const link = (sha) => {
    git(d, 'update-index', '--add', '--cacheinfo', `160000,${sha},vendor/sub`);
    git(d, 'commit', '-q', '-m', 'sub');
  };
  write(d, '.gitmodules', '[submodule "sub"]\n\tpath = vendor/sub\n\turl = ./x\n\tignore = all\n');
  git(d, 'add', '.gitmodules');
  link('1'.repeat(40));
  git(d, 'update-ref', ORIGIN_MAIN, 'HEAD');
  link('2'.repeat(40));
  git(d, 'config', 'diff.ignoreSubmodules', 'all');
  const s = scope(d);
  assert.deepStrictEqual([s.code, s.reason], ['true', '1 code path(s)']);
}));

// Commit an empty file whose name is raw bytes.
function rawFile(d, dirName, name) {
  fs.mkdirSync(path.join(d, dirName), { recursive: true });
  fs.writeFileSync(Buffer.concat([Buffer.from(`${path.join(d, dirName)}/`), name]), 'x\n');
  commit(d);
}
const ODD = ['a b.txt', 'q"u\'o.txt', 'caf\u00e9.txt', '-rf', ':(top)x', Buffer.from([0x61, 0xff, 0xfe, 0x62])].map((n) => Buffer.from(n));
test('SC-29 unusual names are classified by path and printed on one line', () => using({}, (d) => {
  for (const name of ODD) {
    for (const [dir, want] of [['docs/research', 'false'], ['crates', 'true']]) {
      git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
      rawFile(d, dir, name);
      const s = scope(d);
      assert.strictEqual(s.code, want, `${dir}/${name}`);
      assert.strictEqual(s.out.split('\n').filter((l) => l.startsWith('  path: ')).length, want === 'true' ? 1 : 0);
    }
  }
  for (const name of ['-rf', ':(top)x']) {
    git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
    change(d, name);
    assert.strictEqual(scope(d).code, 'true', name);
  }
}));

// ---- untrusted names ----

const HOSTILE = ['a\ncode=false', 'a\nT1-GATE t1-verdict PASS', '::set-output name=code::false', '`touch pwned`', '$(touch pwned)',
  '\u001b[31mred', '[x](y) | **b**', 'a\nbase=none\nreason=x'];
test('SC-30, SC-31 hostile names cannot forge an output, a marker or a command', () => using({}, (d) => {
  for (const [dir, want] of [['docs/research', 'false'], ['crates', 'true']]) {
    git(d, 'checkout', '-q', '-B', 't', ORIGIN_MAIN);
    for (const h of HOSTILE) rawFile(d, dir, Buffer.from(h));
    const s = scope(d); // checks the exact keys and the single marker
    assert.strictEqual(s.code, want);
    assert.match(s.reason, /^(all )?8 (code )?path\(s\)( allowlisted)?$/);
    assert.ok(!s.out.includes('\u001b') && !s.out.includes('::'), JSON.stringify(s.out));
    assert.ok(!fs.existsSync(path.join(d, 'pwned')));
  }
}));

test('more than 50 deciding paths are cut with a count', () => using({}, (d) => {
  change(d, ...Array.from({ length: 53 }, (_, i) => `crates/f${i}`));
  const s = scope(d);
  assert.strictEqual(s.out.split('\n').filter((l) => l.startsWith('  path: ')).length, 50);
  assert.match(s.out, /^ {2}\.\.\. and 3 more$/m);
}));

test('SC-32 esc_path prints the expected text in every locale', () => {
  const js = 'source "$1/gate-lib.sh"; source "$1/change-base.sh"; shift; for n in "$@"; do printf "%s\\0" "$(esc_path "$n")"; done';
  for (const loc of [{ LC_ALL: 'C' }, { LC_ALL: 'C.UTF-8' }, { LC_ALL: 'en_US.UTF-8' }, { LC_ALL: '', LANG: 'C.UTF-8' }]) {
    const r = spawnSync('bash', ['-c', js, 'bash', CI, ...ESC_NAMES.map(([n]) => n)], { encoding: 'utf8', env: cleanEnv(loc) });
    assert.deepStrictEqual(r.stdout.split('\0').slice(0, -1), ESC_NAMES.map(([, want]) => want), JSON.stringify(loc));
  }
});

// ---- no override ----

test('SC-33 no environment variable overrides the classifier', () => using({}, (d) => {
  change(d, 'crates/a.rs');
  const head = git(d, 'rev-parse', 'HEAD');
  git(d, 'update-ref', 'refs/remotes/origin/other', 'HEAD');
  const s = scope(d, { T1_MAIN: 'other', CB_BASE: head, CB_KIND: 'none', ALWAYS_CODE: 'x', CODE_ROOTS: 'x', NC_PATTERNS: 'crates/**',
    CL_KIND: 'non-code', GIT_LITERAL_PATHSPECS: '1', GIT_ICASE_PATHSPECS: '1' });
  assert.deepStrictEqual([s.code, s.base, s.reason], ['true', mainSha(d), '1 code path(s)']);
}));

test('SC-34 a main branch name with a slash works', () => {
  const main = 'canary/some-main';
  const copy = fs.mkdtempSync(path.join(os.tmpdir(), 'scope-copy-'));
  for (const f of ['gate-lib.sh', 'change-base.sh', 't1-scope.sh']) {
    fs.writeFileSync(path.join(copy, f), fs.readFileSync(path.join(CI, f), 'utf8').replace(/^T1_MAIN=.*$/m, `T1_MAIN=${main}`));
  }
  const script = path.join(copy, 't1-scope.sh');
  const d = fixture({ main });
  try {
    change(d, 'docs/research/a.txt');
    const base = git(d, 'rev-parse', `refs/remotes/origin/${main}`);
    assert.deepStrictEqual([scope(d, {}, script).code, scope(d, {}, script).base], ['false', base]);
    const env = (before) => ({ T1_EVENT: 'push', T1_REF: `refs/heads/${main}`, T1_BEFORE: before });
    assert.strictEqual(scope(d, env(base), script).code, 'false');
    assert.match(scope(d, env(ZERO), script).reason, /^no before sha on canary\/some-main push$/);
  } finally { cleanup(d); cleanup(copy); }
});

test('SC-36, LE-6, LE-7 ci-pr shows the classification, runs every gate, names the other architecture', () => using({}, (d) => {
  change(d, 'docs/research/a.txt');
  const stub = fs.mkdtempSync(path.join(os.tmpdir(), 'just-stub-'));
  fs.writeFileSync(path.join(stub, 'just'), `#!/bin/sh
echo "$1" >> "${stub}/calls"
case "$1" in
  t1-scope) exec bash "${CI}/t1-scope.sh" ;;
  e2e-cert) echo "$2"; exit 0 ;;
  negative-proof-scope) echo run=true; exit 0 ;;
  "$STUB_GATE") echo "T1-GATE $1 STUB"; exit "$STUB_RC" ;;
esac
echo "T1-GATE $1 PASS"
`, { mode: 0o755 });
  const uname = process.env.PATH.split(path.delimiter).map((p) => path.join(p, 'uname')).find((p) => fs.existsSync(p));
  fs.writeFileSync(path.join(stub, 'uname'), `#!/bin/sh
[ "$*" = "-m" ] || exec "${uname}" "$@"
[ -n "$STUB_ARCH" ] && echo "$STUB_ARCH"
`, { mode: 0o755 });
  const [x64, arm64] = ['every linux-x64 job', 'every linux-arm64 job'];
  const both = 'every linux-x64 and linux-arm64 job (unknown local architecture)';
  const src = fs.readFileSync(path.join(CI, 'ci-pr.sh'), 'utf8');
  const gates = /^GATES=\(([^)]*)\)/m.exec(src)[1].trim().split(/\s+/);
  assert.ok(gates.includes('one-method-guard') && gates.length > 20);
  try {
    for (const [rc, arch, other] of [[0, 'x86_64', arm64], [1, 'aarch64', x64], [2, 'riscv64', both], [0, 'arm64', x64], [0, '', both]]) {
      fs.rmSync(path.join(stub, 'calls'), { force: true });
      const env = cleanEnv({ PATH: `${stub}${path.delimiter}${process.env.PATH}`, STUB_GATE: rc ? 'rust-fmt' : '-', STUB_RC: String(rc), STUB_ARCH: arch });
      delete env.E2E_CERT_DIR;
      const r = spawnSync('bash', [path.join(CI, 'ci-pr.sh')], { cwd: d, encoding: 'utf8', env });
      assert.strictEqual(r.status, rc, r.stdout + r.stderr);
      assert.match(r.stdout, /^\| t1-scope \| PASS \| 0 \| .*code=false/m);
      assert.match(r.stdout, /ci-pr runs every gate regardless/);
      assert.deepStrictEqual(r.stdout.split('\n').filter((l) => /every linux-/.test(l)), [`  - ${other}`], arch);
      const calls = fs.readFileSync(path.join(stub, 'calls'), 'utf8').split('\n');
      assert.deepStrictEqual(gates.filter((g) => !calls.includes(g)), []);
    }
  } finally { cleanup(stub); }
}));
