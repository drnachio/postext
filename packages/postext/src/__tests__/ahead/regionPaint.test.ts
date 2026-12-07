import { describe, it, expect } from 'vitest';
import { buildDocument, renderPageToCanvas } from '../../index.js';
import { withPlacesMoved } from '../../ahead/places.js';

// #1792: a page painted over an area of its own bitmap
// (`RenderPageOptions.region`), and the copy of a document with its
// places in the source moved.

function recordingCanvas() {
  const calls: [string, unknown[]][] = [];
  const sized: number[] = [];
  const ctx = new Proxy({} as Record<string | symbol, unknown>, {
    get(target, key) {
      if (key === 'measureText') return (s: string) => ({ width: s.length * 7, actualBoundingBoxAscent: 7, actualBoundingBoxDescent: 2 });
      if (key in target) return target[key];
      return (...args: unknown[]) => {
        calls.push([String(key), args]);
        return undefined;
      };
    },
    set(target, key, value) {
      target[key] = value;
      return true;
    },
  });
  let width = 1;
  const canvas = {
    get width() { return width; },
    set width(value: number) { width = value; sized.push(value); },
    height: 1,
    getContext: () => ctx,
    style: {},
    dataset: {},
  } as unknown as HTMLCanvasElement;
  return { canvas, calls, sized, ctx };
}

// Scratch canvases the painters make for themselves.
(globalThis as unknown as { document?: unknown }).document ??= { createElement: () => recordingCanvas().canvas };

const para = (n: number) => `Paragraph ${n} with enough words in it to run over several lines of a column, and then a few more to be sure of it. `.repeat(3).trim();
const markdown = Array.from({ length: 12 }, (_, i) => para(i)).join('\n\n');
const texts = (calls: [string, unknown[]][]) => calls.filter(([name]) => name === 'fillText').length;

describe('a page painted over an area of its bitmap', () => {
  const doc = buildDocument({ markdown });
  const page = doc.pages[0]!;
  const third = page.columns[0]!.blocks[3]!;
  const region = { x: third.bbox.x, y: third.bbox.y, width: third.bbox.width, height: third.lines[0]!.bbox.height };

  it('keeps the bitmap, clips to whole pixels of the area and paints the text near it alone', () => {
    const { canvas, calls, sized } = recordingCanvas();
    renderPageToCanvas(page, doc, canvas, { scale: 1.5 });
    expect(sized).toHaveLength(1);
    const whole = texts(calls);
    expect(whole).toBeGreaterThan(20);
    calls.length = 0;

    renderPageToCanvas(page, doc, canvas, { scale: 1.5, region });
    expect(sized).toHaveLength(1);
    const names = calls.map(([name]) => name);
    expect(names.indexOf('save')).toBeGreaterThanOrEqual(0);
    expect(names.indexOf('clip')).toBeGreaterThan(names.indexOf('save'));
    const [x, y, w, h] = calls.find(([name]) => name === 'rect')![1] as number[];
    for (const n of [x!, y!, w!, h!]) expect(Number.isInteger(n)).toBe(true);
    // What the area held is taken out before anything is painted in it.
    expect(calls[names.indexOf('clip') + 1]).toEqual(['clearRect', [x, y, w, h]]);
    expect(x!).toBeLessThanOrEqual(region.x * 1.5);
    expect(x! + w!).toBeGreaterThanOrEqual((region.x + region.width) * 1.5);
    expect(y!).toBeLessThanOrEqual(region.y * 1.5);
    expect(y! + h!).toBeGreaterThanOrEqual((region.y + region.height) * 1.5);
    // The paragraph of the area and its neighbours, not the page.
    expect(texts(calls)).toBeGreaterThan(0);
    expect(texts(calls)).toBeLessThan(whole / 2);
    // The context is given back as it was: the state restored last.
    expect(names.at(-1)).toBe('restore');
    expect(names.filter((n) => n === 'save').length).toBe(names.filter((n) => n === 'restore').length);
  });

  it('paints the whole page on a canvas of another size, and for what is made from the whole bitmap', () => {
    const other = recordingCanvas();
    renderPageToCanvas(page, doc, other.canvas, { scale: 1.5, region });
    expect(other.sized).toHaveLength(1);
    expect(texts(other.calls)).toBeGreaterThan(20);

    const negative = recordingCanvas();
    renderPageToCanvas(page, doc, negative.canvas, { scale: 1.5, pageNegative: true });
    const whole = texts(negative.calls);
    negative.calls.length = 0;
    renderPageToCanvas(page, doc, negative.canvas, { scale: 1.5, pageNegative: true, region });
    expect(negative.sized).toHaveLength(2);
    expect(texts(negative.calls)).toBe(whole);
  });

  it('paints several areas in one painting: their union clipped, the lines near them alone (#1848)', () => {
    const { canvas, calls } = recordingCanvas();
    renderPageToCanvas(page, doc, canvas, { scale: 1.5 });
    const whole = texts(calls);
    calls.length = 0;
    const lines = page.columns[0]!.blocks.flatMap((b) => b.lines);
    const strip = (k: number) => ({ x: page.columns[0]!.bbox.x, y: lines[k]!.bbox.y, width: page.columns[0]!.bbox.width, height: lines[k]!.bbox.height });
    renderPageToCanvas(page, doc, canvas, { scale: 1.5, regions: [strip(2), strip(lines.length - 3)] });
    const names = calls.map(([name]) => name);
    expect(names.filter((n) => n === 'rect').length).toBeGreaterThanOrEqual(2);
    expect(names.filter((n) => n === 'clip').length).toBeGreaterThanOrEqual(1);
    expect(calls.filter(([name]) => name === 'clearRect').length).toBeGreaterThanOrEqual(2);
    // Each strip and a line either side of it: far fewer than its blocks.
    expect(texts(calls)).toBeGreaterThan(0);
    expect(texts(calls)).toBeLessThan((whole / lines.length) * 7);
  });

  it('paints nothing for an area outside the page', () => {
    const { canvas, calls } = recordingCanvas();
    renderPageToCanvas(page, doc, canvas, { scale: 1 });
    calls.length = 0;
    renderPageToCanvas(page, doc, canvas, { scale: 1, region: { x: page.width + 10, y: 0, width: 20, height: 20 } });
    expect(texts(calls)).toBe(0);
  });
});

describe('a copy with its places in the source moved', () => {
  it('copies what names a place at or after the edit and shares the rest', () => {
    const segments = [{ text: 'a', sourceStart: 99 }];
    const early = { sourceStart: 2, sourceEnd: 8, sourceMap: [2, 3, 4], lines: [{ sourceStart: 2, sourceEnd: 8, segments }] };
    const late = { sourceStart: 20, sourceEnd: 30, sourceMap: [20, 21, 29], attrSources: { title: { start: 22, end: 25 } }, lines: [{ sourceStart: 20, sourceEnd: 30, segments }] };
    const across = { sourceStart: 5, sourceEnd: 15, bbox: { x: 1, y: 2, width: 3, height: 4 } };
    interface Held { sourceStart: number; sourceEnd: number; sourceMap?: number[]; attrSources?: unknown; bbox?: object; lines?: { sourceStart: number; sourceEnd: number; segments: object[] }[] }
    const blocks: Held[] = [early, late, across];
    const doc = { blocks, width: 40 };
    const frozen = JSON.stringify(doc);
    const next = withPlacesMoved(doc, 10, 3, new Map());
    expect(JSON.stringify(doc)).toBe(frozen);
    expect(next).not.toBe(doc);
    expect(next.blocks[0]).toBe(early);
    expect(next.blocks[1]).toEqual({ sourceStart: 23, sourceEnd: 33, sourceMap: [23, 24, 32], attrSources: { title: { start: 25, end: 28 } }, lines: [{ sourceStart: 23, sourceEnd: 33, segments }] });
    // Segments name no place of the source: they are shared, whatever they hold.
    expect(next.blocks[1]!.lines![0]!.segments).toBe(segments);
    expect(next.blocks[2]).toEqual({ ...across, sourceEnd: 18 });
    expect(next.blocks[2]!.bbox).toBe(across.bbox);
    expect(next.width).toBe(40);
  });

  it('gives the replacement it was told for an object, and one copy of an object met twice', () => {
    const map = [12, 13];
    const first = { sourceMap: map, sourceStart: 12 };
    const second = { sourceMap: map, sourceStart: 13 };
    const old = { sourceStart: 1 };
    const fresh = { sourceStart: 50 };
    const list: { sourceStart: number; sourceMap?: number[] }[] = [first, second, old];
    const next = withPlacesMoved({ list }, 10, -2, new Map<object, unknown>([[old, fresh]]));
    expect(next.list[2]).toBe(fresh);
    expect(next.list[0]!.sourceMap).toEqual([10, 11]);
    expect(next.list[0]!.sourceMap).toBe(next.list[1]!.sourceMap);
  });
});
