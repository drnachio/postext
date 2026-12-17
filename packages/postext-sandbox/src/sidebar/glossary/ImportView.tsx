'use client';

// Import a glossary (#1990): a CSV or LaTeX `glossaries` file, picked or
// pasted, with what each entry becomes (added, replacing the book's, left
// out) before anything changes, and the chapter that takes the new ones.

import { ArrowLeft, FileUp } from '../../icons/index.js';
import { useId, useMemo, useRef, useState } from 'react';
import type { SandboxLabels } from '../../types/labels.js';
import { SelectInput } from '../../controls/index.js';
import { Button, IconButton, PanelBody, PanelHeader, RowTag } from '../../ui/index.js';
import type { GlossaryChapter } from '../../glossary/bookGlossary.js';
import { planImport, type ImportPlan, type ImportStatus } from '../../glossary/glossaryEdits.js';
import { glossaryFileFormat, parseGlossaryFile, type GlossaryFileFormat } from '../../glossary/useMarkup.js';

const STATUS_LABEL: Record<ImportStatus, keyof SandboxLabels> = {
  add: 'glossaryPanelStatusAdd', replace: 'glossaryPanelStatusReplace', skip: 'glossaryPanelStatusSkip', repeat: 'glossaryPanelStatusRepeat', invalid: 'glossaryPanelStatusInvalid',
};

export interface ImportViewProps {
  labels: SandboxLabels;
  chapters: readonly GlossaryChapter[];
  chapterOptions: { value: string; label: string }[];
  defaultChapterId: string;
  onImport: (plan: ImportPlan, chapterId: string) => void;
  onCancel: () => void;
  /** Text to start with (tests). */
  initialText?: string;
}

/** The list of what an import does, entry by entry. */
export function ImportPreview({ labels, plan }: { labels: SandboxLabels; plan: ImportPlan }) {
  return (
    <ul className="m-0 flex list-none flex-col gap-0.5 p-0" aria-label={labels.glossaryPanelImportPreviewLabel}>
      {plan.items.map((item, i) => {
        const e = item.entry;
        const words = e.short ? `${e.short}${e.long ? ` — ${e.long}` : ''}` : e.symbol ?? e.term ?? '';
        return (
          <li key={`${e.id}-${i}`} className="flex min-h-6 items-baseline gap-1.5 text-[11px]">
            <RowTag accent={item.status === 'add' || item.status === 'replace'}>{String(labels[STATUS_LABEL[item.status]])}</RowTag>
            <code className="shrink-0 text-[10px]">{e.id}</code>
            <span className="min-w-0 truncate text-(--slate)" dir="auto">{words}</span>
          </li>
        );
      })}
    </ul>
  );
}

export function ImportView({ labels, chapters, chapterOptions, defaultChapterId, onImport, onCancel, initialText = '' }: ImportViewProps) {
  const [text, setText] = useState(initialText);
  const [fileName, setFileName] = useState<string | undefined>(undefined);
  const [format, setFormat] = useState<GlossaryFileFormat | null>(null);
  const [conflict, setConflict] = useState<'skip' | 'replace'>('skip');
  const [chapterId, setChapterId] = useState(defaultChapterId);
  const fileRef = useRef<HTMLInputElement>(null);
  const textId = useId();
  const introId = useId();

  const effectiveFormat = format ?? glossaryFileFormat(text, fileName);
  const parsed = useMemo(() => (text.trim() === '' ? null : parseGlossaryFile(text, effectiveFormat)), [text, effectiveFormat]);
  const plan = useMemo(() => (parsed ? planImport(chapters, parsed.entries, chapterId, conflict) : null), [parsed, chapters, chapterId, conflict]);
  const hasConflicts = !!plan && plan.items.some((i) => i.existingChapter !== undefined);

  const pick = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    setFileName(file.name);
    setFormat(null);
    setText(await file.text());
  };

  const count = plan ? plan.added + plan.replaced : 0;

  return (
    <div className="flex h-full min-h-0 flex-col">
      <PanelHeader
        title={
          <span className="flex min-w-0 items-center gap-1">
            <IconButton size={24} label={labels.glossaryPanelBack} icon={<ArrowLeft size={14} />} onClick={onCancel} />
            <span className="min-w-0 truncate">{labels.glossaryPanelImportTitle}</span>
          </span>
        }
      />
      <PanelBody padded>
        <div className="flex flex-col gap-2">
          <p id={introId} className="m-0 text-[11px] leading-[15px] text-(--slate)">{labels.glossaryPanelImportIntro}</p>
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" icon={<FileUp size={13} />} onClick={() => fileRef.current?.click()}>{labels.glossaryPanelImportPick}</Button>
            {fileName && <span className="min-w-0 truncate text-[11px] text-(--slate)">{fileName}</span>}
          </div>
          <input ref={fileRef} type="file" accept=".csv,.tsv,.txt,.tex,.gls,text/csv,text/plain,text/x-tex" onChange={(e) => void pick(e)} className="hidden" aria-hidden="true" tabIndex={-1} />
          <label htmlFor={textId} className="text-xs text-(--slate)">{labels.glossaryPanelImportPasteLabel}</label>
          <textarea
            id={textId}
            aria-describedby={introId}
            rows={6}
            spellCheck={false}
            value={text}
            placeholder={labels.glossaryPanelImportPastePlaceholder}
            onChange={(e) => { setText(e.target.value); setFileName(undefined); }}
            className="w-full min-w-0 resize-y rounded border border-(--pt-control-border) bg-(--surface) px-2 py-1 font-mono text-[11px] text-(--foreground) outline-(--brand) focus-visible:outline-2"
          />
          {text.trim() !== '' && (
            <SelectInput
              label={labels.glossaryPanelImportFormat}
              variant="segmented"
              value={effectiveFormat}
              options={[{ value: 'csv', label: 'CSV' }, { value: 'latex', label: 'LaTeX' }]}
              onChange={(v) => setFormat(v as GlossaryFileFormat)}
            />
          )}
          {chapterOptions.length > 1 && (
            <SelectInput label={labels.glossaryPanelFieldChapter} tooltip={labels.glossaryPanelFieldChapterHint} value={chapterId} options={chapterOptions} onChange={setChapterId} />
          )}
          {hasConflicts && (
            <SelectInput
              label={labels.glossaryPanelImportConflicts}
              variant="segmented"
              value={conflict}
              options={[{ value: 'skip', label: labels.glossaryPanelImportSkip }, { value: 'replace', label: labels.glossaryPanelImportReplace }]}
              onChange={(v) => setConflict(v as 'skip' | 'replace')}
            />
          )}
          {plan && plan.items.length === 0 && <p role="status" className="m-0 text-xs text-(--slate)">{labels.glossaryPanelImportNothing}</p>}
          {plan && plan.items.length > 0 && (
            <>
              <p role="status" className="m-0 text-xs text-(--foreground)">
                {labels.glossaryPanelImportSummary.replace('__add__', String(plan.added)).replace('__replace__', String(plan.replaced)).replace('__skip__', String(plan.skipped))}
              </p>
              <ImportPreview labels={labels} plan={plan} />
            </>
          )}
          {parsed && parsed.notes.length > 0 && (
            <p className="m-0 text-[11px] text-(--slate)">{labels.glossaryPanelImportNotes.replace('__list__', parsed.notes.join(', '))}</p>
          )}
          <div className="flex justify-end gap-2 pt-1">
            <Button variant="ghost" size="sm" onClick={onCancel}>{labels.glossaryPanelCancel}</Button>
            <Button variant="primary" size="sm" disabled={!plan || count === 0} onClick={() => plan && onImport(plan, chapterId)}>{labels.glossaryPanelImportApply}</Button>
          </div>
        </div>
      </PanelBody>
    </div>
  );
}
