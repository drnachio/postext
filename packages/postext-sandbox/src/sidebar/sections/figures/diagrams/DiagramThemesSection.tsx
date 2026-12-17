'use client';

// The book's own diagram themes (#1958, `diagramThemes`): each extends a
// built-in theme (or another of the book's) and sets what differs, picked
// by `diagrams.theme` or a fence's `theme="…"`.
import { memo, useMemo, useState } from 'react';
import { Plus, Trash2 } from '../../../../icons/index.js';
import { DIAGRAM_THEME_IDS, diagramLookOf } from 'postext';
import type { ColorValue, DiagramClassConfig, DiagramStyleLayer, DiagramThemeConfig, DiagramTypeName, Dimension, PostextConfig } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../../context/SandboxContext.js';
import { CollapsibleSection, ColorPicker, DimensionInput, FieldGroup, ItemCard, ItemCardListActions, moveCardState, openCard, SelectInput, ToggleSwitch } from '../../../../controls/index.js';
import { FieldRow } from '../../../../controls/FieldRow.js';
import { Button, ConfirmPopover, IconButton } from '../../../../ui/index.js';
import { SearchScope } from '../../../search/SearchScope.js';
import { DiagramLayerFields } from './DiagramLayerFields.js';
import { DiagramClassCard } from './DiagramClassesSection.js';
import { builtInThemeLabel, diagramTypeLabel, DIAGRAM_TYPES, nextId, slugId } from './diagramOptions.js';

const inputClass = 'min-w-0 flex-1 rounded border bg-transparent px-1.5 py-1 text-xs';
const inputStyle = { borderColor: 'var(--pt-control-border)', color: 'var(--foreground)' } as const;
const OWN_KEYS = new Set(['id', 'name', 'extends', 'sketch', 'grid', 'classes', 'types', 'sourceStyles']);

function layerOf(theme: DiagramThemeConfig): DiagramStyleLayer | undefined {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(theme)) if (!OWN_KEYS.has(k) && v !== undefined) out[k] = v;
  return Object.keys(out).length > 0 ? (out as DiagramStyleLayer) : undefined;
}

interface ThemeCardProps {
  theme: DiagramThemeConfig;
  config: PostextConfig;
  otherIds: Set<string>;
  onChange: (next: DiagramThemeConfig) => void;
  onRename: (id: string) => void;
  onRemove: () => void;
}

function DiagramThemeCard({ theme, config, otherIds, onChange, onRename, onRemove }: ThemeCardProps) {
  const labels = useSandboxLabels();
  const [idDraft, setIdDraft] = useState(theme.id);
  const [type, setType] = useState<DiagramTypeName>('flowchart');
  const slug = slugId(idDraft);
  const taken = slug.length > 0 && slug !== theme.id && (otherIds.has(slug) || (DIAGRAM_THEME_IDS as readonly string[]).includes(slug));
  const look = useMemo(() => diagramLookOf(config, 'flowchart', theme.id), [config, theme.id]);
  const typeLook = useMemo(() => diagramLookOf(config, type, theme.id), [config, type, theme.id]);
  const set = <K extends keyof DiagramThemeConfig>(field: K, value: DiagramThemeConfig[K] | undefined) => {
    const next = { ...theme };
    if (value === undefined) delete next[field];
    else next[field] = value;
    onChange(next);
  };
  const setLayer = (layer: DiagramStyleLayer | undefined) => {
    const own: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(theme)) if (OWN_KEYS.has(k)) own[k] = v;
    onChange({ ...own, ...(layer ?? {}) } as DiagramThemeConfig);
  };
  const setTypeLayer = (layer: DiagramStyleLayer | undefined) => {
    const next = { ...(theme.types ?? {}) };
    if (layer) next[type] = layer;
    else delete next[type];
    set('types', Object.keys(next).length > 0 ? next : undefined);
  };
  const classes = theme.classes ?? [];
  const setClasses = (next: DiagramClassConfig[]) => set('classes', next.length > 0 ? next : undefined);
  const commitId = () => {
    if (slug.length === 0 || taken) { setIdDraft(theme.id); return; }
    setIdDraft(slug);
    if (slug !== theme.id) onRename(slug);
  };
  const pt = (px: number): Dimension => ({ value: Math.round(((px * 72) / look.dpi) * 100) / 100, unit: 'pt' });
  const grid = theme.grid;

  return (
    <SearchScope title={`${theme.name ?? ''} ${theme.id}`} overridden>
      <ItemCard
        list="diagramThemes"
        id={theme.id}
        styleId={theme.id}
        title={theme.name || theme.id}
        subtitle={theme.name && theme.name !== theme.id ? theme.id : undefined}
        actions={
          <ConfirmPopover message={labels.diagramThemeDeleteConfirm} onConfirm={onRemove}>
            {({ open }) => <IconButton label={labels.diagramThemeDelete} icon={<Trash2 size={13} />} destructive onClick={open} />}
          </ConfirmPopover>
        }
      >
        <div className="mb-2 flex flex-col gap-2">
          <FieldRow stacked label={labels.idLabel} tooltip={labels.diagramThemeIdHint} className="mb-0">
            <input
              dir="ltr"
              type="text"
              value={idDraft}
              onChange={(e) => setIdDraft(e.target.value)}
              onBlur={commitId}
              onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); e.currentTarget.blur(); } }}
              aria-label={labels.idLabel}
              className={inputClass}
              style={{ ...inputStyle, borderColor: slug.length === 0 || taken ? 'var(--destructive)' : 'var(--rule)' }}
            />
          </FieldRow>
          <FieldRow stacked label={labels.scoreStyleNameLabel} className="mb-0">
            <input
              dir="auto"
              type="text"
              value={theme.name ?? ''}
              onChange={(e) => set('name', e.target.value.length > 0 ? e.target.value : undefined)}
              aria-label={labels.scoreStyleNameLabel}
              placeholder={theme.id}
              className={inputClass}
              style={inputStyle}
            />
          </FieldRow>
        </div>
        <SelectInput
          label={labels.diagramThemeExtends}
          value={theme.extends ?? 'book'}
          options={[
            ...DIAGRAM_THEME_IDS.map((id) => ({ value: id, label: builtInThemeLabel(id, labels) })),
            ...[...otherIds].map((id) => ({ value: id, label: id })),
          ]}
          onChange={(v) => set('extends', v)}
          tooltip={labels.diagramThemeExtendsTooltip}
          isDefault={theme.extends === undefined}
          onReset={() => set('extends', undefined)}
        />
        <ToggleSwitch label={labels.diagramThemeSketch} checked={theme.sketch ?? look.sketch} onChange={(v) => set('sketch', v)} tooltip={labels.diagramThemeSketchTooltip} isDefault={theme.sketch === undefined} onReset={() => set('sketch', undefined)} />
        <ToggleSwitch
          label={labels.diagramThemeGrid}
          checked={grid !== undefined || look.grid !== null}
          onChange={(v) => set('grid', v ? { color: { hex: look.grid?.color ?? '#c8d4e6', model: 'hex' } } : undefined)}
          isDefault={grid === undefined}
          onReset={() => set('grid', undefined)}
        />
        {(grid !== undefined || look.grid !== null) && (
          <>
            <ColorPicker
              label={labels.diagramThemeGridColor}
              value={grid?.color ?? ({ hex: look.grid?.color ?? '#c8d4e6', model: 'hex' } as ColorValue)}
              onChange={(v) => set('grid', { ...(grid ?? {}), color: v })}
              isDefault={grid?.color === undefined}
              onReset={() => set('grid', grid?.step ? { step: grid.step } : undefined)}
              fieldId={`diagramThemes-${theme.id}-grid`}
            />
            <DimensionInput
              label={labels.diagramThemeGridStep}
              value={grid?.step ?? pt(look.grid?.step ?? 12)}
              onChange={(v) => set('grid', { ...(grid ?? {}), step: v })}
              units={['pt', 'mm', 'px']}
              isDefault={grid?.step === undefined}
              onReset={() => set('grid', grid?.color ? { color: grid.color } : undefined)}
            />
          </>
        )}
        <SelectInput
          label={labels.diagramsSourceStyles}
          value={theme.sourceStyles ?? look.sourceStyles}
          variant="segmented"
          options={[
            { value: 'classes', label: labels.diagramsSourceStylesClasses },
            { value: 'ignore', label: labels.diagramsSourceStylesIgnore },
            { value: 'honour', label: labels.diagramsSourceStylesHonour },
          ]}
          onChange={(v) => set('sourceStyles', v as DiagramThemeConfig['sourceStyles'])}
          isDefault={theme.sourceStyles === undefined}
          onReset={() => set('sourceStyles', undefined)}
        />
        <FieldGroup title={labels.diagramsLookGroup}>
          <DiagramLayerFields layer={layerOf(theme)} look={look} onChange={setLayer} fieldIdPrefix={`diagramThemes-${theme.id}`} />
        </FieldGroup>
        <FieldGroup title={labels.diagramsTypeLook}>
          <SelectInput
            label={labels.diagramsType}
            value={type}
            options={DIAGRAM_TYPES.map((t) => ({ value: t, label: diagramTypeLabel(t, labels) }))}
            onChange={(v) => setType(v as DiagramTypeName)}
            isDefault
          />
          <DiagramLayerFields key={type} layer={theme.types?.[type]} look={typeLook} onChange={setTypeLayer} fieldIdPrefix={`diagramThemes-${theme.id}-${type}`} />
        </FieldGroup>
        <FieldGroup title={labels.diagramClassesSection}>
          {classes.map((cls) => (
            <DiagramClassCard
              key={cls.id}
              cls={cls}
              look={look}
              otherIds={new Set(classes.filter((c) => c.id !== cls.id).map((c) => c.id))}
              onChange={(next) => setClasses(classes.map((c) => (c.id === cls.id ? next : c)))}
              onRename={(id) => setClasses(classes.map((c) => (c.id === cls.id ? { ...c, id } : c)))}
              onRemove={() => setClasses(classes.filter((c) => c.id !== cls.id))}
            />
          ))}
          <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={() => setClasses([...classes, { id: nextId('class', new Set(classes.map((c) => c.id))) }])} className="mt-1">
            {labels.diagramClassAdd}
          </Button>
        </FieldGroup>
      </ItemCard>
    </SearchScope>
  );
}

export const DiagramThemesSection = memo(function DiagramThemesSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const config = useSandboxSelector((s) => s.config);
  const themes = config.diagramThemes ?? [];

  const write = (next: DiagramThemeConfig[]) => {
    dispatch({ type: 'UPDATE_CONFIG', payload: { diagramThemes: next.length > 0 ? next : undefined } });
  };
  const add = () => {
    const id = nextId('theme', new Set(themes.map((t) => t.id)));
    openCard('diagramThemes', id);
    write([...themes, { id, name: labels.diagramThemeNewName, extends: config.diagrams?.theme ?? 'book' }]);
  };

  return (
    <CollapsibleSection
      title={labels.diagramThemesSection}
      sectionId="diagramThemes"
      hasOverrides={themes.length > 0}
      onReset={() => write([])}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.diagramThemesResetConfirm}
    >
      {themes.length === 0 && <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>{labels.diagramThemesEmpty}</p>}
      <ItemCardListActions list="diagramThemes" ids={themes.map((t) => t.id)} />
      {themes.map((theme) => (
        <DiagramThemeCard
          key={theme.id}
          theme={theme}
          config={config}
          otherIds={new Set(themes.filter((t) => t.id !== theme.id).map((t) => t.id))}
          onChange={(next) => write(themes.map((t) => (t.id === theme.id ? next : t)))}
          onRename={(id) => {
            moveCardState('diagramThemes', theme.id, id);
            // The book's theme follows its rename.
            write(themes.map((t) => (t.id === theme.id ? { ...t, id } : t.extends === theme.id ? { ...t, extends: id } : t)));
            if (config.diagrams?.theme === theme.id) dispatch({ type: 'UPDATE_CONFIG', payload: { diagrams: { ...config.diagrams, theme: id } } });
          }}
          onRemove={() => write(themes.filter((t) => t.id !== theme.id))}
        />
      ))}
      <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={add} className="mt-1">
        {labels.diagramThemeAdd}
      </Button>
    </CollapsibleSection>
  );
});
