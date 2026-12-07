import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import { pagesToPaint } from '../../ahead/whole.js';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDocument, VDTLine, VDTLineSegment } from '../../vdt.js';

// #1853: a document that paints as a whole build does is not told apart
// from it, and whole builds turned off by a document shown are checked
// again as soon as another is shown.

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

const SENTENCE = 'La composición tipográfica editorial exige columnas alineadas, rejilla base estable y márgenes consistentes en cada página del documento. ';
const config = { headings: { balancing: { stretchAfterLists: false } } } as PostextConfig;
const MARKDOWN = Array.from({ length: 30 }, (_, i) => SENTENCE.repeat(i % 5 === 0 ? 7 : 2).trim()).join('\n\n');
const ROOMY = 1e6;

const build = (): VDTDocument => buildDocument({ markdown: MARKDOWN }, config, createMeasurementCache());
const linesOf = (doc: VDTDocument, page: number): VDTLine[] => doc.pages[page]!.columns.flatMap((c) => c.blocks.flatMap((b) => b.lines));

describe('the pages a document paints otherwise than a build', () => {
  it('leave out numbers that differ by float noise', () => {
    const doc = build();
    const noisy: VDTDocument = structuredClone(doc);
    const line = linesOf(noisy, 0)[3]!;
    line.bbox.y += 2.3e-13;
    line.bbox.x -= 4.5e-13;
    expect(pagesToPaint(doc, noisy)).toEqual([]);
    line.bbox.y += 0.01;
    expect(pagesToPaint(doc, noisy).map((p) => p.pageIndex)).toEqual([0]);
  });

  it('take one object shared by two places as two equal ones, either way round', () => {
    const doc = build();
    const shared: VDTDocument = structuredClone(doc);
    const copied: VDTDocument = structuredClone(doc);
    const segment: VDTLineSegment = { kind: 'text', text: 'tipográfica', width: 77 };
    const [a, b] = linesOf(shared, 0);
    a!.segments = [segment, ...(a!.segments ?? [])];
    b!.segments = [segment, ...(b!.segments ?? [])];
    const [c, d] = linesOf(copied, 0);
    c!.segments = [{ ...segment }, ...(c!.segments ?? [])];
    d!.segments = [{ ...segment }, ...(d!.segments ?? [])];
    expect(pagesToPaint(shared, copied)).toEqual([]);
    expect(pagesToPaint(copied, shared)).toEqual([]);
    // Copies that differ from the object shared still differ.
    d!.segments[0]!.width = 78;
    expect(pagesToPaint(shared, copied).map((p) => p.pageIndex)).toEqual([0]);
    expect(pagesToPaint(copied, shared).map((p) => p.pageIndex)).toEqual([0]);
  });
});

describe('a whole build turned off by the document shown', () => {
  const setUp = () => {
    const doc = build();
    const plain = doc.blocks.find((b) => b.type === 'paragraph' && !b.balancing && b.lines.length > 2)!;
    const at = plain.sourceStart! + 9;
    // The document shown as another thread laid it out: a line a little
    // wider than this thread measures it, on a page the key leaves.
    const other: VDTDocument = structuredClone(doc);
    const page = other.pages[other.pages.length - 1]!;
    expect(page.index).not.toBe(plain.pageIndex);
    const line = page.columns[page.columns.length - 1]!.blocks.at(-1)!.lines[0]!;
    line.bbox.width += 2.5;
    const ahead = createLayoutAhead({ config, budget: ROOMY });
    const ready = (shown: VDTDocument) => ahead.edit(shown, MARKDOWN, { start: at, end: at, text: '' });
    const key = (shown: VDTDocument) => ahead.edit(shown, MARKDOWN, { start: at, end: at, text: SENTENCE });
    // Readied until enough builds are timed to say what one takes.
    for (let i = 0; i < 3; i++) ready(other);
    expect(key(other).refused).toBe('budget');
    return { doc, other, line, ready, key };
  };

  it('is checked again as soon as another document is shown', () => {
    const { doc, ready, key } = setUp();
    ready(doc);
    expect(key(doc).whole).toBe(true);
  });

  it('is checked again only every two seconds while the same document stays shown', () => {
    const { other, line, ready, key } = setUp();
    // The same document, painting now as this thread lays it out.
    line.bbox.width -= 2.5;
    ready(other);
    expect(key(other).refused).toBe('budget');
    const realNow = performance.now.bind(performance);
    performance.now = () => realNow() + 5000;
    try {
      ready(other);
    } finally {
      performance.now = realNow;
    }
    expect(key(other).whole).toBe(true);
  });
});
