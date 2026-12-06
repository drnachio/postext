// #1828: every caret, click and range on a line asks where its segments
// are painted. The placement of a line is kept between calls, and made
// again when the line is not where it was placed.
import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretRect, placeLineSegments } from '../../geometry/index.js';
import type { PostextConfig, VDTBlock, VDTLine } from '../../index.js';

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): { font: string; measureText(s: string): { width: number } } {
    return { font: '', measureText: (s: string) => ({ width: s.length * 7 }) };
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const CONFIG: PostextConfig = {
  page: { width: mm(120), height: mm(160), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  bodyText: { textAlign: 'justify', hyphenation: { enabled: false } },
  layout: { layoutType: 'single' },
};
const MARKDOWN = `${Array.from({ length: 60 }, (_, i) => `word${i}`).join(' ')}\n`;

function laidOut(): { block: VDTBlock; line: VDTLine } {
  const doc = buildDocument({ markdown: MARKDOWN }, CONFIG, createMeasurementCache());
  const block = doc.blocks.find((b) => b.type === 'paragraph')!;
  return { block, line: block.lines[1]! };
}

describe('the placement of a line, kept between calls (#1828)', () => {
  it('is the same for the same question, and another for another', () => {
    const { block, line } = laidOut();
    const placed = placeLineSegments(block, line, false)!;
    expect(placeLineSegments(block, line, false)).toBe(placed);
    expect(placeLineSegments(block, line, false, true, 'en')).not.toBe(placed);
    expect(placeLineSegments(block, line, false, true, 'en')).toBe(placeLineSegments(block, line, false, true, 'en'));
    expect(placeLineSegments(block, line, true)).not.toBe(placed);
    expect(placeLineSegments(block, line, false, false)).not.toBe(placed);
    // The first question is still answered with what was kept for it.
    expect(placeLineSegments(block, line, false)).toBe(placed);
  });

  it('is made again when the line moves', () => {
    const { block, line } = laidOut();
    const before = placeLineSegments(block, line, false)!.map((p) => p.x);
    block.bbox.x += 10;
    for (const l of block.lines) l.bbox.x += 10;
    const after = placeLineSegments(block, line, false)!.map((p) => p.x);
    expect(after).toEqual(before.map((x) => x + 10));
  });

  it('is made again when the measure changes', () => {
    const { block, line } = laidOut();
    const before = placeLineSegments(block, line, false)!;
    const end = before[before.length - 1]!;
    block.bbox.width += 24;
    const after = placeLineSegments(block, line, false)!;
    expect(after).not.toBe(before);
    // A justified line fills the wider measure.
    expect(after[after.length - 1]!.x + after[after.length - 1]!.width).toBeCloseTo(end.x + end.width + 24, 6);
  });

  it('is made again when a segment changes width or the line takes other segments', () => {
    const { block, line } = laidOut();
    const before = placeLineSegments(block, line, false)!;
    // A segment is never changed in place: a wider one takes its place.
    const at = line.segments!.findIndex((s) => s.kind === 'text');
    const word = { ...line.segments![at]!, width: line.segments![at]!.width + 6 };
    line.segments = line.segments!.map((s, i) => (i === at ? word : s));
    const wider = placeLineSegments(block, line, false)!;
    expect(wider).not.toBe(before);
    expect(wider.find((p) => p.seg === word)!.width).toBe(word.width);
    line.segments = line.segments!.slice(0, -2);
    const fewer = placeLineSegments(block, line, false)!;
    expect(fewer).toHaveLength(wider.length - 2);
  });

  it('a caret asked twice stands at the same place', () => {
    const doc = buildDocument({ markdown: MARKDOWN }, CONFIG, createMeasurementCache());
    for (const offset of [0, 37, 120, MARKDOWN.length - 1]) expect(caretRect(doc, offset)).toEqual(caretRect(doc, offset));
  });
});
