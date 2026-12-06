// #1828: the caret inside a word stands at the edge of a letter as the
// word is painted, not at an even share of the word.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect, rangeRects } from '../../geometry/index.js';
import { letterStarts } from '../../geometry/wordLetters.js';
import { fontPx } from '../../geometry/fontPx.js';
import type { PostextConfig, VDTBlock, VDTDocument, VDTLine } from '../../index.js';

/** A face of narrow and wide letters, at 10 px; `AV` and `VA` are kerned. */
const WIDTHS: Record<string, number> = { i: 3, l: 3, w: 11, m: 12, I: 4, L: 8, W: 14, M: 13, A: 10, V: 10, ' ': 4, '-': 5 };
const KERNED: Record<string, number> = { AV: -2, VA: -2 };
const advance = (text: string, px = 10): number => {
  let w = 0;
  for (let i = 0; i < text.length; i++) w += (WIDTHS[text[i]!] ?? 7) + (KERNED[text.slice(i, i + 2)] ?? 0);
  return (w * px) / 10;
};

/** How many texts the canvas was asked to measure. */
let measured = 0;
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return {
      font: '',
      measureText(s: string) {
        measured++;
        return { width: advance(s, fontPx(this.font) ?? 10) };
      },
    };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const pt = (value: number) => ({ value, unit: 'pt' as const });
const TRACK = 1.5;
const config: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) }, dpi: 72 },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false }, textAlign: 'left', firstLineIndent: pt(0), fontSize: pt(10) },
  paragraphStyles: [
    { id: 'tracked', letterSpacing: pt(TRACK) },
    { id: 'small', smallCaps: true },
    { id: 'justified', textAlign: 'justify' },
  ],
};

const build = (markdown: string, editing: boolean): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

const styled = (style: string, text: string): string => `:::paragraphs{style="${style}"}\n${text}\n:::\n`;
const FILL = 'some other words that fill the measure of the line and go on to the next one after it so that the first line of the paragraph is justified to its measure';

interface Found {
  block: VDTBlock;
  line: VDTLine;
  /** The left of the word's first painted piece, in the flow frame. */
  x: number;
  /** The font size the word's pieces are painted at. */
  sizes: number[];
  pieces: string[];
}

/** The word of `doc` whose painted pieces read `painted`, and where the
 *  first of them is painted from: the line's start, then every segment
 *  before it at the width the painter gives it. */
function wordOf(doc: VDTDocument, painted: string): Found {
  for (const block of doc.blocks) {
    for (const line of block.lines) {
      const segs = line.segments ?? [];
      const spaces = segs.filter((s) => s.kind === 'space').length;
      const words = segs.reduce((w, s) => w + (s.kind === 'space' ? 0 : s.width), 0);
      const justified = block.textAlign === 'justify' && line.isLastLine === false && spaces > 0;
      const space = justified ? (block.bbox.x + block.bbox.width - line.bbox.x - words) / spaces : undefined;
      let x = line.bbox.x;
      for (let i = 0; i < segs.length; i++) {
        let text = '';
        let j = i;
        while (j < segs.length && segs[j]!.kind === 'text' && text.length < painted.length) text += segs[j++]!.text;
        if (text === painted && (j === segs.length || segs[j]!.kind !== 'text')) {
          const own = segs.slice(i, j);
          return { block, line, x, pieces: own.map((s) => s.text), sizes: own.map((s) => fontPx(s.fontString ?? block.fontString)!) };
        }
        x += segs[i]!.kind === 'space' && space !== undefined ? space : segs[i]!.width;
      }
    }
  }
  throw new Error(`no word painted ${painted}`);
}

interface Case {
  markdown: string;
  /** The word as written and as painted. */
  written: string;
  painted: string;
  /** The tracking after each letter, px. */
  track: number;
  justified?: true;
}
const CASES: Record<string, Case> = {
  'a word of narrow and wide letters': { markdown: 'Set illwm here.\n', written: 'illwm', painted: 'illwm', track: 0 },
  'a kerned word': { markdown: 'Set AVAVA here.\n', written: 'AVAVA', painted: 'AVAVA', track: 0 },
  'a word of a justified line': { markdown: styled('justified', `Set illwm here and ${FILL}.`), written: 'illwm', painted: 'illwm', track: 0, justified: true },
  'a word of a tracked paragraph': { markdown: styled('tracked', 'Set illwm here.'), written: 'illwm', painted: 'illwm', track: TRACK },
  'a word set in small capitals': { markdown: styled('small', 'Set illwm here.'), written: 'illwm', painted: 'ILLWM', track: 0 },
  'a word in small capitals that opens with a capital': { markdown: styled('small', 'Set Wilm here.'), written: 'Wilm', painted: 'WILM', track: 0 },
};

describe('the caret at the letters of a word (#1828)', () => {
  for (const [name, c] of Object.entries(CASES)) {
    for (const editing of [false, true]) {
      const mode = editing ? ', editing' : '';
      const first = c.markdown.indexOf(c.written);
      const n = c.written.length;
      const doc = build(c.markdown, editing);
      const word = wordOf(doc, c.painted);
      /** Where letter `k` of the word begins, px past the word's start:
       *  each painted piece measured in its own size, the tracking after
       *  every letter before it. */
      const edge = (k: number): number => {
        let x = c.track * k;
        let at = 0;
        word.pieces.forEach((piece, i) => {
          const part = piece.slice(0, Math.max(0, Math.min(piece.length, k - at)));
          // The last letter of a piece is kerned against nothing: the next
          // piece is painted on its own.
          x += advance(part, word.sizes[i]) + (k - at > 0 && k - at < piece.length ? KERNED[piece.slice(k - at - 1, k - at + 1)] ?? 0 : 0) * (word.sizes[i]! / 10);
          at += piece.length;
        });
        return x;
      };
      const y = word.line.baseline - 2;

      it(`${name}: the line is set as the case asks${mode}`, () => {
        if (c.justified) {
          expect(word.block.textAlign).toBe('justify');
          expect(word.line.isLastLine).toBe(false);
        }
        if (c.track > 0) expect(word.block.letterSpacing).toBeCloseTo(c.track, 6);
        if (c.painted !== c.written) expect(Math.min(...word.sizes)).toBeLessThan(fontPx(word.block.fontString)!);
        // Narrow and wide: an even share would stand a letter off.
        const even = (k: number): number => (edge(n) * k) / n;
        expect(Math.max(...Array.from({ length: n }, (_, k) => Math.abs(even(k) - edge(k))))).toBeGreaterThan(c.painted === 'AVAVA' ? 0.5 : 3);
      });

      it(`${name}: each offset stands where its letter begins, and the last where the word ends${mode}`, () => {
        for (let k = 0; k <= n; k++) {
          for (const affinity of ['upstream', 'downstream', undefined] as const) {
            const x = caretRect(doc, first + k, affinity ? { affinity } : undefined)!.from.x;
            expect(Math.abs(x - (word.x + edge(k))), `letter ${k} at ${(x - word.x).toFixed(2)}, painted at ${edge(k).toFixed(2)}`).toBeLessThan(0.5);
          }
        }
      });

      it(`${name}: a point on the left half of a letter names the offset before it, on the right half the one after${mode}`, () => {
        for (let k = 0; k < n; k++) {
          const a = word.x + edge(k);
          const b = word.x + edge(k + 1) - c.track;
          expect(caretAt(doc, 0, a + (b - a) * 0.25, y)!.offset, `left half of letter ${k}`).toBe(first + k);
          expect(caretAt(doc, 0, a + (b - a) * 0.8, y)!.offset, `right half of letter ${k}`).toBe(first + k + 1);
        }
      });

      it(`${name}: a range starts and ends at the edges of its letters${mode}`, () => {
        for (let a = 0; a < n; a++) {
          for (let b = a + 1; b <= n; b++) {
            const rects = rangeRects(doc, { start: first + a, end: first + b });
            expect(rects.length, `letters ${a} to ${b}`).toBe(1);
            expect(Math.abs(rects[0]!.rect.x - (word.x + edge(a))), `start of ${a}–${b}`).toBeLessThan(0.5);
            expect(Math.abs(rects[0]!.rect.x + rects[0]!.rect.width - (word.x + edge(b))), `end of ${a}–${b}`).toBeLessThan(0.5);
          }
        }
      });
    }
  }

  it('a letter begins where the face sets it beside the one before: the kerning of the two is taken off', () => {
    expect(Array.from(letterStarts(undefined, 'AVA', '400 10px Stub')!)).toEqual([0, 8, 16, 26]);
    expect(Array.from(letterStarts(undefined, 'illwm', '400 20px Stub')!)).toEqual([0, 6, 12, 18, 40, 64]);
  });

  it('a character inside a letter begins where the letter does', () => {
    // An `e` with a combining acute, then an astral letter (two units).
    const starts = Array.from(letterStarts(undefined, 'aé\u{1D400}i', '400 10px Stub')!);
    expect(starts[2]).toBe(starts[1]);
    expect(starts[4]).toBe(starts[3]);
    expect(starts[3]).toBeGreaterThan(starts[1]!);
    expect(starts[5]).toBeGreaterThan(starts[3]!);
  });

  it('the letters of a word are measured once for each face it is set in', () => {
    const words = Array.from({ length: 40 }, () => 'illwm wilm mill').join(' ');
    const markdown = `${words}\n\n**${words}**\n`;
    const doc = build(markdown, true);
    const sweep = (): void => {
      for (let offset = 0; offset < markdown.length; offset++) {
        const c = caretRect(doc, offset)!;
        caretAt(doc, c.pageIndex, c.from.x, (c.from.y + c.to.y) / 2);
      }
      rangeRects(doc, { start: 0, end: markdown.length });
    };
    const before = measured;
    sweep();
    const asked = measured - before;
    // Three words in two faces: their letters, the texts before each and
    // through each, each asked once however often the words come.
    expect(asked).toBeGreaterThan(0);
    expect(asked).toBeLessThan(60);
    sweep();
    expect(measured - before).toBe(asked);
  });
});
