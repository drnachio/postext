// Source to an InDesign delivery through a clean worker for each edition.
//   node idml.mjs --installed DIR --save DIR [--linked] [--frames]
//     [--active] [--reopen] [EDITION ...]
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
  installed: { type: 'string' }, save: { type: 'string' }, linked: { type: 'boolean' },
  frames: { type: 'boolean' }, active: { type: 'boolean' }, reopen: { type: 'boolean' },
} });
if (!values.save) throw new Error('Supply --save DIR');
mkdirSync(values.save, { recursive: true });
await writeModules();
const { readIdml, readFontFace } = await import('../../../packages/postext-idml/dist/index.js');
const { open, editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const { withHyphenationLocale } = await load('postext-sandbox', 'controls/language/hyphenation');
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
    const config = withHyphenationLocale(book.config, locale);
    const resourceBytes = new Map(book.blobs.map(({ fileId, bytes }) => [fileId, new Uint8Array(bytes)]));
    const source = {
      chapters: chapters.map(({ id, title }) => ({ id, title, markdown: composeBookMemo(chapters, id).markdown })),
      resources, start,
    };
    const redistributableFamilies = recorded.faces.map(f => f.family)
      .filter(f => !(config.customFonts ?? []).some(custom => custom.name === f && custom.redistributable === false));
    const settings = {
      images: values.linked ? 'link' : 'embed', text: values.frames ? 'frames' : 'thread',
      lineBreaks: values.frames ? 'reflow' : 'keep', spreads: values.frames ? 'single' : 'auto', originals: true,
    };
    const begin = performance.now();
    const file = await handle.publish({
      format: 'idml', source, config, resourceBytes, metadata: { title: name, language: locale },
      idml: settings, conditions: values.active ? 'active' : 'all', redistributableFamilies, embedFonts: !!values.linked,
    });
    const ms = performance.now() - begin;
    assert.equal(file.document, undefined);
    const dir = join(values.save, name);
    mkdirSync(dir);
    writeFileSync(join(dir, 'book.idml'), file.bytes);
    const row = { name, conditions: values.active ? 'active' : 'all', pages: file.pages, length: file.bytes.length, links: 0, fonts: 0, ms };
    for (const { name: path, bytes, size } of file.companions) {
      assert.ok(values.linked);
      const [folder, base, ...extra] = path.split('/');
      assert.ok((folder === 'Links' || folder === 'Document fonts') && !extra.length && base && !['.', '..'].includes(base));
      assert.equal(bytes.length, size);
      mkdirSync(join(dir, folder), { recursive: true });
      writeFileSync(join(dir, path), bytes, { flag: 'wx' });
      if (folder === 'Document fonts') {
        const face = readFontFace(path, bytes);
        assert.equal(face.unusable, undefined, path);
        assert.equal(face.restricted, false, path);
        row.fonts++;
      } else row.links++;
    }
    const warnings = file.exportDiagnostics;
    row.codes = [...new Set(warnings.map(w => w.code))];
    writeFileSync(join(dir, 'report.json'), JSON.stringify({ ...row, warnings, settings }));
    if (values.reopen) {
      const doc = readIdml(file.bytes);
      const pages = doc.spreads.reduce((n, spread) => n + spread.pages.length, 0);
      assert.equal(pages, file.pages);
      row.stories = doc.stories.size;
      row.readWarnings = [...new Set(doc.warnings.map(w => w.code))];
    }
    console.log(JSON.stringify(row));
    totals.files++;
    totals.books++;
  } catch (e) {
    console.error(name, e.stack);
    totals.failed.push(name);
  } finally { await finish(); }
}
console.log(JSON.stringify(totals));
if (totals.failed.length) process.exitCode = 1;
