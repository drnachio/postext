'use client';

// The book on screen, when it was opened from a server: which project,
// revision and role, and (to a designer or the editor in charge) Save to
// server with an optional note. When someone saved meanwhile nothing is
// saved: the box says so and offers the server's version as another book,
// never a merge. A designer or the editor in charge also finds here the
// deliveries waiting in the project's inbox; the editor in charge, who
// said they finished reviewing the revision open. "Unsaved changes" shows
// while the book differs from its revision, and a notice when the server
// went past it (RevisionNotices); with no session with the server, a
// warning and Sign in (SignInNotice). Nothing shows for a book with no link.

import { useId, useState } from 'react';
import { CloudUpload, Download } from 'lucide-react';
import { useSandboxLabels, useSandboxProjects, useSandboxStateGetter } from '../context/SandboxContext.js';
import { announce, Button } from '../ui/index.js';
import { ServerError } from './client.js';
import { canDecide, canSave, serverStore, useServerLink } from './connection.js';
import { bookSignature, useSinceRevision } from './bookSignature.js';
import { DeliveryInbox, deliveredNote } from './DeliveryInbox.js';
import { FinishedNotices } from './FinishedNotices.js';
import { ServerAheadNotice, UnsavedChip } from './RevisionNotices.js';
import { openFromServer, saveToServer } from './serverActions.js';
import { SignInNotice } from './SignInNotice.js';
import { roleName, serverErrorText, useLinkClient } from './useServer.js';

const FIELD = 'min-w-0 w-full rounded border border-(--pt-control-border) bg-transparent px-1.5 py-1 text-xs';
const WARN = { color: 'var(--pt-warning, #d97706)' };

/** The note a save proposes: the suggestions applied since the last one. */
export function appliedNote(template: string, applied: readonly string[] | undefined): string {
  return applied && applied.length > 0 ? template.replace('__ids__', () => applied.join(', ')) : '';
}

export function ServerLinkBox({ compact = false }: { compact?: boolean }) {
  // A box of its own for each book: what was said about one is not shown
  // on the next.
  const activeProjectId = useSandboxProjects().activeProjectId;
  return <LinkBox key={activeProjectId ?? ''} compact={compact} />;
}

function LinkBox({ compact }: { compact: boolean }) {
  const labels = useSandboxLabels();
  const getState = useSandboxStateGetter();
  const { activeProjectId, packProject, importBundleBytes, rename } = useSandboxProjects();
  const link = useServerLink(activeProjectId);
  const client = useLinkClient(link);
  const noteId = useId();
  const proposed = [deliveredNote(labels.serverInboxNote, link?.delivered), appliedNote(labels.serverAppliedNote, link?.applied)].filter(Boolean).join('; ');
  // The note proposed follows the suggestions applied, until the reader
  // writes one.
  const [draft, setDraft] = useState<string | null>(null);
  const note = draft ?? proposed;
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ text: string; warn?: boolean } | null>(null);
  const [conflict, setConflict] = useState<number | null>(null);
  // Nothing to save while the book is as its revision has it.
  const since = useSinceRevision(activeProjectId);
  const unchanged = since === 'same';

  if (!link || !activeProjectId) return null;
  const savable = canSave(link);

  const save = async () => {
    if (!client || busy) return;
    setBusy(true);
    setMessage(null);
    setConflict(null);
    const delivered = link.delivered ?? [];
    try {
      const { entry } = await saveToServer(client, activeProjectId, link, {
        packProject: () => packProject(),
        chapterIds: () => getState().chapters.map((c) => c.id),
        signature: () => bookSignature(getState()),
      }, note);
      setDraft(null);
      // The deliveries applied: the server learns which revision has them.
      if (delivered.length > 0) {
        serverStore().updateLink(activeProjectId, { delivered: [] });
        await Promise.all(delivered.map((id) => client.markDelivery(link.projectId, id, { estado: 'aplicada', revision: entry.revision }).catch(() => undefined)));
      }
      const text = labels.serverSaved.replace('__n__', String(entry.revision));
      setMessage({ text });
      announce(text);
    } catch (err) {
      if (err instanceof ServerError && err.status === 409) {
        setConflict(err.revision ?? null);
        setMessage({ text: labels.serverConflict.replace('__n__', String(err.revision ?? '?')).replace('__base__', String(link.revision)), warn: true });
      } else {
        setMessage({ text: serverErrorText(labels, err, link.url), warn: true });
      }
    } finally {
      setBusy(false);
    }
  };

  const downloadCurrent = async () => {
    if (!client || busy) return;
    setBusy(true);
    try {
      const opened = await openFromServer(client, { id: link.projectId, nombre: link.projectName, papel: link.role }, { importBundleBytes, rename });
      announce(labels.serverOpened.replace('__project__', () => link.projectName).replace('__n__', String(opened.revision)));
      setConflict(null);
      setMessage(null);
    } catch (err) {
      setMessage({ text: serverErrorText(labels, err, link.url), warn: true });
    } finally {
      setBusy(false);
    }
  };

  const status = link.readOnly
    ? labels.serverLinkedReadOnly.replace('__project__', () => link.projectName).replace('__n__', String(link.revision))
    : labels.serverLinked.replace('__project__', () => link.projectName).replace('__n__', String(link.revision)).replace('__role__', () => roleName(labels, link.role));

  return (
    <div className="mb-2 flex flex-col gap-1.5 rounded border border-(--rule) p-2 text-xs" style={{ backgroundColor: 'var(--surface)' }}>
      <SignInNotice link={link} />
      {!compact && <p className="m-0" style={{ overflowWrap: 'anywhere' }}>{status}</p>}
      <UnsavedChip link={link} since={since} />
      {client && conflict === null && <ServerAheadNotice link={link} client={client} since={since} />}
      {client && canDecide(link) && <FinishedNotices link={link} client={client} />}
      {savable && client && (
        <>
          <label htmlFor={noteId} className="text-[11px] text-(--slate)">{labels.serverNote}</label>
          <input id={noteId} type="text" dir="auto" value={note} onChange={(e) => setDraft(e.target.value)} className={FIELD} />
          <div className="flex flex-wrap items-center gap-1.5">
            <Button size="xs" variant="primary" icon={<CloudUpload size={12} aria-hidden="true" />} disabled={busy || unchanged} onClick={() => void save()}>
              {busy ? labels.serverSaving : labels.serverSave}
            </Button>
            {unchanged && !busy && <span className="text-[11px] text-(--slate)">{labels.serverNoChanges.replace('__n__', String(link.revision))}</span>}
          </div>
        </>
      )}
      {message && <p role={message.warn ? 'alert' : 'status'} className="m-0 text-[11px]" style={message.warn ? WARN : undefined}>{message.text}</p>}
      {savable && client && <DeliveryInbox key={link.revision} link={link} client={client} localId={activeProjectId} />}
      {conflict !== null && client && (
        <div>
          <Button size="xs" variant="outline" icon={<Download size={12} aria-hidden="true" />} disabled={busy} onClick={() => void downloadCurrent()}>
            {labels.serverDownloadCurrent}
          </Button>
        </div>
      )}
    </div>
  );
}
