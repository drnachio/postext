'use client';

// One axis of a book's versions (#1960): its name (what the Markdown
// writes in `:::when{audience=teacher}`), its label, its values, the
// default value, a colour and a label per value.
import { Trash2 } from '../../../../icons/index.js';
import type { ConditionAxisConfig } from 'postext';
import { useSandboxLabels } from '../../../../context/SandboxContext.js';
import { ColorPicker, FieldGroup, ItemCard, SelectInput, TextInput } from '../../../../controls/index.js';
import { ConfirmPopover, IconButton } from '../../../../ui/index.js';
import { SearchScope } from '../../../search/SearchScope.js';
import { axisDefault, axisName, parseValues } from './conditionsEdit.js';
import { DraftField } from './DraftField.js';

interface AxisCardProps {
  name: string;
  axis: ConditionAxisConfig;
  otherNames: ReadonlySet<string>;
  onChange: (next: ConditionAxisConfig) => void;
  onRename: (name: string) => void;
  onRemove: () => void;
}

/** The axis without `field` when it is empty. */
function withField<K extends keyof ConditionAxisConfig>(axis: ConditionAxisConfig, field: K, value: ConditionAxisConfig[K] | undefined): ConditionAxisConfig {
  const next = { ...axis };
  if (value === undefined || value === '') delete next[field];
  else next[field] = value;
  return next;
}

export function ConditionAxisCard({ name, axis, otherNames, onChange, onRename, onRemove }: AxisCardProps) {
  const labels = useSandboxLabels();
  const values = axis.values ?? [];
  const fallback = axisDefault(axis);

  const setValues = (text: string) => {
    const list = parseValues(text);
    if (list.length === 0) return;
    // Labels and the default of values no longer listed go with them.
    const kept = Object.fromEntries(Object.entries(axis.labels ?? {}).filter(([v]) => list.includes(v)));
    let next: ConditionAxisConfig = { ...axis, values: list };
    next = withField(next, 'labels', Object.keys(kept).length > 0 ? kept : undefined);
    if (next.default !== undefined && !list.includes(next.default)) delete next.default;
    onChange(next);
  };
  const setValueLabel = (value: string, text: string) => {
    const own = { ...(axis.labels ?? {}) };
    if (text.trim() === '') delete own[value];
    else own[value] = text;
    onChange(withField(axis, 'labels', Object.keys(own).length > 0 ? own : undefined));
  };

  return (
    <SearchScope title={`${axis.label ?? ''} ${name}`} overridden>
      <ItemCard
        list="conditionAxes"
        id={name}
        title={axis.label || name}
        subtitle={axis.label && axis.label !== name ? name : undefined}
        actions={
          <ConfirmPopover message={labels.conditionsAxisDeleteConfirm} onConfirm={onRemove}>
            {({ open }) => <IconButton label={labels.conditionsAxisDelete} icon={<Trash2 size={13} />} destructive onClick={open} />}
          </ConfirmPopover>
        }
      >
        <DraftField
          label={labels.conditionsAxisName}
          tooltip={labels.conditionsAxisNameHint}
          value={name}
          dir="ltr"
          invalid={(text) => {
            const n = axisName(text);
            return n.length === 0 || n === 'output' || n === 'locale' || (n !== name && otherNames.has(n));
          }}
          onCommit={(text) => onRename(axisName(text))}
        />
        <TextInput
          label={labels.conditionsAxisLabel}
          value={axis.label ?? ''}
          placeholder={name}
          onChange={(text) => onChange(withField(axis, 'label', text))}
          isDefault={axis.label === undefined}
          onReset={() => onChange(withField(axis, 'label', undefined))}
        />
        <DraftField
          label={labels.conditionsAxisValues}
          tooltip={labels.conditionsAxisValuesHint}
          value={values.join(', ')}
          dir="ltr"
          invalid={(text) => parseValues(text).length === 0}
          onCommit={setValues}
        />
        {values.length > 0 && (
          <SelectInput
            label={labels.conditionsAxisDefault}
            tooltip={labels.conditionsAxisDefaultHint}
            value={fallback ?? ''}
            options={values.map((v) => ({ value: v, label: axis.labels?.[v] || v }))}
            onChange={(v) => onChange({ ...axis, default: v })}
            isDefault={axis.default === undefined}
            onReset={() => onChange(withField(axis, 'default', undefined))}
          />
        )}
        <ColorPicker
          label={labels.conditionsAxisColor}
          tooltip={labels.conditionsAxisColorHint}
          value={{ hex: axis.color ?? '#808080', model: 'hex' }}
          onChange={(c) => onChange({ ...axis, color: c.hex })}
          isDefault={axis.color === undefined}
          onReset={() => onChange(withField(axis, 'color', undefined))}
          disablePalette
          fieldId={`conditionAxes-${name}-color`}
        />
        {values.length > 0 && (
          <FieldGroup title={labels.conditionsValueLabels}>
            {values.map((v) => (
              <TextInput
                key={v}
                label={v}
                value={axis.labels?.[v] ?? ''}
                placeholder={v}
                onChange={(text) => setValueLabel(v, text)}
                isDefault={axis.labels?.[v] === undefined}
                onReset={() => setValueLabel(v, '')}
              />
            ))}
          </FieldGroup>
        )}
      </ItemCard>
    </SearchScope>
  );
}
