import { describe, expect, it } from 'vitest';
import type { VDTDocument, VDTPage } from 'postext';
import { changeBetween, documentsAlike, offsetAfter, pagesAlike, sameValue } from '../alike.js';
import { anchorPage } from '../relayout.js';

/** A page as the build makes it, as far as the comparison reads it: one
 *  column, one paragraph of two lines that share their source map. */
function page(text = 'walked the hives', shift = 0): VDTPage {
  const sourceMap = [10 + shift, 11 + shift, 12 + shift];
  const line = (y: number, words: string) => ({ bbox: { x: 50, y, width: 200, height: 16 }, baseline: y + 12, segments: [{ text: words, x: 0, width: 80 }], plainStart: 0, plainEnd: words.length });
  const block = { id: 'b1', type: 'paragraph', pageIndex: 3, sourceStart: 10 + shift, sourceEnd: 40 + shift, sourceMap, lines: [line(40, text), line(56, 'at dawn')] };
  return { index: 3, width: 300, height: 420, contentArea: { x: 50, y: 40, width: 200, height: 340 }, columns: [{ blocks: [block] }] } as unknown as VDTPage;
}

const doc = (pages: VDTPage[], more: Record<string, unknown> = {}): VDTDocument =>
  ({ pages, blocks: [], config: { page: { backgroundColor: '#fff' } }, trimOffset: 0, baselineGrid: 16, converged: true, iterationCount: 2, metadata: {}, ...more }) as unknown as VDTDocument;

describe('pagesAlike', () => {
  it('holds for a copy of the page', () => {
    expect(pagesAlike(page(), structuredClone(page()))).toBe(true);
  });
  it('holds when only the places in the source moved', () => {
    expect(pagesAlike(page('walked the hives', 0), page('walked the hives', 7))).toBe(true);
  });
  it('fails when a word changed', () => {
    expect(pagesAlike(page('walked the hives'), page('walked the hivex'))).toBe(false);
  });
  it('fails when a line moved', () => {
    const b = page();
    (b.columns[0]!.blocks[0]!.lines[1] as { baseline: number }).baseline += 1;
    expect(pagesAlike(page(), b)).toBe(false);
  });
  it('fails when one page has a member the other lacks', () => {
    const b = page() as VDTPage & { background?: string };
    b.background = '#f5efe1';
    expect(pagesAlike(page(), b)).toBe(false);
    expect(pagesAlike(b, page())).toBe(false);
  });
  it('takes a member set to undefined for an absent one', () => {
    const b = page() as VDTPage & { background?: string };
    b.background = undefined;
    expect(pagesAlike(page(), b)).toBe(true);
  });
  it('fails for pages of another size or place', () => {
    expect(pagesAlike(page(), { ...page(), width: 301 })).toBe(false);
    expect(pagesAlike(page(), { ...page(), index: 4 })).toBe(false);
  });
  it('compares what two members share once, and ends on a cycle', () => {
    const a = page() as VDTPage & { self?: unknown };
    const b = page() as VDTPage & { self?: unknown };
    a.self = a;
    b.self = b;
    expect(pagesAlike(a, b)).toBe(true);
  });
  it('takes objects that are not plain (a bitmap) by identity', () => {
    const bitmap = new Uint8Array([1, 2, 3]);
    const a = { ...page(), art: bitmap } as unknown as VDTPage;
    expect(pagesAlike(a, { ...page(), art: bitmap } as unknown as VDTPage)).toBe(true);
    expect(pagesAlike(a, { ...page(), art: new Uint8Array([1, 2, 3]) } as unknown as VDTPage)).toBe(false);
  });
});

describe('documentsAlike', () => {
  it('leaves the pages, the reports and the lists of places out', () => {
    const a = doc([page()], { warnings: [{ kind: 'loose', sourceStart: 4 }], indexMarks: [{ sourceStart: 4, pageIndex: 0 }], iterationCount: 2 });
    const b = doc([page('other')], { warnings: [], indexMarks: [{ sourceStart: 9, pageIndex: 0 }], iterationCount: 3 });
    expect(documentsAlike(a, b)).toBe(true);
  });
  it('fails when the configuration differs', () => {
    expect(documentsAlike(doc([]), doc([], { config: { page: { backgroundColor: '#f5efe1' } } }))).toBe(false);
  });
  it('fails when the trim or the binding differs', () => {
    expect(documentsAlike(doc([]), doc([], { trimOffset: 9 }))).toBe(false);
    expect(documentsAlike(doc([]), doc([], { binding: 'right' }))).toBe(false);
  });
});

describe('sameValue', () => {
  it('compares plain values deeply', () => {
    expect(sameValue([{ x: 1, quad: [{ x: 0, y: 0 }] }], [{ x: 1, quad: [{ x: 0, y: 0 }] }])).toBe(true);
    expect(sameValue([{ x: 1 }], [{ x: 2 }])).toBe(false);
    expect(sameValue(undefined, [])).toBe(false);
    expect(sameValue(Number.NaN, Number.NaN)).toBe(true);
  });
});

describe('changeBetween and offsetAfter', () => {
  it('finds a letter typed', () => {
    const change = changeBetween('The keeper walked', 'The keeper xwalked');
    expect(change).toEqual({ at: 11, removed: 0, added: 1 });
    expect(offsetAfter(4, change)).toBe(4);
    expect(offsetAfter(11, change)).toBe(11);
    expect(offsetAfter(12, change)).toBe(13);
  });
  it('finds a stretch replaced, and sends what was inside it to its start', () => {
    const change = changeBetween('one two three four', 'one 2 four');
    expect(change).toEqual({ at: 4, removed: 9, added: 1 });
    expect(offsetAfter(8, change)).toBe(4);
    expect(offsetAfter(14, change)).toBe(6);
  });
  it('does not count a repeated letter twice', () => {
    expect(changeBetween('aaa', 'aaaa')).toEqual({ at: 3, removed: 0, added: 1 });
    expect(changeBetween('aaaa', 'aaa')).toEqual({ at: 3, removed: 1, added: 0 });
  });
  it('answers no change for equal texts', () => {
    const change = changeBetween('same', 'same');
    expect(change).toEqual({ at: 4, removed: 0, added: 0 });
    expect(offsetAfter(2, change)).toBe(2);
  });
});

describe('anchorPage', () => {
  const boxes = [0, 1, 2].map((i) => ({ top: 16 + i * 416, left: 0, width: 300, height: 400 }));
  it('is the page the top of the view is on', () => {
    expect(anchorPage(boxes, 0)).toBe(0);
    expect(anchorPage(boxes, 300)).toBe(0);
    expect(anchorPage(boxes, 500)).toBe(1);
  });
  it('is the next page when the top of the view is between two', () => {
    expect(anchorPage(boxes, 420)).toBe(1);
  });
  it('is the last page past the end, and none without pages', () => {
    expect(anchorPage(boxes, 5000)).toBe(2);
    expect(anchorPage([], 0)).toBe(-1);
  });
});
