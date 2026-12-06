// #1827: an offset inside the marks a box is written with (the line that
// opens an exercise, the arrow of a pair to join, the bar of a word bank)
// has no character on the page. It stands in the text of the box nearest
// it, never in a text outside the box.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretRect } from '../../geometry/index.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: s.length * 7 }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const config: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};

const EXERCISES: Record<string, string> = {
  choice: ':::exercise{level=1}\nWhich of these is a star?\n\n- [ ] The Moon\n- [x] The Sun\n- [ ] Mars\n:::',
  'gaps with a bank': ':::exercise{bank level=2}\nComplete the sentences.\n\n1. A figure floats after its [[mention]].\n2. A paragraph is broken as a [[whole]].\n\n::bank[margin | column]\n:::',
  match: ':::exercise{level=2}\nMatch each output with what it is for.\n\n- PDF/X -> The printer\n- EPUB -> An e-reader\n- SCORM -> A learning platform\n:::',
  'true or false': ':::exercise{type=truefalse}\nTrue or false?\n\n- [x] The Sun is a star.\n- [ ] The Moon is a planet.\n:::',
  order: ':::exercise{type=order}\nPut them in order.\n\n1. Plant\n2. Water\n3. Grow\n:::',
  'a callout': ':::callout{type="note"}\nA note on the page.\n\nIts second paragraph.\n:::',
};

const BEFORE = 'The paragraph before the box, which ends right above it.\n\n';
const AFTER = '\n\n## The heading after\n\nAnd a paragraph.\n';

const build = (markdown: string, editing: boolean): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

/** Where the block that answers is written. */
function writtenAt(doc: VDTDocument, blockId: string): [number, number] | undefined {
  const id = blockId.replace(/-cont-\d+$/, '');
  const b = doc.blocks.find((x) => x.id === id);
  return b && b.sourceStart !== undefined && b.sourceEnd !== undefined ? [b.sourceStart, b.sourceEnd] : undefined;
}

describe('the caret at an offset inside the marks of a box (#1827)', () => {
  for (const [name, source] of Object.entries(EXERCISES)) {
    for (const editing of [false, true]) {
      const mode = editing ? ', editing' : '';
      const markdown = BEFORE + source + AFTER;
      const start = BEFORE.length;
      const end = start + source.length;

      it(`${name}: every offset of its source stands in a text of the box${mode}`, () => {
        const doc = build(markdown, editing);
        for (const affinity of [undefined, 'upstream', 'downstream'] as const) {
          for (let offset = start; offset <= end; offset++) {
            const c = caretRect(doc, offset, affinity ? { affinity } : undefined)!;
            expect(c, `offset ${offset}`).not.toBeNull();
            const at = writtenAt(doc, c.blockId);
            expect(at && at[0] >= start && at[1] <= end, `offset ${offset} (${JSON.stringify(markdown.slice(offset - 6, offset))}¦${JSON.stringify(markdown.slice(offset, offset + 6))}) is answered in ${c.blockId}, written at ${at}, affinity ${affinity}`).toBe(true);
          }
        }
      });
    }
  }

  for (const editing of [false, true]) {
    const mode = editing ? ', editing' : '';
    it(`the offsets inside the arrow of a pair stand with the nearer side${mode}`, () => {
      const markdown = BEFORE + EXERCISES.match + AFTER;
      const doc = build(markdown, editing);
      const at = (offset: number) => caretRect(doc, offset)!;
      for (const [left, right] of [['PDF/X', 'The printer'], ['EPUB', 'An e-reader'], ['SCORM', 'A learning platform']] as const) {
        const leftEnd = markdown.indexOf(left) + left.length;
        const rightStart = markdown.indexOf(right);
        expect(rightStart - leftEnd).toBe(' -> '.length);
        // After the space and after the dash: the end of the left side.
        expect(at(leftEnd + 1)).toEqual(at(leftEnd));
        expect(at(leftEnd + 2)).toEqual(at(leftEnd));
        // After the arrow's head: where the right side begins.
        expect(at(leftEnd + 3)).toEqual(at(rightStart));
        expect(at(rightStart)).not.toEqual(at(leftEnd));
        // The marker of the item: where the left side begins.
        expect(at(markdown.indexOf(left) - 1)).toEqual(at(markdown.indexOf(left)));
      }
    });

    it(`the offsets beside the bar of a bank stand with the nearer word${mode}`, () => {
      const markdown = BEFORE + EXERCISES['gaps with a bank'] + AFTER;
      const doc = build(markdown, editing);
      const at = (offset: number) => caretRect(doc, offset)!;
      const marginEnd = markdown.indexOf('margin') + 'margin'.length;
      const column = markdown.indexOf('column');
      expect(column - marginEnd).toBe(' | '.length);
      // Before the bar: after the last letter of the word before it, not
      // past the word's box.
      expect(at(marginEnd + 1)).toEqual(at(marginEnd));
      expect(at(marginEnd).from.x).toBeGreaterThan(at(marginEnd - 1).from.x);
      // After the bar: where the next word begins.
      expect(at(marginEnd + 2)).toEqual(at(column));
      expect(at(column)).not.toEqual(at(marginEnd));
    });

    it(`an offset outside the box is not drawn into it${mode}`, () => {
      const markdown = BEFORE + EXERCISES.match + AFTER;
      const doc = build(markdown, editing);
      const heading = markdown.indexOf('The heading after');
      const ofHeading = doc.blocks.find((b) => b.type === 'heading')!;
      expect(caretRect(doc, heading)!.blockId).toBe(ofHeading.id);
      expect(caretRect(doc, heading - 3)!.blockId).toBe(ofHeading.id);
      expect(caretRect(doc, 10)!.blockId).toBe(doc.blocks[0]!.id);
    });
  }
});
