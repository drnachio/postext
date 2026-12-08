// #1861: a paragraph whose lines are cut by forced breaks, or a stanza of
// verse, goes on in the next column or page as a block of its own, whose
// range starts at the line that opens it. The caret at that line's start
// stood at the end of the line before, in the column before, whatever its
// affinity: the offset was read as the start of the whole paragraph, which
// no line of the part holds. Each now has its place.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect, moveCaret } from '../../geometry/index.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const config: PostextConfig = {
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};
const build = (markdown: string, editing = true): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

const STANZA = ['**2** Light she was and like a fairy,', '  And her shoes were number nine,', 'Herring boxes without topses,', '  Sandals were for Clementine.'];
const LAST = 'number nine,';
/** A text whose second line ends the first column of two, `ends` after it. */
const CASES: Record<string, { markdown: string; ends: string }> = {
  'a stanza of verse': { markdown: `:::columns{count=2 gap=4mm}\n:::verse{align=start}\n${STANZA.join('\n')}\n:::\n:::\n`, ends: '\n' },
  'a paragraph with forced breaks': { markdown: `:::columns{count=2 gap=4mm}\n${STANZA.map((l) => l.trim()).join('\\\n')}\n:::\n`, ends: '\\\n' },
};

describe.each(Object.entries(CASES))('the line after a break that ends a column, in %s (#1861)', (_name, { markdown, ends }) => {
  const end = markdown.indexOf(LAST) + LAST.length;
  const start = end + ends.length;

  for (const editing of [true, false]) {
    describe(editing ? 'in the editing layout' : 'without it', () => {
      const doc = build(markdown, editing);
      const parts = doc.blocks.filter((b) => b.lines.length > 0);

      it('is set at the top of the second column', () => {
        expect(parts).toHaveLength(2);
        expect(parts[1]!.lines[0]!.text).toBe('Herring boxes without topses,');
        expect(parts[1]!.sourceStart).toBe(start);
      });

      it.each([undefined, 'upstream', 'downstream'] as const)('has its caret at its start, with affinity %s', (affinity) => {
        const options = affinity ? { affinity } : undefined;
        const before = caretRect(doc, end, options)!;
        const caret = caretRect(doc, start, options)!;
        expect(before.blockId).toBe(parts[0]!.id);
        expect(caret.blockId).toBe(parts[1]!.id);
        expect(caret).not.toEqual(before);
        // At the start of the line, one letter before the caret after "H".
        expect(caretRect(doc, start + 1, options)!.from.x - caret.from.x).toBeCloseTo(7, 6);
        expect(caret.from.y).toBeCloseTo(caretRect(doc, start + 1, options)!.from.y, 6);
      });

      it('is walked to from the end of the line before, and back', () => {
        expect(moveCaret(doc, markdown, { offset: end }, 'right').offset).toBe(start);
        expect(moveCaret(doc, markdown, { offset: start, affinity: 'downstream' }, 'left').offset).toBe(end);
        const caret = caretRect(doc, start, { affinity: 'downstream' })!;
        expect(caretAt(doc, caret.pageIndex, caret.from.x + 1, (caret.from.y + caret.to.y) / 2)?.offset).toBe(start);
      });
    });
  }
});

describe('the line after a forced break that ends a page (#1861)', () => {
  const markdown = `${Array.from({ length: 120 }, (_, i) => `Line number ${i} of the poem`).join('\\\n')}\n`;
  const doc = build(markdown);
  const parts = doc.blocks.filter((b) => b.lines.length > 0);

  it('has its caret at its start, on the next page', () => {
    expect(parts.length).toBeGreaterThan(1);
    for (const part of parts.slice(1)) {
      const start = part.sourceStart!;
      const before = parts[parts.indexOf(part) - 1]!;
      for (const affinity of [undefined, 'upstream', 'downstream'] as const) {
        const caret = caretRect(doc, start, affinity ? { affinity } : undefined)!;
        expect(caret.blockId, `${part.id} ${affinity}`).toBe(part.id);
        expect(caret.pageIndex).toBe(part.pageIndex);
        expect(caretRect(doc, start - 2, affinity ? { affinity } : undefined)!.blockId, `${part.id} ${affinity}`).toBe(before.id);
      }
    }
  });
});
