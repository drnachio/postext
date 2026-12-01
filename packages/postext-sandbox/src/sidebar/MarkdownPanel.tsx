'use client';

import { useRef, useState } from 'react';
import { BookDown, BookPlus, ClipboardCheck, Download, FileInput, FileOutput, FileStack, Upload, RotateCcw, Search } from 'lucide-react';
import { MarkdownEditor } from '../editor/MarkdownEditor.js';
import { FindBar } from '../editor/find/FindBar.js';
import { closeFind, openFind, searchableSelection, useFindState } from '../editor/find/findStore.js';
import { ChapterSwitcher } from '../editor/ChapterSwitcher.js';
import { useSandbox, useSandboxPresets, useSandboxProjects } from '../context/SandboxContext.js';
import { canTakeOut } from '../storage/takeOut.js';
import { exportMarkdownFile, importMarkdownFile } from '../storage/persistence.js';
import { slugify } from '../panels/resources/slugify.js';
import { ConfirmPopover, IconButton, PanelHeader, announce } from '../ui/index.js';
import { DocxReadError, readDocx } from 'postext/word';
import { WordImportDialog, isolate, type WordImportFile } from '../word/WordImportDialog.js';
import { WordExportDialog } from '../word/WordExportDialog.js';
import { IdmlExportDialog } from '../idml/IdmlExportDialog.js';
import { WordEditsDialog, type WordEditsFile } from '../word/WordEditsDialog.js';
import { isWordExport } from '../word/wordEdits.js';
import { ChapterUpdateDialog, type ChapterUpdateFile } from '../chapterUpdate/ChapterUpdateDialog.js';
import { CHAPTER_UPDATE_ACCEPT } from '../chapterUpdate/readUpdate.js';
import { reviewToggleable, setReviewMode, useReviewMode } from '../review/reviewStore.js';
import { ReviewPane } from '../review/ReviewPane.js';
import { PartImportDialog, type PartImportFile } from '../presets/PartImportDialog.js';

interface MarkdownPanelProps {
  isDark?: boolean;
}

export function MarkdownPanel({ isDark }: MarkdownPanelProps) {
  const { state, dispatch } = useSandbox();
  const { reload } = useSandboxPresets();
  const { hasResetBaseline, projects, activeProjectId } = useSandboxProjects();
  const importRef = useRef<HTMLInputElement>(null);
  const wordRef = useRef<HTMLInputElement>(null);
  const updateRef = useRef<HTMLInputElement>(null);
  const [updateFile, setUpdateFile] = useState<ChapterUpdateFile | null>(null);
  const partRef = useRef<HTMLInputElement>(null);
  const [partFile, setPartFile] = useState<PartImportFile | null>(null);
  const [wordFile, setWordFile] = useState<WordImportFile | null>(null);
  const [wordEdits, setWordEdits] = useState<WordEditsFile | null>(null);
  const [wordExportOpen, setWordExportOpen] = useState(false);
  const [idmlExportOpen, setIdmlExportOpen] = useState(false);
  const activeName = projects.find((p) => p.id === activeProjectId)?.name ?? '';
  // The Word file is named after the book: the project, or the sample.
  const bookTitle = activeName || (state.presetSummaries.find((p) => p.id === state.activePresetId)?.name ?? '');
  const chapterIndex = Math.max(0, state.chapters.findIndex((c) => c.id === state.activeChapterId));
  const chapter = state.chapters[chapterIndex];
  const multiChapter = state.chapters.length > 1;
  const findOpen = useFindState().open;
  // A book opened from a server to review: the text is read only, and
  // the suggestions are listed under the editor.
  const review = useReviewMode();
  // A book that may not leave the tab (storage/takeOut.ts) is not
  // downloaded, chapter by chapter either.
  const takeOut = canTakeOut(state.activeProjectId);
  // A proofreader or a reader reviews the book here: it is not theirs to
  // take out for Word or InDesign.
  const canExport = takeOut && !(review.on && (review.link?.role === 'correccion' || review.link?.role === 'lectura'));

  // Import/export act on the active chapter; the whole book travels as a
  // `.postext` bundle from the Projects panel.
  const handleImport = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const markdown = await importMarkdownFile(file);
      dispatch({ type: 'SET_MARKDOWN', payload: markdown });
      announce(state.labels.importFileDone.replace('__file__', file.name));
    } catch {
      // Said in words, with what to try instead (WCAG 3.3.1, 3.3.3).
      announce(state.labels.importFileFailed.replace('__file__', file.name));
    }
    e.target.value = '';
  };

  // A Word manuscript opens the mapping dialog; a document the Sandbox
  // exported (it carries the export map, #1397, or came back from Google
  // Docs with its marks and without the map, #1458) opens the review of
  // the changes made in it. Nothing changes until the dialog's button.
  const handleWordImport = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      if (isWordExport(bytes)) {
        setWordEdits({ name: file.name, bytes });
        return;
      }
      setWordFile({ name: file.name, doc: readDocx(bytes) });
    } catch (err) {
      if (!(err instanceof DocxReadError)) console.error(err);
      announce(state.labels.wordImportFailed.replace('__file__', isolate(file.name)));
    }
  };

  // Chapters of the book replaced from a newer `.postext` (or a Markdown
  // file) of the same book; the dialog pairs and reviews them first.
  const handleChapterUpdate = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      setUpdateFile({ name: file.name, bytes: new Uint8Array(await file.arrayBuffer()) });
    } catch {
      announce(state.labels.chapterUpdateFailed.replace('__file__', isolate(file.name)));
    }
  };

  // Chapters of another .postext (a part of this book made apart) open the
  // dialog that says where each one goes; nothing changes until its button.
  const handlePartImport = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    setPartFile({ name: file.name, bytes: new Uint8Array(await file.arrayBuffer()) });
  };

  const exportName = () => {
    const base = slugify(activeName) || 'document';
    if (!multiChapter || !chapter) return `${base}.md`;
    const nn = String(chapterIndex + 1).padStart(2, '0');
    return `${base}-${nn}-${slugify(chapter.title) || 'chapter'}.md`;
  };

  // Reset restores the active preset's document (every chapter) and
  // replaces the whole resource set with the resources it references.
  const handleReset = () => {
    void reload('document');
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column' as const, height: '100%', minHeight: 0, overflow: 'hidden' }}>
      <PanelHeader
        title={<ChapterSwitcher />}
        actions={
          <>
            <IconButton
              label={state.labels.findOpen}
              icon={<Search size={14} />}
              active={findOpen}
              onClick={() => {
                if (findOpen) closeFind();
                else openFind({ query: searchableSelection(state.markdown.slice(state.selection.from, state.selection.to)) });
              }}
            />
            {reviewToggleable(review.link) && review.localId && (
              <IconButton
                label={state.labels.reviewMode}
                icon={<ClipboardCheck size={14} />}
                active={review.on}
                aria-pressed={review.on}
                onClick={() => setReviewMode(review.localId!, !review.on)}
              />
            )}
            {!review.on && hasResetBaseline && (
              <ConfirmPopover message={state.labels.resetMarkdownConfirm} onConfirm={handleReset}>
                {({ open }) => (
                  <IconButton label={state.labels.reset} icon={<RotateCcw size={14} />} onClick={open} />
                )}
              </ConfirmPopover>
            )}
            {takeOut && (
              <IconButton
                label={multiChapter ? state.labels.exportFileChapter : state.labels.exportFile}
                icon={<Download size={14} />}
                onClick={() => exportMarkdownFile(state.markdown, exportName())}
              />
            )}
            {/* Replacing the text asks first (WCAG 3.3.6): the chapter's
                current text is lost unless it was downloaded. */}
            {!review.on && (<>
            <ConfirmPopover
              message={state.labels.importFileConfirm}
              confirmLabel={state.labels.importFileConfirmAction}
              onConfirm={() => importRef.current?.click()}
            >
              {({ open }) => (
                <IconButton
                  label={multiChapter ? state.labels.importFileChapter : state.labels.importFile}
                  icon={<Upload size={14} />}
                  onClick={open}
                />
              )}
            </ConfirmPopover>
            <input
              ref={importRef}
              type="file"
              accept=".md,.markdown,text/markdown"
              onChange={handleImport}
              className="hidden"
              aria-hidden="true"
            />
            <IconButton label={state.labels.wordImport} icon={<FileInput size={14} />} onClick={() => wordRef.current?.click()} />
            {/* Chapters brought up to date from a newer file of the book,
                its design left as it is. */}
            <IconButton label={state.labels.chapterUpdate} icon={<FileStack size={14} />} onClick={() => updateRef.current?.click()} />
            <input
              ref={updateRef}
              type="file"
              accept={CHAPTER_UPDATE_ACCEPT}
              onChange={handleChapterUpdate}
              className="hidden"
              aria-hidden="true"
            />
            <IconButton label={state.labels.partImport} icon={<BookPlus size={14} />} onClick={() => partRef.current?.click()} />
            <input
              ref={partRef}
              type="file"
              accept=".postext,application/zip"
              onChange={(e) => void handlePartImport(e)}
              className="hidden"
              aria-hidden="true"
            />
            </>)}
            {canExport && <IconButton label={state.labels.wordExport} icon={<FileOutput size={14} />} onClick={() => setWordExportOpen(true)} />}
            {/* The whole book for InDesign (#1491), laid out as the PDF is. */}
            {canExport && <IconButton label={state.labels.idmlExport} icon={<BookDown size={14} />} onClick={() => setIdmlExportOpen(true)} />}
            <input
              ref={wordRef}
              type="file"
              accept=".docx,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
              onChange={handleWordImport}
              className="hidden"
              aria-hidden="true"
            />
          </>
        }
      />
      {/* Outside the keyed editor: it stays (and keeps the focus) while
          going to a match in another chapter switches the editor. */}
      <FindBar />
      <div style={{ flex: '1 1 0%', minHeight: 0, display: 'flex', flexDirection: 'column' as const }}>
        {/* Keyed by chapter: each chapter gets its own CodeMirror instance,
            undo history and caret (persisted per id in the store). */}
        <MarkdownEditor key={state.activeChapterId} isDark={isDark} />
      </div>
      {review.on && review.link && <ReviewPane link={review.link} />}
      <WordImportDialog file={wordFile} onClose={() => setWordFile(null)} />
      <WordEditsDialog file={wordEdits} onClose={() => setWordEdits(null)} />
      <ChapterUpdateDialog file={updateFile} onClose={() => setUpdateFile(null)} />
      <PartImportDialog file={partFile} onClose={() => setPartFile(null)} />
      <WordExportDialog open={wordExportOpen} onClose={() => setWordExportOpen(false)} bookTitle={bookTitle} />
      <IdmlExportDialog open={idmlExportOpen} onClose={() => setIdmlExportOpen(false)} bookTitle={bookTitle} />
    </div>
  );
}
