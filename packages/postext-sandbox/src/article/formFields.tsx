'use client';

// The article metadata form's controls (#1964): a labelled text field
// with its hint or its error, a section with its heading, and a group of
// check boxes.

import { useId, type ReactNode } from 'react';
import type { ArticleFieldError } from './articleValidation.js';
import type { SandboxLabels } from '../types/labels.js';

export const ERROR_LABELS: Record<ArticleFieldError, keyof SandboxLabels> = {
  orcid: 'articleMetaErrorOrcid',
  doi: 'articleMetaErrorDoi',
  issn: 'articleMetaErrorIssn',
  date: 'articleMetaErrorDate',
  email: 'articleMetaErrorEmail',
  ror: 'articleMetaErrorRor',
  url: 'articleMetaErrorUrl',
  affiliationId: 'articleMetaErrorAffiliationId',
  year: 'articleMetaErrorYear',
};

const inputClass = 'min-h-8 w-full min-w-0 rounded border bg-transparent px-1.5 py-1 text-xs';
const inputStyle = { borderColor: 'var(--pt-control-border)', color: 'var(--foreground)' } as const;

export function TextField({ label, value, onChange, error, hint, ok, type = 'text', multiline, ltr, placeholder, className }: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  /** The error said under the field (the field marked). */
  error?: string;
  hint?: string;
  /** Said under the field when the value checks out (an ORCID iD). */
  ok?: string;
  type?: 'text' | 'email' | 'url';
  multiline?: boolean;
  /** Identifiers read left to right whatever the interface. */
  ltr?: boolean;
  placeholder?: string;
  className?: string;
}) {
  const id = useId();
  const note = error ?? (ok && value.trim() ? ok : hint);
  const props = {
    id,
    value,
    dir: ltr ? 'ltr' : 'auto',
    placeholder,
    'aria-invalid': error ? true : undefined,
    'aria-describedby': note ? `${id}-note` : undefined,
    className: inputClass,
    style: error ? { ...inputStyle, borderColor: 'var(--destructive)' } : inputStyle,
  } as const;
  return (
    <div className={`flex min-w-0 flex-col gap-1 ${className ?? ''}`}>
      <label htmlFor={id} className="text-xs font-semibold">{label}</label>
      {multiline
        ? <textarea {...props} rows={5} onChange={(e) => onChange(e.target.value)} />
        : <input {...props} type={type} onChange={(e) => onChange(e.target.value)} />}
      {note && (
        <span
          id={`${id}-note`}
          className="text-xs"
          role={error ? 'alert' : undefined}
          style={{ color: error ? 'var(--destructive)' : ok && value.trim() ? 'var(--brand)' : 'var(--slate)' }}
        >
          {note}
        </span>
      )}
    </div>
  );
}

export function FormSection({ title, children, actions }: { title: string; children: ReactNode; actions?: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-2 border-t border-(--pt-control-border) pt-3 first:border-t-0 first:pt-0">
      <div className="flex items-center justify-between gap-2">
        <h3 id={id} className="m-0 text-[13px] font-semibold">{title}</h3>
        {actions}
      </div>
      {children}
    </section>
  );
}

/** Two fields a row on a wide dialog, one on a narrow one. */
export function Grid({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">{children}</div>;
}

/** Check boxes under a legend. */
export function CheckGroup<T extends string>({ legend, choices, checked, onChange, empty }: {
  legend: string;
  choices: readonly { value: T; label: string }[];
  checked: readonly T[];
  onChange: (next: T[]) => void;
  empty?: string;
}) {
  return (
    <fieldset className="m-0 min-w-0 border-0 p-0">
      <legend className="mb-1 p-0 text-xs font-semibold">{legend}</legend>
      {choices.length === 0 && empty && <p className="m-0 text-xs text-(--slate)">{empty}</p>}
      <div className="grid grid-cols-1 gap-x-3 sm:grid-cols-2">
        {choices.map((c) => (
          <label key={c.value} className="flex min-h-11 cursor-pointer items-center gap-1.5 text-xs">
            <input
              type="checkbox"
              checked={checked.includes(c.value)}
              onChange={(e) => onChange(e.target.checked ? [...checked, c.value] : checked.filter((v) => v !== c.value))}
            />
            <span dir="auto">{c.label}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
