'use client';

// "Import chapters" (the Chapters panel's book menu, the Text panel): the
// chapters of the files picked — .postext books, a part of this book made or
// edited apart, and loose Markdown chapters — each with what becomes of it:
// added at its number, put in place of the book's chapter with that number,
// or left out. A chapter with no number (a cover, a prologue, a
// bibliography) goes where its place in its file says, or in place of the
// book's chapter of the same title, and can be moved. The resources named as
// ones the book keeps using are listed with the name each takes. Nothing
// changes until the dialog's button. The plan is postext's (`planPartJoin`,
// the one `postext join` follows); presets/partBundle.ts applies it.

import { type ReactNode, type RefObject, useEffect, useId, useMemo, useRef, useState } from 'react';
import { Dialog } from '@base-ui/react/dialog';
import { AlertTriangle, X } from '../icons/index.js';
import { bookNumbers, choiceProblems, partChapters, planPartJoin, proposeChoices, renameProblems, replacedChapter, resourceClashes, type PartAction, type PartChoice, type PartProblem } from 'postext/bundle';
import { useSandboxDispatch, useSandboxLabels, useSandboxStore } from '../context/SandboxContext.js';
import type { SandboxLabels } from '../types/index.js';
import { Button, IconButton, announce, usePortalContainer } from '../ui/index.js';
import { POPUP_SURFACE, POPUP_Z_INDEX } from '../ui/layout/surface.js';
import { isolate } from '../word/WordImportDialog.js';
import { joinPart, openBook, partSide } from './partBundle.js';
import { readPartFiles, type GatheredPart, type PartImportFile } from './partFiles.js';

export type { PartImportFile } from './partFiles.js';
export { PART_IMPORT_ACCEPT } from './partFiles.js';

/** The picked files, read as an `<input type="file" multiple>` gives them. */
export async function pickedFiles(list: FileList | null | undefined): Promise<PartImportFile[]> {
  return Promise.all([...(list ?? [])].map(async (f) => ({ name: f.name, bytes: new Uint8Array(await f.arrayBuffer()) })));
}

export function PartImportDialog({ files, onClose }: { files: readonly PartImportFile[] | null; onClose: () => void }) {
  return (
    <Dialog.Root open={files !== null && files.length > 0} onOpenChange={(next) => { if (!next) onClose(); }}>
      {files && files.length > 0 && <PartImportPopup files={files} onClose={onClose} />}
    </Dialog.Root>
  );
}

const WARNING = 'var(--pt-warning, #d97706)';

function problemText(labels: SandboxLabels, problem: PartProblem, n: number): string {
  if (problem === 'noSuchChapter') return labels.partImportNoSuchChapter.replace('__n__', String(n));
  if (problem === 'sameNumber') return labels.partImportSameNumber.replace('__n__', String(n));
  if (problem === 'unnumbered') return labels.partImportUnnumbered;
  if (problem === 'samePlace') return labels.partImportSamePlace;
  return labels.partImportBadNumber;
}

function PartImportPopup({ files, onClose }: { files: readonly PartImportFile[]; onClose: () => void }) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const store = useSandboxStore();
  const container = usePortalContainer();
  const titleId = useId();
  const applyRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const [part, setPart] = useState<{ files: readonly PartImportFile[]; part: GatheredPart | null; failed: string[] } | null>(null);
  const [choices, setChoices] = useState<PartChoice[]>([]);
  const [renames, setRenames] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    readPartFiles(files, store.getSnapshot(), (n) => labels.chapterUntitled.replace('__n__', String(n)))
      .then(({ part: loaded, failed }) => {
        if (!live) return;
        setPart({ files, part: loaded, failed });
        if (loaded) setChoices(proposeChoices(openBook(store.getSnapshot()), partSide(loaded), { placeUnnumbered: true }));
        setRenames({});
      })
      .catch((err: unknown) => {
        console.error(err);
        if (live) setPart({ files, part: null, failed: files.map((f) => f.name) });
      });
    return () => {
      live = false;
    };
  }, [files, store, labels]);

  const loaded = part?.files === files ? part.part : null;
  const names = files.map((f) => isolate(f.name)).join(', ');
  const book = openBook(store.getSnapshot());
  const side = useMemo(() => (loaded ? partSide(loaded) : null), [loaded]);
  const info = useMemo(() => (side ? partChapters(side) : []), [side]);
  const ready = side !== null && choices.length === info.length;
  const clashes = ready ? resourceClashes(book, side, choices) : [];
  const problems = ready ? choiceProblems(book, side, choices) : [];
  const nameOf = (id: string, proposed: string) => renames[id] ?? proposed;
  // A new name must be an id every reference reads, free in the book and the part.
  const badNames = ready ? renameProblems(book, side, choices, renames) : [];
  const fontsAdded = ready && problems.length === 0 && badNames.length === 0 ? planPartJoin(book, side, choices, renames).fontsAdded : [];
  const chosen = choices.filter((c) => c.action !== 'skip').length;
  // The book's chapters with no number: the ones a chapter with none can replace.
  const unnumbered = bookNumbers(book).map((n) => n === null);

  if (part === null || part.files !== files) {
    return (
      <Shell titleId={titleId} container={container} initialFocus={cancelRef} labels={labels} onClose={onClose}>
        <p role="status" className="m-0 text-xs">{labels.partImportReading.replace('__file__', names)}</p>
        <div className="flex justify-end"><Button ref={cancelRef} variant="outline" size="sm" onClick={onClose}>{labels.wordCancel}</Button></div>
      </Shell>
    );
  }
  if (!loaded) {
    return (
      <Shell titleId={titleId} container={container} initialFocus={cancelRef} labels={labels} onClose={onClose}>
        <p role="alert" className="m-0 text-xs">{labels.partImportFailed.replace('__file__', part.failed.map(isolate).join(', ') || names)}</p>
        <div className="flex justify-end"><Button ref={cancelRef} variant="primary" size="sm" onClick={onClose}>{labels.wordExportClose}</Button></div>
      </Shell>
    );
  }

  const setChoice = (i: number, next: Partial<PartChoice>) => setChoices((all) => all.map((c, k) => (k === i ? { ...c, ...next } : c)));
  const apply = async () => {
    setBusy(true);
    try {
      await joinPart(store.getSnapshot(), loaded, choices, renames, dispatch);
      announce(labels.partImportDone.replace('__file__', names));
    } catch (err) {
      console.error(err);
      announce(labels.partImportFailed.replace('__file__', names));
    }
    setBusy(false);
    onClose();
  };

  return (
    <Shell titleId={titleId} container={container} initialFocus={applyRef} labels={labels} onClose={onClose}>
      <Dialog.Description className="text-xs text-(--slate)" style={{ margin: 0 }}>
        {labels.partImportIntro.replace('__file__', names)}
      </Dialog.Description>
      {part.failed.length > 0 && (
        <p role="alert" className="m-0 flex items-start gap-1 text-xs">
          <AlertTriangle size={13} aria-hidden="true" className="mt-0.5 shrink-0" style={{ color: WARNING }} />
          {labels.partImportFailed.replace('__file__', part.failed.map(isolate).join(', '))}
        </p>
      )}
      <ul className="m-0 flex list-none flex-col p-0">
        {info.map((c, i) => {
          const choice = choices[i] ?? { action: 'skip' as PartAction, number: c.number ?? 1 };
          const at = replacedChapter(book, choice);
          // A chapter with no number is placed by position, among the book's chapters.
          const placed = c.number === null && choice.at !== undefined;
          const source = files.length > 1 ? loaded.sources[i] : undefined;
          const problem = problems.find((p) => p.chapter === i);
          const rowId = `${titleId}-${i}`;
          return (
            <li key={i} className="flex flex-col gap-1 border-b border-(--pt-control-border) py-2 text-xs last:border-b-0">
              <span id={rowId} className="font-semibold" style={{ overflowWrap: 'anywhere' }}>
                {c.number === null
                  ? labels.partImportNoNumber.replace('__title__', isolate(c.title))
                  : labels.partImportChapter.replace('__n__', String(c.number)).replace('__title__', isolate(c.title))}
              </span>
              {source && <span className="text-(--slate)" style={{ overflowWrap: 'anywhere' }}>{labels.partImportFrom.replace('__file__', isolate(source))}</span>}
              <span className="flex flex-wrap items-center gap-2">
                <select
                  aria-label={labels.partImportWhat.replace('__title__', isolate(c.title))}
                  value={choice.action}
                  onChange={(e) => {
                    const action = e.target.value as PartAction;
                    if (!placed) return setChoice(i, { action });
                    // In place of: an unnumbered chapter of the book, the one it was after when that is one.
                    const at = choice.at!;
                    const free = (k: number) => k >= 0 && unnumbered[k] === true;
                    const firstFree = unnumbered.findIndex((u) => u);
                    setChoice(i, { action, at: action === 'replace' ? (free(at) ? at : firstFree) : Math.max(-1, at) });
                  }}
                  className="rounded border border-(--pt-control-border) bg-(--pt-control-bg) px-1 py-0.5 text-xs"
                >
                  <option value="add">{placed ? labels.partImportAddAt : labels.partImportAdd}</option>
                  {(!placed || unnumbered.some((u) => u)) && <option value="replace">{labels.partImportReplace}</option>}
                  <option value="skip">{labels.partImportSkip}</option>
                </select>
                {placed && choice.action !== 'skip' && (
                  <select
                    aria-label={labels.partImportWhere.replace('__title__', isolate(c.title))}
                    value={String(choice.at)}
                    onChange={(e) => setChoice(i, { at: Number(e.target.value) })}
                    className="max-w-full rounded border border-(--pt-control-border) bg-(--pt-control-bg) px-1 py-0.5 text-xs"
                  >
                    {choice.action === 'add' && <option value="-1">{labels.partImportAtStart}</option>}
                    {book.chapters.map((b, k) => (choice.action === 'add' || unnumbered[k]) && (
                      <option key={k} value={String(k)}>
                        {(choice.action === 'add' ? labels.partImportAfter : labels.partImportInPlaceOf).replace('__title__', isolate(b.title))}
                      </option>
                    ))}
                  </select>
                )}
                {!placed && choice.action !== 'skip' && (
                  <label className="flex items-center gap-1">
                    {labels.partImportNumber}
                    <input
                      type="number"
                      min={1}
                      step={1}
                      value={Number.isFinite(choice.number) ? choice.number : ''}
                      onChange={(e) => setChoice(i, { number: Math.floor(Number(e.target.value)) })}
                      className="w-16 rounded border border-(--pt-control-border) bg-(--pt-control-bg) px-1 py-0.5 text-xs"
                    />
                  </label>
                )}
                {!placed && at >= 0 && <span className="text-(--slate)">{labels.partImportInPlaceOf.replace('__title__', isolate(book.chapters[at]!.title))}</span>}
              </span>
              {problem && (
                <span role="alert" className="flex items-start gap-1">
                  <AlertTriangle size={13} aria-hidden="true" className="mt-0.5 shrink-0" style={{ color: WARNING }} />
                  {problemText(labels, problem.problem, choice.number)}
                </span>
              )}
            </li>
          );
        })}
      </ul>
      {clashes.length > 0 && (
        <section className="flex flex-col gap-1 text-xs">
          <h3 className="m-0 text-[13px] font-semibold">{labels.partImportClashes}</h3>
          <p className="m-0 text-(--slate)">{labels.partImportClashesHint}</p>
          {clashes.map((c) => (
            <label key={c.id} className="flex flex-wrap items-center gap-2">
              <code>{isolate(c.id)}</code>
              <span aria-hidden="true">→</span>
              <input
                aria-label={labels.partImportNewName.replace('__id__', isolate(c.id))}
                aria-invalid={badNames.includes(c.id)}
                value={nameOf(c.id, c.rename)}
                onChange={(e) => setRenames((all) => ({ ...all, [c.id]: e.target.value.trim() }))}
                className="rounded border border-(--pt-control-border) bg-(--pt-control-bg) px-1 py-0.5 text-xs"
              />
              {badNames.includes(c.id) && <span role="alert">{labels.partImportBadName}</span>}
            </label>
          ))}
        </section>
      )}
      {fontsAdded.length > 0 && <p className="m-0 text-xs">{labels.partImportFonts.replace('__fonts__', fontsAdded.map(isolate).join(', '))}</p>}
      <p className="m-0 text-xs text-(--slate)">{labels.partImportDesignKept}</p>
      <div className="flex flex-wrap items-center justify-end gap-2">
        <Button ref={cancelRef} variant="outline" size="sm" onClick={onClose}>{labels.wordCancel}</Button>
        <Button ref={applyRef} variant="primary" size="sm" onClick={() => void apply()} disabled={busy || chosen === 0 || problems.length > 0 || badNames.length > 0}>
          {labels.partImportApply}
        </Button>
      </div>
    </Shell>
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
        data-testid="part-import-dialog"
        aria-labelledby={titleId}
        initialFocus={initialFocus}
        className="fixed left-1/2 top-1/2 flex max-h-[calc(100dvh-16px)] -translate-x-1/2 -translate-y-1/2 flex-col gap-3 overflow-y-auto"
        style={{ ...POPUP_SURFACE, zIndex: POPUP_Z_INDEX, width: 'min(560px, calc(100vw - 16px))', padding: 16, fontSize: 13, lineHeight: '19px' }}
      >
        <div className="flex items-start justify-between gap-2">
          <Dialog.Title id={titleId} style={{ fontSize: 15, lineHeight: '20px', fontWeight: 600, margin: '10px 0 0' }}>
            {labels.partImportTitle}
          </Dialog.Title>
          <IconButton label={labels.wordCancel} icon={<X size={14} aria-hidden="true" />} onClick={onClose} />
        </div>
        {children}
      </Dialog.Popup>
    </Dialog.Portal>
  );
}
