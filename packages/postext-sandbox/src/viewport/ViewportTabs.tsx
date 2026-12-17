'use client';

import { useRef, useState, useEffect, useLayoutEffect, useCallback, type ReactNode, type RefObject } from 'react';
import { BookOpen, FileText, LayoutTemplate, TextWrap } from '../icons/index.js';
import { setJatsPrefs, useJatsPrefs, type JatsScope } from './jats/jatsPrefs.js';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import type { LayoutScope } from '../book/types.js';
import { WHOLE_BOOK_MAX_CHAPTERS, wholeBookAllowed } from '../book/scope.js';
import type { EpubLayout, SandboxLabels, ViewportTab } from '../types/index.js';
import { SegmentedControl, cn, useUiRtl } from '../ui/index.js';
import { VIEWPORT_TABS as ALL_TABS } from '../storage/viewHash.js';
import { folioSupported } from './folio/folioSupport.js';
import { EditModeSwitch } from '../editing/EditModeSwitch.js';
import { HistoryButtons } from '../history/HistoryButtons.js';
import { VariantSwitcher } from './VariantSwitcher.js';

/** The expansion of each tab label that is an abbreviation. */
const TAB_ABBR: Partial<Record<ViewportTab, keyof SandboxLabels>> = { pdf: 'abbrPdf', html: 'abbrHtml', epub: 'abbrEpub', scorm: 'abbrScorm', jats: 'abbrJats' };

/** The bar above the preview: the scope selector of the tab shown at the
 *  left (each tab lays out the active chapter or the whole book — the
 *  canvas, the folio and the HTML preview share one choice, kept with the
 *  book; the PDF has its own; only while the book has more than one
 *  chapter) and the Canvas / PDF / Folio / HTML / EPUB 3 / SCORM / JATS
 *  tabs at the right. The EPUB and SCORM tabs always lay out the whole
 *  book, so in its place they show the rendition: a fixed layout or a
 *  reflowable book (each tab its own); the JATS tab, what it writes: the
 *  chapter as an article, or the book in BITS. The phone layout has no
 *  activity bar at the side, so it passes the logo (`leading`) and the
 *  theme and language controls (`trailing`) to this bar, and the scope (or
 *  rendition) choice shows as icons. The tabs, the logo, the scope and the
 *  trailing controls do not fit one row on a phone held upright, so below
 *  640px the bar has two rows: logo, scope and controls above, the tabs
 *  below sharing the full width — six of them fit at 320px (a phone's
 *  screen offers no Folio, so it shows six). */
export function ViewportTabs({ compact = false, leading, trailing }: { compact?: boolean; leading?: ReactNode; trailing?: ReactNode } = {}) {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  // No Folio without WebGL or on a phone's screen (see folioSupport).
  const TABS = folioSupported() ? ALL_TABS : ALL_TABS.filter((tab) => tab !== 'folio');
  const activeViewport = useSandboxSelector((s) => s.activeViewport);
  const pdfScope = useSandboxSelector((s) => s.pdfScope);
  const canvasScope = useSandboxSelector((s) => s.canvasScope);
  const epubLayout = useSandboxSelector((s) => s.epubLayout);
  const scormLayout = useSandboxSelector((s) => s.scormLayout);
  const chapterCount = useSandboxSelector((s) => s.chapters.length);
  const jatsScope = useJatsPrefs().scope;
  const multiChapter = chapterCount > 1;
  // A long book is shown a chapter at a time on the canvas and in HTML
  // (the PDF can still take it whole): the whole-book choice says why.
  const bookScopeBlocked = activeViewport !== 'pdf' && !wholeBookAllowed(chapterCount);
  const bookScopeTitle = bookScopeBlocked
    ? labels.canvasScopeBookTooLong.replace('__n__', String(WHOLE_BOOK_MAX_CHAPTERS))
    : undefined;
  const rtl = useUiRtl();
  const containerRef = useRef<HTMLDivElement>(null);
  const [indicator, setIndicator] = useState({ left: 0, width: 0 });

  const updateIndicator = useCallback(() => {
    const container = containerRef.current;
    if (!container) return;
    const activeBtn = container.querySelector<HTMLButtonElement>('[aria-selected="true"]');
    if (!activeBtn) return;
    const containerRect = container.getBoundingClientRect();
    const btnRect = activeBtn.getBoundingClientRect();
    setIndicator({
      left: btnRect.left - containerRect.left,
      width: btnRect.width,
    });
  }, []);

  useEffect(() => {
    updateIndicator();
  }, [activeViewport, updateIndicator]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const observer = new ResizeObserver(updateIndicator);
    observer.observe(container);
    return () => observer.disconnect();
  }, [updateIndicator]);

  // The labelled scope (or rendition) switch keeps its full width, so in a
  // narrow preview pane it would run over the tabs: there it shows as the
  // phone bar's icons, and where even those do not fit, the switch and the
  // tabs take thinner margins. Hidden copies of both forms give their
  // widths, compared with the bar less the tabs at their usual margins
  // (kept while the margins are thin, so the choice cannot flip back and
  // forth); the copies follow the locale and large targets.
  const slotRef = useRef<HTMLDivElement>(null);
  const modeRef = useRef<HTMLDivElement>(null);
  const variantRef = useRef<HTMLDivElement>(null);
  const labelsRef = useRef<HTMLDivElement>(null);
  const iconsRef = useRef<HTMLDivElement>(null);
  const [fit, setFit] = useState<'labels' | 'icons' | 'tight'>('labels');
  const fitRef = useRef(fit);
  fitRef.current = fit;
  const tabsWidthRef = useRef(0);
  const useIcons = compact || fit !== 'labels';
  const tight = !compact && fit === 'tight';
  useLayoutEffect(() => {
    const slot = slotRef.current;
    const tabs = containerRef.current;
    if (compact || !slot || !tabs) return;
    const measure = () => {
      const labelled = labelsRef.current?.offsetWidth;
      const icons = iconsRef.current?.offsetWidth;
      if (labelled === undefined || icons === undefined) return;
      if (fitRef.current !== 'tight') tabsWidthRef.current = tabs.offsetWidth;
      // The slot's usual margin (px-3) at both ends, the Content / Design
      // switch before it and the version switch after it.
      const room = (slot.parentElement?.clientWidth ?? 0) - tabsWidthRef.current - (modeRef.current?.offsetWidth ?? 0) - (variantRef.current?.offsetWidth ?? 0) - 24;
      setFit(labelled <= room ? 'labels' : icons <= room ? 'icons' : 'tight');
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(slot);
    observer.observe(tabs);
    if (modeRef.current) observer.observe(modeRef.current);
    if (variantRef.current) observer.observe(variantRef.current);
    if (labelsRef.current) observer.observe(labelsRef.current);
    if (iconsRef.current) observer.observe(iconsRef.current);
    return () => observer.disconnect();
  }, [compact, activeViewport, multiChapter, jatsScope]);

  const scopeControl = (icons: boolean, measureRef?: RefObject<HTMLDivElement | null>) => {
    const scorm = activeViewport === 'scorm';
    // The JATS tab writes the open chapter as an article, or the book in
    // BITS (#2006), whatever the book's length.
    const control = activeViewport === 'jats' ? (
      <SegmentedControl<JatsScope>
        value={jatsScope}
        onValueChange={(next) => setJatsPrefs({ scope: next })}
        ariaLabel={labels.jatsScope}
        size="sm"
        options={icons
          ? [
              { value: 'chapter', label: <FileText size={13} aria-hidden="true" />, title: labels.jatsScopeChapterHint },
              { value: 'book', label: <BookOpen size={13} aria-hidden="true" />, title: labels.jatsScopeBookHint },
            ]
          : [
              { value: 'chapter', label: labels.jatsScopeChapter, title: labels.jatsScopeChapterHint },
              { value: 'book', label: labels.jatsScopeBook, title: labels.jatsScopeBookHint },
            ]}
      />
    ) : activeViewport === 'epub' || scorm ? (
      <SegmentedControl<EpubLayout>
        value={scorm ? scormLayout : epubLayout}
        onValueChange={(next) => dispatch({ type: scorm ? 'SET_SCORM_LAYOUT' : 'SET_EPUB_LAYOUT', payload: next })}
        ariaLabel={scorm ? labels.scormLayout : labels.epubLayout}
        size="sm"
        options={icons
          ? [
              { value: 'fixed', label: <LayoutTemplate size={13} aria-hidden="true" />, title: labels.epubLayoutFixed },
              { value: 'reflowable', label: <TextWrap size={13} aria-hidden="true" />, title: labels.epubLayoutReflowable },
            ]
          : [
              { value: 'fixed', label: labels.epubLayoutFixed, title: scorm ? labels.scormLayoutFixedHint : labels.epubLayoutFixedHint },
              { value: 'reflowable', label: labels.epubLayoutReflowable, title: scorm ? labels.scormLayoutReflowableHint : labels.epubLayoutReflowableHint },
            ]}
      />
    ) : multiChapter ? (
      <SegmentedControl<LayoutScope>
        value={activeViewport === 'pdf' ? pdfScope : canvasScope}
        onValueChange={(next) => dispatch({ type: activeViewport === 'pdf' ? 'SET_PDF_SCOPE' : 'SET_CANVAS_SCOPE', payload: next })}
        ariaLabel={activeViewport === 'pdf' ? labels.pdfScope : labels.canvasScope}
        size="sm"
        options={icons
          ? [
              { value: 'chapter', label: <FileText size={13} aria-hidden="true" />, title: labels.pdfScopeChapter },
              { value: 'book', label: <BookOpen size={13} aria-hidden="true" />, title: bookScopeTitle ?? labels.pdfScopeBook, disabled: bookScopeBlocked },
            ]
          : [
              { value: 'chapter', label: labels.pdfScopeChapter },
              { value: 'book', label: labels.pdfScopeBook, ...(bookScopeTitle ? { title: bookScopeTitle } : {}), disabled: bookScopeBlocked },
            ]}
      />
    ) : null;
    if (!measureRef || !control) return control;
    return (
      <div ref={measureRef} aria-hidden="true" className="pointer-events-none invisible absolute start-0 top-0 flex w-max">
        {control}
      </div>
    );
  };

  return (
    <div
      className={cn('flex shrink-0 items-stretch justify-between', compact ? 'flex-wrap' : 'h-9 pt-large:min-h-12')}
      style={{ borderBottom: '1px solid var(--rule)', backgroundColor: 'var(--background)' }}
    >
      {leading && <div className={cn('flex shrink-0 items-center border-e px-1 pt-large:px-0', compact && 'h-11 pt-large:min-h-12')} style={{ borderColor: 'var(--rule)' }}>{leading}</div>}
      {/* Content / Design (#864) and the one undo history (#899): always in view. */}
      <div ref={modeRef} className={cn('flex shrink-0 items-center gap-1 border-e', compact ? 'h-11 px-1.5 pt-large:min-h-12' : tight ? 'px-1' : 'px-2')} style={{ borderColor: 'var(--rule)' }}>
        <EditModeSwitch icons={compact} />
        <HistoryButtons />
      </div>
      <div ref={slotRef} className={cn('relative flex min-w-0 flex-1 items-center overflow-hidden', compact ? 'h-11 px-1.5 pt-large:min-h-12' : tight ? 'px-1' : 'px-3')}>
        {scopeControl(useIcons)}
        {/* Both forms of the switch, unseen, to learn which one fits. */}
        {!compact && scopeControl(false, labelsRef)}
        {!compact && scopeControl(true, iconsRef)}
      </div>
      {/* The version of a book with conditions (#1960). */}
      <div ref={variantRef} className={cn('flex shrink-0 items-center empty:hidden', compact ? 'h-11 px-1 pt-large:min-h-12' : 'px-1')}>
        <VariantSwitcher icons={compact || tight} />
      </div>
      <div
        ref={containerRef}
        className={cn(
          'relative flex items-stretch',
          compact
            ? 'order-last h-10 basis-full border-t border-(--rule) pt-large:min-h-12 min-[640px]:order-none min-[640px]:h-11 min-[640px]:basis-auto min-[640px]:border-t-0'
            : 'shrink-0',
        )}
        role="tablist"
        aria-label={labels.previewMode}
        onKeyDown={(e) => {
          const idx = TABS.indexOf(activeViewport);
          let next: number | null = null;
          // The tabs run right to left in a right-to-left interface.
          if (e.key === (rtl ? 'ArrowLeft' : 'ArrowRight')) next = (idx + 1) % TABS.length;
          else if (e.key === (rtl ? 'ArrowRight' : 'ArrowLeft')) next = (idx - 1 + TABS.length) % TABS.length;
          else if (e.key === 'Home') next = 0;
          else if (e.key === 'End') next = TABS.length - 1;
          if (next === null) return;
          e.preventDefault();
          dispatch({ type: 'SET_VIEWPORT', payload: TABS[next]! });
          containerRef.current?.querySelectorAll<HTMLButtonElement>('[role="tab"]')[next]?.focus();
        }}
      >
        {TABS.map((tab) => {
          const isActive = activeViewport === tab;
          const label = labels[tab];
          const abbr = TAB_ABBR[tab];
          return (
            <button
              key={tab}
              type="button"
              role="tab"
              aria-selected={isActive}
              tabIndex={isActive ? 0 : -1}
              onClick={() => dispatch({ type: 'SET_VIEWPORT', payload: tab })}
              className={cn(
                'flex pt-large:min-w-11 cursor-pointer items-center justify-center text-[0.68rem]',
                // On the second row of a phone bar the tabs share its width
                // (the first one without a rule at the window's edge).
                compact ? 'flex-1 px-1 first:border-s-0! min-[640px]:px-2 min-[640px]:flex-none min-[640px]:first:border-s!' : tight ? 'px-2' : 'px-3',
                ' font-medium tracking-[0.01em] transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand)',
                isActive ? 'text-(--foreground)' : 'text-(--slate) hover:text-(--foreground)',
              )}
              style={{ borderInlineStart: '1px solid var(--rule)' }}
            >
              {abbr ? <abbr title={labels[abbr]} className="no-underline">{label}</abbr> : label}
            </button>
          );
        })}
        {/* Animated bottom indicator */}
        <div
          aria-hidden="true"
          style={{
            position: 'absolute',
            bottom: -1,
            left: indicator.left,
            width: indicator.width,
            height: 2,
            backgroundColor: 'var(--brand)',
            transition: 'left 200ms ease, width 200ms ease',
          }}
        />
      </div>
      {trailing && <div className={cn('flex shrink-0 items-center gap-0.5 border-s px-0.5 pt-large:gap-0 pt-large:px-0', compact && 'h-11 pt-large:min-h-12')} style={{ borderColor: 'var(--rule)' }}>{trailing}</div>}
    </div>
  );
}
