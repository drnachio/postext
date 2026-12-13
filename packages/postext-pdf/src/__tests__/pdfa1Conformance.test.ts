import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { PDFDict, PDFDocument, PDFName, PDFNumber, PDFRawStream, PDFStream, decodePDFRawStream } from 'pdf-lib';
import UPNG from '@pdf-lib/upng';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PdfConformance, PostextConfig, Resource } from 'postext';
import { renderToPdf, type PdfWarning } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';
import { inspectPrintPdf } from '../print/inspectPdf.js';

// #1994: PDF/A-1b and 1a. Part 1 is PDF 1.4: a classic cross-reference
// table, no object streams, no transparency (translucent colours, pictures
// with alpha and SVG opacity are set over the paper), no attachments. With
// VERAPDF=1 and a `verapdf` binary each file is validated.

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);
const face = fontkit.create(fontBytes);

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    const run = face.layout(s);
    return { width: (run.advanceWidth / face.unitsPerEm) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const hex = (h: string) => ({ hex: h, model: 'hex' as const });

/** A 2 × 2 RGBA PNG: red, half-transparent green, blue, transparent. */
const PNG = new Uint8Array(UPNG.encode([new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 0, 0, 0, 0]).buffer], 2, 2, 0));
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect width="40" height="20" fill="#336699" fill-opacity="0.5"/><circle cx="20" cy="10" r="8" fill="#cc3300" opacity="0.4"/></svg>';

const resources: Resource[] = [
  { id: 'pic', typeId: 'figure', kind: 'bitmap', altText: 'Three coloured squares', createdAt: 0, updatedAt: 0, bitmap: { fileId: 'pic.png', format: 'png', width: 2, height: 2 }, placement: { position: 'here' } },
  { id: 'art', typeId: 'figure', kind: 'svg', altText: 'A circle over a band', createdAt: 0, updatedAt: 0, svg: { fileId: 'art.svg', width: 40, height: 20 }, placement: { position: 'here' } },
];

const base: PostextConfig = {
  page: { width: pt(300), height: pt(400), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Lora', color: hex('#000000') },
  // A translucent heading colour.
  headings: { fontFamily: 'Lora', color: hex('#1a4d8099') },
};
const metadata = { title: 'Leaf pigments', author: 'Ana Ruiz', description: 'A test thesis', keywords: 'chlorophyll, light' };
const MARKDOWN = [
  '# Leaf pigments',
  '',
  'Shade leaves hold :mark[more chlorophyll]. See [a site](https://example.org).',
  '',
  '::resource{id="pic"}',
  '',
  '::resource{id="art"}',
].join('\n');

async function render(conformance: PdfConformance[], extra: Partial<PostextConfig> = {}) {
  const config: PostextConfig = { ...base, ...extra, pdfGeneration: { ...extra.pdfGeneration, conformance } };
  const doc = buildDocument({ markdown: MARKDOWN, metadata, resources }, config);
  const warnings: PdfWarning[] = [];
  const bytes = await renderToPdf(doc, {
    fontProvider,
    date: new Date('2026-12-12T10:00:00Z'),
    onWarning: (w) => warnings.push(w),
    resourceBytes: (id) => (id === 'pic.png' ? PNG : id === 'art.svg' ? new TextEncoder().encode(SVG) : undefined),
    archiveSources: { markdown: [{ name: 'thesis.md', text: MARKDOWN }], config },
  });
  return { bytes, warnings };
}

const latin1 = (bytes: Uint8Array) => Buffer.from(bytes).toString('latin1');

/** Every image XObject of the file. */
function images(pdf: PDFDocument): PDFStream[] {
  const out: PDFStream[] = [];
  for (const [, obj] of pdf.context.enumerateIndirectObjects()) {
    if (obj instanceof PDFStream && obj.dict.get(PDFName.of('Subtype'))?.toString() === '/Image') out.push(obj);
  }
  return out;
}

/** Every number under `ca` or `CA` in the file's dictionaries. */
function alphas(pdf: PDFDocument): number[] {
  const out: number[] = [];
  for (const [, obj] of pdf.context.enumerateIndirectObjects()) {
    const d = obj instanceof PDFStream ? obj.dict : obj instanceof PDFDict ? obj : undefined;
    const states = d?.lookup(PDFName.of('ExtGState'));
    for (const dict of [d, ...(states instanceof PDFDict ? states.values().map((v) => pdf.context.lookup(v)) : [])]) {
      if (!(dict instanceof PDFDict)) continue;
      for (const k of ['ca', 'CA']) {
        const v = dict.get(PDFName.of(k));
        if (v instanceof PDFNumber) out.push(v.asNumber());
      }
    }
  }
  return out;
}

const has = (cmd: string, arg: string) => spawnSync(cmd, [arg], { encoding: 'utf8' }).status === 0;
const hasVerapdf = process.env.VERAPDF === '1' && has('verapdf', '--version');

function verapdf(bytes: Uint8Array, flavour: string): string {
  const file = path.join(os.tmpdir(), `pdfa1-${flavour}-${process.pid}.pdf`);
  fs.writeFileSync(file, bytes);
  const out = spawnSync('verapdf', ['--flavour', flavour, '--format', 'text', file], { encoding: 'utf8' });
  if (process.env.PDFA_KEEP) fs.copyFileSync(file, path.join(process.env.PDFA_KEEP, `pdfa1-${flavour}.pdf`));
  fs.unlinkSync(file);
  return out.stdout;
}

describe('PDF/A-1 (#1994)', () => {
  it('writes PDF 1.4 with a cross-reference table, no object streams and the part 1 XMP', async () => {
    const { bytes } = await render(['pdfa-1b'], { pdfGeneration: { accessible: false } });
    const raw = latin1(bytes);
    expect(raw.slice(0, 8)).toBe('%PDF-1.4');
    expect(raw).not.toContain('/ObjStm');
    expect(raw).not.toContain('/XRef');
    expect(raw).toMatch(/\nxref\n0 \d+\n/);
    const pdf = await PDFDocument.load(bytes);
    const xmp = new TextDecoder().decode(decodePDFRawStream(pdf.catalog.lookup(PDFName.of('Metadata')) as PDFRawStream).decode());
    expect(xmp).toContain('<pdfaid:part>1</pdfaid:part>');
    expect(xmp).toContain('<pdfaid:conformance>B</pdfaid:conformance>');
    expect(pdf.catalog.has(PDFName.of('StructTreeRoot'))).toBe(false);
    const intents = pdf.catalog.lookup(PDFName.of('OutputIntents'));
    expect(intents).toBeDefined();
  });

  it('tags PDF/A-1a: a structure tree, marked content and the language', async () => {
    const { bytes } = await render(['pdfa-1a']);
    const pdf = await PDFDocument.load(bytes);
    expect(pdf.catalog.has(PDFName.of('StructTreeRoot'))).toBe(true);
    expect(pdf.catalog.lookup(PDFName.of('MarkInfo'), PDFDict).get(PDFName.of('Marked'))?.toString()).toBe('true');
    expect(pdf.catalog.get(PDFName.of('Lang'))?.toString()).toBe('(en-US)');
    expect(latin1(bytes)).toContain('<pdfaid:conformance>A</pdfaid:conformance>');
  });

  it('flattens translucent colours, pictures with alpha and SVG opacity over the paper', async () => {
    const { bytes, warnings } = await render(['pdfa-1b'], { pdfGeneration: { accessible: false } });
    const pdf = await PDFDocument.load(bytes);
    expect(latin1(bytes)).not.toContain('/SMask');
    expect(latin1(bytes)).not.toMatch(/\/S\s*\/Transparency/);
    expect(alphas(pdf).every((a) => a === 1)).toBe(true);
    expect((await inspectPrintPdf(bytes)).transparency).toBe(false);
    // The PNG is composited over white: the half-transparent green pixel
    // turns light green, the transparent one white.
    const pic = images(pdf).find((s) => s.dict.get(PDFName.of('Width'))?.toString() === '2');
    const px = decodePDFRawStream(pic as PDFRawStream).decode();
    expect([...px.subarray(3, 6)]).toEqual([127, 255, 127]);
    expect([...px.subarray(9, 12)]).toEqual([255, 255, 255]);
    const w = warnings.find((x) => x.kind === 'pdfaTransparency');
    expect(w && 'message' in w ? w.message : '').toMatch(/translucent colour\(s\) and 1 picture\(s\) with alpha were set over the paper/);
  });

  it('keeps transparency outside part 1', async () => {
    const { bytes } = await render(['pdfa-2b'], { pdfGeneration: { accessible: false } });
    expect(latin1(bytes)).toContain('/SMask');
  });

  it('refuses transparency and attachments with onConflict error', async () => {
    await expect(render(['pdfa-1b'], { pdfGeneration: { accessible: false, archive: { onConflict: 'error' } } })).rejects.toThrow(/PDF\/A-1 allows no transparency, and the file holds .*soft mask/);
    await expect(render(['pdfa-1b'], { pdfGeneration: { archive: { onConflict: 'error', attach: ['source'] } } })).rejects.toThrow(/takes no attachments/);
    const { bytes, warnings } = await render(['pdfa-1b'], { pdfGeneration: { archive: { attach: ['source'] } } });
    expect(warnings.some((w) => w.kind === 'pdfConformanceConflict' && w.value === 'source')).toBe(true);
    expect(latin1(bytes)).not.toContain('/EmbeddedFiles');
  });

  it.runIf(hasVerapdf)('passes veraPDF as PDF/A-1b and PDF/A-1a (and PDF/UA-1)', async () => {
    const cases: [PdfConformance[], string[], Partial<PostextConfig>][] = [
      [['pdfa-1b'], ['1b'], { pdfGeneration: { accessible: false } }],
      [['pdfa-1a', 'pdfua-1'], ['1a', 'ua1'], {}],
      // A CMYK file for the printer and the archive: PDF/X-4 with PDF/A-1b.
      [['pdfa-1b'], ['1b'], { print: { standard: 'pdfx4', outputProfile: 'fogra39' } }],
    ];
    const fogra39 = new Uint8Array(fs.readFileSync(new URL('../../../../apps/web/public/icc/fogra39.icc', import.meta.url)));
    for (const [targets, flavours, extra] of cases) {
      const config: PostextConfig = { ...base, ...extra, pdfGeneration: { ...extra.pdfGeneration, conformance: targets } };
      const bytes = extra.print
        ? await renderToPdf(buildDocument({ markdown: MARKDOWN, metadata, resources }, config), {
            fontProvider,
            date: new Date('2026-12-12T10:00:00Z'),
            outputProfile: fogra39,
            onWarning: () => {},
            resourceBytes: (id) => (id === 'pic.png' ? PNG : id === 'art.svg' ? new TextEncoder().encode(SVG) : undefined),
          })
        : (await render(targets, extra)).bytes;
      for (const f of flavours) {
        const out = verapdf(bytes, f);
        expect(out, `${targets.join('+')} ${f}:\n${out}`).toMatch(/^PASS /m);
      }
    }
  }, 300_000);
});
