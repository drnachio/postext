'use client';

// The article metadata form's repeated rows (#1964): the authors (name,
// ORCID iD checked as it is typed, e-mail, corresponding, affiliations,
// CRediT roles), the affiliations and the funding.

import { ArrowUp, Plus, Trash2 } from '../icons/index.js';
import { CREDIT_ROLES, type CreditRole } from 'postext';
import { useSandboxLabels } from '../context/SandboxContext.js';
import type { SandboxLabels } from '../types/labels.js';
import { Button, IconButton, Switch } from '../ui/index.js';
import { emptyAffiliation, emptyAuthor, emptyFunding, nextAffiliationId, type ArticleForm } from './articleForm.js';
import type { ArticleFieldError } from './articleValidation.js';
import { CheckGroup, ERROR_LABELS, FormSection, Grid, TextField } from './formFields.js';

/** The label of each CRediT role. */
export const ROLE_LABELS: Record<CreditRole, keyof SandboxLabels> = {
  'conceptualization': 'articleMetaRoleConceptualization',
  'data-curation': 'articleMetaRoleDataCuration',
  'formal-analysis': 'articleMetaRoleFormalAnalysis',
  'funding-acquisition': 'articleMetaRoleFundingAcquisition',
  'investigation': 'articleMetaRoleInvestigation',
  'methodology': 'articleMetaRoleMethodology',
  'project-administration': 'articleMetaRoleProjectAdministration',
  'resources': 'articleMetaRoleResources',
  'software': 'articleMetaRoleSoftware',
  'supervision': 'articleMetaRoleSupervision',
  'validation': 'articleMetaRoleValidation',
  'visualization': 'articleMetaRoleVisualization',
  'writing-original-draft': 'articleMetaRoleWritingOriginalDraft',
  'writing-review-editing': 'articleMetaRoleWritingReviewEditing',
};

interface Props {
  form: ArticleForm;
  setForm: (next: ArticleForm) => void;
  errors: ReadonlyMap<string, ArticleFieldError>;
}

const swapUp = <T,>(list: readonly T[], i: number): T[] => {
  const next = [...list];
  [next[i - 1], next[i]] = [next[i]!, next[i - 1]!];
  return next;
};

function RowCard({ title, onRemove, removeLabel, onUp, upLabel, children }: {
  title: string;
  onRemove: () => void;
  removeLabel: string;
  onUp?: () => void;
  upLabel?: string;
  children: React.ReactNode;
}) {
  return (
    <div role="group" aria-label={title} className="flex flex-col gap-2 rounded border border-(--pt-control-border) p-2">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-semibold" dir="auto">{title}</span>
        <span className="flex items-center gap-1">
          {onUp && upLabel && <IconButton label={upLabel} icon={<ArrowUp size={13} />} onClick={onUp} />}
          <IconButton label={removeLabel} icon={<Trash2 size={13} />} onClick={onRemove} />
        </span>
      </div>
      {children}
    </div>
  );
}

export function AuthorsFields({ form, setForm, errors }: Props) {
  const labels = useSandboxLabels();
  const err = (path: string) => { const e = errors.get(path); return e ? labels[ERROR_LABELS[e]] : undefined; };
  const update = (i: number, patch: Partial<ArticleForm['authors'][number]>) =>
    setForm({ ...form, authors: form.authors.map((a, j) => (j === i ? { ...a, ...patch } : a)) });
  const affiliationChoices = form.affiliations.filter((r) => r.id.trim()).map((r) => ({
    value: r.id.trim(),
    label: [r.id.trim(), r.institution || r.department].filter(Boolean).join(' · '),
  }));
  const roleChoices = CREDIT_ROLES.map((r) => ({ value: r, label: labels[ROLE_LABELS[r]] }));
  return (
    <FormSection
      title={labels.articleMetaAuthors}
      actions={<Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={() => setForm({ ...form, authors: [...form.authors, emptyAuthor()] })}>{labels.articleMetaAddAuthor}</Button>}
    >
      {form.authors.map((a, i) => {
        const n = String(i + 1);
        const name = [a.given, a.family].filter((s) => s.trim()).join(' ');
        return (
          <RowCard
            key={a.key}
            title={name ? `${n}. ${name}` : labels.articleMetaAuthor.replace('__n__', n)}
            removeLabel={labels.articleMetaRemoveAuthor.replace('__n__', n)}
            onRemove={() => setForm({ ...form, authors: form.authors.filter((_, j) => j !== i) })}
            upLabel={labels.articleMetaMoveUp}
            {...(i > 0 ? { onUp: () => setForm({ ...form, authors: swapUp(form.authors, i) }) } : {})}
          >
            <Grid>
              <TextField label={labels.articleMetaGiven} value={a.given} onChange={(given) => update(i, { given })} />
              <TextField label={labels.articleMetaFamily} value={a.family} onChange={(family) => update(i, { family })} />
              <TextField
                label={labels.articleMetaOrcid}
                value={a.orcid}
                onChange={(orcid) => update(i, { orcid })}
                error={err(`authors.${i}.orcid`)}
                ok={labels.articleMetaOrcidValid}
                placeholder="0000-0002-1825-0097"
                ltr
              />
              <TextField label={labels.articleMetaEmail} type="email" value={a.email} onChange={(email) => update(i, { email })} error={err(`authors.${i}.email`)} ltr />
            </Grid>
            <div className="flex min-h-11 items-center justify-between gap-3 text-xs">
              <label htmlFor={`${a.key}-corresponding`} className="cursor-pointer">{labels.articleMetaCorresponding}</label>
              <Switch id={`${a.key}-corresponding`} checked={a.corresponding} onCheckedChange={(corresponding) => update(i, { corresponding })} />
            </div>
            <CheckGroup
              legend={labels.articleMetaAuthorAffiliations}
              choices={affiliationChoices}
              checked={a.affiliations}
              onChange={(affiliations) => update(i, { affiliations })}
              empty={labels.articleMetaNoAffiliations}
            />
            <CheckGroup legend={labels.articleMetaRoles} choices={roleChoices} checked={a.roles} onChange={(roles) => update(i, { roles })} />
          </RowCard>
        );
      })}
    </FormSection>
  );
}

export function AffiliationsFields({ form, setForm, errors }: Props) {
  const labels = useSandboxLabels();
  const err = (path: string) => { const e = errors.get(path); return e ? labels[ERROR_LABELS[e]] : undefined; };
  const update = (i: number, patch: Partial<ArticleForm['affiliations'][number]>) => {
    const was = form.affiliations[i]!.id;
    const affiliations = form.affiliations.map((r, j) => (j === i ? { ...r, ...patch } : r));
    // An id renamed is renamed in the authors that name it.
    const authors = patch.id !== undefined && patch.id !== was
      ? form.authors.map((a) => ({ ...a, affiliations: a.affiliations.map((x) => (x === was ? patch.id!.trim() : x)) }))
      : form.authors;
    setForm({ ...form, affiliations, authors });
  };
  const remove = (i: number) => {
    const id = form.affiliations[i]!.id;
    setForm({
      ...form,
      affiliations: form.affiliations.filter((_, j) => j !== i),
      authors: form.authors.map((a) => ({ ...a, affiliations: a.affiliations.filter((x) => x !== id) })),
    });
  };
  return (
    <FormSection
      title={labels.articleMetaAffiliations}
      actions={(
        <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={() => setForm({ ...form, affiliations: [...form.affiliations, emptyAffiliation(nextAffiliationId(form.affiliations))] })}>
          {labels.articleMetaAddAffiliation}
        </Button>
      )}
    >
      {form.affiliations.map((r, i) => (
        <RowCard
          key={r.key}
          title={[r.id, r.institution].filter(Boolean).join(' · ') || String(i + 1)}
          removeLabel={labels.articleMetaRemoveAffiliation.replace('__id__', r.id || String(i + 1))}
          onRemove={() => remove(i)}
        >
          <Grid>
            <TextField label={labels.articleMetaAffId} value={r.id} onChange={(id) => update(i, { id })} error={err(`affiliations.${i}.id`)} ltr />
            <TextField label={labels.articleMetaInstitution} value={r.institution} onChange={(institution) => update(i, { institution })} />
            <TextField label={labels.articleMetaDepartment} value={r.department} onChange={(department) => update(i, { department })} />
            <TextField label={labels.articleMetaCity} value={r.city} onChange={(city) => update(i, { city })} />
            <TextField label={labels.articleMetaCountry} value={r.country} onChange={(country) => update(i, { country })} hint={labels.articleMetaCountryHint} />
            <TextField label={labels.articleMetaRor} type="url" value={r.ror} onChange={(ror) => update(i, { ror })} error={err(`affiliations.${i}.ror`)} placeholder="https://ror.org/02gfys938" ltr />
          </Grid>
        </RowCard>
      ))}
    </FormSection>
  );
}

export function FundingFields({ form, setForm }: Props) {
  const labels = useSandboxLabels();
  const update = (i: number, patch: Partial<ArticleForm['funding'][number]>) =>
    setForm({ ...form, funding: form.funding.map((r, j) => (j === i ? { ...r, ...patch } : r)) });
  return (
    <FormSection
      title={labels.articleMetaFunding}
      actions={<Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={() => setForm({ ...form, funding: [...form.funding, emptyFunding()] })}>{labels.articleMetaAddFunding}</Button>}
    >
      {form.funding.map((r, i) => (
        <RowCard
          key={r.key}
          title={r.funder || String(i + 1)}
          removeLabel={labels.articleMetaRemoveFunding.replace('__n__', String(i + 1))}
          onRemove={() => setForm({ ...form, funding: form.funding.filter((_, j) => j !== i) })}
        >
          <Grid>
            <TextField label={labels.articleMetaFunder} value={r.funder} onChange={(funder) => update(i, { funder })} />
            <TextField label={labels.articleMetaFunderId} value={r.funderId} onChange={(funderId) => update(i, { funderId })} hint={labels.articleMetaFunderIdHint} ltr />
            <TextField label={labels.articleMetaAward} value={r.award} onChange={(award) => update(i, { award })} ltr />
          </Grid>
        </RowCard>
      ))}
    </FormSection>
  );
}
