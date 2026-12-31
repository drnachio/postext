// Standalone HTML as published from Books. Source and fonts come from
// the offline recording. The worker knows only its installed package.
//   node html.mjs --installed DIR --save DIR [--flow] [EDITION ...]
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { select } from './coverage.mjs';
import { installed } from './installed.mjs';
import { root, work, writeModules } from './modules.mjs';
import { recordedFace } from './replay.mjs';

const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  installed: { type: 'string' }, save: { type: 'string' }, flow: { type: 'boolean' },
} });
if (!values.save) throw new Error('Supply --save DIR');
mkdirSync(values.save, { recursive: true });
await writeModules();
const { open, editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const { withHyphenationLocale } = await load('postext-sandbox', 'controls/language/hyphenation');
const { withConditionsOutput } = await load('postext-sandbox', 'book/conditionsOutput');
const { composeBookMemo } = await load('postext-sandbox', 'book/compose');
const pkg = values.installed ? resolve(values.installed) : join(root, 'packages/postext');
const names = select(editions(), positionals);
const totals = { books: 0, files: 0, failed: [] };
for (const name of names) {
  const { handle, fresh, finish } = await installed(pkg);
  try {
    await fresh();
    const recorded = JSON.parse(gunzipSync(readFileSync(join(work, 'cases', name, 'cases.json.gz'))));
    await handle.registerFonts(recorded.faces.map(({ file, before, ...f }) => ({ ...f, buffer: recordedFace(work, file) })));
    const book = await open(name);
    const { chapters, resources, locale, start } = book;
    const config = withConditionsOutput(withHyphenationLocale(book.config, locale), 'html');
    const posters = new Set(resources.flatMap(r => [r.svg?.fileId, r.bitmap?.fileId, r.video?.poster?.fileId]).filter(Boolean));
    const resourceBytes = new Map(book.blobs.filter(b => posters.has(b.fileId)).map(({ fileId, bytes }) => [fileId, new Uint8Array(bytes)]));
    const source = {
      chapters: chapters.map(({ id, title }) => ({ id, title, markdown: composeBookMemo(chapters, id).markdown })),
      resources, start,
    };
    const redistributableFamilies = recorded.faces.map(f => f.family)
      .filter(f => !(config.customFonts ?? []).some(custom => custom.name === f && custom.redistributable === false));
    const variants = Object.keys(config.conditions?.variants ?? {});
    const active = variants.indexOf(config.conditions?.active);
    if (active > 0) variants.unshift(...variants.splice(active, 1));
    for (const versions of variants.length > 1 ? [undefined, variants] : [undefined]) {
      const format = values.flow ? 'html-flow' : 'html';
      const path = join(values.save, name + (versions ? '.versions' : '') + (values.flow ? '.flow' : ''));
      const composed = [];
      const begin = performance.now();
      const file = await handle.publish({
        format, source, versions, config, resourceBytes, metadata: { title: name, language: locale }, redistributableFamilies,
      }, { onComposed: p => composed.push(p.pages) });
      const ms = performance.now() - begin;
      assert.equal(composed.length, versions?.length ?? 1);
      assert.equal(file.pages, composed[0]);
      assert.equal(file.document, undefined);
      const codes = [...new Set(file.exportDiagnostics.map(d => d.code))];
      const row = { name, format, length: file.bytes.length, versions, composed, ms, codes };
      writeFileSync(path + '.json', JSON.stringify({ ...row, warnings: file.exportDiagnostics }));
      writeFileSync(path + '.html', file.bytes);
      console.log(JSON.stringify(row));
      totals.files++;
    }
    totals.books++;
  } catch (e) {
    console.error(name, e.stack);
    totals.failed.push(name);
  } finally { await finish(); }
}
console.log(JSON.stringify(totals));
if (totals.failed.length) process.exitCode = 1;
