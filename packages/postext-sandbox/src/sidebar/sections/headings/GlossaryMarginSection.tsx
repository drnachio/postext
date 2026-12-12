'use client';

// Definitions in the margin (#1989): `glossary.margin`, an entry's
// definition beside the line of its use, in the margin or in a side column
// kept for floats.
import type { PostextConfig } from 'postext';
import { DEFAULT_GLOSSARY_MARGIN_CONFIG, resolveGlossaryMarginConfig } from 'postext';
import { useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { CollapsibleSection, DimensionInput, NestedGroup, NumberInput, SelectInput, ToggleSwitch } from '../../../controls/index.js';

type GlossaryConfig = NonNullable<PostextConfig['glossary']>;
type MarginConfig = NonNullable<GlossaryConfig['margin']>;

const D = DEFAULT_GLOSSARY_MARGIN_CONFIG;
const infoStyle = { color: 'var(--slate)' } as const;
/** The option that leaves `paragraphStyle` unset. */
const NO_PARAGRAPH_STYLE = '';
const UNITS: ['mm', 'pt', 'em', 'cm', 'in'] = ['mm', 'pt', 'em', 'cm', 'in'];
/** The width a fixed width starts at. */
const START_WIDTH = { value: 40, unit: 'mm' } as const;

/** The `margin` part of `config.glossary`; `onCommit` writes it back
 *  (undefined: none set). */
export function GlossaryMarginSection({ raw, onCommit }: {
  raw: MarginConfig | undefined;
  onCommit: (next: MarginConfig | undefined) => void;
}) {
  const labels = useSandboxLabels();
  const paragraphStyles = useSandboxSelector((s) => s.config.paragraphStyles) ?? [];
  const m = resolveGlossaryMarginConfig(raw);
  const update = (partial: Partial<MarginConfig>) => onCommit({ ...raw, ...partial });
  const reset = (field: keyof MarginConfig) => {
    if (!raw) return;
    const next = { ...raw };
    delete next[field];
    onCommit(Object.keys(next).length > 0 ? next : undefined);
  };
  const unset = (field: keyof MarginConfig) => raw?.[field] === undefined;

  const style = raw?.paragraphStyle;
  const known = style !== undefined && paragraphStyles.some((p) => p.id === style);
  const paragraphOptions = [
    { value: NO_PARAGRAPH_STYLE, label: labels.glossaryMarginParagraphStyleNone },
    ...paragraphStyles.map((p) => ({ value: p.id, label: p.name || p.id })),
    ...(style !== undefined && !known ? [{ value: style, label: labels.labelStyleParagraphMissing.replace('__id__', style) }] : []),
  ];

  return (
    <CollapsibleSection
      title={labels.glossaryMargin}
      sectionId="glossary-margin"
      onReset={() => onCommit(undefined)}
      hasOverrides={raw !== undefined && Object.keys(raw).length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <p className="mb-2 text-xs" style={infoStyle}>
        {labels.glossaryMarginInfo}
      </p>
      <ToggleSwitch
        label={labels.glossaryMarginEnabled}
        tooltip={labels.glossaryMarginEnabledTooltip}
        checked={m.enabled}
        onChange={(v) => update({ enabled: v })}
        isDefault={unset('enabled')}
        onReset={() => reset('enabled')}
      />
      {m.enabled && (
        <NestedGroup>
          <SelectInput
            label={labels.glossaryMarginUse}
            tooltip={labels.glossaryMarginUseTooltip}
            value={m.use}
            variant="segmented"
            stacked
            options={[
              { value: 'first', label: labels.glossaryMarginUseFirst },
              { value: 'firstPerChapter', label: labels.glossaryMarginUseFirstPerChapter },
              { value: 'every', label: labels.glossaryMarginUseEvery },
            ]}
            onChange={(v) => update({ use: v as MarginConfig['use'] })}
            isDefault={unset('use')}
            onReset={() => reset('use')}
          />
          <SelectInput
            label={labels.glossaryMarginSide}
            tooltip={labels.glossaryMarginSideTooltip}
            value={m.side}
            variant="segmented"
            stacked
            options={[
              { value: 'outer', label: labels.glossaryMarginSideOuter },
              { value: 'inner', label: labels.glossaryMarginSideInner },
              { value: 'left', label: labels.glossaryMarginSideLeft },
              { value: 'right', label: labels.glossaryMarginSideRight },
            ]}
            onChange={(v) => update({ side: v as MarginConfig['side'] })}
            isDefault={unset('side')}
            onReset={() => reset('side')}
          />
          <SelectInput
            label={labels.glossaryMarginParagraphStyle}
            tooltip={labels.glossaryMarginParagraphStyleTooltip}
            value={style ?? NO_PARAGRAPH_STYLE}
            options={paragraphOptions}
            onChange={(v) => (v === NO_PARAGRAPH_STYLE ? reset('paragraphStyle') : update({ paragraphStyle: v }))}
            isDefault={unset('paragraphStyle')}
            onReset={() => reset('paragraphStyle')}
          />
          <ToggleSwitch
            label={labels.glossaryMarginHeadword}
            tooltip={labels.glossaryMarginHeadwordTooltip}
            checked={m.headword}
            onChange={(v) => update({ headword: v })}
            isDefault={unset('headword')}
            onReset={() => reset('headword')}
          />
          <DimensionInput
            label={labels.glossaryMarginGap}
            tooltip={labels.glossaryMarginGapTooltip}
            value={m.gap}
            onChange={(gap) => update({ gap })}
            min={0}
            step={0.5}
            units={UNITS}
            isDefault={unset('gap')}
            onReset={() => reset('gap')}
          />
          <ToggleSwitch
            label={labels.glossaryMarginFixedWidth}
            tooltip={labels.glossaryMarginFixedWidthTooltip}
            checked={m.width !== undefined}
            onChange={(v) => (v ? update({ width: START_WIDTH }) : reset('width'))}
            isDefault={unset('width')}
            onReset={() => reset('width')}
          />
          {m.width !== undefined && (
            <DimensionInput
              label={labels.glossaryMarginWidth}
              tooltip={labels.glossaryMarginWidthTooltip}
              value={m.width}
              onChange={(width) => update({ width })}
              min={1}
              step={0.5}
              units={UNITS}
              isDefault={false}
              onReset={() => reset('width')}
            />
          )}
          <DimensionInput
            label={labels.glossaryMarginSpacing}
            tooltip={labels.glossaryMarginSpacingTooltip}
            value={m.spacing}
            onChange={(spacing) => update({ spacing })}
            min={0}
            step={0.1}
            units={UNITS}
            isDefault={unset('spacing')}
            onReset={() => reset('spacing')}
          />
          <NumberInput
            label={labels.glossaryMarginMaxLines}
            tooltip={labels.glossaryMarginMaxLinesTooltip}
            value={m.maxLines}
            onChange={(v) => update({ maxLines: Math.max(1, Math.round(v)) })}
            min={1}
            max={40}
            step={1}
            isDefault={m.maxLines === D.maxLines}
            onReset={() => reset('maxLines')}
          />
          <SelectInput
            label={labels.glossaryMarginFallback}
            tooltip={labels.glossaryMarginFallbackTooltip}
            value={m.fallback}
            variant="segmented"
            stacked
            options={[
              { value: 'footnote', label: labels.glossaryMarginFallbackFootnote },
              { value: 'none', label: labels.glossaryMarginFallbackNone },
            ]}
            onChange={(v) => update({ fallback: v as MarginConfig['fallback'] })}
            isDefault={unset('fallback')}
            onReset={() => reset('fallback')}
          />
        </NestedGroup>
      )}
    </CollapsibleSection>
  );
}
