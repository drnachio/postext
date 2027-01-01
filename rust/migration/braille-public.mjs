// Compare the synchronous public API across two unpacked npm packages.
// No bundled copy of the older translator is required by the consumer.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

async function api(path, version) {
  const pkg = JSON.parse(readFileSync(resolve(path, 'package.json'), 'utf8'));
  assert.equal(pkg.name, 'postext');
  assert.equal(pkg.version, version);
  return import(pathToFileURL(resolve(path, pkg.exports['./braille'].default)));
}
const [prior, installed] = process.argv.slice(2);
assert.ok(prior && installed, 'usage: node braille-public.mjs ORIGINAL_PACKAGE NEW_PACKAGE');
const [before, after] = await Promise.all([api(prior, '1.149.1'), api(installed, '2.0.0')]);
assert.deepEqual([...Object.keys(before), 'renderToPef'].sort(), Object.keys(after).sort());
const tested = { normalize: 0, wrap: 0, numbers: 0, translations: 0, reviewed: 0 };

const prints = [
  'a', 'b', 'L', 'foo', 'foo-bar', 'ABCd', '3', '14:09', 'the', 'aí', 'à', 'café', 'e\u0301', '☃@ä☃',
  'π', '𐐀', 'ß', 'éçØ', '…', '©', 'Θ', '🀄', '\u2000\u2001', '3.14', '"Music"', '../', '¡sí!', '⌘', 'a\uFE0F', '@2022', '⠗',
];
const edges = [
  '\r', ' ', '\t', '\n', '\u202f', '\u00a0', '\u0085', '\u200b', '\u2060', '\u00ad',
  '\ufffc', '\ufeff', '‐', '‑', '\u2028', '“', '\uFFFD', '\uFE0F',
];
for (const a of edges) for (const b of edges) for (const text of prints.slice(0, 14)) {
  const source = a + text + a + b + 'e\u0301' + b;
  assert.equal(after.normalizeForBraille(source), before.normalizeForBraille(source), JSON.stringify(source));
  tested.normalize++;
}
for (const width of [2, 3, 7, 10, 44, 100, 111]) {
  const columns = new Set([1, Math.floor(width / 2), width - 1, width]);
  for (const first of columns) for (const more of columns) {
    for (const length of [0, 1, 2, 4, 8, 103, 288]) for (const end of ['', '⠤', '⠱⠦']) {
      const content = (length % 2 ? '⠀' : '') + '⠖'.repeat(length) + '⠀⠀⠸⠳⠀' + '⠝'.repeat(length * 2) + '⠀⠀';
      const args = [content, width, first, more, end];
      assert.deepEqual(after.wrapCells(...args), before.wrapCells(...args), JSON.stringify(args));
      tested.wrap++;
    }
  }
}

function translate(api, { code, grade, text, cells, mark, custom }) {
  const pieces = [{ text: 'e\u0301 ' }, { text, ...mark }, { cells }, { text: ' sample ‘hi’ ' }, { text: '@ä☃©' }];
  const events = [];
  let table = api.BRAILLE_TABLES[code];
  if (custom) {
    table = structuredClone(table);
    table.letters.e = '⠯';
    table.capital = '⠹⠌';
    table.digits[3] = '⠪';
    delete table.punctuation['@'];
    table.emphasis = api.BRAILLE_TABLES.ueb.emphasis;
  }
  const value = api.translatePieces(pieces, { table, grade, report: {
    untranslated: c => events.push(['untranslated', c]), borrowed: c => events.push(['borrowed', c]),
    accent: c => events.push(['accent', c]),
  } });
  return { value, events };
}

// CBFU §§1.2 and 1.3. Keep the continuation digits and slash literal.
// A caller can replace the digit 3, so match only the unchanged suffix.
const french = new Map([
  ['14:09', ['3,#[', '3#[']], ['3.14', ['4,*?', '4*?']], ['../', ['44_/', '44/']],
]);
function check(input) {
  const old = translate(before, input);
  const actual = translate(after, input);
  const correction = input.code === 'fr' && french.get(input.text);
  if (correction) {
    const [was, now] = correction.map(signs => before.asciiBraille(signs));
    assert.equal(old.value.split(was).length, 2, JSON.stringify(input));
    old.value = old.value.replace(was, now);
    if (input.text === '../') assert.deepEqual(old.events.shift(), ['borrowed', '/']);
    tested.reviewed++;
  }
  assert.deepEqual(actual, old, JSON.stringify(input));
  tested.translations++;
}

for (const code of ['ueb', 'es', 'fr']) {
  for (const n of [0, 3, -178, 2.1, 100, 225, 12.34, NaN, 999999999]) {
    assert.equal(after.brailleNumber(n, after.BRAILLE_TABLES[code]), before.brailleNumber(n, before.BRAILLE_TABLES[code]));
    tested.numbers++;
  }
  for (const grade of [1, 2]) for (const text of prints) for (const cells of ['', '⠔⠔', '⠜⠀⠰', '⠟ ', '⢁']) {
    for (const mark of [{}, { italic: true }, { bold: true }, { italic: true, bold: true }]) {
      for (const custom of [false, true]) check({ code, grade, text, cells, mark, custom });
    }
  }
}
assert.equal(tested.reviewed, 240);
console.log(tested);
