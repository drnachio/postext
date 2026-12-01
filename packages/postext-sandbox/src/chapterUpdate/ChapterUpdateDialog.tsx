'use client';

// Chapters updated from a file (a `.postext` bundle, or a Markdown file):
// one row per chapter of the file, the chapter of the book it replaces
// (proposed by title, else by position; changeable), what replacing it
// changes and what to look at (references to resources nobody has,
// resources the old text used and the new one does not), and one Apply
// that writes the texts and their resources as one change Cmd/Ctrl+Z
// takes back. The book's design is never touched. Each chapter is judged
// against its base (./classify): what changed only outside is proposed,
// what is the same, changed only here, or clashes is left out (a clash
// with a warning and a way to replace it anyway), and the rows with
// nothing new fold away.

import { type ReactNode, type RefObject, useEffect, useId, useMemo, useRef, useState } from 'react';
import { Dialog } from '@base-ui/react/dialog';
import { AlertTriangle, Info, X } from 'lucide-react';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector, useSandboxStore } from '../context/SandboxContext.js';
import { getBlob } from '../storage/blobStore.js';
import { generateId } from '../storage/ids.js';
import type { SandboxLabels } from '../types/index.js';
import { Button, IconButton, Select, announce, usePortalContainer, type SelectOption } from '../ui/index.js';
import { POPUP_SURFACE, POPUP_Z_INDEX } from '../ui/layout/surface.js';
import { counted } from '../word/sandboxImport.js';
import { isolate } from '../word/WordImportDialog.js';
import {
  chapterUpdatePlan,
  planChanges,
  proposeTargets,
  summarizeUpdate,
  unchangedResources,
  writeChapterUpdate,
  type ChapterUpdateSource,
  type UpdateRowSummary,
  type UpdateTarget,
} from './chapterUpdate.js';
import { readChapterUpdate, storeUpdateBlobs, type ChapterUpdateFile } from './readUpdate.js';
import { chapterHash } from './chapterHash.js';
import { bookHashesOf, changeCounts, changeOf, preselectTargets, type BookHashes, type ChapterChange } from './classify.js';
import type { OriginNote } from './origin.js';

export type { ChapterUpdateFile } from './readUpdate.js';

/** `onApplied`: told once Apply has written the update (with whether it
 *  changed anything); closing without applying does not tell it. */
export function ChapterUpdateDialog({ file, onClose, onApplied }: { file: ChapterUpdateFile | null; onClose: () => void; onApplied?: (changed: boolean) => void }) {
  return (
    <Dialog.Root open={file !== null} onOpenChange={(next) => { if (!next) onClose(); }}>
      {file && <ChapterUpdatePopup file={file} onClose={onClose} onApplied={onApplied} />}
    </Dialog.Root>
  );
}

/** The file as read: its chapters and their fingerprints, the resources
 *  equal to the book's, the book's fingerprints, the chapter each row was
 *  paired with and the targets first proposed; or that it could not be
 *  read. */
type Loaded = {
  source: ChapterUpdateSource;
  unchanged: Set<string>;
  hashes: string[];
  bookHashes: BookHashes;
  paired: UpdateTarget[];
  targets: UpdateTarget[];
} | { error: true };

/** A target as a value of the select. */
const targetValue = (t: UpdateTarget): string => (t.kind === 'chapter' ? `c:${t.id}` : t.kind);
const targetOf = (value: string): UpdateTarget =>
  value.startsWith('c:') ? { kind: 'chapter', id: value.slice(2) } : value === 'append' ? { kind: 'append' } : { kind: 'skip' };

const WARN_COLOR = 'var(--pt-warning, #d97706)';

/** A list of resource ids in running text. */
const idList = (labels: SandboxLabels, ids: readonly string[]): string => ids.map((id) => isolate(id)).join(labels.frameStylesListSeparator);

/** What a row would do, as lines: the text, the resources, the warnings. */
export function rowLines(labels: SandboxLabels, row: UpdateRowSummary): { text: string; warn?: boolean }[] {
  if (row.target.kind === 'skip') return [{ text: labels.chapterUpdateSkipped }];
  if (row.duplicate) return [{ text: labels.chapterUpdateDuplicate, warn: true }];
  const out: { text: string; warn?: boolean }[] = [];
  if (row.target.kind === 'append') out.push({ text: counted(labels, 'chapterUpdateNewChapter', row.changedLines) });
  else if (!row.textChanged) out.push({ text: labels.chapterUpdateTextSame });
  else out.push({ text: counted(labels, 'chapterUpdateTextChanged', row.changedLines) });
  if (row.added.length > 0) out.push({ text: labels.chapterUpdateAdded.replace('__ids__', () => idList(labels, row.added)) });
  if (row.replaced.length > 0) out.push({ text: labels.chapterUpdateReplaced.replace('__ids__', () => idList(labels, row.replaced)) });
  if (row.unchanged.length > 0) out.push({ text: labels.chapterUpdateUnchanged.replace('__ids__', () => idList(labels, row.unchanged)) });
  if (row.missing.length > 0) out.push({ text: labels.chapterUpdateMissing.replace('__ids__', () => idList(labels, row.missing)), warn: true });
  if (row.unused.length > 0) out.push({ text: labels.chapterUpdateUnused.replace('__ids__', () => idList(labels, row.unused)), warn: true });
  return out;
}

function ChapterUpdatePopup({ file, onClose, onApplied }: { file: ChapterUpdateFile; onClose: () => void; onApplied?: ((changed: boolean) => void) | undefined }) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const store = useSandboxStore();
  const chapters = useSandboxSelector((s) => s.chapters);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  const markdown = useSandboxSelector((s) => s.markdown);
  const resources = useSandboxSelector((s) => s.resources);
  const container = usePortalContainer();
  const titleId = useId();
  const applyRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const [loaded, setLoaded] = useState<{ file: ChapterUpdateFile; loaded: Loaded } | null>(null);
  const [targets, setTargets] = useState<UpdateTarget[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [showSame, setShowSame] = useState(false);
  const locale = useSandboxSelector((s) => s.locale);

  // Read once, against the book as it stood when the file was picked: the
  // targets proposed, and which of the file's resources the book already
  // has as they are (their pictures compared byte for byte).
  useEffect(() => {
    let live = true;
    const s = store.getSnapshot();
    readChapterUpdate(file, { locale: s.locale, untitled: (n) => s.labels.chapterUntitled.replace('__n__', String(n)) })
      .then(async (source): Promise<Loaded> => {
        const unchanged = await unchangedResources(source, s, async (id) => (await getBlob(id))?.bytes ?? null);
        const hashes = await Promise.all(source.chapters.map((c) => chapterHash(c.markdown)));
        const bookHashes = await bookHashesOf(s);
        const paired = proposeTargets(source, s);
        return { source, unchanged, hashes, bookHashes, paired, targets: preselectTargets(paired, hashes, bookHashes, source.origin?.steady) };
      })
      .catch((err: unknown): Loaded => {
        console.error(err);
        return { error: true };
      })
      .then((next) => {
        if (!live) return;
        setLoaded({ file, loaded: next });
        setTargets('error' in next ? null : next.targets);
      });
    return () => {
      live = false;
    };
  }, [file, store]);

  const current = loaded?.file === file ? loaded.loaded : null;
  const book = useMemo(() => ({ chapters, activeChapterId, markdown, resources }), [chapters, activeChapterId, markdown, resources]);
  const rows = useMemo(
    () => (current && !('error' in current) && targets ? summarizeUpdate(current.source, targets, book, current.unchanged) : null),
    [current, targets, book],
  );

  if (current === null) {
    return (
      <Shell titleId={titleId} container={container} initialFocus={cancelRef} labels={labels} onClose={onClose}>
        <p role="status" className="m-0 text-xs">{labels.chapterUpdateReading.replace('__file__', () => isolate(file.name))}</p>
        <div className="flex justify-end">
          <Button ref={cancelRef} variant="outline" size="sm" onClick={onClose}>{labels.wordCancel}</Button>
        </div>
      </Shell>
    );
  }
  if ('error' in current || !targets || !rows) {
    return (
      <Shell titleId={titleId} container={container} initialFocus={cancelRef} labels={labels} onClose={onClose}>
        <p role="alert" className="m-0 text-xs">{labels.chapterUpdateFailed.replace('__file__', () => isolate(file.name))}</p>
        <div className="flex justify-end">
          <Button ref={cancelRef} variant="primary" size="sm" onClick={onClose}>{labels.wordExportClose}</Button>
        </div>
      </Shell>
    );
  }
  const { source, unchanged, hashes, bookHashes, paired } = current;
  const plan = chapterUpdatePlan(source, targets, book, unchanged, hashes);
  const steady = source.origin?.steady;
  const changesOf = source.chapters.map((_, i) => changeOf(targets[i] ?? { kind: 'skip' }, paired[i] ?? { kind: 'skip' }, hashes[i] ?? '', bookHashes, steady));
  // Nothing new comes for these (as first judged): folded unless asked.
  const folded = source.chapters.map((_, i) => {
    const first = changeOf(paired[i] ?? { kind: 'skip' }, paired[i] ?? { kind: 'skip' }, hashes[i] ?? '', bookHashes, steady);
    return first === 'same' || first === 'here';
  });
  const foldedCount = folded.filter(Boolean).length;
  const counts = changeCounts(changesOf);
  const changes = planChanges(plan);

  const options: SelectOption[] = [
    ...chapters.map((c, i) => ({ value: `c:${c.id}`, label: labels.wordEditsChapter.replace('__n__', String(i + 1)).replace('__title__', () => c.title) })),
    { value: 'append', label: labels.chapterUpdateAppend },
    { value: 'skip', label: labels.chapterUpdateSkip },
  ];

  const apply = async () => {
    if (busy) return;
    setBusy(true);
    try {
      // The pictures first; then the plan made again against the book as
      // it is now, so a chapter typed in meanwhile is replaced from what
      // it holds now.
      await storeUpdateBlobs(plan.blobs);
      const s = store.getSnapshot();
      const written = writeChapterUpdate(dispatch, store.history, s, chapterUpdatePlan(source, targets, s, unchanged, hashes), () => generateId('chapter'));
      const any = written.chapters.length + written.appended.length + written.resources.length > 0;
      announce(any ? labels.chapterUpdateDone.replace('__file__', () => isolate(file.name)) : labels.chapterUpdateNone);
      onApplied?.(any);
    } catch (err) {
      console.error(err);
      announce(labels.chapterUpdateFailed.replace('__file__', () => isolate(file.name)));
    }
    onClose();
  };

  return (
    <Shell titleId={titleId} container={container} initialFocus={changes ? applyRef : cancelRef} labels={labels} onClose={onClose}>
      <Dialog.Description className="text-xs text-(--slate)" style={{ margin: 0 }}>
        {labels.chapterUpdateIntro.replace('__file__', () => isolate(file.name))}
      </Dialog.Description>
      {source.origin && <p className="m-0 text-xs text-(--slate)" data-testid="chapter-update-origin">{originLine(labels, source.origin, locale)}</p>}
      <p className="m-0 text-xs font-semibold" data-testid="chapter-update-summary">{summaryLine(labels, counts)}</p>
      <ol className="m-0 flex list-none flex-col p-0">
        {source.chapters.map((c, i) => (folded[i] && !showSame ? null : (
          <Row
            key={i}
            title={c.title}
            row={rows[i]!}
            change={changesOf[i] ?? null}
            value={targetValue(targets[i] ?? { kind: 'skip' })}
            options={options}
            labels={labels}
            onChange={(value) => setTargets((ts) => (ts ? ts.map((t, k) => (k === i ? targetOf(value) : t)) : ts))}
            onReplaceAnyway={() => setTargets((ts) => (ts ? ts.map((t, k) => (k === i ? paired[i] ?? t : t)) : ts))}
          />
        )))}
      </ol>
      {foldedCount > 0 && (
        <div>
          <Button variant="outline" size="sm" aria-expanded={showSame} onClick={() => setShowSame((v) => !v)}>
            {showSame ? labels.chapterUpdateHideSame : counted(labels, 'chapterUpdateShowSame', foldedCount)}
          </Button>
        </div>
      )}
      {changes
        ? <p className="m-0 text-xs text-(--slate)">{labels.chapterUpdateUndoHint}</p>
        : counts.changed === 0 && <p className="m-0 text-xs">{labels.chapterUpdateNone}</p>}
      <div className="flex flex-wrap items-center justify-end gap-2">
        <Button ref={cancelRef} variant="outline" size="sm" onClick={onClose}>{labels.wordCancel}</Button>
        <Button ref={applyRef} variant="primary" size="sm" onClick={() => void apply()} disabled={!changes || busy}>{labels.chapterUpdateApply}</Button>
      </div>
    </Shell>
  );
}

/** Where the file says it comes from: its tool (and who), and when. */
export function originLine(labels: SandboxLabels, origin: OriginNote, locale: string): string {
  const tool = origin.by ? `${origin.tool} (${origin.by})` : origin.tool;
  let date = '';
  if (origin.at) {
    try {
      date = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }).format(origin.at);
    } catch {
      date = origin.at.toISOString();
    }
  }
  return date
    ? labels.chapterUpdateFrom.replace('__tool__', () => isolate(tool)).replace('__date__', () => date)
    : labels.chapterUpdateFromTool.replace('__tool__', () => isolate(tool));
}

/** «3 of 24 chapters have changed · 1 clash». */
export function summaryLine(labels: SandboxLabels, counts: { changed: number; total: number; clashes: number }): string {
  const changed = counted(labels, 'chapterUpdateSummary', counts.changed).replace('__total__', String(counts.total));
  return counts.clashes > 0 ? `${changed} · ${counted(labels, 'chapterUpdateClashes', counts.clashes)}` : changed;
}

/** What a row's state says, before what it does: the outside, here and
 *  clash states always; the same text when it is left out for it. */
export function changeLine(labels: SandboxLabels, change: ChapterChange | null, skipped: boolean): { text: string; warn?: boolean } | null {
  switch (change) {
    case 'outside': return { text: labels.chapterUpdateChangedOutside };
    case 'here': return { text: labels.chapterUpdateChangedHere };
    case 'clash': return { text: labels.chapterUpdateClash, warn: true };
    case 'same': return skipped ? { text: labels.chapterUpdateTextSame } : null;
    default: return null;
  }
}

function Row({ title, row, change, value, options, labels, onChange, onReplaceAnyway }: {
  title: string;
  row: UpdateRowSummary;
  change: ChapterChange | null;
  value: string;
  options: SelectOption[];
  labels: SandboxLabels;
  onChange: (value: string) => void;
  onReplaceAnyway: () => void;
}) {
  const skipped = row.target.kind === 'skip';
  const state = changeLine(labels, change, skipped);
  const lines = [...(state ? [state] : []), ...rowLines(labels, row)];
  return (
    <li data-change={change ?? undefined} className="flex flex-col gap-1.5 border-t border-(--pt-control-border) py-2.5 text-xs">
      <span className="text-[13px] font-semibold" style={{ overflowWrap: 'anywhere' }}>{isolate(title)}</span>
      <span className="flex flex-wrap items-center gap-2">
        <span className="text-(--slate)" aria-hidden="true">{labels.chapterUpdateTarget}</span>
        <Select
          size="sm"
          value={value}
          onValueChange={onChange}
          options={options}
          ariaLabel={labels.chapterUpdateTargetFor.replace('__title__', () => title)}
          className="min-w-[200px] flex-1"
        />
      </span>
      <ul className="m-0 flex list-none flex-col gap-0.5 p-0">
        {lines.map((line, k) => (
          <li key={k} className="flex items-start gap-2" style={{ overflowWrap: 'anywhere' }}>
            {line.warn
              ? <AlertTriangle size={13} aria-hidden="true" className="mt-0.5 shrink-0" style={{ color: WARN_COLOR }} />
              : <Info size={13} aria-hidden="true" className="mt-0.5 shrink-0 text-(--slate)" />}
            <span>{line.text}</span>
          </li>
        ))}
      </ul>
      {change === 'clash' && skipped && (
        <span>
          <Button variant="outline" size="sm" onClick={onReplaceAnyway}>{labels.chapterUpdateReplaceAnyway}</Button>
        </span>
      )}
    </li>
  );
}

function Shell({ titleId, container, initialFocus, labels, onClose, children }: {
  titleId: string;
  container: ReturnType<typeof usePortalContainer>;
  initialFocus: RefObject<HTMLButtonElement | null>;
  labels: SandboxLabels;
  onClose: () => void;
  children: ReactNode;
}) {
  return (
    <Dialog.Portal container={container}>
      <Dialog.Backdrop className="fixed inset-0" style={{ zIndex: POPUP_Z_INDEX, backgroundColor: 'rgba(0, 0, 0, 0.4)' }} />
      <Dialog.Popup
        data-postext-popup=""
        data-testid="chapter-update-dialog"
        aria-labelledby={titleId}
        initialFocus={initialFocus}
        className="fixed left-1/2 top-1/2 flex max-h-[calc(100dvh-16px)] -translate-x-1/2 -translate-y-1/2 flex-col gap-3 overflow-y-auto"
        style={{ ...POPUP_SURFACE, zIndex: POPUP_Z_INDEX, width: 'min(640px, calc(100vw - 16px))', padding: 16, fontSize: 13, lineHeight: '19px' }}
      >
        <div className="flex items-start justify-between gap-2">
          <Dialog.Title id={titleId} style={{ fontSize: 15, lineHeight: '20px', fontWeight: 600, margin: '10px 0 0' }}>
            {labels.chapterUpdate}
          </Dialog.Title>
          <IconButton label={labels.wordCancel} icon={<X size={14} aria-hidden="true" />} onClick={onClose} />
        </div>
        {children}
      </Dialog.Popup>
    </Dialog.Portal>
  );
}
