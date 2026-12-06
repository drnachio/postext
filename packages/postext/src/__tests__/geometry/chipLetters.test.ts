// #1825: the caret among the letters of a chip stands at the edge of a
// letter as the chip is painted, not at an even share of the chip's text.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
import { letterEdges } from '../../geometry/chipLetters.js';
import type { PostextConfig, VDTChip, VDTDocument } from '../../index.js';

/** A face of narrow and wide letters, as a canvas measures it. */
const WIDTHS: Record<string, number> = { i: 3, l: 3, w: 11, m: 12, I: 4, L: 8, W: 14, M: 13, ' ': 4, '⌘': 12, F: 8 };
const advance = (text: string): number => [...text].reduce((w, c) => w + (WIDTHS[c] ?? 7), 0);

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: advance(s) }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const pt = (value: number) => ({ value, unit: 'pt' as const });
const TRACK = 1.5;
const config: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) }, dpi: 72 },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false }, textAlign: 'left' },
  chipStyles: [
    { id: 'state', borderWidth: pt(0.5), paddingX: { value: 0.5, unit: 'em' } },
    { id: 'key', borderWidth: pt(1), paddingX: pt(4), bold: true, minWidth: pt(60) },
  ],
  paragraphStyles: [{ id: 'caps', textTransform: 'uppercase', letterSpacing: pt(TRACK) }],
};

const build = (markdown: string, editing: boolean): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

/** The chip of a document and where its text is painted from: the left
 *  of its segment, then its margin, border and padding. */
function chipOf(doc: VDTDocument): { chip: VDTChip; textX: number; y: number } {
  for (const block of doc.blocks) {
    for (const line of block.lines) {
      let x = line.bbox.x;
      for (const seg of line.segments ?? []) {
        if (seg.chip) return { chip: seg.chip, textX: x + seg.chip.marginLeft + seg.chip.borderWidth + seg.chip.paddingX, y: line.baseline - 2 };
        x += seg.width;
      }
    }
  }
  throw new Error('no chip');
}

interface Case {
  markdown: string;
  /** The chip's words as they are painted. */
  painted: string;
  /** The tracking after each letter, px. */
  track: number;
}
const CASES: Record<string, Case> = {
  'narrow and wide letters': { markdown: 'Press :chip[illwm]{style="state"} to go on.\n', painted: 'illwm', track: 0 },
  'a chip of no style': { markdown: 'Press :chip[illwm] to go on.\n', painted: 'illwm', track: 0 },
  'a bold chip with a least width': { markdown: 'Press :chip[wil]{style="key"} to go on.\n', painted: 'wil', track: 0 },
  'a chip with a space in it': { markdown: 'Press :chip[⌘ F]{style="state"} to go on.\n', painted: '⌘ F', track: 0 },
  'a chip set in capitals and tracked': { markdown: ':::paragraphs{style="caps"}\nPress :chip[illwm]{style="state"} to go on.\n:::\n', painted: 'ILLWM', track: TRACK },
};

describe('the caret at the letters of a chip (#1825)', () => {
  for (const [name, c] of Object.entries(CASES)) {
    for (const editing of [false, true]) {
      const mode = editing ? ', editing' : '';
      const first = c.markdown.indexOf(':chip[') + ':chip['.length;
      const n = c.painted.length;
      /** Where letter `k` begins, px past the start of the chip's text. */
      const edge = (k: number): number => advance(c.painted.slice(0, k)) + c.track * k;

      it(`${name}: each offset stands where its letter begins, and the last where the text ends${mode}`, () => {
        const doc = build(c.markdown, editing);
        const { chip, textX } = chipOf(doc);
        expect(chip.runs.map((r) => r.text).join('')).toBe(c.painted);
        for (let k = 0; k <= n; k++) {
          for (const affinity of ['upstream', 'downstream', undefined] as const) {
            const x = caretRect(doc, first + k, affinity ? { affinity } : undefined)!.from.x;
            expect(Math.abs(x - (textX + edge(k))), `letter ${k} at ${x - textX}, painted at ${edge(k)}`).toBeLessThan(0.5);
          }
        }
      });

      it(`${name}: a point on the left half of a letter names the offset before it, on the right half the one after${mode}`, () => {
        const doc = build(c.markdown, editing);
        const { textX, y } = chipOf(doc);
        for (let k = 0; k < n; k++) {
          const a = textX + edge(k);
          const b = textX + edge(k + 1) - c.track;
          expect(caretAt(doc, 0, a + (b - a) * 0.25, y)!.offset, `left half of letter ${k}`).toBe(first + k);
          expect(caretAt(doc, 0, a + (b - a) * 0.75, y)!.offset, `right half of letter ${k}`).toBe(first + k + 1);
        }
      });
    }
  }

  it('the letters of a run take the tracking its width holds, one share after each', () => {
    const edges = Array.from(letterEdges(undefined, 'illwm', '400 10px Stub', advance('illwm') + 5 * 2)!);
    expect(edges).toEqual([0, 5, 10, 15, 28, 42]);
  });

  it('a run with no room over its letters is set as measured', () => {
    expect(Array.from(letterEdges(undefined, 'illwm', '400 10px Stub', advance('illwm'))!)).toEqual([0, 3, 6, 9, 20, 32]);
  });
});
