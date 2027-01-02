import { describe, it, expect } from 'vitest';
import { buildDocument, renderPageToCanvas } from '../../index.js';
import { withPlacesMoved } from '../../ahead/places.js';
import { paintApart } from '../../canvas-backend/region/apart.js';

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

  it('uses the readback mode of each bitmap for the whole painting it copies from', () => {
    const modes: boolean[] = [];
    const ownerDocument = {
      createElement: () => {
        const { canvas, ctx } = recordingCanvas();
        let opened = false;
        return Object.assign(canvas, {
          getContext: (_kind: string, options?: CanvasRenderingContext2DSettings) => {
            if (!opened) modes.push(options?.willReadFrequently === true);
            opened = true;
            return ctx;
          },
        });
      },
    };
    for (const willReadFrequently of [false, true, true, false]) {
      const { canvas, ctx } = recordingCanvas();
      ctx.getContextAttributes = () => ({ willReadFrequently });
      Object.assign(canvas, { ownerDocument });
      expect(paintApart(canvas, [region], () => {})).toBe(true);
    }
    // A single scratch per document, reused while its context suits the target.
    expect(modes).toEqual([false, true, false]);
  });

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

  it('paints the page whole on a scratch canvas of its document, unclipped, and copies the areas by whole pixels (#1870)', () => {
    const scratch = recordingCanvas();
    const { canvas, calls } = recordingCanvas();
    (canvas as unknown as { ownerDocument: unknown }).ownerDocument = { createElement: () => scratch.canvas };
    renderPageToCanvas(page, doc, canvas, { scale: 1.5 });
    const whole = texts(calls);
    calls.length = 0;
    const lines = page.columns[0]!.blocks.flatMap((b) => b.lines);
    const strip = (k: number) => ({ x: page.columns[0]!.bbox.x, y: lines[k]!.bbox.y, width: page.columns[0]!.bbox.width, height: lines[k]!.bbox.height });
    renderPageToCanvas(page, doc, canvas, { scale: 1.5, regions: [strip(2), strip(lines.length - 3)] });
    // On the scratch canvas: cleared whole, with no clip of its own (the
    // page's painters clip what they clip in a whole painting too), and
    // the page painted whole.
    const painted = scratch.calls.map(([name]) => name);
    const firstClear = painted.indexOf('clearRect');
    expect(painted.slice(0, firstClear)).not.toContain('clip');
    expect(scratch.calls[firstClear]).toEqual(['clearRect', [0, 0, canvas.width, canvas.height]]);
    expect(texts(scratch.calls)).toBe(whole);
    expect(painted.filter((n) => n === 'save').length).toBe(painted.filter((n) => n === 'restore').length);
    // On the page's canvas: nothing painted, each area taken out and
    // copied from the same pixels, unsmoothed.
    expect(texts(calls)).toBe(0);
    const copies = calls.filter(([name]) => name === 'drawImage');
    expect(copies).toHaveLength(2);
    const cleared = calls.filter(([name]) => name === 'clearRect');
    copies.forEach(([, args], i) => {
      const [source, sx, sy, sw, sh, dx, dy, dw, dh] = args as [unknown, ...number[]];
      expect(source).toBe(scratch.canvas);
      expect([dx, dy, dw, dh]).toEqual([sx, sy, sw, sh]);
      for (const n of [sx!, sy!, sw!, sh!]) expect(Number.isInteger(n)).toBe(true);
      expect(cleared[i]![1]).toEqual([sx, sy, sw, sh]);
    });
    expect(calls.at(-1)![0]).toBe('restore');
    // Of the size of the page's bitmap.
    expect([scratch.canvas.width, scratch.canvas.height]).toEqual([canvas.width, canvas.height]);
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
