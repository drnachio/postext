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
import type { LayerPageInfo } from './types.js';
import { fill } from './labels.js';
import { layoutTrack, pagesInView, resolveZoom, shownSizes } from './layout.js';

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
export function layoutPages(s: ViewerState, width: number, height: number): boolean {
  s.sizes = shownSizes(s.doc.pages, s.inset);
  const zoom = resolveZoom(s.zoomMode, s.sizes, width, height, s.gap, s.options.minZoom, s.options.maxZoom);
  const changed = Math.abs(zoom - s.zoom) > 1e-9;
  s.zoom = zoom;
  s.layout = layoutTrack(s.sizes, s.zoom, s.gap, width);
  syncPageBoxes(s);
  placePageBoxes(s);
  placeOverlays(s);
  if (changed) s.emit('zoomchange', { zoom });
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
    s.views.push({ element, paint: null, marks: null, overlay: null, paintedAt: 0, painted: null, revision: 0, placed: null, mounted: new Map() });
  }
  // "Page 3 of 30": every name holds the count.
  s.views.forEach((v, i) => v.element.setAttribute('aria-label', fill(s.labels.page, { n: i + 1, count })));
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
}

/** The overlays follow the zoom. */
export function placeOverlays(s: ViewerState): void {
  s.views.forEach((v, i) => {
    if (v.overlay) placeOverlay(s, i);
  });
}

function info(s: ViewerState, i: number): LayerPageInfo {
  return { pageIndex: i, page: s.doc.pages[i]!, document: s.doc, zoom: s.zoom, revision: s.views[i]!.revision };
}

function releaseCanvas(c: HTMLCanvasElement | null): void {
  if (c) c.width = c.height = 0;
}

export function releasePage(v: PageView): void {
  for (const off of v.mounted.values()) off();
  v.mounted.clear();
  releaseCanvas(v.paint);
  releaseCanvas(v.marks);
  v.paint = v.marks = v.overlay = null;
  v.paintedAt = 0;
  v.painted = null;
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
  const paint = s.options.paintPage ?? renderPageToCanvas;
  const buffer = s.root.ownerDocument.createElement('canvas');
  buffer.setAttribute('aria-hidden', 'true');
  paint(page, s.doc, buffer, { ...s.options.render, scale, trim: !!s.options.trim });
  const before = v.paint;
  if (before) before.replaceWith(buffer);
  else v.element.insertBefore(buffer, v.marks);
  releaseCanvas(before);
  v.paint = buffer;
  v.paintedAt = scale;
  if (v.painted !== page) {
    // Another page in this box: its size, its stops and the host's own
    // DOM are the new page's.
    v.painted = page;
    placeOverlay(s, i);
    mountOverlay(s, i);
  }
  paintMarks(s, i);
  s.emit('render', { pageIndex: i });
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
  const shapes = s.shapes.get(i);
  if (shapes?.length) paintAnnotations(ctx, shapes);
  for (const layer of s.layers) {
    if (!layer.paint) continue;
    ctx.save();
    layer.paint(ctx, info(s, i));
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

/** The host layers' own DOM over the page, mounted anew. */
export function mountLayers(s: ViewerState, i: number): void {
  const v = s.views[i]!;
  if (!v.overlay) return;
  for (const off of v.mounted.values()) off();
  v.mounted.clear();
  const doc = s.root.ownerDocument;
  for (const layer of s.layers) {
    if (!layer.mount) continue;
    const host = doc.createElement('div');
    host.className = 'pv-host';
    host.dataset.layer = layer.id;
    v.overlay.appendChild(host);
    const off = layer.mount(host, info(s, i));
    v.mounted.set(layer.id, () => {
      if (typeof off === 'function') off();
      host.remove();
    });
  }
}

/** The overlay: a keyboard stop over each mark, and the host mounts. */
export function mountOverlay(s: ViewerState, i: number): void {
  mountMarkStops(s, i);
  mountLayers(s, i);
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
 * wait), the marks, or the overlays with the marks.
 */
export function repaintAll(s: ViewerState, what: 'pages' | 'marks' | 'overlay'): boolean {
  if (!s.window) return false;
  if (what === 'pages') {
    for (let i = s.window[0]; i <= s.window[1]; i++) s.views[i]!.paintedAt = 0;
    return syncPages(s, viewOf(s), 0);
  }
  for (let i = s.window[0]; i <= s.window[1]; i++) {
    if (what === 'overlay') mountOverlay(s, i);
    paintMarks(s, i);
  }
  return false;
}
