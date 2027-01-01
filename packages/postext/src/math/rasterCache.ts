import { paintFormula } from '../canvas-backend/formula.js';
import type { MathRender } from './types.js';

// ---------------------------------------------------------------------------
// Raster cache
//
// Canvas paint of math is dominated by `new Path2D(d)` + `ctx.fill` for every
// path of every formula, on every repaint. We pre-rasterise each MathRender
// into an offscreen bitmap the first time it is painted, then blit it on
// subsequent repaints — O(paths) once, O(1) forever after.
//
// The bitmap has the size the formula shows at in device pixels (#674):
// its box in page pixels times the scale the caller reads from the context
// it paints on (`rasterScaleOf`: 1 on a page painted at its own resolution
// or below it), so a page painted larger gets a bitmap of its own instead
// of an upsampled one. Each size is a cache entry.
//
// A worker rebuild posts fresh objects. Key the bitmaps by content and
// remember only the most recent lookup key per render. A live page must
// not keep an evicted bitmap alive for every zoom it has ever used.
// ---------------------------------------------------------------------------

type RasterCanvas = OffscreenCanvas | HTMLCanvasElement;
const identityCache = new WeakMap<MathRender, { variant: string; key: string }>();
const contentCache = new Map<string, RasterCanvas>();
const CONTENT_CACHE_MAX = 512;
const RASTER_MAX_BYTES = 32 * 1024 * 1024;
const RASTER_MAX_SIDE = 8192;
let cachedBytes = 0;

function contentKey(render: MathRender, variant: string): string {
  const prior = identityCache.get(render);
  if (prior?.variant === variant) return prior.key;
  const { minX, minY, width, height } = render.viewBox;
  const letters = render.fallbackText?.length ? JSON.stringify(render.fallbackText) : '';
  const key = `${render.displayMode ? 'D' : 'I'}|${render.widthPx}|${render.heightPx}|${render.scale}|${minX},${minY},${width},${height}|${variant}|${letters}|${render.tex}`;
  identityCache.set(render, { variant, key });
  return key;
}

function createCanvas(pxW: number, pxH: number): RasterCanvas | null {
  if (typeof OffscreenCanvas !== 'undefined') {
    return new OffscreenCanvas(pxW, pxH);
  }
  if (typeof document !== 'undefined') {
    const c = document.createElement('canvas');
    c.width = pxW;
    c.height = pxH;
    return c;
  }
  return null;
}

/** RGBA pixels retained across formulas, scales and worker rebuilds. */
export function mathRasterCacheBytes(): number {
  return cachedBytes;
}

/** The bitmap at the requested device scale. The page draws directly
 *  when there is no canvas, or the formula would exceed the bitmap budget. */
export function getMathRaster(
  render: MathRender,
  fallbackColor: string,
  scale?: { x: number; y: number },
): RasterCanvas | null {
  const { viewBox, widthPx, heightPx, paths } = render;
  if ((!paths.length && !render.fallbackText?.length) || widthPx <= 0 || heightPx <= 0 || viewBox.width <= 0 || viewBox.height <= 0) {
    return null;
  }
  const kx = scale && scale.x > 0 ? scale.x : 1;
  const ky = scale && scale.y > 0 ? scale.y : 1;
  const pxW = Math.max(1, Math.ceil(widthPx * kx));
  const pxH = Math.max(1, Math.ceil(heightPx * ky));
  const bytes = pxW * pxH * 4;
  if (!Number.isFinite(bytes) || bytes > RASTER_MAX_BYTES || pxW > RASTER_MAX_SIDE || pxH > RASTER_MAX_SIDE) return null;
  const foreground = render.color ?? fallbackColor;
  const key = contentKey(render, `${pxW}x${pxH}|${foreground}`);
  const hit = contentCache.get(key);
  if (hit) {
    contentCache.delete(key);
    contentCache.set(key, hit);
    return hit;
  }

  const canvas = createCanvas(pxW, pxH);
  if (!canvas) return null;
  const ctx = canvas.getContext('2d') as
    | OffscreenCanvasRenderingContext2D
    | CanvasRenderingContext2D
    | null;
  if (!ctx) return null;

  // drawImage maps the entire rounded bitmap back onto the layout box.
  ctx.scale(pxW / viewBox.width, pxH / viewBox.height);
  ctx.translate(-viewBox.minX, -viewBox.minY);
  paintFormula(ctx, render, foreground);
  while (cachedBytes + bytes > RASTER_MAX_BYTES || contentCache.size >= CONTENT_CACHE_MAX) {
    const oldest = contentCache.keys().next().value;
    if (oldest === undefined) break;
    const evicted = contentCache.get(oldest)!;
    cachedBytes -= evicted.width * evicted.height * 4;
    contentCache.delete(oldest);
  }
  contentCache.set(key, canvas);
  cachedBytes += bytes;
  return canvas;
}
