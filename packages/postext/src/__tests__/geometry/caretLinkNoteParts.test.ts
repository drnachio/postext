// #1820: the note of a printed link takes the source range of the
// paragraph that calls it. Where that paragraph goes on in the next
// column, the caret of an offset of its text stands on a line of the
// paragraph, never in the note.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
import type { PostextConfig, VDTBlock, VDTDocument } from '../../index.js';

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: s.length * 7 }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const config = (hyphenate: boolean): PostextConfig => ({
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(105), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  bodyText: { hyphenation: { enabled: hyphenate } },
  layout: { layoutType: 'double' },
  links: { print: 'notes', show: 'url' },
});

const words = (from: number, count: number, word: string): string => Array.from({ length: count }, (_, i) => `${word}${from + i}`).join(' ');
/** A paragraph with a link near its start, long enough for two columns
 *  and more: of short words, and of words a line divides. */
const TEXTS: Record<string, { markdown: string; hyphenate: boolean }> = {
  'a paragraph cut between two words': {
    markdown: `${words(0, 12, 'word')} [the official page](https://example.com/docs/start) ${words(12, 400, 'word')}\n\nThe paragraph after it.\n`,
    hyphenate: false,
  },
  'a paragraph of words its lines divide': {
    markdown: `${words(0, 6, 'understanding')} [the official page](https://example.com/docs/start) ${words(6, 200, 'representation')}\n\nThe paragraph after it.\n`,
    hyphenate: true,
  },
};

const isNote = (b: VDTBlock): boolean => b.footnoteNote !== undefined;
const place = (c: ReturnType<typeof caretRect>): string => (c ? `${c.pageIndex}:${c.from.x.toFixed(2)},${c.from.y.toFixed(2)},${c.to.y.toFixed(2)}` : 'none');

for (const [name, text] of Object.entries(TEXTS)) {
  const end = text.markdown.indexOf('\n\n');
  for (const editing of [false, true]) {
    const mode = editing ? ', editing' : '';
    const build = (): VDTDocument => buildDocument({ markdown: text.markdown, ...(editing ? { editing: true } : {}) }, config(text.hyphenate), createMeasurementCache());
    const parts = (doc: VDTDocument): VDTBlock[] =>
      doc.blocks.filter((b) => !isNote(b) && b.sourceStart !== undefined && b.sourceStart < end && b.lines.length > 0).sort((a, b) => a.sourceStart! - b.sourceStart!);

    describe(`${name}, whose link prints as a note${mode} (#1820)`, () => {
      const doc = build();
      const all = parts(doc);
      const note = doc.blocks.find(isNote)!;

      it('the paragraph goes on in the next column, and the note takes its range', () => {
        expect(all.length).toBeGreaterThan(1);
        expect(all[1]!.pageIndex).toBe(all[0]!.pageIndex);
        expect(note.footnoteNote).toMatch(/^__postext-link:/);
        expect(note.sourceStart).toBe(0);
        expect(note.sourceEnd).toBeGreaterThanOrEqual(all[0]!.sourceEnd!);
        expect(note.pageIndex).toBe(all[0]!.pageIndex);
      });

      it('every offset of the paragraph stands on one of its lines, with a side and without', () => {
        const ids = new Set(all.map((b) => b.id));
        for (let offset = 0; offset <= end; offset++) {
          for (const affinity of [undefined, 'upstream', 'downstream'] as const) {
            const caret = caretRect(doc, offset, affinity ? { affinity } : undefined)!;
            expect(ids.has(caret.blockId), `offset ${offset}${affinity ? `, ${affinity}` : ''} in ${caret.blockId}`).toBe(true);
          }
        }
      });

      it('the offsets where a column ends stand at the end of its last line, and a click there answers them', () => {
        for (const part of all.slice(0, -1)) {
          for (const offset of [part.sourceEnd! - 1, part.sourceEnd!]) {
            const caret = caretRect(doc, offset)!;
            expect(caret.blockId, `offset ${offset}`).toBe(part.id);
            const last = part.lines[part.lines.length - 1]!;
            expect(caret.from.y).toBeCloseTo(last.bbox.y, 3);
            // On the caret's middle, then a quarter of a pixel inside the
            // line: a caret at a line's end stands on the edge of its block.
            const y = (caret.from.y + caret.to.y) / 2;
            const back = [0, -0.25].map((dx) => caretAt(doc, caret.pageIndex, caret.from.x + dx, y)).filter((hit) => hit !== null)
              .map((hit) => place(caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined)));
            expect(back, `a click on the caret of ${offset}`).toContain(place(caret));
          }
        }
      });
    });

    it(`${name}${mode}: where no line of the paragraph holds an offset, the nearest text answers, not the note (#1820)`, () => {
      // A layout whose first part ends a character short of its range: the
      // offset that closes the column is on none of the part's lines.
      const doc = build();
      const [first] = parts(doc);
      const last = first!.lines[first!.lines.length - 1]!;
      last.plainEnd! -= 1;
      if (last.hangingSpaces) delete last.hangingSpaces;
      const caret = caretRect(doc, first!.sourceEnd!)!;
      expect(doc.blocks.find((b) => b.id === caret.blockId)!.footnoteNote).toBeUndefined();
    });
  }
}
