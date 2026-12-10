// Compares the layouts the release executables gave on each platform
// (.github/workflows/measure-parity.yml, #1941). Reads the `postext check
// --json` reports in <dir>, named <target>.<measure>.<book>.json, prints a
// Markdown report and exits 1 when HarfBuzz's layouts differ between
// platforms (Skia's are reported only).
//
//   node .github/scripts/measure-parity.mjs <dir>
import { readdirSync, readFileSync } from 'node:fs';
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
    if (measure === 'harfbuzz' && !(sameLines && samePlaces)) failed = true;
    const cells = layouts.map((l) => (l ? `${l.pages} p · \`${l.lines.slice(0, 8)}\` · \`${l.places.slice(0, 8)}\`` : '—'));
    out.push(`| ${book} | ${cells.join(' | ')} | ${sameLines ? 'yes' : '**no**'} | ${samePlaces ? 'yes' : '**no**'} |`);
  }
  out.push('');
}
if (missing.length > 0) out.push(`Reports without a layout: ${missing.join(', ')}`, '');
out.push(failed ? '**HarfBuzz layouts differ between platforms.**' : 'HarfBuzz layouts agree on every platform.');
console.log(out.join('\n'));
process.exit(failed ? 1 : 0);
