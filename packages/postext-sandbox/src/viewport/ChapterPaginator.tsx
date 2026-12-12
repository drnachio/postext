'use client';

import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { useBookPlan, useSandboxDispatch, useSandboxSelector } from '../context/SandboxContext.js';
import { composeBookMemo } from '../book/compose.js';
import { chapterLayoutFromDoc } from '../book/pagination.js';
import { layoutCacheKey } from '../book/layoutKeys.js';
import { withHyphenationLocale } from '../controls/language/hyphenation.js';
import { withConditionsOutput } from '../book/conditionsOutput.js';
import { useDebouncedValue } from '../hooks/useDebouncedValue.js';
import { useLayoutWorker } from '../worker/useLayoutWorker.js';
import { fontsPending, onFontsPending, onLateFonts } from '../worker/LayoutService.js';
import { planContent } from '../book/jumps.js';
import { followsLanding, type PaginatorTrigger } from './paginatorPace.js';

/** Pause before a chapter is laid out in the background after something
 *  the reader did (ms). The paginator's own chain of chapters takes none. */
const PAGINATION_DEBOUNCE_MS = 300;
/** Pause after the reader settles on a chapter before the chapters around
 *  it are laid out into the worker's cache (ms). */
const PREFETCH_DEBOUNCE_MS = 800;
/** Chapters warmed after / before the active one. The worker keeps eight
 *  documents; the active chapter and its edits take some of them. */
const PREFETCH_AHEAD = 2;
const PREFETCH_BEHIND = 1;
/** The longest the background work waits for the tab to go idle first (ms). */
const PAGINATION_START_TIMEOUT_MS = 2500;

/** Renderless. The previews lay out only the active chapter, whose first
 *  page number depends on the page counts of the chapters before it (and
 *  the chapter list shows every chapter's page range). Those counts come
 *  from the layout that last showed each chapter — or, for a chapter never
 *  visited (or edited since), from a background layout done here, one
 *  chapter at a time in book order, on a worker of its own. Once every
 *  chapter is paginated, a chapter printing the contents with rows that
 *  went stale (a page count before it changed) is laid out again, once:
 *  its pages hold meanwhile, so nothing after it moves. */
export function ChapterPaginator() {
  const dispatch = useSandboxDispatch();
  const plan = useBookPlan();
  const chapters = useSandboxSelector((s) => s.chapters);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  const activeViewport = useSandboxSelector((s) => s.activeViewport);
  const canvasScope = useSandboxSelector((s) => s.canvasScope);
  const config = useSandboxSelector((s) => s.config);
  const resources = useSandboxSelector((s) => s.resources);
  const locale = useSandboxSelector((s) => s.locale);
  const storeReady = useSandboxSelector((s) => s.storeReady);
  const layoutWorker = useLayoutWorker('background');

  // Background work waits for the first paint: the store is ready before
  // the preview has laid out anything, and the chapters after the active
  // one can start once the tab has drawn (or after a short grace period).
  const [settled, setSettled] = useState(false);
  useEffect(() => {
    if (!storeReady || settled) return;
    const w = window as Window & { requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number; cancelIdleCallback?: (id: number) => void };
    if (w.requestIdleCallback && w.cancelIdleCallback) {
      const handle = w.requestIdleCallback(() => setSettled(true), { timeout: PAGINATION_START_TIMEOUT_MS });
      return () => w.cancelIdleCallback!(handle);
    }
    const timer = setTimeout(() => setSettled(true), PAGINATION_START_TIMEOUT_MS);
    return () => clearTimeout(timer);
  }, [storeReady, settled]);

  // The active chapter is left to the canvas (or the folio, which lays out
  // the same pages) when that is the tab shown:
  // it lays the chapter out at print geometry and records the layout on
  // every rebuild — and every chapter, when it shows the whole book. The
  // HTML tab lays out for the screen, and the PDF and EPUB tabs only on
  // request (their own print chain), so under those the active chapter is
  // handled here.
  const pending = plan.pendingChapterId ? plan.byId[plan.pendingChapterId] : undefined;

  // Whether the whole book is paginated, on the root element: the script
  // that ships a showcase bundle's pagination (scripts/presets/layouts.mjs)
  // waits for `done` before it reads the stored records.
  const paginationState = !storeReady ? 'loading' : plan.pendingChapterId ? 'pending' : 'done';
  useEffect(() => {
    document.documentElement.dataset.postextPagination = paginationState;
  }, [paginationState]);

  // Faces that reached the layout worker after builds that went without
  // them (#757): the records of the chapters laid out meanwhile are
  // dropped, so every one is laid out again (here or by the preview that
  // shows it) and the contents, the index and the page references take
  // their pages from the chapters as they are.
  useEffect(() => onLateFonts(() => dispatch({ type: 'DROP_CHAPTER_LAYOUTS_WITHOUT_FACES' })), [dispatch]);

  // Whether the book's fonts are settled, on the root element beside the
  // pagination: `pending` while a build waits for font files, a family
  // the network left short of files is due another try, or the views were
  // just told to lay out again for late faces. A script that reads the
  // documents or the records waits for `ready`.
  const fontsState = useSyncExternalStore(onFontsPending, () => (fontsPending() ? 'pending' : 'ready'), () => 'ready');
  useEffect(() => {
    document.documentElement.dataset.postextFonts = fontsState;
  }, [fontsState]);

  const printPreview = activeViewport === 'canvas' || activeViewport === 'folio';
  const wholeBookOnCanvas = printPreview && canvasScope === 'book';
  const leftToPreview = wholeBookOnCanvas || (printPreview && pending?.chapterId === activeChapterId);
  const pendingId = storeReady && settled && pending && pending.paginated && !leftToPreview ? pending.chapterId : null;
  const pendingKey = pendingId ? `${pendingId}|${plan.byId[pendingId]!.continuationKey}|${plan.byId[pendingId]!.outlineKey}` : null;
  const chapterMarkdown = pendingId ? chapters.find((c) => c.id === pendingId)?.markdown : undefined;
  // What a background build is keyed on — the chapter, what it inherits
  // and its text — as one value, debounced as one: a chapter landing moves
  // the pending one on, and both its key and its text change at once. A
  // trigger per field would fire the effect twice (the old key with the
  // new text first), building the chapter that just landed once more.
  const trigger = useMemo<PaginatorTrigger | null>(
    () => (pendingKey && chapterMarkdown !== undefined ? { key: pendingKey, markdown: chapterMarkdown } : null),
    [pendingKey, chapterMarkdown],
  );
  // The pause is for the reader. When the trigger changes because the
  // build started here just recorded its chapter, the next one starts at
  // once (#1617).
  const landedKey = useRef<string | null>(null);
  const debounced = useDebouncedValue(trigger, PAGINATION_DEBOUNCE_MS, (from, to) => {
    const landed = landedKey.current;
    landedKey.current = null;
    return followsLanding(landed, from, to);
  });

  // The latest inputs, read when a build starts so typing in the active
  // chapter (which re-plans the book) does not restart a build in flight.
  const latest = useRef({ plan, chapters, config, resources, locale });
  latest.current = { plan, chapters, config, resources, locale };

  useEffect(() => {
    if (!debounced) return;
    const id = debounced.key.slice(0, debounced.key.indexOf('|'));
    const { plan: currentPlan, chapters: currentChapters, config: currentConfig, resources: currentResources, locale: currentLocale } = latest.current;
    const chapterPlan = currentPlan.byId[id];
    const target = currentChapters.find((c) => c.id === id);
    if (!chapterPlan || !chapterPlan.paginated || !target) return;
    let cancelled = false;
    const book = composeBookMemo(currentChapters, id);
    const effectiveConfig = withConditionsOutput(withHyphenationLocale(currentConfig, currentLocale), 'canvas');
    layoutWorker.build(
      { markdown: book.markdown, metadata: book.metadata, resources: currentResources, continuation: chapterPlan.continuation, ...planContent(chapterPlan) },
      effectiveConfig,
      {
        cacheKey: layoutCacheKey({
          markdown: book.markdown,
          metadata: book.metadata,
          config: effectiveConfig,
          resources: currentResources,
          continuation: chapterPlan.continuation,
          continuationKey: chapterPlan.continuationKey,
          outlineKey: chapterPlan.outlineKey,
        }),
      },
    )
      .then((doc) => {
        if (cancelled) return;
        const layout = chapterLayoutFromDoc(doc, chapterPlan, { markdown: target.markdown, config: currentConfig, resources: currentResources });
        if (!layout) return;
        landedKey.current = debounced.key;
        dispatch({ type: 'SET_CHAPTER_LAYOUT', payload: layout });
      })
      .catch((err: unknown) => {
        if ((err as { name?: string } | null)?.name === 'AbortError') return;
        console.error('[ChapterPaginator] Layout error:', err);
      });
    return () => {
      cancelled = true;
    };
  }, [debounced, config, resources, locale, layoutWorker, dispatch]);

  // Once every chapter is paginated, the chapters the reader is likely to
  // open next are laid out into the worker's document cache — a fresh
  // worker (a reload) holds none, however current the records are — so
  // the first click on a neighbour is answered from the cache.
  const warmedRef = useRef(new Set<string>());
  useEffect(() => {
    // A whole-book canvas holds every chapter's document already.
    if (!storeReady || !settled || plan.pendingChapterId !== null || wholeBookOnCanvas) return;
    const at = chapters.findIndex((c) => c.id === activeChapterId);
    if (at < 0) return;
    const timer = setTimeout(() => {
      const indices: number[] = [];
      for (let i = 1; i <= PREFETCH_AHEAD; i++) indices.push(at + i);
      for (let i = 1; i <= PREFETCH_BEHIND; i++) indices.push(at - i);
      const effectiveConfig = withConditionsOutput(withHyphenationLocale(config, locale), 'canvas');
      for (const index of indices) {
        const chapter = chapters[index];
        const chapterPlan = chapter ? plan.byId[chapter.id] : undefined;
        if (!chapter || !chapterPlan || !chapterPlan.paginated) continue;
        const book = composeBookMemo(chapters, chapter.id);
        const key = layoutCacheKey({
          markdown: book.markdown,
          metadata: book.metadata,
          config: effectiveConfig,
          resources,
          continuation: chapterPlan.continuation,
          continuationKey: chapterPlan.continuationKey,
          outlineKey: chapterPlan.outlineKey,
        });
        if (warmedRef.current.has(key)) continue;
        warmedRef.current.add(key);
        layoutWorker
          .warm(
            { markdown: book.markdown, metadata: book.metadata, resources, continuation: chapterPlan.continuation, ...planContent(chapterPlan) },
            effectiveConfig,
            key,
          )
          .catch(() => { warmedRef.current.delete(key); });
      }
    }, PREFETCH_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [storeReady, settled, plan, chapters, activeChapterId, config, resources, locale, layoutWorker, wholeBookOnCanvas]);

  return null;
}
