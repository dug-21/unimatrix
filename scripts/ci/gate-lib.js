'use strict';
// Shared T1 gate result contract for Node gate scripts (ADR-010); mirrors gate-lib.sh.
// Last stdout line "T1-GATE <gate> <VERDICT> [check] [detail]"; exit 0 PASS/WARN, 1 FAIL, 2 ERROR.

function ghEscape(text) {
  return String(text).replace(/::/g, ':\u200B:');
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

module.exports = { pass, warn, fail, error, ghEscape, line };
