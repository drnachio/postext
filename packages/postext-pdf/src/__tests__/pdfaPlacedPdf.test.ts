import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { PDFDict, PDFDocument, PDFName, PDFStream, StandardFonts, rgb } from 'pdf-lib';
import UPNG from '@pdf-lib/upng';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PdfConformance, PostextConfig, Resource } from 'postext';
import { renderToPdf, type PdfConformanceWarning, type PdfWarning, type RenderToPdfOptions } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';
import { inspectPlacedPdf } from '../archive/placed/index.js';

// #1997: a PDF placed as a figure is checked against the PDF/A target.
// What can be fixed in place is (DefaultRGB for DeviceRGB under a CMYK
// intent, part 1 transparency flattened with the page); what cannot
// (fonts not embedded) is rasterised by the host, or an SVG's print master
// gives way to its SVG. With `archive.onConflict: 'error'` the render
// stops naming the picture. With VERAPDF=1 and a `verapdf` binary the
// fixed files are validated.

const fontBytes = fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url));
const fontProvider = async () => new Uint8Array(fontBytes);
const face = fontkit.create(fontBytes);
const fogra39 = new Uint8Array(fs.readFileSync(new URL('../../../../apps/web/public/icc/fogra39.icc', import.meta.url)));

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

/** A 2 × 2 RGBA PNG, half of it translucent. */
const PNG = new Uint8Array(UPNG.encode([new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 0, 0, 0, 0]).buffer], 2, 2, 0));
/** A 4 × 3 opaque PNG: what the stub rasteriser draws. */
const RASTER = new Uint8Array(UPNG.encode([new Uint8Array(4 * 3 * 4).fill(200).buffer], 4, 3, 0));
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30" viewBox="0 0 40 30"><rect width="40" height="30" fill="#336699"/></svg>';

/** Helvetica text (not embedded) and a JavaScript open action. */
async function fontsPdf(): Promise<Uint8Array> {
  const doc = await PDFDocument.create();
  const page = doc.addPage([200, 150]);
  page.drawText('Leaf area', { x: 20, y: 70, size: 18, font: await doc.embedFont(StandardFonts.Helvetica), color: rgb(0, 0, 0) });
  doc.catalog.set(PDFName.of('OpenAction'), doc.context.obj({ S: 'JavaScript', JS: 'app.alert(1)' }));
  return doc.save();
}

/** DeviceRGB paint, a translucent fill and a picture with alpha. */
async function colourPdf(): Promise<Uint8Array> {
  const doc = await PDFDocument.create();
  const page = doc.addPage([200, 150]);
  page.drawRectangle({ x: 10, y: 10, width: 120, height: 80, color: rgb(0.2, 0.5, 0.3) });
  page.drawRectangle({ x: 60, y: 40, width: 120, height: 80, color: rgb(0.8, 0.2, 0.1), opacity: 0.5 });
  page.drawImage(await doc.embedPng(PNG), { x: 140, y: 100, width: 40, height: 40 });
  return doc.save();
}

const base: PostextConfig = {
  page: { width: pt(300), height: pt(400), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Lora', color: hex('#000000') },
  headings: { fontFamily: 'Lora', color: hex('#000000') },
};
const metadata = { title: 'Leaf pigments', author: 'Ana Ruiz' };

const figure = (id: string, fileId: string, extra: Partial<Resource> = {}): Resource => ({
  id, typeId: 'figure', kind: 'bitmap', altText: `Figure ${id}`, createdAt: 0, updatedAt: 0,
  bitmap: { fileId, format: 'pdf', width: 200, height: 150 }, placement: { position: 'here' }, ...extra,
});

async function render(conformance: PdfConformance[], opts: { resources: Resource[]; files: Record<string, Uint8Array>; onConflict?: 'fix' | 'error'; cmyk?: boolean; rasterizePdf?: RenderToPdfOptions['rasterizePdf'] }) {
  const config: PostextConfig = { ...base, pdfGeneration: { conformance, archive: { onConflict: opts.onConflict ?? 'fix' }, ...(opts.cmyk ? { forceColorSpace: true, colorSpace: 'cmyk' as const } : {}) } };
  const markdown = ['# Leaf pigments', '', 'The area of the leaf.', '', ...opts.resources.map((r) => `::resource{id="${r.id}"}\n`)].join('\n');
  const doc = buildDocument({ markdown, metadata, resources: opts.resources }, config);
  const warnings: PdfWarning[] = [];
  const bytes = await renderToPdf(doc, {
    fontProvider,
    date: new Date('2026-12-12T10:00:00Z'),
    onWarning: (w) => warnings.push(w),
    resourceBytes: (id) => opts.files[id],
    ...(opts.cmyk ? { outputProfile: fogra39 } : {}),
    ...(opts.rasterizePdf ? { rasterizePdf: opts.rasterizePdf } : {}),
  });
  return { bytes, warnings };
}

const placed = (warnings: PdfWarning[]) => warnings.find((w) => w.kind === 'pdfaPlacedPdf') as PdfConformanceWarning | undefined;

/** Every form XObject's resource dictionaries' colour spaces. */
function defaultRgbForms(pdf: PDFDocument): number {
  let n = 0;
  for (const [, obj] of pdf.context.enumerateIndirectObjects()) {
    if (!(obj instanceof PDFStream) || obj.dict.get(PDFName.of('Subtype'))?.toString() !== '/Form') continue;
    const res = obj.dict.lookup(PDFName.of('Resources'));
    const cs = res instanceof PDFDict ? res.lookup(PDFName.of('ColorSpace')) : undefined;
    if (cs instanceof PDFDict && cs.has(PDFName.of('DefaultRGB'))) n++;
  }
  return n;
}

const has = (cmd: string, arg: string) => spawnSync(cmd, [arg], { encoding: 'utf8' }).status === 0;
const hasVerapdf = process.env.VERAPDF === '1' && has('verapdf', '--version');

function verapdf(bytes: Uint8Array, flavour: string, name: string): string {
  const file = path.join(os.tmpdir(), `pdfa-placed-${name}-${flavour}-${process.pid}.pdf`);
  fs.writeFileSync(file, bytes);
  const out = spawnSync('verapdf', ['--flavour', flavour, '--format', 'text', file], { encoding: 'utf8' });
  if (process.env.PDFA_KEEP) fs.copyFileSync(file, path.join(process.env.PDFA_KEEP, `placed-${name}-${flavour}.pdf`));
  fs.unlinkSync(file);
  return out.stdout;
}

describe('placed PDFs under PDF/A (#1997)', () => {
  it('finds unembedded fonts, scripts, DeviceRGB under a CMYK intent and part 1 transparency', async () => {
    const fonts = await PDFDocument.load(await fontsPdf());
    const f = inspectPlacedPdf(fonts, { part: 2, intent: 'rgb' });
    expect(f.find((x) => x.problem === 'fontNotEmbedded')).toMatchObject({ names: ['Helvetica'], fixable: false });
    expect(f.some((x) => x.problem === 'interactive')).toBe(true);
    const colour = await PDFDocument.load(await colourPdf());
    expect(inspectPlacedPdf(colour, { part: 2, intent: 'rgb' })).toEqual([]);
    const cmyk = inspectPlacedPdf(colour, { part: 2, intent: 'cmyk' }).map((x) => x.problem);
    expect(cmyk).toEqual(['deviceRgb']);
    expect(inspectPlacedPdf(colour, { part: 1, intent: 'rgb' }).map((x) => x.problem)).toEqual(['transparency']);
  });

  it('stops with archive.onConflict "error", naming the picture', async () => {
    const files = { 'leaf.pdf': await fontsPdf() };
    await expect(render(['pdfa-2b'], { resources: [figure('leaf-area', 'leaf.pdf')], files, onConflict: 'error' }))
      .rejects.toThrow(/PDF\/A-2b: the placed PDF of picture "leaf-area" holds fonts? not embedded \(Helvetica\)/);
    const colour = { 'chart.pdf': await colourPdf() };
    await expect(render(['pdfa-2b'], { resources: [figure('chart', 'chart.pdf')], files: colour, onConflict: 'error', cmyk: true }))
      .rejects.toThrow(/"chart" holds DeviceRGB colour under a CMYK output intent/);
    await expect(render(['pdfa-1b'], { resources: [figure('chart', 'chart.pdf')], files: colour, onConflict: 'error' }))
      .rejects.toThrow(/PDF\/A-1b: the placed PDF of picture "chart" holds transparency/);
  });

  it('rasterises a picture with unembedded fonts through the host, at 600 ppi', async () => {
    const asked: [number, number][] = [];
    const { bytes, warnings } = await render(['pdfa-2b'], {
      resources: [figure('leaf-area', 'leaf.pdf')],
      files: { 'leaf.pdf': await fontsPdf() },
      rasterizePdf: async (_bytes, w, h) => { asked.push([w, h]); return RASTER; },
    });
    expect(asked).toHaveLength(1);
    const w = placed(warnings);
    expect(w).toMatchObject({ value: 'leaf-area', count: 1 });
    expect(w?.pictures?.[0]).toMatchObject({ resourceId: 'leaf-area', action: 'rasterised', ppi: 600 });
    expect(w?.message).toMatch(/"leaf-area" \(font not embedded \(Helvetica\)\): rasterised at 600 ppi/);
    // No Helvetica, no script in the file.
    const text = Buffer.from(bytes).toString('latin1');
    expect(text).not.toContain('/Helvetica');
    expect(text).not.toContain('JavaScript');
    if (hasVerapdf) expect(verapdf(bytes, '2b', 'rasterised')).toMatch(/PASS/);
  });

  it('places an SVG in place of a print master it cannot fix', async () => {
    const art: Resource = { id: 'art', typeId: 'figure', kind: 'svg', altText: 'A band', createdAt: 0, updatedAt: 0, svg: { fileId: 'art.svg', width: 40, height: 30, pdfFileId: 'art.pdf' }, placement: { position: 'here' } };
    const { bytes, warnings } = await render(['pdfa-2b'], { resources: [art], files: { 'art.svg': new TextEncoder().encode(SVG), 'art.pdf': await fontsPdf() } });
    expect(placed(warnings)?.pictures?.[0]).toMatchObject({ resourceId: 'art', action: 'svg' });
    expect(Buffer.from(bytes).toString('latin1')).not.toContain('/Helvetica');
    if (hasVerapdf) expect(verapdf(bytes, '2b', 'svg')).toMatch(/PASS/);
  });

  it('without a rasteriser places the picture as it is and says the file does not conform', async () => {
    const { bytes, warnings } = await render(['pdfa-2b'], { resources: [figure('leaf-area', 'leaf.pdf')], files: { 'leaf.pdf': await fontsPdf() } });
    expect(placed(warnings)?.pictures?.[0]?.action).toBe('asIs');
    if (hasVerapdf) expect(verapdf(bytes, '2b', 'as-is')).toMatch(/FAIL/);
    expect(placed(warnings)?.message).toMatch(/does not conform/);
  });

  it('sets DefaultRGB in the placed page under a CMYK intent', async () => {
    const { bytes, warnings } = await render(['pdfa-2b'], { resources: [figure('chart', 'chart.pdf')], files: { 'chart.pdf': await colourPdf() }, cmyk: true });
    expect(placed(warnings)?.pictures?.[0]).toMatchObject({ resourceId: 'chart', action: 'fixed' });
    expect(defaultRgbForms(await PDFDocument.load(bytes))).toBeGreaterThan(0);
    if (hasVerapdf) expect(verapdf(bytes, '2b', 'defaultrgb')).toMatch(/PASS/);
  });

  it('flattens a placed page’s transparency for PDF/A-1b', async () => {
    const { bytes, warnings } = await render(['pdfa-1b'], { resources: [figure('chart', 'chart.pdf')], files: { 'chart.pdf': await colourPdf() } });
    expect(placed(warnings)?.message).toMatch(/"chart" \(transparency \(PDF\/A-1 has none\)\): its transparency flattened with the page/);
    expect(warnings.some((w) => w.kind === 'pdfaTransparency')).toBe(true);
    if (hasVerapdf) expect(verapdf(bytes, '1b', 'flattened')).toMatch(/PASS/);
  });

  it('leaves placed PDFs alone without a PDF/A target', async () => {
    const { warnings } = await render([], { resources: [figure('leaf-area', 'leaf.pdf')], files: { 'leaf.pdf': await fontsPdf() } });
    expect(placed(warnings)).toBeUndefined();
  });
});
