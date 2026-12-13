'use client';

import { DEFAULT_CODE_CALLOUTS, CODE_CALLOUT_GLYPHS } from 'postext';
import type { CodeCalloutGlyph, CodeCalloutListConfig, CodeCalloutsConfig, CodeStyleConfig, DimensionUnit, ResolvedCodeStyleConfig } from 'postext';
import { useSandboxLabels } from '../../../context/SandboxContext.js';
import type { SandboxLabels } from '../../../types/labels.js';
import { CollapsibleSection, ColorPicker, DimensionInput, FontPicker, NestedGroup, NumberInput, SelectInput, ToggleSwitch } from '../../../controls/index.js';

const SIZE_UNITS: DimensionUnit[] = ['em', 'pt', 'px'];
const SPACING_UNITS: DimensionUnit[] = ['em', 'pt', 'mm'];

function glyphLabels(labels: SandboxLabels): Record<CodeCalloutGlyph, string> {
  return {
    circled: labels.codeCalloutGlyphCircled,
    circledFilled: labels.codeCalloutGlyphCircledFilled,
    square: labels.codeCalloutGlyphSquare,
    squareFilled: labels.codeCalloutGlyphSquareFilled,
    parenthesised: labels.codeCalloutGlyphParenthesised,
    bracketed: labels.codeCalloutGlyphBracketed,
    plain: labels.codeCalloutGlyphPlain,
  };
}

/** The ink a glyph takes when `color` is unset: white on a filled glyph,
 *  the glyph's own colour otherwise (as the engine paints it). */
const autoInk = (cs: ResolvedCodeStyleConfig) => {
  const g = cs.callouts.glyph;
  return g === 'circledFilled' || g === 'squareFilled' ? { hex: '#ffffff', model: 'hex' as const } : cs.callouts.background;
};

/** Code callouts (`codeStyle.callouts`, #2010): numbered markers at the
 *  end of a listing's lines, explained by the ordered list after it. */
export function CodeCalloutsFields({ raw, cs, update, resetField }: {
  raw: CodeStyleConfig | undefined;
  cs: ResolvedCodeStyleConfig;
  update: (partial: Partial<CodeStyleConfig>) => void;
  resetField: (field: keyof CodeStyleConfig) => void;
}) {
  const labels = useSandboxLabels();
  const co = cs.callouts;
  const own = raw?.callouts;
  const set = (partial: Partial<CodeCalloutsConfig>) => update({ callouts: { ...own, ...partial } });
  const reset = (field: keyof CodeCalloutsConfig) => {
    const next = { ...own };
    delete next[field];
    if (Object.keys(next).length === 0) resetField('callouts');
    else update({ callouts: next });
  };
  const unset = (field: keyof CodeCalloutsConfig) => own?.[field] === undefined;
  const setList = (partial: Partial<CodeCalloutListConfig>) => set({ list: { ...own?.list, ...partial } });
  const resetList = (field: keyof CodeCalloutListConfig) => {
    const next = { ...own?.list };
    delete next[field];
    if (Object.keys(next).length === 0) reset('list');
    else set({ list: next });
  };
  const listUnset = (field: keyof CodeCalloutListConfig) => own?.list?.[field] === undefined;
  const glyphs = glyphLabels(labels);
  const glyphOptions = CODE_CALLOUT_GLYPHS.map((g) => ({ value: g, label: glyphs[g] }));

  return (
    <CollapsibleSection title={labels.codeGroupCallouts} sectionId="codeStyle.callouts" variant="subsection">
      <ToggleSwitch
        label={labels.codeCallouts}
        checked={co.enabled}
        onChange={(v) => set({ enabled: v })}
        tooltip={labels.codeCalloutsTooltip}
        isDefault={unset('enabled')}
        onReset={() => reset('enabled')}
      />
      <ToggleSwitch
        label={labels.codeCalloutsStripComment}
        checked={co.stripComment}
        onChange={(v) => set({ stripComment: v })}
        tooltip={labels.codeCalloutsStripCommentTooltip}
        isDefault={unset('stripComment')}
        onReset={() => reset('stripComment')}
      />
      <SelectInput
        label={labels.codeCalloutsShow}
        value={co.show}
        variant="segmented"
        stacked
        options={[
          { value: 'markers', label: labels.codeCalloutsShowMarkers },
          { value: 'lines', label: labels.codeCalloutsShowLines },
          { value: 'none', label: labels.codeCalloutsShowNone },
        ]}
        onChange={(v) => set({ show: v as CodeCalloutsConfig['show'] })}
        tooltip={labels.codeCalloutsShowTooltip}
        isDefault={unset('show')}
        onReset={() => reset('show')}
      />
      {co.show === 'markers' && (
        <NestedGroup>
          <SelectInput
            label={labels.codeCalloutsGlyph}
            value={co.glyph}
            options={glyphOptions}
            onChange={(v) => set({ glyph: v as CodeCalloutGlyph })}
            tooltip={labels.codeCalloutsGlyphTooltip}
            isDefault={unset('glyph')}
            onReset={() => reset('glyph')}
          />
          <ColorPicker
            label={labels.codeCalloutsBackground}
            tooltip={labels.codeCalloutsBackgroundTooltip}
            value={co.background}
            onChange={(background) => set({ background })}
            isDefault={unset('background')}
            onReset={() => reset('background')}
            fieldId="code-callouts-background"
          />
          <ColorPicker
            label={labels.codeCalloutsColor}
            tooltip={labels.codeCalloutsColorTooltip}
            value={co.color ?? autoInk(cs)}
            onChange={(color) => set({ color })}
            isDefault={unset('color')}
            onReset={() => reset('color')}
            fieldId="code-callouts-color"
          />
          <FontPicker
            label={labels.codeFont}
            value={co.fontFamily ?? cs.fontFamily}
            onChange={(v) => set({ fontFamily: v })}
            tooltip={labels.codeCalloutsFontTooltip}
            isDefault={unset('fontFamily')}
            onReset={() => reset('fontFamily')}
            searchPlaceholder={labels.bodyFontSearch}
            noResultsLabel={labels.bodyFontNoResults}
          />
          <DimensionInput
            label={labels.codeFontSize}
            value={co.fontSize}
            onChange={(v) => set({ fontSize: v })}
            min={0.1}
            step={0.05}
            units={SIZE_UNITS}
            tooltip={labels.codeCalloutsFontSizeTooltip}
            isDefault={unset('fontSize')}
            onReset={() => reset('fontSize')}
          />
          <NumberInput
            label={labels.bodyFontWeight}
            value={co.fontWeight}
            onChange={(v) => set({ fontWeight: v })}
            min={100}
            max={900}
            step={100}
            isDefault={unset('fontWeight')}
            onReset={() => reset('fontWeight')}
          />
          <SelectInput
            label={labels.codeCalloutsAlign}
            value={co.align}
            variant="segmented"
            options={[
              { value: 'column', label: labels.codeCalloutsAlignColumn },
              { value: 'afterCode', label: labels.codeCalloutsAlignAfterCode },
            ]}
            onChange={(v) => set({ align: v as CodeCalloutsConfig['align'] })}
            tooltip={labels.codeCalloutsAlignTooltip}
            isDefault={unset('align')}
            onReset={() => reset('align')}
          />
          <DimensionInput
            label={labels.codeCalloutsGap}
            value={co.gap}
            onChange={(v) => set({ gap: v })}
            min={0}
            step={0.1}
            units={SPACING_UNITS}
            tooltip={labels.codeCalloutsGapTooltip}
            isDefault={unset('gap')}
            onReset={() => reset('gap')}
          />
          <SelectInput
            label={labels.codeCalloutsListGlyph}
            value={co.list.glyph}
            options={glyphOptions}
            onChange={(v) => setList({ glyph: v as CodeCalloutGlyph })}
            tooltip={labels.codeCalloutsListGlyphTooltip}
            isDefault={listUnset('glyph')}
            onReset={() => resetList('glyph')}
          />
        </NestedGroup>
      )}
      {co.show !== 'none' && (
        <ToggleSwitch
          label={labels.codeCalloutsKeepWithListing}
          checked={co.list.keepWithListing}
          onChange={(v) => setList({ keepWithListing: v })}
          tooltip={labels.codeCalloutsKeepWithListingTooltip}
          isDefault={listUnset('keepWithListing') && co.list.keepWithListing === DEFAULT_CODE_CALLOUTS.list.keepWithListing}
          onReset={() => resetList('keepWithListing')}
        />
      )}
    </CollapsibleSection>
  );
}
