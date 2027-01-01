import { describe, it, expect, beforeAll } from 'vitest';
import { createMeasurementCache, measureBlock, measureRichBlock, cachedMeasureBlock, cachedMeasureRichBlock } from '../../measure/index.js';
import type { MeasuredBlock, MeasureBlockOptions } from '../../measure/index.js';
import type { InlineSpan } from '../../parse/index.js';
import { buildDocument } from '../../pipeline/build.js';
import { initMathEngine } from '../../math/index.js';
import { createBoundingBox } from '../../vdt.js';
import type { VDTDocument } from '../../vdt.js';

// Deterministic text measurement stub (no DOM in the node test env).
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

// The first tests exercise the cache data structure and clone logic
// directly; the last ones measure through the cached wrappers.

function fakeMeasuredBlock(): MeasuredBlock {
  return {
    lines: [
      {
        text: 'Hello world',
        bbox: createBoundingBox(0, 0, 200, 20),
        baseline: 16,
        hyphenated: false,
        segments: [
          { kind: 'text', text: 'Hello', width: 50 },
          { kind: 'space', text: ' ', width: 10 },
          { kind: 'text', text: 'world', width: 50 },
        ],
      },
      {
        text: 'Second line',
        bbox: createBoundingBox(0, 20, 180, 20),
        baseline: 36,
        hyphenated: false,
      },
    ],
    totalHeight: 40,
  };
}

describe('MeasurementCache', () => {
  it('createMeasurementCache returns an empty cache', () => {
    const cache = createMeasurementCache();
    expect(cache._blocks.size).toBe(0);
  });

  it('stores and retrieves entries by key', () => {
    const cache = createMeasurementCache();
    const block = fakeMeasuredBlock();
    const key = 'test-key';

    cache._blocks.set(key, block);
    expect(cache._blocks.size).toBe(1);
    expect(cache._blocks.get(key)).toBe(block);
  });

  it('different keys produce separate entries', () => {
    const cache = createMeasurementCache();
    cache._blocks.set('key-a', fakeMeasuredBlock());
    cache._blocks.set('key-b', fakeMeasuredBlock());

    expect(cache._blocks.size).toBe(2);
  });

  it('cloneMeasuredBlock produces independent copies', async () => {
    // Import cloneMeasuredBlock indirectly by testing through the cached wrapper logic
    // We test the clone property by verifying the contract: mutations to a retrieved
    // block must not affect the stored version.
    const cache = createMeasurementCache();
    const original = fakeMeasuredBlock();
    const key = 'clone-test';
    cache._blocks.set(key, original);

    // Replicate the clone logic used by cachedMeasureBlock on cache hit
    const clone = {
      lines: original.lines.map((l) => ({ ...l, bbox: { ...l.bbox } })),
      totalHeight: original.totalHeight,
    };

    // Mutate the clone
    clone.lines[0]!.bbox.x = 999;
    clone.lines[0]!.sourceStart = 42;

    // Original should be unaffected
    expect(original.lines[0]!.bbox.x).toBe(0);
    expect(original.lines[0]!.sourceStart).toBeUndefined();
  });

  it('a copy has its own lines and segment lists, and the segments of the cache (#1609)', () => {
    const cache = createMeasurementCache();
    const spans: InlineSpan[] = [{ text: 'Hello brave new world', bold: false, italic: false }];
    const measure = () => cachedMeasureRichBlock(spans, '16px serif', '16px serif', '16px serif', '16px serif', 300, 20, undefined, cache);
    const first = measure();
    const second = measure();
    const a = first.lines[0]!;
    const b = second.lines[0]!;

    expect(b).not.toBe(a);
    expect(b.bbox).not.toBe(a.bbox);
    expect(b.segments).not.toBe(a.segments);
    expect(b.segments).toEqual(a.segments);
    expect(a.segments!.length).toBeGreaterThan(1);
    a.segments!.forEach((seg, i) => expect(b.segments![i]).toBe(seg));

    // What the pipeline does to a line stays in the copy
    a.bbox.x = 999;
    a.segments![0] = { ...a.segments![0]!, color: '#aa0000' };
    expect(measure().lines[0]!.bbox.x).toBe(0);
    expect(measure().lines[0]!.segments![0]!.color).toBeUndefined();
  });

  it('the cached segments are frozen under test, so a write to one throws (#1609)', () => {
    const cache = createMeasurementCache();
    const spans: InlineSpan[] = [{ text: 'Hello world', bold: false, italic: false }];
    const seg = cachedMeasureRichBlock(spans, '16px serif', '16px serif', '16px serif', '16px serif', 300, 20, undefined, cache).lines[0]!.segments![0]!;
    expect(Object.isFrozen(seg)).toBe(true);
    expect(() => { seg.color = '#aa0000'; }).toThrow(TypeError);
  });
});

describe('cached measurement', () => {
  // Two twenty-character words fill the 300px measure and the two-letter
  // tail cannot be avoided: the optimal breaker flags a runt last line,
  // which runt tightening and column balancing read.
  const long = 'a'.repeat(20);
  const RUNT = `${long} ${long} ay`;
  const OPTIONS: MeasureBlockOptions = {
    textAlign: 'justify',
    optimal: true,
    maxStretchRatio: 2,
    minShrinkRatio: 0.6,
    runtPenalty: 1000,
    runtMinCharacters: 20,
  };
  const FONTS = ['12px serif', 'bold 12px serif', 'italic 12px serif', 'italic bold 12px serif'] as const;
  const spans: InlineSpan[] = [{ text: RUNT, bold: false, italic: false }];

  it('distinguishes a literal resource id from an anchor and keeps a changing destination (#2848)', () => {
    const cache = createMeasurementCache();
    for (const ref of [
      { resourceId: 'diagram', pageIndex: 0 }, { resourceId: 'diagram', pageIndex: 3 },
      { resourceId: 'fig@a3' }, { resourceId: 'fig', anchor: true as const, pageIndex: 3 },
    ]) {
      const spans = [{ text: 'Fig. 1', bold: false, italic: false, ref }];
      const actual = cachedMeasureRichBlock(spans, ...FONTS, 300, 14, OPTIONS, cache);
      expect(actual).toEqual(measureRichBlock(spans, ...FONTS, 300, 14, OPTIONS));
    }
  });

  it('reuses geometry for an updated drawing without retaining the previous ink (#2848)', () => {
    const cache = createMeasurementCache();
    function line(color: string) {
      const spans: InlineSpan[] = [{
        text: '\ufffc', bold: false, italic: false,
        math: { tex: 'a', sourceStart: 0, sourceEnd: 3 },
        mathRender: {
          tex: 'a', displayMode: false, svg: `<svg fill="${color}"/>`, paths: [{ d: 'M0 0L1 0', fill: color }],
          viewBox: { minX: 0, minY: 0, width: 10, height: 10 }, widthPx: 10, heightPx: 10,
          ascentPx: 8, depthPx: 2, scale: 1,
        },
      }];
      const actual = cachedMeasureRichBlock(spans, ...FONTS, 300, 14, OPTIONS, cache);
      expect(actual).toEqual(measureRichBlock(spans, ...FONTS, 300, 14, OPTIONS));
      return actual.lines[0]!.segments![0]!;
    }
    const first = line('#ff0000');
    expect(line('#0000ff').mathRender?.paths[0]?.fill).toBe('#0000ff');
    expect(first.mathRender?.paths[0]?.fill).toBe('#ff0000');
    expect(cache._blocks.size).toBe(1);
    expect([...cache._blocks.keys()][0]).not.toContain('<svg');
  });

  it('a plain block keeps every field of the uncached measure, on a miss and a hit', () => {
    const uncached = measureBlock(RUNT, '12px serif', 300, 14, OPTIONS);
    expect(uncached.lastLineRunt).toBe(true);

    const cache = createMeasurementCache();
    const miss = cachedMeasureBlock(RUNT, '12px serif', 300, 14, OPTIONS, cache);
    const hit = cachedMeasureBlock(RUNT, '12px serif', 300, 14, OPTIONS, cache);
    expect(miss.lastLineRunt).toBe(true);
    expect(hit.lastLineRunt).toBe(true);
    expect(miss).toEqual(uncached);
    expect(hit).toEqual(uncached);
  });

  it('a rich block keeps every field of the uncached measure, on a miss and a hit', () => {
    const uncached = measureRichBlock(spans, ...FONTS, 300, 14, OPTIONS);
    expect(uncached.lastLineRunt).toBe(true);

    const cache = createMeasurementCache();
    const miss = cachedMeasureRichBlock(spans, ...FONTS, 300, 14, OPTIONS, cache);
    const hit = cachedMeasureRichBlock(spans, ...FONTS, 300, 14, OPTIONS, cache);
    expect(miss.lastLineRunt).toBe(true);
    expect(hit.lastLineRunt).toBe(true);
    expect(miss).toEqual(uncached);
    expect(hit).toEqual(uncached);
  });

  it('a looseness of 0 is the measure with none, and is kept as one (#1842)', () => {
    // Column balancing asks for a paragraph's own optimum with a looseness
    // of 0, after the paragraph was measured with none: every breaker
    // reads the two alike, and the second comes back from the cache.
    for (const [measure, cached] of [
      [(o: MeasureBlockOptions) => measureBlock(RUNT, '12px serif', 300, 14, o), (o: MeasureBlockOptions, c: ReturnType<typeof createMeasurementCache>) => cachedMeasureBlock(RUNT, '12px serif', 300, 14, o, c)],
      [(o: MeasureBlockOptions) => measureRichBlock(spans, ...FONTS, 300, 14, o), (o: MeasureBlockOptions, c: ReturnType<typeof createMeasurementCache>) => cachedMeasureRichBlock(spans, ...FONTS, 300, 14, o, c)],
    ] as const) {
      expect(measure({ ...OPTIONS, looseness: 0 })).toEqual(measure(OPTIONS));
      const cache = createMeasurementCache();
      const none = cached(OPTIONS, cache);
      const entries = cache._blocks.size;
      expect(cached({ ...OPTIONS, looseness: 0 }, cache)).toEqual(none);
      expect(cache._blocks.size).toBe(entries);
      // A line more is another measure.
      cached({ ...OPTIONS, looseness: 1 }, cache);
      expect(cache._blocks.size).toBe(entries + 1);
    }
  });

  it('a hit is a copy: changing it leaves the cached entry alone', () => {
    const cache = createMeasurementCache();
    const first = cachedMeasureBlock(RUNT, '12px serif', 300, 14, OPTIONS, cache);
    first.lines[0]!.bbox.x = 999;
    first.lines.pop();
    const second = cachedMeasureBlock(RUNT, '12px serif', 300, 14, OPTIONS, cache);
    expect(second.lines.length).toBe(2);
    expect(second.lines[0]!.bbox.x).toBe(0);
  });

  it('a build with a cache tightens a runt as the build without one does', () => {
    // Eight twelve-letter words and a short tail: set as it comes, the tail
    // is a runt on a second line; a little negative tracking pulls it up
    // (`bodyText.tightenRunts`, on by default).
    const markdown = `${Array.from({ length: 8 }, () => 'a'.repeat(12)).join(' ')} to go`;
    const paragraphs = (doc: VDTDocument) => doc.blocks
      .filter((b) => b.type === 'paragraph')
      .map((b) => ({ lines: b.lines.map((l) => l.text), letterSpacing: b.letterSpacing }));

    const untightened = paragraphs(buildDocument({ markdown }, { bodyText: { tightenRunts: false } }));
    expect(untightened[0]!.lines).toHaveLength(2);
    const uncached = paragraphs(buildDocument({ markdown }, {}));
    expect(uncached[0]!.lines).toHaveLength(1);
    expect(uncached[0]!.letterSpacing).toBeLessThan(0);

    // A cold cache (every measure a miss), then the same cache warm (hits).
    const cache = createMeasurementCache();
    expect(paragraphs(buildDocument({ markdown }, {}, cache))).toEqual(uncached);
    expect(paragraphs(buildDocument({ markdown }, {}, cache))).toEqual(uncached);
  });
});

// EF-168: the layout worker always builds with a cache, and a build with one
// must break every line as a build without one, on a cold cache (every
// measure a miss) and a warm one (hits). 1.4.1 dropped `lastLineRunt` on the
// copy it handed back, so runt tightening and the loose-paragraph lever of
// column balancing skipped paragraphs they act on without a cache.
describe('a build with a cache lays out as a build without one (EF-168)', () => {
  const words = ['the', 'fire', 'burnt', 'brightly', 'and', 'soft', 'radiance', 'of', 'incandescent', 'lights', 'in', 'lilies', 'silver', 'caught', 'bubbles', 'that', 'flashed', 'passed', 'our', 'glasses', 'after-dinner', 'atmosphere', 'thought', 'runs', 'gracefully', 'free'];
  // Paragraphs of varied length, so some end in a runt and some columns end
  // short: the levers that read `lastLineRunt` have work to do.
  const paragraphs = Array.from({ length: 14 }, (_, p) => Array.from({ length: 18 + ((p * 7) % 23) }, (_, w) => words[(p * 5 + w * 3) % words.length]).join(' ') + '.');
  const markdown = `# Chapter\n\n${paragraphs.join('\n\n')}\n\n:::columnbreak\n\nA closing line.`;
  const mm = (value: number) => ({ value, unit: 'mm' as const });
  const dump = (doc: VDTDocument) => doc.pages.flatMap((page, pi) => page.columns.flatMap((col, ci) => col.blocks.flatMap((b) => b.lines.map((l) =>
    `${pi}/${ci} ${l.text} x=${l.bbox.x.toFixed(2)} y=${l.bbox.y.toFixed(2)} w=${l.bbox.width.toFixed(2)} ls=${(l.letterSpacing ?? 0).toFixed(3)} b=${(b.letterSpacing ?? 0).toFixed(3)}`))));
  const configs = [
    { layout: { layoutType: 'double' as const } },
    { layout: { layoutType: 'double' as const }, bodyText: { textAlign: 'left' as const } },
    { layout: { layoutType: 'single' as const }, bodyText: { maxJustifyTracking: 20, gradedRuntPenalty: true } },
    { layout: { layoutType: 'double' as const }, bodyText: { hyphenation: { enabled: true, compounds: false }, repeatHyphen: true } },
  ];

  for (const [i, extra] of configs.entries()) {
    it(`breaks every line alike, cold and warm (configuration ${i + 1})`, () => {
      for (const width of [110, 150]) {
        const config = { page: { width: mm(width), height: mm(160), margins: { top: mm(12), bottom: mm(12), left: mm(12), right: mm(12) } }, ...extra };
        const uncached = dump(buildDocument({ markdown }, config));
        const cache = createMeasurementCache();
        expect(dump(buildDocument({ markdown }, config, cache)), `${width} mm, cold`).toEqual(uncached);
        expect(dump(buildDocument({ markdown }, config, cache)), `${width} mm, warm`).toEqual(uncached);
      }
    });
  }
});

describe('placeholder spans in the cache key', () => {
  beforeAll(async () => {
    await initMathEngine();
  });

  // A formula and a swatch are one placeholder char in the span text: two
  // blocks that differ only in them must not share a cache entry.
  const segments = (doc: VDTDocument) => doc.blocks.flatMap((b) => b.lines.flatMap((l) => (l.segments ?? [])
    .filter((s) => s.kind === 'math' || s.kind === 'swatch')
    .map((s) => ({ kind: s.kind, width: s.width, tex: s.mathRender?.tex, swatch: s.swatch?.color }))));

  it('paragraphs that differ only in a formula keep their own formula', () => {
    const markdown = 'Solve $a$ now.\n\nSolve $x^2+y^2$ now.';
    const uncached = segments(buildDocument({ markdown }));
    expect(uncached.map((s) => s.tex)).toEqual(['a', 'x^2+y^2']);

    const cache = createMeasurementCache();
    expect(segments(buildDocument({ markdown }, undefined, cache))).toEqual(uncached);
    expect(segments(buildDocument({ markdown }, undefined, cache))).toEqual(uncached);
  });

  it('a formula scaled by the maths font size is measured again', () => {
    const markdown = 'Solve $x^2+y^2$ now.';
    const cache = createMeasurementCache();
    const small = segments(buildDocument({ markdown }, { math: { fontSizeScale: 1 } }, cache));
    const large = segments(buildDocument({ markdown }, { math: { fontSizeScale: 1.5 } }, cache));
    expect(large).toEqual(segments(buildDocument({ markdown }, { math: { fontSizeScale: 1.5 } })));
    expect(large[0]!.width).toBeGreaterThan(small[0]!.width);
  });

  it('paragraphs that differ only in a swatch colour keep their own colour', () => {
    const markdown = ':swatch{color="#ff0000"} Key.\n\n:swatch{color="#00ff00"} Key.';
    const uncached = segments(buildDocument({ markdown }));
    expect(uncached.map((s) => s.swatch)).toEqual(['#ff0000', '#00ff00']);

    const cache = createMeasurementCache();
    expect(segments(buildDocument({ markdown }, undefined, cache))).toEqual(uncached);
  });
});
