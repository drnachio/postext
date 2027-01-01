import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { renderMathSegment } from '../../canvas-backend/blockRender/segments.js';
import { beginMirroredFlow } from '../../canvas-backend/mirrorFrame.js';
import { getMathRaster, mathRasterCacheBytes } from '../../math/rasterCache.js';
import type { MathRender } from '../../math/types.js';

class RecordingContext {
  ink: unknown[] = [];
  fillStyle = '';
  font = '';
  direction = 'rtl';
  textAlign = 'right';
  textBaseline = 'top';
  letterSpacing = '3px';
  depth = 0;
  flips = 0;
  save(): void { this.depth++; }
  restore(): void { this.depth--; }
  transform(): void {}
  translate(): void {}
  scale(x: number): void { if (x < 0) this.flips++; }
  fill(path: { d: string }): void { this.ink.push([path.d, this.fillStyle]); }
  fillText(s: string, x: number, y: number): void {
    this.ink.push([s, this.fillStyle, x, y, this.font, this.direction, this.textAlign, this.textBaseline, this.letterSpacing]);
  }
}
class Bitmap {
  readonly ctx = new RecordingContext();
  constructor(public width: number, public height: number) {}
  getContext(): RecordingContext { return this.ctx; }
}

const letter = (text: string, beforePath: number, fill = 'currentColor') =>
  ({ text, beforePath, fill, x: 100 + 50 * beforePath, y: 30, em: 900 });
const drawing = (): MathRender => ({
  tex: 'mixed', displayMode: false, svg: '', widthPx: 40, heightPx: 20,
  ascentPx: 15, depthPx: 5, scale: 1,
  viewBox: { minX: 0, minY: -750, width: 2000, height: 1000 },
  paths: [{ d: 'M1 1Z', fill: 'currentColor' }, { d: 'M2 2Z', fill: 'none' }, { d: 'M3 3Z', fill: 'red' }],
  fallbackText: [letter('π', 0), letter('ó', 1, 'blue'), letter('日', 1), letter('a', 2, 'none'), letter('ü', 3)],
});
const text = (s: string, ink: string, x: number) => [s, ink, x, 30, '900px serif', 'ltr', 'left', 'alphabetic', '0px'];
const expected = [text('π', 'purple', 100), ['M1 1Z', 'purple'], text('ó', 'blue', 150),
  text('日', 'purple', 150), ['M3 3Z', 'red'], text('ü', 'purple', 250)];

beforeEach(() => {
  vi.stubGlobal('Path2D', class { constructor(public d: string) {} });
  vi.stubGlobal('OffscreenCanvas', Bitmap);
});
afterEach(() => { vi.unstubAllGlobals(); });

function paintDirect(render: MathRender): RecordingContext {
  vi.stubGlobal('OffscreenCanvas', undefined);
  const c = new RecordingContext();
  const ctx = c as unknown as CanvasRenderingContext2D;
  const finish = beginMirroredFlow(ctx, 200);
  try {
    renderMathSegment(ctx, { kind: 'math', text: '', width: render.widthPx, mathRender: render }, 12, 31, 'purple');
  } finally { finish(); }
  expect(c.depth).toBe(0);
  expect(c.flips).toBe(1);
  return c;
}

describe('page formula drawing (#2854)', () => {
  it('paints letters before, between and after outlines on the bitmap', () => {
    const render = { ...drawing(), color: 'purple' };
    const image = getMathRaster(render, 'black');
    expect(image).toBeInstanceOf(Bitmap);
    expect((image as unknown as Bitmap).ctx.ink).toEqual(expected);
    expect(getMathRaster(structuredClone(render), 'blue')).toBe(image);
    const changed = { ...render, fallbackText: [letter('Ω', 3)] };
    expect(getMathRaster(changed, 'black')).not.toBe(image);
  });

  it('turns the same drawing as one unit on a mirrored page without a bitmap', () => {
    const render = { ...drawing(), tex: 'direct' };
    expect(paintDirect(render).ink).toEqual(expected);
  });

  it('draws text-only formulas in both paths and respects the edition foreground', () => {
    const render = { ...drawing(), tex: 'letter', paths: [], fallbackText: [letter('ó', 0)], color: 'navy' };
    const image = getMathRaster(render, 'black') as unknown as Bitmap;
    expect(image.ctx.ink).toEqual([text('ó', 'navy', 100)]);
    expect(paintDirect({ ...render, tex: 'letter-direct' }).ink).toEqual(image.ctx.ink);
  });

  it('evicts old zooms even while their document is live and refuses an oversized bitmap', () => {
    const render = { ...drawing(), tex: 'zoom', widthPx: 2048, heightPx: 1024 };
    const first = getMathRaster(render, 'red');
    expect(first).toBeInstanceOf(Bitmap);
    for (const x of [1.1, 1.2, 1.3, 1.4]) {
      expect(getMathRaster(render, 'red', { x, y: x })).toBeInstanceOf(Bitmap);
      expect(mathRasterCacheBytes()).toBeLessThanOrEqual(32 * 1024 * 1024);
    }
    expect(getMathRaster(render, 'red')).not.toBe(first);
    expect(getMathRaster(render, 'red', { x: 3, y: 3 })).toBeNull();
  });
});
