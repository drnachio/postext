'use client';

// A text field whose value is written when it is left (or on Enter): a name
// that must be unique, or a list typed with commas, is only read whole.
import { useState } from 'react';
import { FieldRow } from '../../../../controls/FieldRow.js';

const inputClass = 'min-w-0 flex-1 rounded border bg-transparent px-1.5 py-1 text-xs';

interface DraftFieldProps {
  label: string;
  value: string;
  /** Writes the text. The field then shows the value as stored (a new
   *  value remounts it; one written the same, or refused, goes back). */
  onCommit: (text: string) => void;
  /** Whether the text as typed would be refused (shown in red). */
  invalid?: (text: string) => boolean;
  tooltip?: string;
  placeholder?: string;
  dir?: 'ltr' | 'auto';
}

/** Starts again from `value` whenever the stored value changes. */
export function DraftField(props: DraftFieldProps) {
  return <DraftInput key={props.value} {...props} />;
}

function DraftInput({ label, value, onCommit, invalid, tooltip, placeholder, dir = 'auto' }: DraftFieldProps) {
  const [draft, setDraft] = useState(value);
  const bad = invalid?.(draft) ?? false;
  const commit = () => {
    if (draft === value) return;
    if (!bad) onCommit(draft);
    setDraft(value);
  };
  return (
    <FieldRow stacked label={label} tooltip={tooltip} className="mb-2">
      <input
        dir={dir}
        type="text"
        value={draft}
        placeholder={placeholder}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); e.currentTarget.blur(); } }}
        aria-label={label}
        aria-invalid={bad || undefined}
        className={inputClass}
        style={{ color: 'var(--foreground)', borderColor: bad ? 'var(--destructive)' : 'var(--pt-control-border)' }}
      />
    </FieldRow>
  );
}
