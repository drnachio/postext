// #1811: a chip is one character of its paragraph, set as a box, and its
// words are text a person writes. The caret has a place before each of
// its letters and after the last, in order along the line.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretBlocks, caretRect, chipTextAt, moveCaret, rangeRects } from '../../geometry/index.js';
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
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
  chipStyles: [
    { id: 'state', borderWidth: { value: 0.5, unit: 'pt' }, paddingX: { value: 0.5, unit: 'em' } },
    { id: 'flat', borderWidth: { value: 0, unit: 'pt' }, paddingX: { value: 0, unit: 'em' } },
  ],
};

const build = (markdown: string, editing: boolean): VDTDocument =>
  buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());

const CHIPS: Record<string, string> = {
  'a chip of a style': 'Press :chip[allow]{style="state"} to go on.\n',
  'a chip of no style': 'Press :chip[allow] to go on.\n',
  'a chip without padding': 'Press :chip[allow]{style="flat"} to go on.\n',
  'a chip of two words': 'Press :chip[Ctrl F]{style="state"} to go on.\n',
  'a chip that opens its paragraph': ':chip[allow]{style="state"} goes first.\n',
  'a chip that closes its paragraph': 'The last word is :chip[allow]{style="state"}\n',
  'a chip in a list item': '- Press :chip[allow]{style="state"} to go on.\n- And then stop.\n',
};

const at = (doc: VDTDocument, offset: number, affinity: 'upstream' | 'downstream' = 'downstream') => caretRect(doc, offset, { affinity })!;

describe('the caret among the letters of a chip (#1811)', () => {
  for (const [name, markdown] of Object.entries(CHIPS)) {
    for (const editing of [false, true]) {
      const mode = editing ? ', editing' : '';
      const open = markdown.indexOf(':chip[');
      const first = open + ':chip['.length;
      const words = markdown.slice(first, markdown.indexOf(']', first));
      const close = markdown.indexOf(/\]\{/.test(markdown) ? '}' : ']', first) + 1;

      it(`${name}: every offset of its words has a place of its own, in order along the line${mode}`, () => {
        const doc = build(markdown, editing);
        const xs = Array.from({ length: words.length + 1 }, (_, k) => at(doc, first + k).from.x);
        for (let k = 1; k < xs.length; k++) expect(xs[k], JSON.stringify(xs)).toBeGreaterThan(xs[k - 1]! + 1);
        // Without a side asked, too.
        const plain = Array.from({ length: words.length + 1 }, (_, k) => caretRect(doc, first + k)!.from.x);
        expect(plain).toEqual(xs);
        // All on the chip's line.
        const ys = new Set(Array.from({ length: words.length + 1 }, (_, k) => at(doc, first + k).from.y.toFixed(1)));
        expect(ys.size).toBe(1);
      });

      it(`${name}: its first letter stands inside the box's near side and its last inside the far side${mode}`, () => {
        const doc = build(markdown, editing);
        const before = at(doc, open, 'downstream').from.x;
        const after = at(doc, close, 'upstream').from.x;
        expect(at(doc, first).from.x).toBeGreaterThanOrEqual(before);
        expect(at(doc, first + words.length).from.x).toBeLessThanOrEqual(after);
        expect(after - before).toBeGreaterThan(words.length * 5);
      });

      it(`${name}: a click on a letter answers that letter, and the caret comes back to the click${mode}`, () => {
        const doc = build(markdown, editing);
        for (let k = 0; k <= words.length; k++) {
          const c = at(doc, first + k);
          const hit = caretAt(doc, c.pageIndex, c.from.x + (k < words.length ? 0.25 : -0.25), (c.from.y + c.to.y) / 2)!;
          expect(hit.offset, `letter ${k}`).toBe(first + k);
          const back = caretRect(doc, hit.offset, hit.affinity ? { affinity: hit.affinity } : undefined)!;
          expect(back.from.x).toBeCloseTo(c.from.x, 2);
        }
      });

      it(`${name}: a click on a side of its box answers the place before it or after it${mode}`, () => {
        const doc = build(markdown, editing);
        const before = caretRect(doc, open)!;
        const after = caretRect(doc, close)!;
        const y = (before.from.y + before.to.y) / 2;
        // The same place may be the first letter's, where the box has no padding.
        const places = (c: NonNullable<ReturnType<typeof caretAt>>) => caretRect(doc, c.offset, c.affinity ? { affinity: c.affinity } : undefined)!.from.x;
        expect(places(caretAt(doc, before.pageIndex, before.from.x + 0.25, y)!)).toBeCloseTo(before.from.x, 2);
        if (after.from.y === before.from.y) expect(places(caretAt(doc, after.pageIndex, after.from.x - 0.25, y)!)).toBeCloseTo(after.from.x, 2);
      });

            it(`${name}: Right and Left walk its letters one by one${mode}`, () => {
        const doc = build(markdown, editing);
        let caret = moveCaret(doc, markdown, { offset: first, affinity: 'downstream' }, 'right');
        const right = [caret.offset];
        for (let k = 2; k <= words.length; k++) right.push((caret = moveCaret(doc, markdown, caret, 'right')).offset);
        expect(right).toEqual(Array.from({ length: words.length }, (_, k) => first + k + 1));
        const left: number[] = [];
        for (let k = 0; k < words.length; k++) left.push((caret = moveCaret(doc, markdown, caret, 'left')).offset);
        expect(left).toEqual(Array.from({ length: words.length }, (_, k) => first + words.length - k - 1));
      });

      it(`${name}: the arrows cross the chip from the text before it to the text after it${mode}`, () => {
        const doc = build(markdown, editing);
        const from = Math.max(0, open - 2);
        const to = Math.min(markdown.trimEnd().length, close + 2);
        let caret: ReturnType<typeof moveCaret> = { offset: from, affinity: 'downstream' };
        const seen: number[] = [];
        for (let i = 0; i < 40 && caret.offset < to; i++) seen.push((caret = moveCaret(doc, markdown, caret, 'right')).offset);
        expect(caret.offset).toBeGreaterThanOrEqual(to);
        for (let k = 0; k <= words.length; k++) expect(seen, JSON.stringify(seen)).toContain(first + k);
        for (let i = 1; i < seen.length; i++) expect(seen[i]).toBeGreaterThan(seen[i - 1]!);
        const xs = seen.map((o) => at(doc, o, 'upstream').from.x);
        for (let i = 1; i < xs.length; i++) expect(xs[i], JSON.stringify(xs)).toBeGreaterThanOrEqual(xs[i - 1]!);
      });

      it(`${name}: a selection of some of its letters is painted on those letters${mode}`, () => {
        const doc = build(markdown, editing);
        const rects = rangeRects(doc, { start: first + 1, end: first + 3 });
        expect(rects.length).toBe(1);
        const xs = rects[0]!.quad.map((q) => q.x);
        expect(Math.min(...xs)).toBeCloseTo(at(doc, first + 1).from.x, 1);
        expect(Math.max(...xs)).toBeCloseTo(at(doc, first + 3).from.x, 1);
        // From the text before the chip to one of its letters: one piece.
        if (open >= 2) {
          const over = rangeRects(doc, { start: open - 2, end: first + 2 });
          expect(over.length).toBe(1);
          const ox = over[0]!.quad.map((q) => q.x);
          expect(Math.min(...ox)).toBeCloseTo(at(doc, open - 2).from.x, 1);
          expect(Math.max(...ox)).toBeCloseTo(at(doc, first + 2).from.x, 1);
        }
      });
    }
  }
});

describe('the letters of a chip in a right-to-left text (#1811)', () => {
  const markdown = '\u0627\u0636\u063A\u0637 :chip[\u0645\u0648\u0627\u0641\u0642]{style="state"} \u0644\u0644\u0645\u062A\u0627\u0628\u0639\u0629.\n';
  const first = markdown.indexOf(':chip[') + ':chip['.length;
  const rtl = (editing: boolean): VDTDocument =>
    buildDocument({ markdown, ...(editing ? { editing: true } : {}) }, { ...config, locale: 'ar' } as PostextConfig, createMeasurementCache());
  for (const editing of [false, true]) {
    it(`each has a place of its own, from right to left${editing ? ', editing' : ''}`, () => {
      const doc = rtl(editing);
      const xs = Array.from({ length: 6 }, (_, k) => at(doc, first + k).from.x);
      for (let k = 1; k < xs.length; k++) expect(xs[k], JSON.stringify(xs)).toBeLessThan(xs[k - 1]! - 1);
      for (let k = 0; k < 6; k++) {
        const c = at(doc, first + k);
        const hit = caretAt(doc, c.pageIndex, c.from.x + (k < 5 ? -0.25 : 0.25), (c.from.y + c.to.y) / 2)!;
        expect(hit.offset, `letter ${k}`).toBe(first + k);
      }
    });
  }
});


describe('the words of a chip as they were written (#1818)', () => {
  const textAt = (doc: VDTDocument, offset: number) => {
    for (const block of caretBlocks(doc)) {
      if (block.sourceStart! > offset || block.sourceEnd! < offset) continue;
      const found = chipTextAt(block, offset);
      if (found) return found;
    }
    return null;
  };

  it('among the letters the chip gives its words and where each is written', () => {
    const markdown = 'Press :chip[allow *it*]{style="state"} to go on.\n';
    const doc = build(markdown, true);
    const a = markdown.indexOf('allow');
    const i = markdown.indexOf('it*');
    for (const offset of [a, a + 3, i + 1, i + 2]) {
      expect(textAt(doc, offset), `at ${offset}`).toEqual({ text: 'allow it', map: [a, a + 1, a + 2, a + 3, a + 4, a + 5, i, i + 1] });
    }
  });

  it('before the box and after it there is no chip', () => {
    const markdown = 'Press :chip[allow]{style="state"} to go on.\n';
    const doc = build(markdown, true);
    expect(textAt(doc, markdown.indexOf(':chip'))).toBeNull();
    expect(textAt(doc, markdown.indexOf(' to go'))).toBeNull();
    expect(textAt(doc, 2)).toBeNull();
  });

  it('a word of an exercise\'s bank is read the same way', () => {
    const markdown = ':::exercise{bank}\nComplete the sentence.\n\n1. The roots take in [[water]].\n\n::bank[stone | wind]\n:::\n';
    const doc = build(markdown, true);
    const w = markdown.indexOf('wind');
    expect(textAt(doc, w + 2)).toEqual({ text: 'wind', map: [w, w + 1, w + 2, w + 3] });
    const s = markdown.indexOf('stone');
    expect(textAt(doc, s + 5)?.text).toBe('stone');
  });
});
