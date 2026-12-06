// #1815: a soft hyphen or a zero-width space an author writes inside a
// word is a character of the text the line does not print. The carets of
// the letters after it stand at their letters, not a letter late.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect, rangeRects } from '../../geometry/index.js';
import type { PostextConfig, VDTDocument, VDTLine } from '../../index.js';

/** A face of narrow and wide letters; the two characters no line prints
 *  have no width. */
const WIDTHS: Record<string, number> = { i: 3, l: 3, w: 11, m: 12, '­': 0, '​': 0, ' ': 4, '-': 5 };
const advance = (text: string): number => [...text].reduce((w, c) => w + (WIDTHS[c] ?? 7), 0);
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: advance(s) }) };
  }
};

const SHY = '­';
const ZWSP = '​';
const mm = (value: number) => ({ value, unit: 'mm' as const });
const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (measure: number, optimal: boolean): PostextConfig => ({
  headings: { balancing: { enabled: false } },
  page: { width: pt(measure + 40), height: mm(210), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) }, dpi: 72 },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false }, textAlign: 'left', firstLineIndent: pt(0), optimalLineBreaking: optimal },
});

/** The word of every case: `mo`, the character no line prints, `lwim`. */
const LETTERS = 'molwim';
const CUT = 2;

interface Place {
  line: VDTLine;
  x: number;
}

/** The line of `doc` that paints `text`, and where the text starts on it. */
function painted(doc: VDTDocument, text: string): Place {
  for (const block of doc.blocks) {
    for (const line of block.lines) {
      let x = line.bbox.x;
      for (const seg of line.segments ?? []) {
        if (seg.kind === 'text' && seg.text.startsWith(text)) return { line, x };
        x += seg.width;
      }
    }
  }
  throw new Error(`no line paints ${text}`);
}

interface Case {
  markdown: (unprinted: string) => string;
  measure: number;
  optimal: boolean;
  /** The word is divided at the character. */
  divided?: true;
}
const CASES: Record<string, Case> = {
  'a word of a paragraph': { markdown: (c) => `Set mo${c}lwim. here\n`, measure: 300, optimal: true },
  'a word of a paragraph set line by line': { markdown: (c) => `Set mo${c}lwim. here\n`, measure: 300, optimal: false },
  'a word of a heading': { markdown: (c) => `# Set mo${c}lwim. here\n`, measure: 300, optimal: true },
  'a word of a list item': { markdown: (c) => `- Set mo${c}lwim. here\n`, measure: 300, optimal: true },
  'a word divided there': { markdown: (c) => `Set xx mo${c}lwim. here\n`, measure: 75, optimal: true, divided: true },
  'a word divided there, set line by line': { markdown: (c) => `Set xx mo${c}lwim. here\n`, measure: 75, optimal: false, divided: true },
};

describe('the carets of a word with a character its line does not print (#1815)', () => {
  for (const [unprinted, named] of [[SHY, 'a soft hyphen'], [ZWSP, 'a zero-width space']] as const) {
    for (const [name, c] of Object.entries(CASES)) {
      for (const editing of [false, true]) {
        const title = `${name}, ${named}${editing ? ', editing' : ''}`;
        const markdown = c.markdown(unprinted);
        const first = markdown.indexOf('mo');
        const doc = buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config(c.measure, c.optimal), createMeasurementCache());
        const head = painted(doc, 'mo');
        const tail = c.divided ? painted(doc, 'lwim') : head;
        /** The hyphen the line adds where it divides the word. */
        const added = c.divided && unprinted === SHY ? advance('-') : 0;
        /** Where letter `j` of the word begins (`LETTERS.length`: where the
         *  word ends), and on which line. */
        const letter = (j: number): Place =>
          c.divided && j >= CUT
            ? { line: tail.line, x: tail.x + advance(LETTERS.slice(CUT, j)) }
            : { line: head.line, x: head.x + advance(LETTERS.slice(0, j)) };
        /** The end of the line the word is divided on. */
        const lineEnd: Place = { line: head.line, x: head.x + advance(LETTERS.slice(0, CUT)) + added };
        const at = (offset: number, affinity?: 'upstream' | 'downstream'): { x: number; y: number } => {
          const caret = caretRect(doc, offset, affinity ? { affinity } : undefined)!;
          return { x: caret.from.x, y: caret.from.y };
        };
        const stands = (offset: number, place: Place, affinity?: 'upstream' | 'downstream'): void => {
          const caret = at(offset, affinity);
          const label = `offset ${offset - first}${affinity ? ` ${affinity}` : ''} at ${caret.x.toFixed(2)},${caret.y.toFixed(1)}`;
          expect(Math.abs(caret.x - place.x), label).toBeLessThan(0.5);
          expect(caret.y, label).toBeCloseTo(place.line.bbox.y, 3);
        };

        it(`${title}: the line is set as the case asks`, () => {
          expect(markdown[first + CUT]).toBe(unprinted);
          expect(head.line.text).not.toContain(unprinted);
          expect(tail.line === head.line).toBe(!c.divided);
          if (c.divided) expect(head.line.hyphenated === true).toBe(unprinted === SHY);
        });

        it(`${title}: each offset stands at its character`, () => {
          // The letters before the character, and the offset before it.
          for (let k = 0; k < CUT; k++) for (const side of [undefined, 'upstream', 'downstream'] as const) stands(first + k, letter(k), side);
          for (const side of [undefined, 'upstream', 'downstream'] as const) stands(first + CUT, c.divided ? lineEnd : letter(CUT), side);
          // The offset after it: where the next letter begins. Where the
          // line ends at the soft hyphen the offset is the end of that line
          // on one side and the start of the next on the other.
          const after = first + CUT + 1;
          if (c.divided && unprinted === SHY) {
            stands(after, lineEnd, 'upstream');
            stands(after, letter(CUT), 'downstream');
            const unsided = at(after);
            expect([at(after, 'upstream'), at(after, 'downstream')]).toContainEqual(unsided);
          } else {
            for (const side of [undefined, 'upstream', 'downstream'] as const) stands(after, letter(CUT), side);
          }
          // The letters after it, and the end of the word.
          for (let j = CUT + 1; j <= LETTERS.length; j++) for (const side of [undefined, 'upstream', 'downstream'] as const) stands(first + j + 1, letter(j), side);
        });

        it(`${title}: a point between two letters names the offset between them`, () => {
          /** The offsets that stand before letter `j`. */
          const between = (j: number): number[] => (j < CUT ? [first + j] : j === CUT ? [first + CUT, first + CUT + 1] : [first + j + 1]);
          for (let j = 0; j < LETTERS.length; j++) {
            const a = letter(j);
            // The letter ends where the next begins, on its own line.
            const b = a.x + advance(LETTERS[j]!);
            const y = a.line.baseline - 2;
            const left = caretAt(doc, 0, a.x + (b - a.x) * 0.25, y)!;
            expect(between(j), `left half of letter ${j}`).toContain(left.offset);
            const right = caretAt(doc, 0, a.x + (b - a.x) * 0.8, y)!;
            expect(between(j + 1), `right half of letter ${j}`).toContain(right.offset);
          }
        });

        if (!c.divided) {
          it(`${title}: a range over the character covers the letters beside it`, () => {
            const rects = rangeRects(doc, { start: first + 1, end: first + CUT + 2 });
            expect(rects.length).toBe(1);
            expect(Math.abs(rects[0]!.rect.x - letter(1).x)).toBeLessThan(0.5);
            expect(Math.abs(rects[0]!.rect.x + rects[0]!.rect.width - letter(CUT + 1).x)).toBeLessThan(0.5);
          });
        }
      }
    }
  }
});
