// A page painted from the paintings before it (#1848): the areas an edit
// laid out ahead names as moves are copied from where they stood, on the
// same page or another, and the other areas are painted.
import type { BoundingBox, VDTDocument, VDTPage } from '../../vdt.js';
import type { LayoutAheadPaint } from '../../ahead/types.js';
import { paintsByArea } from './area.js';
import { renderPageToCanvas, type RenderPageOptions } from '../index.js';
import { restoreContext, saveContext } from '../contextState.js';

/** A painting the moves are copied from. */
export type PaintedPage = CanvasImageSource & { width: number; height: number };

export interface PaintPageAreasOptions extends Omit<RenderPageOptions, 'region' | 'regions'> {
  /**
   * The painting of the page that stood at `pageIndex` in the document
   * painted before, made with the same `scale` and `trim`; `undefined`
   * when there is none. Never the canvas being painted: a move read from
   * it would read what the other moves wrote.
   */
  previous: (pageIndex: number) => PaintedPage | undefined;
}

export interface PaintPageAreasResult {
  /** The areas copied. */
  copied: number;
  /**
   * What to paint again when there is time, in one painting
   * (`renderPageToCanvas` with `regions`): the areas copied by whole pixels
   * from a place that was not a whole number of pixels away (the bitmap's
   * pixels do not fall on the page's at the scale painted), within half a
   * pixel of where a painting puts them, with the areas painted beside
   * them. Painted apart, the row of pixels an area shares with its
   * neighbour may come out a shade off. Empty when the page is as painted
   * whole.
   */
  again: BoundingBox[];
}

/** Below this share of a pixel a copy is where a painting puts it: a
 *  move a whole number of pixels long. Text is set on steps of a pixel,
 *  and a move a hair longer may put a glyph on the next step. */
const WHOLE = 1e-9;

/** An edge this close to a pixel's is on it. */
const EDGE = 1e-6;

/**
 * Paint `areas` of `page` (an edit's `LayoutAheadResult.paint` for this
 * page) on `canvas`, which holds the painting of the page that stood at
 * its place before, at the same `scale` and `trim`: the moves are copied
 * from `previous`, the rest painted as `renderPageToCanvas` paints a
 * region. Undefined, with nothing painted, when the page cannot be
 * painted by area (the canvas is of another size, a print preview, a
 * die-cut page): paint it whole.
 *
 * ```ts
 * const next = document.createElement('canvas');
 * next.width = shown.width; next.height = shown.height;
 * next.getContext('2d')!.drawImage(shown, 0, 0);
 * const done = paintPageAreas(page, doc, next, areas, { scale, previous: (i) => paintings[i] });
 * if (!done) renderPageToCanvas(page, doc, next, { scale });
 * ```
 */
export function paintPageAreas(
  page: VDTPage,
  doc: VDTDocument,
  canvas: HTMLCanvasElement,
  areas: readonly LayoutAheadPaint[],
  options: PaintPageAreasOptions,
): PaintPageAreasResult | undefined {
  const scale = options.scale && options.scale > 0 ? options.scale : 1;
  const inset = options.trim ? Math.max(0, doc.trimOffset) : 0;
  const width = Math.max(1, Math.round((page.width - 2 * inset) * scale));
  const height = Math.max(1, Math.round((page.height - 2 * inset) * scale));
  if (canvas.width !== width || canvas.height !== height || !paintsByArea(page, options)) return undefined;
  const ctx = canvas.getContext('2d');
  if (!ctx) return undefined;
  // The page is stretched to the bitmap (`paintContext`).
  const fx = width / (page.width - 2 * inset);
  const fy = height / (page.height - 2 * inset);
  const painted: BoundingBox[] = [];
  const approximate: BoundingBox[] = [];
  let copied = 0;
  for (const area of areas) {
    const from = area.from;
    const source = from ? options.previous(from.pageIndex) : undefined;
    if (!from || !source || source === (canvas as unknown) || source.width !== width || source.height !== height) {
      painted.push(area.box);
      continue;
    }
    const box = area.box;
    const ex = (box.x - from.x) * fx;
    const ey = (box.y - from.y) * fy;
    const kx = Math.round(ex);
    const ky = Math.round(ey);
    const whole = Math.abs(ex - kx) <= WHOLE && Math.abs(ey - ky) <= WHOLE;
    // The pixels the area's edges cut hold what stands beside it, which is
    // not what stood beside it before. A move a whole number of pixels long
    // copies only its whole pixels and paints the others; one that is not
    // is painted again in full later (`again`).
    const outer = (v: number) => (whole ? Math.ceil(v - EDGE) : Math.floor(v));
    const inner = (v: number) => (whole ? Math.floor(v + EDGE) : Math.ceil(v));
    const x0 = Math.max(0, outer((box.x - inset) * fx), kx);
    const y0 = Math.max(0, outer((box.y - inset) * fy), ky);
    const x1 = Math.min(width, inner((box.x + box.width - inset) * fx), width + kx);
    const y1 = Math.min(height, inner((box.y + box.height - inset) * fy), height + ky);
    if (x1 <= x0 || y1 <= y0) {
      painted.push(box);
      continue;
    }
    saveContext(ctx);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.beginPath();
    ctx.rect(x0, y0, x1 - x0, y1 - y0);
    ctx.clip();
    // The pixels as they are, whatever is under them.
    ctx.globalCompositeOperation = 'copy';
    ctx.globalAlpha = 1;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(source, x0 - kx, y0 - ky, x1 - x0, y1 - y0, x0, y0, x1 - x0, y1 - y0);
    restoreContext(ctx);
    copied++;
    if (!whole) {
      approximate.push(box);
      continue;
    }
    // The rim of the area the copy left: painted.
    const left = x0 / fx + inset;
    const top = y0 / fy + inset;
    const right = x1 / fx + inset;
    const bottom = y1 / fy + inset;
    const rim: BoundingBox[] = [
      { x: box.x, y: box.y, width: box.width, height: top - box.y },
      { x: box.x, y: bottom, width: box.width, height: box.y + box.height - bottom },
      { x: box.x, y: top, width: left - box.x, height: bottom - top },
      { x: right, y: top, width: box.x + box.width - right, height: bottom - top },
    ];
    for (const r of rim) if (r.width > 0 && r.height > 0) painted.push(r);
  }
  // Painted after the copies.
  if (painted.length > 0) {
    const render: RenderPageOptions & { previous?: unknown } = { ...options, regions: painted };
    delete render.previous;
    renderPageToCanvas(page, doc, canvas, render);
  }
  return { copied, again: approximate.length > 0 ? [...painted, ...approximate] : [] };
}
