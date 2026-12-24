'use strict';
// Shared T1 gate result contract for Node gate scripts (ADR-010); mirrors gate-lib.sh.
// Last stdout line "T1-GATE <gate> <VERDICT> [check] [detail]"; exit 0 PASS/WARN, 1 FAIL, 2 ERROR,
// 3 SCOPE-SKIP (readers t1-evidence and t1-macos-status only: the gates did not run, non-code change).
const fs = require('fs');

function ghEscape(text) {
  return String(text).replace(/::/g, ':\u200B:');
}

// One safe line for untrusted text, such as a file name. ghEscape alone lets a newline forge a marker.
// Same output as esc_path (change-base.sh).
function escName(text) {
  return ghEscape(String(text)
    .replace(/[\u0000-\u001f\u007f]/g, (c) => `\\x${c.charCodeAt(0).toString(16).padStart(2, '0')}`)
    .replace(/[\u0080-\u009f\u2028\u2029]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`));
}

const oneLine = (text, max = 300) => escName(text).slice(0, max);

// Untrusted text for a Markdown summary: inert code text that cannot break a table row.
const codeText = (text) => `\`${oneLine(text).replace(/[`|]/g, '?')}\``;

// Append to the run summary. Local runs have none; a write failure is only a warning.
function appendSummary(lines) {
  const file = process.env.GITHUB_STEP_SUMMARY;
  if (!file) return;
  try {
    fs.appendFileSync(file, `${lines.join('\n')}\n`);
  } catch (e) {
    console.log(`warning: run summary not written: ${oneLine(e.message)}`);
  }
}

function line(gate, verdict, parts) {
  const rest = parts.filter((p) => p !== undefined && p !== null && p !== '').join(' ');
  return rest ? `T1-GATE ${gate} ${verdict} ${rest}` : `T1-GATE ${gate} ${verdict}`;
}

function finish(gate, verdict, code, parts) {
  process.stdout.write(line(gate, verdict, parts) + '\n');
  process.exit(code);
}

const pass = (gate, ...parts) => finish(gate, 'PASS', 0, parts);
const warn = (gate, ...parts) => finish(gate, 'WARN', 0, parts);
const fail = (gate, ...parts) => finish(gate, 'FAIL', 1, parts);
const error = (gate, ...parts) => finish(gate, 'ERROR', 2, parts);
const scopeSkip = (gate, ...parts) => finish(gate, 'SCOPE-SKIP', 3, parts);

module.exports = { pass, warn, fail, error, scopeSkip, ghEscape, escName, oneLine, codeText, appendSummary, line };
