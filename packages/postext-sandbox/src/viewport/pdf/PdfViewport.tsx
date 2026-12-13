'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  metadataText,
  type LayoutContinuation,
  type PostextConfig,
  type Resource,
  type VDTDocument,
} from 'postext';
import { createPdfWorker, type PdfWarning, type PdfWorkerHandle, type PrintPdfReport, type RenderProgress } from 'postext-pdf/worker';
import { rasterizePdfPage } from '../../panels/resources/print/printFiles.js';
import { useBookPages, useBookPlan, useChapterPlan, useSandboxDispatch, useSandboxLabels, useSandboxSelector, useLayoutSource } from '../../context/SandboxContext.js';
import { composeBookMemo } from '../../book/compose.js';
import { chapterLayoutFromDoc } from '../../book/pagination.js';
import { layOutBookPrint } from '../../book/printChain.js';
import { withConditionsOutput } from '../../book/conditionsOutput.js';
import { layoutCacheKey } from '../../book/layoutKeys.js';
import type { ComposedBook } from '../../book/types.js';
import { ensureConfigFontsLoaded, onCustomFontsChanged } from '../../controls/fonts/fontLoader.js';
import { readViewHash } from '../../storage/viewHash.js';
import { withHyphenationLocale } from '../../controls/language/hyphenation.js';
import { useLayoutWorker, type BuildProgress } from '../../worker/useLayoutWorker.js';
import { onLateFonts } from '../../worker/LayoutService.js';
import { perfMark, perfSpan } from '../../perf/marks.js';
import { pdfWarnings, pdfWriterSettings } from './pdfWriterOptions.js';
import { PdfPreview, generationFraction } from './PdfPreview.js';
import { PdfToolbar } from './PdfToolbar.js';
import { createPdfFontProvider } from './pdfFontProvider.js';
import { pdfFontChecksSource, setPdfFontChecks, type PdfFontCheck } from '../../controls/fonts/pdfFontWarnings.js';
import { pdfArchiveSources } from './archiveSources.js';
import { useFloatingToolbarShell } from '../useFloatingToolbarShell.js';
import { useViewerControls } from '../viewerControls.js';
import { announce } from '../../ui/announcer.js';
import { isCancellation } from './cancellation.js';
import { PdfCheckDialog } from './PdfCheckDialog.js';
import { pdfCheckData, usePdfCheck } from './usePdfCheck.js';
import { printCheckReport } from './printCheckReport.js';
import { ConformanceReport } from './ConformanceReport.js';
import { conformanceStatus } from './conformanceData.js';
import { openPdfSetting, useConformanceReport } from './useConformanceReport.js';
import { AUTO_GENERATE_INITIAL, Generations, autoGenerateStep } from '../autoGenerate.js';
import { useCompactLayout } from '../../hooks/useCompactLayout.js';

/** The PDF's file name, from the book's title. */
function pdfFileName(book: ComposedBook): string {
  // Typed YAML (`title: 1984`) names the file too.
  const metaTitle = metadataText(book.metadata.title) || undefined;
  const title = metaTitle ?? book.markdown.match(/^#\s+(.+)$/m)?.[1]?.trim() ?? 'document';
  return `${title.replace(/[^a-z0-9-_]+/gi, '-')}.pdf`;
}

/** The PDF tab is the one place the whole book can be rendered as one
 *  continuous document; by default it shows the active chapter continued
 *  after the ones before it, like the other previews. */
export function PdfViewport() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const chapterSource = useLayoutSource();
  const currentPlan = useChapterPlan(chapterSource.chapterId);
  const scope = useSandboxSelector((s) => s.pdfScope);
  const chapters = useSandboxSelector((s) => s.chapters);
  const bookPages = useBookPages();
  const plan = useBookPlan();
  const config = useSandboxSelector((s) => s.config);
  const resources = useSandboxSelector((s) => s.resources);
  const storeReady = useSandboxSelector((s) => s.storeReady);
  // Another book on its way (#2028): its file is written once it is in.
  const bookLoading = useSandboxSelector((s) => s.bookLoading || s.booting);
  const locale = useSandboxSelector((s) => s.locale);
  const bookVersion = useSandboxSelector((s) => s.bookVersion);
  const [bytesUrl, setBytesUrl] = useState<string | null>(null);
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Where a generation stands: the worker's placement progress while the
  // document is laid out, then the (unmetered) render to PDF bytes.
  const [progress, setProgress] = useState<BuildProgress | null>(null);
  const [phase, setPhase] = useState<'layout' | 'render' | null>(null);
  // Dirty = inputs changed since the last successful render. Canvas/HTML
  // auto-relayout, but the PDF viewer only regenerates on explicit request,
  // so the toolbar needs to announce that the preview is out of date.
  const [dirty, setDirty] = useState(false);
  const bytesRef = useRef<Uint8Array | null>(null);
  // The check (the PDF read back, set against what a printer asks for):
  // the file is read on the worker when the check opens, once per file.
  const [checkOpen, setCheckOpen] = useState(false);
  const [report, setReport] = useState<{ bytes: Uint8Array; report: PrintPdfReport | undefined } | null>(null);
  const renderedDocsRef = useRef<VDTDocument[]>([]);
  const renderedFontChecksRef = useRef<PdfFontCheck[]>([]);
  // Pages of the PDF on screen, for the status the tools read.
  const pageCountRef = useRef<number | null>(null);
  const providerRef = useRef(createPdfFontProvider());
  // The PDF is written on a worker of this tab's own (the layout worker is
  // shared and busy with previews); fonts and SVG rasters are answered here.
  const pdfWorkerRef = useRef<PdfWorkerHandle | null>(null);
  const pdfWorker = (): PdfWorkerHandle => {
    if (!pdfWorkerRef.current) pdfWorkerRef.current = createPdfWorker();
    return pdfWorkerRef.current;
  };
  useEffect(() => {
    return () => {
      pdfWorkerRef.current?.dispose();
      pdfWorkerRef.current = null;
    };
  }, []);
  const [renderProgress, setRenderProgress] = useState<RenderProgress | null>(null);
  // A PDF/A or PDF/UA file's report beside it (#1996).
  const compact = useCompactLayout();
  const conformance = useConformanceReport(pdfWorker, !compact);
  const recordConformance = conformance.record;
  const clearConformance = conformance.clear;
  // The end of a generation is said through the live region (WCAG 4.1.3):
  // the PDF is ready, or it failed and why.
  const pdfReadyLabel = useSandboxSelector((s) => s.labels.pdfReady);
  const pdfErrorLabel = useSandboxSelector((s) => s.labels.pdfError);
  const wasGeneratingRef = useRef(false);
  useEffect(() => {
    if (generating) { wasGeneratingRef.current = true; return; }
    if (!wasGeneratingRef.current) return;
    wasGeneratingRef.current = false;
    if (error) announce(`${pdfErrorLabel}: ${error}`);
    else if (bytesUrl) announce(pdfReadyLabel);
  }, [generating, error, bytesUrl, pdfReadyLabel, pdfErrorLabel]);
  const renderPhaseRef = useRef<RenderProgress['phase'] | null>(null);
  const currentUrlRef = useRef<string | null>(null);
  const hasAutoGeneratedRef = useRef(false);
  const autoStateRef = useRef(AUTO_GENERATE_INITIAL);
  // Only the latest generation puts its file on screen (#2028).
  const generationsRef = useRef(new Generations());
  /** Whether the last generation ended in an error (see the font hook). */
  const failedRef = useRef(false);
  const renderedSourceRef = useRef<ComposedBook | null>(null);
  const renderedContinuationRef = useRef<string | null>(null);
  const renderedConfigRef = useRef<PostextConfig | null>(null);
  const renderedResourcesRef = useRef<Resource[] | null>(null);
  const layoutWorker = useLayoutWorker('pdf');

  const book = useMemo(
    () => (scope === 'book' ? composeBookMemo(chapters) : chapterSource.book),
    [scope, chapters, chapterSource],
  );
  const continuation: LayoutContinuation | undefined = scope === 'book' ? undefined : chapterSource.continuation;
  // What the continuation changes in the output, as a string: the plan is
  // rebuilt (new objects) far more often than its content changes.
  const continuationSig = scope === 'book'
    ? 'book'
    : `${chapterSource.plan.continuationKey}|${continuation?.pageIndexOffset ?? ''}|${continuation?.pageNumbering?.startAt ?? ''}|${continuation?.bookPageCount ?? ''}`;

  // A book with conditions is built for the `pdf` output (#1960).
  const effectiveConfig = useMemo((): PostextConfig => withConditionsOutput(withHyphenationLocale(config, locale), 'pdf'), [config, locale]);

  // The reader's page (`#chapter=C&page=P`, kept by the canvas / HTML
  // viewers as the book page number) in the rendered document: the
  // chapter's pages sit at `bookPages[chapter]` (first content page index
  // and number) — unknown until the chapters before it are paginated, in
  // which case the chapter's first content page is opened. A chapter
  // render starts at the chapter's first physical page. Read on every
  // render: the preview only picks it up when a new document lands.
  const chapterIndex = chapters.findIndex((c) => c.id === chapterSource.chapterId);
  const hash = readViewHash();
  // The source's plan is stable across layout records (see
  // `useLayoutSource`); the current record is read from the live plan.
  const leadingBlank = currentPlan.layout?.leadingBlankPages ?? 0;
  const pages = bookPages[chapterSource.chapterId];
  const wanted = hash.chapter === null || hash.chapter === chapterIndex ? hash.page : null;
  const offsetInChapter = pages && wanted !== null ? Math.max(0, wanted - pages.pageNumberValue) : 0;
  let openPage: number | null = leadingBlank + offsetInChapter;
  if (scope === 'book') {
    openPage = pages ? pages.pageIndex + offsetInChapter : null;
  }

  const regenerate = useCallback(async () => {
    const generation = generationsRef.current.begin();
    const current = () => generationsRef.current.isCurrent(generation);
    setGenerating(true);
    setError(null);
    setProgress(null);
    setRenderProgress(null);
    setPhase('layout');
    const snapshotSource = book;
    const snapshotChapter = scope === 'chapter' ? chapterSource : null;
    const snapshotContinuation = continuation;
    const snapshotOutline = scope === 'book' ? undefined : chapterSource.plan.outline;
    const snapshotCitations = scope === 'book' ? undefined : chapterSource.plan.citations;
    const snapshotSig = continuationSig;
    const snapshotConfig = effectiveConfig;
    const snapshotStateConfig = config;
    const snapshotResources = resources;
    const snapshotPlan = plan;
    const snapshotChapters = chapters;
    // What the Checks panel compares its font warnings against later.
    const checksSource = pdfFontChecksSource({
      bookVersion,
      pdfScope: scope,
      activeChapterId: chapterSource.chapterId,
      chapters,
      config,
      resources,
    });
    const total = perfSpan('pdf.total', { scope });
    failedRef.current = false;
    try {
      await ensureConfigFontsLoaded(snapshotConfig);
      const layoutSpan = perfSpan('pdf.layout', { scope });
      const docs: VDTDocument[] = [];
      if (scope === 'book') {
        const chain = await layOutBookPrint({
          plan: snapshotPlan,
          chapters: snapshotChapters,
          resources: snapshotResources,
          config: snapshotConfig,
          build: layoutWorker.build,
          onChapter: (index, count, pagesBefore) => setProgress({ pass: index + 1, blocks: index, totalBlocks: count, pages: pagesBefore }),
        });
        docs.push(...chain);
      } else {
        const doc = await layoutWorker.build(
          { markdown: snapshotSource.markdown, metadata: snapshotSource.metadata, resources: snapshotResources, continuation: snapshotContinuation, outline: snapshotOutline, ...(snapshotCitations ? { citations: snapshotCitations } : {}) },
          snapshotConfig,
          {
            onProgress: setProgress,
            // A chapter's document is the one the canvas shows: worth keeping.
            cacheKey: snapshotChapter
              ? layoutCacheKey({
                markdown: snapshotSource.markdown,
                metadata: snapshotSource.metadata,
                config: snapshotConfig,
                resources: snapshotResources,
                continuation: snapshotContinuation,
                continuationKey: snapshotChapter.plan.continuationKey,
                outlineKey: snapshotChapter.plan.outlineKey,
              })
              : undefined,
          },
        );
        docs.push(doc);
        if (!current()) return;
        // A chapter render counts as its layout for the chapters after it
        // (not when conditions set it for the PDF rather than the canvas).
        if (snapshotChapter && !snapshotStateConfig.conditions) {
          const layout = chapterLayoutFromDoc(doc, snapshotChapter.plan, { markdown: snapshotChapter.chapterMarkdown, config: snapshotStateConfig, resources: snapshotResources });
          if (layout) dispatch({ type: 'SET_CHAPTER_LAYOUT', payload: layout });
        }
      }
      if (!current()) return;
      const pageCount = docs.reduce((n, d) => n + d.pages.length, 0);
      layoutSpan.end({ pages: pageCount, docs: docs.length });
      setPhase('render');
      const bytesSpan = perfSpan('pdf.resourceBytes');
      const settings = await pdfWriterSettings(snapshotConfig, snapshotResources);
      bytesSpan.end({ resources: settings.resourceBytes.size });
      renderPhaseRef.current = null;
      const renderSpan = perfSpan('pdf.render', { pages: pageCount });
      // Characters a face lacks, and the like, go to the Checks panel.
      const { onWarning: keepWarning, fontChecks } = pdfWarnings();
      const writerWarnings: PdfWarning[] = [];
      const onWarning = (w: PdfWarning) => { writerWarnings.push(w); keepWarning(w); };
      // A PDF/A-3 or 4f copy's attachments (#1962): the chapters it holds.
      const archiveSources = pdfArchiveSources(snapshotChapters, snapshotStateConfig, snapshotResources, scope === 'book' ? undefined : chapterSource.chapterId);
      const bytes = await pdfWorker().render(docs, {
        ...settings,
        ...(archiveSources ? { archiveSources } : {}),
        fontProvider: providerRef.current,
        // A placed PDF a PDF/A file cannot take as it is (#1997).
        rasterizePdf: rasterizePdfPage,
        onWarning,
        onProgress: (p) => {
          setRenderProgress(p);
          if (p.phase !== renderPhaseRef.current) {
            renderPhaseRef.current = p.phase;
            perfMark('pdf.render.phase', { phase: p.phase, pages: p.pages, totalPages: p.totalPages });
          }
        },
      });
      renderSpan.end({ kb: Math.round(bytes.byteLength / 1024) });
      // A newer generation (another book, a re-render) owns the screen.
      if (!current()) {
        total.end({ superseded: true });
        return;
      }
      setPdfFontChecks(fontChecks, checksSource);
      recordConformance(bytes, snapshotConfig, writerWarnings, pdfFileName(snapshotSource));
      total.end({ pages: pageCount, kb: Math.round(bytes.byteLength / 1024) });
      bytesRef.current = bytes;
      renderedDocsRef.current = docs;
      renderedFontChecksRef.current = fontChecks;
      pageCountRef.current = pageCount;
      const copy = bytes.slice();
      const blob = new Blob([copy.buffer], { type: 'application/pdf' });
      const url = URL.createObjectURL(blob);
      if (currentUrlRef.current) URL.revokeObjectURL(currentUrlRef.current);
      currentUrlRef.current = url;
      setBytesUrl(url);
      renderedSourceRef.current = snapshotSource;
      renderedContinuationRef.current = snapshotSig;
      renderedConfigRef.current = snapshotConfig;
      renderedResourcesRef.current = snapshotResources;
      setDirty(false);
    } catch (err) {
      // The worker was disposed (the tab left, the viewer closed) or the
      // build aborted: a cancellation, not a failed render (#1434).
      if (isCancellation(err) || !current()) {
        total.end({ cancelled: true });
        return;
      }
      total.end({ error: true });
      console.error('[PdfViewport] Render error:', err);
      setError(err instanceof Error ? err.message : String(err));
      bytesRef.current = null;
      pageCountRef.current = null;
      failedRef.current = true;
      clearConformance();
      // No PDF: nothing left to report about its fonts.
      setPdfFontChecks([]);
    } finally {
      if (current()) {
        setGenerating(false);
        setPhase(null);
        setProgress(null);
      }
    }
  }, [book, scope, chapterSource, continuation, continuationSig, effectiveConfig, config, resources, plan, chapters, layoutWorker, dispatch, bookVersion, recordConformance, clearConformance]);

  /** Take the file on screen down, with its report: it is not the one
   *  asked for any more. */
  const takeDown = useCallback(() => {
    if (currentUrlRef.current) URL.revokeObjectURL(currentUrlRef.current);
    currentUrlRef.current = null;
    bytesRef.current = null;
    pageCountRef.current = null;
    setBytesUrl(null);
    clearConformance();
  }, [clearConformance]);

  // A scope switch (current chapter ↔ whole book) is a request for the
  // other document: regenerate right away instead of just flagging the
  // preview stale. The first generation waits for the store as below.
  const generatedScopeRef = useRef(scope);
  useEffect(() => {
    // Mid book switch, the new book's file is written once it is in.
    if (bookLoading || !hasAutoGeneratedRef.current || generatedScopeRef.current === scope) return;
    generatedScopeRef.current = scope;
    // The document on screen is the other scope's: take it down before the
    // progress shows, rather than report the new one over it.
    takeDown();
    void regenerate();
  }, [scope, bookLoading, regenerate, takeDown]);

  // Dirty = current markdown/config/resources differ from the snapshot of the
  // last successful render. Set whenever any drifts; cleared inside regenerate.
  useEffect(() => {
    if (!hasAutoGeneratedRef.current) return;
    if (renderedSourceRef.current === null) return;
    const changed =
      renderedSourceRef.current !== book ||
      renderedContinuationRef.current !== continuationSig ||
      renderedConfigRef.current !== effectiveConfig ||
      renderedResourcesRef.current !== resources;
    if (changed) setDirty(true);
  }, [book, continuationSig, effectiveConfig, resources]);

  // A custom family whose definition lands after the last render (a preset
  // finishing its load, an upload from the Fonts panel) leaves the PDF
  // painted from stale bytes; flag it like any other input change. A
  // generation that ran before the families were registered failed for want
  // of them — nothing is on screen to flag, so run it again now that they
  // are there.
  const regenerateRef = useRef(regenerate);
  regenerateRef.current = regenerate;
  useEffect(() => {
    const stale = () => {
      if (renderedConfigRef.current !== null) setDirty(true);
      else if (failedRef.current) void regenerateRef.current();
    };
    const offCustom = onCustomFontsChanged(stale);
    // A file laid out without its faces, which the layout worker got
    // after the build (#757), is out of date in the same way.
    const offLate = onLateFonts(stale);
    return () => {
      offLate();
      offCustom();
    };
  }, []);

  // Auto-generate once the store has hydrated: resources arrive from
  // IndexedDB after mount, and a build before then renders every `:ref` as
  // an unresolved "?" — which this viewport would keep, since it only
  // regenerates on request. Another book opened (#2028) is written once it
  // is in: the tab may have mounted on the book being left (a
  // `#recipe=…&view=pdf` link opens the tab before the switch starts), and
  // that file, its report and any generation still running are dropped.
  useEffect(() => {
    const { step, next } = autoGenerateStep(autoStateRef.current, { storeReady, bookLoading });
    autoStateRef.current = next;
    if (step === 'takeDown') {
      generationsRef.current.invalidate();
      takeDown();
      setGenerating(false);
      setPhase(null);
      setProgress(null);
      setError(null);
      setDirty(false);
      failedRef.current = false;
      renderedSourceRef.current = null;
      renderedContinuationRef.current = null;
      renderedConfigRef.current = null;
      renderedResourcesRef.current = null;
    } else if (step === 'generate') {
      hasAutoGeneratedRef.current = true;
      generatedScopeRef.current = scope;
      void regenerate();
    }
  }, [storeReady, bookLoading, regenerate, takeDown, scope]);

  useEffect(() => {
    return () => {
      if (currentUrlRef.current) {
        URL.revokeObjectURL(currentUrlRef.current);
        currentUrlRef.current = null;
      }
    };
  }, []);

  const fileName = useCallback((): string => pdfFileName(book), [book]);

  const handleDownload = useCallback(() => {
    const bytes = bytesRef.current;
    if (!bytes) return;
    const copy = bytes.slice();
    const blob = new Blob([copy.buffer], { type: 'application/pdf' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = fileName();
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }, [fileName]);

  const handleCheck = useCallback(() => {
    if (bytesRef.current) setCheckOpen(true);
  }, []);

  // The file on screen read back while the check is open: again when a
  // new one replaces it.
  useEffect(() => {
    const bytes = bytesRef.current;
    if (!checkOpen || !bytes || report?.bytes === bytes) return;
    let live = true;
    const settle = (read: PrintPdfReport | undefined) => {
      if (live) setReport({ bytes, report: read });
    };
    pdfWorker().inspect(bytes).then(settle, () => settle(undefined));
    return () => {
      live = false;
    };
  }, [checkOpen, bytesUrl, report]);

  const check = usePdfCheck(
    checkOpen,
    renderedConfigRef.current ?? effectiveConfig,
    renderedResourcesRef.current ?? resources,
    renderedDocsRef.current,
    renderedFontChecksRef.current,
  );

  const handlePrint = useCallback(() => {
    if (!bytesUrl) return;
    const iframe = document.querySelector<HTMLIFrameElement>('iframe[data-postext-pdf="true"]');
    // No embedded viewer (a phone): the browser's own viewer prints it.
    if (!iframe?.contentWindow) {
      window.open(bytesUrl, '_blank');
      return;
    }
    try {
      iframe.contentWindow.focus();
      iframe.contentWindow.print();
    } catch {
      window.open(bytesUrl, '_blank');
    }
  }, [bytesUrl]);

  // Dirty also forces visibility: the recalc button must be reachable the
  // moment something goes stale, otherwise the floating toolbar may be off
  // screen and the user can't act on the arrow cue.
  const shell = useFloatingToolbarShell('pdf', generating || dirty);

  useViewerControls('pdf', {
    status: () => ({
      toolbarPinned: shell.pinned,
      // Until the first PDF is asked for (the store still loading), one is
      // on its way.
      generating: generating || !hasAutoGeneratedRef.current,
      stale: dirty,
      error,
      progress: generating ? generationFraction(progress, renderProgress, phase) : null,
      phase: generating ? phase : null,
      fileSize: bytesUrl ? bytesRef.current?.byteLength ?? null : null,
      ...(bytesUrl && pageCountRef.current !== null ? { pageCount: pageCountRef.current } : {}),
      ...(bytesUrl && conformance.data ? { conformance: conformanceStatus(conformance.data, !conformance.reading && !conformance.unreadable) } : {}),
    }),
    set: (settings) => {
      if (settings.toolbarPinned !== undefined) shell.setPinned(settings.toolbarPinned);
    },
    regenerate,
    file: () => (bytesUrl && bytesRef.current ? { bytes: bytesRef.current, name: fileName(), mime: 'application/pdf' } : null),
    download: handleDownload,
    print: handlePrint,
    checkForPrint: async () => {
      const bytes = bytesRef.current;
      if (!bytesUrl || !bytes) throw new Error('There is no PDF on screen.');
      const read = report?.bytes === bytes ? report.report : await pdfWorker().inspect(bytes).catch(() => undefined);
      const data = pdfCheckData(renderedConfigRef.current ?? effectiveConfig, renderedResourcesRef.current ?? resources, renderedDocsRef.current, renderedFontChecksRef.current);
      return printCheckReport(read, data, { stale: dirty, chapterOnly: scope === 'chapter' }, labels);
    },
  });

  const reportShown = !!bytesUrl && !!conformance.data && conformance.open;
  return (
    <div className="relative flex h-full w-full" {...shell.containerProps}>
      {check && (
        <PdfCheckDialog
          open={checkOpen}
          onClose={() => setCheckOpen(false)}
          onDownload={() => { setCheckOpen(false); handleDownload(); }}
          onRegenerate={() => { setCheckOpen(false); void regenerate(); }}
          onOpenReview={() => { setCheckOpen(false); dispatch({ type: 'SET_PANEL', payload: 'warnings' }); }}
          report={report?.bytes === bytesRef.current ? report.report : undefined}
          reading={report?.bytes !== bytesRef.current}
          print={check.print}
          colorSpace={check.colorSpace}
          bookSpotInks={check.bookSpotInks}
          cutLines={check.cutLines}
          stale={dirty}
          chapterOnly={scope === 'chapter'}
          findings={check.findings}
          preflightRan={check.preflightRan}
        />
      )}
      <div className="relative h-full min-w-0 flex-1">
        <PdfPreview
          bytesUrl={bytesUrl}
          openPage={openPage}
          generating={generating}
          progress={progress}
          renderProgress={renderProgress}
          phase={phase}
          error={error}
        />
        <div {...shell.hoverStripProps} />
        <PdfToolbar
          onRegenerate={regenerate}
          onDownload={handleDownload}
          onCheck={handleCheck}
          onPrint={handlePrint}
          {...(bytesUrl && conformance.data ? { onReport: () => conformance.setOpen(!conformance.open), reportOpen: conformance.open } : {})}
          onTogglePin={shell.togglePin}
          canDownload={!!bytesUrl && !generating}
          canPrint={!!bytesUrl && !generating}
          generating={generating}
          pinned={shell.pinned}
          hidden={shell.hidden}
          dirty={dirty}
          {...shell.toolbarHoverProps}
        />
      </div>
      {reportShown && conformance.data && (
        <div className={compact ? 'absolute inset-0 z-20' : 'h-full shrink-0'} style={compact ? undefined : { width: 'min(24rem, 45%)' }}>
          <ConformanceReport
            data={conformance.data}
            reading={conformance.reading}
            unreadable={conformance.unreadable}
            stale={dirty}
            chapterOnly={scope === 'chapter'}
            labels={labels}
            locale={locale}
            onClose={() => conformance.setOpen(false)}
            onOpenSetting={(pointer) => openPdfSetting(pointer, () => dispatch({ type: 'SET_PANEL', payload: 'config' }))}
          />
        </div>
      )}
    </div>
  );
}
