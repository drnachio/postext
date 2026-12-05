/**
 * A new layout in the viewer (#1789): which pages stand, where the view
 * stays, and everything of the new state painted in one pass.
 */
import { caretAt, caretRect, rangeRects, type TextRange, type TextRect, type VDTDocument } from 'postext';
import { layoutAnnotations, type AnnotationShape } from 'postext/annotate';
import type { ViewerState } from './state.js';
import type { SetDocumentOptions, ViewerDocumentEvent } from './types.js';
import type { PageBox } from './layout.js';
import { pageMostInView } from './layout.js';
import { changeBetween, documentsAlike, offsetAfter, pagesAlike, sameValue } from './alike.js';
import { layoutPages, mountMarkStops, needsPaint, paintMarks, syncPages, type TrackView } from './pages.js';
import { ordered, sameRange } from './selection.js';

export function insetOf(doc: VDTDocument, trim: boolean | undefined): number {
  return trim ? Math.max(0, doc.trimOffset ?? 0) : 0;
}

const geometryOf = (s: ViewerState) => s.options.geometry ?? {};

/** The marks laid out on the document's pages, by page. */
export function shapesOf(s: ViewerState): Map<number, AnnotationShape[]> {
  const out = new Map<number, AnnotationShape[]>();
  if (!s.annotations.length) return out;
  const own = geometryOf(s).ownChapter;
  for (const sh of layoutAnnotations(s.doc, s.annotations, { ...s.options.marks, ...(own !== undefined ? { ownChapter: own } : {}) })) {
    const list = out.get(sh.pageIndex);
    if (list) list.push(sh);
    else out.set(sh.pageIndex, [sh]);
  }
  return out;
}

/** A range's pieces on the document's pages, by page. */
export function rectsOf(s: ViewerState, range: TextRange | null): Map<number, TextRect[]> {
  const out = new Map<number, TextRect[]>();
  if (!range) return out;
  for (const r of rangeRects(s.doc, range, geometryOf(s))) {
    const list = out.get(r.pageIndex);
    if (list) list.push(r);
    else out.set(r.pageIndex, [r]);
  }
  return out;
}

/** The pages on which two maps of pieces differ. */
function pagesThatDiffer<T>(a: Map<number, T[]>, b: Map<number, T[]>): Set<number> {
  const out = new Set<number>();
  for (const i of new Set([...a.keys(), ...b.keys()])) if (!sameValue(a.get(i), b.get(i))) out.add(i);
  return out;
}

/** The page the top of the view is on, or the first one below it; -1
 *  without pages. */
export function anchorPage(boxes: readonly PageBox[], top: number): number {
  for (let i = 0; i < boxes.length; i++) if (boxes[i]!.top + boxes[i]!.height > top) return i;
  return boxes.length - 1;
}

interface Before {
  doc: VDTDocument;
  markdown: string | undefined;
  boxes: readonly PageBox[];
  zoom: number;
  inset: number;
}

/**
 * Where the text at the top of the view went, when pages were added or
 * removed: the scroll that puts its line where it was. Null when it
 * cannot be told.
 */
function followText(s: ViewerState, before: Before, a: number, top: number): number | null {
  if (before.markdown === undefined || s.markdown === undefined) return null;
  const page = before.doc.pages[a]!;
  const box = before.boxes[a]!;
  const geometry = geometryOf(s);
  const from = Math.max(0, top - box.top) / before.zoom + before.inset;
  let offset: number | undefined;
  for (let y = from + 4; y < page.height && offset === undefined; y += 16) {
    for (const share of [0.5, 0.3, 0.7]) {
      const hit = caretAt(before.doc, a, page.width * share, y, geometry);
      if (!hit || hit.chapter !== undefined) continue;
      offset = hit.offset;
      break;
    }
  }
  if (offset === undefined) return null;
  // The page before is asked alone: the pages kept from that document
  // already count their places as the new text does.
  const was = caretRect(before.doc, offset, { ...geometry, pages: { from: a, to: a + 1 } });
  const now = caretRect(s.doc, offsetAfter(offset, changeBetween(before.markdown, s.markdown)), geometry);
  const to = now ? s.layout.boxes[now.pageIndex] : undefined;
  if (!was || !now || !to) return null;
  const wasAt = box.top + (Math.min(was.from.y, was.to.y) - before.inset) * before.zoom;
  const nowAt = to.top + (Math.min(now.from.y, now.to.y) - s.inset) * s.zoom;
  return nowAt - (wasAt - top);
}

/** The scroll that keeps the view where it was: the same point of the
 *  same page under the same pixel. */
function anchoredTop(s: ViewerState, before: Before, top: number, kept: ReadonlySet<number>): number {
  const a = anchorPage(before.boxes, top);
  const count = s.doc.pages.length;
  if (a < 0 || count === 0) return top;
  const box = before.boxes[a]!;
  const page = before.doc.pages[a]!;
  let j = kept.has(a) ? a : s.doc.pages.indexOf(page);
  if (j < 0) {
    if (count !== before.doc.pages.length) {
      const followed = followText(s, before, a, top);
      if (followed !== null) return followed;
    }
    j = Math.min(a, count - 1);
  }
  const into = top - box.top;
  // Inside the page the place is the page's own; above it (in the gap)
  // the distance to it in CSS px.
  return s.layout.boxes[j]!.top + (into >= 0 ? (into / before.zoom) * s.zoom : into);
}

/** How `setDocument` was called: the 0.2 call paints the document the
 *  viewer already shows again. */
export function documentOptions(s: ViewerState, document: VDTDocument, given: SetDocumentOptions | string | undefined): SetDocumentOptions {
  if (typeof given === 'object' && given !== null) return given;
  return { ...(given !== undefined ? { markdown: given } : {}), ...(document === s.doc ? { keep: 'none' as const } : {}) };
}

/**
 * Show `next` in place of the document held. Pages that stand keep their
 * box, painting, marks and mounts; the pages in view that changed are
 * painted before this returns, the others near the view on the frames
 * after it (`schedule`).
 */
export function applyDocument(s: ViewerState, next: VDTDocument, options: SetDocumentOptions, schedule: () => void): void {
  // Everything is read from the page first: what follows only writes,
  // so the whole pass costs the browser one layout at most.
  const top = s.scroller.scrollTop;
  const viewHeight = s.scroller.clientHeight || 1;
  const viewWidth = s.scroller.clientWidth;
  const before: Before = { doc: s.doc, markdown: s.markdown, boxes: s.layout.boxes, zoom: s.zoom, inset: s.inset };
  const had = before.doc.pages.length;
  const count = next.pages.length;
  const inset = insetOf(next, s.options.trim);
  const keep = inset === before.inset ? options.keep ?? 'equal' : 'none';

  const kept: number[] = [];
  const repainted: number[] = [];
  let alike: boolean | undefined;
  for (let i = 0; i < Math.min(had, count); i++) {
    const a = before.doc.pages[i]!;
    const b = next.pages[i]!;
    const v = s.views[i]!;
    const stands = keep !== 'none' && (a === b || (keep === 'equal' && pagesAlike(a, b) && (alike ??= documentsAlike(before.doc, next))));
    if (stands) {
      kept.push(i);
      // Its painting is this page's too.
      if (v.painted === a) v.painted = b;
    } else {
      repainted.push(i);
      v.revision++;
      // The same page asked to be painted again: its painting is stale.
      if (a === b && v.painted === a) v.painted = null;
    }
  }
  const added = Array.from({ length: Math.max(0, count - had) }, (_, k) => had + k);
  const removed = Array.from({ length: Math.max(0, had - count) }, (_, k) => count + k);

  s.doc = next;
  if (options.markdown !== undefined) s.markdown = options.markdown;
  if (options.annotations) s.annotations = [...options.annotations];
  s.inset = inset;
  const shapes = shapesOf(s);
  const marksMoved = pagesThatDiffer(s.shapes, shapes);
  s.shapes = shapes;

  layoutPages(s, viewWidth, viewHeight);
  const limit = Math.max(0, s.layout.height - viewHeight);
  const pageBefore = s.pageIndex;
  let wanted = top;
  if (options.reveal === 'page') wanted = s.layout.boxes.length ? s.layout.boxes[Math.min(pageBefore, count - 1)]!.top - s.gap : 0;
  else wanted = anchoredTop(s, before, top, new Set(kept));
  wanted = Math.max(0, Math.min(limit, wanted));
  // A scroll that would move the view by less than a device pixel is left alone.
  const moved = Math.abs(wanted - top) > 0.5;
  if (moved) s.scroller.scrollTop = wanted;
  const view: TrackView = { top: moved ? wanted : Math.min(top, limit), height: viewHeight };

  const selectionBefore = s.selection;
  const caretBefore = s.caret;
  if (options.selection !== undefined) {
    const r = options.selection;
    s.selection = r && r.end > r.start ? { start: r.start, end: r.end } : null;
  }
  if (s.caretSync) {
    // The caret holds the selection: one given alone moves the other.
    const given = options.caret;
    if (given !== undefined) {
      s.caret = given === null ? null : typeof given === 'number' ? { anchor: given, focus: given, affinity: 'downstream' } : { anchor: given.anchor ?? given.focus, focus: given.focus, affinity: given.affinity ?? 'downstream' };
      s.selection = s.caret && s.caret.anchor !== s.caret.focus ? ordered(s.caret.anchor, s.caret.focus) : null;
    } else if (options.selection !== undefined) {
      if (s.selection) s.caret = { anchor: s.selection.start, focus: s.selection.end, affinity: 'upstream' };
      else if (s.caret) s.caret = { ...s.caret, anchor: s.caret.focus };
    }
  }
  const rects = rectsOf(s, s.selection);
  const selectionMoved = pagesThatDiffer(s.selectionRects, rects);
  s.selectionRects = rects;

  const painted = new Set<number>();
  const waiting = syncPages(s, view, 0, painted);
  if (s.window) {
    for (let i = s.window[0]; i <= s.window[1]; i++) {
      // A page that was painted has its marks; one that waits gets them
      // with its painting.
      if (painted.has(i) || needsPaint(s, i)) continue;
      if (marksMoved.has(i) || options.markdown !== undefined || options.annotations) mountMarkStops(s, i);
      if (marksMoved.has(i) || selectionMoved.has(i)) paintMarks(s, i);
    }
  }

  const page = pageMostInView(s.layout.boxes, view.top, view.height);
  if (!sameRange(selectionBefore, s.selection)) s.emit('selectionchange', { range: s.selection, text: s.markdown && s.selection ? s.markdown.slice(s.selection.start, s.selection.end) : '', rects: [...rects.values()].flat() });
  s.caretSync?.(caretBefore, options.reveal === 'caret');
  const event: ViewerDocumentEvent = { document: next, kept, repainted, added, removed };
  s.emit('documentchange', event);
  if (page !== s.pageIndex) {
    s.pageIndex = page;
    s.emit('pagechange', { pageIndex: page });
  }
  if (waiting || moved) schedule();
}
