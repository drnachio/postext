// Compare the preview with the exact sheet that the installed worker prints.
//   node covers.mjs --installed DIR --save DIR [--fogra39] [EDITION ...]
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { gunzipSync } from 'node:zlib';
import { select } from './coverage.mjs';
import { exported, installed } from './installed.mjs';
import { root, work, writeModules } from './modules.mjs';
import { recordedFace, verifyRecording } from './replay.mjs';

const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  installed: { type: 'string' }, save: { type: 'string' }, fogra39: { type: 'boolean' },
} });
if (!values.save) throw new Error('Supply --save DIR');
mkdirSync(values.save);
writeModules();
const { open, editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const { comparePageChecks } = await import('./print-checks.mjs');
const { preflightScope } = await load('postext-sandbox', 'print/preflightScope');
const { withHyphenationLocale } = await load('postext-sandbox', 'controls/language/hyphenation');
const { bookVersions, coverBuildInput } = await load('postext-sandbox', 'cover/coverInput');
const { supplyPictureFonts } = await load('postext-sandbox', 'viewport/pdf/pictureFonts');
const { buildCover: previewCover } = await load('postext', 'production/index');
const { resolveDebugConfig, resolvePdfGenerationConfig, resolvePrintConfig } = await load('postext', 'index');
const pkg = values.installed ? resolve(values.installed) : join(root, 'packages/postext');
const { buildCover } = await import(exported(pkg, './production'));
const names = select(editions(), positionals);
await verifyRecording(work, names);

const totals = { editions: 0, files: 0, pages: 0, failed: [] };
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
for (const name of names) {
  const dir = join(work, 'cases', name);
  const info = JSON.parse(readFileSync(join(dir, 'info.json')));
  if (!info.covers) continue;
  const { handle, fresh, finish } = await installed(pkg);
  try {
    await fresh();
    const recorded = JSON.parse(gunzipSync(readFileSync(join(dir, 'cases.json.gz'))));
    await handle.registerFonts(recorded.faces.map(({ file, before, ...f }) => ({ ...f, buffer: recordedFace(work, file) })));
    const book = await open(name);
    const config = withHyphenationLocale(book.config, book.locale);
    const input = { ...book, config, bookPages: {}, pages: info.pages };
    let count = 0;
    for (const version of bookVersions(config)) for (const kind of ['cover', 'jacket', 'endpaperFront', 'endpaperBack']) {
      const request = coverBuildInput(input, version, kind);
      const built = buildCover(request);
      assert.ok(isDeepStrictEqual(built, previewCover(request)),
        `${name} ${version.id} ${kind} differs between the package and Sandbox builder`);
      if (!('config' in built)) continue;
      const { content, files } = built;
      const settings = values.fogra39
        ? { ...built.config, print: { ...built.config.print, standard: 'pdfx4', outputProfile: 'fogra39' } }
        : built.config;
      const print = resolvePrintConfig(settings.print);
      const gen = resolvePdfGenerationConfig(settings.pdfGeneration);
      const colorSpace = gen.forceColorSpace ? gen.colorSpace : 'rgb';
      const pdf = {
        pageNegative: resolveDebugConfig(settings.debug).pageNegative.enabled, outlines: gen.outlines,
        accessible: gen.accessible, colorSpace,
      };
      const outputProfile = print.standard !== 'none' || colorSpace === 'cmyk'
        ? new Uint8Array(readFileSync(join(root, 'apps/web/public/icc', print.outputProfile + '.icc'))) : undefined;
      const resourceBytes = new Map(book.blobs.map(({ fileId, bytes }) => [fileId, new Uint8Array(bytes)]));
      for (const [id, bytes] of Object.entries(files)) resourceBytes.set(id, bytes);
      await supplyPictureFonts(content.resources ?? [], resourceBytes, recorded.faces.map(f => f.family));
      const preview = await handle.build(content, settings);
      const start = performance.now();
      const { checks } = preflightScope(settings);
      const job = { source: { content }, config: settings, outputProfile, resourceBytes, document: true, pdf, checks };
      const result = await handle.printPdf(job);
      const ms = performance.now() - start;
      const { bytes, pages, document, exportDiagnostics } = result;
      const filename = `${name}.${count++}.${kind}`;
      const report = checks && comparePageChecks(result, job, checks);
      if (report?.changes.length) {
        writeFileSync(join(values.save, filename + '.changes.json'), JSON.stringify(report.changes));
        throw new Error(`${filename}: ${report.changes.length} preflight differences`);
      }
      const row = { issues: report?.issues, version: version.id, name, kind, pages, length: bytes.length, sha256: sha(bytes), ms,
        standard: print.standard, outputProfile: outputProfile ? sha(outputProfile) : null,
        sheet: built.sheet, page: settings.page, codes: [...new Set(exportDiagnostics.map(w => w.code))] };
      writeFileSync(join(values.save, filename + '.pdf'), bytes);
      writeFileSync(join(values.save, filename + '.json'), JSON.stringify(row));
      assert.equal(pages, preview.pages.length, filename);
      assert.equal(pages, 1, filename);
      assert.ok(isDeepStrictEqual(document.pages, preview.pages), `${filename}: printed page differs from preview`);
      assert.ok(!row.codes.includes('missingImage'), `${filename}: missing image`);
      totals.files++;
      totals.pages += pages;
      console.log(JSON.stringify({ filename, pages, ms, length: bytes.length, codes: row.codes }));
    }
    assert.equal(count, info.covers, name);
    totals.editions++;
  } catch (error) {
    totals.failed.push(name);
    console.error(name, error.stack);
  } finally { await finish(); }
}
console.log(JSON.stringify(totals));
if (!totals.files || totals.failed.length) process.exitCode = 1;
