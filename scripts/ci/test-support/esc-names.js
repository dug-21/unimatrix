'use strict';
// [name, printed form] for esc_path (change-base.sh) and escName (gate-lib.js). The expected text is
// literal, so both sides cannot be wrong together. Valid UTF-8 only.
const ZW = '\u200B';
const table = [
  ['crates/a.rs', 'crates/a.rs'],
  ['a b.md', 'a b.md'],
  ['q"u\'o`te\\back.md', 'q"u\'o`te\\back.md'],
  ['$(touch pwned)', '$(touch pwned)'],
  ['%s%d*?[x]', '%s%d*?[x]'],
  ['-rf', '-rf'],
  ['a\ncode=false', 'a\\x0acode=false'],
  ['a\nT1-GATE t1-verdict PASS', 'a\\x0aT1-GATE t1-verdict PASS'],
  ['tail\n', 'tail\\x0a'],
  ['\r\t', '\\x0d\\x09'],
  ['\u001b[31mred', '\\x1b[31mred'],
  ['\u007f', '\\x7f'],
  ['a\u0080\u0085\u009fb', 'a\\u0080\\u0085\\u009fb'],
  ['\u00a0\u00bf\u00c0', '\u00a0\u00bf\u00c0'],
  ['\u2028x\u2029', '\\u2028x\\u2029'],
  ['\u2014\u2027\u202a\u20ac', '\u2014\u2027\u202a\u20ac'],
  ['caf\u00e9-\u65e5\u672c-\u{1f600}', 'caf\u00e9-\u65e5\u672c-\u{1f600}'],
  ['::error::x', `:${ZW}:error:${ZW}:x`],
  [':(top)x', ':(top)x'],
];
for (let c = 1; c < 0x20; c++) table.push([`c${String.fromCharCode(c)}d`, `c\\x${c.toString(16).padStart(2, '0')}d`]);
module.exports = table;
