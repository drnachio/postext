/**
 * Writes src/hyphenation/patterns/<id>.ts from the TeX pattern files of the
 * hyph-utf8 package (https://github.com/hyphenation/tex-hyphen), for the
 * languages hypher's own packages do not carry or carry under another
 * licence (#1747):
 *
 *   node scripts/hyphenation-patterns.mjs <folder with hyph-ru.tex, hyph-uk.tex…>
 *
 * The pattern file's own notice is kept at the head of the module. The
 * patterns that hold a hyphen (TeX's way to keep a compound from breaking
 * after it) are left out: the engine divides the parts of a compound one by
 * one. Nothing else changes: the modules hold the same patterns, packed as
 * hypher reads them (by length, `_` for a word's edge).
 */
import fs from 'node:fs';
import path from 'node:path';

const FILES = { ru: 'hyph-ru', uk: 'hyph-uk', be: 'hyph-be', bg: 'hyph-bg', sr: 'hyph-sh-cyrl', mn: 'hyph-mn-cyrl' };
const from = process.argv[2];
const out = path.resolve(import.meta.dirname, '../src/hyphenation/patterns');
fs.mkdirSync(out, { recursive: true });

for (const [id, file] of Object.entries(FILES)) {
  const tex = fs.readFileSync(path.join(from, `${file}.tex`), 'utf8');
  const notice = [];
  for (const line of tex.split('\n')) {
    if (!line.startsWith('%')) break;
    if (/^% =====/.test(line) || /^% texlive:/.test(line)) break;
    notice.push(line.replace(/^% ?/, '').trimEnd());
  }
  const body = tex.replace(/%.*$/gm, '');
  const group = (name) => (body.match(new RegExp(`\\\\${name}\\s*\\{([^}]*)\\}`))?.[1] ?? '').split(/\s+/).filter(Boolean);
  const sizes = new Map();
  for (const p of group('patterns')) {
    if (p.includes('-')) continue;
    // An apostrophe is looked up as U+0027 whichever the text has.
    const packed = p.replaceAll('.', '_').replace(/[’ʼ]/g, "'");
    if (!sizes.has(packed.length)) sizes.set(packed.length, new Set());
    sizes.get(packed.length).add(packed);
  }
  const exceptions = group('hyphenation').map((w) => w.replaceAll('-', '‧'));
  const lines = [
    '/*',
    ...notice.map((l) => (` * ${l}`).trimEnd()),
    ' *',
    ` * Converted from ${file}.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.`,
    ' */',
    "import type { HyphenationLanguage } from 'hypher';",
    '',
    'const language: HyphenationLanguage = {',
    '  leftmin: 2,',
    '  rightmin: 2,',
    '  patterns: {',
    ...[...sizes.keys()].sort((a, b) => a - b).map((n) => `    ${n}: ${JSON.stringify([...sizes.get(n)].join(''))},`),
    '  },',
    ...(exceptions.length ? [`  exceptions: ${JSON.stringify(exceptions.join(', '))},`] : []),
    '};',
    '',
    'export default language;',
    '',
  ];
  fs.writeFileSync(path.join(out, `${id}.ts`), lines.join('\n'));
  console.log(id, [...sizes.values()].reduce((a, s) => a + s.size, 0), 'patterns', exceptions.length, 'exceptions');
}
