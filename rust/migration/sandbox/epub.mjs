// Check the worker and the Sandbox reader together, offline.
//   node epub.mjs [--installed DIR] [--save DIR] [--layout fixed|reflowable]
//     [--cover supplied|chapters|preview|first] [EDITION ...]
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { select } from './coverage.mjs';
import { installed } from './installed.mjs';
import { root, work, writeModules } from './modules.mjs';
import { recordedFace } from './replay.mjs';

const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  installed: { type: 'string' }, save: { type: 'string' },
  cover: { type: 'string', default: 'supplied' }, layout: { type: 'string' },
} });
assert.ok(['supplied', 'chapters', 'preview', 'first'].includes(values.cover));
const layouts = ['reflowable', 'fixed'];
assert.ok(!values.layout || layouts.includes(values.layout));
writeModules();
const { open, editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const { openViewerBook } = await load('postext-sandbox', 'epub/viewerBook');
const { epubMetadataOf } = await load('postext-sandbox', 'epub/metadata');
const { composeBookMemo } = await load('postext-sandbox', 'book/compose');
const pkg = values.installed ? resolve(values.installed) : join(root, 'packages/postext');
const names = select(editions(), positionals);
const totals = { books: 0, files: 0, documents: 0, failed: [] };
const cover = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" width="640" height="960"><rect width="640" height="960" fill="#087539"/></svg>');
if (values.save) mkdirSync(values.save, { recursive: true });

function inspect(bytes, layout, metadata) {
  const view = openViewerBook(bytes);
  try {
    const { epub } = view;
    assert.equal(epub.layout, layout);
    assert.equal(epub.metadata.title, metadata.title);
    assert.equal(epub.metadata.language, metadata.language);
    assert.ok(epub.metadata.identifier);
    assert.ok(epub.coverPath && epub.files.has(epub.coverPath), 'cover');
    assert.ok(epub.spine.length > (values.cover === 'first' && layout === 'fixed' ? 0 : 1), 'content');
    if (layout === 'fixed') assert.ok(epub.viewport?.width && epub.viewport?.height, 'fixed viewport');
    for (const { path } of epub.spine) {
      assert.ok(epub.files.get(path)?.length, path);
      assert.ok(view.documentUrl(path), path);
    }
    return { documents: epub.spine.length, labels: epub.toc.length, pages: epub.pageList.length };
  } finally { view.dispose(); }
}

for (const name of names) {
  const { handle, fresh, finish } = await installed(pkg);
  try {
    await fresh();
    const recorded = JSON.parse(gunzipSync(readFileSync(join(work, 'cases', name, 'cases.json.gz'))));
    await handle.registerFonts(recorded.faces.map(({ file, before, ...f }) => ({ ...f, buffer: recordedFace(work, file) })));
    const parts = recorded.builds.filter(b => b.rounds.includes('epub') && b.chapter !== null).sort((a,b) => a.chapter-b.chapter);
    assert.deepEqual(parts.map(b => b.chapter), recorded.chapters.map((_, i) => i), 'expected every chapter');
    const config = recorded.configs[parts[0].config];
    const resources = recorded.resources[parts[0].resources];
    const book = await open(name);
    const resourceBytes = new Map(book.blobs.map(({ fileId, bytes }) => [fileId, new Uint8Array(bytes)]));
    const chapters = parts.map(({ chapter, content }) => ({
      id: recorded.chapters[chapter].id, title: recorded.chapters[chapter].title, markdown: content.markdown,
    }));
    const source = { chapters, resources, start: parts[0].content.continuation };
    const meta = composeBookMemo(recorded.chapters).metadata;
    const metadata = epubMetadataOf(meta, config, { kind: 'preset', id: name, name, locale: book.locale }, book.locale);
    const redistributableFamilies = recorded.faces.map(f => f.family)
      .filter(f => !(config.customFonts ?? []).some(custom => custom.name === f && custom.redistributable === false));
    for (const layout of layouts) {
      if (values.layout && layout !== values.layout) continue;
      const format = layout === 'fixed' ? 'epub-fixed' : 'epub';
      try {
        const start = performance.now();
        const earlier = [];
        if (values.cover === 'chapters') {
          // Reproduce the old tab's additional pass over the already
          // planned chapters. Keep the results alive until the export.
          for (const b of parts) {
            earlier.push(await handle.build({ ...b.content, resources: recorded.resources[b.resources] }, recorded.configs[b.config]));
          }
        }
        let length;
        const prepare = values.cover === 'preview' || values.cover === 'first';
        const file = await handle.publish({
          source, config, resourceBytes, cover: prepare ? undefined : cover, metadata, format, redistributableFamilies,
        }, prepare ? {
          provideCover: async ({ pages, firstPage }) => {
            assert.equal(length, undefined);
            length = pages;
            const doc = firstPage();
            assert.equal(doc.pages.length, 1);
            assert.equal(doc, firstPage());
            return { bytes: cover, ...(values.cover === 'first' ? { showsFirstPage: true } : {}) };
          },
        } : {});
        const ms = performance.now() - start;
        const publishKiB = process.resourceUsage().maxRSS;
        if (prepare) assert.equal(length, file.pages);
        if (earlier.length) assert.equal(earlier.reduce((n, d) => n + d.pages.length, 0), file.pages);
        const sha256 = createHash('sha256').update(file.bytes).digest('hex');
        if (values.save) writeFileSync(join(values.save, name + '.' + layout + '.epub'), file.bytes);
        assert.equal(file.document, undefined);
        assert.equal(file.epubReport.totalBytes, file.bytes.length);
        const info = inspect(file.bytes, layout, metadata);
        if (layout === 'fixed') assert.equal(info.documents, file.pages + (values.cover === 'first' ? 0 : 1));
        const codes = [...new Set(file.exportDiagnostics.map(d => d.code))];
        console.log(JSON.stringify({ name, layout, ...info, ms, length: file.bytes.length, codes,
          cover: values.cover, publishKiB, sha256, peakKiB: process.resourceUsage().maxRSS }));
        totals.files++;
        totals.documents += info.documents;
      } catch (e) {
        console.error(name, layout, e.stack);
        totals.failed.push([name, layout]);
      }
    }
    totals.books++;
  } catch (e) {
    console.error(name, e.stack);
    totals.failed.push([name]);
  } finally { await finish(); }
}
console.log(JSON.stringify(totals));
if (totals.failed.length) process.exitCode = 1;
