'use client';

// The braille edition's settings (#1977): the literary code and its grade,
// the braille page in cells and lines, and the code formulas are written
// in. "Download as braille" in a book's row writes the file with them.

import { memo } from 'react';
import { DEFAULT_BRAILLE_CONFIG, resolveBrailleConfig } from 'postext';
import type { BrailleCode, BrailleConfig, BrailleMathCode } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { CollapsibleSection, NumberInput, SelectInput } from '../../../controls/index.js';

const D = DEFAULT_BRAILLE_CONFIG;

export const BrailleSection = memo(function BrailleSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.braille);
  const locale = useSandboxSelector((s) => s.config.locale);
  const cfg = resolveBrailleConfig(raw, locale);

  const set = <K extends keyof BrailleConfig>(field: K, value: BrailleConfig[K] | undefined) => {
    const next: BrailleConfig = { ...raw };
    if (value === undefined) delete next[field];
    else next[field] = value;
    dispatch({ type: 'UPDATE_CONFIG', payload: { braille: Object.keys(next).length > 0 ? next : undefined } });
  };

  const codeOptions: { value: BrailleCode; label: string }[] = [
    { value: 'auto', label: labels.brailleCodeAuto },
    { value: 'ueb', label: labels.brailleCodeUeb },
    { value: 'es', label: labels.brailleCodeEs },
    { value: 'fr', label: labels.brailleCodeFr },
  ];
  const gradeOptions = [
    { value: '1', label: labels.brailleGrade1 },
    { value: '2', label: labels.brailleGrade2 },
  ];
  const mathOptions: { value: BrailleMathCode; label: string }[] = [
    { value: 'nemeth', label: labels.brailleMathNemeth },
    { value: 'latex', label: labels.brailleMathLatex },
  ];

  return (
    <CollapsibleSection
      title={labels.brailleSection}
      sectionId="braille"
      onReset={() => dispatch({ type: 'UPDATE_CONFIG', payload: { braille: undefined } })}
      hasOverrides={raw !== undefined && Object.keys(raw).length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <SelectInput
        label={labels.brailleCode}
        value={raw?.code ?? D.code}
        options={codeOptions}
        onChange={(v) => set('code', v as BrailleCode)}
        tooltip={labels.brailleCodeTooltip}
        isDefault={(raw?.code ?? D.code) === D.code}
        onReset={() => set('code', undefined)}
      />
      <SelectInput
        label={labels.brailleGrade}
        value={String(cfg.grade)}
        options={gradeOptions}
        onChange={(v) => set('grade', v === '2' ? 2 : 1)}
        tooltip={labels.brailleGradeTooltip}
        isDefault={(raw?.grade ?? D.grade) === D.grade}
        onReset={() => set('grade', undefined)}
      />
      <NumberInput
        label={labels.brailleCellsPerLine}
        value={cfg.cellsPerLine}
        onChange={(v) => set('cellsPerLine', v)}
        min={10}
        max={100}
        tooltip={labels.brailleCellsPerLineTooltip}
        isDefault={cfg.cellsPerLine === D.cellsPerLine}
        onReset={() => set('cellsPerLine', undefined)}
      />
      <NumberInput
        label={labels.brailleLinesPerPage}
        value={cfg.linesPerPage}
        onChange={(v) => set('linesPerPage', v)}
        min={5}
        max={100}
        tooltip={labels.brailleLinesPerPageTooltip}
        isDefault={cfg.linesPerPage === D.linesPerPage}
        onReset={() => set('linesPerPage', undefined)}
      />
      <SelectInput
        label={labels.brailleMathCode}
        value={cfg.mathCode}
        options={mathOptions}
        onChange={(v) => set('mathCode', v as BrailleMathCode)}
        tooltip={labels.brailleMathCodeTooltip}
        isDefault={raw?.mathCode === undefined}
        onReset={() => set('mathCode', undefined)}
      />
    </CollapsibleSection>
  );
});
