import { describe, expect, it } from 'vitest';
import { measureBlock } from '../../measure/index.js';
import { buildDocument } from '../../pipeline/index.js';
import { caretAt, caretRect } from '../../geometry/index.js';
import { segmentLetters } from '../../geometry/segmentLetters.js';

class Metrics {
  font = '';
  measureText(s: string): { width: number } {
    let width = 0;
    for (const c of s) width += c === '\u3000' ? 14 : 7;
    return { width };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): Metrics { return new Metrics(); }
};

const font = '14px Test';
const source = 'abc def\u3000ghi\u3000jkl now.';

describe('the advance of a hanging ideographic space (#2541)', () => {
  for (const optimal of [false, true]) {
    for (const inset of [false, true]) {
      it('reserves the printed gap once ' + JSON.stringify({ optimal, inset }), () => {
        const first = measureBlock(source, font, inset ? 81 : 51, 18, {
          textAlign: 'justify', optimal,
          ...(inset ? { lineInsets: [{ fromLine: 0, toLine: 3, startInsetPx: 20, endInsetPx: 10 }] } : {}),
        }).lines[0]!;
        expect(first.text).toBe('abc def\u3000');
        expect(first.bbox.width).toBe(49);
        expect(first.segments?.map(s => [s.text, s.width])).toEqual([['abc', 21], [' ', 7], ['def\u3000', 35]]);
        expect(first.justifiedSpaceRatio).toBeCloseTo(9 / 7);
        expect(first.measure).toEqual({ x: inset ? 20 : 0, width: 65, wrap: true });
      });
    }
  }

  it('keeps a space within the normal measure when the entire word fits', () => {
    const first = measureBlock(source, font, 65, 18, { textAlign: 'justify', optimal: false }).lines[0]!;
    expect(first.text).toBe('abc def\u3000');
    expect(first.bbox.width).toBe(63);
    expect(first.measure).toBeUndefined();
    expect(first.justifiedSpaceRatio).toBeCloseTo(9 / 7);
  });

  it('uses the actual Latin advances on both sides of the gap and leaves CJK cells alone', () => {
    const letters = (text: string) => segmentLetters({ fontString: font }, { kind: 'text', text, width: 35 }, text.length, false, undefined);
    expect(letters('abc\u3000')?.font).toBe(font);
    expect(letters('日\u3000本')).toBeUndefined();
  });
});

it('lets the caret at the edge of the hung character hit the same source position', () => {
  const pt = (value: number) => ({ value, unit: 'pt' as const });
  const doc = buildDocument({ markdown: source }, {
    page: { width: pt(87), height: pt(364), dpi: 72,
      margins: { top: pt(18), right: pt(18), bottom: pt(18), left: pt(18) } },
    layout: { layoutType: 'single' },
    bodyText: { textAlign: 'justify', fontSize: pt(14), lineHeight: pt(18), firstLineIndent: pt(0),
      optimalLineBreaking: false, hyphenation: { enabled: false } },
  });
  const first = doc.blocks[0]!.lines[0]!;
  expect(first.text).toBe('abc def\u3000');
  const end = caretRect(doc, 8, { affinity: 'upstream' })!;
  expect(end.from.x).toBeCloseTo(18 + 51 + 14);
  const mid = (end.from.y + end.to.y) / 2;
  expect(caretAt(doc, end.pageIndex, end.from.x, mid)?.offset).toBe(8);
  expect(caretAt(doc, end.pageIndex, end.from.x + 2, mid)).toBeNull();
});

it('accepts a roundoff at a block edge after testing exact hits in neighboring blocks (#2543)', () => {
  const pt = (value: number) => ({ value, unit: 'pt' as const });
  const doc = buildDocument({ markdown: 'abc\u3000\n\ndef' }, {
    page: { width: pt(100), height: pt(364), dpi: 72,
      margins: { top: pt(18), right: pt(18), bottom: pt(18), left: pt(18) } },
    layout: { layoutType: 'single' },
    bodyText: { textAlign: 'right', fontSize: pt(14), lineHeight: pt(18), firstLineIndent: pt(0) },
  });
  const { x, y, width, height } = doc.blocks[0]!.bbox;
  const edge = x + width;
  const mid = y + height / 2;
  const step = Number.EPSILON * 64;
  expect(edge).toBe(82);
  expect(caretAt(doc, 0, edge, mid)?.offset).toBe(4);
  expect(caretAt(doc, 0, edge + step, mid)?.offset).toBe(4);
  expect(caretAt(doc, 0, edge + 1e-8, mid)).toBeNull();
  const next = doc.blocks[1]!;
  // Put the second block flush against the first. Its exact containment
  // takes precedence over a point just beyond the first block's foot.
  const neighbor = { ...next, bbox: { ...next.bbox, y: y + height } };
  const joined = { ...doc, blocks: [doc.blocks[0]!, neighbor] };
  expect(caretAt(joined, 0, edge, y + height + step)?.offset).toBe(9);
});

describe('an ideographic space split from a word (#2543)', () => {
  for (const optimal of [false, true]) {
    it('paints the detached cell at its measured width ' + JSON.stringify({ optimal }), () => {
      const narrow = measureBlock('abc \u3000def\u3000ghi now.', font, 22, 18, { textAlign: 'justify', optimal });
      const cell = narrow.lines.find(l => l.text === '\u3000')!;
      expect(cell.bbox.width).toBe(14);
      expect(cell.segments).toEqual([{ kind: 'text', text: '\u3000', width: 14 }]);
      expect(cell.justifiedSpaceRatio).toBeUndefined();
      expect(cell.justifiedSpaceLimitRatio).toBeUndefined();
    });

    it('only adjusts the ordinary gap before a full cell ' + JSON.stringify({ optimal }), () => {
      const wide = measureBlock('abc \u3000def\u3000ghi now.', font, 43, 18, { textAlign: 'justify', optimal });
      const first = wide.lines[0]!;
      expect(first.text).toBe('abc \u3000');
      expect(first.segments?.map(s => [s.kind, s.text, s.width]))
        .toEqual([['text', 'abc', 21], ['space', ' ', 7], ['text', '\u3000', 14]]);
      expect(first.justifiedSpaceRatio).toBeCloseTo(8 / 7);
    });
  }

  it('retains the remainder of an overwide segment when the last grapheme stands alone', () => {
    const { lines } = measureBlock('abcdef\u3000ghi now.', font, 22, 18, { textAlign: 'right', optimal: false });
    expect(lines.map(l => l.text).slice(0, 3)).toEqual(['abc', 'def', '\u3000']);
    expect(lines[2]!.segments).toEqual([{ kind: 'text', text: '\u3000', width: 14 }]);
  });
});
