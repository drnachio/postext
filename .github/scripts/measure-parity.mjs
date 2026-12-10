// Compares the layouts the release executables gave on each platform
// (.github/workflows/measure-parity.yml, #1941). Reads the `postext check
// --json` reports in <dir>, named <target>.<measure>.<book>.json, prints a
// Markdown report and exits 1 when HarfBuzz's layouts differ between
// platforms (Skia's are reported only). Where HarfBuzz's places differ and
// the dumps <target>.<book>.places.txt are there (POSTEXT_LAYOUT_DUMP), it
// prints the first entries that differ.
//
//   node .github/scripts/measure-parity.mjs <dir>
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = process.argv[2];
if (!dir) {
  console.error('usage: measure-parity.mjs <dir>');
  process.exit(2);
}

/** measure → book → target → { pages, lines, places } */
const runs = new Map();
const targets = new Set();
const missing = [];
for (const file of readdirSync(dir).filter((f) => f.endsWith('.json')).sort()) {
  const [target, measure, book] = file.replace(/\.json$/, '').split('.');
  targets.add(target);
  let layout;
  try {
    layout = JSON.parse(readFileSync(join(dir, file), 'utf8')).layout;
  } catch {
    layout = undefined;
  }
  if (!layout) {
    missing.push(file);
    continue;
  }
  if (layout.measure !== measure) missing.push(`${file} (measured with ${layout.measure})`);
  if (!runs.has(measure)) runs.set(measure, new Map());
  const books = runs.get(measure);
  if (!books.has(book)) books.set(book, new Map());
  books.get(book).set(target, layout);
}

const order = [...targets].sort();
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
let failed = missing.length > 0;
out.push('## Measure parity', '');
out.push('The same books laid out by the release executable of each platform. `lines`: every line\'s text, page and hyphen; `places`: also where each block and line stands, to 0.01 px.', '');
for (const measure of ['harfbuzz', 'skia']) {
  const books = runs.get(measure);
  if (!books) continue;
  out.push(`### ${measure === 'harfbuzz' ? 'HarfBuzz (must agree)' : 'Skia (reported only)'}`, '');
  out.push(`| Book | ${order.join(' | ')} | Same lines | Same places |`);
  out.push(`|---|${order.map(() => '---|').join('')}---|---|`);
  for (const [book, byTarget] of books) {
    const layouts = order.map((t) => byTarget.get(t));
    const present = layouts.filter(Boolean);
    const sameLines = present.length === order.length && new Set(present.map((l) => `${l.pages}/${l.lines}`)).size === 1;
    const samePlaces = sameLines && new Set(present.map((l) => l.places)).size === 1;
    if (measure === 'harfbuzz' && !(sameLines && samePlaces)) {
      failed = true;
      placeDifferences(book);
    }
    const cells = layouts.map((l) => (l ? `${l.pages} p · \`${l.lines.slice(0, 8)}\` · \`${l.places.slice(0, 8)}\`` : '—'));
    out.push(`| ${book} | ${cells.join(' | ')} | ${sameLines ? 'yes' : '**no**'} | ${samePlaces ? 'yes' : '**no**'} |`);
  }
  out.push('');
}
if (differences.length > 0) out.push('### Where HarfBuzz\'s places differ', '', ...differences);
if (missing.length > 0) out.push(`Reports without a layout: ${missing.join(', ')}`, '');
out.push(failed ? '**HarfBuzz layouts differ between platforms.**' : 'HarfBuzz layouts agree on every platform.');
console.log(out.join('\n'));
process.exit(failed ? 1 : 0);
