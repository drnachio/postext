'use client';

// The book's variables (#1960): `:var{name}` in the Markdown and
// `{var.name}` in running heads and box designs print a variable's value.
// A value is one text, or one per value of an axis (`$by`), with a value
// for the rest (`$default`).
import { memo } from 'react';
import { Plus, Trash2 } from '../../../../icons/index.js';
import type { VariableByAxis, VariablesConfig } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../../context/SandboxContext.js';
import { CollapsibleSection, FieldGroup, ItemCard, ItemCardListActions, moveCardState, openCard, SelectInput, TextInput } from '../../../../controls/index.js';
import { Button, ConfirmPopover, IconButton } from '../../../../ui/index.js';
import { SearchScope } from '../../../search/SearchScope.js';
import { axisName, nextName, valueLabel } from './conditionsEdit.js';
import { DraftField } from './DraftField.js';

type Variable = VariablesConfig[string];

/** A variable read as one value per value of `axis`: what it printed as
 *  one text becomes the value for the rest. */
export function variableByAxis(variable: Variable, axis: string): VariableByAxis {
  if (typeof variable === 'string') return { $by: axis, ...(variable !== '' ? { $default: variable } : {}) };
  return { ...variable, $by: axis };
}

/** A variable read as one text: the value for the rest, else the first. */
export function variableAsText(variable: Variable): string {
  if (typeof variable === 'string') return variable;
  if (variable.$default !== undefined) return variable.$default;
  return Object.entries(variable).find(([k, v]) => !k.startsWith('$') && typeof v === 'string')?.[1] ?? '';
}

function VariableCard({ name, variable, otherNames, onChange, onRename, onRemove }: {
  name: string;
  variable: Variable;
  otherNames: ReadonlySet<string>;
  onChange: (next: Variable) => void;
  onRename: (name: string) => void;
  onRemove: () => void;
}) {
  const labels = useSandboxLabels();
  const axes = useSandboxSelector((s) => s.config.conditions?.axes) ?? {};
  const axisNames = Object.keys(axes);
  const byAxis = typeof variable === 'object';
  const setOne = (value: string, text: string | undefined) => {
    if (typeof variable !== 'object') return;
    const next: VariableByAxis = { ...variable };
    if (text === undefined || text === '') delete next[value];
    else next[value] = text;
    onChange(next);
  };
  const setFallback = (text: string | undefined) => {
    if (typeof variable !== 'object') return;
    const next: VariableByAxis = { ...variable };
    if (text === undefined || text === '') delete next.$default;
    else next.$default = text;
    onChange(next);
  };
  const axis = byAxis ? axes[variable.$by] : undefined;

  return (
    <SearchScope title={name} overridden>
      <ItemCard
        list="variables"
        id={name}
        title={name}
        subtitle={variableAsText(variable) || undefined}
        actions={
          <ConfirmPopover message={labels.variableDeleteConfirm} onConfirm={onRemove}>
            {({ open }) => <IconButton label={labels.variableDelete} icon={<Trash2 size={13} />} destructive onClick={open} />}
          </ConfirmPopover>
        }
      >
        <DraftField
          label={labels.variableName}
          tooltip={labels.variableNameHint}
          value={name}
          dir="ltr"
          invalid={(text) => {
            const n = axisName(text);
            return n.length === 0 || (n !== name && otherNames.has(n));
          }}
          onCommit={(text) => onRename(axisName(text))}
        />
        {axisNames.length > 0 && (
          <SelectInput
            label={labels.variableMode}
            value={byAxis ? 'axis' : 'one'}
            options={[
              { value: 'one', label: labels.variableModeOne },
              { value: 'axis', label: labels.variableModeByAxis },
            ]}
            onChange={(v) => onChange(v === 'axis' ? variableByAxis(variable, axisNames[0]!) : variableAsText(variable))}
            variant="segmented"
            isDefault={!byAxis}
          />
        )}
        {!byAxis ? (
          <TextInput label={labels.variableValue} value={variable} onChange={(text) => onChange(text)} />
        ) : (
          <>
            <SelectInput
              label={labels.variableAxis}
              value={variable.$by}
              options={[...new Set([...axisNames, variable.$by])].map((a) => ({ value: a, label: axes[a]?.label || a }))}
              onChange={(a) => onChange({ ...variable, $by: a })}
            />
            <FieldGroup title={labels.variableValues}>
              {(axis?.values ?? []).map((v) => (
                <TextInput
                  key={v}
                  label={valueLabel(axis, v)}
                  value={typeof variable[v] === 'string' ? variable[v]! : ''}
                  onChange={(text) => setOne(v, text)}
                  isDefault={variable[v] === undefined}
                  onReset={() => setOne(v, undefined)}
                />
              ))}
              <TextInput
                label={labels.variableFallback}
                tooltip={labels.variableFallbackHint}
                value={variable.$default ?? ''}
                onChange={(text) => setFallback(text)}
                isDefault={variable.$default === undefined}
                onReset={() => setFallback(undefined)}
              />
            </FieldGroup>
          </>
        )}
      </ItemCard>
    </SearchScope>
  );
}

export const VariablesSection = memo(function VariablesSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.variables);
  const variables: VariablesConfig = raw ?? {};
  const names = Object.keys(variables);

  const write = (next: VariablesConfig) => dispatch({ type: 'UPDATE_CONFIG', payload: { variables: Object.keys(next).length > 0 ? next : undefined } });
  const add = () => {
    const name = nextName('variable', names);
    openCard('variables', name);
    write({ ...variables, [name]: '' });
  };
  const rename = (from: string, to: string) => {
    moveCardState('variables', from, to);
    write(Object.fromEntries(Object.entries(variables).map(([k, v]) => [k === from ? to : k, v])));
  };

  return (
    <CollapsibleSection
      title={labels.variablesSection}
      sectionId="variables"
      onReset={() => write({})}
      hasOverrides={names.length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.variablesResetConfirm}
    >
      {names.length === 0 && <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>{labels.variablesEmpty}</p>}
      <ItemCardListActions list="variables" ids={names} />
      {names.map((name) => (
        <VariableCard
          key={name}
          name={name}
          variable={variables[name]!}
          otherNames={new Set(names.filter((n) => n !== name))}
          onChange={(next) => write({ ...variables, [name]: next })}
          onRename={(to) => rename(name, to)}
          onRemove={() => write(Object.fromEntries(Object.entries(variables).filter(([k]) => k !== name)))}
        />
      ))}
      <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={add} className="mt-1">
        {labels.variableAdd}
      </Button>
    </CollapsibleSection>
  );
});
