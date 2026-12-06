// #1836: a word of an exercise's bank is a chip whose first letter is
// written at the chip's own offset. The caret before that letter stands at
// the letter, inside the box, as every other stop of the word does.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect, moveCaret, rangeRects } from '../../geometry/index.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

/** Every character measures 7 px. */
const LETTER = 7;
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: s.length * LETTER }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const config: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { hyphenation: { enabled: false } },
};

const MARKDOWN = ':::exercise{bank}\nComplete the sentence.\n\n1. The roots take in [[water]].\n\n::bank[stone | wind]\n:::\n';
const WORDS = ['stone', 'wind'];
const AFFINITIES = ['downstream', 'upstream', undefined] as const;

const build = (editing: boolean): VDTDocument => buildDocument({ markdown: MARKDOWN, ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());
const at = (doc: VDTDocument, offset: number, affinity?: 'upstream' | 'downstream') => caretRect(doc, offset, affinity ? { affinity } : undefined)!;

describe('the caret before the first letter of a word of a bank (#1836)', () => {
  for (const editing of [false, true]) {
    const mode = editing ? ', editing' : '';
    const doc = build(editing);

    for (const word of WORDS) {
      const first = MARKDOWN.indexOf(word);

      it(`${word}: the first letter is as wide as the others between its two stops${mode}`, () => {
        const xs = Array.from({ length: word.length + 1 }, (_, k) => at(doc, first + k, 'downstream').from.x);
        for (let k = 1; k < xs.length; k++) expect(xs[k]! - xs[k - 1]!, `letter ${k}`).toBeCloseTo(LETTER, 2);
      });

      it(`${word}: the stop before its first letter is the same with each affinity and without one${mode}`, () => {
        const places = AFFINITIES.map((a) => at(doc, first, a));
        for (const p of places) expect(p).toEqual(places[0]);
      });

      it(`${word}: a selection of its first two letters begins at the first letter, inside the box${mode}`, () => {
        const two = rangeRects(doc, { start: first, end: first + 2 });
        expect(two.length).toBe(1);
        expect(two[0]!.rect.x).toBeCloseTo(at(doc, first).from.x, 2);
        expect(two[0]!.rect.width).toBeCloseTo(2 * LETTER, 2);
        // The whole word selected is its box, wider than its letters.
        const box = rangeRects(doc, { start: first, end: first + word.length })[0]!.rect;
        expect(box.x).toBeLessThan(two[0]!.rect.x - 1);
        expect(box.width).toBeGreaterThan(word.length * LETTER + 2);
      });

      it(`${word}: a click on the stop, and one on the box's edge before it, answer the word's first offset${mode}`, () => {
        const c = at(doc, first);
        const y = (c.from.y + c.to.y) / 2;
        expect(caretAt(doc, c.pageIndex, c.from.x + 0.25, y)!.offset).toBe(first);
        expect(caretAt(doc, c.pageIndex, c.from.x - LETTER, y)!.offset).toBe(first);
      });

      it(`${word}: the arrows walk its letters one by one from the first stop and back${mode}`, () => {
        let caret: ReturnType<typeof moveCaret> = { offset: first, affinity: 'downstream' };
        const right: number[] = [];
        for (let k = 1; k <= word.length; k++) right.push((caret = moveCaret(doc, MARKDOWN, caret, 'right')).offset);
        expect(right).toEqual(Array.from({ length: word.length }, (_, k) => first + k + 1));
        const left: number[] = [];
        for (let k = 0; k < word.length; k++) left.push((caret = moveCaret(doc, MARKDOWN, caret, 'left')).offset);
        expect(left).toEqual(Array.from({ length: word.length }, (_, k) => first + word.length - k - 1));
        expect(at(doc, caret.offset, caret.affinity).from.x).toBeCloseTo(at(doc, first).from.x, 2);
      });
    }

    it(`every press of an arrow moves the caret, from the start of the first word to the end of the last and back${mode}`, () => {
      const stone = MARKDOWN.indexOf('stone');
      const wind = MARKDOWN.indexOf('wind');
      const stops = [...Array.from({ length: 6 }, (_, k) => stone + k), ...Array.from({ length: 5 }, (_, k) => wind + k)];
      let caret: ReturnType<typeof moveCaret> = { offset: stops[0]!, affinity: 'downstream' };
      const right: number[] = [];
      for (let k = 1; k < stops.length; k++) right.push((caret = moveCaret(doc, MARKDOWN, caret, 'right')).offset);
      expect(right).toEqual(stops.slice(1));
      const left: number[] = [];
      for (let k = 1; k < stops.length; k++) left.push((caret = moveCaret(doc, MARKDOWN, caret, 'left')).offset);
      expect(left).toEqual(stops.slice(0, -1).reverse());
      // The end of a word is one place: where its last letter ends.
      const end = at(doc, stone + 5, 'upstream');
      expect(end).toEqual(at(doc, stone + 5, 'downstream'));
      expect(end.from.x - at(doc, stone + 4).from.x).toBeCloseTo(LETTER, 2);
    });

    it(`the offsets of the bar between two words stand at the end of the one and at the start of the other${mode}`, () => {
      const bar = MARKDOWN.indexOf('|', MARKDOWN.indexOf('::bank'));
      const stone = MARKDOWN.indexOf('stone');
      const wind = MARKDOWN.indexOf('wind');
      expect(at(doc, bar).from.x).toBeCloseTo(at(doc, stone + 'stone'.length).from.x, 2);
      expect(at(doc, bar + 1).from.x).toBeCloseTo(at(doc, wind).from.x, 2);
      // The bracket that opens the bank: the start of its first word.
      expect(at(doc, stone - 1).from.x).toBeCloseTo(at(doc, stone).from.x, 2);
    });
  }

  it('a chip written with its marks keeps the place before its box', () => {
    const markdown = 'Press :chip[allow] to go on.\n';
    const chip = buildDocument({ markdown, editing: true }, config, createMeasurementCache());
    const own = markdown.indexOf(':chip');
    const first = own + ':chip['.length;
    expect(at(chip, first).from.x).toBeGreaterThan(at(chip, own).from.x);
    expect(at(chip, first + 1).from.x - at(chip, first).from.x).toBeCloseTo(LETTER, 2);
  });
});
