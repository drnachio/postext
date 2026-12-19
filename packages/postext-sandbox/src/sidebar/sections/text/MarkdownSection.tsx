'use client';

// Which Markdown the book is read in (#1950): GitHub-flavoured Markdown
// (pipe tables, images on a line of their own, thematic breaks, reference
// links and autolinks turned into tables, pictures, section breaks and
// links), or Postext's own alone, as books made before 1.119 read it.
// What a thematic break prints is a body text setting (Body text ›
// Section break). MathML written in the text (#2105): a `<math>` element
// is the formula it draws, or its markup printed as text. Two spaces
// ending a line break it, and untitled figures are set where they stand
// or floated (#2431).

import { memo } from 'react';
import type { PostextConfig } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { CollapsibleSection, SelectInput, ToggleSwitch } from '../../../controls/index.js';

type MarkdownConfig = NonNullable<PostextConfig['markdown']>;
type MarkdownCompat = NonNullable<MarkdownConfig['compat']>;
type FigurePlacement = NonNullable<MarkdownConfig['figurePlacement']>;

export const MarkdownSection = memo(function MarkdownSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.markdown);
  const compat: MarkdownCompat = raw?.compat === 'none' ? 'none' : 'gfm';
  const mathml = raw?.mathml !== false;
  const spaceBreaks = raw?.trailingSpaceBreaks !== false;
  const placement: FigurePlacement = raw?.figurePlacement ?? 'here';

  const write = (next: MarkdownConfig | undefined) => {
    const empty = !next || Object.keys(next).length === 0;
    dispatch({ type: 'UPDATE_CONFIG', payload: { markdown: empty ? undefined : next } });
  };
  const resetCompat = () => {
    if (!raw) return;
    const next = { ...raw };
    delete next.compat;
    write(next);
  };
  const resetKey = (key: keyof MarkdownConfig) => {
    if (!raw) return;
    const next = { ...raw };
    delete next[key];
    write(next);
  };
  const resetMathml = () => resetKey('mathml');
  const resetSpaceBreaks = () => resetKey('trailingSpaceBreaks');
  const resetPlacement = () => resetKey('figurePlacement');

  return (
    <CollapsibleSection
      title={labels.markdownSection}
      sectionId="markdown"
      onReset={() => write(undefined)}
      hasOverrides={raw !== undefined && Object.keys(raw).length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <SelectInput
        label={labels.markdownCompat}
        value={compat}
        options={[
          { value: 'gfm', label: labels.markdownCompatGfm },
          { value: 'none', label: labels.markdownCompatNone },
        ]}
        onChange={(v) => (v === 'gfm' ? resetCompat() : write({ ...raw, compat: v as MarkdownCompat }))}
        tooltip={labels.markdownCompatTooltip}
        variant="segmented"
        isDefault={compat === 'gfm'}
        onReset={resetCompat}
      />
      <ToggleSwitch
        label={labels.markdownMathml}
        checked={mathml}
        onChange={(v) => (v ? resetMathml() : write({ ...raw, mathml: false }))}
        tooltip={labels.markdownMathmlTooltip}
        isDefault={mathml}
        onReset={resetMathml}
      />
      <ToggleSwitch
        label={labels.markdownSpaceBreaks}
        checked={spaceBreaks}
        onChange={(v) => (v ? resetSpaceBreaks() : write({ ...raw, trailingSpaceBreaks: false }))}
        tooltip={labels.markdownSpaceBreaksTooltip}
        isDefault={spaceBreaks}
        onReset={resetSpaceBreaks}
        disabled={compat === 'none'}
      />
      <SelectInput
        label={labels.markdownFigurePlacement}
        value={placement}
        options={[
          { value: 'here', label: labels.markdownFigurePlacementHere },
          { value: 'auto', label: labels.markdownFigurePlacementAuto },
          { value: 'top', label: labels.markdownFigurePlacementTop },
          { value: 'bottom', label: labels.markdownFigurePlacementBottom },
        ]}
        onChange={(v) => (v === 'here' ? resetPlacement() : write({ ...raw, figurePlacement: v as FigurePlacement }))}
        tooltip={labels.markdownFigurePlacementTooltip}
        isDefault={placement === 'here'}
        onReset={resetPlacement}
      />
    </CollapsibleSection>
  );
});
