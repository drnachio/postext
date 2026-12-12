'use client';

// The Glossary panel (#1990): the book's terms, abbreviations and symbols
// as its `:::terms` blocks define them, where the text uses each, and the
// entries added, changed, removed or imported without writing YAML. Every
// change is a text edit of the chapter that holds the entry, one step of
// the Sandbox's history.

import { useCallback, useMemo, useState } from 'react';
import type { GlossaryEntry } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector, useSandboxStore } from '../../context/SandboxContext.js';
import { announce } from '../../ui/index.js';
import { bookGlossary } from '../../glossary/bookGlossary.js';
import { defaultGlossaryChapter, planDeleteEntry, planImport, planSaveEntry, type GlossaryRefusal, type ImportPlan } from '../../glossary/glossaryEdits.js';
import { applyGlossaryEdits, glossaryChapters, goToGlossaryText, insertGlossaryUse } from '../../glossary/applyGlossary.js';
import type { UseVariant } from '../../glossary/useMarkup.js';
import type { SandboxLabels } from '../../types/labels.js';
import { EntryList } from './EntryList.js';
import { EntryForm } from './EntryForm.js';
import { ImportView } from './ImportView.js';

type View = { kind: 'list' } | { kind: 'form'; id?: string } | { kind: 'import' };

export function refusalText(labels: SandboxLabels, reason: GlossaryRefusal): string {
  switch (reason) {
    case 'invalidId': return labels.glossaryPanelErrorInvalidId;
    case 'takenId': return labels.glossaryPanelErrorTakenId;
    case 'notEditable': return labels.glossaryPanelErrorNotEditable;
    case 'notFound': return labels.glossaryPanelErrorNotFound;
    default: return labels.glossaryPanelErrorNoChapter;
  }
}

export function GlossaryPanel() {
  const dispatch = useSandboxDispatch();
  const store = useSandboxStore();
  const labels = useSandboxLabels();
  const chapterList = useSandboxSelector((s) => s.chapters);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  const [view, setView] = useState<View>({ kind: 'list' });
  const [error, setError] = useState<string | null>(null);

  // The reducer keeps every chapter's text current, the one on screen too.
  const chapters = useMemo(() => chapterList.map((c) => ({ id: c.id, title: c.title, markdown: c.markdown })), [chapterList]);
  const glossary = useMemo(() => bookGlossary(chapters), [chapters]);
  const chapterOptions = useMemo(
    () => chapters.map((c, i) => ({ value: c.id, label: labels.glossaryPanelChapterOption.replace('__n__', String(i + 1)).replace('__title__', c.title) })),
    [chapters, labels],
  );
  const defaultChapter = useMemo(() => defaultGlossaryChapter(chapters, activeChapterId), [chapters, activeChapterId]);
  const chapterNumber = (id: string) => String(chapters.findIndex((c) => c.id === id) + 1);

  // Plans are worked out on the store's text at the moment of the change.
  const current = useCallback(() => glossaryChapters(store.getSnapshot()), [store]);

  const save = (entry: GlossaryEntry, chapterId: string) => {
    const originalId = view.kind === 'form' ? view.id : undefined;
    const plan = planSaveEntry(current(), entry, originalId !== undefined ? { originalId } : { chapterId });
    if (!plan.ok) { setError(refusalText(labels, plan.reason)); return; }
    applyGlossaryEdits(dispatch, plan.edits, store.getSnapshot().activeChapterId);
    setError(null);
    setView({ kind: 'list' });
    const saved = labels.glossaryPanelSaved.replace('__id__', entry.id).replace('__n__', chapterNumber(plan.chapterId));
    announce(plan.renamedUses > 0 ? `${saved}. ${labels.glossaryPanelRenamedUses.replace('__count__', String(plan.renamedUses))}` : saved);
  };

  const remove = (id: string) => {
    const plan = planDeleteEntry(current(), id);
    if (!plan.ok) { announce(refusalText(labels, plan.reason)); return; }
    applyGlossaryEdits(dispatch, plan.edits, store.getSnapshot().activeChapterId);
    announce(labels.glossaryPanelDeleted.replace('__id__', id));
  };

  const insert = (id: string, variant: UseVariant) => {
    const done = insertGlossaryUse(dispatch, store.getSnapshot(), id, variant);
    if (done) announce(labels.glossaryPanelInsertDone.replace('__markup__', done.markup).replace('__n__', chapterNumber(store.getSnapshot().activeChapterId)));
  };

  const runImport = (plan: ImportPlan, chapterId: string) => {
    // Worked out again on the text as it is now.
    const fresh = current();
    const entries = plan.items.filter((i) => i.status === 'add' || i.status === 'replace').map((i) => i.entry);
    const conflict = plan.items.some((i) => i.status === 'replace') ? 'replace' : 'skip';
    const next = planImport(fresh, entries, chapterId, conflict);
    applyGlossaryEdits(dispatch, next.edits, store.getSnapshot().activeChapterId);
    setView({ kind: 'list' });
    announce(labels.glossaryPanelImportDone.replace('__count__', String(next.added + next.replaced)).replace('__n__', chapterNumber(chapterId)));
  };

  if (view.kind === 'form') {
    const editing = view.id !== undefined ? glossary.entries.find((e) => e.entry.id === view.id) : undefined;
    return (
      <EntryForm
        key={view.id ?? 'new'}
        labels={labels}
        {...(editing ? { entry: editing.entry } : {})}
        initialKind={editing?.kind ?? 'term'}
        chapterOptions={chapterOptions}
        defaultChapterId={editing?.chapterId ?? defaultChapter}
        error={error}
        onSave={save}
        onCancel={() => { setError(null); setView({ kind: 'list' }); }}
      />
    );
  }
  if (view.kind === 'import') {
    return (
      <ImportView
        labels={labels}
        chapters={chapters}
        chapterOptions={chapterOptions}
        defaultChapterId={defaultChapter}
        onImport={runImport}
        onCancel={() => setView({ kind: 'list' })}
      />
    );
  }
  return (
    <EntryList
      labels={labels}
      entries={glossary.entries}
      chapterTitles={chapters.map((c) => c.title)}
      undefinedIds={glossary.undefinedIds}
      onNew={() => setView({ kind: 'form' })}
      onImport={() => setView({ kind: 'import' })}
      onEdit={(id) => setView({ kind: 'form', id })}
      onDelete={remove}
      onInsert={insert}
      onGoTo={(chapterIndex, from, to) => {
        const chapter = chapters[chapterIndex];
        if (chapter) goToGlossaryText(dispatch, chapter.id, from, to);
      }}
    />
  );
}
