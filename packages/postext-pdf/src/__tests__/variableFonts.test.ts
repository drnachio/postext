import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { PDFDocument, PDFDict, PDFName, PDFStream, decodePDFRawStream, PDFRawStream } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument, featureFamilyParts, familyAxes, noteFontInstances, withFontVariations } from 'postext';
import type { PostextConfig } from 'postext';
import { loadFontInstancer, variationAxisRanges, namedInstances } from 'postext/shaping';
import { renderToPdf, type PdfWarning } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// Variable fonts (#2015): a variation family (`fontVariations`) names a
// variable font at chosen axes; the PDF embeds static instances at the
// weight, the size (`opsz`) and the axes the page sets it at.

const flex = new Uint8Array(fs.readFileSync(new URL('./fixtures/variable/roboto-flex-subset.ttf', import.meta.url)));
const provider = async (family: string) => {
  if (family === 'Roboto Flex') return flex;
  throw new Error(`no ${family}`);
};
const face = fontkit.create(Buffer.from(flex));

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
const config = (extra: Partial<PostextConfig> = {}): PostextConfig => ({
  page: { width: pt(300), height: pt(400), dpi: 72, margins: { top: pt(40), bottom: pt(30), left: pt(30), right: pt(30) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: { fontFamily: 'Roboto Flex', fontSize: pt(10), lineHeight: pt(14) },
  ...extra,
});

/** Every embedded TrueType program, parsed. */
function fontPrograms(pdf: PDFDocument): Array<{ name: string; axes: number; advance: number }> {
  const out: Array<{ name: string; axes: number; advance: number }> = [];
  for (const [, obj] of pdf.context.enumerateIndirectObjects()) {
    if (!(obj instanceof PDFDict) || obj.get(PDFName.of('Type')) !== PDFName.of('FontDescriptor')) continue;
    const file = obj.lookupMaybe(PDFName.of('FontFile2'), PDFStream);
    if (!(file instanceof PDFRawStream)) continue;
    const program = fontkit.create(Buffer.from(decodePDFRawStream(file).decode()));
    let advance = 0;
    for (let gid = 1; gid < program.numGlyphs; gid++) advance += program.getGlyph(gid).advanceWidth;
    out.push({ name: String(obj.get(PDFName.of('FontName'))), axes: Object.keys((program as unknown as { variationAxes?: object }).variationAxes ?? {}).length, advance });
  }
  return out;
}

describe('variation families', () => {
  it('reads axes and a named instance from a family name', () => {
    const parts = featureFamilyParts('Roboto Flex@onum+#Italic+wdth=75');
    expect(parts).toEqual({ family: 'Roboto Flex', features: ['onum'], axes: [['wdth', 75]], instance: 'Italic' });
    expect(featureFamilyParts('Roboto Flex@wide').features).toEqual([]);
    expect(featureFamilyParts('Roboto Flex@wide').family).toBe('Roboto Flex@wide');
  });

  it('writes the names of fontVariations into every family setting', () => {
    const raw = config({
      fontVariations: [{ name: 'Flex Narrow', family: 'Roboto Flex', axes: { wdth: 60, GRAD: -50 } }],
      bodyText: { fontFamily: 'Flex Narrow', fontSize: pt(10), lineHeight: pt(14) },
      headings: { fontFamily: 'Georgia, Flex Narrow' },
    });
    const out = withFontVariations(raw);
    expect(out.bodyText?.fontFamily).toBe('Roboto Flex@GRAD=-50+wdth=60');
    expect(out.headings?.fontFamily).toBe('Georgia,"Roboto Flex@GRAD=-50+wdth=60"');
    expect(withFontVariations(raw)).toBe(out);
    const doc = buildDocument({ markdown: 'Hamburg' }, raw);
    expect(JSON.stringify(doc.blocks[0])).toContain('Roboto Flex@GRAD=-50+wdth=60');
  });

  it('sets a named instance at its axes but the weight and the size', () => {
    noteFontInstances('Roboto Flex', flex);
    expect(namedInstances(flex).map((i) => i.name)).toContain('Italic');
    expect(familyAxes('Roboto Flex@#Italic')).toEqual([['GRAD', 0], ['slnt', -10], ['wdth', 100]]);
    expect(familyAxes('Roboto Flex@#Italic+wdth=80')).toEqual([['GRAD', 0], ['slnt', -10], ['wdth', 80]]);
  });

  it('writes a static instance with HarfBuzz', async () => {
    const instancer = await loadFontInstancer();
    expect(variationAxisRanges(flex).map((a) => a.tag)).toEqual(['opsz', 'wght', 'GRAD', 'wdth', 'slnt']);
    const bold = instancer.instance(flex, { wght: 800, wdth: 60 })!;
    expect(variationAxisRanges(bold)).toEqual([]);
    const regular = instancer.instance(flex, { wght: 400 })!;
    const h = (bytes: Uint8Array) => fontkit.create(Buffer.from(bytes)).glyphForCodePoint(0x48).advanceWidth;
    expect(h(bold)).not.toBe(h(regular));
    expect(h(regular)).toBe(face.glyphForCodePoint(0x48).advanceWidth);
  });

  it('embeds an instance per weight, size and axes, none of them variable', async () => {
    const warnings: PdfWarning[] = [];
    const doc = buildDocument(
      { markdown: '# Hamburg\n\nHamburgefonstiv **Hamburg** hamburg.\n\n:::paragraphs{style="narrow"}\nHamburgefonstiv\n:::' },
      config({
        fontVariations: [{ name: 'Flex Narrow', family: 'Roboto Flex', axes: { wdth: 40 } }],
        headings: { fontFamily: 'Roboto Flex', levels: [{ level: 1, fontSize: pt(30), lineHeight: pt(36) }] },
        paragraphStyles: [{ id: 'narrow', fontFamily: 'Flex Narrow' }],
      }),
    );
    const bytes = await renderToPdf(doc, { fontProvider: provider, onWarning: (w) => warnings.push(w) });
    expect(warnings.filter((w) => w.kind === 'variableFontDefaultInstance')).toEqual([]);
    const programs = fontPrograms(await PDFDocument.load(bytes));
    // Body regular and bold at 10 pt, the heading at 30 pt (another
    // optical size), the narrow paragraph at its width.
    expect(programs.length).toBeGreaterThanOrEqual(4);
    expect(programs.every((p) => p.axes === 0)).toBe(true);
    expect(new Set(programs.map((p) => p.advance)).size).toBeGreaterThanOrEqual(4);
  });

  it('tells the provider the variation family it asks the base family of (#2032)', async () => {
    const asked: Array<[string, string | undefined]> = [];
    const doc = buildDocument(
      { markdown: 'Hamburg\n\n:::paragraphs{style="narrow"}\nHamburgefonstiv\n:::' },
      config({
        fontVariations: [{ name: 'Flex Narrow', family: 'Roboto Flex', axes: { wdth: 40 } }],
        paragraphStyles: [{ id: 'narrow', fontFamily: 'Flex Narrow' }],
      }),
    );
    await renderToPdf(doc, {
      fontProvider: async (family, _weight, _style, request) => {
        asked.push([family, request?.family]);
        return provider(family);
      },
    });
    expect(asked.every(([family]) => family === 'Roboto Flex')).toBe(true);
    expect(asked.some(([, named]) => named === 'Roboto Flex@wdth=40')).toBe(true);
    expect(asked.some(([, named]) => named === undefined)).toBe(true);
  });
});

