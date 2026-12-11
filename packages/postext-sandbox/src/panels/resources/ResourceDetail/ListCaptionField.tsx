'use client';

import { useSandboxLabels } from '../../../context/SandboxContext.js';
import { Field, inputClass, inputStyle } from './Field.js';

/** The short caption a list of resources prints in place of the caption
 *  (`Resource.listCaption`, #1949). */
export function ListCaptionField({ value, onChange }: { value: string; onChange: (next: string | undefined) => void }) {
  const labels = useSandboxLabels();
  return (
    <Field label={labels.resourceListCaptionLabel} hint={labels.resourceListCaptionHint}>
      <input
        dir="auto"
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value.trim().length > 0 ? e.target.value : undefined)}
        aria-label={labels.resourceListCaptionLabel}
        className={inputClass}
        style={inputStyle}
      />
    </Field>
  );
}
