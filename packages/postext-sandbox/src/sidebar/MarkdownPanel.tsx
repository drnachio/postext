'use client';

import { useRef, useState } from 'react';
import { BookDown, BookPlus, Download, FileInput, FileOutput, MoreHorizontal, Upload, RotateCcw, Search, Newspaper } from '../icons/index.js';
import { MarkdownEditor } from '../editor/MarkdownEditor.js';
import { FindBar } from '../editor/find/FindBar.js';
import { closeFind, openFind, searchableSelection, useFindState } from '../editor/find/findStore.js';
import { ChapterSwitcher } from '../editor/ChapterSwitcher.js';
import { useSandbox, useSandboxPresets, useSandboxProjects } from '../context/SandboxContext.js';
import { exportMarkdownFile, importMarkdownFile } from '../storage/persistence.js';
import { slugify } from '../panels/resources/slugify.js';
import { ConfirmPopover, IconButton, Menu, MenuItem, MenuSeparator, PanelHeader, announce } from '../ui/index.js';
import { DocxReadError, readDocx } from 'postext/word';
import { WordImportDialog, isolate, type WordImportFile } from '../word/WordImportDialog.js';
import { WordExportDialog } from '../word/WordExportDialog.js';
import { IdmlExportDialog } from '../idml/IdmlExportDialog.js';
import { WordEditsDialog, type WordEditsFile } from '../word/WordEditsDialog.js';
import { isWordExport } from '../word/wordEdits.js';
import { ArticleMetadataDialog } from '../article/ArticleMetadataDialog.js';
import { PART_IMPORT_ACCEPT, PartImportDialog, pickedFiles, type PartImportFile } from '../presets/PartImportDialog.js';

interface MarkdownPanelProps {
  isDark?: boolean;
}

export function MarkdownPanel({ isDark }: MarkdownPanelProps) {
  const { state, dispatch } = useSandbox();
  const { reload } = useSandboxPresets();
  const { hasResetBaseline, projects, activeProjectId } = useSandboxProjects();
  const importRef = useRef<HTMLInputElement>(null);
  const wordRef = useRef<HTMLInputElement>(null);
  const partRef = useRef<HTMLInputElement>(null);
  const [partFiles, setPartFiles] = useState<PartImportFile[] | null>(null);
  const [wordFile, setWordFile] = useState<WordImportFile | null>(null);
  const [wordEdits, setWordEdits] = useState<WordEditsFile | null>(null);
  const [wordExportOpen, setWordExportOpen] = useState(false);
  const [idmlExportOpen, setIdmlExportOpen] = useState(false);
  const [articleOpen, setArticleOpen] = useState(false);
  const activeName = projects.find((p) => p.id === activeProjectId)?.name ?? '';
  // The Word file is named after the book: the project, or the sample.
  const bookTitle = activeName || (state.presetSummaries.find((p) => p.id === state.activePresetId)?.name ?? '');
  const chapterIndex = Math.max(0, state.chapters.findIndex((c) => c.id === state.activeChapterId));
  const chapter = state.chapters[chapterIndex];
  const multiChapter = state.chapters.length > 1;
  const findOpen = useFindState().open;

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

  // Chapters of other files (a .postext with a part of this book made apart,
  // loose Markdown chapters) open the dialog that says where each one goes;
  // nothing changes until its button.
  const handlePartImport = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = await pickedFiles(e.target.files);
    e.target.value = '';
    if (files.length > 0) setPartFiles(files);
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
            {hasResetBaseline && (
              <ConfirmPopover message={state.labels.resetMarkdownConfirm} onConfirm={handleReset}>
                {({ open }) => (
                  <IconButton label={state.labels.reset} icon={<RotateCcw size={14} />} onClick={open} />
                )}
              </ConfirmPopover>
            )}
            <IconButton
              label={multiChapter ? state.labels.exportFileChapter : state.labels.exportFile}
              icon={<Download size={14} />}
              onClick={() => exportMarkdownFile(state.markdown, exportName())}
            />
            {/* Replacing the text asks first (WCAG 3.3.6): the chapter's
                current text is lost unless it was downloaded. */}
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
            {/* The less used actions sit in a menu, so the header leaves the
                chapter switcher its room in a narrow panel (#2224). */}
            <Menu
              trigger={<IconButton label={state.labels.markdownMoreActions} icon={<MoreHorizontal size={14} />} tooltip={false} />}
            >
              <MenuItem icon={<FileInput size={14} />} onClick={() => wordRef.current?.click()}>{state.labels.wordImport}</MenuItem>
              <MenuItem icon={<FileOutput size={14} />} onClick={() => setWordExportOpen(true)}>{state.labels.wordExport}</MenuItem>
              <MenuSeparator />
              <MenuItem icon={<BookPlus size={14} />} onClick={() => partRef.current?.click()}>{state.labels.partImport}</MenuItem>
              {/* The chapter's `article` front matter as a form (#1964). */}
              <MenuItem icon={<Newspaper size={14} />} onClick={() => setArticleOpen(true)}>{state.labels.articleMetaOpen}</MenuItem>
              <MenuSeparator />
              {/* The whole book for InDesign (#1491), laid out as the PDF is. */}
              <MenuItem icon={<BookDown size={14} />} onClick={() => setIdmlExportOpen(true)}>{state.labels.idmlExport}</MenuItem>
            </Menu>
            <input
              ref={partRef}
              type="file"
              accept={PART_IMPORT_ACCEPT}
              multiple
              onChange={(e) => void handlePartImport(e)}
              className="hidden"
              aria-hidden="true"
            />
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
      <WordImportDialog file={wordFile} onClose={() => setWordFile(null)} />
      <WordEditsDialog file={wordEdits} onClose={() => setWordEdits(null)} />
      <PartImportDialog files={partFiles} onClose={() => setPartFiles(null)} />
      <WordExportDialog open={wordExportOpen} onClose={() => setWordExportOpen(false)} bookTitle={bookTitle} />
      <IdmlExportDialog open={idmlExportOpen} onClose={() => setIdmlExportOpen(false)} bookTitle={bookTitle} />
      <ArticleMetadataDialog open={articleOpen} onClose={() => setArticleOpen(false)} />
    </div>
  );
}
