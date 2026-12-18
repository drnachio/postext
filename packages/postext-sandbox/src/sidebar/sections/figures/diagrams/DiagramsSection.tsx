'use client';

// Diagrams written as code (#1958): whether ```mermaid fences are drawn,
// their theme, how they fit their column, which colours of the source are
// kept, the print limits, and the book's own look over the theme (for
// every type, then for one type).
import { memo, useMemo, useState } from 'react';
import { DEFAULT_DIAGRAMS_CONFIG, DIAGRAM_FORMAT_NAMES, DIAGRAM_FORMATS, DIAGRAM_THEME_IDS, diagramLookOf, effectiveResourceTypes } from 'postext';
import type { DiagramInput, DiagramsConfig, DiagramStyleLayer, DiagramTypeName } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../../context/SandboxContext.js';
import { CollapsibleSection, DimensionInput, FieldGroup, NumberInput, SelectInput, ToggleSwitch } from '../../../../controls/index.js';
import { DiagramLayerFields } from './DiagramLayerFields.js';
import { builtInThemeLabel, diagramTypeLabel, DIAGRAM_TYPES } from './diagramOptions.js';

const OWN_KEYS = new Set(['enabled', 'inputs', 'theme', 'resourceType', 'fit', 'minScale', 'align', 'classes', 'types', 'sourceStyles', 'print', 'stepReveal']);

/** The style layer `diagrams` carries (its `font`, `node` … keys). */
function layerOf(raw: DiagramsConfig | undefined): DiagramStyleLayer | undefined {
  if (!raw) return undefined;
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(raw)) if (!OWN_KEYS.has(k) && v !== undefined) out[k] = v;
  return Object.keys(out).length > 0 ? (out as DiagramStyleLayer) : undefined;
}

export const DiagramsSection = memo(function DiagramsSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const config = useSandboxSelector((s) => s.config);
  const raw = config.diagrams;
  const themes = config.diagramThemes ?? [];
  const [type, setType] = useState<DiagramTypeName>('flowchart');
  const look = useMemo(() => diagramLookOf(config, 'flowchart'), [config]);
  const typeLook = useMemo(() => diagramLookOf(config, type), [config, type]);
  const d = DEFAULT_DIAGRAMS_CONFIG;

  const write = (next: DiagramsConfig | undefined) => {
    const clean = next && Object.keys(next).length > 0 ? next : undefined;
    dispatch({ type: 'UPDATE_CONFIG', payload: { diagrams: clean } });
  };
  const update = (partial: Partial<DiagramsConfig>) => write({ ...raw, ...partial });
  const resetField = (field: keyof DiagramsConfig) => {
    if (!raw) return;
    const next = { ...raw };
    delete next[field];
    write(next);
  };
  const unset = (field: keyof DiagramsConfig) => raw?.[field] === undefined;
  const setLayer = (layer: DiagramStyleLayer | undefined) => {
    const own: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(raw ?? {})) if (OWN_KEYS.has(k)) own[k] = v;
    write({ ...own, ...(layer ?? {}) } as DiagramsConfig);
  };
  const setTypeLayer = (layer: DiagramStyleLayer | undefined) => {
    const next = { ...(raw?.types ?? {}) };
    if (layer) next[type] = layer;
    else delete next[type];
    update({ types: Object.keys(next).length > 0 ? next : undefined });
  };
  const setPrint = <K extends 'minStrokeWidth' | 'minTextSize' | 'thickenStrokes'>(field: K, v: NonNullable<DiagramsConfig['print']>[K] | undefined) => {
    const next = { ...(raw?.print ?? {}) };
    if (v !== undefined) next[field] = v;
    else delete next[field];
    update({ print: Object.keys(next).length > 0 ? next : undefined });
  };

  // The fence languages drawn (#1969): all four unless the book names fewer.
  const inputs: readonly DiagramInput[] = raw?.inputs ?? d.inputs;
  const setInput = (lang: DiagramInput, on: boolean) => {
    const next = DIAGRAM_FORMATS.filter((x) => (x === lang ? on : inputs.includes(x)));
    if (next.length === DIAGRAM_FORMATS.length) resetField('inputs');
    else update({ inputs: next });
  };

  const themeOptions = [
    ...DIAGRAM_THEME_IDS.map((id) => ({ value: id, label: builtInThemeLabel(id, labels) })),
    ...themes.map((t) => ({ value: t.id, label: t.name || t.id })),
  ];
  const typeOptions = effectiveResourceTypes(config).map((t) => ({ value: t.id, label: t.name || t.id }));

  return (
    <CollapsibleSection
      title={labels.diagramsSection}
      sectionId="diagrams"
      onReset={() => write(undefined)}
      hasOverrides={raw !== undefined && Object.keys(raw).length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <ToggleSwitch
        label={labels.diagramsEnabled}
        checked={raw?.enabled ?? d.enabled}
        onChange={(v) => update({ enabled: v })}
        tooltip={labels.diagramsEnabledTooltip}
        isDefault={unset('enabled')}
        onReset={() => resetField('enabled')}
      />
      <FieldGroup title={labels.diagramsInputs} description={labels.diagramsInputsTooltip}>
        {DIAGRAM_FORMATS.map((lang) => (
          <ToggleSwitch
            key={lang}
            label={DIAGRAM_FORMAT_NAMES[lang]}
            checked={inputs.includes(lang)}
            onChange={(v) => setInput(lang, v)}
            isDefault={unset('inputs')}
            onReset={() => resetField('inputs')}
          />
        ))}
      </FieldGroup>
      <SelectInput
        label={labels.diagramsTheme}
        value={raw?.theme ?? d.theme}
        options={themeOptions}
        onChange={(v) => update({ theme: v })}
        tooltip={labels.diagramsThemeTooltip}
        isDefault={unset('theme')}
        onReset={() => resetField('theme')}
      />
      <SelectInput
        label={labels.diagramsResourceType}
        value={raw?.resourceType ?? d.resourceType}
        options={typeOptions}
        onChange={(v) => update({ resourceType: v })}
        tooltip={labels.diagramsResourceTypeTooltip}
        isDefault={unset('resourceType')}
        onReset={() => resetField('resourceType')}
      />
      <SelectInput
        label={labels.diagramsFit}
        value={raw?.fit ?? d.fit}
        variant="segmented"
        options={[
          { value: 'column', label: labels.diagramsFitColumn },
          { value: 'natural', label: labels.diagramsFitNatural },
        ]}
        onChange={(v) => update({ fit: v as DiagramsConfig['fit'] })}
        tooltip={labels.diagramsFitTooltip}
        isDefault={unset('fit')}
        onReset={() => resetField('fit')}
      />
      <NumberInput
        label={labels.diagramsMinScale}
        value={raw?.minScale ?? d.minScale}
        onChange={(v) => update({ minScale: v })}
        min={0.1}
        max={1}
        step={0.05}
        tooltip={labels.diagramsMinScaleTooltip}
        isDefault={unset('minScale')}
        onReset={() => resetField('minScale')}
      />
      <SelectInput
        label={labels.diagramsAlign}
        value={raw?.align ?? d.align}
        variant="segmented"
        options={[
          { value: 'left', label: labels.alignLeft },
          { value: 'center', label: labels.alignCenter },
          { value: 'right', label: labels.alignRight },
        ]}
        onChange={(v) => update({ align: v as DiagramsConfig['align'] })}
        isDefault={unset('align')}
        onReset={() => resetField('align')}
      />
      <SelectInput
        label={labels.diagramsSourceStyles}
        value={raw?.sourceStyles ?? look.sourceStyles}
        variant="segmented"
        options={[
          { value: 'classes', label: labels.diagramsSourceStylesClasses },
          { value: 'ignore', label: labels.diagramsSourceStylesIgnore },
          { value: 'honour', label: labels.diagramsSourceStylesHonour },
        ]}
        onChange={(v) => update({ sourceStyles: v as DiagramsConfig['sourceStyles'] })}
        tooltip={labels.diagramsSourceStylesTooltip}
        isDefault={unset('sourceStyles')}
        onReset={() => resetField('sourceStyles')}
      />
      <ToggleSwitch
        label={labels.diagramsStepReveal}
        checked={raw?.stepReveal ?? d.stepReveal}
        onChange={(v) => update({ stepReveal: v })}
        tooltip={labels.diagramsStepRevealTooltip}
        isDefault={unset('stepReveal')}
        onReset={() => resetField('stepReveal')}
      />
      <FieldGroup title={labels.diagramsPrintGroup} description={labels.diagramsPrintGroupTooltip}>
        <DimensionInput
          label={labels.diagramsMinStrokeWidth}
          value={raw?.print?.minStrokeWidth ?? d.print.minStrokeWidth}
          onChange={(v) => setPrint('minStrokeWidth', v)}
          min={0}
          step={0.05}
          units={['pt', 'mm']}
          isDefault={raw?.print?.minStrokeWidth === undefined}
          onReset={() => setPrint('minStrokeWidth', undefined)}
        />
        <DimensionInput
          label={labels.diagramsMinTextSize}
          value={raw?.print?.minTextSize ?? d.print.minTextSize}
          onChange={(v) => setPrint('minTextSize', v)}
          min={0}
          step={0.5}
          units={['pt', 'mm']}
          isDefault={raw?.print?.minTextSize === undefined}
          onReset={() => setPrint('minTextSize', undefined)}
        />
        <ToggleSwitch
          label={labels.diagramsThickenStrokes}
          checked={raw?.print?.thickenStrokes ?? d.print.thickenStrokes}
          onChange={(v) => setPrint('thickenStrokes', v)}
          tooltip={labels.diagramsThickenStrokesTooltip}
          isDefault={raw?.print?.thickenStrokes === undefined}
          onReset={() => setPrint('thickenStrokes', undefined)}
        />
      </FieldGroup>
      <FieldGroup title={labels.diagramsLookGroup} description={labels.diagramsLookGroupTooltip}>
        <DiagramLayerFields layer={layerOf(raw)} look={look} onChange={setLayer} fieldIdPrefix="diagrams" />
      </FieldGroup>
      <FieldGroup title={labels.diagramsTypeLook} description={labels.diagramsTypeLookTooltip}>
        <SelectInput
          label={labels.diagramsType}
          value={type}
          options={DIAGRAM_TYPES.map((t) => ({ value: t, label: diagramTypeLabel(t, labels) }))}
          onChange={(v) => setType(v as DiagramTypeName)}
          isDefault
        />
        <DiagramLayerFields key={type} layer={raw?.types?.[type]} look={typeLook} onChange={setTypeLayer} fieldIdPrefix={`diagrams-types-${type}`} />
      </FieldGroup>
    </CollapsibleSection>
  );
});
