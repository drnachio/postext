/**
 * Pages painted by moving what they held (#1848). After an Enter or a join
 * laid out ahead, most of what changes on the pages in view is lines that
 * stand somewhere else: the areas the layout names as moves (`from`) are
 * copied from the paintings before, page to page, and only the rest is
 * painted. The pages in view are painted so inside `setDocument`, each on
 * its own canvas; a page that a move copies from is copied first, off the
 * page, to a canvas kept from pass to pass, so that the moves read it as
 * it was. Pages painted on a later frame paint their moves as any other
 * area.
 *
 * A copy lands on whole pixels. Where the move is not a whole number of
 * the bitmap's pixels (the scale rarely makes a line's height one), it is
 * within half a pixel of the painting, and the page's areas are painted
 * again, in one painting, once the frame of the key is on the screen
 * (`refine`).
 */
import { paintPageAreas, renderPageToCanvas, type LayoutAheadPaint, type VDTDocument } from 'postext';
import type { ViewerState } from './state.js';

const dpr = () => (typeof devicePixelRatio === 'number' && devicePixelRatio > 0 ? devicePixelRatio : 1);
const now = () => (typeof performance === 'object' ? performance.now() : Date.now());

/** Copies kept off the page between passes: the pages a pass paints that
 *  moves read are seldom more. */
const SPARE = 3;

/** The paintings of `before` the moves of `paint` may copy from: those
 *  the viewer made (not the host's, #1854) that show their page at the
 *  scale painted now, made whole. Null when nothing moves. */
export function paintingsBefore(s: ViewerState, before: VDTDocument, paint: readonly LayoutAheadPaint[] | undefined): Map<number, HTMLCanvasElement> | null {
  if (!paint?.some((p) => p.from)) return null;
  const scale = s.zoom * dpr();
  const out = new Map<number, HTMLCanvasElement>();
  s.views.forEach((v, i) => {
    if (v.paint && v.painted && !v.byHost && v.painted === before.pages[i] && !v.refine && !v.areas && Math.abs(v.paintedAt - scale) < 1e-6) out.set(i, v.paint);
  });
  if (!out.size) return null;
  s.sources = new Set(paint.flatMap((p) => (p.from && out.has(p.from.pageIndex) ? [p.from.pageIndex] : [])));
  return out;
}

/** The areas of a page that waits: what it moved before is painted. */
export const asPainted = (areas: readonly LayoutAheadPaint[]): LayoutAheadPaint[] => areas.map((a) => (a.from ? { pageIndex: a.pageIndex, box: a.box } : a));

/** Give up the canvas a page painted before, or keep it while the moves
 *  of this pass may read it. */
export function giveUp(s: ViewerState, c: HTMLCanvasElement | null): void {
  if (!c) return;
  if (s.previous && [...s.previous.values()].includes(c)) s.spent.push(c);
  else c.width = c.height = 0;
}

/** The pass is done: the paintings before are given up, the copies kept
 *  for the next pass, and the moves of the pages that wait are painted as
 *  areas. */
export function endMoves(s: ViewerState): void {
  if (!s.previous) return;
  const kept = new Set(s.views.map((v) => v.paint));
  for (const c of s.previous.values()) {
    if (kept.has(c) || s.spent.includes(c)) continue;
    if (s.spare.length < SPARE) s.spare.push(c);
    else c.width = c.height = 0;
  }
  s.previous = null;
  s.sources = null;
  for (const c of s.spent) c.width = c.height = 0;
  s.spent = [];
  for (const v of s.views) if (v.areas?.some((a) => a.from)) v.areas = asPainted(v.areas);
}

/** A copy, off the page, of painting `c` as it stands. */
function copyOf(s: ViewerState, c: HTMLCanvasElement): HTMLCanvasElement | null {
  const copy = s.spare.pop() ?? s.root.ownerDocument.createElement('canvas');
  if (copy.width !== c.width || copy.height !== c.height) {
    copy.width = c.width;
    copy.height = c.height;
  }
  const ctx = copy.getContext('2d');
  if (!ctx) return null;
  ctx.globalCompositeOperation = 'copy';
  ctx.drawImage(c, 0, 0);
  ctx.globalCompositeOperation = 'source-over';
  return copy;
}

/**
 * Paint page `i` by its areas on its own canvas: the moves copied from the
 * paintings before, the rest painted. False when the page is to be
 * painted whole.
 */
export function paintMoved(s: ViewerState, i: number, areas: readonly LayoutAheadPaint[], scale: number): boolean {
  const v = s.views[i]!;
  const shown = v.paint!;
  const previous = s.previous!;
  // Moves read this page as it was: it is copied before it is painted over.
  if (s.sources?.has(i) && previous.get(i) === shown) {
    const copy = copyOf(s, shown);
    if (copy) previous.set(i, copy);
    else previous.delete(i);
  }
  const done = paintPageAreas(s.doc.pages[i]!, s.doc, shown, areas, {
    ...s.options.render,
    scale,
    trim: !!s.options.trim,
    previous: (j) => previous.get(j),
  });
  if (!done) return false;
  v.refine = done.again.length ? done.again : null;
  if (v.refine) s.refineSoon();
  return true;
}

/** Paint the areas left to `refine` on the pages of the painted window,
 *  those in view first, while `budget` ms last. True when some wait. */
export function refinePages(s: ViewerState, budget: number): boolean {
  if (!s.window) return false;
  const scale = s.zoom * dpr();
  const start = now();
  for (let i = s.window[0]; i <= s.window[1]; i++) {
    const v = s.views[i]!;
    if (!v.refine) continue;
    if (now() - start >= budget) return true;
    const page = s.doc.pages[i];
    const regions = v.refine;
    v.refine = null;
    // Painted whole, or made over, since: nothing left to do.
    if (!page || !v.paint || v.byHost || v.painted !== page || v.areas || Math.abs(v.paintedAt - scale) >= 1e-6) continue;
    try {
      renderPageToCanvas(page, s.doc, v.paint, { ...s.options.render, scale, trim: !!s.options.trim, regions });
    } catch (error) {
      s.emit('error', { pageIndex: i, error });
    }
  }
  return false;
}
