/**
 * The pages on the track: a box per page, and for the pages near the view
 * a painting, a canvas of marks (selection, annotations, host layers) and
 * an overlay of DOM (keyboard stops for the marks, host mounts).
 *
 * A painting is made on a canvas of its own and put in the box when it is
 * done (#1789): the painting before it shows until then, so a page that
 * changes is never seen blank.
 */
import { renderPageToCanvas } from 'postext';
import { paintAnnotations } from 'postext/annotate';
import type { PageView, ViewerState } from './state.js';
import type { ViewerZoomSource } from './types.js';
import { cutOf, dressChanges, fill, pageName, readDress } from './labels.js';
import { guarded, layerInfo, placeMounts, releaseMounts, syncMounts, type MountReason } from './mounts.js';
import { layoutTrack, openingPlaces, pagesInView, resolveZoom, shownSizes } from './layout.js';
import { giveUp, paintMoved } from './moves.js';
import { hostPaints, paintsByAreas } from './host.js';

const dpr = () => (typeof devicePixelRatio === 'number' && devicePixelRatio > 0 ? devicePixelRatio : 1);
const now = () => (typeof performance === 'object' ? performance.now() : Date.now());

/** The part of the track in view, in CSS px. */
export interface TrackView {
  top: number;
  height: number;
}

export function viewOf(s: ViewerState): TrackView {
  return { top: s.scroller.scrollTop, height: s.scroller.clientHeight || 1 };
}

/**
 * Sizes, zoom and places of the pages for a viewport of `width` × `height`
 * CSS px, written to the boxes. True when the zoom changed.
 */
export function layoutPages(s: ViewerState, width: number, height: number, source: ViewerZoomSource = 'api'): boolean {
  s.sizes = shownSizes(s.doc.pages, s.inset);
  // By openings: each page on its side of the spine, as the book is bound.
  s.places = s.options.spread === 'facing' ? openingPlaces(s.doc.pages.length, s.doc.pageIndexOffset ?? 0, s.doc.binding === 'right') : null;
  const zoom = resolveZoom(s.zoomMode, s.sizes, width, height, s.gap, s.options.minZoom, s.options.maxZoom, !!s.places);
  const changed = Math.abs(zoom - s.zoom) > 1e-9;
  s.zoom = zoom;
  s.layout = layoutTrack(s.sizes, s.zoom, s.gap, width, s.places ?? undefined);
  syncPageBoxes(s);
  placePageBoxes(s);
  placeOverlays(s);
  if (changed) {
    // The layers that follow what changes are told of the zoom.
    s.views.forEach((v, i) => {
      if (v.marks) syncMounts(s, i, 'tell');
    });
    s.emit('zoomchange', { zoom, source });
  }
  return changed;
}

/** As many boxes as the document has pages: the ones there stay, boxes
 *  are added at the end or taken from it. */
export function syncPageBoxes(s: ViewerState): void {
  const count = s.doc.pages.length;
  const had = s.views.length;
  if (had === count) return;
  while (s.views.length > count) {
    const v = s.views.pop()!;
    releasePage(v);
    v.element.remove();
  }
  if (s.window) s.window = count ? [Math.min(s.window[0], count - 1), Math.min(s.window[1], count - 1)] : null;
  for (let i = s.views.length; i < count; i++) {
    const element = s.root.ownerDocument.createElement('div');
    element.className = 'pv-page';
    element.dataset.page = String(i);
    element.setAttribute('role', 'img');
    s.track.appendChild(element);
    s.views.push({ element, paint: null, marks: null, overlay: null, paintedAt: 0, painted: null, areas: null, refine: null, byHost: false, revision: 0, placed: null, mounted: new Map(), name: null, cut: null, side: null, dress: { attributes: new Map(), classes: [] } });
  }
}

/**
 * Every page's element named ("Page 3 of 30": each name holds the count)
 * and dressed: `data-side` by openings, `data-cut` on a page with a die
 * cut, and what the host's
 * `pageAttributes` says. Asked again at each new document; only what
 * differs from what the element has is written.
 */
export function namePages(s: ViewerState): void {
  const count = s.views.length;
  s.views.forEach((v, i) => {
    const page = s.doc.pages[i];
    if (!page) return;
    const el = v.element;
    try {
      const name = pageName(s.labels.page, page, i, count);
      if (name !== v.name) el.setAttribute('aria-label', (v.name = name));
      if (page.pageLabel !== undefined) el.setAttribute('data-page-label', page.pageLabel);
      else el.removeAttribute('data-page-label');
      if (page.id) el.setAttribute('data-page-id', page.id);
      else el.removeAttribute('data-page-id');
      const side = s.places?.[i]?.side ?? null;
      if (side !== v.side) {
        if (side === null) el.removeAttribute('data-side');
        else el.setAttribute('data-side', side);
        v.side = side;
      }
      const cut = cutOf(page);
      if (cut !== v.cut) {
        if (cut === null) el.removeAttribute('data-cut');
        else el.setAttribute('data-cut', cut);
        v.cut = cut;
      }
      const dress = readDress(s.options.pageAttributes?.(page, i));
      const changes = dressChanges(v.dress, dress);
      // What was written is what is held, should one of them be refused.
      for (const name of changes.remove) {
        el.removeAttribute(name);
        v.dress.attributes.delete(name);
      }
      for (const [name, value] of changes.set) {
        el.setAttribute(name, value);
        v.dress.attributes.set(name, value);
      }
      if (changes.removeClasses.length) el.classList.remove(...changes.removeClasses);
      if (changes.addClasses.length) el.classList.add(...changes.addClasses);
      v.dress.classes = dress.classes;
    } catch (error) {
      s.emit('error', { pageIndex: i, error });
    }
  });
}

/** Size and place the boxes from the layout: only those that moved. */
export function placePageBoxes(s: ViewerState): void {
  const width = `${s.layout.width}px`;
  const height = `${s.layout.height}px`;
  if (s.track.style.width !== width) s.track.style.width = width;
  if (s.track.style.height !== height) s.track.style.height = height;
  s.views.forEach((v, i) => {
    const b = s.layout.boxes[i]!;
    const p = v.placed;
    if (p && p.top === b.top && p.left === b.left && p.width === b.width && p.height === b.height) return;
    Object.assign(v.element.style, { top: `${b.top}px`, left: `${b.left}px`, width: `${b.width}px`, height: `${b.height}px` });
    v.placed = b;
  });
}

function placeOverlay(s: ViewerState, i: number): void {
  const v = s.views[i]!;
  const page = s.doc.pages[i];
  if (!v.overlay || !page) return;
  const style = v.overlay.style;
  const size = { width: `${page.width}px`, height: `${page.height}px` };
  if (style.width !== size.width) style.width = size.width;
  if (style.height !== size.height) style.height = size.height;
  const transform = `translate(${-s.inset * s.zoom}px, ${-s.inset * s.zoom}px) scale(${s.zoom})`;
  if (style.transform !== transform) style.transform = transform;
  placeMounts(s, i);
}

/** The overlays and the mounts follow the zoom. */
export function placeOverlays(s: ViewerState): void {
  s.views.forEach((v, i) => {
    if (v.overlay) placeOverlay(s, i);
  });
}

function releaseCanvas(c: HTMLCanvasElement | null): void {
  if (c) c.width = c.height = 0;
}

export function releasePage(v: PageView): void {
  releaseMounts(v);
  releaseCanvas(v.paint);
  releaseCanvas(v.marks);
  v.paint = v.marks = v.overlay = null;
  v.paintedAt = 0;
  v.painted = null;
  v.areas = null;
  v.refine = null;
  v.byHost = false;
  v.element.replaceChildren();
}

/** The marks canvas and the overlay of a page that came near the view;
 *  its painting follows (`paintPage`). */
function openPage(s: ViewerState, i: number): void {
  const v = s.views[i]!;
  if (v.marks) return;
  const doc = s.root.ownerDocument;
  v.marks = doc.createElement('canvas');
  v.marks.setAttribute('aria-hidden', 'true');
  v.overlay = doc.createElement('div');
  v.overlay.className = 'pv-overlay';
  placeOverlay(s, i);
  v.element.append(v.marks, v.overlay);
}

/** Whether the page's box is open and shows another page, or the page at
 *  another size, than it should. */
export function needsPaint(s: ViewerState, i: number): boolean {
  const v = s.views[i];
  if (!v?.marks) return false;
  return v.painted !== s.doc.pages[i] || Math.abs(v.paintedAt - s.zoom * dpr()) >= 1e-6;
}

/**
 * Paint the page when its painting is missing, of the layout before or
 * made at another size. The painting is made aside and takes the place of
 * the one in the box when it is done. True when the page was painted.
 */
export function paintPage(s: ViewerState, i: number): boolean {
  if (!needsPaint(s, i)) return false;
  const v = s.views[i]!;
  const page = s.doc.pages[i]!;
  const scale = s.zoom * dpr();
  // The page differs from the one painted in a few areas (a paragraph laid
  // out ahead of its build, #1824): painted over in them, on the painting
  // it has. One whose painting is missing, of another size, made by the
  // host's own painter or to be made by it (#1854) is painted whole, as is
  // one this fails on.
  const areas = v.areas;
  v.areas = null;
  const byHost = hostPaints(s.options, page, s.doc, (error) => s.emit('error', { pageIndex: i, error }));
  if (areas && v.paint && v.painted && paintsByAreas(v.byHost, byHost) && Math.abs(v.paintedAt - scale) < 1e-6) {
    try {
      // With moves (#1848), copied from the paintings before; false:
      // painted whole.
      if (s.previous) {
        if (!paintMoved(s, i, areas, scale)) throw new Error('painted whole');
      } else {
        renderPageToCanvas(page, s.doc, v.paint, { ...s.options.render, scale, trim: !!s.options.trim, regions: areas.map((a) => a.box) });
        v.refine = null;
      }
      v.painted = page;
      placeOverlay(s, i);
      mountOverlay(s, i, 'page');
      paintMarks(s, i);
      s.emit('render', { pageIndex: i });
      return true;
    } catch {
      // Painted whole below, to a canvas of its own.
    }
  }
  const paint = byHost ? s.options.paintPage! : renderPageToCanvas;
  let buffer = s.root.ownerDocument.createElement('canvas');
  buffer.setAttribute('aria-hidden', 'true');
  let failed = false;
  try {
    paint(page, s.doc, buffer, { ...s.options.render, scale, trim: !!s.options.trim });
  } catch (error) {
    // The page is left blank (not half painted) and counts as painted,
    // so the frame goes on to the others; `repaint` tries it again.
    failed = true;
    releaseCanvas(buffer);
    buffer = s.root.ownerDocument.createElement('canvas');
    buffer.setAttribute('aria-hidden', 'true');
    s.emit('error', { pageIndex: i, error });
  }
  const before = v.paint;
  if (before) before.replaceWith(buffer);
  else v.element.insertBefore(buffer, v.marks);
  giveUp(s, before);
  v.paint = buffer;
  v.paintedAt = scale;
  v.refine = null;
  v.byHost = byHost;
  if (v.painted !== page) {
    // Another page in this box: its size, its stops and the host's own
    // DOM are the new page's.
    v.painted = page;
    placeOverlay(s, i);
    mountOverlay(s, i, 'page');
  }
  paintMarks(s, i);
  if (!failed) s.emit('render', { pageIndex: i });
  return true;
}

function selectionColor(s: ViewerState): string {
  if (s.selectionColor === null) {
    s.selectionColor = getComputedStyle(s.root).getPropertyValue('--pv-selection').trim() || 'rgb(47 111 214 / .3)';
    // Read once for everything painted in this task; a host may restyle
    // the viewer at any time after it.
    queueMicrotask(() => {
      s.selectionColor = null;
    });
  }
  return s.selectionColor;
}

/** The marks canvas: selection, annotations, then the host layers. */
export function paintMarks(s: ViewerState, i: number): void {
  const v = s.views[i];
  if (!v?.marks) return;
  const scale = s.zoom * dpr();
  const b = s.layout.boxes[i]!;
  const width = Math.max(1, Math.round(b.width * dpr()));
  const height = Math.max(1, Math.round(b.height * dpr()));
  const ctx = v.marks.getContext('2d');
  if (!ctx) return;
  if (v.marks.width !== width || v.marks.height !== height) {
    v.marks.width = width;
    v.marks.height = height;
  } else {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, width, height);
  }
  ctx.setTransform(scale, 0, 0, scale, -s.inset * scale, -s.inset * scale);
  const rects = s.selectionRects.get(i);
  if (rects?.length) {
    ctx.fillStyle = selectionColor(s);
    for (const r of rects) {
      ctx.beginPath();
      r.quad.forEach((p, k) => (k ? ctx.lineTo(p.x, p.y) : ctx.moveTo(p.x, p.y)));
      ctx.closePath();
      ctx.fill();
    }
  }
  const composing = s.composingRects.get(i);
  if (composing?.length) {
    // Under the text a composition has put, as the platform draws it.
    ctx.strokeStyle = getComputedStyle(s.root).getPropertyValue('--pv-caret').trim() || '#111';
    ctx.lineWidth = 1 / s.zoom;
    ctx.beginPath();
    for (const r of composing) {
      ctx.moveTo(r.quad[3]!.x, r.quad[3]!.y);
      ctx.lineTo(r.quad[2]!.x, r.quad[2]!.y);
    }
    ctx.stroke();
  }
  const shapes = s.shapes.get(i);
  if (shapes?.length) paintAnnotations(ctx, shapes);
  for (const layer of s.layers) {
    if (!layer.paint) continue;
    ctx.save();
    guarded(s, i, layer.id, () => layer.paint!(ctx, layerInfo(s, i)));
    ctx.restore();
  }
}

/**
 * A keyboard stop over each mark of the page. The stops there are kept
 * when the marks are the same ones in the same order (their names and
 * places are brought up to date), so a stop that has the focus keeps it
 * while the host types.
 */
export function mountMarkStops(s: ViewerState, i: number): void {
  const v = s.views[i]!;
  if (!v.overlay) return;
  const wanted: { id: string; label: string; style: Record<string, string> }[] = [];
  for (const shape of s.shapes.get(i) ?? []) {
    const a = s.annotations.find((x) => x.id === shape.id);
    if (!a) continue;
    const text = a.label ?? a.text ?? s.markdown?.slice(a.range.start, a.range.end) ?? '';
    const bd = shape.bounds;
    wanted.push({
      id: a.id,
      label: fill(s.labels.annotation, { kind: s.labels.kinds[a.kind], text: text.trim() }),
      style: { left: `${bd.x}px`, top: `${bd.y}px`, width: `${bd.width}px`, height: `${bd.height}px` },
    });
  }
  const stops = [...v.overlay.querySelectorAll<HTMLButtonElement>(':scope > button.pv-mark')];
  if (stops.length === wanted.length && stops.every((b, k) => b.dataset.annotation === wanted[k]!.id)) {
    stops.forEach((b, k) => {
      if (b.getAttribute('aria-label') !== wanted[k]!.label) b.setAttribute('aria-label', wanted[k]!.label);
      Object.assign(b.style, wanted[k]!.style);
    });
    return;
  }
  for (const b of stops) b.remove();
  const doc = s.root.ownerDocument;
  const first = v.overlay.firstChild;
  for (const w of wanted) {
    const button = doc.createElement('button');
    button.type = 'button';
    button.className = 'pv-mark';
    button.dataset.annotation = w.id;
    button.setAttribute('aria-label', w.label);
    Object.assign(button.style, w.style);
    button.addEventListener('click', (e) => {
      // The mark and the page as they are when it is pressed.
      const a = s.annotations.find((x) => x.id === w.id);
      const pageIndex = s.views.indexOf(v);
      if (a && pageIndex >= 0) s.emit('annotationclick', { id: a.id, annotation: a, pageIndex, originalEvent: e });
    });
    v.overlay.insertBefore(button, first);
  }
}

/** A keyboard stop over each mark of the page, and the host mounts
 *  brought up to date for `reason`. */
export function mountOverlay(s: ViewerState, i: number, reason: MountReason): void {
  mountMarkStops(s, i);
  syncMounts(s, i, reason);
}

/** The page the reader is working on: the one the selection ends on. */
function leadPage(s: ViewerState): number {
  let last = -1;
  for (const i of s.selectionRects.keys()) last = i;
  return last;
}

/**
 * Open and release pages for the part of the track in view, and paint
 * those that need it: the page the selection ends on and the pages in
 * view at once, the pages beyond them while `budget` ms last. True when
 * pages still wait for their painting (the caller comes back on the next
 * frame). `painted` gathers the pages painted.
 */
export function syncPages(s: ViewerState, view: TrackView = viewOf(s), budget = Infinity, painted?: Set<number>): boolean {
  const win = pagesInView(s.layout.boxes, view.top, view.height, s.options.overscan ?? 2);
  const [lo, hi] = win ?? [0, -1];
  if (s.window) {
    for (let i = s.window[0]; i <= s.window[1]; i++) if ((i < lo || i > hi) && s.views[i]) releasePage(s.views[i]!);
  }
  s.window = win;
  if (!win) return false;
  const inView = pagesInView(s.layout.boxes, view.top, view.height, 0) ?? [0, -1];
  const seen = (i: number) => i >= inView[0] && i <= inView[1];
  const lead = leadPage(s);
  const order: number[] = [];
  if (seen(lead)) order.push(lead);
  for (let i = inView[0]; i <= inView[1]; i++) if (i !== lead) order.push(i);
  if (lead >= lo && lead <= hi && !seen(lead)) order.push(lead);
  for (let i = lo; i <= hi; i++) if (!order.includes(i)) order.push(i);
  const start = now();
  let waiting = false;
  for (const i of order) {
    openPage(s, i);
    if (!seen(i) && now() - start >= budget) {
      waiting ||= needsPaint(s, i);
      continue;
    }
    if (paintPage(s, i)) painted?.add(i);
  }
  return waiting;
}

/**
 * Everything in the painted window again: the paintings (after a zoom,
 * those in view at once, the rest on the next frames: true when some
 * wait), the marks, or the marks with their keyboard stops and the host
 * mounts brought up to date for `reason`.
 */
export function repaintAll(s: ViewerState, what: 'pages' | 'marks' | 'overlay', reason: MountReason = 'marks'): boolean {
  if (!s.window) return false;
  if (what === 'pages') {
    for (let i = s.window[0]; i <= s.window[1]; i++) s.views[i]!.paintedAt = 0;
    return syncPages(s, viewOf(s), 0);
  }
  for (let i = s.window[0]; i <= s.window[1]; i++) {
    if (what === 'overlay') mountOverlay(s, i, reason);
    paintMarks(s, i);
  }
  return false;
}
