'use client';

// The lists of numbered resources (`toc.lists`, #1949): one card per
// resource type the book styles apart from the first contents level, with
// the number column's label, the caption's words and the entry typography.
import { Trash2, Plus } from '../../../../icons/index.js';
import { effectiveResourceTypes, type ResolvedTocConfig, type TocConfig, type TocListConfig, type TocEntryStyleConfig } from 'postext';
import { useSandboxLabels, useSandboxSelector } from '../../../../context/SandboxContext.js';
import { openCard, CollapsibleSection, ItemCard, SelectInput } from '../../../../controls/index.js';
import { ConfirmPopover, IconButton, Button } from '../../../../ui/index.js';
import { SearchScope } from '../../../search/SearchScope.js';
import { EntryStyleFields, infoStyle, omit } from './entryStyleFields.js';

interface TocListsSectionProps {
  raw: TocConfig['lists'];
  resolved: ResolvedTocConfig;
  onChange: (lists: TocConfig['lists'] | undefined) => void;
}

export function TocListsSection({ raw, resolved, onChange }: TocListsSectionProps) {
  const labels = useSandboxLabels();
  const config = useSandboxSelector((s) => s.config);
  const resources = useSandboxSelector((s) => s.resources);
  const types = effectiveResourceTypes(config, resources);
  const lists = raw ?? {};
  const ids = Object.keys(lists);
  const nameOf = (typeId: string) => {
    const type = types.find((t) => t.id === typeId);
    return type ? (type.namePlural ?? type.name) : typeId;
  };
  const write = (next: Record<string, TocListConfig>) => onChange(Object.keys(next).length > 0 ? next : undefined);
  const update = (typeId: string, partial: Partial<TocListConfig>) =>
    write({ ...lists, [typeId]: { ...lists[typeId], ...partial } });
  const resetField = (typeId: string, field: keyof TocListConfig) =>
    write({ ...lists, [typeId]: omit(lists[typeId], field) ?? {} });
  const remove = (typeId: string) => {
    const next = { ...lists };
    delete next[typeId];
    write(next);
  };
  // A new card styles the first type without one.
  const free = types.filter((t) => !(t.id in lists));
  const add = () => {
    const type = free[0];
    if (!type) return;
    openCard('tocLists', type.id);
    write({ ...lists, [type.id]: {} });
  };
  const retype = (from: string, to: string) => {
    if (to === from || to in lists) return;
    write(Object.fromEntries(Object.entries(lists).map(([id, value]) => [id === from ? to : id, value])));
  };

  return (
    <CollapsibleSection
      title={labels.tocLists}
      sectionId="toc-lists"
      onReset={() => onChange(undefined)}
      hasOverrides={ids.length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <p className="px-2 py-1 text-xs" style={infoStyle}>
        {labels.tocListsInfo}
      </p>
      {ids.map((typeId) => {
        const rawList = lists[typeId];
        const shown = resolved.lists[typeId] ?? resolved.list;
        const typeOptions = [typeId, ...free.map((t) => t.id)].map((id) => ({ value: id, label: nameOf(id) }));
        return (
          <SearchScope key={typeId} title={nameOf(typeId)} overridden>
            <ItemCard
              list="tocLists"
              id={typeId}
              title={nameOf(typeId)}
              actions={
                <ConfirmPopover message={labels.tocListDeleteConfirm} onConfirm={() => remove(typeId)}>
                  {({ open }) => (
                    <IconButton label={labels.tocListDelete} icon={<Trash2 size={13} />} destructive onClick={open} />
                  )}
                </ConfirmPopover>
              }
            >
              <SelectInput
                label={labels.tocListType}
                value={typeId}
                options={typeOptions}
                onChange={(v) => retype(typeId, v)}
                tooltip={labels.tocListTypeTooltip}
              />
              <SelectInput
                label={labels.tocListLabel}
                value={shown.label}
                options={[
                  { value: 'number', label: labels.tocListLabelNumber },
                  { value: 'prefixed', label: labels.tocListLabelPrefixed },
                ]}
                onChange={(v) => update(typeId, { label: v === 'prefixed' ? 'prefixed' : 'number' })}
                tooltip={labels.tocListLabelTooltip}
                isDefault={rawList?.label === undefined}
                onReset={() => resetField(typeId, 'label')}
                variant="segmented"
              />
              <SelectInput
                label={labels.tocListCaption}
                value={shown.caption}
                options={[
                  { value: 'full', label: labels.tocListCaptionFull },
                  { value: 'sentence', label: labels.tocListCaptionSentence },
                ]}
                onChange={(v) => update(typeId, { caption: v === 'sentence' ? 'sentence' : 'full' })}
                tooltip={labels.tocListCaptionTooltip}
                isDefault={rawList?.caption === undefined}
                onReset={() => resetField(typeId, 'caption')}
                variant="segmented"
              />
              <EntryStyleFields
                raw={rawList}
                resolved={shown}
                onUpdate={(partial) => update(typeId, partial)}
                onReset={(field: keyof TocEntryStyleConfig) => resetField(typeId, field)}
                fieldIdPrefix={`toc-list-${typeId}`}
                labels={labels}
              />
            </ItemCard>
          </SearchScope>
        );
      })}
      {free.length > 0 && (
        <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={add} className="mt-1">
          {labels.tocListAdd}
        </Button>
      )}
    </CollapsibleSection>
  );
}
