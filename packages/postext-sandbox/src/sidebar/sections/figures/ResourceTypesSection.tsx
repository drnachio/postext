'use client';

import { memo } from 'react';
import { Plus, Trash2 } from '../../../icons/index.js';
import type {
  CaptionStyleConfig,
  ResourceType,
  ResourceCounterFormat,
  ResourceCounterReset,
  ResourcePlacement,
  FloatShrinkMode,
} from 'postext';
import {
  DEFAULT_FLOAT_MIN_SCALE,
  defaultResourceTypes,
  mergeCaptionStyle,
  resolveBodyTextConfig,
  resolveCaptionStyleConfig,
} from 'postext';
import {
  useSandboxDispatch,
  useSandboxLabels,
  useSandboxSelector,
  useSandboxResources,
} from '../../../context/SandboxContext.js';
import { counterFormatOptions, resetOnOptions } from '../../settings/counterOptions.js';
import { CollapsibleSection, DimensionInput, ItemCard, ItemCardListActions, openCard, NumberInput, SelectInput, ToggleSwitch } from '../../../controls/index.js';
import { wrapChoiceOf } from '../../settings/textWrap.js';
import { captionSideOf, captionSideValue } from '../../settings/captionSide.js';
import { PlacementWidthField } from '../../../panels/resources/PlacementWidthField.js';
import { isInlinePosition } from '../../../panels/resources/inlinePosition.js';
import { Button, ConfirmPopover, IconButton } from '../../../ui/index.js';
import { FieldRow } from '../../../controls/FieldRow.js';
import { SearchScope } from '../../search/SearchScope.js';
import { CaptionStyleFields } from './CaptionStyleFields.js';
import { NumberingScopeField } from './NumberingScopeField.js';
import { renderResourceTypePreview, resourceCounterFormat } from './resourceTypePreview.js';
import { documentDigits, documentLanguage } from '../../../context/documentDirection.js';
import { flowSideLabels, useRightToLeftFlow } from '../../settings/flowSides.js';
import { GridSnapFields } from '../../settings/GridSnapFields.js';
import { MULTIPLE_COLUMNS_MAX } from '../../settings/multipleColumns.js';

function newTypeId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `restype-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

const inputClass = 'min-w-0 flex-1 rounded border bg-transparent px-1.5 py-1 text-xs';
const inputStyle = { borderColor: 'var(--pt-control-border)', color: 'var(--foreground)' } as const;
const labelStyle = { color: 'var(--slate)', fontSize: 11, lineHeight: '14px' } as const;

interface FieldProps {
  label: string;
  tooltip?: string;
  children: React.ReactNode;
}

function Field({ label, tooltip, children }: FieldProps) {
  return (
    <FieldRow stacked label={label} tooltip={tooltip} className="mb-0">
      {children}
    </FieldRow>
  );
}

export const ResourceTypesSection = memo(function ResourceTypesSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const config = useSandboxSelector((s) => s.config);
  const locale = useSandboxSelector((s) => s.locale);
  const resources = useSandboxResources();
  const floatSide = flowSideLabels(useRightToLeftFlow(), labels.headerFooterElementAlignLeft, labels.headerFooterElementAlignRight);
  const types: ResourceType[] = config.resourceTypes ?? defaultResourceTypes(locale);
  // The previews number in the document's digits, as the pages do.
  const language = documentLanguage(config, locale ?? 'en');
  const digits = documentDigits(config.numerals, language);
  const isDefault = config.resourceTypes === undefined;
  // The document's default for a type that sets no shrink (#626).
  const floatShrinkMode: FloatShrinkMode = config.layout?.floatShrink?.mode ?? 'never';
  const floatShrinkMinScale = config.layout?.floatShrink?.minScale ?? DEFAULT_FLOAT_MIN_SCALE;
  // Per-type caption overrides are shown merged over the resolved global
  // caption style so every control displays the value that will render.
  const globalCaption = resolveCaptionStyleConfig(
    config.captionStyle,
    resolveBodyTextConfig(config.bodyText),
    language,
  );
  const counterFormats = counterFormatOptions(labels);
  const resetOns = resetOnOptions(labels);

  const writeTypes = (next: ResourceType[]) => {
    dispatch({
      type: 'UPDATE_CONFIG',
      payload: { resourceTypes: next },
    });
  };

  const addType = () => {
    const type: ResourceType = {
      id: newTypeId(),
      name: labels.resourceTypeNewName,
      namePlural: '',
      shortLabel: '',
      numberingTemplate: '{h1}.{n}',
      resetOn: 'h1',
      counterFormat: 'decimal',
      captionPrefix: '',
    };
    openCard('resourceTypes', type.id);
    writeTypes([...types, type]);
  };

  const updateType = (id: string, partial: Partial<ResourceType>) => {
    const next = types.map((t) => (t.id === id ? { ...t, ...partial } : t));
    writeTypes(next);
  };

  const removeType = (id: string) => {
    const next = types.filter((t) => t.id !== id);
    writeTypes(next);
  };

  /** Merge into a type's `defaultPlacement`; an empty value drops the key. */
  const updateTypePlacement = (type: ResourceType, partial: Partial<ResourcePlacement>) => {
    const next: ResourcePlacement = { ...type.defaultPlacement };
    for (const [k, v] of Object.entries(partial) as [keyof ResourcePlacement, ResourcePlacement[keyof ResourcePlacement]][]) {
      if (v === undefined || (v as unknown) === '') delete next[k];
      else (next as Record<string, unknown>)[k] = v;
    }
    updateType(type.id, { defaultPlacement: Object.keys(next).length > 0 ? next : undefined });
  };

  /** Merge into a type's partial `captionStyle`, keeping untouched keys unset. */
  const updateTypeCaptionStyle = (type: ResourceType, partial: Partial<CaptionStyleConfig>) => {
    updateType(type.id, { captionStyle: { ...type.captionStyle, ...partial } });
  };
  const resetTypeCaptionField = (type: ResourceType, field: keyof CaptionStyleConfig) => {
    if (!type.captionStyle) return;
    const next = { ...type.captionStyle };
    delete next[field];
    updateType(type.id, { captionStyle: Object.keys(next).length > 0 ? next : undefined });
  };

  return (
    <CollapsibleSection
      title={labels.resourceTypesSection}
      sectionId="resource-types"
      hasOverrides={!isDefault || config.numbering !== undefined}
      onReset={() => dispatch({ type: 'UPDATE_CONFIG', payload: { resourceTypes: undefined, numbering: undefined } })}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resourceTypesResetConfirm}
    >
      <NumberingScopeField />
      {types.length === 0 && (
        <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>
          {labels.resourceTypesEmpty}
        </p>
      )}
      <ItemCardListActions list="resourceTypes" ids={types.map((t) => t.id)} />
      {types.map((type) => {
        const usageCount = resources.filter((r) => r.typeId === type.id).length;
        const confirmMessage = (
          <>
            <div style={{ fontWeight: 500, marginBottom: usageCount > 0 ? 6 : 0 }}>
              {labels.resourceTypeDeleteConfirm}
            </div>
            {usageCount > 0 && (
              <div style={{ color: 'var(--slate)', fontSize: 11, lineHeight: '14px' }}>
                {usageCount === 1
                  ? labels.resourceTypeDeleteUsageOne
                  : labels.resourceTypeDeleteUsageMany.replace('__count__', String(usageCount))}
              </div>
            )}
          </>
        );

        return (
          <SearchScope key={type.id} title={`${type.name} ${type.id}`} overridden={!isDefault}>
          <ItemCard
            list="resourceTypes"
            id={type.id}
            title={type.name || type.id}
            subtitle={type.name && type.name !== type.id ? type.id : undefined}
            actions={
              <ConfirmPopover message={confirmMessage} onConfirm={() => removeType(type.id)}>
                {({ open }) => (
                  <IconButton label={labels.resourceTypeDelete} icon={<Trash2 size={13} />} destructive onClick={open} />
                )}
              </ConfirmPopover>
            }
          >

            <div className="flex flex-col gap-2">
              <Field label={labels.idLabel} tooltip={labels.styleIdHelp}>
                <input
                  dir="ltr"
                  type="text"
                  value={type.id}
                  readOnly
                  disabled
                  aria-label={labels.resourceTypeIdAria}
                  className={inputClass}
                  style={{ ...inputStyle, color: 'var(--slate)', cursor: 'not-allowed' }}
                />
              </Field>
              <Field label={labels.resourceTypeNameLabel} tooltip={labels.resourceTypeNameTooltip}>
                <input
                  dir="auto"
                  type="text"
                  value={type.name}
                  onChange={(e) => updateType(type.id, { name: e.target.value })}
                  aria-label={labels.resourceTypeNameAria}
                  className={inputClass}
                  style={inputStyle}
                />
              </Field>
              <Field label={labels.resourceTypeNamePluralLabel} tooltip={labels.resourceTypeNamePluralTooltip}>
                <input
                  dir="auto"
                  type="text"
                  value={type.namePlural ?? ''}
                  onChange={(e) => updateType(type.id, { namePlural: e.target.value })}
                  aria-label={labels.resourceTypeNamePluralAria}
                  className={inputClass}
                  style={inputStyle}
                />
              </Field>
              <Field label={labels.resourceTypeShortLabelLabel} tooltip={labels.resourceTypeShortLabelTooltip}>
                <input
                  dir="auto"
                  type="text"
                  value={type.shortLabel}
                  onChange={(e) => updateType(type.id, { shortLabel: e.target.value })}
                  aria-label={labels.resourceTypeShortLabelAria}
                  className={inputClass}
                  style={inputStyle}
                />
              </Field>
              <Field label={labels.resourceTypeNumberingLabel} tooltip={labels.resourceTypeNumberingTooltip}>
                <input
                  dir="ltr"
                  type="text"
                  value={type.numberingTemplate}
                  onChange={(e) => updateType(type.id, { numberingTemplate: e.target.value })}
                  aria-label={labels.resourceTypeNumberingAria}
                  placeholder="{h1}.{n}"
                  className={inputClass}
                  style={inputStyle}
                />
              </Field>
              <Field label={labels.resourceTypeResetCounterLabel} tooltip={labels.resourceTypeResetCounterTooltip}>
                <select
                  value={type.resetOn}
                  onChange={(e) =>
                    updateType(type.id, { resetOn: e.target.value as ResourceCounterReset })
                  }
                  aria-label={labels.resourceTypeResetCounterAria}
                  className={inputClass}
                  style={inputStyle}
                >
                  {resetOns.map((o) => (
                    <option key={o.value} value={o.value}>
                      {o.label}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label={labels.resourceTypeCounterFormatLabel} tooltip={labels.resourceTypeCounterFormatTooltip}>
                <select
                  value={resourceCounterFormat(type.counterFormat, language)}
                  onChange={(e) =>
                    updateType(type.id, { counterFormat: e.target.value as ResourceCounterFormat })
                  }
                  aria-label={labels.resourceTypeCounterFormatAria}
                  className={inputClass}
                  style={inputStyle}
                >
                  {counterFormats.map((o) => (
                    <option key={o.value} value={o.value}>
                      {o.label}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label={labels.resourceTypeCaptionPrefixLabel} tooltip={labels.resourceTypeCaptionPrefixTooltip}>
                <input
                  dir="auto"
                  type="text"
                  value={type.captionPrefix}
                  onChange={(e) => updateType(type.id, { captionPrefix: e.target.value })}
                  aria-label={labels.resourceTypeCaptionPrefixAria}
                  className={inputClass}
                  style={inputStyle}
                />
              </Field>
              <GridSnapFields
                kind="resourceType"
                value={{ snapToGrid: type.snapToGrid !== false, snapTopToGrid: type.snapTopToGrid === true }}
                set={(k, v) => updateType(type.id, { [k]: v })}
                unset={(k) => type[k] === undefined}
              />
            </div>

            <div className="mt-2">
              <CollapsibleSection
                title={labels.resourceTypePlacementGroup}
                sectionId={`resource-types.${type.id}.placement`}
                variant="subsection"
                hasOverrides={type.defaultPlacement !== undefined && Object.keys(type.defaultPlacement).length > 0}
                onReset={() => updateType(type.id, { defaultPlacement: undefined })}
                resetLabel={labels.reset}
                resetConfirmMessage={labels.resourceTypePlacementResetConfirm}
              >
                <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>
                  {labels.resourceTypePlacementHint}
                </p>
                <div className="flex flex-col gap-2">
                  <Field label={labels.resourceTypePlacementPosition} tooltip={labels.resourceTypePlacementPositionTooltip}>
                    <select
                      value={type.defaultPlacement?.position ?? ''}
                      onChange={(e) => updateTypePlacement(type, { position: (e.target.value || undefined) as ResourcePlacement['position'] })}
                      aria-label={labels.resourceTypePlacementPosition}
                      className={inputClass}
                      style={inputStyle}
                    >
                      <option value="">{labels.resourceTypePlacementInherit}</option>
                      <option value="auto">{labels.resourceTypePlacementPositionAuto}</option>
                      <option value="top">{labels.resourceTypePlacementPositionTop}</option>
                      <option value="bottom">{labels.resourceTypePlacementPositionBottom}</option>
                      <option value="here">{labels.resourceTypePlacementPositionHere}</option>
                      <option value="paragraph">{labels.resourceTypePlacementPositionParagraph}</option>
                    </select>
                  </Field>
                  <Field label={labels.resourceTypePlacementSpan} tooltip={labels.resourceTypePlacementSpanTooltip}>
                    <select
                      value={type.defaultPlacement?.span ?? ''}
                      onChange={(e) => updateTypePlacement(type, { span: (e.target.value || undefined) as ResourcePlacement['span'] })}
                      aria-label={labels.resourceTypePlacementSpan}
                      className={inputClass}
                      style={inputStyle}
                    >
                      <option value="">{labels.resourceTypePlacementInherit}</option>
                      <option value="column">{labels.headingSpanColumn}</option>
                      <option value="page">{labels.resourceTypePlacementSpanPage}</option>
                      <option value="side">{labels.resourceSpanSide}</option>
                    </select>
                  </Field>
                  {(type.defaultPlacement?.span ?? 'column') === 'column' && (
                    <NumberInput
                      label={labels.resourceTypePlacementColumns}
                      value={type.defaultPlacement?.columns ?? 1}
                      onChange={(v) => updateTypePlacement(type, { columns: v <= 1 ? undefined : Math.round(v) })}
                      min={1}
                      max={MULTIPLE_COLUMNS_MAX}
                      step={1}
                      tooltip={labels.resourceTypePlacementColumnsTooltip}
                      isDefault={type.defaultPlacement?.columns === undefined}
                      onReset={() => updateTypePlacement(type, { columns: undefined })}
                    />
                  )}
                  {/* Resources of this type may head the page (column) that
                      cites them (#633); the document's default otherwise. */}
                  {type.defaultPlacement?.position !== 'bottom' && !isInlinePosition(type.defaultPlacement?.position) && type.defaultPlacement?.span !== 'side' && !type.defaultPlacement?.rotate && (
                    <ToggleSwitch
                      label={labels.resourceTypePlacementCitingPage}
                      checked={type.defaultPlacement?.citingPage ?? config.layout?.floatsAtCitingPage ?? false}
                      onChange={(v) => updateTypePlacement(type, { citingPage: v })}
                      tooltip={labels.resourceTypePlacementCitingPageTooltip}
                      isDefault={type.defaultPlacement?.citingPage === undefined}
                      onReset={() => updateTypePlacement(type, { citingPage: undefined })}
                    />
                  )}
                  {/* A full-page plate (#1461). */}
                  <ToggleSwitch
                    label={labels.resourcePlacementPlate}
                    checked={type.defaultPlacement?.plate !== undefined && type.defaultPlacement.plate !== false}
                    onChange={(v) => updateTypePlacement(type, { plate: v || undefined })}
                    tooltip={labels.resourcePlacementPlateTooltip}
                    isDefault={type.defaultPlacement?.plate === undefined}
                    onReset={() => updateTypePlacement(type, { plate: undefined })}
                  />
                  {type.defaultPlacement?.plate !== undefined && type.defaultPlacement.plate !== false && (
                    <SelectInput
                      stacked
                      label={labels.resourcePlacementPlateArea}
                      tooltip={labels.resourcePlacementPlateAreaTooltip}
                      value={(type.defaultPlacement?.plate === 'trim' || type.defaultPlacement?.plate === 'bleed' ? type.defaultPlacement.plate : 'content')}
                      options={[
                        { value: 'content', label: labels.resourcePlateAreaContent },
                        { value: 'trim', label: labels.resourcePlateAreaTrim },
                        { value: 'bleed', label: labels.resourcePlateAreaBleed },
                      ]}
                      onChange={(v) => updateTypePlacement(type, { plate: v === 'trim' || v === 'bleed' ? v : true })}
                      isDefault={type.defaultPlacement.plate === true}
                      onReset={() => updateTypePlacement(type, { plate: true })}
                    />
                  )}
                  <PlacementWidthField
                    value={type.defaultPlacement?.width}
                    clearAtWhole
                    isDefault={type.defaultPlacement?.width === undefined}
                    onChange={(w) => updateTypePlacement(type, { width: w })}
                    onReset={() => updateTypePlacement(type, { width: undefined })}
                  />
                  <SelectInput
                    label={labels.resourceTypePlacementAlign}
                    value={type.defaultPlacement?.align === 'start' ? 'left' : type.defaultPlacement?.align === 'end' ? 'right' : type.defaultPlacement?.align ?? 'left'}
                    options={[
                      { value: 'left', label: floatSide.left },
                      { value: 'center', label: labels.headerFooterElementAlignCenter },
                      { value: 'right', label: floatSide.right },
                    ]}
                    onChange={(v) => updateTypePlacement(type, { align: v as ResourcePlacement['align'] })}
                    tooltip={labels.resourceTypePlacementAlignTooltip}
                    isDefault={type.defaultPlacement?.align === undefined}
                    onReset={() => updateTypePlacement(type, { align: undefined })}
                  />
                  <SelectInput
                    variant="segmented"
                    label={labels.resourceTypePlacementCaptionSide}
                    value={captionSideValue(type.defaultPlacement?.captionSide)}
                    options={[
                      { value: 'off', label: labels.resourceCaptionSideOff },
                      { value: 'margin', label: labels.resourceCaptionSideMargin },
                      { value: 'inside', label: labels.resourceCaptionSideInside },
                    ]}
                    onChange={(v) => updateTypePlacement(type, { captionSide: captionSideOf(v) || undefined })}
                    tooltip={labels.resourceTypePlacementCaptionSideTooltip}
                    isDefault={type.defaultPlacement?.captionSide === undefined}
                    onReset={() => updateTypePlacement(type, { captionSide: undefined })}
                  />
                  {/* Text wrap (#627): resources of this type at a side of
                      their column, the text running beside them. */}
                  <SelectInput
                    variant="segmented"
                    label={labels.resourceTypePlacementWrap}
                    value={wrapChoiceOf(type.defaultPlacement?.wrap)}
                    options={[
                      { value: 'none', label: labels.resourceWrapNone },
                      { value: 'left', label: floatSide.left },
                      { value: 'right', label: floatSide.right },
                      // The pictures' own shape (#883).
                      { value: 'contour', label: labels.resourceWrapContour },
                    ]}
                    onChange={(v) => updateTypePlacement(type, { wrap: v === 'left' || v === 'right' || v === 'contour' ? v : undefined })}
                    tooltip={labels.resourceTypePlacementWrapTooltip}
                    isDefault={type.defaultPlacement?.wrap === undefined}
                    onReset={() => updateTypePlacement(type, { wrap: undefined })}
                  />
                  {wrapChoiceOf(type.defaultPlacement?.wrap) !== 'none' && (
                    <DimensionInput
                      label={labels.resourceTypePlacementWrapGap}
                      value={type.defaultPlacement?.wrapGap ?? config.layout?.wrap?.gap ?? resolveBodyTextConfig(config.bodyText).lineHeight}
                      onChange={(v) => updateTypePlacement(type, { wrapGap: v })}
                      units={['pt', 'mm', 'em']}
                      tooltip={labels.resourceTypePlacementWrapGapTooltip}
                      isDefault={type.defaultPlacement?.wrapGap === undefined}
                      onReset={() => updateTypePlacement(type, { wrapGap: undefined })}
                    />
                  )}
                  {/* A floated picture of this type scaled to the room of its
                      slot (#626); the document default is
                      `layout.floatShrink`. */}
                  <SelectInput
                    label={labels.resourceTypePlacementShrink}
                    value={type.defaultPlacement?.shrink ?? floatShrinkMode}
                    options={[
                      { value: 'never', label: labels.resourceShrinkNever },
                      { value: 'page', label: labels.resourceShrinkPage },
                      { value: 'slot', label: labels.resourceShrinkSlot },
                    ]}
                    onChange={(v) => updateTypePlacement(type, { shrink: v as FloatShrinkMode })}
                    tooltip={labels.resourceTypePlacementShrinkTooltip}
                    isDefault={type.defaultPlacement?.shrink === undefined}
                    onReset={() => updateTypePlacement(type, { shrink: undefined })}
                  />
                  {(type.defaultPlacement?.shrink ?? floatShrinkMode) !== 'never' && (
                    <NumberInput
                      label={labels.resourceTypePlacementMinScale}
                      value={Math.round((type.defaultPlacement?.minScale ?? floatShrinkMinScale) * 100)}
                      onChange={(v) => updateTypePlacement(type, { minScale: Math.min(100, Math.max(5, v)) / 100 })}
                      min={5}
                      max={100}
                      step={5}
                      suffix="%"
                      tooltip={labels.resourceTypePlacementMinScaleTooltip}
                      isDefault={type.defaultPlacement?.minScale === undefined}
                      onReset={() => updateTypePlacement(type, { minScale: undefined })}
                    />
                  )}
                  <SelectInput
                    variant="segmented"
                    label={labels.resourceTypePlacementCaptionMeasure}
                    value={type.defaultPlacement?.captionMeasure ?? 'slot'}
                    options={[
                      { value: 'slot', label: labels.resourceCaptionMeasureSlot },
                      { value: 'body', label: labels.resourceCaptionMeasurePicture },
                    ]}
                    onChange={(v) => updateTypePlacement(type, { captionMeasure: v === 'body' ? 'body' : undefined })}
                    tooltip={labels.resourceTypePlacementCaptionMeasureTooltip}
                    isDefault={type.defaultPlacement?.captionMeasure === undefined}
                    onReset={() => updateTypePlacement(type, { captionMeasure: undefined })}
                  />
                  <Field label={labels.resourceTypePlacementRotate} tooltip={labels.resourceTypePlacementRotateTooltip}>
                    <select
                      value={type.defaultPlacement?.rotate ?? ''}
                      onChange={(e) => updateTypePlacement(type, { rotate: (e.target.value || undefined) as ResourcePlacement['rotate'] })}
                      aria-label={labels.resourceTypePlacementRotate}
                      className={inputClass}
                      style={inputStyle}
                    >
                      <option value="">{labels.resourceTypePlacementRotateNone}</option>
                      <option value="ccw">{labels.resourceTypePlacementRotateCcw}</option>
                      <option value="cw">{labels.resourceTypePlacementRotateCw}</option>
                    </select>
                  </Field>
                </div>
              </CollapsibleSection>
            </div>

            <div className="mt-2">
              <CollapsibleSection
                title={labels.resourceTypeCaptionStyleGroup}
                sectionId={`resource-types.${type.id}.captionStyle`}
                variant="subsection"
                hasOverrides={type.captionStyle !== undefined && Object.keys(type.captionStyle).length > 0}
                onReset={() => updateType(type.id, { captionStyle: undefined })}
                resetLabel={labels.reset}
                resetConfirmMessage={labels.resourceTypeCaptionStyleResetConfirm}
              >
                <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>
                  {labels.resourceTypeCaptionStyleHint}
                </p>
                <CaptionStyleFields
                  raw={type.captionStyle}
                  resolved={mergeCaptionStyle(globalCaption, type.captionStyle, config.colorPalette)}
                  update={(partial) => updateTypeCaptionStyle(type, partial)}
                  resetField={(field) => resetTypeCaptionField(type, field)}
                  sectionIdPrefix={`resource-types.${type.id}.captionStyle`}
                  fieldIdPrefix={`resourceType-${type.id}-caption`}
                />
              </CollapsibleSection>
            </div>

            <div
              className="mt-2 flex items-center gap-1.5 text-xs"
              style={{ color: 'var(--slate)' }}
            >
              <span style={labelStyle}>{labels.previewLabel}</span>
              <span
                className="rounded px-1.5 py-0.5"
                dir="auto"
                style={{ backgroundColor: 'var(--surface)', color: 'var(--foreground)' }}
              >
                {renderResourceTypePreview(type, digits, language)}
              </span>
            </div>
          </ItemCard>
          </SearchScope>
        );
      })}
      <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={addType} className="mt-1">
        {labels.resourceTypeAdd}
      </Button>
    </CollapsibleSection>
  );
});
