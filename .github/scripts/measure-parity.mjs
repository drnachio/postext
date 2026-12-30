// Compare the native layout digests of each release target (#1941).
// node .github/scripts/measure-parity.mjs <dir>
import { PLATFORMS } from '../../packages/postext-cli/scripts/targets.mjs';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = process.argv[2];
if (!dir) {
  console.error('usage: measure-parity.mjs <dir>');
  process.exit(2);
}

const order = PLATFORMS.map((target) => target.name).sort();
const books = ['don-quijote', 'paradise-lost', 'openstax-fisica', 'alf-layla', 'kokoro'];
const missing = [];
function report(book, target) {
  const file = `${target}.harfbuzz.${book}.json`;
  try {
    const { engine, layout } = JSON.parse(readFileSync(join(dir, file), 'utf8'));
    const digest = (s) => typeof s === 'string' && /^[a-f0-9]{16}$/.test(s);
    if (engine === 'native' && layout?.measure === 'harfbuzz' && Number.isSafeInteger(layout.pages)
        && layout.pages > 0 && digest(layout.lines) && digest(layout.places)) return layout;
  } catch {
    // Report all the missing or invalid combinations together.
  }
  missing.push(file);
  return undefined;
}

const out = [];
const differences = [];

/** The first entries of the places dumps of `book` that differ from the
 *  first platform's. */
function placeDifferences(book) {
  const dumps = order.map((t) => join(dir, `${t}.${book}.places.txt`)).filter((f) => existsSync(f));
  if (dumps.length < 2) return;
  const [first, ...rest] = dumps.map((f) => readFileSync(f, 'utf8').split('\n'));
  const [firstName, ...restNames] = dumps.map((f) => f.split('/').pop().split('.')[0]);
  differences.push(`#### ${book}`, '', '```');
  rest.forEach((lines, k) => {
    let shown = 0;
    for (let i = 0; i < Math.max(first.length, lines.length) && shown < 6; i++) {
      if (first[i] === lines[i]) continue;
      differences.push(`${firstName} #${i}: ${first[i] ?? '(none)'}`, `${restNames[k]} #${i}: ${lines[i] ?? '(none)'}`);
      shown++;
    }
    const count = lines.filter((l, i) => l !== first[i]).length;
    differences.push(`${restNames[k]}: ${count} entries differ from ${firstName}`, '');
  });
  differences.push('```', '');
}
let failed = false;
out.push('## Native layout parity', '');
out.push('The line digest includes text, page and hyphenation. The placement digest also covers block and line coordinates to 0.01 px.', '');
out.push(`| Book | ${order.join(' | ')} | Same lines | Same places |`);
out.push(`|---|${order.map(() => '---|').join('')}---|---|`);
for (const book of books) {
  const layouts = order.map((t) => report(book, t));
  const present = layouts.filter(Boolean);
  const sameLines = present.length === order.length && new Set(present.map((l) => `${l.pages}/${l.lines}`)).size === 1;
  const samePlaces = sameLines && new Set(present.map((l) => l.places)).size === 1;
  if (!samePlaces) {
    failed = true;
    placeDifferences(book);
  }
  const cells = layouts.map((l) => (l ? `${l.pages} p · \`${l.lines.slice(0, 8)}\` · \`${l.places.slice(0, 8)}\`` : '—'));
  out.push(`| ${book} | ${cells.join(' | ')} | ${sameLines ? 'yes' : '**no**'} | ${samePlaces ? 'yes' : '**no**'} |`);
}
out.push('');
if (differences.length > 0) out.push('### Where HarfBuzz\'s places differ', '', ...differences);
if (missing.length > 0) out.push(`Missing or invalid native reports: ${missing.join(', ')}`, '');
out.push(failed ? '**Native parity is incomplete or failed.**' : 'HarfBuzz layouts agree on every platform.');
console.log(out.join('\n'));
process.exit(failed ? 1 : 0);
