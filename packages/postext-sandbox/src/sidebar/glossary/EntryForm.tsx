'use client';

// The form of one glossary entry (#1990): its id and kind, the forms its
// kind prints, the definition and the cross-references. Saved into the
// chapter's `:::terms` block by the panel.

import { ArrowLeft } from '../../icons/index.js';
import { useId, useMemo, useState } from 'react';
import type { GlossaryEntry, GlossaryEntryKind } from 'postext';
import type { SandboxLabels } from '../../types/labels.js';
import { FieldRow, SelectInput, TextInput } from '../../controls/index.js';
import { Button, IconButton, PanelBody, PanelHeader } from '../../ui/index.js';
import { slugify } from '../../panels/resources/slugify.js';
import { KIND_LABEL } from './EntryList.js';

type Field = 'term' | 'plural' | 'short' | 'long' | 'shortPlural' | 'longPlural' | 'symbol' | 'unit' | 'description' | 'see' | 'seeAlso' | 'sort' | 'list';

const KIND_FIELDS: Record<GlossaryEntryKind, Field[]> = {
  term: ['term', 'plural'],
  acronym: ['short', 'long', 'shortPlural', 'longPlural'],
  symbol: ['symbol', 'unit', 'term'],
};
const FORM_FIELDS: Field[] = ['term', 'plural', 'short', 'long', 'shortPlural', 'longPlural', 'symbol', 'unit'];
const MORE_FIELDS: Field[] = ['see', 'seeAlso', 'sort', 'list'];

const FIELD_LABEL: Record<Field, keyof SandboxLabels> = {
  term: 'glossaryPanelFieldTerm', plural: 'glossaryPanelFieldPlural', short: 'glossaryPanelFieldShort', long: 'glossaryPanelFieldLong',
  shortPlural: 'glossaryPanelFieldShortPlural', longPlural: 'glossaryPanelFieldLongPlural', symbol: 'glossaryPanelFieldSymbol', unit: 'glossaryPanelFieldUnit',
  description: 'glossaryPanelFieldDescription', see: 'glossaryPanelFieldSee', seeAlso: 'glossaryPanelFieldSeeAlso', sort: 'glossaryPanelFieldSort', list: 'glossaryPanelFieldList',
};

const asText = (entry: GlossaryEntry | undefined, f: Field): string => {
  const v = entry?.[f];
  return Array.isArray(v) ? v.join(', ') : v ?? '';
};

/** The entry a draft makes: the fields its kind prints, and any other the
 *  entry already had (nothing the author wrote is dropped). */
export function entryFromDraft(id: string, kind: GlossaryEntryKind, draft: Partial<Record<Field, string>>, original?: GlossaryEntry, check = true): GlossaryEntry {
  const keep = new Set<Field>([...KIND_FIELDS[kind], 'description', ...MORE_FIELDS]);
  for (const f of FORM_FIELDS) if (original && asText(original, f) !== '') keep.add(f);
  const entry: GlossaryEntry = { id: id.trim(), kind };
  for (const f of keep) {
    const v = (draft[f] ?? '').trim();
    if (v === '') continue;
    if (f === 'see' || f === 'seeAlso') entry[f] = v.split(',').map((s) => s.trim()).filter((s) => s !== '');
    else entry[f] = v;
  }
  if (!check) entry.check = false;
  return entry;
}

export interface EntryFormProps {
  labels: SandboxLabels;
  /** The entry being changed; absent for a new one. */
  entry?: GlossaryEntry;
  initialKind: GlossaryEntryKind;
  chapterOptions: { value: string; label: string }[];
  defaultChapterId: string;
  /** Why the last save was refused, as a sentence. */
  error: string | null;
  onSave: (entry: GlossaryEntry, chapterId: string) => void;
  onCancel: () => void;
}

export function EntryForm({ labels, entry, initialKind, chapterOptions, defaultChapterId, error, onSave, onCancel }: EntryFormProps) {
  const [id, setId] = useState(entry?.id ?? '');
  const [kind, setKind] = useState<GlossaryEntryKind>(initialKind);
  const [chapterId, setChapterId] = useState(defaultChapterId);
  const [check, setCheck] = useState(entry?.check !== false);
  const checkId = useId();
  const [draft, setDraft] = useState<Partial<Record<Field, string>>>(() => Object.fromEntries([...FORM_FIELDS, 'description', ...MORE_FIELDS].map((f) => [f, asText(entry, f as Field)])));
  const descriptionId = useId();
  const set = (f: Field) => (v: string) => setDraft((d) => ({ ...d, [f]: v }));
  const shown = useMemo(() => {
    const out = new Set<Field>(KIND_FIELDS[kind]);
    for (const f of FORM_FIELDS) if (entry && asText(entry, f) !== '') out.add(f);
    return FORM_FIELDS.filter((f) => out.has(f));
  }, [kind, entry]);
  const suggested = slugify(draft.short || draft.term || draft.symbol?.replace(/\$|\\/g, '') || '');
  const title = entry ? labels.glossaryPanelFormEdit.replace('__id__', entry.id) : labels.glossaryPanelFormNew;

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    onSave(entryFromDraft(id.trim() || suggested, kind, draft, entry, check), chapterId);
  };

  return (
    <form className="flex h-full min-h-0 flex-col" onSubmit={submit} aria-label={title}>
      <PanelHeader
        title={
          <span className="flex min-w-0 items-center gap-1">
            <IconButton size={24} label={labels.glossaryPanelBack} icon={<ArrowLeft size={14} />} onClick={onCancel} />
            <span className="min-w-0 truncate">{title}</span>
          </span>
        }
      />
      <PanelBody padded>
        <div className="flex flex-col gap-2">
          <TextInput label={labels.glossaryPanelFieldId} tooltip={labels.glossaryPanelFieldIdHint} value={id} placeholder={entry ? undefined : suggested} onChange={setId} />
          <SelectInput
            label={labels.glossaryPanelFieldKind}
            variant="segmented"
            value={kind}
            options={(['term', 'acronym', 'symbol'] as const).map((k) => ({ value: k, label: String(labels[KIND_LABEL[k]]) }))}
            onChange={(v) => setKind(v as GlossaryEntryKind)}
          />
          {shown.map((f) => (
            <TextInput key={f} label={String(labels[FIELD_LABEL[f]])} value={draft[f] ?? ''} onChange={set(f)} />
          ))}
          <FieldRow label={labels.glossaryPanelFieldDescription} stacked htmlFor={descriptionId}>
            <textarea
              id={descriptionId}
              dir="auto"
              rows={3}
              value={draft.description ?? ''}
              onChange={(e) => set('description')(e.target.value)}
              className="w-full min-w-0 resize-y rounded border border-(--pt-control-border) bg-(--surface) px-2 py-1 text-xs text-(--foreground) outline-(--brand) focus-visible:outline-2"
            />
          </FieldRow>
          <details className="rounded border border-(--rule) px-2 py-1">
            <summary className="cursor-pointer py-1 text-xs text-(--slate) pt-large:min-h-11 pt-large:py-3">{labels.glossaryPanelMore}</summary>
            <div className="flex flex-col gap-2 pb-1">
              <TextInput label={labels.glossaryPanelFieldSee} tooltip={labels.glossaryPanelFieldSeeHint} value={draft.see ?? ''} onChange={set('see')} />
              <TextInput label={labels.glossaryPanelFieldSeeAlso} tooltip={labels.glossaryPanelFieldSeeHint} value={draft.seeAlso ?? ''} onChange={set('seeAlso')} />
              <TextInput label={labels.glossaryPanelFieldSort} value={draft.sort ?? ''} onChange={set('sort')} />
              <TextInput label={labels.glossaryPanelFieldList} tooltip={labels.glossaryPanelFieldListHint} value={draft.list ?? ''} onChange={set('list')} />
              <label htmlFor={checkId} className="flex min-h-6 cursor-pointer items-center gap-2 text-xs text-(--foreground) pt-large:min-h-11">
                <input id={checkId} type="checkbox" checked={check} onChange={(e) => setCheck(e.target.checked)} className="h-4 w-4 accent-(--brand)" />
                {labels.glossaryPanelFieldCheck}
              </label>
            </div>
          </details>
          {!entry && chapterOptions.length > 1 && (
            <SelectInput label={labels.glossaryPanelFieldChapter} tooltip={labels.glossaryPanelFieldChapterHint} value={chapterId} options={chapterOptions} onChange={setChapterId} />
          )}
          {error && <p role="alert" className="m-0 text-xs" style={{ color: 'var(--destructive)' }}>{error}</p>}
          <div className="flex justify-end gap-2 pt-1">
            <Button type="button" variant="ghost" size="sm" onClick={onCancel}>{labels.glossaryPanelCancel}</Button>
            <Button type="submit" variant="primary" size="sm">{labels.glossaryPanelSave}</Button>
          </div>
        </div>
      </PanelBody>
    </form>
  );
}
