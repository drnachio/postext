// #1826: a paragraph that goes on in the next column or page is one block
// for each part. The offset after the last character of a part stands at
// the end of that part's last line, with an affinity and without one.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretRect } from '../../geometry/index.js';
import type { PostextConfig, VDTBlock, VDTDocument } from '../../index.js';

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: s.length * 7 }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const page = { width: mm(148), height: mm(105), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } };
const base: PostextConfig = { headings: { balancing: { enabled: false } }, page, bodyText: { hyphenation: { enabled: false } } };
const LAYOUTS: Record<string, PostextConfig> = {
  'two columns': { ...base, layout: { layoutType: 'double' } },
  'one column': { ...base, layout: { layoutType: 'single' } },
};

const WORDS = Array.from({ length: 700 }, (_, i) => `word${i}`).join(' ');
const MARKDOWN = `${WORDS}\n\nThe paragraph after it.\n`;

/** The parts of the long paragraph, in the order of the text. */
const parts = (doc: VDTDocument): VDTBlock[] =>
  doc.blocks.filter((b) => b.sourceStart !== undefined && b.sourceStart < WORDS.length && b.lines.length > 0).sort((a, b) => a.sourceStart! - b.sourceStart!);

describe('the caret that closes a column or a page (#1826)', () => {
  for (const [name, config] of Object.entries(LAYOUTS)) {
    for (const editing of [false, true]) {
      const mode = editing ? ', editing' : '';
      const doc = buildDocument({ markdown: MARKDOWN, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());
      const all = parts(doc);

      it(`${name}: the paragraph is set in several parts, over more than one page${mode}`, () => {
        expect(all.length).toBeGreaterThan(name === 'two columns' ? 2 : 1);
        expect(new Set(all.map((b) => b.pageIndex)).size).toBeGreaterThan(1);
        if (name === 'two columns') expect(all.some((b, i) => i > 0 && b.pageIndex === all[i - 1]!.pageIndex)).toBe(true);
      });

      it(`${name}: the offset after a part's last character stands at the end of its last line${mode}`, () => {
        for (const part of all.slice(0, -1)) {
          const end = part.sourceEnd!;
          const line = part.lines[part.lines.length - 1]!;
          const plain = caretRect(doc, end)!;
          expect(plain.blockId, `offset ${end}`).toBe(part.id);
          expect(plain.pageIndex).toBe(part.pageIndex);
          expect(plain).toEqual(caretRect(doc, end, { affinity: 'downstream' }));
          expect(plain).toEqual(caretRect(doc, end, { affinity: 'upstream' }));
          // Past the letter before it, on its line.
          const before = caretRect(doc, end - 1)!;
          expect(plain.from.x).toBeGreaterThan(before.from.x + 1);
          expect(plain.from.y).toBe(before.from.y);
          expect(Math.abs(plain.from.y - line.bbox.y)).toBeLessThan(doc.pages[0]!.height);
        }
      });

      it(`${name}: the offset after the space a part breaks at stands where the next part begins${mode}`, () => {
        for (let i = 0; i + 1 < all.length; i++) {
          const next = all[i + 1]!;
          const at = caretRect(doc, next.sourceStart!)!;
          expect(at.blockId).toBe(next.id);
          expect(at).toEqual(caretRect(doc, next.sourceStart!, { affinity: 'downstream' }));
          expect(at).not.toEqual(caretRect(doc, all[i]!.sourceEnd!));
        }
      });

      it(`${name}: without a side asked, every offset of the paragraph stands at the place of one of its sides${mode}`, () => {
        for (let offset = 0; offset <= WORDS.length; offset++) {
          const plain = caretRect(doc, offset);
          const down = caretRect(doc, offset, { affinity: 'downstream' });
          if (JSON.stringify(plain) === JSON.stringify(down)) continue;
          expect(plain, `offset ${offset}`).toEqual(caretRect(doc, offset, { affinity: 'upstream' }));
        }
      });
    }
  }
});
