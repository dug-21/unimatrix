'use strict';
// one-method-guard (ADR-014, AC-23, D-022/D-024): strict scan of the uni workflow docs and
// workflows for retired CI invocation forms. No allow marker; reword prose that trips it.
// Usage: node scripts/ci/one-method-guard.js [repo-root]
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('./gate-lib.js');

const GATE = 'one-method-guard';
const SCOPE = [
  'CLAUDE.md',
  'README.md',
  '.github/workflows/',
  '.claude/agents/uni/',
  '.claude/protocols/uni/',
  '.claude/rules/',
  ':(glob).claude/skills/uni-*/**',
  'product/test/infra-001/USAGE-PROTOCOL.md',
];
const EXEMPT = ['justfile', 'scripts/ci/'];
const PATTERNS = [
  /cargo test (--workspace|--lib)\b/,
  /cargo clippy --workspace\b/,
  /\bpytest\b.*\s-m\s*smoke\b/,
  /PYTEST_ARGS=-m smoke/,
  /cargo audit\b/,
];

const normalize = (line) => line.replace(/["'`]/g, '').replace(/\s+/g, ' ');

// Pure: returns [{line, pattern, text}] for every retired form in text.
function scanText(text) {
  const hits = [];
  String(text).split(/\r?\n/).forEach((raw, i) => {
    const n = normalize(raw);
    for (const p of PATTERNS) {
      if (p.test(n)) hits.push({ line: i + 1, pattern: p, text: raw.trim() });
    }
  });
  return hits;
}

function listFiles(root) {
  const r = spawnSync('git', ['ls-files', '-z', '--', ...SCOPE], { cwd: root, encoding: 'utf8' });
  if (r.error || r.status !== 0) lib.error(GATE, 'git', 'git ls-files failed');
  return r.stdout.split('\0').filter(Boolean)
    .filter((f) => !EXEMPT.some((e) => f === e || f.startsWith(e)));
}

function main() {
  const root = path.resolve(process.argv[2] || path.join(__dirname, '..', '..'));
  const files = listFiles(root);
  let count = 0;
  for (const f of files) {
    let text;
    try {
      text = fs.readFileSync(path.join(root, f), 'utf8');
    } catch (_) {
      lib.error(GATE, 'read', lib.ghEscape(`unreadable ${f}`));
    }
    for (const h of scanText(text)) {
      count++;
      console.log(lib.ghEscape(`${f}:${h.line}: retired CI form ${h.pattern}: ${h.text}`));
    }
  }
  if (count) lib.fail(GATE, 'retired-form', `${count} retired form(s); use the just entry points`);
  lib.pass(GATE, `0 retired forms in ${files.length} files`);
}

if (require.main === module) main();
module.exports = { scanText, SCOPE, PATTERNS };
