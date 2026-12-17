/**
 * Writes src/hyphenation/patterns/<id>.ts (the Cyrillic languages, #1747),
 * src/hyphenation/patterns/latin/<id>.ts (the Latin-script languages,
 * #1965) and src/hyphenation/patterns/indic/<id>.ts (the Indic languages,
 * #2014) from the TeX pattern files of the hyph-utf8 package
 * (https://github.com/hyphenation/tex-hyphen), for the languages hypher's
 * own packages do not carry or carry under another licence:
 *
 *   node scripts/hyphenation-patterns.mjs <folder with hyph-ru.tex, hyph-pl.tex…>
 *
 * Only files that grant a permissive licence ship (MIT, LPPL, the Unlicense,
 * public domain, or a plain "may be freely distributed" notice). Left out,
 * as their own headers read (#1965):
 *
 *   hyph-cs.tex   Czech       GPL 2 or later only
 *   hyph-hu.tex   Hungarian   MPL 1.1, GPL 2 or LGPL 2.1
 *   hyph-lv.tex   Latvian     LGPL or GPL
 *   hyph-ro.tex   Romanian    no licence at all ("text: [None]")
 *
 * The pattern file's own notice is kept at the head of the module, and the
 * least letters before and after a break are the file's own
 * (`hyphenmins: typesetting`), two where it names none (the Indic files
 * name only those their patterns were generated with). The patterns that hold a hyphen (TeX's way
 * to keep a compound from breaking after it) are left out: the engine
 * divides the parts of a compound one by one. A file that loads another
 * (`\input hyph-no.tex`, Bokmål and Nynorsk) imports that file's module and
 * adds its own exceptions. Nothing else changes: the modules hold the same
 * patterns, front-coded in UTF-16 code-unit order and raw-deflate-compressed
 * (zlib level 9) as UTF-8 TeX patterns (`_` for a word's edge), inflated on
 * first use (#2190, #2361).
 */
import fs from 'node:fs';
import path from 'node:path';
import { deflateRawSync } from 'node:zlib';

/** Front-codes UTF-8 TeX patterns sorted in UTF-16 code-unit order (#2361):
 *  each record starts with a 1-byte prefix length `k` in `0x00..0x1f`
 *  (UTF-16 code units shared with the previous pattern, never splitting a
 *  surrogate pair) followed by the suffix characters (all `>= 0x20`). */
function frontCodePatterns(patterns) {
  const sorted = [...patterns].sort();
  const parts = new Array(sorted.length);
  let prev = '';
  for (let i = 0; i < sorted.length; i++) {
    const s = sorted[i];
    for (let j = 0; j < s.length; j++) {
      if (s.charCodeAt(j) < 0x20) {
        throw new Error(`Pattern contains control byte < 0x20: ${JSON.stringify(s)}`);
      }
    }
    let k = 0;
    const lim = Math.min(prev.length, s.length, 31);
    while (k < lim && prev.charCodeAt(k) === s.charCodeAt(k)) k++;
    if (k > 0 && k < s.length && (s.charCodeAt(k) & 0xfc00) === 0xdc00) k--;
    parts[i] = String.fromCharCode(k) + s.slice(k);
    prev = s;
  }
  return parts.join('');
}

/** Module id → [TeX file, folder under patterns/]. */
const FILES = {
  ru: ['hyph-ru', '.'], uk: ['hyph-uk', '.'], be: ['hyph-be', '.'], bg: ['hyph-bg', '.'], sr: ['hyph-sh-cyrl', '.'], mn: ['hyph-mn-cyrl', '.'],
  af: ['hyph-af', 'latin'], cy: ['hyph-cy', 'latin'], da: ['hyph-da', 'latin'], enGb: ['hyph-en-gb', 'latin'],
  et: ['hyph-et', 'latin'], eu: ['hyph-eu', 'latin'], fi: ['hyph-fi', 'latin'], ga: ['hyph-ga', 'latin'],
  gl: ['hyph-gl', 'latin'], hr: ['hyph-hr', 'latin'], is: ['hyph-is', 'latin'], la: ['hyph-la', 'latin'],
  lt: ['hyph-lt', 'latin'], no: ['hyph-no', 'latin'], nb: ['hyph-nb', 'latin'], nn: ['hyph-nn', 'latin'],
  pl: ['hyph-pl', 'latin'], sk: ['hyph-sk', 'latin'], sl: ['hyph-sl', 'latin'], srLatn: ['hyph-sh-latn', 'latin'],
  sv: ['hyph-sv', 'latin'], tr: ['hyph-tr', 'latin'],
  // The Indic languages (#2014): Santhosh Thottingal's patterns, MIT.
  hi: ['hyph-hi', 'indic'], mr: ['hyph-mr', 'indic'], bn: ['hyph-bn', 'indic'], as: ['hyph-as', 'indic'],
  pa: ['hyph-pa', 'indic'], gu: ['hyph-gu', 'indic'], or: ['hyph-or', 'indic'], ta: ['hyph-ta', 'indic'],
  te: ['hyph-te', 'indic'], kn: ['hyph-kn', 'indic'], ml: ['hyph-ml', 'indic'],
};
const from = process.argv[2];
const root = path.resolve(import.meta.dirname, '../src/hyphenation/patterns');
const only = process.argv.slice(3);

for (const [id, [file, dir]] of Object.entries(FILES)) {
  if (only.length && !only.includes(id)) continue;
  const texPath = path.join(from, `${file}.tex`);
  if (!fs.existsSync(texPath)) continue;
  const tex = fs.readFileSync(texPath, 'utf8');
  const notice = [];
  for (const line of tex.split('\n')) {
    if (!line.startsWith('%')) break;
    if (/^% =====/.test(line) || /^% texlive:/.test(line)) break;
    notice.push(line.replace(/^% ?/, '').trimEnd());
  }
  const header = notice.join('\n');
  const mins = header.match(/typesetting:\s*\n\s*left:\s*(\d+)[^\n]*\n\s*right:\s*(\d+)/);
  const [leftmin, rightmin] = mins ? [Number(mins[1]), Number(mins[2])] : [2, 2];
  const body = tex.replace(/%.*$/gm, '');
  const group = (name) => (body.match(new RegExp(`\\\\${name}\\s*\\{([^}]*)\\}`))?.[1] ?? '').split(/\s+/).filter(Boolean);
  const base = body.match(/\\input\s+hyph-([a-z-]+)\.tex/)?.[1];
  const sizes = new Map();
  for (const p of group('patterns')) {
    if (p.includes('-')) continue;
    // An apostrophe is looked up as U+0027 whichever the text has.
    const packed = p.replaceAll('.', '_').replace(/[’ʼ]/g, "'");
    if (!sizes.has(packed.length)) sizes.set(packed.length, new Set());
    sizes.get(packed.length).add(packed);
  }
  const exceptions = group('hyphenation').map((w) => w.replaceAll('-', '‧'));
  const head = [
    '/*',
    ...notice.map((l) => (` * ${l}`).trimEnd()),
    ' *',
    ` * Converted from ${file}.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.`,
    ' */',
  ];
  const liangImport = dir === '.' ? '../liang.js' : '../../liang.js';
  const allPatterns = [...sizes.values()].flatMap((set) => [...set]);
  const compressed = deflateRawSync(Buffer.from(frontCodePatterns(allPatterns), 'utf8'), { level: 9 }).toString('base64');
  const lines = base
    ? [
      ...head,
      `import type { HyphenationLanguage } from '${liangImport}';`,
      `import patterns from './${base}.js';`,
      '',
      'const language: HyphenationLanguage = {',
      '  ...patterns,',
      `  leftmin: ${leftmin},`,
      `  rightmin: ${rightmin},`,
      ...(exceptions.length ? [`  exceptions: [patterns.exceptions, ${JSON.stringify(exceptions.join(', '))}].filter(Boolean).join(', '),`] : []),
      '};',
      '',
      'export default language;',
      '',
    ]
    : [
      ...head,
      `import type { HyphenationLanguage } from '${liangImport}';`,
      '',
      'const language: HyphenationLanguage = {',
      `  leftmin: ${leftmin},`,
      `  rightmin: ${rightmin},`,
      `  compressed: ${JSON.stringify(compressed)},`,
      ...(exceptions.length ? [`  exceptions: ${JSON.stringify(exceptions.join(', '))},`] : []),
      '};',
      '',
      'export default language;',
      '',
    ];
  const out = path.join(root, dir);
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, `${id}.ts`), lines.join('\n'));
  console.log(id, `${leftmin}/${rightmin}`, [...sizes.values()].reduce((a, s) => a + s.size, 0), 'patterns', exceptions.length, 'exceptions');
}
