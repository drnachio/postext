// Compare a complete print project with the chapters the Sandbox asks for.
//   node print.mjs [--live] [--installed DIR] [--save DIR] [--inspect DIR] [EDITION ...]
//   node print.mjs --checks (office|press|cmyk) --strict [EDITION ...]
//   node --expose-gc print.mjs --measure (eager|deferred|file|checks) [--fogra39] EDITION
// Use one process per measurement so the high-water mark includes no
// previous book. Time from submitted source to usable PDF. Do not warm
// layout or materialize the deferred tree before reading the result.
// Use the recorded font payloads and manuscripts, with real media from
// the host. A difference is reported with its first physical page.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { select } from './coverage.mjs';
import { installed } from './installed.mjs';
import { root, work, writeModules } from './modules.mjs';
import { recordedFace, verifyRecording } from './replay.mjs';

const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  checks: { type: 'string' }, fogra39: { type: 'boolean' }, live: { type: 'boolean' }, measure: { type: 'string' }, installed: { type: 'string' }, save: { type: 'string' }, inspect: { type: 'string' }, strict: { type: 'boolean' },
} });
writeModules();
const { open, editions } = await import('./books.mjs');
const { load } = await import('./host.mjs');
const { supplyPictureFonts } = await load('postext-sandbox', 'viewport/pdf/pictureFonts');
const names = select(editions(), positionals);
const mode = values.measure;
if (values.checks) {
  assert.ok(['office', 'press', 'cmyk'].includes(values.checks));
  assert.ok(!values.live && !values.fogra39 && !mode, 'compare print checks separately');
}
const fogra = values.fogra39 || values.checks === 'cmyk';
if (mode !== undefined) {
  assert.ok(['eager', 'deferred', 'file', 'checks'].includes(mode), 'use --measure eager, deferred, checks or file');
  assert.equal(names.length, 1, 'measure one edition per process');
  assert.ok(!values.live && !values.inspect && !values.strict, 'measure separately from book comparisons');
}
await verifyRecording(work, names);
const pkg = values.installed ? resolve(values.installed) : join(root, 'packages/postext');
const digest = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const ink = block => [block.type, block.bbox, block.resourceBlock?.resource?.id,
  block.lines.map(line => [line.text, line.bbox, line.baseline, line.segments?.map(s => [s.kind, s.text, s.width, s.pageLink])])];
const page = p => [p.pageLabel, p.width, p.height, p.columns.map(c => c.blocks.map(ink)), p.floats?.map(ink), p.marginNotes?.map(ink)];
const signatures = doc => doc.pages.map(p => digest(page(p)));
// Exercise the current Sandbox planner without modifying any stored
// request. Use the same Markdown, fonts and print settings as the replay.
async function liveChapters(book, source, config, handle, collect) {
  const from = name => load('postext-sandbox', name);
  const { paginateBook } = await from('book/paginate');
  const { layOutBookPrint } = await from('book/printChain');
  const { withConditionsOutput } = await from('book/conditionsOutput');
  const { withHyphenationLocale } = await from('controls/language/hyphenation');
  const { chapters, start, locale } = book;
  const { resources } = source;
  const effective = withConditionsOutput(withHyphenationLocale(book.config, locale), 'canvas');
  const { plan, settled } = await paginateBook({
    chapters, config: book.config, effective, resources, start,
    build: (content, settings, cacheKey) => handle.build(content, settings, { cacheKey }),
  });
  assert.ok(settled, 'the chapter plan did not settle');
  let i;
  const docs = await layOutBookPrint({
    chapters, resources, config, plan, onChapter: n => { i = n; },
    build: async (content, settings, options) => {
      assert.equal(content.markdown, source.chapters[i].markdown, 'the chapter source changed');
      return handle.build(content, settings, options);
    },
  });
  assert.equal(docs.length, source.chapters.length, 'expected every chapter in the final print pass');
  docs.forEach(collect);
}

const totals = { books: 0, pages: 0, changed: [], missing: [], missingGlyphs: [], failed: [] };
for (const name of names) {
  const { handle, fresh, finish } = await installed(pkg);
  try {
    await fresh();
    const recorded = JSON.parse(gunzipSync(readFileSync(join(work, 'cases', name, 'cases.json.gz'))));
    await handle.registerFonts(recorded.faces.map(({ file, before, ...f }) => ({ ...f, buffer: recordedFace(work, file) })));
    const parts = recorded.builds.filter(b => b.rounds.includes('pdf') && b.chapter !== null).sort((a,b) => a.chapter-b.chapter);
    assert.deepEqual(parts.map(b => b.chapter), recorded.chapters.map((_, i) => i), 'expected a print build of every chapter');
    const original = recorded.configs[parts[0].config];
    const config = values.checks === 'office' ? { ...original, print: { ...original.print,
      standard: 'none', preflight: { enabled: true, minOfficeMargin: { value: 20, unit: 'mm' } },
    } } : values.checks === 'press' ? { ...original, page: { ...original.page, cutLines: { enabled: true } },
      print: { ...original.print, standard: 'none' } } : fogra
      ? { ...original, print: { ...original.print, standard: 'pdfx4', outputProfile: 'fogra39' } }
      : original;
    const outputProfile = fogra
      ? new Uint8Array(readFileSync(join(root, 'apps/web/public/icc/fogra39.icc')))
      : undefined;
    const resources = recorded.resources[parts[0].resources];
    const book = await open(name);
    const resourceBytes = new Map(book.blobs.map(({ fileId, bytes }) => [fileId, new Uint8Array(bytes)]));
    await supplyPictureFonts(resources, resourceBytes, recorded.faces.map(f => f.family));
    const chapters = parts.map(({ chapter, content }) => ({
      id: recorded.chapters[chapter].id, title: recorded.chapters[chapter].title, markdown: content.markdown,
    }));
    const source = { chapters, resources, start: parts[0].content.continuation };
    if (values.checks) {
      const { compareChecks } = await import('./print-checks.mjs');
      const { changes, ...summary } = await compareChecks(handle, { source, config, resourceBytes, outputProfile }, values.checks);
      totals.books++;
      totals.pages += summary.pages;
      if (changes.length) {
        totals.changed.push(name);
        if (values.inspect) {
          mkdirSync(values.inspect, { recursive: true });
          writeFileSync(join(values.inspect, name + '.json'), JSON.stringify(changes));
        }
      }
      console.log(JSON.stringify({ name, ...summary, changed: changes.length }));
      continue;
    }
    if (mode) {
      globalThis.gc?.();
      const initialKiB = process.memoryUsage.rss() / 1024;
      const start = performance.now();
      const result = await handle.printPdf({
        checks: mode === 'checks' ? fogra ? 'cmyk' : 'press' : undefined,
        source, config, resourceBytes, outputProfile, document: mode === 'deferred' ? mode : mode === 'eager',
      });
      const ms = performance.now() - start;
      const finalKiB = process.memoryUsage.rss() / 1024;
      assert.equal(!!result.checks, mode === 'checks');
      assert.equal(!!result.document, mode === 'eager');
      assert.equal(!!result.readDocument, mode === 'deferred');
      assert.equal(Buffer.from(result.bytes.subarray(0, 5)).toString(), '%PDF-');
      console.log(JSON.stringify({ name, mode, pages: result.pages, bytes: result.bytes.length, ms,
        ...(result.checks ? { issues: result.checks.issues.length, reportBytes: Buffer.byteLength(JSON.stringify(result.checks)) } : {}),
        initialKiB, finalKiB, peakKiB: process.resourceUsage().maxRSS,
        sha256: createHash('sha256').update(result.bytes).digest('hex') }));
      if (values.save) {
        mkdirSync(values.save, { recursive: true });
        writeFileSync(join(values.save, name + '.pdf'), result.bytes);
      }
      continue;
    }
    const chain = [], reference = [];
    const collect = doc => {
      chain.push(...signatures(doc));
      if (values.inspect) reference.push(...doc.pages.map(page));
    };
    if (values.live) {
      await liveChapters(book, source, config, handle, collect);
    } else {
      const sent = new Map();
      for (const b of parts) {
        const content = { ...b.content, resources: recorded.resources[b.resources] };
        if (content.continuation?.jumps?.length) {
          content.continuation = { ...content.continuation, jumps: content.continuation.jumps.map(({fromChapter,fromFrameId,target,frame}) => {
            const jump = sent.get(fromChapter)?.find(j => j.fromFrameId===fromFrameId && j.target===target && j.frame===frame);
            assert.ok(jump?.native, `no story for ${fromChapter}/${fromFrameId} to ${target}`);
            return { ...jump, chapter: jump.chapter ?? fromChapter, fromChapter };
          }) };
        }
        const doc = await handle.build(content, recorded.configs[b.config]);
        if (content.laterPageIds) sent.set(b.chapter, doc.pendingJumps);
        collect(doc);
      }
    }
    const result = await handle.printPdf({ source, config, resourceBytes, outputProfile, document: true });
    const pages = signatures(result.document);
    assert.equal(result.pages, pages.length);
    assert.equal(Buffer.from(result.bytes.subarray(0, 5)).toString(), '%PDF-');
    assert.match(Buffer.from(result.bytes.slice(-22)).toString(), /%%EOF\s*$/);
    const index = chain.findIndex((entry, i) => entry !== pages[i]);
    const different = index >= 0 || pages.length !== chain.length;
    if (different && values.inspect) {
      mkdirSync(values.inspect, { recursive: true });
      const changes = [];
      for (let i = 0; i < Math.max(chain.length, pages.length); i++) {
        if (chain[i] !== pages[i]) changes.push({
          number: i + 1, chapter: reference[i], book: result.document.pages[i] && page(result.document.pages[i]),
        });
      }
      writeFileSync(join(values.inspect, name + '.json'), JSON.stringify(changes));
    }
    const missing = result.exportDiagnostics.filter(d => d.code === 'missingImage');
    const detail = { name, pages: result.pages, chapterPages: chain.length, bytes: result.bytes.length,
      ...(different ? { first: (index >= 0 ? index : chain.length) + 1 } : {}),
      warnings: [...new Set(result.exportDiagnostics.map(d => d.code))], missing: missing.length };
    if (values.save) {
      mkdirSync(values.save, { recursive: true });
      writeFileSync(join(values.save, name + '.pdf'), result.bytes);
      writeFileSync(join(values.save, name + '.json'), JSON.stringify({ ...detail, diagnostics: result.exportDiagnostics }));
    }
    console.log(JSON.stringify(detail));
    totals.books++;
    totals.pages += result.pages;
    if (different) totals.changed.push(name);
    if (missing.length) totals.missing.push(name);
    if (detail.warnings.includes('missingGlyph')) totals.missingGlyphs.push(name);
  } catch (err) {
    console.error(name, err);
    totals.failed.push(name);
  } finally { await finish(); }
}
if (!mode) console.log(JSON.stringify(totals));
const incomplete = totals.changed.length || totals.missing.length || totals.missingGlyphs.length;
if (totals.failed.length || (values.strict && incomplete)) process.exitCode = 1;
