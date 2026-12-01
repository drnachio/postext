'use client';

import { LargeTargetsToggle } from '../ui/LargeTargetsToggle.js';
import { BookOpen, BookMarked, FileCode, Settings2, FolderOpen, AlertTriangle, Type, Files, Eye } from 'lucide-react';
import { useRef, useLayoutEffect, useEffect, useCallback, useState, type ReactNode } from 'react';
import { useSandboxDispatch, useSandboxLabels, useSandboxPresetStale, useSandboxSelector, useSandboxWarnings } from '../context/SandboxContext.js';
import type { PanelId } from '../types/index.js';
import { isAcceptedWarning } from '../warnings/categories.js';
import { Tooltip, cn } from '../ui/index.js';
import { bookEditionsOf } from '../editions/bookLocales.js';
import { localeDisplayName } from '../presets/localeNames.js';
import { REVIEW_HIDDEN_PANELS, useReviewMode } from '../review/reviewStore.js';

interface ActivityBarProps {
  themeToggle?: ReactNode;
  languageSwitcher?: ReactNode;
  homeUrl?: string;
  homeLink?: ReactNode;
}

type NavLabelKey = 'navBooks' | 'navChapters' | 'navManuscript' | 'navResources' | 'navFonts' | 'navDesign' | 'navCover' | 'navWarnings';
type NavHintKey = 'navBooksHint' | 'navChaptersHint' | 'navManuscriptHint' | 'navResourcesHint' | 'navFontsHint' | 'navDesignHint' | 'navCoverHint' | 'navWarningsHint';

/** Workflow order: pick a book, arrange its chapters, write, add figures and fonts, design,
 *  then check. Each entry has a one-word label (shown under the icon) and a
 *  longer hint (tooltip + accessible description). */
const PANEL_ICONS: { id: PanelId; Icon: typeof FileCode; labelKey: NavLabelKey; hintKey: NavHintKey }[] = [
  { id: 'projects', Icon: Files, labelKey: 'navBooks', hintKey: 'navBooksHint' },
  { id: 'chapters', Icon: BookOpen, labelKey: 'navChapters', hintKey: 'navChaptersHint' },
  { id: 'markdown', Icon: FileCode, labelKey: 'navManuscript', hintKey: 'navManuscriptHint' },
  { id: 'resources', Icon: FolderOpen, labelKey: 'navResources', hintKey: 'navResourcesHint' },
  { id: 'fonts', Icon: Type, labelKey: 'navFonts', hintKey: 'navFontsHint' },
  { id: 'config', Icon: Settings2, labelKey: 'navDesign', hintKey: 'navDesignHint' },
  { id: 'cover', Icon: BookMarked, labelKey: 'navCover', hintKey: 'navCoverHint' },
  { id: 'warnings', Icon: AlertTriangle, labelKey: 'navWarnings', hintKey: 'navWarningsHint' },
];

/** The panels the bar offers: all, or in review mode (a book opened from a
 *  server to proofread) those of the text. */
function usePanelIcons(): typeof PANEL_ICONS {
  const review = useReviewMode().on;
  return review ? PANEL_ICONS.filter((p) => !REVIEW_HIDDEN_PANELS.has(p.id)) : PANEL_ICONS;
}

/** The accessible name of the Checks entry: the count is that of the
 *  edition on screen (#903, #999), which a book in several languages says. */
function useChecksName(label: string, count: number): string | null {
  const labels = useSandboxLabels();
  const uiLocale = useSandboxSelector((s) => s.locale);
  const edition = useSandboxSelector((s) => {
    const e = bookEditionsOf(s);
    return e.locales.length > 1 && e.activeLocale !== '' ? e.activeLocale : null;
  });
  if (count === 0) return null;
  if (edition === null) return `${label} (${count})`;
  return labels.navWarningsEdition.replace('__label__', label).replace('__count__', String(count)).replace('__language__', localeDisplayName(edition, uiLocale));
}

function PanelNav() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const activePanel = useSandboxSelector((s) => s.activePanel);
  const presetStale = useSandboxPresetStale();
  const navRef = useRef<HTMLDivElement>(null);
  const buttonRefs = useRef<Map<PanelId, HTMLButtonElement>>(new Map());
  const [indicator, setIndicator] = useState<{ top: number; height: number } | null>(null);
  const hasAnimated = useRef(false);

  const warningCount = useSandboxWarnings().filter((w) => !isAcceptedWarning(w)).length;
  const checksName = useChecksName(labels.navWarnings, warningCount);
  const panelIcons = usePanelIcons();

  const updateIndicator = useCallback(() => {
    if (activePanel === null) {
      setIndicator(null);
      hasAnimated.current = false;
      return;
    }
    const btn = buttonRefs.current.get(activePanel);
    const nav = navRef.current;
    if (!btn || !nav) return;
    const navRect = nav.getBoundingClientRect();
    const btnRect = btn.getBoundingClientRect();
    setIndicator({ top: btnRect.top - navRect.top, height: btnRect.height });
    hasAnimated.current = true;
  }, [activePanel]);

  useLayoutEffect(updateIndicator, [updateIndicator]);

  useEffect(() => {
    const nav = navRef.current;
    if (!nav) return;
    const ro = new ResizeObserver(updateIndicator);
    ro.observe(nav);
    return () => ro.disconnect();
  }, [updateIndicator]);

  // Roving focus: one tab stop for the whole bar, arrow keys move within.
  const focusable = activePanel ?? panelIcons[0]!.id;
  const onKeyDown = (e: React.KeyboardEvent<HTMLElement>) => {
    const ids = panelIcons.map((p) => p.id);
    const current = ids.findIndex((id) => buttonRefs.current.get(id) === document.activeElement);
    if (current === -1) return;
    let next: number | null = null;
    if (e.key === 'ArrowDown') next = (current + 1) % ids.length;
    else if (e.key === 'ArrowUp') next = (current - 1 + ids.length) % ids.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = ids.length - 1;
    if (next === null) return;
    e.preventDefault();
    buttonRefs.current.get(ids[next]!)?.focus();
  };

  return (
    <div ref={navRef} role="group" className="relative flex w-full flex-col items-stretch gap-0.5" aria-label={labels.panelsNav} onKeyDown={onKeyDown}>
      {indicator && (
        <div
          aria-hidden="true"
          style={{
            position: 'absolute',
            // Flush with the bar's end edge: the bar's horizontal padding.
            insetInlineEnd: '-0.25rem',
            top: indicator.top,
            height: indicator.height,
            width: 3,
            borderRadius: 0,
            backgroundColor: 'var(--brand)',
            transition: hasAnimated.current ? 'top 200ms ease-in-out, height 200ms ease-in-out, opacity 150ms ease-in-out' : 'none',
          }}
        />
      )}
      {panelIcons.map(({ id, Icon, labelKey, hintKey }) => {
        const isActive = activePanel === id;
        const label = labels[labelKey];
        const hint = labels[hintKey];
        const showBadge = id === 'warnings' && warningCount > 0;
        const badgeText = warningCount > 99 ? '99+' : String(warningCount);
        // A dot (no count) when the active preset changed on disk and local
        // edits keep it from being re-applied automatically.
        const showDot = id === 'projects' && presetStale;
        const ariaLabel = showBadge
          ? checksName ?? `${label} (${warningCount})`
          : showDot
            ? `${label} (${labels.presetStaleBanner})`
            : label;
        return (
          <Tooltip key={id} content={hint} side="inline-end">
            <button
              ref={(el) => { if (el) buttonRefs.current.set(id, el); }}
              type="button"
              onClick={() => dispatch({ type: 'TOGGLE_PANEL', payload: id })}
              aria-label={ariaLabel}
              aria-description={hint}
              aria-pressed={isActive}
              tabIndex={id === focusable ? 0 : -1}
              className={cn(
                'relative flex pt-large:min-h-11 w-full cursor-pointer flex-col items-center justify-center gap-0.5 rounded-md py-1.5 transition-colors',
                'focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand)',
                isActive ? 'bg-(--surface) text-(--brand)' : 'text-(--slate) hover:bg-(--surface) hover:text-(--foreground)',
              )}
            >
              <Icon size={18} aria-hidden="true" />
              <span aria-hidden="true" className={cn('max-w-full truncate px-0.5 text-[0.55rem] leading-[1.2]', isActive && 'font-semibold text-(--foreground)')}>
                {label}
              </span>
              {showBadge && (
                <span
                  aria-hidden="true"
                  className="pointer-events-none absolute top-0.5 end-1.5 box-border h-4 min-w-4 rounded-full bg-(--brand) px-1 text-center text-[10px] leading-4 font-bold text-(--brand-contrast,var(--background)) tabular-nums"
                >
                  {badgeText}
                </span>
              )}
              {showDot && (
                <span
                  aria-hidden="true"
                  className="pointer-events-none absolute top-1.5 end-3 h-2 w-2 rounded-full bg-(--brand)"
                  style={{ boxShadow: '0 0 0 2px var(--background)' }}
                />
              )}
            </button>
          </Tooltip>
        );
      })}
    </div>
  );
}

export function ActivityBar({ themeToggle, languageSwitcher, homeUrl, homeLink }: ActivityBarProps) {
  const labels = useSandboxLabels();
  return (
    <nav
      className="flex h-full w-[3.7rem] shrink-0 flex-col items-center overflow-y-auto border-e px-1 pb-2"
      style={{ borderColor: 'var(--rule)', backgroundColor: 'var(--background)', scrollbarWidth: 'none' }}
      aria-label={labels.activityBar}
    >
      {/* Home logo */}
      {homeLink ? (
        // The logo sits in the top band, level with the panel's title.
        <div className="-mx-1 mb-2 flex h-9 pt-large:min-h-12 w-[calc(100%+0.5rem)] shrink-0 items-center justify-center border-b" style={{ borderColor: 'var(--rule)' }}>
          {homeLink}
        </div>
      ) : homeUrl ? (
        <Tooltip content="Postext" side="inline-end">
          <a
            href={homeUrl}
            className="-mx-1 mb-2 flex h-9 pt-large:min-h-12 w-[calc(100%+0.5rem)] shrink-0 items-center justify-center border-b transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2"
            style={{ outlineColor: 'var(--brand)', borderColor: 'var(--rule)' }}
            onMouseEnter={(e) => {
              e.currentTarget.style.backgroundColor = 'var(--surface)';
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.backgroundColor = 'transparent';
            }}
          >
            <span
              className="relative flex h-6 w-6 items-center justify-center overflow-hidden rounded-[22%] text-base font-extrabold leading-none text-white"
              style={{ backgroundColor: 'var(--brand-blue, #2b4acb)', fontFamily: 'var(--font-display, Georgia, serif)' }}
            >
              P
              <span className="absolute inset-x-0 bottom-0 h-[13%]" style={{ backgroundColor: 'var(--brand-gilt, #d8a21a)' }} />
            </span>
          </a>
        </Tooltip>
      ) : null}

      {/* Panel toggle icons */}
      <PanelNav />

      {/* Spacer */}
      <div className="flex-1" />

      {/* Bottom controls */}
      <div className="flex flex-col items-center gap-2 pt-large:gap-1 pt-large:pt-2">
        {/* Large buttons and fields (44×44, WCAG 2.5.5) */}
        <div className="flex h-8 w-8 pt-large:h-11 pt-large:w-11 items-center justify-center">
          <LargeTargetsToggle />
        </div>

        {/* Theme toggle slot */}
        {themeToggle && (
          <div className="flex h-8 w-8 pt-large:h-11 pt-large:w-11 items-center justify-center">
            {themeToggle}
          </div>
        )}

        {/* Language switcher slot */}
        {languageSwitcher && (
          <div className="flex h-8 w-8 pt-large:h-11 pt-large:w-11 items-center justify-center">
            {languageSwitcher}
          </div>
        )}
      </div>
    </nav>
  );
}

/** The phone layout's panel bar, along the bottom of the window: the
 *  preview first (an open panel covers it there), then the panels in the
 *  same order as the side bar. One tap opens a panel, and Preview (or the
 *  open panel's own entry) goes back to the pages. */
export function MobileNavBar() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const activePanel = useSandboxSelector((s) => s.activePanel);
  const presetStale = useSandboxPresetStale();
  const warningCount = useSandboxWarnings().filter((w) => !isAcceptedWarning(w)).length;
  const checksName = useChecksName(labels.navWarnings, warningCount);
  const panelIcons = usePanelIcons();
  const items: { id: PanelId | null; Icon: typeof FileCode; label: string; hint: string }[] = [
    { id: null, Icon: Eye, label: labels.navPreview, hint: labels.navPreviewHint },
    ...panelIcons.map(({ id, Icon, labelKey, hintKey }) => ({ id, Icon, label: labels[labelKey], hint: labels[hintKey] })),
  ];

  return (
    // Nine 44px targets do not fit a narrow screen in one row: below 396px
    // the bar is two rows, of five and four (WCAG 1.4.10, 2.5.5).
    <nav
      className="grid shrink-0 grid-cols-9 items-stretch border-t max-[395px]:grid-cols-5"
      style={{
        borderColor: 'var(--rule)',
        backgroundColor: 'var(--background)',
        paddingBottom: 'env(safe-area-inset-bottom)',
      }}
      aria-label={labels.panelsNav}
    >
      {items.map(({ id, Icon, label, hint }) => {
        const isActive = activePanel === id;
        const showBadge = id === 'warnings' && warningCount > 0;
        const showDot = id === 'projects' && presetStale;
        const ariaLabel = showBadge
          ? checksName ?? `${label} (${warningCount})`
          : showDot
            ? `${label} (${labels.presetStaleBanner})`
            : label;
        return (
          <button
            key={id ?? 'preview'}
            type="button"
            onClick={() => dispatch({ type: 'SET_PANEL', payload: id === null || isActive ? null : id })}
            aria-label={ariaLabel}
            aria-description={hint}
            aria-pressed={isActive}
            className={cn(
              'relative flex min-w-[40px] pt-large:min-h-11 pt-large:min-w-11 cursor-pointer flex-col items-center justify-center gap-0.5 pt-1.5 pb-1 transition-colors',
              'focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand)',
              isActive ? 'text-(--brand)' : 'text-(--slate)',
            )}
          >
            {isActive && (
              <span aria-hidden="true" className="absolute inset-x-2 top-0 h-[3px] bg-(--brand)" />
            )}
            <Icon size={20} aria-hidden="true" />
            <span aria-hidden="true" className={cn('max-w-full truncate px-0.5 text-[0.6rem] leading-[1.2]', isActive && 'font-semibold text-(--foreground)')}>
              {label}
            </span>
            {showBadge && (
              <span
                aria-hidden="true"
                className="pointer-events-none absolute top-0.5 start-1/2 ms-1 box-border h-4 min-w-4 rounded-full bg-(--brand) px-1 text-center text-[10px] leading-4 font-bold text-(--brand-contrast,var(--background)) tabular-nums"
              >
                {warningCount > 99 ? '99+' : String(warningCount)}
              </span>
            )}
            {showDot && (
              <span
                aria-hidden="true"
                className="pointer-events-none absolute top-1.5 start-1/2 ms-2 h-2 w-2 rounded-full bg-(--brand)"
                style={{ boxShadow: '0 0 0 2px var(--background)' }}
              />
            )}
          </button>
        );
      })}
    </nav>
  );
}
