'use client';

// The Text panel's "Article metadata…" (#1964): the open chapter's
// `article` front matter as a form, written back into the YAML on Save as
// one text edit of the chapter (undone like any other), the rest of the
// front matter and the text left as they were.

import { useEffect, useId, useMemo, useState } from 'react';
import { Dialog } from '@base-ui/react/dialog';
import { X } from '../icons/index.js';
import { useSandbox } from '../context/SandboxContext.js';
import { minimalChange } from '../book/textChanges.js';
import type { SandboxLabels } from '../types/labels.js';
import { Button, IconButton, Select, announce, usePortalContainer } from '../ui/index.js';
import { POPUP_SURFACE, POPUP_Z_INDEX } from '../ui/layout/surface.js';
import { ARTICLE_TYPES, LICENSE_IDS, type ArticleForm, type LicenseChoice } from './articleForm.js';
import { readArticleForm, writeArticleForm } from './articleEdit.js';
import { articleFieldErrors, type ArticleFieldError } from './articleValidation.js';
import { AffiliationsFields, AuthorsFields, FundingFields } from './ArticlePeopleFields.js';
import { ERROR_LABELS, FormSection, Grid, TextField } from './formFields.js';

const TYPE_LABELS: Record<(typeof ARTICLE_TYPES)[number], keyof SandboxLabels> = {
  'research-article': 'articleMetaTypeResearch',
  'review-article': 'articleMetaTypeReview',
  'brief-report': 'articleMetaTypeBriefReport',
  'case-report': 'articleMetaTypeCaseReport',
  'editorial': 'articleMetaTypeEditorial',
  'letter': 'articleMetaTypeLetter',
  'correction': 'articleMetaTypeCorrection',
  'book-review': 'articleMetaTypeBookReview',
};

const LICENSE_NAMES: Record<(typeof LICENSE_IDS)[number], string> = {
  'CC-BY-4.0': 'CC BY 4.0',
  'CC-BY-SA-4.0': 'CC BY-SA 4.0',
  'CC-BY-NC-4.0': 'CC BY-NC 4.0',
  'CC-BY-NC-SA-4.0': 'CC BY-NC-SA 4.0',
  'CC-BY-ND-4.0': 'CC BY-ND 4.0',
  'CC-BY-NC-ND-4.0': 'CC BY-NC-ND 4.0',
  'CC0-1.0': 'CC0 1.0',
};

export function ArticleMetadataDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { state, dispatch } = useSandbox();
  const labels = state.labels;
  const container = usePortalContainer();
  const titleId = useId();
  const [form, setForm] = useState<ArticleForm | null>(null);
  const [yamlError, setYamlError] = useState<string | null>(null);
  const [triedSave, setTriedSave] = useState(false);
  // Read when opened: the text typed meanwhile is the text written into.
  useEffect(() => {
    if (!open) return;
    const read = readArticleForm(state.markdown);
    setForm(read.form);
    setYamlError(read.error ?? null);
    setTriedSave(false);
  }, [open, state.activeChapterId]); // eslint-disable-line react-hooks/exhaustive-deps
  const errors = useMemo(() => (form ? articleFieldErrors(form) : new Map<string, ArticleFieldError>()), [form]);

  if (!open || !form) return <Dialog.Root open={false} />;
  const err = (path: string) => { const e = errors.get(path); return e ? labels[ERROR_LABELS[e]] : undefined; };
  const patch = (next: Partial<ArticleForm>) => setForm({ ...form, ...next });
  const save = () => {
    setTriedSave(true);
    if (errors.size > 0 || yamlError) return;
    const text = state.markdown;
    const change = minimalChange(text, writeArticleForm(text, form));
    if (change) {
      dispatch({ type: 'EDIT_CHAPTER_MARKDOWN', payload: { chapterId: state.activeChapterId, changes: [change], baseLength: text.length } });
      announce(labels.articleMetaSaved);
    }
    onClose();
  };

  const typeOptions = [
    ...ARTICLE_TYPES.map((t) => ({ value: t as string, label: labels[TYPE_LABELS[t]] })),
    ...((ARTICLE_TYPES as readonly string[]).includes(form.type) ? [] : [{ value: form.type, label: form.type }]),
  ];
  const licenseOptions: { value: LicenseChoice; label: string }[] = [
    { value: '', label: labels.articleMetaLicenseNone },
    ...LICENSE_IDS.map((id) => ({ value: id, label: LICENSE_NAMES[id] })),
    { value: 'other', label: labels.articleMetaLicenseOther },
  ];
  const j = form.journal;
  return (
    <Dialog.Root open onOpenChange={(next) => { if (!next) onClose(); }}>
      <Dialog.Portal container={container}>
        <Dialog.Backdrop className="fixed inset-0" style={{ zIndex: POPUP_Z_INDEX, backgroundColor: 'rgba(0, 0, 0, 0.4)' }} />
        <Dialog.Popup
          data-postext-popup=""
          data-testid="article-metadata-dialog"
          aria-labelledby={titleId}
          className="fixed left-1/2 top-1/2 flex max-h-[calc(100dvh-16px)] -translate-x-1/2 -translate-y-1/2 flex-col"
          style={{ ...POPUP_SURFACE, zIndex: POPUP_Z_INDEX, width: 'min(640px, calc(100vw - 16px))', fontSize: 13, lineHeight: '19px' }}
        >
          <div className="flex items-start justify-between gap-2 px-4 pt-3">
            <Dialog.Title id={titleId} style={{ fontSize: 15, lineHeight: '20px', fontWeight: 600, margin: '10px 0 0' }}>
              {labels.articleMetaTitle}
            </Dialog.Title>
            <IconButton label={labels.cancel} icon={<X size={14} aria-hidden="true" />} onClick={onClose} />
          </div>
          <div className="flex min-h-0 flex-col gap-3 overflow-y-auto px-4 pb-3">
            <Dialog.Description className="text-xs text-(--slate)" style={{ margin: 0 }}>
              {labels.articleMetaIntro}
            </Dialog.Description>
            {yamlError ? (
              <p role="alert" className="m-0 text-xs" style={{ color: 'var(--destructive)', overflowWrap: 'anywhere' }}>
                {labels.articleMetaYamlError.replace('__error__', () => yamlError)}
              </p>
            ) : (
              <>
                <FormSection title={labels.articleMetaGeneral}>
                  <div className="flex flex-col gap-1">
                    <span id={`${titleId}-type`} className="text-xs font-semibold">{labels.articleMetaType}</span>
                    <Select ariaLabelledBy={`${titleId}-type`} value={form.type} onValueChange={(type) => patch({ type })} options={typeOptions} />
                  </div>
                  <TextField label={labels.articleMetaTitleField} value={form.title} onChange={(title) => patch({ title })} hint={labels.articleMetaTitleHint} />
                  <TextField label={labels.articleMetaShortTitle} value={form.shortTitle} onChange={(shortTitle) => patch({ shortTitle })} />
                  <TextField label={labels.articleMetaKeywords} value={form.keywords} onChange={(keywords) => patch({ keywords })} hint={labels.articleMetaKeywordsHint} />
                  <TextField label={labels.articleMetaAbstract} value={form.abstract} onChange={(abstract) => patch({ abstract })} hint={labels.articleMetaAbstractHint} multiline />
                </FormSection>
                <FormSection title={labels.articleMetaJournal}>
                  <Grid>
                    <TextField label={labels.articleMetaJournalTitle} value={j.title} onChange={(title) => patch({ journal: { ...j, title } })} />
                    <TextField label={labels.articleMetaJournalAbbrev} value={j.abbrev} onChange={(abbrev) => patch({ journal: { ...j, abbrev } })} />
                    <TextField label={labels.articleMetaIssnPrint} value={j.issnPrint} onChange={(issnPrint) => patch({ journal: { ...j, issnPrint } })} error={err('journal.issnPrint')} placeholder="1234-5679" ltr />
                    <TextField label={labels.articleMetaIssnElectronic} value={j.issnElectronic} onChange={(issnElectronic) => patch({ journal: { ...j, issnElectronic } })} error={err('journal.issnElectronic')} placeholder="1234-5679" ltr />
                    <TextField label={labels.articleMetaPublisher} value={j.publisher} onChange={(publisher) => patch({ journal: { ...j, publisher } })} />
                  </Grid>
                </FormSection>
                <FormSection title={labels.articleMetaIssue}>
                  <Grid>
                    <TextField label={labels.articleMetaVolume} value={form.volume} onChange={(volume) => patch({ volume })} ltr />
                    <TextField label={labels.articleMetaIssueField} value={form.issue} onChange={(issue) => patch({ issue })} ltr />
                    <TextField label={labels.articleMetaFpage} value={form.fpage} onChange={(fpage) => patch({ fpage })} ltr />
                    <TextField label={labels.articleMetaLpage} value={form.lpage} onChange={(lpage) => patch({ lpage })} ltr />
                    <TextField label={labels.articleMetaElocation} value={form.elocation} onChange={(elocation) => patch({ elocation })} hint={labels.articleMetaElocationHint} ltr />
                    <TextField label={labels.articleMetaDoi} value={form.doi} onChange={(doi) => patch({ doi })} error={err('doi')} placeholder="10.1234/abc.5" ltr />
                  </Grid>
                </FormSection>
                <FormSection title={labels.articleMetaDates}>
                  <Grid>
                    {(['received', 'accepted', 'published'] as const).map((k) => (
                      <TextField
                        key={k}
                        label={labels[k === 'received' ? 'articleMetaReceived' : k === 'accepted' ? 'articleMetaAccepted' : 'articleMetaPublished']}
                        value={form.dates[k]}
                        onChange={(v) => patch({ dates: { ...form.dates, [k]: v } })}
                        error={err(`dates.${k}`)}
                        placeholder="YYYY-MM-DD"
                        ltr
                      />
                    ))}
                  </Grid>
                </FormSection>
                <FormSection title={labels.articleMetaLicense}>
                  <div className="flex flex-col gap-1">
                    <span id={`${titleId}-license`} className="text-xs font-semibold">{labels.articleMetaLicense}</span>
                    <Select
                      ariaLabelledBy={`${titleId}-license`}
                      value={form.license.choice}
                      onValueChange={(choice) => patch({ license: { ...form.license, choice } })}
                      options={licenseOptions}
                    />
                  </div>
                  {form.license.choice === 'other' && (
                    <TextField label={labels.articleMetaLicenseUrl} type="url" value={form.license.url} onChange={(url) => patch({ license: { ...form.license, url } })} error={err('license.url')} ltr />
                  )}
                  <Grid>
                    <TextField label={labels.articleMetaCopyrightHolder} value={form.copyright.holder} onChange={(holder) => patch({ copyright: { ...form.copyright, holder } })} />
                    <TextField label={labels.articleMetaCopyrightYear} value={form.copyright.year} onChange={(year) => patch({ copyright: { ...form.copyright, year } })} error={err('copyright.year')} ltr />
                  </Grid>
                </FormSection>
                <AuthorsFields form={form} setForm={setForm} errors={errors} />
                <AffiliationsFields form={form} setForm={setForm} errors={errors} />
                <FundingFields form={form} setForm={setForm} errors={errors} />
              </>
            )}
          </div>
          <div className="flex flex-wrap items-center justify-end gap-2 border-t border-(--pt-control-border) px-4 py-3">
            {triedSave && errors.size > 0 && (
              <span role="alert" className="me-auto text-xs" style={{ color: 'var(--destructive)' }}>{labels.articleMetaFixErrors}</span>
            )}
            <Button variant="outline" size="sm" onClick={onClose}>{labels.cancel}</Button>
            <Button variant="primary" size="sm" disabled={!!yamlError} onClick={save}>{labels.articleMetaSave}</Button>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
