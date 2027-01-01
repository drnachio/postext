// Run from the installed tarball. The browser case has only fetch and
// imports this subpath first. A local file cannot rescue a missing await.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const browser = process.argv.includes('--browser');
const assets = [];
const entry = import.meta.resolve('postext/braille');
assert.ok(entry.endsWith(browser ? '/braille/browser.js' : '/braille/index.js'), entry);
if (browser) globalThis.process = undefined;
globalThis.fetch = async url => {
  assert.ok(browser, 'Node should work offline');
  const path = fileURLToPath(url);
  assert.match(path, /[/\\]postext\.wasm$/);
  assets.push(path);
  return new Response(readFileSync(path), { headers: { 'Content-Type': 'application/wasm' } });
};

const { BRAILLE_TABLES: tables, translateText, translatePieces, wrapCells, brailleNumber,
  normalizeForBraille, brailleAscii, renderToBrf } = await import('postext/braille');
const es = { grade: 1, table: tables.es };
const fr = { grade: 1, table: tables.fr };
assert.equal(brailleAscii(translateText('234ae', es)), '#BCD"A"E');
assert.equal(brailleAscii(translateText('cæcum Æ', fr)), 'C>CUM .>');
assert.equal(brailleAscii(tables.fr.letters.æ + tables.fr.punctuation['/']), '>/');
assert.equal(normalizeForBraille('\t e\u0301\u00ad‐\ufffc‑\n \u200b'), ' é-- ');
assert.equal(brailleAscii(brailleNumber(42, tables.ueb)), '#DB');
assert.deepEqual(wrapCells('⠁⠃⠉⠙⠑⠋', 5, 2, 3, '⠤'), ['⠀⠁⠃⠉⠤','⠀⠀⠙⠑⠋']);
assert.deepEqual(wrapCells('⠁'.repeat(112), 112, 1, 1, '⠤'), ['⠁'.repeat(112)]);
const notices = [];
const report = {
  untranslated(ch) {
    notices.push(['missing', ch]);
    assert.equal(translateText('a', es), '⠁');
  },
  borrowed(ch) { notices.push(['sign', ch]); },
  accent(ch) { notices.push(['accent', ch]); },
};
const parts = [{ text: '234a' }, { text: 'e☃@øä☃' }, { cells: '⠹⠀⠼' }];
const text = translatePieces(parts, { ...es, report });
assert.match(text, /^⠼⠃⠉⠙⠐⠁⠐⠑.*⠹⠀⠼$/);
assert.deepEqual(notices, [['missing','☃'],['sign','@'],['missing','ø'],['accent','ä'],['missing','☃']]);
assert.equal(translatePieces(parts, es), text);
assert.equal(translatePieces([{text:'th',italic:true},{text:'e',italic:true}], {grade:2,table:tables.ueb}), '⠨⠂⠮');
const table = structuredClone(tables.ueb);
table.letters.a = '⠁⠃';
delete table.capitalWord;
assert.equal(translateText('aa AA', { table, grade: 1 }), '⠁⠃⠁⠃⠀⠠⠁⠃⠠⠁⠃');
const a = tables.ueb.letters.a;
try {
  tables.ueb.letters.a = '⠿';
  assert.equal(translateText('a', { table: tables.ueb, grade: 1 }), '⠿');
} finally {
  tables.ueb.letters.a = a;
}
assert.equal(translateText('a', { table: tables.ueb, grade: 1 }), '⠁');
assert.throws(() => translateText('☃', { ...es, report: { untranslated() { throw new Error('stop'); } } }), /stop/);
for (const [options, markdown] of [[es, 'b1d4'], [fr, 'ÉTÉ! 31/12/2003']]) {
  const block = await renderToBrf({ chapters: [{ id: 'one', markdown }], braille: { code: options.table.id, grade: 1 } });
  assert.ok(block.brf.includes(brailleAscii(translateText(markdown, options))), block.brf);
}
await import('postext/word');
assert.equal(assets.length, browser ? 1 : 0);
console.log(browser ? 'Browser condition, one shared binary' : 'Node offline', '— text, callbacks, custom tables, wrapping and book rows agree');
