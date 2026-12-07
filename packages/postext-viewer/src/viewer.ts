/**
 * `createViewer` (#1764): a document's pages in a scrolling column,
 * painted with `renderPageToCanvas`, with the selection as Markdown
 * ranges, annotation marks from `postext/annotate`, and host layers.
 * The viewer keeps no records of its own: the host owns the annotations
 * and decides what a selection or a press means.
 */
import { caretRect, rangeRects, type VDTDocument } from 'postext';
import type { Annotation } from 'postext/annotate';
import type { ViewerState } from './state.js';
import type { PostextViewer, RevealOptions, SetDocumentOptions, ViewerEvents, ViewerLayer, ViewerLiveOptions, ViewerOptions, ViewerScrollPosition, ViewerZoom, ViewerZoomSource } from './types.js';
import { addStyles } from './styles.js';
import { labelsOf } from './labels.js';
import { pageMostInView, pageToTrack, positionAt, revealAlong, scrollFor, scrollOfPosition } from './layout.js';
import { caretBox } from './caretKeys.js';
import { refinePages } from './moves.js';
import { layoutPages, mountMarkStops, mountOverlay, namePages, paintMarks, paintPage, releasePage, repaintAll, syncPages } from './pages.js';
import { applyDocument, documentOptions, insetOf, rectsOf, shapesOf } from './relayout.js';
import { changedOptions, effectsOf } from './live.js';
import { attachInput, clientToPage } from './input.js';
import { createCaret, type CaretControl } from './caret.js';
import { readCaret, readSelection } from './selection.js';
import { createSelection } from './select.js';
import { createEditing, type EditControl } from './edit/control.js';

export function createViewer(container: HTMLElement, options: ViewerOptions): PostextViewer {
  const own = container.ownerDocument;
  if (options.injectStyles !== false) addStyles(own, options.nonce);
  const root = own.createElement('div');
  root.className = 'postext-viewer';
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
    places: null,
    views: [],
    window: null,
    pageIndex: 0,
    selection: null,
    selectionRects: new Map(),
    composingRects: new Map(),
    input: null,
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
    scrollSet: false,
    selectionColor: null,
    destroyed: false,
    previous: null,
    spent: [],
    sources: null,
    spare: [],
    refineSoon: () => refineSoon(),
    emit(type, event) {
      for (const h of handlers.get(type) ?? []) (h as (e: typeof event) => void)(event);
    },
  };
  /** The root as the options ask: a named region or a plain element, a
   *  Tab stop or one only a press focuses. */
  const nameRoot = () => {
    const landmark = s.options.landmark !== false;
    if (landmark) {
      root.setAttribute('role', 'region');
      root.setAttribute('aria-label', s.labels.viewer);
    } else {
      root.removeAttribute('role');
      root.removeAttribute('aria-label');
    }
    const stop = s.options.focusable !== false;
    // Where the pages take text the stop is the surface that takes it.
    root.tabIndex = stop && !s.input ? 0 : -1;
    if (s.input) s.input.tabIndex = stop ? 0 : -1;
    // A browser makes a scroller without stops inside it a stop of its
    // own: out of the tab order goes for it too.
    if (stop) scroller.removeAttribute('tabindex');
    else scroller.tabIndex = -1;
  };
  nameRoot();
  // A press on the pages of a viewer that is no Tab stop lands on the
  // scroller: the focus, and the keys with it, are the root's.
  const onScrollerFocus = () => {
    if (s.input) s.input.focus({ preventScroll: true });
    else if (s.options.focusable === false) root.focus({ preventScroll: true });
  };
  scroller.addEventListener('focus', onScrollerFocus);

  const geometry = () => s.options.geometry ?? {};

  const sel = createSelection(s, () => schedule());
  s.caretSync = sel.afterDocument;
  let caret: CaretControl | null = null;
  let editing: EditControl | null = null;
  const relayout = (source: ViewerZoomSource = 'api') => {
    const changed = layoutPages(s, scroller.clientWidth, scroller.clientHeight, source);
    // The pages moved under the caret.
    sel.place();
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
      s.emit('zoomchange', { zoom: s.zoom, source: 'api' });
      s.emit('pagechange', { pageIndex: page });
    } else if (page !== s.pageIndex) {
      s.pageIndex = page;
      s.emit('pagechange', { pageIndex: page });
    }
  };
  function schedule(): void {
    if (!s.frame && !s.destroyed) s.frame = requestAnimationFrame(update);
  }

  // The areas a move copied a fraction of a pixel off (#1848), painted
  // once the frame that shows the move is done: a task queued from the
  // next frame runs after it is painted.
  let refining = 0;
  let refineTimer: ReturnType<typeof setTimeout> | undefined;
  function refineSoon(): void {
    if (refining || refineTimer !== undefined || s.destroyed) return;
    refining = requestAnimationFrame(() => {
      refining = 0;
      refineTimer = setTimeout(() => {
        refineTimer = undefined;
        if (!s.destroyed && refinePages(s, 8)) refineSoon();
      }, 0);
    });
  }

  const layoutMarks = () => {
    s.shapes = shapesOf(s);
  };

  /** Bring a box of the track into view as the options ask. Without
   *  `block` it stands a third of the way down, and nothing moves across. */
  const revealBox = (box: { left: number; right: number; top: number; bottom: number }, opt?: RevealOptions) => {
    const margin = Math.min(24, scroller.clientHeight / 4);
    const top = opt?.block
      ? revealAlong(opt.block, scroller.scrollTop, scroller.clientHeight, box.top, box.bottom, s.layout.height, margin)
      : scrollFor(box.top, scroller.clientHeight, s.layout.height);
    const left = opt?.inline
      ? revealAlong(opt.inline, scroller.scrollLeft, scroller.clientWidth, box.left, box.right, s.layout.width, margin)
      : scroller.scrollLeft;
    if (Math.abs(top - scroller.scrollTop) < 0.5 && Math.abs(left - scroller.scrollLeft) < 0.5) return;
    scroller.scrollTo({ top, left, behavior: opt?.behavior ?? 'auto' });
    schedule();
  };
  /** A rectangle of a page (sheet px) as a box of the track. */
  const boxOf = (pageIndex: number, r: { x: number; y: number; width: number; height: number }) => {
    const at = pageToTrack(s.layout.boxes, s.zoom, s.inset, pageIndex, r.x, r.y);
    return at ? { left: at.x, top: at.y, right: at.x + r.width * s.zoom, bottom: at.y + r.height * s.zoom } : null;
  };

  const goToPage = (i: number, opt?: RevealOptions) => {
    const b = s.layout.boxes[Math.max(0, Math.min(s.layout.boxes.length - 1, i))];
    if (!b) return;
    scroller.scrollTo({ top: Math.max(0, b.top - s.gap), behavior: opt?.behavior ?? 'auto' });
    schedule();
  };

  /** `about`: a point of the view (CSS px from its corner) that stays on
   *  the same point of its page; without it, the top of the view. */
  const setZoom = (zoom: ViewerZoom, source: ViewerZoomSource = 'api', about?: { x: number; y: number }) => {
    const at = { x: about?.x ?? 0, y: about?.y ?? 0 };
    const place = positionAt(s.layout.boxes, scroller.scrollTop + at.y);
    const b = place ? s.layout.boxes[place.pageIndex] : undefined;
    const across = b ? (scroller.scrollLeft + at.x - b.left) / b.width : 0;
    s.zoomMode = zoom;
    if (!relayout(source)) return;
    const nb = place ? s.layout.boxes[place.pageIndex] : undefined;
    if (place && nb) {
      scroller.scrollTop = nb.top + place.fraction * nb.height - at.y;
      if (about) scroller.scrollLeft = nb.left + across * nb.width - at.x;
    }
    repaintAll(s, 'pages');
    schedule();
  };

  /** The caret is drawn while the options ask for one, and the input
   *  surface is there while the pages take text. */
  const syncCaret = () => {
    const editable = !!s.options.editable && s.options.selectable !== false;
    if (editable && !editing) {
      editing = createEditing(s);
      sel.placed = editing.placed;
    } else if (!editable && editing) {
      sel.placed = null;
      editing.destroy();
      editing = null;
    }
    const wanted = (!!s.options.caret || editable) && s.options.selectable !== false;
    if (wanted && !caret) {
      caret = createCaret(s, sel, schedule);
      sel.place();
    } else if (!wanted && caret) {
      caret.destroy();
      caret = null;
    }
    nameRoot();
  };
  syncCaret();
  const detach = attachInput(s, {
    sel,
    goToPage: (i) => goToPage(i),
    zoomBy: (f, source, about) => setZoom(s.zoom * f, source, about),
    get caret() {
      return caret;
    },
    get edit() {
      return editing;
    },
  });

  const setOptions = (change: ViewerLiveOptions) => {
    if (s.destroyed) return;
    const keys = changedOptions(s.options, change);
    if (!keys.length) return;
    const fx = effectsOf(keys);
    // The place at the top of the view.
    const place = positionAt(s.layout.boxes, scroller.scrollTop);
    s.options = { ...s.options, ...Object.fromEntries(keys.map((k) => [k, change[k]])) };
    if (fx.caret) syncCaret();
    let pages = fx.pages;
    if (fx.layout) {
      s.gap = s.options.gap ?? 16;
      s.inset = insetOf(s.doc, s.options.trim);
      if (relayout()) pages = true;
      const top = place ? scrollOfPosition(s.layout.boxes, place) : null;
      if (top !== null) scroller.scrollTop = top;
    }
    // After the layout: a page's side is part of how it is dressed.
    if (fx.labels) {
      s.labels = labelsOf(s.options.labels);
      nameRoot();
      namePages(s);
    }
    if (fx.marks) layoutMarks();
    if (fx.selection) {
      s.selectionRects = rectsOf(s, s.selection);
      sel.place();
    }
    if (s.window && (fx.marks || fx.labels)) for (let i = s.window[0]; i <= s.window[1]; i++) mountMarkStops(s, i);
    if (pages) repaintAll(s, 'pages');
    else if (fx.marks || fx.selection) repaintAll(s, 'marks');
    schedule();
  };

  const resize = typeof ResizeObserver === 'function'
    ? new ResizeObserver(() => {
        // Under a fitted zoom the pages change size: the place at the top
        // of the view stays there.
        const place = positionAt(s.layout.boxes, scroller.scrollTop);
        if (relayout('resize')) {
          const top = place ? scrollOfPosition(s.layout.boxes, place) : null;
          if (top !== null) scroller.scrollTop = top;
          repaintAll(s, 'pages');
        }
        schedule();
      })
    : null;
  resize?.observe(scroller);
  const position = (): ViewerScrollPosition => positionAt(s.layout.boxes, scroller.scrollTop) ?? { pageIndex: 0, fraction: 0 };
  const onScroll = () => {
    schedule();
    const set = s.scrollSet;
    s.scrollSet = false;
    s.emit('scroll', { scrollTop: scroller.scrollTop, scrollLeft: scroller.scrollLeft, position: position(), set });
  };
  scroller.addEventListener('scroll', onScroll, { passive: true });

  layoutMarks();
  relayout();
  namePages(s);
  // The first pages are painted on the next frame, once the host has
  // had the chance to listen for `render`, `zoomchange` and `pagechange`.
  schedule();

  const viewer: PostextViewer = {
    element: root,
    get document() { return s.doc; },
    get markdown() { return s.markdown; },
    get zoom() { return s.zoom; },
    get pageIndex() { return s.pageIndex; },
    get spread() { return s.options.spread ?? 'none'; },
    get selection() { return s.selection; },
    get caret() { return s.caret; },
    get editable() { return editing !== null; },
    setPendingSelection(selection) {
      editing?.setPending(selection ? readSelection(selection, null) : null);
    },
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
      const box = first ? boxOf(first.pageIndex, first.rect) : null;
      if (!box) return false;
      revealBox(box, opt);
      return true;
    },
    revealAnnotation(id, opt) {
      for (const [i, shapes] of s.shapes) {
        const sh = shapes.find((x) => x.id === id);
        if (!sh) continue;
        const box = boxOf(i, sh.bounds);
        if (!box) return false;
        revealBox(box, opt);
        return true;
      }
      return false;
    },
    revealOffset(offset, opt) {
      const line = caretRect(s.doc, offset, { ...geometry(), ...(opt?.affinity ? { affinity: opt.affinity } : {}) });
      const box = line ? caretBox(s.layout.boxes, s.zoom, s.inset, line) : null;
      if (!box) return false;
      revealBox(box, opt);
      return true;
    },
    scrollElement: scroller,
    get scrollPosition() { return position(); },
    set scrollPosition(to: ViewerScrollPosition) {
      const wanted = scrollOfPosition(s.layout.boxes, to);
      if (wanted === null || s.destroyed) return;
      const top = Math.max(0, Math.min(Math.max(0, s.layout.height - scroller.clientHeight), wanted));
      // Less than a device pixel away: the view is there.
      if (Math.abs(top - scroller.scrollTop) < 1) return;
      const before = scroller.scrollTop;
      scroller.scrollTop = top;
      if (scroller.scrollTop !== before) s.scrollSet = true;
      schedule();
    },
    setSelection(range, opt) {
      sel.set(readSelection(range, s.caret, opt?.direction === 'backward'), { source: 'api', final: true, ...(opt?.silent ? { silent: true } : {}), ...(opt?.reveal !== undefined ? { reveal: opt.reveal } : {}) });
    },
    setCaret(given, opt) {
      sel.set(readCaret(given), { source: 'api', final: true, reveal: opt?.reveal !== false, ...(opt?.silent ? { silent: true } : {}) });
    },
    setOptions,
    repaint(pageIndex) {
      if (s.destroyed || !s.window) return;
      if (pageIndex === undefined) {
        if (repaintAll(s, 'pages')) schedule();
        return;
      }
      const v = s.views[pageIndex];
      if (!v || pageIndex < s.window[0] || pageIndex > s.window[1]) return;
      v.paintedAt = 0;
      paintPage(s, pageIndex);
    },
    addLayer(layer: ViewerLayer) {
      s.layers = [...s.layers.filter((l) => l.id !== layer.id), layer];
      repaintAll(s, 'overlay', 'layers');
      return () => viewer.removeLayer(layer.id);
    },
    removeLayer(id) {
      if (!s.layers.some((l) => l.id === id)) return;
      s.layers = s.layers.filter((l) => l.id !== id);
      repaintAll(s, 'overlay', 'layers');
    },
    refreshLayers() {
      if (!s.window) return;
      for (let i = s.window[0]; i <= s.window[1]; i++) {
        mountOverlay(s, i, 'refresh');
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
      if (refining) cancelAnimationFrame(refining);
      if (refineTimer !== undefined) clearTimeout(refineTimer);
      for (const c of s.spare) c.width = c.height = 0;
      s.spare = [];
      detach();
      editing?.destroy();
      caret?.destroy();
      resize?.disconnect();
      scroller.removeEventListener('scroll', onScroll);
      scroller.removeEventListener('focus', onScrollerFocus);
      s.window = s.views.length ? [0, s.views.length - 1] : null;
      s.views.forEach(releasePage);
      handlers.clear();
      root.remove();
    },
  };
  return viewer;
}
