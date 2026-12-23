import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import { PDFArray, PDFDict, PDFDocument, PDFName, PDFRef, PDFString, PDFHexString } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// Footnotes (#162): a marker links to its note, the note is tagged `Note`
// with an `/ID` listed in the structure tree's `/IDTree`.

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
const config: PostextConfig = {
  page: { width: pt(360), height: pt(300), margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) } },
  layout: { layoutType: 'double' },
  locale: 'en-us',
};

const md = `The lantern must stay lit all night.[^wick] Keepers trimmed it twice.

A second paragraph with its own note.[^oil]

[^wick]: The wick was trimmed at dusk and at midnight.

[^oil]: Whale oil until the 1860s, then kerosene.`;

let pdf: PDFDocument;

beforeAll(async () => {
  const doc = buildDocument({ markdown: md, metadata: { title: 'Notes' } }, config);
  const bytes = await renderToPdf(doc, { fontProvider, accessible: true });
  pdf = await PDFDocument.load(bytes);
}, 60_000);

const textOf = (v: unknown): string | undefined => (v instanceof PDFHexString || v instanceof PDFString ? v.decodeText() : undefined);

describe('footnotes in the PDF', () => {
  it('links each marker to its note', () => {
    const page = pdf.getPages()[0]!;
    const annots = page.node.lookup(PDFName.of('Annots'), PDFArray);
    const links = annots.asArray().map((r) => pdf.context.lookup(r, PDFDict)).filter((a) => a.get(PDFName.of('Subtype')) === PDFName.of('Link'));
    expect(links).toHaveLength(2);
    for (const link of links) {
      const dest = link.lookup(PDFName.of('Dest'), PDFArray);
      expect(dest.get(0)).toBe(page.ref);
    }
  });

  it('links a continued definition to its first piece and gives it one Note id (#2674)', async () => {
    const markdown = 'Before.\n\n:::columns{count=2}\nShore[^n].\n\nRoad.\n:::\n\n[^n]: ' + 'By the harbour. '.repeat(180);
    const doc = buildDocument({ markdown, metadata: { title: 'Long note' } }, {
      ...config, layout: { layoutType: 'single' }, page: { ...config.page, height: pt(180) },
    });
    const parts = doc.blocks.filter((block) => block.footnoteNote === 'n');
    expect(parts.length).toBeGreaterThan(1);
    expect(parts[0]!.pageIndex).toBeLessThan(parts.at(-1)!.pageIndex);
    const file = await PDFDocument.load(await renderToPdf(doc, { fontProvider, accessible: true }));
    const first = file.getPages()[parts[0]!.pageIndex]!;
    const annots = file.getPages()[0]!.node.lookup(PDFName.of('Annots'), PDFArray);
    const links = annots.asArray().map((r) => file.context.lookup(r, PDFDict)).filter((a) => a.get(PDFName.of('Subtype')) === PDFName.of('Link'));
    expect(links).toHaveLength(1);
    expect(links[0]!.lookup(PDFName.of('Dest'), PDFArray).get(0)).toBe(first.ref);
    const root = file.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
    const ids = root.lookup(PDFName.of('IDTree'), PDFDict).lookup(PDFName.of('Names'), PDFArray).asArray();
    expect(ids.filter((_, i) => i % 2 === 0).map(textOf)).toEqual(['note-n']);
  }, 60_000);

  it('tags the notes as Note elements with unique ids', () => {
    const root = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
    const idTree = root.lookup(PDFName.of('IDTree'), PDFDict);
    const names = idTree.lookup(PDFName.of('Names'), PDFArray).asArray();
    const ids = names.filter((_, i) => i % 2 === 0).map(textOf);
    expect(ids).toEqual(['note-oil', 'note-wick']);
    for (let i = 1; i < names.length; i += 2) {
      const elem = pdf.context.lookup(names[i] as PDFRef, PDFDict);
      expect(elem.get(PDFName.of('S'))).toBe(PDFName.of('Note'));
    }
  });
});

// Japanese markers (#423): a side marker (in the line gap) and a right
// one are linked and tagged as any marker; the side marker's link covers
// its run, which ends where its segment starts.
describe('side markers in the PDF', () => {
  it('links a marker set in the line gap where it is painted', async () => {
    const doc = buildDocument({ markdown: md, metadata: { title: 'Notes' } }, { ...config, layout: { layoutType: 'single' }, footnotes: { markerPosition: 'side' } });
    const seg = doc.blocks.flatMap((b) => b.lines).flatMap((l) => l.segments ?? []).find((s) => s.footnoteId === 'wick')!;
    expect(seg.sideMarker).toBeDefined();
    const run = seg.sideMarker!.runs[0]!;
    const side = await PDFDocument.load(await renderToPdf(doc, { fontProvider, accessible: true }));
    const page = side.getPages()[0]!;
    const annots = page.node.lookup(PDFName.of('Annots'), PDFArray);
    const links = annots.asArray().map((r) => side.context.lookup(r, PDFDict)).filter((a) => a.get(PDFName.of('Subtype')) === PDFName.of('Link'));
    expect(links).toHaveLength(2);
    const rect = links[0]!.lookup(PDFName.of('Rect'), PDFArray).asArray().map((n) => Number(n.toString()));
    expect(rect[2]! - rect[0]!).toBeGreaterThan(0);
    expect(rect[2]! - rect[0]!).toBeCloseTo((-run.dx * 72) / doc.config.page.dpi, 2);
  }, 60_000);
});
