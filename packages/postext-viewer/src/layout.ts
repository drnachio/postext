/**
 * Where the pages sit in the viewer's scroll track, in CSS px: a column of
 * pages centred across, `gap` between them and round them; or the book's
 * openings, facing pages side by side at the spine (#1793). Pure, so it
 * is tested without a browser.
 */
import type { ViewerZoom } from './types.js';

export interface PageSize {
  width: number;
  height: number;
}

export interface PageBox {
  top: number;
  left: number;
  width: number;
  height: number;
}

export interface TrackLayout {
  boxes: PageBox[];
  width: number;
  height: number;
}

/** The shown size of each page (trimmed when `inset` is set), in page px. */
export function shownSizes(pages: readonly PageSize[], inset: number): PageSize[] {
  return pages.map((p) => ({ width: Math.max(1, p.width - 2 * inset), height: Math.max(1, p.height - 2 * inset) }));
}

/** Where a page stands in a book laid out by its openings: the side of
 *  the spine, and the opening it belongs to, counted from the document's
 *  first. */
export interface PagePlace {
  side: 'left' | 'right';
  row: number;
}

/**
 * The place of each page of a book laid out by its openings. Page `i` is
 * a recto when `offset + i` is even (`offset`: the pages of the book
 * before this document's first, `doc.pageIndexOffset`), and a verso
 * shares its opening with the recto after it. A recto is the right page
 * of a book bound on its left edge and the left page of one bound on its
 * right. A first page that is a recto, and a last one that is a verso,
 * stand alone on their side.
 */
export function openingPlaces(count: number, offset: number, rightBound: boolean): PagePlace[] {
  const opening = (physical: number) => Math.floor((physical + 1) / 2);
  const first = opening(offset);
  return Array.from({ length: count }, (_, i) => {
    const physical = offset + i;
    const recto = ((physical % 2) + 2) % 2 === 0;
    return { side: recto !== rightBound ? 'right' as const : 'left' as const, row: opening(physical) - first };
  });
}

/** CSS px per page px for a zoom in a viewport of `width` × `height`;
 *  `facing`: an opening, two pages wide, is what is fitted. */
export function resolveZoom(zoom: ViewerZoom, sizes: readonly PageSize[], width: number, height: number, gap: number, min = 0.1, max = 8, facing = false): number {
  const clamp = (z: number) => Math.min(max, Math.max(min, z));
  if (typeof zoom === 'number') return clamp(zoom);
  if (!sizes.length || width <= 0) return 1;
  const widest = Math.max(...sizes.map((s) => s.width)) * (facing ? 2 : 1);
  const fitW = (width - 2 * gap) / widest;
  if (zoom === 'fit-width' || height <= 0) return clamp(fitW);
  const tallest = Math.max(...sizes.map((s) => s.height));
  return clamp(Math.min(fitW, (height - 2 * gap) / tallest));
}

/**
 * The pages on the track. With `places` (`openingPlaces`) the pages of an
 * opening stand side by side, their inner edges together at the spine,
 * which runs down the middle of the track; their heads are level, and an
 * opening is as tall as its taller page. Without, a column of pages.
 */
export function layoutTrack(sizes: readonly PageSize[], zoom: number, gap: number, viewportWidth: number, places?: readonly PagePlace[]): TrackLayout {
  const widest = sizes.length ? Math.max(...sizes.map((s) => s.width * zoom)) : 0;
  if (places) {
    const width = Math.max(viewportWidth, 2 * widest + 2 * gap);
    const spine = width / 2;
    const boxes: PageBox[] = [];
    let top = gap;
    for (let i = 0; i < sizes.length;) {
      let end = i + 1;
      while (end < sizes.length && places[end]!.row === places[i]!.row) end++;
      let tallest = 0;
      for (let k = i; k < end; k++) {
        const w = sizes[k]!.width * zoom;
        const h = sizes[k]!.height * zoom;
        boxes.push({ top, left: places[k]!.side === 'left' ? spine - w : spine, width: w, height: h });
        tallest = Math.max(tallest, h);
      }
      top += tallest + gap;
      i = end;
    }
    return { boxes, width, height: Math.max(top, gap) };
  }
  const width = Math.max(viewportWidth, widest + 2 * gap);
  let top = gap;
  const boxes = sizes.map((s) => {
    const w = s.width * zoom;
    const h = s.height * zoom;
    const box = { top, left: (width - w) / 2, width: w, height: h };
    top += h + gap;
    return box;
  });
  return { boxes, width, height: Math.max(top, gap) };
}

/** The first and last page within `overscan` pages of the view. */
export function pagesInView(boxes: readonly PageBox[], scrollTop: number, viewHeight: number, overscan = 0): [number, number] | null {
  let first = -1;
  let last = -1;
  for (let i = 0; i < boxes.length; i++) {
    const b = boxes[i]!;
    if (b.top + b.height < scrollTop || b.top > scrollTop + viewHeight) continue;
    if (first < 0) first = i;
    last = i;
  }
  if (first < 0) return null;
  return [Math.max(0, first - overscan), Math.min(boxes.length - 1, last + overscan)];
}

/** The page that shows most of itself; the first one on a tie. */
export function pageMostInView(boxes: readonly PageBox[], scrollTop: number, viewHeight: number): number {
  let best = 0;
  let most = -1;
  for (let i = 0; i < boxes.length; i++) {
    const b = boxes[i]!;
    const seen = Math.min(b.top + b.height, scrollTop + viewHeight) - Math.max(b.top, scrollTop);
    if (seen > most + 0.5) {
      most = seen;
      best = i;
    }
  }
  return best;
}

/** The page under a track point, in sheet px (`inset` is the trim). */
export function trackToPage(boxes: readonly PageBox[], zoom: number, inset: number, x: number, y: number): { pageIndex: number; x: number; y: number } | null {
  for (let i = 0; i < boxes.length; i++) {
    const b = boxes[i]!;
    if (y < b.top || y > b.top + b.height || x < b.left || x > b.left + b.width) continue;
    return { pageIndex: i, x: (x - b.left) / zoom + inset, y: (y - b.top) / zoom + inset };
  }
  return null;
}

/** A sheet point of a page on the track. */
export function pageToTrack(boxes: readonly PageBox[], zoom: number, inset: number, pageIndex: number, x: number, y: number): { x: number; y: number } | null {
  const b = boxes[pageIndex];
  if (!b) return null;
  return { x: b.left + (x - inset) * zoom, y: b.top + (y - inset) * zoom };
}

/** Where to scroll so that a track point stands a third of the way down
 *  the view. */
export function scrollFor(trackY: number, viewHeight: number, trackHeight: number): number {
  return Math.max(0, Math.min(trackHeight - viewHeight, trackY - viewHeight / 3));
}

/**
 * The scroll along one axis that shows `[from, to]` in a view `view`
 * long, of a track `extent` long. `'nearest'`: the least scroll, with
 * `margin` round the place, and `scroll` itself when the view already
 * shows it (a place longer than the view shows its start). `'start'`: the
 * place at the view's start, `margin` before it. `'center'`: in the
 * middle.
 */
export function revealAlong(align: 'nearest' | 'start' | 'center', scroll: number, view: number, from: number, to: number, extent: number, margin: number): number {
  const m = Math.max(0, Math.min(margin, (view - (to - from)) / 2));
  let wanted = scroll;
  if (align === 'start') wanted = from - m;
  else if (align === 'center') wanted = (from + to) / 2 - view / 2;
  else if (from - m < scroll || to - from > view) wanted = from - m;
  else if (to + m > scroll + view) wanted = to + m - view;
  return Math.max(0, Math.min(Math.max(0, extent - view), wanted));
}

/**
 * How far a track is scrolled, as a page and a fraction of it: the page
 * the top of the view is on, or the first one below it, and the share of
 * that page's height above the view's top (below 0 in the space above the
 * page). Null without pages.
 */
export function positionAt(boxes: readonly PageBox[], scrollTop: number): { pageIndex: number; fraction: number } | null {
  if (!boxes.length) return null;
  let i = boxes.findIndex((b) => b.top + b.height > scrollTop);
  if (i < 0) i = boxes.length - 1;
  const b = boxes[i]!;
  return { pageIndex: i, fraction: b.height > 0 ? (scrollTop - b.top) / b.height : 0 };
}

/** The scroll that puts a position at the top of the view; null when
 *  the page is not there. */
export function scrollOfPosition(boxes: readonly PageBox[], position: { pageIndex: number; fraction: number }): number | null {
  const b = boxes[Math.max(0, Math.min(boxes.length - 1, Math.round(position.pageIndex)))];
  if (!b || !Number.isFinite(position.fraction)) return null;
  return b.top + position.fraction * b.height;
}

/**
 * The page a step of a whole view goes to from page `i`: the first page
 * of the next row of the track, or of the row before. In a column that is
 * the next page; by openings, the next opening.
 */
export function pageByRow(boxes: readonly PageBox[], i: number, direction: 1 | -1): number {
  const here = boxes[i];
  if (!here) return Math.max(0, Math.min(boxes.length - 1, i));
  if (direction > 0) {
    const next = boxes.findIndex((b, k) => k > i && b.top > here.top);
    return next < 0 ? i : next;
  }
  let before = -1;
  for (let k = i - 1; k >= 0; k--) {
    if (boxes[k]!.top >= here.top) continue;
    if (before >= 0 && boxes[k]!.top < boxes[before]!.top) break;
    before = k;
  }
  return before < 0 ? i : before;
}
