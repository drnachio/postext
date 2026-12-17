'use client';

// Glossaries, abbreviations and symbols (#1961). The entries are content,
// written in `:::terms` blocks of the Markdown and cited with `:gls{id}`;
// these settings say how a first use reads, which uses link to the list,
// which set their definition in the margin (#1989), how the lists
// `:::glossary{list=…}` prints are set, and whether the Checks panel
// reports an entry's words written out where a use was meant (#1991).
import { memo } from 'react';
import { Plus, Trash2 } from '../../../icons/index.js';
import type { PostextConfig } from 'postext';
import { DEFAULT_GLOSSARY_CONFIG, resolveGlossaryConfig, stripGlossaryDefaults } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { CollapsibleSection, ItemCard, ItemCardListActions, moveCardState, openCard, SelectInput, TextInput, ToggleSwitch } from '../../../controls/index.js';
import { Button, ConfirmPopover, IconButton } from '../../../ui/index.js';
import { SearchScope } from '../../search/SearchScope.js';
import { axisName, nextName } from '../text/conditions/conditionsEdit.js';
import { DraftField } from '../text/conditions/DraftField.js';
import { GlossaryMarginSection } from './GlossaryMarginSection.js';

const D = DEFAULT_GLOSSARY_CONFIG;
const infoStyle = { color: 'var(--slate)' } as const;
/** The option that leaves `paragraphStyle` unset. */
const NO_PARAGRAPH_STYLE = '';

// The config types, read off `PostextConfig` (the engine's index names
// none of them).
type GlossaryConfig = NonNullable<PostextConfig['glossary']>;
type FirstUse = NonNullable<GlossaryConfig['firstUse']>;
type Lists = NonNullable<GlossaryConfig['lists']>;
type GlossaryListConfig = Lists[string];

/** Copy of `obj` without `key`; `undefined` when nothing remains. */
function omit<T extends object, K extends keyof T>(obj: T | undefined, key: K): T | undefined {
  if (!obj) return undefined;
  const next = { ...obj };
  delete next[key];
  return Object.keys(next).length > 0 ? next : undefined;
}

/** A list's sort when it sets none: `definition` for the symbols. */
function defaultSort(name: string): NonNullable<GlossaryListConfig['sort']> {
  return name === 'symbols' ? 'definition' : 'alphabetical';
}

function GlossaryListCard({ name, list, otherNames, onChange, onRename, onRemove }: {
  name: string;
  list: GlossaryListConfig;
  otherNames: ReadonlySet<string>;
  onChange: (next: GlossaryListConfig) => void;
  onRename: (name: string) => void;
  onRemove: () => void;
}) {
  const labels = useSandboxLabels();
  const sort = list.sort ?? defaultSort(name);
  const pages = list.pages ?? true;
  const without = (key: keyof GlossaryListConfig) => onChange(omit(list, key) ?? {});
  return (
    <SearchScope title={name} overridden>
      <ItemCard
        list="glossary-lists"
        id={name}
        title={name}
        actions={
          <ConfirmPopover message={labels.glossaryListDeleteConfirm} onConfirm={onRemove}>
            {({ open }) => <IconButton label={labels.glossaryListDelete} icon={<Trash2 size={13} />} destructive onClick={open} />}
          </ConfirmPopover>
        }
      >
        <DraftField
          label={labels.glossaryListName}
          tooltip={labels.glossaryListNameHint}
          value={name}
          dir="ltr"
          invalid={(text) => {
            const n = axisName(text);
            return n.length === 0 || (n !== name && otherNames.has(n));
          }}
          onCommit={(text) => onRename(axisName(text))}
        />
        <SelectInput
          label={labels.glossaryListSort}
          tooltip={labels.glossaryListSortTooltip}
          value={sort}
          variant="segmented"
          stacked
          options={[
            { value: 'alphabetical', label: labels.glossaryListSortAlphabetical },
            { value: 'definition', label: labels.glossaryListSortDefinition },
          ]}
          onChange={(v) => onChange({ ...list, sort: v as NonNullable<GlossaryListConfig['sort']> })}
          isDefault={list.sort === undefined}
          onReset={() => without('sort')}
        />
        <ToggleSwitch
          label={labels.glossaryListPages}
          tooltip={labels.glossaryListPagesTooltip}
          checked={pages}
          onChange={(v) => onChange({ ...list, pages: v })}
          isDefault={list.pages === undefined}
          onReset={() => without('pages')}
        />
      </ItemCard>
    </SearchScope>
  );
}

/** How glossary uses read and how its lists print (`config.glossary`). */
export const GlossarySection = memo(function GlossarySection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.glossary);
  const paragraphStyles = useSandboxSelector((s) => s.config.paragraphStyles) ?? [];
  const resolved = resolveGlossaryConfig(raw);

  const commit = (next: GlossaryConfig | undefined) => {
    dispatch({ type: 'UPDATE_CONFIG', payload: { glossary: stripGlossaryDefaults(next) } });
  };
  const update = (partial: Partial<GlossaryConfig>) => commit({ ...raw, ...partial });
  const resetField = (field: keyof GlossaryConfig) => commit(omit(raw, field));
  const setFirstUse = (firstUse: FirstUse | undefined) => {
    const next: GlossaryConfig = { ...raw };
    if (firstUse === undefined) delete next.firstUse;
    else next.firstUse = firstUse;
    commit(next);
  };
  const updateFirstUse = (partial: Partial<FirstUse>) => setFirstUse({ ...raw?.firstUse, ...partial });
  const resetFirstUse = (field: keyof FirstUse) => setFirstUse(omit(raw?.firstUse, field));
  const unset = (field: keyof GlossaryConfig) => raw?.[field] === undefined;
  const firstUnset = (field: keyof FirstUse) => raw?.firstUse?.[field] === undefined;

  const lists: Lists = raw?.lists ?? {};
  const listNames = Object.keys(lists);
  const writeLists = (next: Lists) => {
    const out: GlossaryConfig = { ...raw };
    if (Object.keys(next).length > 0) out.lists = next;
    else delete out.lists;
    commit(out);
  };
  const addList = () => {
    // The built-in names first, then numbered ones.
    const name = ['main', 'abbreviations', 'symbols'].find((n) => !(n in lists)) ?? nextName('list', listNames);
    openCard('glossary-lists', name);
    writeLists({ ...lists, [name]: {} });
  };
  const renameList = (from: string, to: string) => {
    moveCardState('glossary-lists', from, to);
    writeLists(Object.fromEntries(Object.entries(lists).map(([k, v]) => [k === from ? to : k, v])));
  };

  const style = raw?.paragraphStyle;
  const known = style !== undefined && paragraphStyles.some((p) => p.id === style);
  const paragraphOptions = [
    { value: NO_PARAGRAPH_STYLE, label: labels.glossaryParagraphStyleNone },
    ...paragraphStyles.map((p) => ({ value: p.id, label: p.name || p.id })),
    ...(style !== undefined && !known ? [{ value: style, label: labels.labelStyleParagraphMissing.replace('__id__', style) }] : []),
  ];

  return (
    <CollapsibleSection
      title={labels.glossarySection}
      sectionId="glossary"
      onReset={() => commit(undefined)}
      hasOverrides={raw !== undefined && Object.keys(raw).length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <p className="mb-2 text-xs" style={infoStyle}>
        {labels.glossaryInfo}
      </p>

      <CollapsibleSection
        title={labels.glossaryUses}
        sectionId="glossary-uses"
        onReset={() => commit(omit(omit(raw, 'firstUse'), 'link'))}
        hasOverrides={!unset('firstUse') || !unset('link')}
        resetLabel={labels.reset}
        resetConfirmMessage={labels.resetSectionConfirm}
      >
        <SelectInput
          label={labels.glossaryFirstUseScope}
          tooltip={labels.glossaryFirstUseScopeTooltip}
          value={resolved.firstUse.scope}
          variant="segmented"
          stacked
          options={[
            { value: 'book', label: labels.glossaryScopeBook },
            { value: 'chapter', label: labels.glossaryScopeChapter },
            { value: 'none', label: labels.glossaryScopeNone },
          ]}
          onChange={(v) => updateFirstUse({ scope: v as NonNullable<FirstUse['scope']> })}
          isDefault={firstUnset('scope')}
          onReset={() => resetFirstUse('scope')}
        />
        <SelectInput
          label={labels.glossaryFirstUseForm}
          tooltip={labels.glossaryFirstUseFormTooltip}
          value={resolved.firstUse.form}
          options={[
            { value: 'long-short', label: labels.glossaryFormLongShort },
            { value: 'short-long', label: labels.glossaryFormShortLong },
            { value: 'long', label: labels.glossaryFormLong },
            { value: 'short', label: labels.glossaryFormShort },
          ]}
          onChange={(v) => updateFirstUse({ form: v as NonNullable<FirstUse['form']> })}
          isDefault={firstUnset('form')}
          onReset={() => resetFirstUse('form')}
        />
        <ToggleSwitch
          label={labels.glossaryFirstUseItalic}
          tooltip={labels.glossaryFirstUseItalicTooltip}
          checked={resolved.firstUse.italic}
          onChange={(v) => updateFirstUse({ italic: v })}
          isDefault={firstUnset('italic')}
          onReset={() => resetFirstUse('italic')}
        />
        <SelectInput
          label={labels.glossaryLink}
          tooltip={labels.glossaryLinkTooltip}
          value={resolved.link}
          variant="segmented"
          stacked
          options={[
            { value: 'first', label: labels.glossaryLinkFirst },
            { value: 'all', label: labels.glossaryLinkAll },
            { value: 'none', label: labels.glossaryLinkNone },
          ]}
          onChange={(v) => update({ link: v as NonNullable<GlossaryConfig['link']> })}
          isDefault={unset('link')}
          onReset={() => resetField('link')}
        />
      </CollapsibleSection>

      <GlossaryMarginSection
        raw={raw?.margin}
        onCommit={(margin) => {
          const next: GlossaryConfig = { ...raw };
          if (margin === undefined) delete next.margin;
          else next.margin = margin;
          commit(next);
        }}
      />

      <CollapsibleSection
        title={labels.glossaryChecks}
        sectionId="glossary-checks"
        onReset={() => resetField('checks')}
        hasOverrides={!unset('checks')}
        resetLabel={labels.reset}
        resetConfirmMessage={labels.resetSectionConfirm}
      >
        <ToggleSwitch
          label={labels.glossaryUnmarkedUse}
          tooltip={labels.glossaryUnmarkedUseTooltip}
          checked={resolved.checks?.unmarkedUse ?? false}
          onChange={(v) => update({ checks: { unmarkedUse: v } })}
          isDefault={raw?.checks?.unmarkedUse === undefined}
          onReset={() => resetField('checks')}
        />
      </CollapsibleSection>

      <CollapsibleSection
        title={labels.glossaryEntries}
        sectionId="glossary-entries"
        onReset={() => commit(omit(omit(omit(omit(omit(raw, 'onlyUsed'), 'separator'), 'pagesSeparator'), 'paragraphStyle'), 'boldHeadword'))}
        hasOverrides={(['onlyUsed', 'separator', 'pagesSeparator', 'paragraphStyle', 'boldHeadword'] as const).some((k) => !unset(k))}
        resetLabel={labels.reset}
        resetConfirmMessage={labels.resetSectionConfirm}
      >
        <ToggleSwitch
          label={labels.glossaryOnlyUsed}
          tooltip={labels.glossaryOnlyUsedTooltip}
          checked={resolved.onlyUsed}
          onChange={(v) => update({ onlyUsed: v })}
          isDefault={resolved.onlyUsed === D.onlyUsed}
          onReset={() => resetField('onlyUsed')}
        />
        <SelectInput
          label={labels.glossaryParagraphStyle}
          tooltip={labels.glossaryParagraphStyleTooltip}
          value={style ?? NO_PARAGRAPH_STYLE}
          options={paragraphOptions}
          onChange={(v) => (v === NO_PARAGRAPH_STYLE ? resetField('paragraphStyle') : update({ paragraphStyle: v }))}
          isDefault={unset('paragraphStyle')}
          onReset={() => resetField('paragraphStyle')}
        />
        <ToggleSwitch
          label={labels.glossaryBoldHeadword}
          tooltip={labels.glossaryBoldHeadwordTooltip}
          checked={resolved.boldHeadword}
          onChange={(v) => update({ boldHeadword: v })}
          isDefault={resolved.boldHeadword === D.boldHeadword}
          onReset={() => resetField('boldHeadword')}
        />
        <TextInput
          label={labels.glossarySeparator}
          tooltip={labels.glossarySeparatorTooltip}
          value={resolved.separator}
          onChange={(v) => update({ separator: v })}
          isDefault={unset('separator')}
          onReset={() => resetField('separator')}
          widthCh={6}
        />
        <TextInput
          label={labels.glossaryPagesSeparator}
          tooltip={labels.glossaryPagesSeparatorTooltip}
          value={resolved.pagesSeparator}
          onChange={(v) => update({ pagesSeparator: v })}
          isDefault={unset('pagesSeparator')}
          onReset={() => resetField('pagesSeparator')}
          widthCh={6}
        />
      </CollapsibleSection>

      <CollapsibleSection
        title={labels.glossaryLists}
        sectionId="glossary-lists"
        onReset={() => writeLists({})}
        hasOverrides={listNames.length > 0}
        resetLabel={labels.reset}
        resetConfirmMessage={labels.resetSectionConfirm}
      >
        {listNames.length === 0 && <p className="mb-2 text-xs" style={infoStyle}>{labels.glossaryListsEmpty}</p>}
        <ItemCardListActions list="glossary-lists" ids={listNames} />
        {listNames.map((name) => (
          <GlossaryListCard
            key={name}
            name={name}
            list={lists[name]!}
            otherNames={new Set(listNames.filter((n) => n !== name))}
            onChange={(next) => writeLists({ ...lists, [name]: next })}
            onRename={(to) => renameList(name, to)}
            onRemove={() => writeLists(Object.fromEntries(Object.entries(lists).filter(([k]) => k !== name)))}
          />
        ))}
        <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={addList} className="mt-1">
          {labels.glossaryListAdd}
        </Button>
      </CollapsibleSection>
    </CollapsibleSection>
  );
});
