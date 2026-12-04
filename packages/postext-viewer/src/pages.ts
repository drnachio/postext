/**
 * The pages on the track: a box per page, and for the pages near the view
 * a painting, a canvas of marks (selection, annotations, host layers) and
 * an overlay of DOM (keyboard stops for the marks, host mounts).
 */
import { renderPageToCanvas } from 'postext';
import { paintAnnotations } from 'postext/annotate';
import type { PageView, ViewerState } from './state.js';
import type { LayerPageInfo } from './types.js';
import { fill } from './labels.js';
import { pagesInView } from './layout.js';

const dpr = () => (typeof devicePixelRatio === 'number' && devicePixelRatio > 0 ? devicePixelRatio : 1);

/** Make a box for every page of the document, in place of the old ones. */
export function buildPageBoxes(s: ViewerState): void {
  for (const v of s.views) releasePage(s, v);
  s.track.replaceChildren();
  const count = s.doc.pages.length;
  s.views = s.doc.pages.map((_, i) => {
    const element = s.root.ownerDocument.createElement('div');
    element.className = 'pv-page';
    element.dataset.page = String(i);
    element.setAttribute('role', 'img');
    element.setAttribute('aria-label', fill(s.labels.page, { n: i + 1, count }));
    s.track.appendChild(element);
    return { element, paint: null, marks: null, overlay: null, paintedAt: 0, mounted: new Map() };
  });
  s.window = null;
  placePageBoxes(s);
}

/** Size and place the boxes from the layout. */
export function placePageBoxes(s: ViewerState): void {
  s.track.style.width = `${s.layout.width}px`;
  s.track.style.height = `${s.layout.height}px`;
  s.views.forEach((v, i) => {
    const b = s.layout.boxes[i]!;
    Object.assign(v.element.style, { top: `${b.top}px`, left: `${b.left}px`, width: `${b.width}px`, height: `${b.height}px` });
    if (v.overlay) placeOverlay(s, v.overlay);
  });
}

function placeOverlay(s: ViewerState, overlay: HTMLElement): void {
  overlay.style.transform = `translate(${-s.inset * s.zoom}px, ${-s.inset * s.zoom}px) scale(${s.zoom})`;
}

function info(s: ViewerState, i: number): LayerPageInfo {
  return { pageIndex: i, page: s.doc.pages[i]!, document: s.doc, zoom: s.zoom };
}

function releasePage(s: ViewerState, v: PageView): void {
  for (const off of v.mounted.values()) off();
  v.mounted.clear();
  for (const c of [v.paint, v.marks]) if (c) c.width = c.height = 0;
  v.paint = v.marks = v.overlay = null;
  v.paintedAt = 0;
  v.element.replaceChildren();
  void s;
}

function openPage(s: ViewerState, i: number): void {
  const v = s.views[i]!;
  if (v.paint) return;
  const doc = s.root.ownerDocument;
  v.paint = doc.createElement('canvas');
  v.marks = doc.createElement('canvas');
  for (const c of [v.paint, v.marks]) c.setAttribute('aria-hidden', 'true');
  v.overlay = doc.createElement('div');
  v.overlay.className = 'pv-overlay';
  const page = s.doc.pages[i]!;
  Object.assign(v.overlay.style, { width: `${page.width}px`, height: `${page.height}px` });
  placeOverlay(s, v.overlay);
  v.element.append(v.paint, v.marks, v.overlay);
  mountOverlay(s, i);
}

/** Paint the page if its painting is missing or made at another size. */
function paintPage(s: ViewerState, i: number): void {
  const v = s.views[i]!;
  const scale = s.zoom * dpr();
  if (!v.paint || Math.abs(v.paintedAt - scale) < 1e-6) return;
  const paint = s.options.paintPage ?? renderPageToCanvas;
  paint(s.doc.pages[i]!, s.doc, v.paint, { ...s.options.render, scale, trim: !!s.options.trim });
  v.paintedAt = scale;
  paintMarks(s, i);
  s.emit('render', { pageIndex: i });
}

/** The marks canvas: selection, annotations, then the host layers. */
export function paintMarks(s: ViewerState, i: number): void {
  const v = s.views[i];
  if (!v?.marks || !v.paint) return;
  const scale = s.zoom * dpr();
  const b = s.layout.boxes[i]!;
  v.marks.width = Math.max(1, Math.round(b.width * dpr()));
  v.marks.height = Math.max(1, Math.round(b.height * dpr()));
  const ctx = v.marks.getContext('2d');
  if (!ctx) return;
  ctx.setTransform(scale, 0, 0, scale, -s.inset * scale, -s.inset * scale);
  const rects = s.selectionRects.get(i);
  if (rects?.length) {
    ctx.fillStyle = getComputedStyle(s.root).getPropertyValue('--pv-selection').trim() || 'rgb(47 111 214 / .3)';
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

/** The overlay: a keyboard stop over each mark, and the host mounts. */
export function mountOverlay(s: ViewerState, i: number): void {
  const v = s.views[i]!;
  if (!v.overlay) return;
  for (const off of v.mounted.values()) off();
  v.mounted.clear();
  v.overlay.replaceChildren();
  const doc = s.root.ownerDocument;
  for (const shape of s.shapes.get(i) ?? []) {
    const a = s.annotations.find((x) => x.id === shape.id);
    if (!a) continue;
    const button = doc.createElement('button');
    button.type = 'button';
    button.className = 'pv-mark';
    button.dataset.annotation = a.id;
    const text = a.label ?? a.text ?? s.markdown?.slice(a.range.start, a.range.end) ?? '';
    button.setAttribute('aria-label', fill(s.labels.annotation, { kind: s.labels.kinds[a.kind], text: text.trim() }));
    const bd = shape.bounds;
    Object.assign(button.style, { left: `${bd.x}px`, top: `${bd.y}px`, width: `${bd.width}px`, height: `${bd.height}px` });
    button.addEventListener('click', (e) => s.emit('annotationclick', { id: a.id, annotation: a, pageIndex: i, originalEvent: e }));
    v.overlay.appendChild(button);
  }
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

/** Open, paint and release pages for the current scroll. */
export function syncPages(s: ViewerState): void {
  const view = pagesInView(s.layout.boxes, s.scroller.scrollTop, s.scroller.clientHeight || 1, s.options.overscan ?? 2);
  const [lo, hi] = view ?? [0, -1];
  if (s.window) {
    for (let i = s.window[0]; i <= s.window[1]; i++) if (i < lo || i > hi) releasePage(s, s.views[i]!);
  }
  s.window = view;
  if (!view) return;
  // The pages in view first, then the overscan.
  const order: number[] = [];
  const inView = pagesInView(s.layout.boxes, s.scroller.scrollTop, s.scroller.clientHeight || 1, 0);
  if (inView) for (let i = inView[0]; i <= inView[1]; i++) order.push(i);
  for (let i = lo; i <= hi; i++) if (!order.includes(i)) order.push(i);
  for (const i of order) {
    openPage(s, i);
    paintPage(s, i);
  }
}

/** Everything painted again: after a zoom, a new document or new marks. */
export function repaintAll(s: ViewerState, what: 'pages' | 'marks' | 'overlay'): void {
  if (!s.window) return;
  for (let i = s.window[0]; i <= s.window[1]; i++) {
    const v = s.views[i]!;
    if (what === 'pages') v.paintedAt = 0;
    if (what === 'overlay') mountOverlay(s, i);
    if (what === 'pages') paintPage(s, i);
    else paintMarks(s, i);
  }
}
