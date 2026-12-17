'use client';

import { BookPlus, Copy, Download, Pencil, RotateCcw } from '../icons/index.js';
import { useRef, useState } from 'react';
import {
  useBookContent,
  useBookPlan,
  useSandboxLabels,
  useSandboxPresets,
  useSandboxProjects,
  useSandboxSelector,
} from '../context/SandboxContext.js';
import { MenuItem, MenuSeparator, PanelHeader, RowTag } from '../ui/index.js';
import { AddChapterButton, ChapterList } from './chapters/ChapterList.js';
import { presetLocales } from '../presets/locale.js';
import { LocaleTag } from './LocaleTag.js';
import { RowActionsMenu } from './RowActionsMenu.js';
import { PART_IMPORT_ACCEPT, PartImportDialog, pickedFiles, type PartImportFile } from '../presets/PartImportDialog.js';

/** The Chapters panel: the book on screen — its name and kind (your book,
 *  or a sample book in a language, edited or not) and the actions on it —
 *  and its chapters with every chapter operation, scrolling on their own.
 *  The books themselves are listed in the Books panel. */
export function ChaptersPanel() {
  const labels = useSandboxLabels();
  const { presets, activePresetId, activeLocale, edited, reload } = useSandboxPresets();
  const { projects, activeProjectId, status, create, duplicate, rename, exportProject } = useSandboxProjects();
  const project = activeProjectId ? projects.find((p) => p.id === activeProjectId) : undefined;
  const preset = activeProjectId ? undefined : presets.find((p) => p.id === activePresetId);
  const name = project?.name ?? preset?.name ?? labels.projectUntitled;
  const locale = project ? project.locale : activeLocale;
  const busy = status === 'busy';
  const chapterCount = useBookContent().chapters.length;
  // The background pagination of a long book, while it runs.
  const storeReady = useSandboxSelector((s) => s.storeReady);
  const plan = useBookPlan();
  const paginatedCount = Object.keys(plan.bookPages).length;
  const paginating = storeReady && chapterCount > 1 && paginatedCount < chapterCount;

  const [renaming, setRenaming] = useState(false);
  const [draft, setDraft] = useState(name);
  const settledRef = useRef(false);
  const startRename = () => {
    if (!project) return;
    setDraft(project.name);
    settledRef.current = false;
    setRenaming(true);
  };
  const finishRename = (commit: boolean) => {
    if (settledRef.current) return;
    settledRef.current = true;
    setRenaming(false);
    const next = draft.trim();
    if (commit && project && next && next !== project.name) void rename(project.id, next);
  };

  // Chapters from other files (.postext books, Markdown chapters), each put
  // in its place: the dialog proposes where, and nothing changes until its button.
  const importRef = useRef<HTMLInputElement>(null);
  const [importFiles, setImportFiles] = useState<PartImportFile[] | null>(null);
  const pickImport = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = await pickedFiles(e.target.files);
    e.target.value = '';
    if (files.length > 0) setImportFiles(files);
  };

  const makeCopy = () => {
    // The book as it is on screen: a project's copy, or the edited preset;
    // an untouched preset is copied from its source (cover included).
    if (project) void duplicate({ kind: 'project', id: project.id });
    else if (edited || !preset) void create({ from: 'current' });
    else void duplicate({ kind: 'preset', id: preset.id, locale: activeLocale ?? undefined });
  };
  const download = () => {
    if (project || edited || !preset) void exportProject();
    else void exportProject({ kind: 'preset', id: preset.id, locale: activeLocale ?? undefined });
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      <PanelHeader title={labels.navChapters} count={chapterCount} actions={<AddChapterButton />} />
      <div
        className="flex shrink-0 items-start gap-2 border-b px-3 py-2"
        style={{ borderColor: 'var(--rule)', backgroundColor: 'var(--background)' }}
      >
        <div className="min-w-0 flex-1">
          {renaming ? (
            <input
              dir="auto"
              type="text"
              autoFocus
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') { e.preventDefault(); finishRename(true); }
                else if (e.key === 'Escape') { e.preventDefault(); finishRename(false); }
              }}
              onBlur={() => finishRename(true)}
              aria-label={labels.projectNameLabel}
              className="w-full min-w-0 rounded border bg-transparent px-1.5 py-0.5 text-sm font-semibold"
              style={{ borderColor: 'var(--rule)', color: 'var(--foreground)' }}
            />
          ) : (
            <h2
              className="truncate text-sm font-semibold"
              style={{ color: 'var(--foreground)' }}
              title={name}
              onDoubleClick={project ? startRename : undefined}
            >
              {name}
            </h2>
          )}
          <div className="mt-1 flex flex-wrap items-center gap-1">
            <RowTag>{project ? labels.bookKindProject : labels.bookKindPreset}</RowTag>
            {locale && <LocaleTag locale={locale} all={preset ? presetLocales(preset) : [locale]} />}
            {!project && edited && <RowTag accent label={labels.presetEditedHint}>{labels.presetEdited}</RowTag>}
            {paginating && (
              <span className="text-[10px]" style={{ color: 'var(--slate)', fontVariantNumeric: 'tabular-nums' }}>
                {labels.chapterPaginating.replace('__done__', String(paginatedCount)).replace('__total__', String(chapterCount))}
              </span>
            )}
          </div>
        </div>
        <RowActionsMenu
          label={labels.rowMoreActions.replace('__name__', name)}
          disabled={busy}
          confirmMessage={labels.presetRestoreConfirm.replace('__name__', name)}
          onConfirm={() => { void reload('all'); }}
        >
          {(askRestore) => (
            <>
              {project && <MenuItem icon={<Pencil size={13} />} disabled={renaming} onClick={startRename}>{labels.projectRename}</MenuItem>}
              <MenuItem icon={<BookPlus size={13} />} onClick={() => importRef.current?.click()}>{labels.chapterImport}</MenuItem>
              <MenuItem icon={<Copy size={13} />} onClick={makeCopy}>{project ? labels.projectDuplicate : labels.presetDuplicate}</MenuItem>
              <MenuItem icon={<Download size={13} />} onClick={download}>{labels.projectExport}</MenuItem>
              {!project && edited && preset?.available !== false && (
                <>
                  <MenuSeparator />
                  <MenuItem icon={<RotateCcw size={13} />} onClick={askRestore}>{labels.presetReloadActive}</MenuItem>
                </>
              )}
            </>
          )}
        </RowActionsMenu>
      </div>
      <ChapterList />
      <input ref={importRef} type="file" accept={PART_IMPORT_ACCEPT} multiple onChange={(e) => void pickImport(e)} className="hidden" aria-hidden="true" tabIndex={-1} />
      <PartImportDialog files={importFiles} onClose={() => setImportFiles(null)} />
    </div>
  );
}
