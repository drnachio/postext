'use client';

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type MutableRefObject } from 'react';
import type { PostextConfig, Resource, VDTDocument } from 'postext';
import { renderToEpub, type EpubLayout, type EpubWeightReport, type RenderToEpubOptions } from 'postext-epub';
import { createEpubWorker, EpubWorkerError, type EpubWorkerHandle } from 'postext-epub/worker';
import { useBookPlan, useSandboxSelector, useSandboxStateGetter } from '../../context/SandboxContext.js';
import { layOutBookPrint } from '../../book/printChain.js';
import { withConditionsOutput } from '../../book/conditionsOutput.js';
import type { Chapter } from '../../book/types.js';
import { ensureConfigFontsLoaded, onCustomFontsChanged } from '../../controls/fonts/fontLoader.js';
import { withHyphenationLocale } from '../../controls/language/hyphenation.js';
import { publishEpub } from '../../epub/native.js';
import { epubCoverOf } from '../../epub/cover.js';
import { printedFrontCover } from '../../cover/printedCover.js';
import { collectEpubFonts } from '../../epub/inputs.js';
import { epubFileName, type EpubBookIdentity } from '../../epub/metadata.js';
import { epubNotices, epubWriterOptions, type EpubNotice } from '../../epub/write.js';
import { downloadBytes } from '../../storage/persistence.js';
import { dockedToolbarReserve } from '../../epub/viewer.js';
import { useCompactLayout } from '../../hooks/useCompactLayout.js';
import { useLargeTargets } from '../../ui/largeTargets.js';
import { useLayoutWorker } from '../../worker/useLayoutWorker.js';
import { onLateFonts } from '../../worker/LayoutService.js';
import { perfSpan } from '../../perf/marks.js';
import { announce } from '../../ui/announcer.js';
import { EpubPreview, progressFraction, type EpubGenerationProgress } from './EpubPreview.js';
import type { EpubReaderHandle, EpubReaderPosition } from './EpubReader.js';
import { EpubToolbar } from './EpubToolbar.js';
import { useFloatingToolbarShell } from '../useFloatingToolbarShell.js';
import { useViewerControls } from '../viewerControls.js';
import { AUTO_GENERATE_INITIAL, autoGenerateStep } from '../autoGenerate.js';

export type { EpubNotice } from '../../epub/write.js';

/** The generated file and what it was made from. */
interface Generated {
  bytes: Uint8Array;
  layout: EpubLayout;
  title: string;
}

/** The EPUB 3 tab: the whole book written as an EPUB in the browser, in the
 *  rendition picked in the tab bar (a fixed layout or a reflowable book),
 *  shown by a small reader that opens the generated file itself, and
 *  downloaded as it is. Like the PDF tab it lays the book out chapter by
 *  chapter and regenerates on request; a change of rendition regenerates
 *  at once. */
export function EpubViewport() {
  const chapters = useSandboxSelector((s) => s.chapters);
  const plan = useBookPlan();
  const config = useSandboxSelector((s) => s.config);
  const resources = useSandboxSelector((s) => s.resources);
  const storeReady = useSandboxSelector((s) => s.storeReady);
  // Another book on its way (#2028): its file is written once it is in.
  const bookVersion = useSandboxSelector((s) => s.bookVersion);
  const bookLoading = useSandboxSelector((s) => s.bookLoading || s.booting);
  const locale = useSandboxSelector((s) => s.locale);
  const layout = useSandboxSelector((s) => s.epubLayout);
  const labels = useSandboxSelector((s) => s.labels);
  const getState = useSandboxStateGetter();
  const layoutWorker = useLayoutWorker('pdf');
  // A reference checkout uses its own EPUB worker. The package writes
  // the file on the same native worker as the pages.
  const epubWorkerRef = useRef<EpubWorkerHandle | null>(null);
  useEffect(() => () => {
    epubWorkerRef.current?.dispose();
    epubWorkerRef.current = null;
  }, []);

  const [generated, setGenerated] = useState<Generated | null>(null);
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<EpubGenerationProgress | null>(null);
  const [dirty, setDirty] = useState(false);
  const [notices, setNotices] = useState<EpubNotice[]>([]);
  const [report, setReport] = useState<EpubWeightReport | null>(null);
  const [position, setPosition] = useState<EpubReaderPosition | null>(null);
  const [fontScale, setFontScale] = useState(1);
  const readerRef = useRef<EpubReaderHandle | null>(null);
  const abortRef = useRef<AbortController | null>(null);
  const autoStateRef = useRef(AUTO_GENERATE_INITIAL);
  const failedRef = useRef(false);
  const renderedRef = useRef<{ chapters: readonly Chapter[]; config: PostextConfig; resources: Resource[] } | null>(null);

  // A book with conditions is built for the `epub` output (#1960).
  const effectiveConfig = useMemo((): PostextConfig => withConditionsOutput(withHyphenationLocale(config, locale), 'epub'), [config, locale]);

  // The end of a generation is said through the live region (WCAG 4.1.3).
  const wasGeneratingRef = useRef(false);
  useEffect(() => {
    if (generating) { wasGeneratingRef.current = true; return; }
    if (!wasGeneratingRef.current) return;
    wasGeneratingRef.current = false;
    if (error) announce(`${labels.epubError}: ${error}`);
    else if (generated) announce(labels.epubReady);
  }, [generating, error, generated, labels.epubError, labels.epubReady]);

  const regenerate = useCallback(async () => {
    abortRef.current?.abort();
    const controller = new AbortController();
    abortRef.current = controller;
    const { signal } = controller;
    const snapshot = { chapters, config: effectiveConfig, resources };
    const snapshotLayout = layout;
    setGenerating(true);
    setError(null);
    setProgress({ phase: 'layout', done: 0, total: plan.chapters.length });
    failedRef.current = false;
    const total = perfSpan('epub.total', { layout: snapshotLayout });
    const { note, notices: found } = epubNotices();
    try {
      await ensureConfigFontsLoaded(snapshot.config, snapshot.chapters.map((c) => c.markdown));
      signal.throwIfAborted();
      // The whole book, always: an EPUB is the book, not a chapter.
      const docs: VDTDocument[] = layoutWorker.publish ? [] : await layOutBookPrint({
        plan,
        chapters: snapshot.chapters,
        resources: snapshot.resources,
        config: snapshot.config,
        build: layoutWorker.build,
        onChapter: (index, count) => setProgress({ phase: 'layout', done: index, total: count }),
      });
      signal.throwIfAborted();
      if (!(layoutWorker.publish ? snapshot.chapters : docs).length) throw new Error('No chapters to write');

      setProgress({ phase: 'inputs', done: 0, total: 1 });
      const state = getState();
      const project = state.activeProjectId ? state.projects.find((p) => p.id === state.activeProjectId) : undefined;
      const preset = project ? undefined : state.presetSummaries.find((p) => p.id === state.activePresetId);
      const identity: EpubBookIdentity | null = project
        ? { kind: 'project', id: project.id, name: project.name }
        : preset
          ? { kind: 'preset', id: preset.id, locale: state.presetApplied?.locale ?? state.locale, name: preset.name }
          : null;
      const { options: written, metadata, registered, provideCover } = await epubWriterOptions({
        docs: layoutWorker.publish ? undefined : docs,
        chapters: snapshot.chapters,
        config: snapshot.config,
        layout: snapshotLayout,
        identity,
        locale,
        // The front of the print cover first, as the command line's EPUB
        // (#1669); else the book's picture, else its first page painted.
        cover: async (title, pages, first) => (await printedFrontCover(
          { ...snapshot, coverMarkdown: state.coverMarkdown, bookPages: {}, pages },
          title,
          { build: (content, cfg) => layoutWorker.build(content, cfg), fonts: async (cfg, md, doc) => { if (!doc) await ensureConfigFontsLoaded(cfg, md); } },
        )) ?? epubCoverOf(first, snapshot, title, { projectThumbnail: project?.thumbnail, presetThumbnailUrl: preset?.thumbnailUrl }),
        note,
      });
      const { fonts, cover } = written;
      signal.throwIfAborted();

      let weight: EpubWeightReport | null = null;
      const options: RenderToEpubOptions = {
        ...written,
        onReport: (r) => { weight = r; },
        onProgress: (p) => setProgress({ phase: p.phase, done: p.done, total: p.total }),
        signal,
      };
      const write = perfSpan('epub.write', { layout: snapshotLayout });
      let bytes: Uint8Array | null = null;
      if (layoutWorker.publish) {
        bytes = (await publishEpub({
          publish: layoutWorker.publish, ...snapshot, start: plan.chapters[0]?.continuation, options, registered, provideCover,
        })).bytes;
      } else if (typeof Worker !== 'undefined') {
        try {
          epubWorkerRef.current ??= createEpubWorker();
          // The worker takes the buffers: the cover's copy keeps ours for
          // the fallback below.
          bytes = await epubWorkerRef.current.render(docs, { ...options, ...(cover ? { cover: { ...cover, bytes: cover.bytes.slice() } } : {}) });
        } catch (err) {
          if (!(err instanceof EpubWorkerError)) throw err;
          console.warn('[EpubViewport] EPUB worker unavailable, writing on the main thread:', err.message);
          epubWorkerRef.current?.dispose();
          epubWorkerRef.current = null;
        }
      }
      if (!bytes) {
        // The font buffers went to the worker if it was tried: fetch them again.
        const again = typeof Worker !== 'undefined' ? (await collectEpubFonts(snapshot.config, docs, snapshot.chapters.map((c) => c.markdown))).fonts : fonts;
        bytes = await renderToEpub(docs, { ...options, fonts: again });
      }
      write.end({ kb: Math.round(bytes.byteLength / 1024) });
      signal.throwIfAborted();
      total.end({ kb: Math.round(bytes.byteLength / 1024), chapters: snapshot.chapters.length });
      setGenerated({ bytes, layout: snapshotLayout, title: metadata.title });
      setNotices(found);
      setReport(weight);
      renderedRef.current = snapshot;
      setDirty(false);
    } catch (err) {
      if (signal.aborted) return;
      total.end({ error: true });
      console.error('[EpubViewport] Generation error:', err);
      setError(err instanceof Error ? err.message : String(err));
      setGenerated(null);
      setNotices([]);
      setReport(null);
      failedRef.current = true;
    } finally {
      if (abortRef.current === controller) {
        abortRef.current = null;
        setGenerating(false);
        setProgress(null);
      }
    }
  }, [chapters, effectiveConfig, resources, layout, plan, layoutWorker, getState, locale]);

  // Leaving the tab stops a generation under way. A first generation
  // stopped that way is run again if the tab comes back (React's strict
  // mode mounts it twice).
  useEffect(() => () => {
    if (!abortRef.current) return;
    abortRef.current.abort();
    if (renderedRef.current === null) {
      autoStateRef.current = AUTO_GENERATE_INITIAL;
    }
  }, []);

  // A change of rendition is a request for the other file: regenerate now,
  // the file on screen taken down first.
  const generatedLayoutRef = useRef(layout);
  useEffect(() => {
    // Mid book switch, the new book's file is written once it is in.
    if (bookLoading || autoStateRef.current.generatedVersion !== bookVersion || generatedLayoutRef.current === layout) return;
    generatedLayoutRef.current = layout;
    setGenerated(null);
    setPosition(null);
    void regenerate();
  }, [layout, bookLoading, bookVersion, regenerate]);

  // Dirty = the book, the settings or the resources changed since the
  // last file was written.
  useEffect(() => {
    const rendered = renderedRef.current;
    if (autoStateRef.current.generatedVersion === null || !rendered) return;
    if (rendered.chapters !== chapters || rendered.config !== effectiveConfig || rendered.resources !== resources) setDirty(true);
  }, [chapters, effectiveConfig, resources]);

  // Custom families landing after a generation (see the PDF tab).
  const regenerateRef = useRef(regenerate);
  regenerateRef.current = regenerate;
  useEffect(() => {
    const stale = () => {
      if (renderedRef.current !== null) setDirty(true);
      else if (failedRef.current) void regenerateRef.current();
    };
    const offCustom = onCustomFontsChanged(stale);
    // And the faces the layout worker got after a build that could not
    // wait for their files (#757).
    const offLate = onLateFonts(stale);
    return () => {
      offLate();
      offCustom();
    };
  }, []);

  // The first file once the store has hydrated (resources come from
  // IndexedDB after mount), and another book's once it has been opened
  // (#2028): the tab may have mounted on the book being left (a
  // `#recipe=…&view=epub` link opens the tab before the switch starts), so
  // that file is taken down and a generation still running is stopped.
  useEffect(() => {
    const { step, next } = autoGenerateStep(autoStateRef.current, { storeReady, bookLoading, bookVersion });
    autoStateRef.current = next;
    if (step === 'takeDown' || step === 'replace') {
      abortRef.current?.abort();
      abortRef.current = null;
      renderedRef.current = null;
      failedRef.current = false;
      setGenerating(false);
      setProgress(null);
      setError(null);
      setDirty(false);
      setGenerated(null);
      setPosition(null);
      setNotices([]);
      setReport(null);
    }
    if (step === 'generate' || step === 'replace') {
      generatedLayoutRef.current = layout;
      void regenerate();
    }
  }, [storeReady, bookLoading, bookVersion, regenerate, layout]);

  const handleDownload = useCallback(() => {
    if (!generated) return;
    downloadBytes(generated.bytes, epubFileName(generated.title), 'application/epub+zip');
  }, [generated]);

  const shell = useFloatingToolbarShell('epub', generating || dirty);

  useViewerControls('epub', {
    status: () => ({
      fontScale,
      toolbarPinned: shell.pinned,
      generating: generating || autoStateRef.current.generatedVersion === null,
      stale: dirty,
      error,
      progress: generating ? progressFraction(progress).fraction : null,
      phase: generating ? progress?.phase ?? null : null,
      fileSize: generated?.bytes.byteLength ?? null,
      weight: report && !generating
        ? {
            megabytes: Math.round(report.delivery.megabytes * 100) / 100,
            pictures: report.byKind.image,
            fonts: report.byKind.font,
            savedBytes: report.images.savedBytes,
            marketplace: report.delivery.marketplace,
            currency: report.delivery.currency,
            fee: report.delivery.fee,
            royalties: report.delivery.rows.map((r) => ({ listPrice: r.listPrice, royalty: r.royalty })),
            heaviest: report.heaviest.slice(0, 5).map((f) => ({ path: f.path, bytes: f.bytes })),
          }
        : null,
      ...(generated && position
        ? {
            position: position.position,
            positionCount: position.count,
            ...(position.page !== undefined ? { documentPage: position.page, documentPages: position.pages } : {}),
            canNext: position.canNext,
            canPrevious: position.canPrevious,
            contents: position.toc.map((entry) => ({ title: entry.label, href: entry.href, depth: entry.depth })),
          }
        : {}),
      // The toolbar shows the warnings of a file once it is written.
      notices: generating ? [] : notices,
    }),
    set: (settings) => {
      if (settings.fontScale !== undefined) setFontScale(Math.max(0.6, Math.min(2.5, settings.fontScale)));
      if (settings.toolbarPinned !== undefined) shell.setPinned(settings.toolbarPinned);
    },
    regenerate,
    goToPage: (index) => readerRef.current?.goToPosition(index + 1),
    step: (delta) => (delta > 0 ? readerRef.current?.next() : readerRef.current?.previous()),
    goToEdge: (edge) => readerRef.current?.goToEdge(edge),
    goTo: (href) => readerRef.current?.goTo(href),
    file: () => (generated ? { bytes: generated.bytes, name: epubFileName(generated.title), mime: 'application/epub+zip' } : null),
    download: handleDownload,
  });
  const reflowable = generated?.layout === 'reflowable';
  // On a phone the toolbar docks along the bottom, one row or, with large
  // targets, as many as it wraps to: the reader keeps clear of its height.
  const compact = useCompactLayout();
  const { large } = useLargeTargets();
  const toolbarRef = useRef<HTMLDivElement | null>(null);
  const toolbarHeight = useHeight(toolbarRef, compact);
  const reserve = compact ? dockedToolbarReserve(toolbarHeight, large) : 0;

  return (
    <div className="relative h-full w-full" {...shell.containerProps}>
      <EpubPreview
        bytes={generated?.bytes ?? null}
        generating={generating}
        progress={progress}
        error={error}
        fontScale={fontScale}
        reserve={reserve}
        readerRef={readerRef}
        onPosition={setPosition}
      />
      <div {...shell.hoverStripProps} />
      <EpubToolbar
        generating={generating}
        dirty={dirty}
        pinned={shell.pinned}
        hidden={shell.hidden}
        fileSize={generated?.bytes.byteLength ?? null}
        reflowable={reflowable}
        position={generated ? position : null}
        fontScale={fontScale}
        notices={notices}
        report={generating || effectiveConfig.epubGeneration?.delivery?.report === false ? null : report}
        onRegenerate={regenerate}
        onTogglePin={shell.togglePin}
        onDownload={handleDownload}
        onPrevious={() => readerRef.current?.previous()}
        onNext={() => readerRef.current?.next()}
        onGoToPosition={(n) => readerRef.current?.goToPosition(n)}
        onGoTo={(href) => readerRef.current?.goTo(href)}
        onFontScale={setFontScale}
        rootRef={toolbarRef}
        {...shell.toolbarHoverProps}
      />
    </div>
  );
}

/** The border-box height of an element while `active`, kept up to date;
 *  null when inactive or not yet measured. */
function useHeight(ref: MutableRefObject<HTMLElement | null>, active: boolean): number | null {
  const [height, setHeight] = useState<number | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!active || !el) {
      setHeight(null);
      return;
    }
    const read = () => setHeight(el.getBoundingClientRect().height);
    read();
    const ro = new ResizeObserver(read);
    ro.observe(el, { box: 'border-box' });
    return () => ro.disconnect();
  }, [ref, active]);
  return height;
}
