'use strict';
// Size-ratchet file classifier (ADR-012, R-15): raw line count, prod/test kind via the
// out-of-line `mod` declaration graph, inline `#[cfg(test)] mod x {` count (R1).
// `mod` declarations inside `macro_rules!` bodies are skipped and so classify prod (documented).
const path = require('path').posix;

// Equals `wc -l`: the count of "\n".
function rawLines(text) {
  let n = 0;
  for (let i = 0; i < text.length; i++) if (text.charCodeAt(i) === 10) n++;
  return n;
}

const isIdStart = (c) => /[A-Za-z_]/.test(c);
const isIdChar = (c) => /[A-Za-z0-9_]/.test(c);

// Minimal Rust lexer: idents, string literals (value kept), single-char punctuation.
// Comments (nested block), char literals and lifetimes are skipped.
function lex(src) {
  const out = [];
  let i = 0;
  const n = src.length;
  const readStr = (start) => {
    // src[start] === '"'
    let j = start + 1;
    let v = '';
    while (j < n && src[j] !== '"') {
      if (src[j] === '\\') { v += src[j + 1] || ''; j += 2; } else { v += src[j]; j++; }
    }
    return [v, j + 1];
  };
  while (i < n) {
    const c = src[i];
    if (/\s/.test(c)) { i++; continue; }
    if (c === '/' && src[i + 1] === '/') { while (i < n && src[i] !== '\n') i++; continue; }
    if (c === '/' && src[i + 1] === '*') {
      let depth = 1; i += 2;
      while (i < n && depth > 0) {
        if (src[i] === '/' && src[i + 1] === '*') { depth++; i += 2; } else if (src[i] === '*' && src[i + 1] === '/') { depth--; i += 2; } else i++;
      }
      continue;
    }
    const raw = /^(?:br|r)(#*)"/.exec(src.slice(i, i + 260));
    if (raw && (i === 0 || !isIdChar(src[i - 1]))) {
      const close = '"' + raw[1];
      const s = i + raw[0].length;
      const e = src.indexOf(close, s);
      const end = e < 0 ? n : e;
      out.push({ t: 'str', v: src.slice(s, end) });
      i = end + close.length;
      continue;
    }
    if (c === '"' || (c === 'b' && src[i + 1] === '"' && (i === 0 || !isIdChar(src[i - 1])))) {
      const [v, j] = readStr(c === 'b' ? i + 1 : i);
      out.push({ t: 'str', v });
      i = j;
      continue;
    }
    if (c === "'") {
      if (src[i + 1] === '\\') { const e = src.indexOf("'", i + 3); i = e < 0 ? n : e + 1; continue; }
      if (src[i + 2] === "'") { i += 3; continue; }
      i++; // lifetime: the ident that follows lexes normally
      continue;
    }
    if (isIdChar(c)) {
      let j = i + 1;
      while (j < n && isIdChar(src[j])) j++;
      out.push({ t: isIdStart(c) ? 'id' : 'num', v: src.slice(i, j) });
      i = j;
      continue;
    }
    out.push({ t: 'p', v: c });
    i++;
  }
  return out;
}

const OPEN = { '(': ')', '[': ']', '{': '}' };

// Index just past the group opened at toks[i].
function skipGroup(toks, i) {
  const stack = [];
  for (let j = i; j < toks.length; j++) {
    const v = toks[j].t === 'p' ? toks[j].v : null;
    if (v && OPEN[v]) stack.push(OPEN[v]);
    else if (v && v === stack[stack.length - 1]) { stack.pop(); if (!stack.length) return j + 1; }
  }
  return toks.length;
}

// True when a cfg predicate token list positively requires `test`.
function predHasTest(toks) {
  let i = 0;
  const expr = () => {
    const tk = toks[i];
    if (!tk) return false;
    if (tk.t === 'id' && (tk.v === 'all' || tk.v === 'any' || tk.v === 'not') && toks[i + 1] && toks[i + 1].v === '(') {
      const end = skipGroup(toks, i + 1);
      const inner = toks.slice(i + 2, end - 1);
      i = end;
      if (tk.v === 'not') return false;
      return splitTop(inner).some((part) => predHasTest(part));
    }
    i++;
    if (toks[i] && toks[i].v === '=') { i += 2; return false; }
    return tk.t === 'id' && tk.v === 'test';
  };
  return expr();
}

function splitTop(toks) {
  const parts = [[]];
  let depth = 0;
  for (const tk of toks) {
    if (tk.t === 'p' && OPEN[tk.v]) depth++;
    else if (tk.t === 'p' && (tk.v === ')' || tk.v === ']' || tk.v === '}')) depth--;
    if (depth === 0 && tk.t === 'p' && tk.v === ',') parts.push([]);
    else parts[parts.length - 1].push(tk);
  }
  return parts.filter((p) => p.length);
}

// attr = tokens inside `#[ ... ]`
function isCfgTest(attr) {
  if (!attr[0] || attr[0].t !== 'id' || attr[0].v !== 'cfg' || !attr[1] || attr[1].v !== '(') return false;
  const end = skipGroup(attr, 1);
  return predHasTest(attr.slice(2, end - 1));
}

function attrPath(attr) {
  if (attr[0] && attr[0].v === 'path' && attr[1] && attr[1].v === '=' && attr[2] && attr[2].t === 'str') return attr[2].v;
  return null;
}

// Scan a source file. Returns { decls: [{name, cfgTest, path, inline: [names]}], inlineTestMods }.
// `cfgTest` is true when the decl or any enclosing inline mod carries a cfg(test) attribute.
function scanMods(src) {
  const toks = lex(src);
  const decls = [];
  let inlineTestMods = 0;
  let pending = [];
  const frames = []; // {mod: name|null, test: bool}
  const inTest = () => frames.some((f) => f.test);
  const inlineNames = () => frames.filter((f) => f.mod).map((f) => f.mod);
  for (let i = 0; i < toks.length;) {
    const tk = toks[i];
    if (tk.t === 'p' && tk.v === '#') {
      let j = i + 1;
      const inner = toks[j] && toks[j].v === '!';
      if (inner) j++;
      if (toks[j] && toks[j].v === '[') {
        const end = skipGroup(toks, j);
        if (!inner) pending.push(toks.slice(j + 1, end - 1));
        i = end;
        continue;
      }
      i++;
      continue;
    }
    if (tk.t === 'id' && tk.v === 'macro_rules' && toks[i + 1] && toks[i + 1].v === '!') {
      let j = i + 2;
      if (toks[j] && toks[j].t === 'id') j++;
      i = toks[j] && OPEN[toks[j].v] ? skipGroup(toks, j) : j;
      pending = [];
      continue;
    }
    if (tk.t === 'id' && tk.v === 'pub') {
      i = toks[i + 1] && toks[i + 1].v === '(' ? skipGroup(toks, i + 1) : i + 1;
      continue;
    }
    if (tk.t === 'id' && tk.v === 'mod' && toks[i + 1] && toks[i + 1].t === 'id') {
      const name = toks[i + 1].v.replace(/^r#/, '');
      const next = toks[i + 2] && toks[i + 2].v;
      const test = pending.some(isCfgTest);
      if (next === ';') {
        const p = pending.map(attrPath).find((x) => x !== null);
        decls.push({ name, cfgTest: test || inTest(), path: p === undefined ? null : p, inline: inlineNames() });
        i += 3;
      } else if (next === '{') {
        if (test) inlineTestMods++;
        frames.push({ mod: name, test });
        i += 3;
      } else i += 2;
      pending = [];
      continue;
    }
    if (tk.t === 'p' && tk.v === '{') frames.push({ mod: null, test: false });
    else if (tk.t === 'p' && tk.v === '}') frames.pop();
    pending = [];
    i++;
  }
  return { decls, inlineTestMods };
}

function isModRs(p) {
  const base = path.basename(p);
  if (base === 'mod.rs' || base === 'lib.rs' || base === 'main.rs') return true;
  return /^crates\/[^/]+\/((src\/bin|tests|benches|examples)\/[^/]+|build)\.rs$/.test(p);
}

// Directory that child modules of `p` live in (Rust reference, "Module Source Filenames").
function moduleDir(p) {
  const dir = path.dirname(p);
  return isModRs(p) ? dir : path.join(dir, path.basename(p, '.rs'));
}

function resolveMod(parent, decl, pathsSet) {
  let cands;
  if (decl.path !== null) {
    // Outside inline blocks #[path] is relative to the parent file's directory; inside,
    // to the module directory plus the inline module names.
    const base = decl.inline.length ? path.join(moduleDir(parent), ...decl.inline) : path.dirname(parent);
    cands = [path.normalize(path.join(base, decl.path))];
  } else {
    const dir = path.join(moduleDir(parent), ...decl.inline);
    cands = [path.join(dir, decl.name + '.rs'), path.join(dir, decl.name, 'mod.rs')];
  }
  return cands.filter((c) => pathsSet.has(c));
}

const TEST_DIR_RE = /^crates\/[^/]+\/(tests|benches|examples)\//;
// Test-named: under a `test`/`tests` directory, or a stem with a `test`/`tests` word (`tests_foo`, `foo_test_bar`).
const isTestNamed = (p) => /(^|\/)tests?\//.test(p) || /(^|_)tests?(_|$)/.test(path.basename(p, '.rs'));

// Returns { kinds: Map path->"prod"|"test", inline: Map path->count, cfgTargets: Set }.
// cfgTargets = files reached directly by a cfg(test) out-of-line mod decl.
function classifyAll(paths, readFn) {
  const pathsSet = new Set(paths);
  const scans = new Map();
  const scan = (p) => {
    if (!scans.has(p)) scans.set(p, scanMods(readFn(p)));
    return scans.get(p);
  };
  const testSet = new Set(paths.filter((p) => TEST_DIR_RE.test(p)));
  const cfgTargets = new Set();
  const mark = (t) => {
    if (testSet.has(t)) return;
    testSet.add(t);
    for (const d of scan(t).decls) for (const r of resolveMod(t, d, pathsSet)) mark(r);
  };
  for (const p of paths) {
    for (const d of scan(p).decls) {
      if (!d.cfgTest) continue;
      for (const t of resolveMod(p, d, pathsSet)) { cfgTargets.add(t); mark(t); }
    }
  }
  // children of files under tests/ etc. are test too
  for (const p of [...testSet]) for (const d of scan(p).decls) for (const r of resolveMod(p, d, pathsSet)) mark(r);
  const kinds = new Map();
  const inline = new Map();
  for (const p of paths) {
    kinds.set(p, testSet.has(p) ? 'test' : 'prod');
    inline.set(p, scan(p).inlineTestMods);
  }
  return { kinds, inline, cfgTargets };
}

module.exports = { rawLines, lex, scanMods, isCfgTest, resolveMod, isModRs, isTestNamed, classifyAll };
