import { layoutFaces } from './layoutFaces.js';
import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { PDFArray, PDFDocument, PDFHexString, PDFRawStream, decodePDFRawStream } from 'pdf-lib';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';
import { codePointNeedsComplexShaping, hasIndicText, isIndicCodePoint, loadComplexShaper, shapeRun } from '../complexShaping.js';

// Issue #2014: Devanagari (and the other Indic scripts) in the PDF is
// shaped by HarfBuzz, as Chrome shapes it, painted as the shaped glyph
// run, and copies back as the text it was written in.

const NOTO = new Uint8Array(fs.readFileSync(new URL('./fixtures/indic/noto-serif-devanagari-subset.ttf', import.meta.url)));
layoutFaces({ 'Noto Serif Devanagari': NOTO });
const fontProvider = async () => NOTO;

/** Measures like Chrome: HarfBuzz, left to right. */
class HarfBuzzCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    const run = shapeRun(NOTO, s, { direction: 'ltr', language: 'hi' })!;
    return { width: (run.glyphs.reduce((sum, g) => sum + g.xAdvance, 0) / run.upem) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): HarfBuzzCtx {
    return new HarfBuzzCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });

const PARAGRAPH =
  'हिंदी भारत की सबसे अधिक बोली जाने वाली भाषा है। यह देवनागरी लिपि में लिखी जाती है, ' +
  'संयुक्ताक्षर मात्राएँ रेफ़ क्षत्रिय विद्यार्थी धर्म कर्म श्रद्धा ज्ञान द्वारा स्त्री राष्ट्र कृष्ण प्रश्न ' +
  'किताब पेड़ गाँव अंतरराष्ट्रीय विश्वविद्यालयों प्रतिष्ठित उपन्यासकारों';

function config(): PostextConfig {
  return {
    page: { width: pt(300), height: pt(400), dpi: 72, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    locale: 'hi',
    layout: { layoutType: 'single' },
    header: { elements: [] },
    footer: { elements: [] },
    bodyText: { fontFamily: 'Noto Serif Devanagari', fontSize: pt(12), lineHeight: pt(20), firstLineIndent: pt(0), textAlign: 'justify' },
  };
}

function pageContent(pdf: PDFDocument): string {
  const contents = pdf.getPage(0).node.Contents();
  const refs = contents instanceof PDFArray ? contents.asArray() : [contents];
  return refs
    .map((ref) => {
      const s = pdf.context.lookup(ref);
      return s instanceof PDFRawStream ? new TextDecoder('latin1').decode(decodePDFRawStream(s).decode()) : '';
    })
    .join('\n');
}

function actualTexts(content: string): string[] {
  return [...content.matchAll(/\/Span <<\n\/ActualText (<[0-9A-Fa-f]*>)\n>> BDC/g)].map((m) => PDFHexString.of(m[1]!.slice(1, -1)).decodeText());
}

const hasPdftotext = (() => {
  try {
    execFileSync('pdftotext', ['-v'], { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
})();

beforeAll(async () => {
  await loadComplexShaper();
});

describe('Indic scripts in the PDF (HarfBuzz)', () => {
  it('sends Indic text to the complex shaper', () => {
    expect(isIndicCodePoint(0x0915)).toBe(true); // क
    expect(isIndicCodePoint(0x0d15)).toBe(true); // Malayalam ക
    expect(isIndicCodePoint(0x0041)).toBe(false);
    expect(codePointNeedsComplexShaping(0x093f)).toBe(true); // the i sign
    expect(hasIndicText('abc क')).toBe(true);
    expect(hasIndicText('abc')).toBe(false);
  });

  it('shapes conjuncts and the reordered i sign as Chrome does', () => {
    // कि: the i sign is drawn before its consonant, one cluster.
    const ki = shapeRun(NOTO, 'कि', { direction: 'ltr', language: 'hi' })!;
    expect(ki.glyphs).toHaveLength(2);
    expect(ki.glyphs.every((g) => g.cluster === 0)).toBe(true);
    // क्ष is one conjunct glyph.
    expect(shapeRun(NOTO, 'क्ष', { direction: 'ltr', language: 'hi' })!.glyphs).toHaveLength(1);
  });

  it('paints the shaped run, each word in a span whose ActualText is the word', async () => {
    const doc = buildDocument({ markdown: PARAGRAPH }, config());
    const bytes = await renderToPdf(doc, { fontProvider });
    const content = pageContent(await PDFDocument.load(bytes));
    const spans = actualTexts(content);
    for (const word of ['हिंदी', 'क्षत्रिय', 'विद्यार्थी', 'श्रद्धा', 'किताब', 'गाँव', 'प्रतिष्ठित']) {
      expect(spans.some((s) => s.replace(/[,।]/g, '') === word), word).toBe(true);
    }
    // Glyph ids, not code points: no text shown in the font's code page.
    expect(content).toMatch(/\[ ?<[0-9a-f]{4}/);
  });

  it.skipIf(!hasPdftotext)('copies back as the text (pdftotext)', async () => {
    const doc = buildDocument({ markdown: PARAGRAPH }, config());
    const bytes = await renderToPdf(doc, { fontProvider });
    const file = path.join(os.tmpdir(), `postext-indic-${process.pid}.pdf`);
    fs.writeFileSync(file, bytes);
    const text = execFileSync('pdftotext', ['-enc', 'UTF-8', file, '-'], { encoding: 'utf8' });
    fs.unlinkSync(file);
    const read = text.split(/\s+/).filter(Boolean);
    const written = new Set(PARAGRAPH.split(/\s+/));
    // Every word reads back whole: no space set inside a syllable, none
    // dropped between words. Hyphenated line ends join back.
    const joined = text.replace(/-\n/g, '').split(/\s+/).filter(Boolean);
    expect(joined.filter((w) => !written.has(w))).toEqual([]);
    expect(read.length).toBeGreaterThan(20);
  });
});
