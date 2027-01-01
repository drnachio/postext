// Check the public merge separately from word-read.mjs, which also compares
// the styling and the complete OOXML reader model. Use documents revised
// independently by word-edits.py, including the ones written by 1.x.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const from = createRequire(process.env.WORD_CONSUMER || new URL('../../packages/postext-cli/package.json', import.meta.url));
const word = await import(pathToFileURL(from.resolve('postext/word')).href);
const { unzipSync, zipSync, strFromU8, strToU8 } = createRequire(new URL('../../packages/postext-idml/package.json', import.meta.url))('fflate');

function removeMap(bytes) {
  const files = unzipSync(bytes);
  for (const name of Object.keys(files)) {
    if (name.startsWith('customXml/')) delete files[name];
  }
  for (const name of ['[Content_Types].xml', 'word/_rels/document.xml.rels']) {
    const xml = strFromU8(files[name]);
    const stripped = xml.replace(/<(?:Override|Relationship)\b[^>]*\/customXml\/[^>]*\/>/g, '');
    assert.notEqual(stripped, xml, name);
    files[name] = strToU8(stripped);
  }
  return zipSync(files, { level: 0 });
}

// #2842. With no marks left, a chapter name cannot identify the book.
// The original digest still identifies a renamed, unchanged manuscript.
async function checkUnmarked() {
  const book = (id, markdown) => ({ chapters: [{ id, markdown }], config: {}, resources: [] });
  const source = 'Back on the far shore.\n\nThe tale ends here.\n';
  const original = book('chapter.md', source);
  const files = unzipSync(removeMap(await word.semanticDocx({ ...original, design: 'plain' })));
  const story = 'word/document.xml';
  const marked = strFromU8(files[story]);
  const unmarked = marked.replace(/<w:bookmark(?:Start|End)\b[^>]*\/>/g, '');
  assert.notEqual(marked, unmarked);
  assert.ok(unmarked.includes('far shore'));
  files[story] = strToU8(unmarked.replace('far shore', 'green island'));
  const bytes = zipSync(files, { level: 0 });
  assert.equal(word.isExportedDocx(bytes), false);
  assert.equal(word.exportMapLost(bytes), true);
  for (const id of ['chapter.md', 'other.md']) {
    const other = book(id, 'Three cheers for the new year.\n');
    assert.equal(await word.rebuildExportMap(bytes, other), undefined);
    const target = book(id, source);
    const rebuilt = await word.rebuildExportMap(bytes, target);
    assert.ok(rebuilt);
    const result = word.applyDocxEdits(bytes, target, { rebuilt });
    assert.deepEqual(result.chapters, target.chapters);
    assert.equal(result.changed, false);
  }
}

await checkUnmarked();

for (const dir of process.argv.slice(2)) {
  const cases = readFileSync(join(dir, 'cases.ndjson'), 'utf8').trim().split('\n');
  const results = { intact: 0, rebuilt: 0 };
  for (const line of cases) {
    const { id, expected, chapters, config, resources, title, author, date } = JSON.parse(line);
    const target = { chapters, config, resources, title, author, date };
    const original = new Uint8Array(readFileSync(join(dir, id + '.docx')));
    assert.ok(word.isExportedDocx(original), id);
    assert.ok(expected && expected.some((c, i) => c.markdown !== chapters[i].markdown), id);
    for (const key of ['intact', 'rebuilt']) {
      const bytes = key === 'intact' ? original : removeMap(original);
      const rebuilt = await word.rebuildExportMap(bytes, target);
      assert.equal(Boolean(rebuilt), key === 'rebuilt', id + ' ' + key);
      const result = word.applyDocxEdits(bytes, target, rebuilt ? { rebuilt } : {});
      assert.deepEqual(result.chapters, expected, id + ' ' + key);
      assert.ok(result.edits.length && result.edits.every(e => e.status === 'applied'), id);
      results[key]++;
    }
  }
  console.log(JSON.stringify({ dir, ...results }));
}
assert.ok(process.argv.length > 2, 'Pass the revised/host and revised/candidate directories');
