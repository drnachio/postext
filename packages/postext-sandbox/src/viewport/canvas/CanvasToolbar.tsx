'use client';

import { useEffect, useState, type FocusEventHandler, type ReactNode } from 'react';
import {
  ZoomIn,
  ZoomOut,
  MoveHorizontal,
  MoveVertical,
  File,
  BookOpen,
  RefreshCw,
  ChevronUp,
  ChevronDown,
  Pin,
  PinOff,
  Search,
} from '../../icons/index.js';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector, useSandboxStateGetter } from '../../context/SandboxContext.js';
import { groupPagesIntoRows } from './CanvasPreview/layoutUtils.js';
import { Tooltip, useUiRtl } from '../../ui/index.js';
import { useCompactLayout } from '../../hooks/useCompactLayout.js';
import { useLargeTargets } from '../../ui/largeTargets.js';
import { PrintPreviewButton } from '../../print/PrintPreviewButton.js';
import { SpecialInksButtons } from './SpecialInksButtons.js';
import { openFind, searchableSelection, useFindState } from '../../editor/find/findStore.js';

type ViewMode = 'single' | 'spread';
type FitMode = 'none' | 'width' | 'height';

// Common placement + hide-animation style for every floating toolbar, at
// the viewport's end edge (the right, or the left in a right-to-left
// interface). `hidden` slides it fully off-screen; the transition keeps the
// slide-in/slide-out feeling smooth when the pointer approaches.
const TOOLBAR_TOP = 60;
export const TOOLBAR_STYLE_BASE = {
  position: 'absolute' as const,
  insetInlineEnd: 12,
  top: TOOLBAR_TOP,
  zIndex: 10,
  gap: 2,
  backgroundColor: 'var(--background)',
  border: '1px solid var(--rule)',
  borderRadius: 8,
  padding: 4,
  boxShadow: '0 2px 8px rgba(0, 0, 0, 0.15)',
  transition: 'transform 200ms ease',
} as const;

// 44px buttons make a tall column: in a short window it scrolls.
const TOOLBAR_SCROLL = {
  maxHeight: `calc(100% - ${TOOLBAR_TOP + 12}px)`,
  overflowY: 'auto' as const,
  scrollbarWidth: 'none' as const,
};

/** The slide off the toolbar's edge: the end edge (right, left in a
 *  right-to-left interface) or the start edge (#1009). */
export function toolbarHiddenStyle(hidden: boolean, rtl = false, edge: 'start' | 'end' = 'end'): React.CSSProperties {
  const left = rtl !== (edge === 'start');
  return hidden
    ? { transform: left ? 'translateX(calc(-100% - 24px))' : 'translateX(calc(100% + 24px))' }
    : { transform: 'translateX(0)' };
}

// The phone layout docks the toolbar along the bottom of the preview, a row
// that wraps onto a second one (growing upwards) when it does not fit a
// narrow window or 44px targets, so no button is ever out of sight. There
// is no hover there, so it never hides and has no pin.
const TOOLBAR_STYLE_COMPACT = {
  position: 'absolute' as const,
  left: 8,
  right: 8,
  bottom: 8,
  zIndex: 10,
  columnGap: 1,
  rowGap: 4,
  flexWrap: 'wrap' as const,
  backgroundColor: 'var(--background)',
  border: '1px solid var(--rule)',
  borderRadius: 8,
  padding: 4,
  boxShadow: '0 2px 8px rgba(0, 0, 0, 0.15)',
  justifyContent: 'center',
};

/** Class and style of a floating toolbar's root: a column at the end
 *  edge, or a row along the bottom in the phone layout. */
export function useToolbarRootProps(hidden: boolean, scroll = false): { className: string; style: React.CSSProperties } {
  const compact = useCompactLayout();
  const rtl = useUiRtl();
  return compact
    ? { className: 'flex flex-row items-center', style: TOOLBAR_STYLE_COMPACT }
    : { className: 'flex flex-col items-center', style: { ...TOOLBAR_STYLE_BASE, ...(scroll ? TOOLBAR_SCROLL : {}), ...toolbarHiddenStyle(hidden, rtl) } };
}

/** The ‹ and › buttons (and the page field between them) whose arrows
 *  point at the pages on screen: a book runs left to right or right to
 *  left by its own direction, which the interface's never mirrors, so the
 *  phone toolbar keeps them in that physical order when its row runs
 *  right to left. */
export function PageTurnButtons({ children }: { children: ReactNode }) {
  const compact = useCompactLayout();
  return (
    <div dir="ltr" className={compact ? 'flex shrink-0 flex-row items-center' : 'flex shrink-0 flex-col items-center'} style={{ gap: compact ? 1 : 2 }}>
      {children}
    </div>
  );
}

interface CanvasToolbarProps {
  zoom: number;
  viewMode: ViewMode;
  fitMode: FitMode;
  generating: boolean;
  currentPage: number;
  pageCount: number;
  /** Book page number printed on the current page, and the chapter's
   *  first / last ones — what the page field shows and accepts. */
  pageNumber: number;
  firstPageNumber: number;
  lastPageNumber: number;
  /** Whether page 0 is a right-hand page (drives the spread pairing). */
  firstPageRecto: boolean;
  pinned: boolean;
  hidden: boolean;
  onRegenerate: () => void;
  onTogglePin: () => void;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onFitWidth: () => void;
  onFitHeight: () => void;
  onSetViewMode: (mode: ViewMode) => void;
  onJumpToPage: (pageIndex: number) => void;
  onJumpToPageNumber: (pageNumber: number) => void;
  onMouseEnter?: () => void;
  onMouseLeave?: () => void;
  onFocus?: FocusEventHandler<HTMLDivElement>;
  onBlur?: FocusEventHandler<HTMLDivElement>;
}

// In spread view the preview groups pages into verso/recto rows (see
// `groupPagesIntoRows`: a chapter opening on a recto shows it alone, one
// opening on a verso pairs it with the next page), and the `currentPage` it
// reports is the leftmost page of the visible row — so next/prev jump to
// the first page of the neighbouring row, whatever the pairing. Out of
// range means there is no such row.
function rowTargets(current: number, viewMode: ViewMode, pageCount: number, firstPageRecto: boolean): { prev: number; next: number } {
  if (viewMode === 'single') return { prev: current - 1, next: current + 1 };
  const rows = groupPagesIntoRows(pageCount, viewMode, firstPageRecto);
  const r = rows.findIndex((row) => row.includes(current));
  if (r < 0) return { prev: current - 1, next: current + 1 };
  return { prev: rows[r - 1]?.[0] ?? -1, next: rows[r + 1]?.[0] ?? pageCount };
}

export function ToolbarButton({
  icon,
  label,
  onClick,
  active,
  disabled,
  spinning,
  accent,
  tooltipSide = 'inline-start',
}: {
  icon: ReactNode;
  label: string;
  onClick: () => void;
  active?: boolean;
  disabled?: boolean;
  spinning?: boolean;
  // When true, tint the icon with the accent color (gold/yellow). Used to
  // make the spinning recalculate button more attention-grabbing.
  accent?: boolean;
  /** Where the tooltip opens: towards the page, away from the toolbar's
   *  edge (the start edge's rail opens it at its end side). */
  tooltipSide?: 'inline-start' | 'inline-end';
}) {
  // Disabled buttons are rendered as a ghosted trace rather than the usual
  // dimmed-clickable look. User asked for them to blend in instead of
  // shouting "this button doesn't work".
  const compact = useCompactLayout();
  const { large } = useLargeTargets();
  // 44×44 with large targets on (WCAG 2.5.5, Target Size Enhanced).
  const size = large ? 44 : compact ? 32 : 28;
  return (
    <Tooltip content={label} side={compact ? 'top' : tooltipSide}>
      <button
        type="button"
        onClick={onClick}
        aria-label={label}
        aria-pressed={active}
        disabled={disabled}
        className="flex shrink-0 cursor-pointer items-center justify-center rounded-md transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 disabled:cursor-default"
        style={{
          width: size,
          height: size,
          color: accent ? 'var(--brand)' : active ? 'var(--brand)' : 'var(--slate)',
          backgroundColor: active ? 'var(--surface)' : 'transparent',
          outlineColor: 'var(--brand)',
          opacity: disabled ? 0.3 : 1,
        }}
        onMouseEnter={(e) => {
          if (disabled || active || accent) return;
          e.currentTarget.style.color = 'var(--foreground)';
          e.currentTarget.style.backgroundColor = 'var(--surface)';
        }}
        onMouseLeave={(e) => {
          if (disabled || active || accent) return;
          e.currentTarget.style.color = 'var(--slate)';
          e.currentTarget.style.backgroundColor = 'transparent';
        }}
      >
        <span
          aria-hidden="true"
          style={spinning ? { animation: 'postext-spin 0.8s linear infinite', display: 'inline-flex' } : undefined}
        >
          {icon}
        </span>
      </button>
    </Tooltip>
  );
}

export function ToolbarSeparator() {
  const compact = useCompactLayout();
  if (compact) {
    // The pin is left out on a phone, so the rules on either side of it
    // would meet: the second one is hidden.
    return <div data-toolbar-sep="" className="shrink-0 [[data-toolbar-sep]+&]:hidden" style={{ width: 1, height: 20, backgroundColor: 'var(--rule)' }} aria-hidden="true" />;
  }
  return (
    <div
      className="mx-1 w-full shrink-0"
      style={{ height: 1, backgroundColor: 'var(--rule)' }}
      aria-hidden="true"
    />
  );
}

export function PinToolbarButton({
  pinned,
  onToggle,
  pinLabel,
  unpinLabel,
}: {
  pinned: boolean;
  onToggle: () => void;
  pinLabel: string;
  unpinLabel: string;
}) {
  // Pinning is about hover, which a touch screen does not have.
  if (useCompactLayout()) return null;
  return (
    <ToolbarButton
      icon={pinned ? <Pin size={16} aria-hidden="true" /> : <PinOff size={16} aria-hidden="true" />}
      label={pinned ? unpinLabel : pinLabel}
      onClick={onToggle}
      active={pinned}
    />
  );
}

/** Opens find and replace over the Markdown (the bar sits above the
 *  editor, in the Markdown panel), the editor's selection as the query. */
export function FindToolbarButton() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const markdownPanel = useSandboxSelector((s) => s.activePanel === 'markdown');
  // The text and the selection are read when the button is pressed: a
  // button that held them was drawn again on every keystroke (#1629).
  const getState = useSandboxStateGetter();
  const findOpen = useFindState().open;
  return (
    <ToolbarButton
      icon={<Search size={16} aria-hidden="true" />}
      label={labels.findOpen}
      active={findOpen && markdownPanel}
      onClick={() => {
        const state = getState();
        dispatch({ type: 'SET_PANEL', payload: 'markdown' });
        openFind({ query: searchableSelection(state.markdown.slice(state.selection.from, state.selection.to)) });
      }}
    />
  );
}

/** The page field shows the book page number printed on the current page
 *  (not its index in the chapter) and jumps to the page carrying the
 *  number typed, clamped to the chapter's range. */
export function PageNumberInput({
  pageNumber,
  firstPageNumber,
  lastPageNumber,
  pageCount,
  onJumpToPageNumber,
  label,
}: {
  pageNumber: number;
  firstPageNumber: number;
  lastPageNumber: number;
  pageCount: number;
  onJumpToPageNumber: (pageNumber: number) => void;
  label: string;
}) {
  const compact = useCompactLayout();
  const { large } = useLargeTargets();
  const [draft, setDraft] = useState(String(pageNumber));
  const [focused, setFocused] = useState(false);
  useEffect(() => {
    if (!focused) setDraft(String(pageNumber));
  }, [pageNumber, focused]);

  const commit = () => {
    const n = parseInt(draft, 10);
    if (Number.isFinite(n) && pageCount > 0) {
      const clamped = Math.max(firstPageNumber, Math.min(lastPageNumber, n));
      onJumpToPageNumber(clamped);
      setDraft(String(clamped));
    } else {
      setDraft(String(pageNumber));
    }
  };

  return (
    <Tooltip content={label} side={compact ? 'top' : 'inline-start'}>
      <input
        dir="ltr"
        type="text"
        inputMode="numeric"
        value={draft}
        aria-label={label}
        disabled={pageCount === 0}
        onFocus={(e) => {
          setFocused(true);
          e.currentTarget.select();
        }}
        onBlur={() => {
          setFocused(false);
          commit();
        }}
        onChange={(e) => setDraft(e.currentTarget.value.replace(/[^0-9]/g, ''))}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            commit();
            (e.currentTarget as HTMLInputElement).blur();
          } else if (e.key === 'Escape') {
            setDraft(String(pageNumber));
            (e.currentTarget as HTMLInputElement).blur();
          }
        }}
        className="shrink-0 rounded-md text-center focus-visible:outline-2 focus-visible:-outline-offset-2"
        style={{
          width: large ? 44 : compact ? 34 : 28,
          height: large ? 44 : compact ? 28 : 22,
          fontSize: compact ? 16 : 12,
          color: 'var(--foreground)',
          backgroundColor: 'var(--surface)',
          border: '1px solid var(--pt-control-border)',
          outlineColor: 'var(--brand)',
          opacity: pageCount === 0 ? 0.3 : 1,
        }}
      />
    </Tooltip>
  );
}

export function CanvasToolbar({
  viewMode,
  fitMode,
  generating,
  currentPage,
  pageCount,
  pageNumber,
  firstPageNumber,
  lastPageNumber,
  firstPageRecto,
  pinned,
  hidden,
  onRegenerate,
  onTogglePin,
  onZoomIn,
  onZoomOut,
  onFitWidth,
  onFitHeight,
  onSetViewMode,
  onJumpToPage,
  onJumpToPageNumber,
  onMouseEnter,
  onMouseLeave,
  onFocus,
  onBlur,
}: CanvasToolbarProps) {
  const labels = useSandboxLabels();
  const rootProps = useToolbarRootProps(hidden, true);
  const { prev: prevTarget, next: nextTarget } = rowTargets(currentPage, viewMode, pageCount, firstPageRecto);
  const prevDisabled = pageCount === 0 || currentPage <= 0;
  const nextDisabled = pageCount === 0 || nextTarget > pageCount - 1;

  return (
    <div
      role="toolbar"
      aria-label={labels.canvasToolbar}
      {...rootProps}
      onMouseEnter={onMouseEnter}
      onMouseLeave={onMouseLeave}
      onFocus={onFocus}
      onBlur={onBlur}
    >
      <ToolbarButton
        icon={<RefreshCw size={16} aria-hidden="true" />}
        label={labels.canvasRegenerate}
        onClick={onRegenerate}
        spinning={generating}
        accent={generating}
      />
      <ToolbarSeparator />
      <PinToolbarButton
        pinned={pinned}
        onToggle={onTogglePin}
        pinLabel={labels.toolbarPin}
        unpinLabel={labels.toolbarUnpin}
      />
      <ToolbarSeparator />
      <FindToolbarButton />
      <ToolbarSeparator />
      <ToolbarButton
        icon={<ZoomIn size={16} aria-hidden="true" />}
        label={labels.zoomIn}
        onClick={onZoomIn}
      />
      <ToolbarButton
        icon={<ZoomOut size={16} aria-hidden="true" />}
        label={labels.zoomOut}
        onClick={onZoomOut}
      />
      <ToolbarSeparator />
      <ToolbarButton
        icon={<MoveHorizontal size={16} aria-hidden="true" />}
        label={labels.fitWidth}
        onClick={onFitWidth}
        active={fitMode === 'width'}
      />
      <ToolbarButton
        icon={<MoveVertical size={16} aria-hidden="true" />}
        label={labels.fitHeight}
        onClick={onFitHeight}
        active={fitMode === 'height'}
      />
      <ToolbarSeparator />
      <ToolbarButton
        icon={<File size={16} aria-hidden="true" />}
        label={labels.singlePage}
        onClick={() => onSetViewMode('single')}
        active={viewMode === 'single'}
      />
      <ToolbarButton
        icon={<BookOpen size={16} aria-hidden="true" />}
        label={labels.doublePageSpread}
        onClick={() => onSetViewMode('spread')}
        active={viewMode === 'spread'}
      />
      <ToolbarSeparator />
      <PrintPreviewButton />
      <ToolbarSeparator />
      <SpecialInksButtons />
      <ToolbarButton
        icon={<ChevronUp size={16} aria-hidden="true" />}
        label={labels.previousPage}
        onClick={() => onJumpToPage(Math.max(0, prevTarget))}
        disabled={prevDisabled}
      />
      <PageNumberInput
        pageNumber={pageNumber}
        firstPageNumber={firstPageNumber}
        lastPageNumber={lastPageNumber}
        pageCount={pageCount}
        onJumpToPageNumber={onJumpToPageNumber}
        label={labels.pageNumberInput}
      />
      <ToolbarButton
        icon={<ChevronDown size={16} aria-hidden="true" />}
        label={labels.nextPage}
        onClick={() => onJumpToPage(Math.min(pageCount - 1, nextTarget))}
        disabled={nextDisabled}
      />
    </div>
  );
}
