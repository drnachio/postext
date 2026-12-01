'use client';

// What a linked book says about the server's revisions (revisionNotice.ts).
// To a proofreader or a reader, over the page: a newer book, and Open it
// (the copy already linked to that revision, or a new one; their open
// suggestions are found again in it). To whoever saves, in the linked
// book's box: that the server went on, and its version to open (never a
// merge), or that the changes here are in conflict with it; and "Unsaved
// changes" while the book differs from its revision.

import { useState } from 'react';
import { AlertTriangle, CircleDot, Download, RefreshCw } from 'lucide-react';
import { useSandboxLabels, useSandboxProjects } from '../context/SandboxContext.js';
import { announce, Button } from '../ui/index.js';
import type { ServerClient, ServerProject } from './client.js';
import type { ServerLink } from './connection.js';
import { linkNotice, showsUnsaved, type SinceRevision } from './revisionNotice.js';
import { openCurrentBook } from './serverActions.js';
import { serverErrorText } from './useServer.js';
import { useServerProject } from './useServerProject.js';

const WARN = { color: 'var(--pt-warning, #d97706)' };

/** Open a project's current revision from a notice, and what went wrong. */
function useOpenCurrent(link: ServerLink, client: ServerClient | null) {
  const labels = useSandboxLabels();
  const { projects, activate, importBundleBytes, rename, remove } = useSandboxProjects();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const open = async (project: ServerProject) => {
    if (!client || busy) return;
    setBusy(true);
    setError(null);
    try {
      const { revision } = await openCurrentBook(client, project, projects.map((p) => p.id), { activate, importBundleBytes, rename, remove });
      announce(labels.serverOpened.replace('__project__', () => project.nombre).replace('__n__', String(revision)));
    } catch (err) {
      setError(serverErrorText(labels, err, link.url));
    } finally {
      setBusy(false);
    }
  };
  return { open, busy, error };
}

/** Over the proofreader's (or the reader's) page: a newer book. */
export function NewVersionBanner({ link, client }: { link: ServerLink; client: ServerClient | null }) {
  const labels = useSandboxLabels();
  const project = useServerProject(link, client);
  const { open, busy, error } = useOpenCurrent(link, client);
  const notice = linkNotice(link, project?.revision, 'pending');
  if (notice.kind !== 'newVersion' || !project) return null;
  return (
    <section
      role="status"
      data-testid="new-version-banner"
      className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5 text-xs"
      style={{ borderColor: 'var(--rule)', backgroundColor: 'color-mix(in srgb, var(--brand) 12%, var(--surface))' }}
    >
      <RefreshCw size={13} aria-hidden="true" className="shrink-0 text-(--brand)" />
      <span className="min-w-0 flex-1 font-semibold">{labels.serverNewVersion.replace('__n__', String(notice.revision))}</span>
      <Button size="xs" variant="primary" disabled={busy} onClick={() => void open(project)}>{labels.serverNewVersionOpen}</Button>
      {error && <p role="alert" className="m-0 w-full text-[11px]" style={WARN}>{error}</p>}
    </section>
  );
}

/** In the linked book's box: the server went past this book. */
export function ServerAheadNotice({ link, client, since }: { link: ServerLink; client: ServerClient; since: SinceRevision }) {
  const labels = useSandboxLabels();
  const project = useServerProject(link, client);
  const { open, busy, error } = useOpenCurrent(link, client);
  const notice = linkNotice(link, project?.revision, since);
  if ((notice.kind !== 'serverAhead' && notice.kind !== 'serverAheadConflict') || !project) return null;
  const conflict = notice.kind === 'serverAheadConflict';
  const text = (conflict ? labels.serverAheadConflict : labels.serverAhead).replace('__n__', String(notice.revision));
  return (
    <div data-testid="server-ahead" className="flex flex-col items-start gap-1 text-[11px]">
      <p role={conflict ? 'alert' : 'status'} className="m-0 flex items-baseline gap-1.5" style={conflict ? WARN : { color: 'var(--slate)' }}>
        {conflict && <AlertTriangle size={12} aria-hidden="true" className="shrink-0 self-center" />}
        <span style={{ overflowWrap: 'anywhere' }}>{text}</span>
      </p>
      <Button size="xs" variant="outline" icon={<Download size={12} aria-hidden="true" />} disabled={busy} onClick={() => void open(project)}>
        {labels.serverDownloadCurrent}
      </Button>
      {error && <p role="alert" className="m-0" style={WARN}>{error}</p>}
    </div>
  );
}

/** "Unsaved changes", while a book this person saves differs from its
 *  revision. */
export function UnsavedChip({ link, since }: { link: ServerLink; since: SinceRevision }) {
  const labels = useSandboxLabels();
  if (!showsUnsaved(link, since)) return null;
  return (
    <span
      data-testid="unsaved-chip"
      className="inline-flex w-fit items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-semibold"
      style={{ ...WARN, borderColor: 'currentColor', backgroundColor: 'color-mix(in srgb, var(--pt-warning, #d97706) 12%, transparent)' }}
    >
      <CircleDot size={11} aria-hidden="true" />
      {labels.serverUnsaved}
    </span>
  );
}
