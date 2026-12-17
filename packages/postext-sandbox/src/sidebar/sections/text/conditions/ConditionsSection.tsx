'use client';

// The versions of a book (#1960): the axes it varies on (`audience`,
// `region`…), named variants (a value for some axes each) and the version
// the previews and exports build (`conditions.active`). The Markdown marks
// content with them (`:::when{audience=teacher}`); the `output` axis is set
// by each preview and export, never here.
import { memo, useState } from 'react';
import { Plus, Trash2 } from '../../../../icons/index.js';
import type { ConditionAxisConfig, ConditionsConfig, ConditionValues } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../../context/SandboxContext.js';
import { CollapsibleSection, FieldGroup, ItemCard, ItemCardListActions, moveCardState, openCard, SelectInput, ToggleSwitch } from '../../../../controls/index.js';
import { Button, ConfirmPopover, IconButton } from '../../../../ui/index.js';
import { SearchScope } from '../../../search/SearchScope.js';
import { ConditionAxisCard } from './ConditionAxisCard.js';
import { activeChoice, axisName, conditionsPatch, nextName, removeAxis, removeVariant, renameAxis, renameVariant, setAxisValue, setReview, valueLabel } from './conditionsEdit.js';
import { ReviewLegend } from './ReviewLegend.js';
import { DraftField } from './DraftField.js';

/** The option of a values-by-axis select that leaves the axis to its
 *  default. */
const UNSET = '\u0000unset';

/** One select per axis: a value, or the axis's default. */
export function AxisValueSelects({ axes, values, onChange }: {
  axes: Record<string, ConditionAxisConfig>;
  values: ConditionValues;
  onChange: (next: ConditionValues) => void;
}) {
  const labels = useSandboxLabels();
  return (
    <>
      {Object.entries(axes).map(([name, axis]) => (
        <SelectInput
          key={name}
          label={axis.label || name}
          value={values[name] ?? UNSET}
          options={[
            { value: UNSET, label: labels.conditionsUnset },
            ...(axis.values ?? []).map((v) => ({ value: v, label: valueLabel(axis, v) })),
          ]}
          onChange={(v) => onChange(setAxisValue(values, name, v === UNSET ? undefined : v))}
          isDefault={values[name] === undefined}
          onReset={() => onChange(setAxisValue(values, name, undefined))}
        />
      ))}
    </>
  );
}

function VariantCard({ name, values, axes, otherNames, onChange, onRename, onRemove }: {
  name: string;
  values: ConditionValues;
  axes: Record<string, ConditionAxisConfig>;
  otherNames: ReadonlySet<string>;
  onChange: (next: ConditionValues) => void;
  onRename: (name: string) => void;
  onRemove: () => void;
}) {
  const labels = useSandboxLabels();
  return (
    <SearchScope title={name} overridden>
      <ItemCard
        list="conditionVariants"
        id={name}
        title={name}
        actions={
          <ConfirmPopover message={labels.conditionsVariantDeleteConfirm} onConfirm={onRemove}>
            {({ open }) => <IconButton label={labels.conditionsVariantDelete} icon={<Trash2 size={13} />} destructive onClick={open} />}
          </ConfirmPopover>
        }
      >
        <DraftField
          label={labels.conditionsVariantName}
          tooltip={labels.conditionsVariantNameHint}
          value={name}
          dir="ltr"
          invalid={(text) => {
            const n = axisName(text);
            return n.length === 0 || (n !== name && otherNames.has(n));
          }}
          onCommit={(text) => onRename(axisName(text))}
        />
        <AxisValueSelects axes={axes} values={values} onChange={onChange} />
      </ItemCard>
    </SearchScope>
  );
}

const CUSTOM = '\u0000custom';
const DEFAULTS = '\u0000defaults';

export const ConditionsSection = memo(function ConditionsSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.conditions);
  const conditions: ConditionsConfig = raw ?? {};
  const axes = conditions.axes ?? {};
  const variants = conditions.variants ?? {};
  const axisNames = Object.keys(axes);
  const variantNames = Object.keys(variants);
  const choice = activeChoice(conditions);
  // "Custom" picked with no value set yet: the active version is still the
  // axes' defaults, but the selects show.
  const [customPicked, setCustomPicked] = useState(false);

  const write = (next: ConditionsConfig) => dispatch({ type: 'UPDATE_CONFIG', payload: conditionsPatch(next) });
  const addAxis = () => {
    const name = nextName('axis', axisNames);
    openCard('conditionAxes', name);
    write({ ...conditions, axes: { ...axes, [name]: { values: ['a', 'b'] } } });
  };
  const addVariant = () => {
    const name = nextName('variant', variantNames);
    openCard('conditionVariants', name);
    write({ ...conditions, variants: { ...variants, [name]: {} } });
  };
  const setActive = (active: ConditionsConfig['active']) => {
    const next = { ...conditions, active };
    if (active === undefined) delete next.active;
    write(next);
  };

  const activeValue = choice.kind === 'variant' ? choice.name : choice.kind === 'custom' || customPicked ? CUSTOM : DEFAULTS;
  const pickActive = (v: string) => {
    setCustomPicked(v === CUSTOM);
    setActive(v === DEFAULTS ? undefined : v === CUSTOM ? (choice.kind === 'variant' ? { ...variants[choice.name] } : choice.kind === 'custom' ? choice.values : undefined) : v);
  };

  return (
    <CollapsibleSection
      title={labels.conditionsSection}
      sectionId="conditions"
      onReset={() => dispatch({ type: 'UPDATE_CONFIG', payload: { conditions: undefined } })}
      hasOverrides={raw !== undefined && Object.keys(raw).length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.conditionsResetConfirm}
    >
      <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>{labels.conditionsOutputNote}</p>
      <FieldGroup title={labels.conditionsAxesGroup}>
        {axisNames.length === 0 && <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>{labels.conditionsAxesEmpty}</p>}
        <ItemCardListActions list="conditionAxes" ids={axisNames} />
        {axisNames.map((name) => (
          <ConditionAxisCard
            key={name}
            name={name}
            axis={axes[name]!}
            otherNames={new Set(axisNames.filter((n) => n !== name))}
            onChange={(axis) => write({ ...conditions, axes: { ...axes, [name]: axis } })}
            onRename={(to) => {
              moveCardState('conditionAxes', name, to);
              write(renameAxis(conditions, name, to));
            }}
            onRemove={() => write(removeAxis(conditions, name))}
          />
        ))}
        <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={addAxis} className="mt-1">
          {labels.conditionsAxisAdd}
        </Button>
      </FieldGroup>
      <FieldGroup title={labels.conditionsVariantsGroup}>
        {variantNames.length === 0 && <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>{labels.conditionsVariantsEmpty}</p>}
        <ItemCardListActions list="conditionVariants" ids={variantNames} />
        {variantNames.map((name) => (
          <VariantCard
            key={name}
            name={name}
            values={variants[name]!}
            axes={axes}
            otherNames={new Set(variantNames.filter((n) => n !== name))}
            onChange={(values) => write({ ...conditions, variants: { ...variants, [name]: values } })}
            onRename={(to) => {
              moveCardState('conditionVariants', name, to);
              write(renameVariant(conditions, name, to));
            }}
            onRemove={() => write(removeVariant(conditions, name))}
          />
        ))}
        <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={addVariant} className="mt-1">
          {labels.conditionsVariantAdd}
        </Button>
      </FieldGroup>
      {axisNames.length > 0 && (
        <FieldGroup title={labels.conditionsActive} description={labels.conditionsActiveHint}>
          <SelectInput
            label={labels.conditionsActive}
            value={activeValue}
            options={[
              { value: DEFAULTS, label: labels.conditionsActiveDefaults },
              ...variantNames.map((v) => ({ value: v, label: v })),
              { value: CUSTOM, label: labels.conditionsActiveCustom },
            ]}
            onChange={pickActive}
            isDefault={activeValue === DEFAULTS}
            onReset={() => pickActive(DEFAULTS)}
          />
          {activeValue === CUSTOM && (
            <AxisValueSelects axes={axes} values={choice.kind === 'custom' ? choice.values : {}} onChange={(values) => setActive(values)} />
          )}
          {/* conditions.review (#1983): every version at once, marked. */}
          <ToggleSwitch
            label={labels.conditionsReview}
            tooltip={labels.conditionsReviewHint}
            checked={conditions.review === true}
            onChange={(on) => write(setReview(conditions, on))}
            isDefault={conditions.review !== true}
            onReset={() => write(setReview(conditions, false))}
          />
          {conditions.review === true && <ReviewLegend axes={axes} />}
        </FieldGroup>
      )}
    </CollapsibleSection>
  );
});
