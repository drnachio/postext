'use client';

// The Books panel's "Export CI workflow…" (#1963, #2000): a book's checks
// and builds for GitHub Actions, GitLab CI, Bitbucket Pipelines or Azure
// Pipelines, downloaded as the workflow file
// alone or as a repository starter (the book unpacked in `book/`, the
// workflow and a README).

import { useEffect, useId, useState, type ReactNode } from 'react';
import { Dialog } from '@base-ui/react/dialog';
import { X } from '../../icons/index.js';
import { type ProjectSummary, useSandboxLabels, useSandboxProjects } from '../../context/SandboxContext.js';
import { CI_PUBLISHING, CI_TOKEN_VARIABLE, ciWorkflow, type CiActionRef, type CiOutput, type CiPublish, type CiSystem, type CiWorkflowOptions } from '../../export/ci/ciWorkflow.js';
import { repositoryStarter } from '../../export/ci/repositoryStarter.js';
import { localeDisplayName } from '../../presets/localeNames.js';
import { downloadBytes } from '../../storage/persistence/files.js';
import { Button, IconButton, Select, Switch, usePortalContainer } from '../../ui/index.js';
import { POPUP_SURFACE, POPUP_Z_INDEX } from '../../ui/layout/surface.js';
import { SANDBOX_VERSION } from '../../version.js';
import { isolate } from '../../word/WordImportDialog.js';
import { compileEditions } from './compile.js';

export interface CiExportDialogProps {
  /** The book the workflow is for; null keeps the dialog shut. */
  project: ProjectSummary | null;
  uiLocale: string;
  onClose: () => void;
}

const YAML_MIME = 'application/yaml';

export function CiExportDialog({ project, uiLocale, onClose }: CiExportDialogProps) {
  const labels = useSandboxLabels();
  const container = usePortalContainer();
  const { exportProject } = useSandboxProjects();
  const titleId = useId();
  const [system, setSystem] = useState<CiSystem>('github');
  const [outputs, setOutputs] = useState<CiOutput[]>(['pdf']);
  const [locales, setLocales] = useState<string[]>([]);
  const [previews, setPreviews] = useState(true);
  const [publish, setPublish] = useState<CiPublish>('none');
  const [strict, setStrict] = useState(false);
  const [actionRef, setActionRef] = useState<CiActionRef>('pinned');
  const [busy, setBusy] = useState(false);
  const editions = project ? compileEditions(project) : [];
  // Every edition of the book opened, all of them ticked.
  useEffect(() => { setLocales([...editions]); }, [project?.id, editions.join('|')]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!project) return <Dialog.Root open={false} />;
  const options: CiWorkflowOptions = {
    system,
    version: SANDBOX_VERSION,
    outputs,
    // A book in one language builds the one it is written in.
    locales: editions.length > 0 ? editions.filter((l) => locales.includes(l)) : [],
    previews,
    publish: CI_PUBLISHING.includes(system) ? publish : 'none',
    strict,
    actionRef,
  };
  const ready = editions.length === 0 || options.locales.length > 0;
  const host = system === 'github' ? 'GitHub' : 'GitLab';
  const workflow = ciWorkflow(options);
  const toggle = <T extends string>(list: readonly T[], value: T, on: boolean): T[] => (on ? [...list, value] : list.filter((v) => v !== value));

  const downloadWorkflow = () => {
    downloadBytes(workflow.text, workflow.path.split('/').pop()!, YAML_MIME);
  };
  const downloadStarter = async () => {
    setBusy(true);
    try {
      await exportProject({ kind: 'project', id: project.id }, {
        deliver: (bundle, fileName) => {
          const zip = repositoryStarter({ files: bundle.files, manifest: bundle.manifest, name: project.name, options });
          downloadBytes(zip, `${fileName}-repository.zip`, 'application/zip');
        },
      });
    } finally {
      setBusy(false);
    }
  };

  const outputChoices: { value: CiOutput; label: string }[] = [
    { value: 'pdf', label: 'PDF' },
    { value: 'epub', label: 'EPUB' },
    { value: 'html', label: 'HTML' },
    { value: 'images', label: labels.projectCiOutputImages },
  ];
  return (
    <Dialog.Root open onOpenChange={(next) => { if (!next) onClose(); }}>
      <Dialog.Portal container={container}>
        <Dialog.Backdrop className="fixed inset-0" style={{ zIndex: POPUP_Z_INDEX, backgroundColor: 'rgba(0, 0, 0, 0.4)' }} />
        <Dialog.Popup
          data-postext-popup=""
          data-testid="ci-export-dialog"
          aria-labelledby={titleId}
          className="fixed left-1/2 top-1/2 flex max-h-[calc(100dvh-16px)] -translate-x-1/2 -translate-y-1/2 flex-col"
          style={{ ...POPUP_SURFACE, zIndex: POPUP_Z_INDEX, width: 'min(520px, calc(100vw - 16px))', fontSize: 13, lineHeight: '19px' }}
        >
          <div className="flex items-start justify-between gap-2 px-4 pt-3">
            <Dialog.Title id={titleId} style={{ fontSize: 15, lineHeight: '20px', fontWeight: 600, margin: '10px 0 0', overflowWrap: 'anywhere' }}>
              {labels.projectCiTitle.replace('__book__', () => isolate(project.name))}
            </Dialog.Title>
            <IconButton label={labels.cancel} icon={<X size={14} aria-hidden="true" />} onClick={onClose} />
          </div>
          <div className="flex min-h-0 flex-col gap-3 overflow-y-auto px-4 pb-3">
            <Dialog.Description className="text-xs text-(--slate)" style={{ margin: 0 }}>
              {labels.projectCiIntro}
            </Dialog.Description>
            <Field label={labels.projectCiSystem}>
              {(id) => (
                <Select
                  ariaLabelledBy={id}
                  value={system}
                  onValueChange={setSystem}
                  options={[
                    { value: 'github', label: labels.projectCiGithub },
                    { value: 'gitlab', label: labels.projectCiGitlab },
                    { value: 'bitbucket', label: labels.projectCiBitbucket },
                    { value: 'azure', label: labels.projectCiAzure },
                  ]}
                />
              )}
            </Field>
            <Checks
              legend={labels.projectCiOutputs}
              choices={outputChoices}
              checked={outputs}
              onChange={(value, on) => setOutputs(toggle(outputs, value, on))}
            />
            {editions.length > 0 && (
              <Checks
                legend={labels.projectCiEditions}
                choices={editions.map((l) => ({ value: l, label: localeDisplayName(l, uiLocale) }))}
                checked={locales}
                onChange={(value, on) => setLocales(toggle(locales, value, on))}
                note={ready ? undefined : labels.projectCiNoEdition}
              />
            )}
            {CI_PUBLISHING.includes(system) && (
            <Field label={labels.projectCiPublish}>
              {(id) => (
                <Select
                  ariaLabelledBy={id}
                  value={publish}
                  onValueChange={setPublish}
                  options={[
                    { value: 'none', label: labels.projectCiPublishNone },
                    { value: 'pages', label: labels.projectCiPublishPages.replace('__host__', host) },
                    { value: 'release', label: labels.projectCiPublishRelease },
                  ]}
                />
              )}
            </Field>
            )}
            {system === 'github' && (
              <Field label={labels.projectCiAction}>
                {(id) => (
                  <Select
                    ariaLabelledBy={id}
                    value={actionRef}
                    onValueChange={setActionRef}
                    options={[
                      { value: 'pinned', label: labels.projectCiActionPinned.replace('__tag__', `v${SANDBOX_VERSION}`) },
                      { value: 'major', label: labels.projectCiActionMajor.replace('__tag__', `v${SANDBOX_VERSION.split('.')[0]}`) },
                    ]}
                  />
                )}
              </Field>
            )}
            <Toggle
              label={labels.projectCiPreviews}
              hint={CI_TOKEN_VARIABLE[system] ? labels.projectCiPreviewsTokenHint : labels.projectCiPreviewsHint}
              checked={previews}
              onChange={setPreviews}
            />
            <Toggle label={labels.projectCiStrict} hint={labels.projectCiStrictHint} checked={strict} onChange={setStrict} />
            <p className="m-0 text-xs text-(--slate)" style={{ overflowWrap: 'anywhere' }}>
              {labels.projectCiWorkflowPath.replace('__path__', workflow.path)}
            </p>
          </div>
          <div className="flex flex-wrap justify-end gap-2 border-t border-(--pt-control-border) px-4 py-3">
            <Button variant="outline" size="sm" onClick={onClose}>{labels.cancel}</Button>
            <Button variant="outline" size="sm" disabled={!ready || busy} onClick={() => { void downloadStarter(); }}>
              {labels.projectCiDownloadStarter}
            </Button>
            <Button variant="primary" size="sm" disabled={!ready} onClick={downloadWorkflow}>
              {labels.projectCiDownloadWorkflow}
            </Button>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** A labelled control: the label's id goes to the control. */
function Field({ label, children }: { label: string; children: (labelId: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <span id={id} className="text-xs font-semibold">{label}</span>
      {children(id)}
    </div>
  );
}

/** A group of check boxes under a legend. */
function Checks<T extends string>({ legend, choices, checked, onChange, note }: {
  legend: string;
  choices: readonly { value: T; label: string }[];
  checked: readonly T[];
  onChange: (value: T, on: boolean) => void;
  note?: string;
}) {
  const noteId = useId();
  return (
    <fieldset className="m-0 border-0 p-0" aria-describedby={note ? noteId : undefined}>
      <legend className="mb-1 p-0 text-xs font-semibold">{legend}</legend>
      <div className="flex flex-wrap gap-x-4">
        {choices.map((c) => (
          <label key={c.value} className="flex min-h-11 cursor-pointer items-center gap-1.5">
            <input type="checkbox" checked={checked.includes(c.value)} onChange={(e) => onChange(c.value, e.target.checked)} />
            {c.label}
          </label>
        ))}
      </div>
      {note && <p id={noteId} role="alert" className="m-0 text-xs" style={{ color: 'var(--destructive)' }}>{note}</p>}
    </fieldset>
  );
}

/** An on/off setting with its explanation. */
function Toggle({ label, hint, checked, onChange }: { label: string; hint: string; checked: boolean; onChange: (on: boolean) => void }) {
  const id = useId();
  return (
    <div className="flex min-h-11 items-center justify-between gap-3">
      <label htmlFor={id} className="flex min-w-0 cursor-pointer flex-col">
        <span className="text-xs font-semibold">{label}</span>
        <span id={`${id}-hint`} className="text-xs text-(--slate)">{hint}</span>
      </label>
      <Switch id={id} checked={checked} onCheckedChange={onChange} ariaDescribedBy={`${id}-hint`} />
    </div>
  );
}
