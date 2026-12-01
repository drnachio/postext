import { describe, expect, it } from 'vitest';
import { buildDocument } from 'postext';
import type { PostextConfig } from 'postext';
import { rangePieces } from './reviewGeometry.js';
import { reviewBoxes } from './reviewMarks.js';

// A suggestion's text found on a laid-out page: the pieces of the lines
// it covers, and an insertion's point, where the struck line, the caret
// and the tag are drawn.

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx { return new StubCtx(); }
};

const config: PostextConfig = {
  page: { width: { value: 120, unit: 'mm' }, height: { value: 200, unit: 'mm' } },
  bodyText: { textAlign: 'left', firstLineIndent: { value: 0, unit: 'mm' } },
  locale: 'es',
};

const md = 'La hidrocefalia severa del lactante se trata con una derivación ventricular, que se revisa a menudo durante los primeros años de vida del niño.\n\nOtro párrafo.';
const doc = buildDocument({ markdown: md }, config);
const at = (word: string) => md.indexOf(word);

describe('rangePieces', () => {
  it('covers a word on its line, inside the line, on its baseline', () => {
    const from = at('severa');
    const [page] = rangePieces(doc, from, from + 'severa'.length);
    expect(page!.pageIndex).toBe(0);
    expect(page!.pieces).toHaveLength(1);
    const p = page!.pieces[0]!;
    const line = doc.blocks[0]!.lines[0]!;
    // Six glyphs at seven px each.
    expect(p.x2 - p.x1).toBeCloseTo(42, 0);
    expect(p.x1).toBeGreaterThan(line.bbox.x);
    expect(p.y).toBe(line.bbox.y);
    expect(p.baseline).toBeGreaterThan(p.y);
    expect(p.baseline).toBeLessThanOrEqual(p.y + p.height);
  });

  it('gives a piece for each line a range runs over', () => {
    const block = doc.blocks[0]!;
    expect(block.lines.length).toBeGreaterThan(2);
    const [page] = rangePieces(doc, at('lactante'), at('primeros'));
    expect(page!.pieces.length).toBeGreaterThanOrEqual(2);
    const ys = page!.pieces.map((p) => p.y);
    expect([...ys].sort((a, b) => a - b)).toEqual(ys);
  });

  it('gives an insertion its point, between two words', () => {
    const from = at('severa');
    const [page] = rangePieces(doc, from, from);
    const p = page!.pieces[0]!;
    expect(p.x1).toBe(p.x2);
    const word = rangePieces(doc, from, from + 1)[0]!.pieces[0]!;
    expect(p.x1).toBeCloseTo(word.x1, 3);
  });

  it('finds nothing outside the text', () => {
    expect(rangePieces(doc, md.length + 10, md.length + 20)).toEqual([]);
  });
});

describe('reviewBoxes', () => {
  it('marks the margin and draws the change on the text', () => {
    const from = at('severa');
    const marks = reviewBoxes(doc, [{ from, to: from + 6, selected: false, kind: 'sustitucion', text: 'grave' }]).get(0)!;
    expect(marks.boxes.length).toBeGreaterThan(0);
    expect(marks.shapes.map((s) => s.type).sort()).toEqual(['line', 'tag']);
  });
});
