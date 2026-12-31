// Use the Sandbox organization and the offline worker. Validate the
// returned packages with course.py. Run one version per process if needed.
//   node course.mjs --save DIR [--installed DIR] [--partial] [EDITION ...]
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { gunzipSync } from 'node:zlib';
import { select } from './coverage.mjs';
import { installed } from './installed.mjs';
import { root, work, writeModules } from './modules.mjs';
import { recordedFace } from './replay.mjs';
import { scormTree, scormOrganization, scormLeaves, treeLeaves } from '../../../packages/postext-scorm/dist/index.js';

const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  installed: { type: 'string' }, save: { type: 'string' }, partial: { type: 'boolean' }, version: { type: 'string' },
} });
if (!values.save) throw new Error('Supply --save DIR');
if (values.version) assert.ok(['1.2', '2004'].includes(values.version));
mkdirSync(values.save, { recursive: true });
writeModules();
const { open, editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const { withHyphenationLocale } = await load('postext-sandbox', 'controls/language/hyphenation');
const { epubMetadataOf } = await load('postext-sandbox', 'epub/metadata');
const { composeBookMemo } = await load('postext-sandbox', 'book/compose');
const pkg = values.installed ? resolve(values.installed) : join(root, 'packages/postext');
const names = select(editions(), positionals);
const totals = { books: 0, courses: 0, failed: [] };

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
    const tree = scormTree(chapters, config);
    const leaves = tree.flatMap(treeLeaves);
    const selected = values.partial ? leaves.filter((l, n) => n % 2 === 0) : leaves;
    const items = scormOrganization(tree, new Set(selected.map(l => l.id)));
    const units = scormLeaves(items);
    assert.ok(units.length);
    const metadata = epubMetadataOf(composeBookMemo(chapters).metadata, config, { kind: 'preset', id: name, name, locale }, locale);
    const redistributableFamilies = recorded.faces.map(f => f.family)
      .filter(f => !(config.customFonts ?? []).some(custom => custom.name === f && custom.redistributable === false));
    const source = { start, resources, chapters: chapters.map(({ id, title }) => ({
      id, title, markdown: composeBookMemo(chapters, id).markdown,
    })) };
    for (const version of values.version ? [values.version] : ['1.2', '2004']) {
      for (const layout of ['fixed', 'reflowable']) {
        const path = join(values.save, [name, version, layout, values.partial ? 'partial' : 'all'].join('.'));
        try {
          const begin = performance.now();
          const file = await handle.publish({
            format: 'scorm', source, config, metadata, resourceBytes, redistributableFamilies,
            scorm: { version, layout, items },
          });
          const ms = performance.now() - begin;
          assert.equal(file.document, undefined);
          assert.equal(file.epubReport, undefined);
          assert.equal(file.bytes[0], 80);
          const omitted = file.exportDiagnostics.filter(d => d.code === 'empty-unit');
          const labels = units.map(u => u.title);
          for (const finding of omitted) {
            const index = labels.findIndex(t => finding.message === 'No content in ' + t);
            assert.ok(index >= 0);
            labels.splice(index, 1);
          }
          writeFileSync(path + '.zip', file.bytes);
          writeFileSync(path + '.json', JSON.stringify({ version, layout, labels, items, warnings: file.exportDiagnostics }));
          const codes = [...new Set(file.exportDiagnostics.map(d => d.code))];
          console.log(JSON.stringify({ name, version, layout, length: file.bytes.length, units: labels.length, ms, codes }));
          totals.courses++;
        } catch (error) {
          console.error(name, version, layout, error.stack);
          totals.failed.push([name, version, layout]);
        }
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
