'use client';

// The Glossary panel's list (#1990): every entry of the book with its
// kind, forms and definition, where it is used (a click opens the first
// use of a chapter), a use to insert at the caret, and its actions.

import { BookA, ChevronDown, Pencil, Plus, Search, Trash2, Upload, X, CornerDownLeft } from '../../icons/index.js';
import { useDeferredValue, useMemo, useState } from 'react';
import type { GlossaryEntryKind } from 'postext';
import type { SandboxLabels } from '../../types/labels.js';
import { Button, EmptyState, HighlightedText, IconButton, ListRow, Menu, MenuItem, PanelBody, PanelHeader, RowTag } from '../../ui/index.js';
import { compileMatcher, normalizeText } from '../search/normalize.js';
import { RowActionsMenu } from '../RowActionsMenu.js';
import type { BookGlossaryEntry } from '../../glossary/bookGlossary.js';
import { variantsFor, type UseVariant } from '../../glossary/useMarkup.js';

export const KIND_LABEL: Record<GlossaryEntryKind, keyof SandboxLabels> = { term: 'glossaryPanelKindTerm', acronym: 'glossaryPanelKindAcronym', symbol: 'glossaryPanelKindSymbol' };

const VARIANT_LABEL: Record<UseVariant, keyof SandboxLabels> = {
  gls: 'glossaryPanelVariantGls', Gls: 'glossaryPanelVariantCap', glspl: 'glossaryPanelVariantPlural', Glspl: 'glossaryPanelVariantCapPlural',
  short: 'glossaryPanelVariantShort', long: 'glossaryPanelVariantLong', full: 'glossaryPanelVariantFull',
};

const label = (labels: SandboxLabels, key: keyof SandboxLabels) => String(labels[key]);

const GREEK = 'alpha α beta β gamma γ delta δ epsilon ε varepsilon ε zeta ζ eta η theta θ iota ι kappa κ lambda λ mu μ nu ν xi ξ pi π rho ρ sigma σ tau τ upsilon υ phi φ varphi φ chi χ psi ψ omega ω Gamma Γ Delta Δ Theta Θ Lambda Λ Xi Ξ Pi Π Sigma Σ Phi Φ Psi Ψ Omega Ω'.split(' ');
const GREEK_MAP = new Map(GREEK.flatMap((w, i) => (i % 2 === 0 ? [[w, GREEK[i + 1]!] as const] : [])));

/** A form as the list shows it: the Markdown emphasis and the `$…$` of a
 *  symbol written in Markdown or TeX dropped (`*λ*`, `$\lambda$` → λ). */
export function plainForm(form: string): string {
  return form
    .replace(/\$([^$]*)\$/g, '$1')
    .replace(/\\([A-Za-z]+)/g, (m, name: string) => GREEK_MAP.get(name) ?? m)
    .replace(/(\*\*|\*)([^*]+)\1/g, '$2')
    .replace(/[{}]/g, '');
}

/** The forms an entry prints, in a few words: `PDF/UA — PDF for Universal Accessibility`. */
function formsOf(item: BookGlossaryEntry): string {
  const e = item.entry;
  const forms = item.kind === 'acronym' ? [e.short, e.long] : item.kind === 'symbol' ? [e.symbol, e.unit] : [e.term ?? e.id, e.plural];
  return forms.filter((f): f is string => !!f).map(plainForm).join(item.kind === 'acronym' ? ' — ' : ' · ');
}

export interface EntryListProps {
  labels: SandboxLabels;
  entries: readonly BookGlossaryEntry[];
  chapterTitles: readonly string[];
  undefinedIds: readonly string[];
  onNew: () => void;
  onImport: () => void;
  onEdit: (id: string) => void;
  onDelete: (id: string) => void;
  onInsert: (id: string, variant: UseVariant) => void;
  onGoTo: (chapterIndex: number, from: number, to: number) => void;
}

function InsertMenu({ labels, item, onInsert }: { labels: SandboxLabels; item: BookGlossaryEntry; onInsert: EntryListProps['onInsert'] }) {
  const variants = variantsFor(item.kind);
  const name = labels.glossaryPanelInsertLabel.replace('__id__', item.entry.id);
  if (variants.length === 1) {
    return <IconButton size={24} label={name} icon={<CornerDownLeft size={13} />} onClick={() => onInsert(item.entry.id, 'gls')} />;
  }
  return (
    <Menu label={name} trigger={<IconButton size={24} label={name} icon={<CornerDownLeft size={13} />} tooltip={false} />}>
      {variants.map((v) => (
        <MenuItem key={v} onClick={() => onInsert(item.entry.id, v)} trailing={<code className="text-[10px] text-(--slate)">{v === 'short' || v === 'long' || v === 'full' ? `:gls ${v}` : `:${v}`}</code>}>
          {label(labels, VARIANT_LABEL[v])}
        </MenuItem>
      ))}
    </Menu>
  );
}

function EntryDetail({ labels, item, chapterTitles, onGoTo }: { labels: SandboxLabels; item: BookGlossaryEntry; chapterTitles: readonly string[]; onGoTo: EntryListProps['onGoTo'] }) {
  const e = item.entry;
  return (
    <div className="mt-1 mb-2 flex flex-col gap-1.5 ps-2 pe-1 text-[11px] leading-[15px] text-(--slate)">
      {e.description && <p className="m-0 text-(--foreground)" dir="auto">{e.description}</p>}
      <p className="m-0">{labels.glossaryPanelDefinedIn.replace('__n__', String(item.chapterIndex + 1))}</p>
      {item.redefinedIn.length > 0 && (
        <p className="m-0" style={{ color: 'var(--pt-warning, #d97706)' }}>{labels.glossaryPanelRedefined.replace('__list__', item.redefinedIn.map((i) => String(i + 1)).join(', '))}</p>
      )}
      {item.uses.length > 0 && (
        <div>
          <h4 className="m-0 mb-0.5 text-[10px] font-semibold tracking-[0.12em] pt-caps">{labels.glossaryPanelUsesHeading}</h4>
          <ul className="m-0 flex list-none flex-wrap gap-1 p-0">
            {item.uses.map((u) => {
              const title = chapterTitles[u.chapterIndex] ?? '';
              return (
                <li key={u.chapterId}>
                  <Button
                    variant="outline"
                    size="xs"
                    aria-label={labels.glossaryPanelGoToUseLabel.replace('__n__', String(u.chapterIndex + 1)).replace('__title__', title)}
                    onClick={() => onGoTo(u.chapterIndex, u.first.from, u.first.to)}
                  >
                    {labels.glossaryPanelGoToUse.replace('__n__', String(u.chapterIndex + 1)).replace('__title__', title).replace('__count__', String(u.count))}
                  </Button>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </div>
  );
}

export function EntryList({ labels, entries, chapterTitles, undefinedIds, onNew, onImport, onEdit, onDelete, onInsert, onGoTo }: EntryListProps) {
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState<string | null>(null);
  const deferredQuery = useDeferredValue(query);
  const matcher = useMemo(() => compileMatcher(deferredQuery), [deferredQuery]);
  const filtering = matcher.tokens.length > 0;
  const shown = filtering
    ? entries.filter((it) => matcher.test(normalizeText(`${it.entry.id} ${formsOf(it)} ${it.entry.description ?? ''} ${it.entry.list ?? ''}`)))
    : entries;

  const actions = (
    <div className="flex items-center gap-1">
      <Button variant="outline" size="xs" icon={<Upload size={12} />} onClick={onImport}>{labels.glossaryPanelImport}</Button>
      <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={onNew}>{labels.glossaryPanelNew}</Button>
    </div>
  );

  return (
    <div className="flex h-full min-h-0 flex-col">
      <PanelHeader title={labels.navGlossary} count={entries.length > 0 ? entries.length : undefined} actions={actions} />
      {entries.length > 0 && (
        <div className="shrink-0 border-b border-(--rule) px-3 py-2">
          <div className="flex h-7 pt-large:min-h-11 items-center gap-1.5 rounded-md border border-(--pt-control-border) bg-(--surface) px-2 focus-within:border-(--brand) focus-within:outline-2 focus-within:outline-offset-1 focus-within:outline-(--brand)">
            <Search size={13} aria-hidden="true" className="shrink-0 text-(--slate)" />
            <input
              dir="auto"
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => { if (e.key === 'Escape' && query) { e.preventDefault(); setQuery(''); } }}
              placeholder={labels.glossaryPanelSearchPlaceholder}
              aria-label={labels.glossaryPanelSearchPlaceholder}
              autoComplete="off"
              spellCheck={false}
              className="min-w-0 pt-large:min-h-11 flex-1 bg-transparent text-xs text-(--foreground) outline-none placeholder:text-(--slate) [&::-webkit-search-cancel-button]:hidden"
            />
            {query && <IconButton size={18} label={labels.settingsSearchClear} icon={<X size={12} />} tooltip={false} onClick={() => setQuery('')} />}
          </div>
        </div>
      )}
      <PanelBody padded>
        {undefinedIds.length > 0 && (
          <p className="mb-2 px-1 text-[11px]" style={{ color: 'var(--pt-warning, #d97706)' }}>{labels.glossaryPanelUndefinedIds.replace('__ids__', undefinedIds.join(', '))}</p>
        )}
        {entries.length === 0 ? (
          <EmptyState
            icon={<BookA size={28} />}
            title={labels.glossaryPanelEmpty}
            description={labels.glossaryPanelEmptyDescription}
            action={<Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={onNew}>{labels.glossaryPanelNew}</Button>}
          />
        ) : shown.length === 0 ? (
          <EmptyState icon={<Search size={28} />} title={labels.glossaryPanelSearchNoResults.replace('__query__', deferredQuery)} />
        ) : (
          <ul className="m-0 flex list-none flex-col gap-1 p-0" aria-label={labels.navGlossary}>
            {shown.map((it) => {
              const id = it.entry.id;
              const expanded = open === id;
              const uses = it.useCount === 0 ? labels.glossaryPanelUnused : it.useCount === 1 ? labels.glossaryPanelUseOne : labels.glossaryPanelUseCount.replace('__count__', String(it.useCount));
              return (
                <li key={id}>
                  <ListRow
                    selected={expanded}
                    alignTop
                    onSelect={() => setOpen(expanded ? null : id)}
                    ariaLabel={`${it.headword} (${id})`}
                    title={<HighlightedText text={formsOf(it)} tokens={matcher.tokens} />}
                    tags={<RowTag>{label(labels, KIND_LABEL[it.kind])}</RowTag>}
                    subtitle={
                      <span className="flex flex-wrap items-center gap-x-1.5">
                        <code className="text-[10px]"><HighlightedText text={id} tokens={matcher.tokens} /></code>
                        <span aria-hidden="true">·</span>
                        <span>{uses}</span>
                        <ChevronDown size={11} aria-hidden="true" className={expanded ? 'rotate-180' : undefined} />
                      </span>
                    }
                    actions={
                      <>
                        <InsertMenu labels={labels} item={it} onInsert={onInsert} />
                        <RowActionsMenu
                          label={labels.glossaryPanelRowActions.replace('__id__', id)}
                          confirmMessage={labels.glossaryPanelDeleteConfirm.replace('__id__', id)}
                          onConfirm={() => onDelete(id)}
                        >
                          {(askDelete) => (
                            <>
                              <MenuItem icon={<Pencil size={13} />} onClick={() => onEdit(id)}>{labels.glossaryPanelEdit}</MenuItem>
                              <MenuItem icon={<Trash2 size={13} />} destructive onClick={askDelete}>{labels.glossaryPanelDelete}</MenuItem>
                            </>
                          )}
                        </RowActionsMenu>
                      </>
                    }
                  />
                  {expanded && <EntryDetail labels={labels} item={it} chapterTitles={chapterTitles} onGoTo={onGoTo} />}
                </li>
              );
            })}
          </ul>
        )}
      </PanelBody>
    </div>
  );
}
