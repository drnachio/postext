'use client';

import { useSandboxLabels } from '../../../context/SandboxContext.js';
import { Field, inputClass, inputStyle } from './Field.js';

/** Optional link target (`https://…`, `#toc`, `#sec-intro`) on a bitmap or SVG
 *  picture resource (#1948). */
export function ResourceLinkField({ value, onChange }: { value: string; onChange: (next: string | undefined) => void }) {
  const labels = useSandboxLabels();
  return (
    <Field label={labels.resourceLinkLabel} hint={labels.resourceLinkHint}>
      <input
        dir="ltr"
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value.trim().length > 0 ? e.target.value : undefined)}
        aria-label={labels.resourceLinkLabel}
        placeholder={labels.resourceLinkPlaceholder}
        className={inputClass}
        style={inputStyle}
      />
    </Field>
  );
}
