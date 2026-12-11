import { type VDTDocument } from 'postext';
import { type FolioAppearance, createFolio, type FolioPageSize } from './viewer.js';
import { autoKey } from './videos.js';
import { pagePaperOf, trimmedSize, appearanceOf, firstPageIsRecto, paperOf, signature, carriedPaintings } from './postext/book.js';
import { cancelIdle, RESIZE_SETTLE_MS } from './postext/constants.js';
import type { FolioDocumentOptions, FolioDocumentViewer } from './postext/types.js';
import { createDocumentPainting } from './postext/painting.js';
import { createDocumentVideos } from './postext/pageVideos.js';
import { followFolioPageLink, resolveFolioPageLink } from './postext/pageLinks.js';
import { createDocumentSharp } from './postext/sharp.js';
import type { FolioDocumentState, FolioDocumentLate } from './postext/state.js';
import { cachedThrough, isCut } from './postext/through.js';
import type { FaceFinish } from './pageFlip/finish.js';
import type { PageSource } from './pageFlip.js';
import { DEFAULT_LABELS } from './viewer/constants.js';
import { boardedAppearance, boardedLabels, boardedViewer, boardMap, boardsOf, withBoards, type CoverBoards } from './postext/boards.js';

export type { FolioDocumentOptions, FolioDocumentViewer } from './postext/types.js';
export { firstPageIsRecto, trimmedSize, appearanceOf, carriedPaintings } from './postext/book.js';
export { sweepFor } from './postext/sweep.js';
export type { SweepRun } from './postext/sweep.js';

/**
 * A postext document as a book: `createFolio` over its pages, painted with
 * `renderPageToCanvas` at exactly the device pixels of a page slot, so the
 * WebGL book shows every page texel for pixel, as sharp as a page on the
 * canvas preview. Pages are painted only when needed: the open spread
 * first, then the spreads around it when the browser is idle; pages that
 * fall out of that window are freed, so a long book costs a few pages of
 * memory. A resize paints them again at the new size.
 *
 * The fonts and the resource images the document uses must be loaded
 * (`document.fonts`, `registerResourceImage`) before the pages are painted,
 * as for `renderPage`.
 */
export function createFolioFromDocument(container: HTMLElement, doc: VDTDocument, options: FolioDocumentOptions = {}): FolioDocumentViewer {
  const ds = {} as FolioDocumentState;
  const dlate = {} as FolioDocumentLate;
  const reach = options.window ?? 3;
  ds.current = doc;
  ds.canvases = [];
  ds.masks = new WeakMap();
  /** A decorated page's canvas: its painting with the decorations over
   *  it, kept (and drawn again in place) once a page has been decorated. */
  ds.decorated = [];
  /** Page → the slot width (device px) it was painted for. */
  ds.painted = new Map<number, number>();
  ds.focus = [options.at ?? 0];
  ds.idle = 0;
  /** The pages on show when the book last came to rest. */
  ds.settled = [];
  /** The pages a turn in progress sweeps past, in the order their leaves
   *  lift (from the spread at rest towards the target). */
  ds.sweep = [];
  ds.sweepFrame = 0;
  /** The run of turns since the book last came to rest. */
  ds.run = null;
  /** Leaves are in the air (sent to a spread that has not landed yet). */
  ds.turning = false;
  let resizeTimer = 0;
  ds.ready = false;
  let hostAppearance: FolioAppearance | undefined = options.appearance;
  // The printed cover's boards round the pages (#1685), and the map that
  // keeps the host in the document's own page indexes.
  let boards: CoverBoards = boardsOf(doc, hostAppearance);
  const map = boardMap(() => boards, () => ds.current.pages.length);
  const labelsFor = (labels: FolioDocumentOptions["labels"]) => boardedLabels(labels, DEFAULT_LABELS.count, map, () => ds.current.pages.length);
  const shownAppearance = () => boardedAppearance(appearanceOf(ds.current, hostAppearance), boards);

  const slotWidth = () => viewer.pageSize.deviceWidth;

  /** A painted page's special inks (#1568) and die-cut (#1569): its
   *  painting is transparent where it is cut, and its holes show the
   *  pages beneath at half its size. */
  const finishOf = (i: number, canvas: HTMLCanvasElement): FaceFinish | undefined => {
    const mask = ds.masks.get(canvas);
    const cut = isCut(ds.current, i);
    if (!mask && !cut) return undefined;
    const through = cut ? cachedThrough(ds.current, i, canvas.width / 2, (j) => ds.canvases[j]) : undefined;
    return { ...(mask ? { mask } : {}), ...(cut ? { cut } : {}), ...(through ? { through } : {}) };
  };

  const sources = () =>
    ds.current.pages.map((_, i) => {
      const canvas = ds.canvases[i];
      const paper = pagePaperOf(ds.current.pages[i]);
      if (ds.painted.has(i) && canvas) {
        const finish = finishOf(i, canvas);
        return { src: ds.decorated[i] ?? canvas, alt: options.alt?.(i) ?? `Page ${i + 1}`, ...(paper ? { paper } : {}), ...(finish ? { finish } : {}) };
      }
      return paper ? { src: "" as const, paper } : "";
    });

  const {
    wanted, paint, free, decorate, refresh, startSweep, around
  } = createDocumentPainting({
    options, reach, slotWidth, sources, ds, dlate
  });

  const {
    autoplayed, autoStarted, spotsOf, urlOf, spotAt, stopPlayer, stopVideos, startVideo,
    toggleVideoAt, togglePlaying, scheduleAutoplay, followVideos
  } = createDocumentVideos({
    options, ds, dlate
  });

  const {
    sharp, sharpDirty, redecorateSharp, paintSharp, releaseSharp
  } = createDocumentSharp({
    options, free, ds, dlate
  });

  /** What a board page shows: the cover's face outside, blank inside. */
  const boardFace = (index: number): PageSource => {
    if (boards.front && index === 0) return boards.front;
    if (boards.back && index === boards.lead + ds.current.pages.length + boards.trail - 1) return boards.back;
    return "";
  };
  /** Where `setPages` puts the book: on the board it lay closed on, when
   *  the page asked for is the one under it (a relayout, another painting
   *  of the cover, the host restoring its page); else that page. */
  const restAt = (closed: "front" | "back" | undefined, at: number, n: number): number =>
    closed === "front" && boards.lead && at === 0 ? -boards.lead
      : closed === "back" && boards.trail && at === n - 1 ? n + boards.trail - 1
      : at;
  /** The boards again after the host's appearance changed (a cover face
   *  painted, a binding changed): the book stays on the page it shows, and
   *  closes on its cover when it lay open at the first page as the front
   *  board came. */
  const rebind = () => {
    const was = boards;
    const shown = map.state(raw.state);
    const at = shown.pages[0] ?? 0;
    boards = boardsOf(ds.current, hostAppearance);
    raw.setAppearance(shownAppearance());
    if (was.front === boards.front && was.back === boards.back && was.lead === boards.lead && was.trail === boards.trail) return;
    // Closed on a board it keeps (another painting of the cover), the book
    // stays closed there; open at the first page as the front board comes,
    // it closes on it.
    const target = at === 0 && !was.lead && boards.lead ? -boards.lead : restAt(shown.cover?.closed, at, ds.current.pages.length);
    viewer.setPages(sources(), { at: target, firstPageRecto: firstPageIsRecto(ds.current) });
    ds.focus = viewer.state.pages;
    if (!ds.turning) ds.settled = viewer.state.pages;
    refresh(around(viewer.state));
    // The host learns of the boards (its buttons turn past the pages now).
    options.onChange?.(viewer.state);
  };
  const first = doc.pages[0];
  const detail = options.detail ?? { paint: paintSharp, release: releaseSharp };
  const raw = createFolio(container, {
    ...options,
    labels: labelsFor(options.labels),
    // A board shows its cover face; a page, the host's painting of it.
    detail: {
      ...detail,
      paint: (index: number, deviceWidth: number) => {
        const page = map.toDoc(index);
        return page !== undefined ? detail.paint(page, deviceWidth) : boardFace(index);
      },
    },
    pages: withBoards(doc.pages.map((p) => {
      const paper = pagePaperOf(p);
      return paper ? { src: "", paper } : "";
    }), boards),
    appearance: shownAppearance(),
    aspect: first ? ((s) => s.width / s.height)(trimmedSize(first, doc)) : undefined,
    firstPageRecto: boards.lead ? true : firstPageIsRecto(doc),
    binding: doc.binding === "right" ? "right" : "left",
    paper: options.paper ?? paperOf(doc),
    // At the first page with a front board, the book lies closed on it.
    ...(options.at !== undefined ? { at: options.at === 0 && boards.lead ? 0 : map.toView(options.at) } : {}),
    onTarget: (shown) => {
      const state = map.state(shown);
      ds.focus = state.pages;
      ds.turning = true;
      // The sweep first: the pages it keeps are not let go by the refresh.
      startSweep(state.pages);
      refresh(around(state));
      options.onTarget?.(state);
    },
    onPageClick: (shown) => {
      const point = map.point(shown);
      return !!point && (
        toggleVideoAt(point)
        || followFolioPageLink(ds.current, point, (i) => dlate.viewer?.goToPage(i))
        || !!options.onPageClick?.(point)
      );
    },
    isPageAction: (shown) => {
      const point = map.point(shown);
      return !!point && (
        !!spotAt(point)
        || resolveFolioPageLink(ds.current, point) !== null
        || !!options.isPageAction?.(point)
      );
    },
    onChange: (shown) => {
      const state = map.state(shown);
      // A video whose page has turned away stops; one set to play on its
      // own starts when its spread is shown (see `autoplayOn`).
      for (const p of [...ds.players]) if (!state.pages.includes(p.page)) stopPlayer(p);
      for (const key of [...autoStarted]) if (!state.pages.some((i) => key.startsWith(autoKey(i, "")))) autoStarted.delete(key);
      scheduleAutoplay();
      ds.focus = state.pages;
      ds.settled = state.pages;
      ds.turning = false;
      // At rest: the pages the turn carried past are let go.
      ds.sweep = [];
      ds.run = null;
      cancelAnimationFrame(ds.sweepFrame);
      refresh([]);
      options.onChange?.(state);
    },
    onLayout: (size: FolioPageSize) => {
      options.onLayout?.(size);
      if (!ds.ready) return;
      // Painted again once the box stops changing (a dragged divider).
      clearTimeout(resizeTimer);
      resizeTimer = window.setTimeout(() => refresh(around(viewer.state)), RESIZE_SETTLE_MS);
    },
  });
  const viewer = boardedViewer(raw, map, () => boards);
  Object.assign(dlate, { viewer });
  // The open spread, painted at the slot's size before the first frame.
  ds.ready = true;
  ds.focus = viewer.state.pages;
  ds.settled = viewer.state.pages;
  refresh(around(viewer.state));
  scheduleAutoplay();
  // Debugging (`__postextFolioPreserve`, as for the renderer): the videos.
  if ((globalThis as { __postextFolioPreserve?: boolean }).__postextFolioPreserve) {
    (globalThis as { __postextFolioVideos?: unknown }).__postextFolioVideos = {
      playing: () => ds.players,
      autoplayed,
      spots: (i: number) => spotsOf(i),
      state: () => viewer.state,
      turning: () => ds.turning,
    };
  }

  // Space plays or pauses the first video on the spread on show.
  viewer.element.addEventListener("keydown", (event) => {
    if (event.target !== viewer.element || (event.key !== " " && event.key !== "Enter") || options.videos === false) return;
    const on = viewer.state.pages;
    const shown = ds.players.filter((p) => on.includes(p.page));
    const p = shown.find((x) => !x.alongside) ?? shown[0];
    if (p) togglePlaying(p);
    else {
      const page = on.find((i) => spotsOf(i).some((s) => urlOf(s)));
      if (page === undefined) return;
      startVideo(page, spotsOf(page).find((s) => urlOf(s))!);
    }
    event.preventDefault();
  });

  return {
    element: viewer.element,
    goToPage: viewer.goToPage,
    goToSpread: viewer.goToSpread,
    next: viewer.next,
    prev: viewer.prev,
    setPages: viewer.setPages,
    refreshPage: viewer.refreshPage,
    setPageVideo: viewer.setPageVideo,
    setPageVideos: viewer.setPageVideos,
    toggleVideoAt,
    stopVideo: stopVideos,
    setLabels: (labels) => raw.setLabels(labelsFor(labels)),
    resetView: viewer.resetView,
    getView: viewer.getView,
    setInteraction: viewer.setInteraction,
    setMagnification: viewer.setMagnification,
    getMagnifier: viewer.getMagnifier,
    holdMagnifier: viewer.holdMagnifier,
    pageAt: viewer.pageAt,
    pointOnScreen: viewer.pointOnScreen,
    setAppearance(next: FolioAppearance) {
      hostAppearance = { ...hostAppearance, ...next };
      rebind();
    },
    get pageSize() {
      return viewer.pageSize;
    },
    get state() {
      return viewer.state;
    },
    setDocument(next: VDTDocument, opts: { at?: number; repaint?: boolean; appearance?: FolioAppearance } = {}) {
      if (opts.appearance) hostAppearance = { ...hostAppearance, ...opts.appearance };
      const at = Math.max(0, Math.min(next.pages.length - 1, opts.at ?? viewer.state.pages[0] ?? 0));
      const closed = viewer.state.cover?.closed;
      const before = ds.current;
      const oldCanvases = ds.canvases;
      const oldDecorated = ds.decorated;
      const oldPainted = ds.painted;
      ds.current = next;
      ds.canvases = [];
      ds.decorated = [];
      ds.painted = new Map();
      ds.focus = [at];
      // A page that reads the same keeps its painting (and its texture):
      // a relayout elsewhere in the book (the plan settling, an edit in
      // another chapter) leaves the open spread as it is.
      const keep = !opts.repaint && (next.config === before.config || signature(next.config) === signature(before.config));
      if (keep) {
        for (const [i, k] of carriedPaintings(before.pages, [...oldPainted.keys()], next.pages, wanted())) {
          const canvas = oldCanvases[k];
          if (!canvas) continue;
          ds.canvases[i] = canvas;
          ds.painted.set(i, oldPainted.get(k)!);
          oldCanvases[k] = null;
          // Its decorated canvas too (drawn again below, for the new
          // document's selection).
          ds.decorated[i] = oldDecorated[k] ?? null;
          oldDecorated[k] = null;
        }
      }
      // The open pages painted before the swap, so no frame shows them
      // blank; the old paintings no page took are let go.
      const width = slotWidth();
      for (let i = at - 2; i <= at + 3; i++) if (i >= 0 && i < next.pages.length && ds.painted.get(i) !== width) paint(i, width);
      for (const canvas of oldCanvases) if (canvas) canvas.width = canvas.height = 0;
      for (const canvas of oldDecorated) free(canvas);
      for (const i of ds.painted.keys()) decorate(i);
      boards = boardsOf(next, hostAppearance);
      raw.setAppearance(shownAppearance());
      viewer.setPages(sources(), {
        firstPageRecto: firstPageIsRecto(next),
        binding: next.binding === "right" ? "right" : "left",
        paper: options.paper ?? paperOf(next),
        at: restAt(closed, at, next.pages.length),
      });
      ds.focus = viewer.state.pages;
      // A relayout while leaves are in the air (the chapter the book was
      // sent to becoming the active one) keeps the pages they carry.
      if (!ds.turning) {
        ds.settled = viewer.state.pages;
        ds.sweep = [];
        ds.run = null;
      }
      refresh(around(viewer.state));
      followVideos();
      scheduleAutoplay();
    },
    redecorate(pages?: Iterable<number>) {
      const list = pages ? [...pages] : null;
      let swapped = false;
      for (const i of list ?? [...ds.painted.keys()]) {
        if (!ds.painted.has(i)) continue;
        const had = ds.decorated[i];
        if (decorate(i)) swapped = true;
        else if (had) viewer.refreshPage(had);
      }
      if (swapped) viewer.setPages(sources());
      // What the glass shows of them too (#543).
      for (const i of list ?? [...sharp.keys()]) if (sharp.has(i)) sharpDirty.add(i);
      if (sharpDirty.size && !ds.sharpFrame) ds.sharpFrame = requestAnimationFrame(redecorateSharp);
    },
    dispose() {
      clearTimeout(ds.autoTimer);
      stopVideos();
      cancelIdle(ds.idle);
      cancelAnimationFrame(ds.sweepFrame);
      clearTimeout(resizeTimer);
      viewer.dispose();
      releaseSharp();
      for (const canvas of ds.canvases) if (canvas) canvas.width = canvas.height = 0;
      for (const canvas of ds.decorated) free(canvas);
      ds.canvases = [];
      ds.decorated = [];
      ds.painted.clear();
    },
  };
}
