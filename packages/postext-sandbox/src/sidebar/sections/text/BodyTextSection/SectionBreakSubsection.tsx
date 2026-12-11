'use client';

import type { BodyTextConfig } from 'postext';
import { CollapsibleSection, NumberInput, SelectInput, TextInput } from '../../../../controls/index.js';
import type { useSandboxLabels } from '../../../../context/SandboxContext.js';

type SectionBreakConfig = NonNullable<BodyTextConfig['sectionBreak']>;
type SectionBreakDesign = NonNullable<SectionBreakConfig['design']>;

interface Props {
  raw: BodyTextConfig | undefined;
  updateBodyText: (partial: Partial<BodyTextConfig>) => void;
  labels: ReturnType<typeof useSandboxLabels>;
}

/** The engine's defaults (`resolveSectionBreak`): one blank line, or the
 *  ornament `* * *`. */
const DEFAULT_LINES = 1;
const DEFAULT_ORNAMENT = '* * *';

/** What a thematic break (`---`, `***`, `___`) prints when the book reads
 *  GitHub-flavoured Markdown (#1950): `bodyText.sectionBreak`, blank lines
 *  or a centred ornament. The field the other design makes moot stays
 *  hidden. */
export function SectionBreakSubsection({ raw, updateBodyText, labels }: Props) {
  const own = raw?.sectionBreak;
  const design: SectionBreakDesign = own?.design === 'ornament' ? 'ornament' : 'space';
  const lines = typeof own?.lines === 'number' && Number.isFinite(own.lines) ? Math.min(10, Math.max(1, Math.round(own.lines))) : DEFAULT_LINES;
  // As typed (an empty box while a new one is written): the engine reads
  // an empty ornament as the default.
  const ornament = typeof own?.ornament === 'string' ? own.ornament : DEFAULT_ORNAMENT;

  const update = (partial: Partial<SectionBreakConfig>) => {
    updateBodyText({ sectionBreak: { ...own, ...partial } });
  };
  const reset = (field: keyof SectionBreakConfig) => {
    if (!own) return;
    const next = { ...own };
    delete next[field];
    updateBodyText({ sectionBreak: Object.keys(next).length > 0 ? next : undefined });
  };

  return (
    <CollapsibleSection title={labels.bodyGroupSectionBreak} sectionId="bodyText-sectionBreak" variant="subsection">
      <SelectInput
        label={labels.bodySectionBreakDesign}
        value={design}
        options={[
          { value: 'space', label: labels.bodySectionBreakSpace },
          { value: 'ornament', label: labels.bodySectionBreakOrnament },
        ]}
        onChange={(v) => (v === 'space' ? reset('design') : update({ design: v as SectionBreakDesign }))}
        tooltip={labels.bodySectionBreakDesignTooltip}
        variant="segmented"
        isDefault={design === 'space'}
        onReset={() => reset('design')}
      />
      {design === 'space' ? (
        <NumberInput
          label={labels.bodySectionBreakLines}
          value={lines}
          onChange={(n) => update({ lines: Math.min(10, Math.max(1, Math.round(n))) })}
          min={1}
          max={10}
          step={1}
          tooltip={labels.bodySectionBreakLinesTooltip}
          isDefault={own?.lines === undefined}
          onReset={() => reset('lines')}
        />
      ) : (
        <TextInput
          label={labels.bodySectionBreakOrnamentText}
          value={ornament}
          onChange={(text) => update({ ornament: text })}
          tooltip={labels.bodySectionBreakOrnamentTextTooltip}
          isDefault={own?.ornament === undefined}
          onReset={() => reset('ornament')}
          widthCh={8}
        />
      )}
    </CollapsibleSection>
  );
}
