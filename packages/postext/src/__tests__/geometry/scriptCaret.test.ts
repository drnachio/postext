// #1816: the caret in a superscript and in a subscript takes the script's
// own box, and a subscript set under a superscript has three places for
// its three stops.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect, moveCaret } from '../../geometry/index.js';
import { fontPx } from '../../geometry/fontPx.js';
import type { CaretLine, PostextConfig, VDTBlock, VDTDocument, VDTLine, VDTLineSegment } from '../../index.js';

/** A face of narrow and wide letters, at 10 px. */
const WIDTHS: Record<string, number> = { i: 3, l: 3, w: 11, m: 12, ' ': 4, ',': 3 };
const advance = (text: string, px = 10): number => ([...text].reduce((w, c) => w + (WIDTHS[c] ?? 7), 0) * px) / 10;
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return {
      font: '',
      measureText(s: string) {
        return { width: advance(s, fontPx(this.font) ?? 10) };
      },
    };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const pt = (value: number) => ({ value, unit: 'pt' as const });
const config: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) }, dpi: 72 },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false }, textAlign: 'left', firstLineIndent: pt(0), fontSize: pt(10) },
};
const build = (markdown: string, editing: boolean): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

interface Found {
  block: VDTBlock;
  line: VDTLine;
  seg: VDTLineSegment;
  /** Where the segment is painted from. */
  x: number;
}

/** The script segment of `doc` that prints `text`. */
function script(doc: VDTDocument, text: string): Found {
  for (const block of doc.blocks) {
    for (const line of block.lines) {
      let x = line.bbox.x;
      for (const seg of line.segments ?? []) {
        if (seg.script && seg.text === text) return { block, line, seg, x };
        x += seg.width;
      }
    }
  }
  throw new Error(`no script prints ${text}`);
}

const place = (c: CaretLine | null): string => (c ? `${c.from.x.toFixed(2)},${c.from.y.toFixed(2)},${c.to.y.toFixed(2)}` : 'none');
const height = (c: CaretLine): number => c.to.y - c.from.y;
/** The width of a script's own letters. */
const own = (f: Found): number => advance(f.seg.text, fontPx(f.seg.fontString)!);

for (const editing of [false, true]) {
  const mode = editing ? ', editing' : '';

  describe(`a subscript set under a superscript${mode} (#1816)`, () => {
    for (const [name, sub, sup] of [['the two as wide', 'x', '1'], ['the subscript wider', 'mm', 'i'], ['the superscript wider', 'i', 'mw']] as const) {
      const markdown = `Take p~${sub}~^${sup}^, then.\n`;
      const doc = build(markdown, editing);
      const [a, b] = [script(doc, sub), script(doc, sup)];
      // The offsets of the source: the first letter of each script, the
      // offset after its last, the two marks between them.
      const subAt = markdown.indexOf(`~${sub}~`) + 1;
      const supAt = markdown.indexOf(`^${sup}^`) + 1;
      const [subEnd, supEnd] = [subAt + sub.length, supAt + sup.length];
      const at = (offset: number, affinity?: 'upstream' | 'downstream'): CaretLine => caretRect(doc, offset, affinity ? { affinity } : undefined)!;
      const lineTop = a.line.bbox.y;
      const lineBottom = a.line.bbox.y + a.line.bbox.height;

      it(`${name}: the two are set one over the other`, () => {
        expect(a.seg.stacked).toBe(true);
        expect(a.seg.width).toBe(0);
        expect(b.x).toBe(a.x);
        expect(a.seg.script).toBe('sub');
        expect(b.seg.script).toBe('sup');
        expect(b.seg.width).toBeCloseTo(Math.max(own(a), own(b)), 6);
      });

      it(`${name}: before, between and after the two the caret has three places, each in the box of its script`, () => {
        const before = at(subAt, 'downstream');
        const afterSub = at(subEnd, 'upstream');
        const beforeSup = at(supAt, 'downstream');
        const afterSup = at(supEnd, 'upstream');
        expect(new Set([before, afterSub, beforeSup, afterSup].map(place)).size).toBe(4);
        // Along the line: each script from the x they share to the end of
        // its own letters.
        expect(before.from.x).toBeCloseTo(a.x, 6);
        expect(Math.abs(afterSub.from.x - (a.x + own(a)))).toBeLessThan(0.5);
        expect(beforeSup.from.x).toBeCloseTo(a.x, 6);
        expect(Math.abs(afterSup.from.x - (a.x + own(b)))).toBeLessThan(0.5);
        // Across it: the subscript at the foot, the superscript at the
        // top, both shorter than the line and inside it.
        for (const c of [before, afterSub, beforeSup, afterSup]) {
          expect(height(c)).toBeLessThan(a.line.bbox.height * 0.75);
          expect(height(c)).toBeGreaterThan(a.line.bbox.height * 0.4);
          expect(c.from.y).toBeGreaterThanOrEqual(lineTop);
          expect(c.to.y).toBeLessThanOrEqual(lineBottom);
        }
        expect(place(afterSub).split(',').slice(1)).toEqual(place(before).split(',').slice(1));
        expect(place(afterSup).split(',').slice(1)).toEqual(place(beforeSup).split(',').slice(1));
        expect(before.from.y).toBeGreaterThan(beforeSup.from.y + 1);
        expect(before.to.y).toBeGreaterThan(beforeSup.to.y + 1);
      });

      it(`${name}: without a side the caret stands in the script its offset is written in`, () => {
        expect(place(at(subAt))).toBe(place(at(subAt, 'downstream')));
        expect(place(at(subEnd))).toBe(place(at(subEnd, 'upstream')));
        expect(place(at(supAt))).toBe(place(at(supAt, 'downstream')));
        expect(place(at(supEnd))).toBe(place(at(supEnd, 'upstream')));
        // Between the two marks: one of the two places of that stop.
        expect([place(at(subEnd, 'upstream')), place(at(supAt, 'downstream'))]).toContain(place(at(subEnd + 1)));
        // Outside the marks, in the text beside the pair: as tall as the
        // line, before the pair and after its advance.
        const outside = [at(subAt - 1), at(supEnd + 1)];
        for (const c of outside) expect(height(c)).toBeCloseTo(a.line.bbox.height, 6);
        expect(outside[0]!.from.x).toBeCloseTo(a.x, 6);
        expect(outside[1]!.from.x).toBeCloseTo(a.x + b.seg.width, 6);
        // Every offset of the pair stands at the place of one of its sides.
        for (let offset = subAt - 1; offset <= supEnd + 1; offset++) {
          expect([place(at(offset, 'upstream')), place(at(offset, 'downstream'))], `offset ${offset}`).toContain(place(at(offset)));
        }
      });

      it(`${name}: a point on the subscript and one on the superscript name offsets of each`, () => {
        const low = at(subAt, 'downstream');
        const high = at(supAt, 'downstream');
        const [yLow, yHigh] = [low.to.y - 0.5, high.from.y + 0.5];
        const ask = (x: number, y: number) => {
          const hit = caretAt(doc, 0, x, y)!;
          return { offset: hit.offset, at: place(caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined)) };
        };
        // The first letter of each, on its left half; the last, on its
        // right half: the offset after it, inside the script's marks.
        const [subFirst, supFirst] = [advance(sub[0]!, fontPx(a.seg.fontString)!), advance(sup[0]!, fontPx(b.seg.fontString)!)];
        expect(ask(a.x + subFirst * 0.25, yLow)).toEqual({ offset: subAt, at: place(low) });
        expect(ask(a.x + supFirst * 0.25, yHigh)).toEqual({ offset: supAt, at: place(high) });
        expect(ask(a.x + own(a) - 0.5, yLow)).toEqual({ offset: subEnd, at: place(at(subEnd, 'upstream')) });
        expect(ask(a.x + own(b) - 0.5, yHigh)).toEqual({ offset: supEnd, at: place(at(supEnd, 'upstream')) });
      });

      it(`${name}: the arrows walk the three stops, each at its own place`, () => {
        const walk = (move: 'right' | 'left', from: { offset: number; affinity: 'upstream' | 'downstream' }, steps: number): string[] => {
          const seen: string[] = [];
          let caret = from;
          for (let k = 0; k < steps; k++) {
            const next = moveCaret(doc, markdown, caret, move)!;
            caret = { offset: next.offset, affinity: next.affinity };
            seen.push(place(at(caret.offset, caret.affinity)));
          }
          return seen;
        };
        const stops = sub.length + sup.length;
        const right = walk('right', { offset: subAt, affinity: 'downstream' }, stops);
        expect(new Set([place(at(subAt, 'downstream')), ...right]).size).toBe(stops + 1);
        expect(right[sub.length - 1]).toBe(place(at(subEnd, 'upstream')));
        expect(right[stops - 1]).toBe(place(at(supEnd, 'upstream')));
        const left = walk('left', { offset: supEnd, affinity: 'upstream' }, stops);
        expect(new Set([place(at(supEnd, 'upstream')), ...left]).size).toBe(stops + 1);
        expect(left[sup.length - 1]).toBe(place(at(supAt, 'downstream')));
        expect(left[stops - 1]).toBe(place(at(subAt, 'downstream')));
      });
    }
  });

  describe(`a script alone${mode} (#1816)`, () => {
    for (const [name, mark, kind] of [['a superscript', '^', 'sup'], ['a subscript', '~', 'sub']] as const) {
      const markdown = `Take m${mark}wi${mark} then.\n`;
      const doc = build(markdown, editing);
      const s = script(doc, 'wi');
      const first = markdown.indexOf('wi');
      const at = (offset: number, affinity?: 'upstream' | 'downstream'): CaretLine => caretRect(doc, offset, affinity ? { affinity } : undefined)!;

      it(`${name}: the caret among its letters takes its box, the one beside it the line's`, () => {
        expect(s.seg.script).toBe(kind);
        const inside = [at(first), at(first + 1), at(first + 2)];
        for (const c of inside) expect(height(c)).toBeLessThan(s.line.bbox.height * 0.75);
        expect(new Set(inside.map((c) => place(c).split(',').slice(1).join())).size).toBe(1);
        const size = fontPx(s.seg.fontString)!;
        expect(inside[0]!.from.x).toBeCloseTo(s.x, 6);
        expect(Math.abs(inside[1]!.from.x - (s.x + advance('w', size)))).toBeLessThan(0.5);
        expect(Math.abs(inside[2]!.from.x - (s.x + advance('wi', size)))).toBeLessThan(0.5);
        // Raised or lowered about the middle of the line.
        const middle = s.line.bbox.y + s.line.bbox.height / 2;
        const own = (inside[0]!.from.y + inside[0]!.to.y) / 2;
        if (kind === 'sup') expect(own).toBeLessThan(middle);
        else expect(own).toBeGreaterThan(middle);
        // Before the mark that opens it and after the one that closes it.
        for (const c of [at(first - 1), at(first + 3)]) expect(height(c)).toBeCloseTo(s.line.bbox.height, 6);
        expect(at(first - 1).from.x).toBeCloseTo(s.x, 6);
        expect(at(first + 3).from.x).toBeCloseTo(s.x + s.seg.width, 6);
      });

      it(`${name}: a point after its last letter, on the script, names the offset inside its marks`, () => {
        const end = at(first + 2);
        const hit = caretAt(doc, 0, end.from.x - 0.5, (end.from.y + end.to.y) / 2)!;
        expect(hit.offset).toBe(first + 2);
        expect(place(caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined))).toBe(place(end));
      });
    }
  });
}
