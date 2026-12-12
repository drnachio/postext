'use client';

import { memo } from 'react';
import type { NumberingScope } from 'postext';
import { numberingScopeOf } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { SelectInput } from '../../../controls/index.js';

/**
 * Whether figures and tables count by chapter or through the document
 * (`numbering.scope`, #2007). `auto` is the default and stores nothing: it
 * counts 1, 2, 3 through an article (front matter with `article`).
 */
export const NumberingScopeField = memo(function NumberingScopeField() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.numbering);
  const scope = numberingScopeOf({ numbering: raw });
  const write = (next: NumberingScope) => {
    dispatch({ type: 'UPDATE_CONFIG', payload: { numbering: next === 'auto' ? undefined : { ...raw, scope: next } } });
  };
  return (
    <SelectInput
      label={labels.numberingScope}
      value={scope}
      stacked
      options={[
        { value: 'auto', label: labels.numberingScopeAuto },
        { value: 'chapter', label: labels.numberingScopeChapter },
        { value: 'document', label: labels.numberingScopeDocument },
      ]}
      onChange={(v) => write(v as NumberingScope)}
      tooltip={labels.numberingScopeTooltip}
      isDefault={scope === 'auto'}
      onReset={() => write('auto')}
    />
  );
});
