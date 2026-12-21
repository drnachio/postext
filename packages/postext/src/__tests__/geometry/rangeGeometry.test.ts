import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { blockAt, caretAt, caretRect, rangeRects, wordAt, wordRangeAt, type TextRect } from '../../geometry/rangeGeometry.js';
import type { VDTDocument } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';
import type { FrameConfig } from '../../composed/types.js';
import { installSizedStub } from '../vertical/stub.js';
import { PAGE8_CONFIG, PAGE8_RESOURCES } from '../composed/fixtures/page8.js';

// #1761: where a Markdown range is painted, and the caret under a point,
// read off the VDT with the placement the backends paint with.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });
const mm = (value: number) => ({ value, unit: 'mm' as const });

const PARA = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const LATIN = ['# The apiary', '', ...Array.from({ length: 12 }, () => [PARA, '']).flat()].join('\n');

const latinConfig = (extra: Partial<PostextConfig> = {}): PostextConfig => ({
  locale: 'en',
  page: { width: pt(300), height: pt(360), margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(14), textAlign: 'justify' },
  headings: { balancing: { enabled: false } },
  ...extra,
});

const HLM = '此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去，而借「通靈」之說，撰此《石頭記》一書也。';
const VERTICAL = Array.from({ length: 8 }, () => HLM).join('\n\n');
const verticalConfig: PostextConfig = {
  locale: 'zh-Hant',
  page: { width: pt(300), height: pt(420), margins: { top: pt(30), right: pt(30), bottom: pt(30), left: pt(30) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
  headings: { balancing: { enabled: false } },
  layout: { writingMode: 'vertical-rl' },
};

const centre = (r: TextRect) => ({
  x: (r.quad[0].x + r.quad[1].x + r.quad[2].x + r.quad[3].x) / 4,
  y: (r.quad[0].y + r.quad[1].y + r.quad[2].y + r.quad[3].y) / 4,
});

/** Every character of the first `count` characters of `markdown` from
 *  `from` that the pages show: the caret at the centre of its piece lands
 *  on one of its two boundaries. */
function roundTrip(doc: VDTDocument, markdown: string, from: number, count: number): number {
  let checked = 0;
  for (let i = from; i < Math.min(markdown.length, from + count); i++) {
    if (/\s/.test(markdown[i]!)) continue;
    const pieces = rangeRects(doc, { start: i, end: i + 1 });
    if (pieces.length !== 1) continue;
    const piece = pieces[0]!;
    const c = centre(piece);
    const hit = caretAt(doc, piece.pageIndex, c.x, c.y);
    expect(hit, `char ${i} ${JSON.stringify(markdown[i])}`).not.toBeNull();
    expect([i, i + 1], `char ${i} ${JSON.stringify(markdown[i])}`).toContain(hit!.offset);
    checked++;
  }
  return checked;
}

describe('rangeRects on a justified page', () => {
  const doc = buildDocument({ markdown: LATIN }, latinConfig(), createMeasurementCache());
  const first = LATIN.indexOf(PARA);

  it('gives one piece for a word, upright, on its line, with the baseline under it', () => {
    const start = first + PARA.indexOf('hives');
    const [piece, ...rest] = rangeRects(doc, { start, end: start + 'hives'.length });
    expect(rest).toEqual([]);
    expect(piece!.upright).toBe(true);
    expect(piece!.rect.width).toBeGreaterThan(10);
    expect(piece!.baseline[0].y).toBeGreaterThan(piece!.rect.y);
    expect(piece!.baseline[0].y).toBeLessThanOrEqual(piece!.rect.y + piece!.rect.height);
    // The quad is the rect when upright.
    expect(piece!.quad[0]).toEqual({ x: piece!.rect.x, y: piece!.rect.y });
  });

  it('splits a range over a line break into one piece per line', () => {
    const pieces = rangeRects(doc, { start: first, end: first + PARA.length });
    const lines = new Set(pieces.map((p) => Math.round(p.rect.y)));
    expect(lines.size).toBeGreaterThan(2);
    expect(pieces.length).toBe(lines.size);
  });

  it('reaches over two pages in page order', () => {
    const pieces = rangeRects(doc, { start: first, end: LATIN.length });
    const pages = pieces.map((p) => p.pageIndex);
    expect(new Set(pages).size).toBeGreaterThan(1);
    expect(pages).toEqual([...pages].sort((a, b) => a - b));
  });

  it('is empty for an empty range and reorders a reversed one', () => {
    expect(rangeRects(doc, { start: first + 3, end: first + 3 })).toEqual([]);
    expect(rangeRects(doc, { start: first + 9, end: first + 3 })).toEqual(rangeRects(doc, { start: first + 3, end: first + 9 }));
  });

  it('puts the caret back on every character it shows', () => {
    expect(roundTrip(doc, LATIN, first, PARA.length)).toBeGreaterThan(150);
  });

  it('draws the caret at the start edge of a character, across the line', () => {
    const at = first + PARA.indexOf('dawn');
    const caret = caretRect(doc, at)!;
    const [piece] = rangeRects(doc, { start: at, end: at + 4 });
    expect(caret.pageIndex).toBe(piece!.pageIndex);
    expect(caret.from.x).toBeCloseTo(piece!.rect.x, 3);
    expect(caret.from.y).toBeCloseTo(piece!.rect.y, 3);
    expect(caret.to.y).toBeCloseTo(piece!.rect.y + piece!.rect.height, 3);
  });

  it('finds the word and the paragraph under a point', () => {
    const at = first + PARA.indexOf('keeper');
    const c = centre(rangeRects(doc, { start: at + 2, end: at + 3 })[0]!);
    expect(wordAt(doc, 0, c.x, c.y, LATIN)).toMatchObject({ start: at, end: at + 'keeper'.length, pageIndex: 0 });
    expect(blockAt(doc, 0, c.x, c.y)).toMatchObject({ start: first, end: first + PARA.length });
  });

  it('answers null off the text', () => {
    expect(caretAt(doc, 0, 1, 1)).toBeNull();
    expect(caretAt(doc, 99, 50, 50)).toBeNull();
  });
});

describe('rangeRects on a right-to-left page', () => {
  const doc = buildDocument({ markdown: LATIN }, latinConfig({ direction: 'rtl', page: { width: pt(300), height: pt(360), margins: { top: pt(30), bottom: pt(30), left: pt(50), right: pt(26) } } }), createMeasurementCache());
  const first = LATIN.indexOf(PARA);

  it('mirrors the pieces onto the sheet and keeps the caret on each character', () => {
    expect(doc.pages[0]!.flow?.writingMode).toBe('horizontal-tb');
    expect(roundTrip(doc, LATIN, first, PARA.length)).toBeGreaterThan(150);
  });
});

describe('rangeRects on a vertical page', () => {
  const doc = buildDocument({ markdown: VERTICAL }, verticalConfig, createMeasurementCache());

  it('stands a range down its column: taller than wide, turned', () => {
    const [piece] = rangeRects(doc, { start: 0, end: 8 });
    expect(piece!.upright).toBeUndefined();
    expect(piece!.rect.height).toBeGreaterThan(piece!.rect.width);
  });

  it('keeps the caret on each character', () => {
    expect(roundTrip(doc, VERTICAL, 0, HLM.length * 2)).toBeGreaterThan(40);
  });
});

describe('rangeRects in a turned composed frame', () => {
  const base = PAGE8_CONFIG.pageTemplates![0]!;
  const tab: FrameConfig = {
    name: 't-turned', layer: 1, width: mm(60), rotate: 30,
    placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(20), y: mm(20) } },
  } as never;
  const config: PostextConfig = { ...PAGE8_CONFIG, locale: 'es', pageTemplates: [{ ...base, frames: [...(base.frames ?? []), tab] } as never] };
  const markdown = `::::page{template="tema-cajas" tema="Retos"}
# El dinero

Cada familia necesita alimentos.

:::frame{slot="t-turned"}
Pestaña girada sobre la página
:::
::::
`;
  const doc = buildDocument({ markdown, resources: PAGE8_RESOURCES }, config, createMeasurementCache());
  const start = markdown.indexOf('Pestaña');

  it('turns the pieces with the frame and keeps the caret on each character', () => {
    const [piece] = rangeRects(doc, { start, end: start + 'Pestaña'.length });
    expect(piece).toBeDefined();
    expect(piece!.upright).toBeUndefined();
    // The top edge runs 30° down from horizontal.
    const angle = Math.atan2(piece!.quad[1].y - piece!.quad[0].y, piece!.quad[1].x - piece!.quad[0].x) * 180 / Math.PI;
    expect(angle).toBeCloseTo(30, 0);
    expect(roundTrip(doc, markdown, start, 'Pestaña girada'.length)).toBeGreaterThan(8);
  });
});

describe('wordRangeAt', () => {
  it('takes the word round an offset and leaves Markdown syntax out', () => {
    const md = 'A **bold** word and _another_ one.';
    expect(wordRangeAt(md, md.indexOf('old'))).toEqual({ start: 4, end: 8 });
    expect(wordRangeAt(md, md.indexOf('another'))).toEqual({ start: 21, end: 28 });
    expect(wordRangeAt(md, 1)).toEqual({ start: 0, end: 1 });
    expect(wordRangeAt(md, md.indexOf('**'))).toBeNull();
  });

  it('keeps the word inside bounds', () => {
    expect(wordRangeAt('alphabet', 4, { within: { start: 2, end: 6 } })).toEqual({ start: 2, end: 6 });
  });
});

describe('coincident caret edges on a mirrored page (#2555)', () => {
  for (const width of [223, 336, 420, 692]) {
    it('keeps the first logical segment at the shared boundary at ' + width + ' pt', () => {
      const markdown = 'ABC كتاب المسافر 2026 ABC';
      const inset = pt(20);
      const doc = buildDocument({ markdown }, {
        locale: 'ar', direction: 'rtl',
        page: { width: pt(width), height: pt(310), dpi: 72,
          margins: { top: inset, right: inset, bottom: inset, left: inset } },
        layout: { layoutType: 'single' },
        bodyText: { fontSize: pt(9.9), lineHeight: pt(16), firstLineIndent: pt(0),
          textAlign: 'justify', optimalLineBreaking: false, hyphenation: { enabled: false } },
      }, createMeasurementCache());
      const at = caretRect(doc, 0, { affinity: 'downstream' })!;
      const mid = (at.from.y + at.to.y) / 2;
      const click = (dx: number) => caretAt(doc, at.pageIndex, at.from.x + dx, mid)?.offset;
      expect(click(-0.00001)).toBe(3);
      expect(click(0.00001)).toBe(0);
      expect(click(0)).toBe(0);
    });
  }
});

describe('the visible space after closing Markdown (#2554)', () => {
  for (const word of ['red', '**red**', '[red](https://example.org)', '`red`']) {
    it('distinguishes the start of the line from the close of ' + word, () => {
      for (const gap of ['\u2003', '\u00a0']) {
        const before = 'echo ' + word;
        const markdown = before + gap;
        const doc = buildDocument({ markdown }, {
          locale: 'en', direction: 'rtl',
          page: { width: pt(310), height: pt(310), dpi: 72,
            margins: { top: pt(20), right: pt(20), bottom: pt(20), left: pt(20) } },
          layout: { layoutType: 'single' },
          bodyText: { fontSize: pt(10), lineHeight: pt(16), firstLineIndent: pt(0), textAlign: 'left' },
        }, createMeasurementCache());
        const start = caretRect(doc, 0, { affinity: 'downstream' })!;
        const space = caretRect(doc, before.length, { affinity: 'downstream' })!;
        const y = (space.from.y + space.to.y) / 2;
        const click = (dx: number) => caretAt(doc, space.pageIndex, space.from.x + dx, y)?.offset;
        expect(start.from.x).toBeCloseTo(space.from.x);
        expect(click(-0.00001)).toBe(before.length);
        expect(click(0.00001)).toBe(0);
        expect(click(0)).toBe(word === 'red' ? 0 : before.length);
      }
    });
  }
});
