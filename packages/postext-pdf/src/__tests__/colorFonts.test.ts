import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { PDFDocument, PDFName, PDFDict, PDFArray, PDFRawStream, decodePDFRawStream, PDFRef } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { loadHarfBuzz, glyphPainter } from 'postext/shaping';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';
import { SvgGlyphTable } from '../pdf-backend/text/svgGlyphs.js';

// Colour fonts (#2015): a COLRv1 or SVG-in-OpenType glyph is drawn as PDF
// vectors over its text, which is written invisible (3 Tr) so it reads.

const fixture = (name: string) => new Uint8Array(fs.readFileSync(new URL(`./fixtures/color/${name}`, import.meta.url)));
const colr = fixture('noto-emoji-colrv1-subset.ttf');
const svg = fixture('noto-emoji-svg-subset.ttf');
const face = fontkit.create(Buffer.from(colr));

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    return { width: (face.layout(s).advanceWidth / face.unitsPerEm) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (): PostextConfig => ({
  page: { width: pt(300), height: pt(400), dpi: 72, margins: { top: pt(40), bottom: pt(30), left: pt(30), right: pt(30) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: { fontFamily: 'Noto Color Emoji', fontSize: pt(24), lineHeight: pt(30) },
});

async function pageContent(bytes: Uint8Array): Promise<{ text: string; shadings: number }> {
  const pdf = await PDFDocument.load(bytes);
  const page = pdf.getPage(0);
  const contents = page.node.Contents();
  const streams = contents instanceof PDFArray ? contents.asArray().map((r) => pdf.context.lookup(r as PDFRef)) : [contents];
  let text = '';
  for (const s of streams) if (s instanceof PDFRawStream) text += new TextDecoder().decode(decodePDFRawStream(s).decode());
  const resources = page.node.Resources();
  const shading = resources?.lookupMaybe(PDFName.of('Shading'), PDFDict);
  return { text, shadings: shading?.keys().length ?? 0 };
}

describe('colour fonts', () => {
  it('reads a COLRv1 glyph with HarfBuzz paint', async () => {
    const hb = await loadHarfBuzz();
    const font = hb.openFont(colr, {});
    const [crown] = hb.shape(font, '\u{1F451}', { direction: 'ltr' });
    const ops = glyphPainter(hb).paint(font, crown!.gid);
    expect(ops.filter((o) => o.op === 'pushClipPath').length).toBeGreaterThan(10);
    expect(ops.some((o) => o.op === 'solid' && o.color.r === 0xf1 && o.color.g === 0x95)).toBe(true);
  });

  it('reads an SVG-in-OpenType glyph', () => {
    const table = SvgGlyphTable.of(svg)!;
    const gid = fontkit.create(Buffer.from(svg)).glyphForCodePoint(0x1f451).id;
    const ops = table.paint(gid, { r: 0, g: 0, b: 0, a: 255 })!;
    expect(ops[0]).toEqual({ op: 'pushTransform', m: [1, 0, 0, -1, 0, 0] });
    expect(ops.some((o) => o.op === 'solid' && o.color.r === 0xf1 && o.color.g === 0x95)).toBe(true);
  });

  for (const [name, bytes] of [['COLRv1', colr], ['SVG', svg]] as const) {
    it(`paints ${name} emoji as vectors over invisible text`, async () => {
      const doc = buildDocument({ markdown: 'Crown \u{1F451} bulb \u{1F4A1} books \u{1F4DA}' }, config());
      const pdf = await renderToPdf(doc, { fontProvider: async () => bytes });
      const { text } = await pageContent(pdf);
      expect(text).toContain('3 Tr');
      // The crown's orange (#F19534) as a fill colour.
      expect(text).toMatch(/0\.94\d* 0\.58\d* 0\.2\d* rg/);
      expect(text.match(/\nW\n/g)?.length ?? 0).toBeGreaterThan(20);
    });
  }
});
