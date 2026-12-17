'use client';

// The Books panel's "Export JATS…" (#1964): a book written as a journal
// article in JATS XML, packed for PubMed Central or as a MECA package, or
// the Crossref deposit of its DOI. The file is built apart from the book
// on screen (the compile worker), its warnings and the checks' listed,
// then downloaded on request: a warning never keeps the file back. In
// `bits` mode, "Export BITS…" (#2005): the book in BITS XML, the JATS tag
// suite for books, with the maths, references and figures choices.

import { useEffect, useId, useState } from 'react';
import { Dialog } from '@base-ui/react/dialog';
import { X } from '../../../icons/index.js';
import { type ProjectSummary, useSandboxLabels, useSandboxProjects } from '../../../context/SandboxContext.js';
import type { CompiledBook } from '../../../export/compileBook.js';
import { cancelCompile, isCompileCancelled, useCompileState } from '../../../export/compileStore.js';
import {
  BITS_VERSIONS, bitsCompileOptions, crossrefProblems, jatsCompileOptions, JATS_FIGURES, JATS_MATH, JATS_NO_DOI, JATS_PROFILES, JATS_REFERENCES, JATS_TAG_SETS, JATS_VERSIONS,
  loadJatsChoices, saveJatsChoices, type JatsChoices,
} from '../../../export/jats/jatsOptions.js';
import { sameLocaleTag } from '../../../presets/locale.js';
import { localeDisplayName } from '../../../presets/localeNames.js';
import { downloadBytes } from '../../../storage/persistence/files.js';
import { Button, IconButton, SegmentedControl, Select, usePortalContainer } from '../../../ui/index.js';
import { POPUP_SURFACE, POPUP_Z_INDEX } from '../../../ui/layout/surface.js';
import { ProgressMeter } from '../../../viewport/epub/EpubPreview.js';
import { isolate } from '../../../word/WordImportDialog.js';
import { compileEditions, compileFraction, compileProgressText } from '../compile.js';
import { CrossrefFieldsEditor, Field, JatsWarningsList, OutputChoices } from './jatsDialogParts.js';

export interface JatsExportDialogProps {
  /** The book to export; null keeps the dialog shut. */
  project: ProjectSummary | null;
  uiLocale: string;
  onClose: () => void;
  /** `bits`: the book in BITS XML. Default `jats`. */
  mode?: 'jats' | 'bits';
}

type Step = { kind: 'options' } | { kind: 'running' } | { kind: 'done'; book: CompiledBook } | { kind: 'failed'; message: string };

export function JatsExportDialog({ project, uiLocale, onClose, mode = 'jats' }: JatsExportDialogProps) {
  const bits = mode === 'bits';
  const labels = useSandboxLabels();
  const container = usePortalContainer();
  const { compile } = useSandboxProjects();
  const { job } = useCompileState();
  const titleId = useId();
  const [choices, setChoices] = useState<JatsChoices | null>(null);
  const [edition, setEdition] = useState('');
  const [step, setStep] = useState<Step>({ kind: 'options' });
  const editions = project ? compileEditions(project) : [];
  useEffect(() => {
    if (!project) return;
    setChoices(loadJatsChoices(project.id));
    setEdition(editions.find((l) => sameLocaleTag(l, project.locale ?? '')) ?? editions[0] ?? '');
    setStep({ kind: 'options' });
  }, [project?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!project || !choices) return <Dialog.Root open={false} />;
  const set = (next: Partial<JatsChoices>) => {
    const merged = { ...choices, ...next };
    setChoices(merged);
    saveJatsChoices(project.id, merged);
  };
  const problems = !bits && choices.output === 'crossref' ? crossrefProblems(choices.crossref) : [];
  const running = step.kind === 'running';
  const otherJob = !!job && !running;
  const close = () => {
    if (running) cancelCompile();
    onClose();
  };
  const build = async () => {
    setStep({ kind: 'running' });
    try {
      const book = bits
        ? await compile(project.id, 'bits', { ...(edition ? { locale: edition } : {}), bits: bitsCompileOptions(choices) })
        : await compile(project.id, 'jats', { ...(edition ? { locale: edition } : {}), jats: jatsCompileOptions(choices) });
      setStep({ kind: 'done', book });
    } catch (err) {
      if (isCompileCancelled(err)) { setStep({ kind: 'options' }); return; }
      const message = err instanceof Error ? err.message : String(err);
      const failed = bits ? labels.projectBitsFailed : labels.projectJatsFailed;
      setStep({ kind: 'failed', message: message === JATS_NO_DOI ? labels.projectJatsNoDoi : failed.replace('__error__', () => message) });
    }
  };

  const select = <T extends string>(label: string, value: T, values: readonly T[], names: Record<T, string>, onChange: (v: T) => void) => (
    <Field label={label}>
      {(id) => <Select ariaLabelledBy={id} value={value} onValueChange={onChange} options={values.map((v) => ({ value: v, label: names[v] }))} />}
    </Field>
  );
  const segmented = <T extends string>(label: string, value: T, values: readonly T[], names: Record<T, string>, onChange: (v: T) => void) => (
    <Field label={label}>
      {(id) => <SegmentedControl ariaLabel={label} ariaLabelledBy={id} value={value} onValueChange={onChange} options={values.map((v) => ({ value: v, label: names[v] }))} fill />}
    </Field>
  );

  const options = (
    <>
      {editions.length > 0 && (
        <Field label={labels.projectJatsEdition}>
          {(id) => (
            <Select ariaLabelledBy={id} value={edition} onValueChange={setEdition} options={editions.map((l) => ({ value: l, label: localeDisplayName(l, uiLocale) }))} />
          )}
        </Field>
      )}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        {bits && segmented(labels.projectBitsVersion, choices.bitsVersion, BITS_VERSIONS, { '2.2': '2.2', '2.1': '2.1' }, (bitsVersion) => set({ bitsVersion }))}
        {!bits && select(labels.projectJatsTagSet, choices.tagSet, JATS_TAG_SETS, {
          publishing: labels.projectJatsTagSetPublishing, archiving: labels.projectJatsTagSetArchiving, authoring: labels.projectJatsTagSetAuthoring,
        }, (tagSet) => set({ tagSet }))}
        {!bits && segmented(labels.projectJatsVersion, choices.version, JATS_VERSIONS, { '1.4': '1.4', '1.3': '1.3' }, (version) => set({ version }))}
        {!bits && segmented(labels.projectJatsProfile, choices.profile, JATS_PROFILES, { none: labels.projectJatsProfileNone, pmc: 'PMC', scielo: 'SciELO' }, (profile) => set({ profile }))}
        {select(labels.projectJatsMath, choices.math, JATS_MATH, { 'mathml+tex': labels.projectJatsMathBoth, mathml: 'MathML', tex: 'TeX' }, (math) => set({ math }))}
        {select(labels.projectJatsReferences, choices.references, JATS_REFERENCES, {
          both: labels.projectJatsRefsBoth, element: labels.projectJatsRefsElement, mixed: labels.projectJatsRefsMixed,
        }, (references) => set({ references }))}
        {select(labels.projectJatsFigures, choices.figures, JATS_FIGURES, { original: labels.projectJatsFiguresOriginal, png: 'PNG', tiff: 'TIFF' }, (figures) => set({ figures }))}
      </div>
      {!bits && <OutputChoices value={choices.output} onChange={(output) => set({ output })} />}
      {!bits && choices.output === 'crossref' && (
        <CrossrefFieldsEditor value={choices.crossref} onChange={(crossref) => set({ crossref })} problems={problems} />
      )}
    </>
  );

  const progressTitle = labels.projectCompiling.replace('__format__', bits ? 'BITS' : 'JATS').replace('__book__', () => project.name);
  return (
    <Dialog.Root open onOpenChange={(next) => { if (!next) close(); }}>
      <Dialog.Portal container={container}>
        <Dialog.Backdrop className="fixed inset-0" style={{ zIndex: POPUP_Z_INDEX, backgroundColor: 'rgba(0, 0, 0, 0.4)' }} />
        <Dialog.Popup
          data-postext-popup=""
          data-testid={bits ? 'bits-export-dialog' : 'jats-export-dialog'}
          aria-labelledby={titleId}
          className="fixed left-1/2 top-1/2 flex max-h-[calc(100dvh-16px)] -translate-x-1/2 -translate-y-1/2 flex-col"
          style={{ ...POPUP_SURFACE, zIndex: POPUP_Z_INDEX, width: 'min(560px, calc(100vw - 16px))', fontSize: 13, lineHeight: '19px' }}
        >
          <div className="flex items-start justify-between gap-2 px-4 pt-3">
            <Dialog.Title id={titleId} style={{ fontSize: 15, lineHeight: '20px', fontWeight: 600, margin: '10px 0 0', overflowWrap: 'anywhere' }}>
              {(bits ? labels.projectBitsTitle : labels.projectJatsTitle).replace('__book__', () => isolate(project.name))}
            </Dialog.Title>
            <IconButton label={labels.cancel} icon={<X size={14} aria-hidden="true" />} onClick={close} />
          </div>
          <div className="flex min-h-0 flex-col gap-3 overflow-y-auto px-4 pb-3">
            <Dialog.Description className="text-xs text-(--slate)" style={{ margin: 0 }}>
              {bits ? labels.projectBitsIntro : labels.projectJatsIntro}
            </Dialog.Description>
            {step.kind === 'options' && options}
            {running && (
              <div role="status" className="flex flex-col gap-1 text-xs">
                <span className="font-medium">{progressTitle}</span>
                <span className="text-(--slate)">{compileProgressText(job?.progress ?? null, labels)}</span>
                <ProgressMeter {...compileFraction(job?.progress ?? null)} label={progressTitle} />
              </div>
            )}
            {step.kind === 'done' && (
              <>
                <p className="m-0 text-xs" style={{ overflowWrap: 'anywhere' }}>{labels.projectJatsReady.replace('__file__', () => isolate(step.book.fileName))}</p>
                <JatsWarningsList warnings={step.book.jatsWarnings ?? []} book={bits} />
              </>
            )}
            {step.kind === 'failed' && <p role="alert" className="m-0 text-xs" style={{ color: 'var(--destructive)', overflowWrap: 'anywhere' }}>{step.message}</p>}
            {otherJob && step.kind === 'options' && <p className="m-0 text-xs text-(--slate)">{labels.projectJatsBusy}</p>}
          </div>
          <div className="flex flex-wrap justify-end gap-2 border-t border-(--pt-control-border) px-4 py-3">
            {running ? (
              <Button variant="outline" size="sm" onClick={cancelCompile}>{labels.cancel}</Button>
            ) : step.kind === 'options' ? (
              <>
                <Button variant="outline" size="sm" onClick={close}>{labels.cancel}</Button>
                <Button variant="primary" size="sm" disabled={otherJob || problems.length > 0} onClick={() => { void build(); }}>
                  {labels.projectJatsBuild}
                </Button>
              </>
            ) : (
              <>
                <Button variant="outline" size="sm" onClick={() => setStep({ kind: 'options' })}>{labels.projectJatsBack}</Button>
                {step.kind === 'done' && (
                  <Button variant="primary" size="sm" onClick={() => downloadBytes(step.book.bytes, step.book.fileName, step.book.mime)}>
                    {labels.projectJatsDownload}
                  </Button>
                )}
              </>
            )}
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
