import { describe, expect, it } from 'vitest';
import { fontPx } from '../fontPx.js';
import { JUSTIFIED, RIGHT_TO_LEFT, build, stopAt } from './kit.js';
import type { PostextConfig } from '../../types.js';

// #1805: a space typed where a block begins is as wide as a space, and the
// caret after it stands where the first letter starts. A measurer glues
// the opening spaces to the word after them; left in that word's segment
// they would share its width with its letters, and the caret, placed
// inside a segment by its share of the characters, would stand inside
// the first letter. Here a space and a no-break space are a quarter of an
// em and every letter half an em, as in a face that tells them apart.

const NO_BREAK = ' ';

class NarrowSpaceCtx {
  font = '10px Test';
  letterSpacing = '0px';
  measureText(s: string): TextMetrics {
    const em = Number(fontPx(this.font)?.[1] ?? 10);
    let width = 0;
    for (const ch of s) width += ch === ' ' || ch === NO_BREAK ? em / 4 : em / 2;
    return { width, actualBoundingBoxAscent: em * 0.8, actualBoundingBoxDescent: em * 0.04, actualBoundingBoxLeft: 0, actualBoundingBoxRight: width } as TextMetrics;
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): NarrowSpaceCtx {
    return new NarrowSpaceCtx();
  }
};

const left = (config: PostextConfig): PostextConfig => ({ ...config, bodyText: { ...config.bodyText, textAlign: 'left' } } as PostextConfig);

describe('the spaces a block opens with, in a face whose letters are wider than its space', () => {
  for (const [name, open] of [['a paragraph', ''], ['a heading', '## '], ['a list item', '- ']] as const) {
    it(`${name}: each is a space wide, and the first letter starts after the last`, () => {
      const config = left(JUSTIFIED.config);
      const markdown = `${open}  Two words`;
      const doc = build(markdown, config);
      const plain = build(`${open}Two words`, config);
      const at = open.length;
      const stops = [0, 1, 2, 3].map((k) => stopAt(doc, at + k).at);
      const space = stops[1]! - stops[0]!;
      const letter = stops[3]! - stops[2]!;
      expect(space).toBeGreaterThan(0);
      expect(stops[2]! - stops[1]!).toBeCloseTo(space, 6);
      expect(letter).toBeCloseTo(space * 2, 6);
      // The text starts two spaces further in than without them.
      const first = stopAt(plain, at);
      expect(stops[0]).toBeCloseTo(first.at, 6);
      expect(stopAt(plain, at + 1).at - first.at).toBeCloseTo(letter, 6);
      // The spaces are a run of their own, before the word.
      const line = doc.blocks.find((b) => b.lines[0]?.text.startsWith('  Two'))!.lines[0]!;
      const segments = line.segments!.filter((s) => !s.inserted);
      expect(segments.slice(0, 2).map((s) => [s.kind, s.text])).toEqual([['text', '  '], ['text', 'Two']]);
      expect(segments[0]!.width).toBeCloseTo(space * 2, 6);
      expect(segments[1]!.width).toBeCloseTo(letter * 3, 6);
    });
  }

  it('right to left: the spaces stand to the right of their word, each a space wide', () => {
    const { a, config } = RIGHT_TO_LEFT;
    const doc = build(`  ${a}`, config);
    const stops = Array.from({ length: a.length + 3 }, (_, k) => stopAt(doc, k).at);
    const space = stops[0]! - stops[1]!;
    expect(space).toBeGreaterThan(0);
    expect(stops[1]! - stops[2]!).toBeCloseTo(space, 6);
    expect(stops[2]! - stops[3]!).toBeCloseTo(space * 2, 6);
    for (let k = 1; k < stops.length; k++) expect(stops[k]!).toBeLessThan(stops[k - 1]!);
    expect(stops[0]).toBeCloseTo(stopAt(build(a, config), 0).at, 6);
  });

  it('a justified paragraph of several lines keeps them as wide: they do not stretch', () => {
    const doc = build(`  ${JUSTIFIED.long}`, JUSTIFIED.config);
    const one = build(` ${JUSTIFIED.long}`, JUSTIFIED.config);
    expect(stopAt(doc, 2).at - stopAt(doc, 0).at).toBeCloseTo((stopAt(one, 1).at - stopAt(one, 0).at) * 2, 6);
    expect(doc.blocks[0]!.lines.length).toBeGreaterThan(1);
  });
});
