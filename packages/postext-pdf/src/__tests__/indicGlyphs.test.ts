import { describe, it, expect, beforeAll, vi } from 'vitest';
import fs from 'node:fs';
import fontkit from '@pdf-lib/fontkit';
import { PDFArray, PDFDocument, PDFHexString, PDFRawStream, decodePDFRawStream } from 'pdf-lib';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import type { ShapeOptions, ShapedRun } from '../complexShaping.js';

// Issue #2023: the PDF paints Devanagari, Bengali and Tamil with the glyphs
// native HarfBuzz gives (`hb-shape`, recorded in fixtures/indic/
// hb-shape.json by make_fixtures.py): conjuncts, reph, pre-base and split
// vowel signs, ya-phala, Tamil's two-part vowels. Each word is shaped in
// its language, is as wide as the layout measured it, and copies back as
// the text it was written in. Right-to-left handling stays apart from it.

const calls: Array<{ text: string; options: ShapeOptions; run: ShapedRun | null | undefined }> = [];
vi.mock('../complexShaping.js', async (importOriginal) => {
  const mod = await importOriginal<typeof import('../complexShaping.js')>();
  return {
    ...mod,
    shapeRun: (bytes: Uint8Array, text: string, options: ShapeOptions) => {
      const run = mod.shapeRun(bytes, text, options);
      calls.push({ text, options, run });
      return run;
    },
  };
});

const { renderToPdf } = await import('../pdf-backend/index.js');
const { parseFontString } = await import('../fontString.js');
const complex = await import('../complexShaping.js');

type Reference = Record<string, { language: string; text: string; words: Record<string, Array<[gid: number, cluster: number, ax: number, dx: number, dy: number]>> }>;
const REFERENCE = JSON.parse(fs.readFileSync(new URL('./fixtures/indic/hb-shape.json', import.meta.url), 'utf8')) as Reference;
const font = (script: string) => new Uint8Array(fs.readFileSync(new URL(`./fixtures/indic/noto-serif-${script}-subset.ttf`, import.meta.url)));
const FONTS: Record<string, { family: string; bytes: Uint8Array }> = {
  devanagari: { family: 'Noto Serif Devanagari', bytes: font('devanagari') },
  bengali: { family: 'Noto Serif Bengali', bytes: font('bengali') },
  tamil: { family: 'Noto Serif Tamil', bytes: font('tamil') },
};
const byFamily = new Map(Object.values(FONTS).map((f) => [f.family, f.bytes]));

/** Measures as Chrome does: HarfBuzz, left to right, in the document's
 *  language. */
let measureLanguage = 'hi';
class HarfBuzzCtx {
  font = '';
  measureText(s: string): { width: number } {
    const parsed = parseFontString(this.font);
    const bytes = byFamily.get(parsed?.family ?? '') ?? FONTS.devanagari!.bytes;
    const run = complex.shapeRun(bytes, s, { direction: 'ltr', language: measureLanguage })!;
    return { width: (run.glyphs.reduce((sum, g) => sum + g.xAdvance, 0) / run.upem) * (parsed?.sizePx ?? 16) };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): HarfBuzzCtx {
    return new HarfBuzzCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
function config(script: string): PostextConfig {
  return {
    page: { width: pt(320), height: pt(420), dpi: 72, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    locale: REFERENCE[script]!.language,
    layout: { layoutType: 'single' },
    header: { elements: [] },
    footer: { elements: [] },
    bodyText: { fontFamily: FONTS[script]!.family, fontSize: pt(12), lineHeight: pt(20), firstLineIndent: pt(0), textAlign: 'left', hyphenation: { enabled: false } },
  } as PostextConfig;
}

function pageContent(pdf: PDFDocument): string {
  const contents = pdf.getPage(0).node.Contents();
  const refs = contents instanceof PDFArray ? contents.asArray() : [contents];
  return refs.map((ref) => {
    const s = pdf.context.lookup(ref);
    return s instanceof PDFRawStream ? new TextDecoder('latin1').decode(decodePDFRawStream(s).decode()) : '';
  }).join('\n');
}

const actualTexts = (content: string): string[] =>
  [...content.matchAll(/\/ActualText (<[0-9A-Fa-f]*>)/g)].map((m) => PDFHexString.of(m[1]!.slice(1, -1)).decodeText());

beforeAll(async () => {
  expect(await complex.loadComplexShaper()).toBe(true);
});

describe.each(Object.keys(FONTS))('%s in the PDF (#2023)', (script) => {
  const ref = REFERENCE[script]!;
  const words = Object.keys(ref.words);

  it('paints every word with native HarfBuzz\'s glyphs, in its language', async () => {
    calls.length = 0;
    measureLanguage = ref.language;
    const fontProvider = async (family: string) => byFamily.get(family) ?? FONTS[script]!.bytes;
    const bytes = await renderToPdf(buildDocument({ markdown: words.join(' ') }, config(script)), { fontProvider });
    const content = pageContent(await PDFDocument.load(bytes));
    for (const word of words) {
      const painted = calls.filter((c) => c.text === word && c.options.direction === 'ltr');
      expect(painted.length, `${word} painted with HarfBuzz`).toBeGreaterThan(0);
      for (const { options, run } of painted) {
        expect(options.language, word).toBe(ref.language);
        expect(run!.glyphs.map((g) => [g.gid, g.cluster, g.xAdvance, g.xOffset, g.yOffset]), word).toEqual(ref.words[word]);
      }
      // Copy and paste reads the word as written, not in glyph order.
      expect(actualTexts(content), word).toContain(word);
    }
  });

  it('paints each word as wide as the layout measured it', async () => {
    measureLanguage = ref.language;
    const doc = buildDocument({ markdown: words.join(' ') }, config(script));
    const line = doc.blocks[0]!.lines[0]!;
    const ctx = new HarfBuzzCtx();
    ctx.font = doc.blocks[0]!.fontString;
    for (const word of words.filter((w) => line.text.includes(w))) {
      const run = complex.shapeRun(FONTS[script]!.bytes, word, { direction: 'ltr', language: ref.language })!;
      const painted = (ref.words[word]!.reduce((sum, g) => sum + g[2], 0) / run.upem) * parseFontString(ctx.font)!.sizePx;
      expect(Math.abs(painted - ctx.measureText(word).width), word).toBeLessThan(0.01);
    }
  });

  it('gives other glyphs than fontkit for some words', () => {
    const face = fontkit.create(Buffer.from(FONTS[script]!.bytes));
    const differs = words.filter((word) => {
      try {
        const ids = face.layout(word).glyphs.map((g) => g.id);
        return ids.join(',') !== ref.words[word]!.map((g) => g[0]).join(',');
      } catch {
        return true;
      }
    });
    expect(differs.length).toBeGreaterThan(0);
  });
});

describe('right to left stays apart from Indic shaping (#2023)', () => {
  it('tells an Indic run from a right-to-left one', () => {
    expect(complex.needsComplexShaping('কো')).toBe(true);
    expect(complex.hasRightToLeftText('কো')).toBe(false);
    expect(complex.hasRightToLeftText('தமிழ்')).toBe(false);
    expect(complex.hasRightToLeftText('שלום')).toBe(true);
    expect(complex.hasRightToLeftText('كتاب')).toBe(true);
    expect(complex.joinsLetters('हिंदी কো தமிழ்')).toBe(false);
  });
});
