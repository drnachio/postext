'use client';

// The project's inbox, for a designer or the editor in charge: the
// deliveries waiting (a `.postext` with only some chapters, sent by
// whoever prepares the text), each with its date, sender, note and
// chapters. Review and apply opens it in Update chapters from a file,
// which pairs, warns and applies as for any file; once applied it is
// marked so on the server, and the next save names it in its note and
// tells the server which revision has it. Discard marks it discarded.
// With no deliveries waiting (or no answer) nothing shows.

import { useCallback, useEffect, useState } from 'react';
import { ChapterUpdateDialog, type ChapterUpdateFile } from '../chapterUpdate/ChapterUpdateDialog.js';
import { useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import { announce, Button, ConfirmPopover } from '../ui/index.js';
import type { ServerClient, ServerDelivery } from './client.js';
import { serverStore, type ServerLink } from './connection.js';
import { serverDate, serverErrorText } from './useServer.js';

const WARN = { color: 'var(--pt-warning, #d97706)' };

/** The note a save proposes for the deliveries applied since the last. */
export function deliveredNote(template: string, delivered: readonly string[] | undefined): string {
  return (delivered ?? []).map((id) => template.replace('__id__', () => id)).join('; ');
}

export function DeliveryInbox({ link, client, localId }: { link: ServerLink; client: ServerClient; localId: string }) {
  const labels = useSandboxLabels();
  const locale = useSandboxSelector((s) => s.locale);
  const [list, setList] = useState<ServerDelivery[]>([]);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ text: string; warn?: boolean } | null>(null);
  const [open, setOpen] = useState<{ id: string; file: ChapterUpdateFile } | null>(null);

  const load = useCallback(async () => {
    try {
      setList(await client.deliveries(link.projectId, { estado: 'pendiente' }));
    } catch {
      // A server without an inbox, or out of reach: nothing to show.
      setList([]);
    }
  }, [client, link.projectId]);

  useEffect(() => {
    void load();
  }, [load, link.revision]);

  const act = async (op: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setMessage(null);
    try {
      await op();
    } catch (err) {
      setMessage({ text: serverErrorText(labels, err, link.url), warn: true });
    } finally {
      setBusy(false);
    }
  };

  const review = (d: ServerDelivery) => act(async () => {
    const bytes = await client.delivery(link.projectId, d.id);
    setOpen({ id: d.id, file: { name: `${d.id}.postext`, bytes } });
  });

  // Applied here: the next save names it; the server hears of it now, and
  // of the revision that has it once saved.
  const applied = (id: string) => act(async () => {
    const delivered = serverStore().link(localId)?.delivered ?? [];
    serverStore().updateLink(localId, { delivered: [...new Set([...delivered, id])] });
    try {
      await client.markDelivery(link.projectId, id, { estado: 'aplicada' });
      setMessage({ text: labels.serverInboxApplied });
      announce(labels.serverInboxApplied);
    } finally {
      await load();
    }
  });

  const discard = (d: ServerDelivery) => act(async () => {
    await client.markDelivery(link.projectId, d.id, { estado: 'descartada' });
    announce(labels.serverInboxDiscarded);
    await load();
  });

  if (list.length === 0 && !message && !open) return null;
  return (
    <section className="flex flex-col gap-1" aria-label={labels.serverInbox.replace('__count__', String(list.length))}>
      {list.length > 0 && <h4 className="m-0 text-[11px] font-semibold">{labels.serverInbox.replace('__count__', String(list.length))}</h4>}
      <ul className="m-0 flex list-none flex-col p-0">
        {list.map((d) => (
          <li key={d.id} className="flex flex-col gap-0.5 border-t border-(--rule) py-1.5" data-delivery={d.id}>
            <span className="text-[10px] text-(--slate)">
              {labels.reviewBy.replace('__name__', () => d.por?.nombre ?? '').replace('__date__', () => serverDate(d.fecha, locale))}
            </span>
            {d.nota && <span className="text-[11px] italic" style={{ overflowWrap: 'anywhere' }}>{d.nota}</span>}
            <span className="text-[11px]" style={{ overflowWrap: 'anywhere' }}>
              {labels.serverInboxChapters.replace('__list__', () => d.capitulos.map((c) => c.title || c.file).join(labels.frameStylesListSeparator))}
            </span>
            <span className="flex flex-wrap gap-1.5">
              <Button size="xs" variant="primary" disabled={busy} onClick={() => void review(d)}>{labels.serverInboxReview}</Button>
              <ConfirmPopover message={labels.serverInboxDiscardConfirm} confirmLabel={labels.serverInboxDiscard} onConfirm={() => void discard(d)}>
                {({ open: confirm }) => <Button size="xs" variant="outline" disabled={busy} onClick={confirm}>{labels.serverInboxDiscard}</Button>}
              </ConfirmPopover>
            </span>
          </li>
        ))}
      </ul>
      {message && <p role={message.warn ? 'alert' : 'status'} className="m-0 text-[11px]" style={message.warn ? WARN : undefined}>{message.text}</p>}
      <ChapterUpdateDialog
        file={open?.file ?? null}
        onClose={() => setOpen(null)}
        onApplied={() => { if (open) void applied(open.id); }}
      />
    </section>
  );
}
