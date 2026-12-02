'use client';

import type {
  CaptionNoteStyleConfig,
  CaptionPosition,
  CaptionStyleConfig,
  Dimension,
  DimensionUnit,
  ResolvedCaptionStyleConfig,
  TextAlign,
} from 'postext';
import { useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { separatorFromOption, separatorOption, separatorOptions, type SeparatorChoice } from '../../settings/eastAsianOptions.js';
import { dimensionToPx, resolveBodyTextConfig } from 'postext';
import { LINE_HEIGHT_UNITS } from '../text/BodyTextSection/constants.js';
import {
  CollapsibleSection,
  ColorPicker,
  DimensionInput,
  FontPicker,
  SelectInput,
  ToggleSwitch,
} from '../../../controls/index.js';
import { flowSideLabels, useRightToLeftFlow } from '../../settings/flowSides.js';
import { FigureStyleField } from '../../settings/FigureStyleField.js';

const FONT_SIZE_UNITS: DimensionUnit[] = ['pt', 'px', 'em'];
/** Between the label and the number: 图 1-1 or 图1-1. */
const LABEL_NUMBER_GAPS: readonly SeparatorChoice[] = ['nbsp', 'none'];
/** After the number: "Figure 1.7. Title", "Figure 1.7: Title", "图1-1　标题". */
const LABEL_SEPARATORS: readonly SeparatorChoice[] = ['stop', 'colon', 'space', 'ideographic'];
const GAP_UNITS: DimensionUnit[] = ['em', 'pt', 'px'];

export interface CaptionStyleFieldsProps {
  /** The partial config being edited (unset keys inherit). */
  raw: CaptionStyleConfig | undefined;
  /** Fully resolved values shown in the controls. */
  resolved: ResolvedCaptionStyleConfig;
  /** Merge `partial` into `raw`. */
  update: (partial: Partial<CaptionStyleConfig>) => void;
  /** Delete one key from `raw` (back to inherited). */
  resetField: (field: keyof CaptionStyleConfig) => void;
  /** Prefix for the persisted open/closed state of the sub-groups. */
  sectionIdPrefix: string;
  /** Prefix for colour-picker field ids. */
  fieldIdPrefix: string;
}

/** The caption-style control set shared by the global *Captions* section and
 *  the per-resource-type override editor. Every control shows the resolved
 *  value and offers a per-field reset whenever the key is set in `raw`, so an
 *  override only ever contains the keys the user touched. */
export function CaptionStyleFields({
  raw,
  resolved: cs,
  update,
  resetField,
  sectionIdPrefix,
  fieldIdPrefix,
}: CaptionStyleFieldsProps) {
  const labels = useSandboxLabels();
  const side = flowSideLabels(useRightToLeftFlow(), labels.alignLeft, labels.alignRight);
  const unset = (field: keyof CaptionStyleConfig) => raw?.[field] === undefined;
  // The leading a caption or a note takes when it sets none: the body's,
  // in proportion to its size.
  const bodyText = useSandboxSelector((s) => s.config.bodyText);
  const body = resolveBodyTextConfig(bodyText);
  const bodyFontPx = dimensionToPx(body.fontSize, 96);
  const bodyRatio = bodyFontPx > 0 ? dimensionToPx(body.lineHeight, 96, bodyFontPx) / bodyFontPx : 1.4;
  const naturalLeading: Dimension = { value: Math.round(bodyRatio * 100) / 100, unit: 'em' };

  const updateNote = (partial: Partial<CaptionNoteStyleConfig>) => {
    update({ note: { ...raw?.note, ...partial } });
  };
  const resetNoteField = (field: keyof CaptionNoteStyleConfig) => {
    if (!raw?.note) return;
    const next = { ...raw.note };
    delete next[field];
    if (Object.keys(next).length > 0) update({ note: next });
    else resetField('note');
  };
  const noteUnset = (field: keyof CaptionNoteStyleConfig) => raw?.note?.[field] === undefined;

  const alignOptions = [
    { value: 'left', label: side.left },
    { value: 'center', label: labels.alignCenter },
    { value: 'right', label: side.right },
  ];
  const positionOptions = [
    { value: 'below', label: labels.captionPositionBelow },
    { value: 'above', label: labels.captionPositionAbove },
  ];

  return (
    <>
      <FontPicker
        label={labels.fontLabel}
        value={cs.fontFamily}
        onChange={(v) => update({ fontFamily: v })}
        isDefault={unset('fontFamily')}
        onReset={() => resetField('fontFamily')}
      />
      <FigureStyleField
        value={raw?.figureStyle}
        inherits
        onChange={(v) => update({ figureStyle: v })}
        onReset={() => resetField('figureStyle')}
      />
      <DimensionInput
        label={labels.sizeLabel}
        value={cs.fontSize}
        onChange={(v) => update({ fontSize: v })}
        min={1}
        units={FONT_SIZE_UNITS}
        isDefault={unset('fontSize')}
        onReset={() => resetField('fontSize')}
      />
      <DimensionInput
        label={labels.captionLineHeight}
        tooltip={labels.captionLineHeightTooltip}
        value={cs.lineHeight ?? naturalLeading}
        onChange={(v) => update({ lineHeight: v })}
        min={0.5}
        step={0.05}
        units={LINE_HEIGHT_UNITS}
        isDefault={unset('lineHeight')}
        onReset={() => resetField('lineHeight')}
      />
      <SelectInput
        label={labels.alignmentLabel} tooltip={labels.alignmentHelp}
        value={cs.align}
        options={[...alignOptions, { value: 'justify', label: labels.bodyTextAlignJustify }]}
        onChange={(v) => update({ align: v as TextAlign })}
        isDefault={unset('align')}
        onReset={() => resetField('align')}
      />
      <ToggleSwitch
        label={labels.bodyHyphenation}
        tooltip={labels.captionHyphenationTooltip}
        checked={cs.hyphenation}
        onChange={(v) => update({ hyphenation: v })}
        isDefault={unset('hyphenation')}
        onReset={() => resetField('hyphenation')}
      />
      <SelectInput
        label={labels.captionPosition}
        value={cs.position}
        options={positionOptions}
        onChange={(v) => update({ position: v as CaptionPosition })}
        tooltip={labels.captionPositionTooltip}
        isDefault={unset('position')}
        onReset={() => resetField('position')}
      />
      <DimensionInput
        label={labels.captionGap}
        value={cs.gap}
        onChange={(v) => update({ gap: v })}
        min={0}
        step={0.05}
        units={GAP_UNITS}
        isDefault={unset('gap')}
        onReset={() => resetField('gap')}
      />

      <CollapsibleSection title={labels.captionBarGroup} sectionId={`${sectionIdPrefix}.bar`} variant="subsection">
        <ToggleSwitch
          label={labels.captionBar}
          checked={cs.backgroundEnabled}
          onChange={(v) => update({ backgroundEnabled: v })}
          tooltip={labels.captionBarTooltip}
          isDefault={unset('backgroundEnabled')}
          onReset={() => resetField('backgroundEnabled')}
        />
        {cs.backgroundEnabled && (
          <>
            <ColorPicker
              label={labels.backgroundColorLabel}
              value={cs.background}
              onChange={(v) => update({ background: v })}
              isDefault={unset('background')}
              onReset={() => resetField('background')}
              fieldId={`${fieldIdPrefix}-background`}
            />
            <DimensionInput
              label={labels.captionPadding}
              value={cs.padding}
              onChange={(v) => update({ padding: v })}
              min={0}
              step={0.05}
              units={GAP_UNITS}
              isDefault={unset('padding')}
              onReset={() => resetField('padding')}
            />
          </>
        )}
      </CollapsibleSection>

      <CollapsibleSection title={labels.captionLabelGroup} sectionId={`${sectionIdPrefix}.label`} variant="subsection">
        <ToggleSwitch
          label={labels.bold} tooltip={labels.boldHelp}
          checked={cs.labelBold}
          onChange={(v) => update({ labelBold: v })}
          isDefault={unset('labelBold')}
          onReset={() => resetField('labelBold')}
        />
        <ToggleSwitch
          label={labels.italic} tooltip={labels.italicHelp}
          checked={cs.labelItalic}
          onChange={(v) => update({ labelItalic: v })}
          isDefault={unset('labelItalic')}
          onReset={() => resetField('labelItalic')}
        />
        <ColorPicker
          label={labels.colorLabel}
          value={cs.labelColor}
          onChange={(v) => update({ labelColor: v })}
          isDefault={unset('labelColor')}
          onReset={() => resetField('labelColor')}
          fieldId={`${fieldIdPrefix}-labelColor`}
        />
        <SelectInput
          label={labels.captionLabelNumberGap}
          value={separatorOption(cs.labelNumberGap, LABEL_NUMBER_GAPS)}
          options={separatorOptions(labels, LABEL_NUMBER_GAPS, cs.labelNumberGap)}
          onChange={(v) => {
            const gap = separatorFromOption(v);
            if (gap !== undefined) update({ labelNumberGap: gap });
          }}
          tooltip={labels.captionLabelNumberGapTooltip}
          isDefault={unset('labelNumberGap')}
          onReset={() => resetField('labelNumberGap')}
        />
        <SelectInput
          label={labels.captionLabelSeparator}
          value={separatorOption(cs.labelSeparator, LABEL_SEPARATORS)}
          options={separatorOptions(labels, LABEL_SEPARATORS, cs.labelSeparator)}
          onChange={(v) => {
            const sep = separatorFromOption(v);
            if (sep !== undefined) update({ labelSeparator: sep });
          }}
          tooltip={labels.captionLabelSeparatorTooltip}
          isDefault={unset('labelSeparator')}
          onReset={() => resetField('labelSeparator')}
        />
        <ToggleSwitch
          label={labels.captionLabelOwnLine}
          tooltip={labels.captionLabelOwnLineTooltip}
          checked={cs.labelLine === 'own'}
          onChange={(own) => update({ labelLine: own ? 'own' : 'inline' })}
          isDefault={unset('labelLine')}
          onReset={() => resetField('labelLine')}
        />
        {cs.labelLine === 'own' && (
          <SelectInput
            label={labels.alignmentLabel} tooltip={labels.alignmentHelp}
            value={cs.labelAlign ?? (cs.align === 'center' || cs.align === 'right' ? cs.align : 'left')}
            options={alignOptions}
            onChange={(v) => update({ labelAlign: v as 'left' | 'center' | 'right' })}
            isDefault={unset('labelAlign')}
            onReset={() => resetField('labelAlign')}
          />
        )}
      </CollapsibleSection>

      <CollapsibleSection title={labels.captionDescriptionGroup} sectionId={`${sectionIdPrefix}.description`} variant="subsection">
        <ToggleSwitch
          label={labels.italic} tooltip={labels.italicHelp}
          checked={cs.descriptionItalic}
          onChange={(v) => update({ descriptionItalic: v })}
          isDefault={unset('descriptionItalic')}
          onReset={() => resetField('descriptionItalic')}
        />
        <ColorPicker
          label={labels.colorLabel}
          value={cs.color}
          onChange={(v) => update({ color: v })}
          isDefault={unset('color')}
          onReset={() => resetField('color')}
          fieldId={`${fieldIdPrefix}-color`}
        />
      </CollapsibleSection>

      <CollapsibleSection title={labels.captionNoteGroup} sectionId={`${sectionIdPrefix}.note`} variant="subsection">
        <DimensionInput
          label={labels.sizeLabel}
          value={cs.note.fontSize}
          onChange={(v) => updateNote({ fontSize: v })}
          min={1}
          units={FONT_SIZE_UNITS}
          isDefault={noteUnset('fontSize')}
          onReset={() => resetNoteField('fontSize')}
        />
        <DimensionInput
          label={labels.captionLineHeight}
          tooltip={labels.captionLineHeightTooltip}
          value={cs.note.lineHeight ?? naturalLeading}
          onChange={(v) => updateNote({ lineHeight: v })}
          min={0.5}
          step={0.05}
          units={LINE_HEIGHT_UNITS}
          isDefault={noteUnset('lineHeight')}
          onReset={() => resetNoteField('lineHeight')}
        />
        <ColorPicker
          label={labels.colorLabel}
          value={cs.note.color}
          onChange={(v) => updateNote({ color: v })}
          isDefault={noteUnset('color')}
          onReset={() => resetNoteField('color')}
          fieldId={`${fieldIdPrefix}-noteColor`}
        />
        <ToggleSwitch
          label={labels.italic} tooltip={labels.italicHelp}
          checked={cs.note.italic}
          onChange={(v) => updateNote({ italic: v })}
          isDefault={noteUnset('italic')}
          onReset={() => resetNoteField('italic')}
        />
        <SelectInput
          label={labels.alignmentLabel} tooltip={labels.alignmentHelp}
          value={cs.note.align}
          options={[...alignOptions, { value: 'justify', label: labels.bodyTextAlignJustify }]}
          onChange={(v) => updateNote({ align: v as TextAlign })}
          isDefault={noteUnset('align')}
          onReset={() => resetNoteField('align')}
        />
        <ToggleSwitch
          label={labels.bodyHyphenation}
          tooltip={labels.captionHyphenationTooltip}
          checked={cs.note.hyphenation}
          onChange={(v) => updateNote({ hyphenation: v })}
          isDefault={noteUnset('hyphenation')}
          onReset={() => resetNoteField('hyphenation')}
        />
        <DimensionInput
          label={labels.captionGap}
          value={cs.note.gap}
          onChange={(v) => updateNote({ gap: v })}
          min={0}
          step={0.05}
          units={GAP_UNITS}
          isDefault={noteUnset('gap')}
          onReset={() => resetNoteField('gap')}
        />
      </CollapsibleSection>
    </>
  );
}
