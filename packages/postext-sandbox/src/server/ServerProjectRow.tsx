'use client';

// A project of the server in the Books panel: its name, your role, its
// revision; Open brings its book in as a local book linked to it (the one
// already opened at that revision is opened again instead), and its
// revisions can be listed and an earlier one opened to look at.

import { useState } from 'react';
import { ChevronRight } from 'lucide-react';
import { useSandboxDispatch, useSandboxLabels, useSandboxProjects, useSandboxSelector } from '../context/SandboxContext.js';
import { announce, Button, RowTag } from '../ui/index.js';
import type { ServerClient, ServerProject, ServerRevision } from './client.js';
import { openCurrentBook, openFromServer } from './serverActions.js';
import { roleName, serverDate, serverErrorText } from './useServer.js';

export function ServerProjectRow({ project, client }: { project: ServerProject; client: ServerClient }) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const locale = useSandboxSelector((s) => s.locale);
  const { projects, activate, importBundleBytes, rename, remove } = useSandboxProjects();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [revisions, setRevisions] = useState<ServerRevision[] | null>(null);
  const [showRevisions, setShowRevisions] = useState(false);

  const run = async (op: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await op();
    } catch (err) {
      setError(serverErrorText(labels, err, client.url));
    } finally {
      setBusy(false);
    }
  };

  const open = (revision?: number) => run(async () => {
    const readOnly = revision !== undefined && revision !== project.revision;
    if (readOnly) {
      await openFromServer(client, project, { importBundleBytes, rename }, {
        revision, readOnly: true, name: labels.serverEarlierName.replace('__name__', () => project.nombre).replace('__n__', String(revision)),
      });
    } else {
      ({ revision } = await openCurrentBook(client, project, projects.map((p) => p.id), { importBundleBytes, rename, activate, remove }));
    }
    announce(labels.serverOpened.replace('__project__', () => project.nombre).replace('__n__', String(revision ?? project.revision)));
    // A proofreader goes to the text and its suggestions.
    if (!readOnly && project.papel === 'correccion') dispatch({ type: 'SET_PANEL', payload: 'markdown' });
  });

  const toggleRevisions = () => run(async () => {
    const next = !showRevisions;
    setShowRevisions(next);
    if (next) setRevisions(await client.revisions(project.id));
  });

  return (
    <li className="flex flex-col gap-1 border-t border-(--rule) py-1.5 text-xs">
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="min-w-0 flex-1 font-medium" style={{ overflowWrap: 'anywhere' }}>{project.nombre}</span>
        <RowTag>{roleName(labels, project.papel)}</RowTag>
      </div>
      <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-(--slate)">
        <span className="flex-1">
          {project.revision > 0 ? labels.serverRevision.replace('__n__', String(project.revision)) : labels.serverNoBook}
          {project.actualizado ? ` · ${serverDate(project.actualizado, locale)}` : ''}
        </span>
        {project.revision > 0 && (
          <Button size="xs" variant="ghost" onClick={() => void toggleRevisions()} aria-expanded={showRevisions} icon={<ChevronRight size={11} aria-hidden="true" className="rtl:-scale-x-100" style={{ transform: showRevisions ? 'rotate(90deg)' : undefined }} />}>
            {labels.serverRevisions}
          </Button>
        )}
        <Button size="xs" variant="outline" disabled={busy || project.revision === 0} onClick={() => void open()}>{labels.serverOpen}</Button>
      </div>
      {error && <p role="alert" className="m-0 text-[11px]" style={{ color: 'var(--pt-warning, #d97706)' }}>{error}</p>}
      {showRevisions && revisions && (
        <ul className="m-0 flex list-none flex-col gap-1 p-0 ps-3" aria-label={labels.serverRevisions}>
          {revisions.map((r) => (
            <li key={r.revision} className="flex flex-wrap items-start gap-1.5 text-[11px]">
              <span className="min-w-0 flex-1" style={{ overflowWrap: 'anywhere' }}>
                {labels.serverRevisionBy
                  .replace('__n__', String(r.revision))
                  .replace('__date__', () => serverDate(r.fecha, locale))
                  .replace('__name__', () => r.por?.nombre ?? '')}
                {r.nota ? <span className="block text-(--slate)">{r.nota}</span> : null}
              </span>
              {r.revision !== project.revision && (
                <Button size="xs" variant="ghost" disabled={busy} onClick={() => void open(r.revision)}>{labels.serverOpenRevision}</Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
