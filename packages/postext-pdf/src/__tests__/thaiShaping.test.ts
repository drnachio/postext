import { describe, it, expect, beforeAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { buildDocument, loadWordLists } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';
import { loadComplexShaper, shapeRun } from '../complexShaping.js';

// Issue #2015: a Thai paragraph broken between the words of its word list,
// shaped by HarfBuzz in the PDF, copies back with no space inside a word.

const NOTO = new Uint8Array(fs.readFileSync(new URL('./fixtures/thai/noto-serif-thai-subset.ttf', import.meta.url)));
const fontProvider = async () => NOTO;

/** Measures like Chrome: HarfBuzz, left to right. */
class HarfBuzzCtx {
  font = '';
  measureText(s: string): { width: number } {
    const sizePx = parseFontString(this.font)?.sizePx ?? 16;
    const run = shapeRun(NOTO, s, { direction: 'ltr', language: 'th' })!;
    return { width: (run.glyphs.reduce((sum, g) => sum + g.xAdvance, 0) / run.upem) * sizePx };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): HarfBuzzCtx {
    return new HarfBuzzCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PARAGRAPH = 'มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ ต่างมีเหตุผลและมโนธรรม และควรปฏิบัติต่อกันด้วยเจตนารมณ์แห่งภราดรภาพ';

const config = (): PostextConfig => ({
  page: { width: pt(160), height: pt(400), dpi: 72, margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  locale: 'th',
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: { fontFamily: 'Noto Serif Thai', fontSize: pt(12), lineHeight: pt(20), firstLineIndent: pt(0), textAlign: 'left' },
});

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
  await loadWordLists(['thai']);
});

describe('Thai in the PDF (#2015)', () => {
  it('lifts a tone mark over a vowel above, as Chrome does', () => {
    // ที่: the mai ek sits higher over sara ii than over a bare consonant.
    const over = shapeRun(NOTO, 'ที่', { direction: 'ltr', language: 'th' })!;
    const bare = shapeRun(NOTO, 'ต่', { direction: 'ltr', language: 'th' })!;
    const lift = (run: typeof over) => Math.max(...run.glyphs.map((g) => g.yOffset));
    expect(over.glyphs).toHaveLength(3);
    expect(lift(over) > lift(bare) || over.glyphs[2]!.gid !== bare.glyphs[1]!.gid).toBe(true);
  });

  it.skipIf(!hasPdftotext)('breaks between words and copies back with no space inside one (pdftotext)', async () => {
    const doc = buildDocument({ markdown: PARAGRAPH }, config());
    const lines = doc.blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines.map((l) => l.text));
    expect(lines.length).toBeGreaterThan(3);
    const bytes = await renderToPdf(doc, { fontProvider });
    const file = path.join(os.tmpdir(), `postext-thai-${process.pid}.pdf`);
    fs.writeFileSync(file, bytes);
    const text = execFileSync('pdftotext', ['-enc', 'UTF-8', file, '-'], { encoding: 'utf8' });
    fs.unlinkSync(file);
    const read = text.split('\n').map((l) => l.trim()).filter(Boolean);
    // Each line reads back as laid out: the same characters, spaces only
    // where the text has them.
    expect(read).toEqual(lines.map((l) => l.trim()));
  });
});
