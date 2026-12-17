'use client';

import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { ArrowDown, ArrowUp, Check, GripVertical, MoreHorizontal, Palette, Pencil, Plus, Replace, Scissors, Trash2, Merge } from '../../icons/index.js';
import { chapterStyleIdOf, chapterStyleOf, isCjkLanguage } from 'postext';
import { useBookContent, useBookPlan, useSandboxDispatch, useSandboxLabels, useSandboxSelector, useSandboxStateGetter } from '../../context/SandboxContext.js';
import { h1Count, newChapter, wordCount } from '../../book/chapterOps.js';
import { chapterPageLabels } from '../../book/pagination.js';
import { chapterMenuEntries, partLabel } from '../../book/chapterMenu.js';
import type { Chapter, ChapterPages } from '../../book/types.js';
import { setChapterStyle } from '../../book/frontmatter.js';
import { minimalChange } from '../../book/textChanges.js';
import { generateChapterId } from '../../storage/projects.js';
import { defaultDocumentLocale } from '../../controls/language/hyphenation.js';
import { formatNumber } from '../../controls/inputs/units.js';
import { ConfirmPopover, IconButton, ListRow, Menu, MenuItem, MenuSeparator, announce, cn } from '../../ui/index.js';
import { chapterGfmNormalization, hasGfmToNormalize, writeGfmNormalization, type ChapterGfmNormalization } from '../../book/normalizeGfm.js';
import { chapterText } from '../../history/historyHelpers.js';
import { activeHistory } from '../../history/sandboxHistory.js';
import type { SandboxLabels } from '../../types/index.js';
import { useRowDrag, type RowDragHandleProps } from './useRowDrag.js';

/** Adds a chapter at the end of the book (the Chapters panel's header). */
export function AddChapterButton() {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const count = useBookContent().chapters.length;
  const add = () => {
    const chapter = newChapter(generateChapterId(), labels.chapterUntitled.replace('__n__', String(count + 1)));
    dispatch({ type: 'ADD_CHAPTER', payload: { chapter } });
  };
  return <IconButton label={labels.chapterAdd} icon={<Plus size={14} />} onClick={add} />;
}

/** The book's chapters: order, active one, page ranges, and the chapter
 *  operations (rename, move, split, merge, delete). Fills the Chapters
 *  panel under the book's name and scrolls on its own. Rows reorder by
 *  dragging the grip at their left (or with the arrow keys on it); the
 *  menu's move up/down stays for one-step moves. */
export function ChapterList() {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const { chapters, activeChapterId } = useBookContent();
  const plan = useBookPlan();
  const { listRef, drag, indicatorTop, handleProps } = useRowDrag(
    chapters.length,
    (id, to) => dispatch({ type: 'MOVE_CHAPTER', payload: { id, to } }),
  );
  const scrollerRef = useRef<HTMLDivElement>(null);

  // The active chapter changes from elsewhere too (the viewport's pager, the
  // view hash), so bring its row back into the scrolled list — moving the
  // list itself only, and only when the row is out of sight.
  const activeIndex = chapters.findIndex((c) => c.id === activeChapterId);
  useEffect(() => {
    const scroller = scrollerRef.current;
    const row = listRef.current?.children[activeIndex] as HTMLElement | undefined;
    if (!scroller || !row) return;
    const box = scroller.getBoundingClientRect();
    const rect = row.getBoundingClientRect();
    if (rect.top < box.top) scroller.scrollTop -= box.top - rect.top;
    else if (rect.bottom > box.bottom) scroller.scrollTop += rect.bottom - box.bottom;
  }, [activeIndex, listRef]);

  // A book that numbers nothing (a magazine's front matter plus sections
  // carried by parts) would show a column of dashes: drop it.
  const anyNumbered = chapters.some((c) => plan.byId[c.id]?.number != null);
  // A book in parts: the first chapter of each part carries its header
  // (inside the row's own item, so dragging still counts rows).
  const partStarts = useMemo(() => {
    const starts = new Map<number, string>();
    for (const entry of chapterMenuEntries(chapters.map((c) => ({ id: c.id, title: c.title, number: null, ...(plan.byId[c.id]?.part ? { part: plan.byId[c.id]!.part } : {}) })))) {
      if (entry.kind === 'part') starts.set(entry.firstIndex, partLabel(entry.part));
    }
    return starts;
  }, [chapters, plan]);

  return (
    <div
      className="flex min-h-0 flex-1 flex-col px-2 pt-1.5"
      style={{ backgroundColor: 'var(--background)' }}
    >
      {/* The rows' own scroll container (the drag auto-scroll finds it). */}
      <div ref={scrollerRef} className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden pb-2">
        <ul ref={listRef} className="relative m-0 list-none p-0" aria-label={labels.chapters}>
          {chapters.map((c, i) => (
            <ChapterRow
              key={c.id}
              chapter={c}
              index={i}
              total={chapters.length}
              isActive={c.id === activeChapterId}
              number={anyNumbered ? plan.byId[c.id]?.number ?? null : undefined}
              pages={plan.bookPages[c.id] ?? null}
              part={partStarts.get(i)}
              partStyle={plan.byId[c.id]?.continuation?.part?.style}
              dragging={drag?.id === c.id}
              handleProps={handleProps(c.id, i)}
            />
          ))}
          {indicatorTop !== null && (
            // The drop line, in the gap above the row the dragged one lands
            // before (or under the last row).
            <div
              aria-hidden="true"
              className="pointer-events-none absolute right-1 left-1 h-0.5 rounded"
              style={{ top: indicatorTop - 2, backgroundColor: 'var(--brand)' }}
            />
          )}
        </ul>
      </div>
    </div>
  );
}

interface ChapterRowProps {
  chapter: Chapter;
  index: number;
  total: number;
  isActive: boolean;
  /** The chapter's number in the book, or null for an unnumbered one
   *  (the front matter) — shown as a dash. `undefined` in a book that
   *  numbers no chapter at all: the number column goes away. */
  number: number | null | undefined;
  pages: ChapterPages | null;
  /** The part this chapter opens in the list (its header text), if any. */
  part?: string;
  /** The chapter style of the part the chapter belongs to (`:::part{style}`
   *  of an earlier chapter), if any. */
  partStyle?: string;
  /** Whether this row is the one being dragged (drawn faded). */
  dragging: boolean;
  handleProps: RowDragHandleProps;
}

function ChapterRow({ chapter, index, total, isActive, number, pages, part, partStyle, dragging, handleProps }: ChapterRowProps) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(chapter.title);
  const menuButtonRef = useRef<HTMLButtonElement>(null);
  const openConfirmRef = useRef<((el?: Element | null) => void) | null>(null);
  const [confirm, setConfirm] = useState<{ message: ReactNode; action: () => void; confirmLabel?: string } | null>(null);
  const getState = useSandboxStateGetter();
  // What "Normalise to Postext" would rewrite (#1950), read when the menu
  // opens rather than on every keystroke.
  const [gfm, setGfm] = useState<{ from: string; n: ChapterGfmNormalization | null } | null>(null);
  const readGfm = () => {
    const s = getState();
    const from = chapterText(s, chapter.id) ?? chapter.markdown;
    const entry = { from, n: chapterGfmNormalization(from, s.resources, s.config) };
    setGfm(entry);
    return entry;
  };
  const normalize = () => {
    const s = getState();
    const current = chapterText(s, chapter.id) ?? chapter.markdown;
    // The text may have changed since the menu opened.
    const { from, n } = gfm && gfm.from === current ? gfm : readGfm();
    if (!hasGfmToNormalize(n)) return;
    if (!writeGfmNormalization(dispatch, activeHistory(), { chapterId: chapter.id, activeChapterId: s.activeChapterId, from, current }, n)) return;
    announce([labels.chapterNormalizeGfmDone, gfmCounts(labels, n), ...(n.unresolved.length > 0 ? [gfmUnresolved(labels, n)] : [])].join(' '));
  };

  const startRename = () => {
    setDraft(chapter.title);
    setEditing(true);
  };
  const commitRename = () => {
    setEditing(false);
    const next = draft.trim();
    if (next && next !== chapter.title) dispatch({ type: 'RENAME_CHAPTER', payload: { id: chapter.id, title: next } });
  };

  // The list re-renders while pages are counted: count once per text.
  const headings = useMemo(() => h1Count(chapter.markdown), [chapter.markdown]);
  const words = useMemo(() => wordCount(chapter.markdown), [chapter.markdown]);
  // A Chinese, Japanese or Korean book counts characters (字数).
  // A book that names no language reads as the interface's.
  const cjk = useSandboxSelector((s) => isCjkLanguage(
    s.config.locale ?? s.config.bodyText?.hyphenation?.locale ?? defaultDocumentLocale(s.locale),
  ));
  const uiLocale = useSandboxSelector((s) => s.locale);
  const range = pages ? chapterPageLabels(pages) : null;
  const pagesText = range
    ? labels.chapterPages.replace('__from__', range.from).replace('__to__', range.to)
    : labels.chapterPagesUnknown;
  const numberText = number === null ? '–' : number === undefined ? '' : String(number);
  // The chapter style its front matter names (`chapterStyle:`), the one it
  // is set in (its own, else its part's), and the book's styles to choose
  // from.
  const styleId = useMemo(() => chapterStyleOf(chapter.markdown), [chapter.markdown]);
  const setIn = useMemo(() => chapterStyleIdOf(chapter.markdown, partStyle), [chapter.markdown, partStyle]);
  const styles = useSandboxSelector((s) => s.config.chapterStyles);
  const style = setIn ? styles?.find((st) => st.id === setIn) : undefined;
  const ofPart = !styleId && setIn ? style?.name ?? setIn : undefined;
  const setStyle = (id: string | undefined) => {
    const change = minimalChange(chapter.markdown, setChapterStyle(chapter.markdown, id));
    if (change) dispatch({ type: 'EDIT_CHAPTER_MARKDOWN', payload: { chapterId: chapter.id, changes: [change], baseLength: chapter.markdown.length } });
  };
  const subtitle = `${pagesText} · ${(cjk ? labels.chapterCharacters : labels.chapterWords).replace('__n__', formatNumber(words, uiLocale))}${setIn ? ` · ${style?.name ?? setIn}` : ''}`;

  const ask = (message: ReactNode, action: () => void, confirmLabel?: string) => {
    setConfirm({ message, action, ...(confirmLabel ? { confirmLabel } : {}) });
    // The menu has closed by now; anchor the confirmation to its button.
    openConfirmRef.current?.(menuButtonRef.current);
  };

  const title = editing ? (
    <input
      dir="auto"
      type="text"
      autoFocus
      value={draft}
      onChange={(e) => setDraft(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === 'Enter') { e.preventDefault(); commitRename(); }
        else if (e.key === 'Escape') { e.preventDefault(); setEditing(false); }
      }}
      onBlur={commitRename}
      aria-label={labels.chapterTitleLabel}
      className="min-w-0 w-full rounded border bg-transparent px-1.5 py-0.5 text-xs font-medium"
      style={{ borderColor: 'var(--rule)', color: 'var(--foreground)' }}
    />
  ) : (
    chapter.title
  );

  return (
    <li className="mb-0.5">
      {part && (
        <div
          className={cn('truncate px-1 pb-1 text-[10px] pt-large:text-[12px] font-semibold pt-caps tracking-wide', index === 0 ? 'pt-0.5' : 'pt-2')}
          style={{ color: 'var(--slate)' }}
          title={part}
        >
          {part}
        </div>
      )}
      <ListRow
        selected={isActive}
        className={cn(dragging && 'opacity-40')}
        onSelect={editing ? undefined : () => dispatch({ type: 'SET_ACTIVE_CHAPTER', payload: chapter.id })}
        onDoubleClick={editing ? undefined : startRename}
        ariaLabel={numberText ? `${numberText} ${chapter.title}` : chapter.title}
        handle={
          <button
            type="button"
            aria-label={labels.chapterDragHandle}
            title={labels.chapterDragHandle}
            className={cn(
              'flex h-full w-6 pt-large:w-11 shrink-0 cursor-grab touch-none items-center justify-center rounded border-0 bg-transparent p-0',
              'hover:text-(--foreground) focus-visible:outline-2 focus-visible:outline-offset-1 outline-(--brand-hover)',
              dragging && 'cursor-grabbing',
            )}
            style={{ color: 'var(--slate)' }}
            {...handleProps}
          >
            <GripVertical size={12} aria-hidden="true" />
          </button>
        }
        leading={number === undefined ? undefined : (
          // The chapter number alone marks the row (the selected one is
          // framed and set in gilt): large enough to span the title and its
          // page line, right-aligned in a slot wide enough for two digits.
          // An unnumbered chapter (the front matter) shows a dash.
          <span
            className="flex shrink-0 items-center justify-end self-stretch leading-none"
            style={{ width: 34, color: isActive ? 'var(--brand)' : 'var(--slate)', fontSize: 26, fontWeight: 300, fontVariantNumeric: 'tabular-nums', letterSpacing: '-0.02em' }}
          >
            {numberText}
          </span>
        )}
        title={title}
        subtitle={subtitle}
        actions={
          <ConfirmPopover message={confirm?.message ?? ''} onConfirm={() => confirm?.action()} {...(confirm?.confirmLabel ? { confirmLabel: confirm.confirmLabel } : {})}>
            {({ open }) => {
              openConfirmRef.current = open;
              return (
                <Menu
                  trigger={<IconButton ref={menuButtonRef} label={labels.rowMoreActions.replace('__name__', chapter.title)} icon={<MoreHorizontal size={13} />} tooltip={false} />}
                  onOpenChange={(open) => { if (open) readGfm(); }}
                >
                  <MenuItem icon={<Pencil size={13} />} onClick={startRename}>{labels.chapterRename}</MenuItem>
                  <MenuItem icon={<ArrowUp size={13} />} disabled={index === 0} onClick={() => dispatch({ type: 'MOVE_CHAPTER', payload: { id: chapter.id, to: index - 1 } })}>
                    {labels.chapterMoveUp}
                  </MenuItem>
                  <MenuItem icon={<ArrowDown size={13} />} disabled={index >= total - 1} onClick={() => dispatch({ type: 'MOVE_CHAPTER', payload: { id: chapter.id, to: index + 1 } })}>
                    {labels.chapterMoveDown}
                  </MenuItem>
                  {(styles?.length ?? 0) > 0 && (
                    <>
                      <MenuSeparator />
                      <MenuItem icon={styleId ? <span style={{ width: 13 }} /> : <Check size={13} />} onClick={() => setStyle(undefined)}>{ofPart ? labels.chapterStyleOfPart.replace('__name__', ofPart) : labels.chapterStyleNone}</MenuItem>
                      {styles!.map((st) => (
                        <MenuItem key={st.id} icon={st.id === styleId ? <Check size={13} /> : <span style={{ width: 13 }} />} onClick={() => setStyle(st.id)}>
                          {labels.chapterStyleUse.replace('__name__', st.name ?? st.id)}
                        </MenuItem>
                      ))}
                      {style && (
                        <MenuItem
                          icon={<Palette size={13} />}
                          onClick={() => {
                            dispatch({ type: 'SET_EDITING_CHAPTER_STYLE', payload: style.id });
                            dispatch({ type: 'SET_PANEL', payload: 'config' });
                          }}
                        >
                          {labels.chapterStyleEditThis}
                        </MenuItem>
                      )}
                    </>
                  )}
                  <MenuSeparator />
                  <MenuItem
                    icon={<Scissors size={13} />}
                    disabled={headings < 2}
                    onClick={() => ask(
                      labels.chapterSplitAtHeadingsConfirm.replace('__n__', String(headings)),
                      () => dispatch({ type: 'SPLIT_CHAPTER_AT_HEADINGS', payload: { id: chapter.id, newIds: Array.from({ length: headings - 1 }, () => generateChapterId()) } }),
                    )}
                  >
                    {labels.chapterSplitAtHeadings}
                  </MenuItem>
                  <MenuItem
                    icon={<Merge size={13} />}
                    disabled={index === 0}
                    onClick={() => ask(labels.chapterMergePreviousConfirm, () => dispatch({ type: 'MERGE_CHAPTER_WITH_PREVIOUS', payload: chapter.id }))}
                  >
                    {labels.chapterMergePrevious}
                  </MenuItem>
                  {/* GitHub-flavoured Markdown rewritten in Postext's own
                      syntax (#1950): offered when there is some to rewrite. */}
                  <MenuItem
                    icon={<Replace size={13} />}
                    disabled={!hasGfmToNormalize(gfm?.n ?? null)}
                    onClick={() => {
                      const n = gfm?.n ?? null;
                      if (!hasGfmToNormalize(n)) return;
                      ask(
                        <>
                          <span className="block">{labels.chapterNormalizeGfmConfirm}</span>
                          <span className="mt-1 block" style={{ fontVariantNumeric: 'tabular-nums' }}>{gfmCounts(labels, n)}</span>
                          {n.unresolved.length > 0 && <span className="mt-1 block">{gfmUnresolved(labels, n)}</span>}
                        </>,
                        normalize,
                        labels.chapterNormalizeGfmApply,
                      );
                    }}
                  >
                    {labels.chapterNormalizeGfm}
                  </MenuItem>
                  <MenuSeparator />
                  <MenuItem
                    icon={<Trash2 size={13} />}
                    destructive
                    disabled={total <= 1}
                    onClick={() => ask(labels.chapterDeleteConfirm.replace('__name__', chapter.title), () => dispatch({ type: 'REMOVE_CHAPTER', payload: chapter.id }))}
                  >
                    {total <= 1 ? labels.chapterDeleteLast : labels.chapterDelete}
                  </MenuItem>
                </Menu>
              );
            }}
          </ConfirmPopover>
        }
      />
    </li>
  );
}

/** What a normalisation rewrites, counted (#1950). */
function gfmCounts(labels: SandboxLabels, n: ChapterGfmNormalization): string {
  return labels.chapterNormalizeGfmCounts
    .replace('__tables__', String(n.tables))
    .replace('__images__', String(n.images))
    .replace('__links__', String(n.links));
}

/** The images whose address names no picture of the book: left as written. */
function gfmUnresolved(labels: SandboxLabels, n: ChapterGfmNormalization): string {
  return labels.chapterNormalizeGfmUnresolved.replace('__srcs__', n.unresolved.join(', '));
}
