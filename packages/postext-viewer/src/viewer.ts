/**
 * `createViewer` (#1764): a document's pages in a scrolling column,
 * painted with `renderPageToCanvas`, with the selection as Markdown
 * ranges, annotation marks from `postext/annotate`, and host layers.
 * The viewer keeps no records of its own: the host owns the annotations
 * and decides what a selection or a press means.
 */
import { rangeRects, type TextRange, type VDTDocument } from 'postext';
import type { Annotation } from 'postext/annotate';
import type { ViewerState } from './state.js';
import type { PostextViewer, RevealOptions, SetDocumentOptions, ViewerEvents, ViewerLayer, ViewerOptions, ViewerZoom } from './types.js';
import { addStyles } from './styles.js';
import { fill, labelsOf } from './labels.js';
import { pageMostInView, pageToTrack, scrollFor } from './layout.js';
import { layoutPages, mountOverlay, paintMarks, releasePage, repaintAll, syncPages } from './pages.js';
import { applyDocument, documentOptions, insetOf, rectsOf, shapesOf } from './relayout.js';
import { attachInput, clientToPage } from './input.js';
import { createCaret, type CaretControl } from './caret.js';
import { sameRange, selectedText } from './selection.js';

export function createViewer(container: HTMLElement, options: ViewerOptions): PostextViewer {
  const own = container.ownerDocument;
  addStyles(own);
  const root = own.createElement('div');
  root.className = 'postext-viewer';
  root.tabIndex = 0;
  root.setAttribute('role', 'region');
  const scroller = own.createElement('div');
  scroller.className = 'pv-scroll';
  const track = own.createElement('div');
  track.className = 'pv-track';
  const live = own.createElement('div');
  live.className = 'pv-live';
  live.setAttribute('aria-live', 'polite');
  scroller.appendChild(track);
  root.append(scroller, live);
  container.appendChild(root);

  const handlers = new Map<keyof ViewerEvents, Set<(e: never) => void>>();
  const s: ViewerState = {
    options,
    labels: labelsOf(options.labels),
    doc: options.document,
    markdown: options.markdown,
    annotations: options.annotations ?? [],
    shapes: new Map(),
    zoomMode: options.zoom ?? 'fit-width',
    zoom: 1,
    gap: options.gap ?? 16,
    inset: insetOf(options.document, options.trim),
    sizes: [],
    layout: { boxes: [], width: 0, height: 0 },
    views: [],
    window: null,
    pageIndex: 0,
    selection: null,
    selectionRects: new Map(),
    caret: null,
    caretLine: null,
    caretGoal: undefined,
    caretSync: null,
    layers: [...(options.layers ?? [])],
    root,
    scroller,
    track,
    live,
    frame: 0,
    selectionColor: null,
    destroyed: false,
    emit(type, event) {
      for (const h of handlers.get(type) ?? []) (h as (e: typeof event) => void)(event);
    },
  };
  root.setAttribute('aria-label', s.labels.viewer);

  const geometry = () => s.options.geometry ?? {};

  let caret: CaretControl | null = null;
  const relayout = () => {
    const changed = layoutPages(s, scroller.clientWidth, scroller.clientHeight);
    // The pages moved under the caret.
    caret?.place();
    return changed;
  };

  let first = true;
  const update = () => {
    s.frame = 0;
    if (s.destroyed) return;
    // The pages in view now; those beyond them a few ms a frame.
    if (syncPages(s, undefined, 8)) schedule();
    const page = pageMostInView(s.layout.boxes, scroller.scrollTop, scroller.clientHeight || 1);
    if (first) {
      // The opening zoom and page, for listeners added after createViewer.
      first = false;
      s.pageIndex = page;
      s.emit('zoomchange', { zoom: s.zoom });
      s.emit('pagechange', { pageIndex: page });
    } else if (page !== s.pageIndex) {
      s.pageIndex = page;
      s.emit('pagechange', { pageIndex: page });
    }
  };
  function schedule(): void {
    if (!s.frame && !s.destroyed) s.frame = requestAnimationFrame(update);
  }

  const layoutMarks = () => {
    s.shapes = shapesOf(s);
  };

  const selectionEvent = () => ({
    range: s.selection,
    text: selectedText(s.markdown, s.selection),
    rects: [...s.selectionRects.values()].flat(),
  });

  const setSelection = (range: TextRange | null, final: boolean) => {
    const next = range && range.end > range.start ? { start: range.start, end: range.end } : null;
    const changed = !sameRange(next, s.selection);
    const before = new Set(s.selectionRects.keys());
    s.selection = next;
    s.selectionRects = rectsOf(s, next);
    for (const i of new Set([...before, ...s.selectionRects.keys()])) paintMarks(s, i);
    if (changed) s.emit('selectionchange', selectionEvent());
    if (final) {
      s.emit('select', selectionEvent());
      live.textContent = next ? fill(s.labels.selection, { count: next.end - next.start, text: selectedText(s.markdown, next) }) : s.labels.selectionCleared;
    }
  };

  const scrollToTrack = (y: number, opt?: RevealOptions) => {
    scroller.scrollTo({ top: scrollFor(y, scroller.clientHeight, s.layout.height), behavior: opt?.behavior ?? 'auto' });
    schedule();
  };

  const goToPage = (i: number, opt?: RevealOptions) => {
    const b = s.layout.boxes[Math.max(0, Math.min(s.layout.boxes.length - 1, i))];
    if (!b) return;
    scroller.scrollTo({ top: Math.max(0, b.top - s.gap), behavior: opt?.behavior ?? 'auto' });
    schedule();
  };

  const setZoom = (zoom: ViewerZoom, keepPage = true) => {
    // Keep the point at the top of the view where it was on its page.
    const page = s.pageIndex;
    const b = s.layout.boxes[page];
    const into = b ? (scroller.scrollTop - b.top) / b.height : 0;
    s.zoomMode = zoom;
    if (!relayout()) return;
    const nb = s.layout.boxes[page];
    if (keepPage && nb) scroller.scrollTop = nb.top + into * nb.height;
    repaintAll(s, 'pages');
    schedule();
  };

  if (options.caret && options.selectable !== false) {
    caret = createCaret(s, { setSelection, schedule });
    s.caretSync = caret.afterDocument;
  }
  const detach = attachInput(s, {
    setSelection,
    goToPage: (i) => goToPage(i),
    zoomBy: (f) => setZoom(s.zoom * f),
    caret,
  });

  const resize = typeof ResizeObserver === 'function'
    ? new ResizeObserver(() => {
        if (relayout()) repaintAll(s, 'pages');
        schedule();
      })
    : null;
  resize?.observe(scroller);
  scroller.addEventListener('scroll', schedule, { passive: true });

  layoutMarks();
  relayout();
  // The first pages are painted on the next frame, once the host has
  // had the chance to listen for `render`, `zoomchange` and `pagechange`.
  schedule();

  const viewer: PostextViewer = {
    element: root,
    get document() { return s.doc; },
    get markdown() { return s.markdown; },
    get zoom() { return s.zoom; },
    get pageIndex() { return s.pageIndex; },
    get selection() { return s.selection; },
    get caret() { return s.caret; },
    get annotations() { return s.annotations; },
    setDocument(document: VDTDocument, given?: SetDocumentOptions | string) {
      if (s.destroyed) return;
      applyDocument(s, document, documentOptions(s, document, given), schedule);
    },
    setMarkdown(markdown) {
      s.markdown = markdown;
      repaintAll(s, 'overlay');
    },
    setAnnotations(annotations: readonly Annotation[]) {
      s.annotations = [...annotations];
      layoutMarks();
      repaintAll(s, 'overlay');
    },
    setZoom: (z) => setZoom(z),
    goToPage,
    revealRange(range, opt) {
      const first = rangeRects(s.doc, range, geometry())[0];
      if (!first) return false;
      const at = pageToTrack(s.layout.boxes, s.zoom, s.inset, first.pageIndex, first.rect.x, first.rect.y);
      if (!at) return false;
      scrollToTrack(at.y, opt);
      return true;
    },
    revealAnnotation(id, opt) {
      for (const [i, shapes] of s.shapes) {
        const sh = shapes.find((x) => x.id === id);
        if (!sh) continue;
        const at = pageToTrack(s.layout.boxes, s.zoom, s.inset, i, sh.bounds.x, sh.bounds.y);
        if (!at) return false;
        scrollToTrack(at.y, opt);
        return true;
      }
      return false;
    },
    setSelection(range, opt) {
      if (!caret) return setSelection(range, true);
      if (range && range.end > range.start) {
        const back = opt?.direction === 'backward';
        caret.set({ anchor: back ? range.end : range.start, focus: back ? range.start : range.end, affinity: back ? 'downstream' : 'upstream' }, { final: true });
      } else {
        caret.set(s.caret ? { ...s.caret, anchor: s.caret.focus } : null, { final: true });
      }
    },
    setCaret(given, opt) {
      caret?.set(caret.read(given), { final: true, reveal: opt?.reveal !== false });
    },
    addLayer(layer: ViewerLayer) {
      s.layers = [...s.layers.filter((l) => l.id !== layer.id), layer];
      repaintAll(s, 'overlay');
      return () => viewer.removeLayer(layer.id);
    },
    removeLayer(id) {
      if (!s.layers.some((l) => l.id === id)) return;
      s.layers = s.layers.filter((l) => l.id !== id);
      repaintAll(s, 'overlay');
    },
    refreshLayers() {
      if (!s.window) return;
      for (let i = s.window[0]; i <= s.window[1]; i++) {
        mountOverlay(s, i);
        paintMarks(s, i);
      }
    },
    rangeRects: (range) => rangeRects(s.doc, range, geometry()),
    pageToClient(pageIndex, x, y) {
      const at = pageToTrack(s.layout.boxes, s.zoom, s.inset, pageIndex, x, y);
      if (!at) return null;
      const r = track.getBoundingClientRect();
      return { x: r.left + at.x, y: r.top + at.y };
    },
    clientToPage: (x, y) => clientToPage(s, x, y),
    pageElement: (i) => s.views[i]?.element ?? null,
    on(type, handler) {
      let set = handlers.get(type);
      if (!set) handlers.set(type, (set = new Set()));
      set.add(handler as (e: never) => void);
      return () => set.delete(handler as (e: never) => void);
    },
    destroy() {
      if (s.destroyed) return;
      s.destroyed = true;
      if (s.frame) cancelAnimationFrame(s.frame);
      detach();
      caret?.destroy();
      resize?.disconnect();
      scroller.removeEventListener('scroll', schedule);
      s.window = s.views.length ? [0, s.views.length - 1] : null;
      s.views.forEach(releasePage);
      handlers.clear();
      root.remove();
    },
  };
  return viewer;
}
