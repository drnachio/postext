'use client';

// The pieces of the JATS export dialog (#1964): a labelled field, the
// output picker, the Crossref depositor's fields and the list of what the
// writer and its checks found.

import { useId, type ReactNode } from 'react';
import type { JatsWarning } from 'postext/jats';
import { useSandboxLabels } from '../../../context/SandboxContext.js';
import { groupJatsWarnings, JATS_OUTPUTS, type CrossrefFields, type JatsOutput, type JatsWarningGroup } from '../../../export/jats/jatsOptions.js';
import type { SandboxLabels } from '../../../types/labels.js';

const inputClass = 'min-h-8 w-full min-w-0 rounded border bg-transparent px-1.5 py-1 text-xs';
const inputStyle = { borderColor: 'var(--pt-control-border)', color: 'var(--foreground)' } as const;

/** A labelled control: the label's id goes to the control. */
export function Field({ label, children }: { label: string; children: (labelId: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <span id={id} className="text-xs font-semibold">{label}</span>
      {children(id)}
    </div>
  );
}

const OUTPUT_LABELS: Record<JatsOutput, [keyof SandboxLabels, keyof SandboxLabels]> = {
  xml: ['projectJatsOutputXml', 'projectJatsOutputXmlHint'],
  pmc: ['projectJatsOutputPmc', 'projectJatsOutputPmcHint'],
  meca: ['projectJatsOutputMeca', 'projectJatsOutputMecaHint'],
  crossref: ['projectJatsOutputCrossref', 'projectJatsOutputCrossrefHint'],
};

/** What is downloaded, one choice with its explanation. */
export function OutputChoices({ value, onChange }: { value: JatsOutput; onChange: (v: JatsOutput) => void }) {
  const labels = useSandboxLabels();
  const name = useId();
  return (
    <fieldset className="m-0 border-0 p-0">
      <legend className="mb-1 p-0 text-xs font-semibold">{labels.projectJatsOutput}</legend>
      <div className="flex flex-col">
        {JATS_OUTPUTS.map((o) => {
          const [label, hint] = OUTPUT_LABELS[o];
          return (
            <label key={o} className="flex min-h-11 cursor-pointer items-start gap-2 py-1">
              <input type="radio" name={name} className="mt-0.5" checked={value === o} onChange={() => onChange(o)} aria-describedby={`${name}-${o}`} />
              <span className="flex min-w-0 flex-col">
                <span className="text-xs">{labels[label]}</span>
                <span id={`${name}-${o}`} className="text-xs text-(--slate)">{labels[hint]}</span>
              </span>
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}

/** The Crossref depositor: who sends the deposit, for whom, and the
 *  article's landing page. Kept per book. */
export function CrossrefFieldsEditor({ value, onChange, problems }: {
  value: CrossrefFields;
  onChange: (v: CrossrefFields) => void;
  problems: readonly (keyof CrossrefFields)[];
}) {
  const labels = useSandboxLabels();
  const id = useId();
  const field = (key: keyof CrossrefFields, label: string, type: string, hint?: string) => {
    const bad = problems.includes(key) && value[key].trim() !== '';
    return (
      <div className="flex min-w-0 flex-col gap-1">
        <label htmlFor={`${id}-${key}`} className="text-xs font-semibold">{label}</label>
        <input
          id={`${id}-${key}`}
          type={type}
          dir="auto"
          value={value[key]}
          onChange={(e) => onChange({ ...value, [key]: e.target.value })}
          aria-invalid={bad || undefined}
          aria-describedby={hint ? `${id}-${key}-hint` : undefined}
          className={inputClass}
          style={bad ? { ...inputStyle, borderColor: 'var(--destructive)' } : inputStyle}
        />
        {hint && <span id={`${id}-${key}-hint`} className="text-xs text-(--slate)">{hint}</span>}
      </div>
    );
  };
  const missing = problems.some((p) => p !== 'resourceUrl');
  return (
    <fieldset className="m-0 flex flex-col gap-2 border-0 p-0">
      <legend className="mb-1 p-0 text-xs font-semibold">{labels.projectJatsCrossref}</legend>
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
        {field('depositorName', labels.projectJatsDepositorName, 'text')}
        {field('depositorEmail', labels.projectJatsDepositorEmail, 'email')}
        {field('registrant', labels.projectJatsRegistrant, 'text')}
        {field('resourceUrl', labels.projectJatsResourceUrl, 'url', labels.projectJatsResourceUrlHint)}
      </div>
      {missing && <p className="m-0 text-xs text-(--slate)">{labels.projectJatsCrossrefMissing}</p>}
      {problems.includes('resourceUrl') && <p role="alert" className="m-0 text-xs" style={{ color: 'var(--destructive)' }}>{labels.projectJatsUrlInvalid}</p>}
    </fieldset>
  );
}

const GROUP_LABELS: Record<JatsWarningGroup, keyof SandboxLabels> = {
  structure: 'projectJatsGroupStructure',
  metadata: 'projectJatsGroupMetadata',
  pmc: 'projectJatsGroupPmc',
  scielo: 'projectJatsGroupScielo',
  figures: 'projectJatsGroupFigures',
  references: 'projectJatsGroupReferences',
  math: 'projectJatsGroupMath',
};

/** What the writer and the checks found, by group, each with its message
 *  and where (an element path, a resource id, a front matter key). */
export function JatsWarningsList({ warnings, book = false }: { warnings: readonly JatsWarning[]; book?: boolean }) {
  const labels = useSandboxLabels();
  if (warnings.length === 0) return <p role="status" className="m-0 text-xs" style={{ color: 'var(--brand)' }}>{labels.projectJatsNoWarnings}</p>;
  return (
    <div role="status" className="flex flex-col gap-2" data-testid="jats-warnings">
      <p className="m-0 text-xs">{labels.projectJatsWarningsCount.replace('__count__', String(warnings.length))}</p>
      {groupJatsWarnings(warnings).map(({ group, warnings: list }) => (
        <section key={group} className="flex flex-col gap-0.5">
          <h3 className="m-0 text-xs font-semibold">{book && group === 'metadata' ? labels.projectBitsGroupMetadata : labels[GROUP_LABELS[group]]} ({list.length})</h3>
          <ul className="m-0 list-disc ps-4 text-xs">
            {list.map((w, i) => (
              <li key={i} dir="auto" style={{ overflowWrap: 'anywhere' }}>
                {w.message}
                {w.path && <code className="ms-1 text-(--slate)" dir="ltr">{w.path}</code>}
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
