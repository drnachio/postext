'use client';

// Finish the review, on the proofreader's screen: a block at the end of the
// column, over its foot, always in sight and away from the band above the
// page, where the text is worked on. Finish the review unfolds, there, a
// confirmation with the revision and the suggestions left open, and a
// note; Announce tells the server. Then the block says when, with Withdraw
// the notice in case it was a mistake. Suggesting goes on: one made after
// the notice is said, and Announce again gives a newer one. The last
// notice of this account on the revision open is read on opening the book.

import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { CheckCircle2, Flag } from 'lucide-react';
import { useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import type { FinishedReview, ServerClient } from '../server/client.js';
import { useServerConnection, type ServerLink } from '../server/connection.js';
import { serverErrorText, serverShortDate } from '../server/useServer.js';
import { announce, Button } from '../ui/index.js';
import { myLastNotice, openCountText, openSuggestionsOf, suggestedAfter } from './finishedReviews.js';
import type { ReviewSuggestions } from './reviewStore.js';

const FIELD = 'min-w-0 w-full rounded border border-(--pt-control-border) bg-transparent px-1.5 py-1 text-xs';
const WARN = { color: 'var(--pt-warning, #d97706)' };

export function FinishReview({ link, client, data, onChanged }: {
  link: ServerLink;
  client: ServerClient;
  data: ReviewSuggestions | null;
  onChanged: () => Promise<void> | void;
}) {
  const labels = useSandboxLabels();
  const locale = useSandboxSelector((s) => s.locale);
  const me = useServerConnection()?.account.id ?? null;
  const noteId = useId();
  const noteRef = useRef<HTMLInputElement>(null);
  const [notice, setNotice] = useState<FinishedReview | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setNotice(myLastNotice(await client.finishedReviews(link.projectId), me, link.revision));
      setError(null);
    } catch (err) {
      setError(serverErrorText(labels, err, link.url));
    }
  }, [client, link.projectId, link.revision, link.url, me, labels]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (confirming) noteRef.current?.focus();
  }, [confirming]);

  const list = data?.list ?? [];
  const open = openSuggestionsOf(list, me);
  const after = suggestedAfter(list, me, notice);

  const act = async (op: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await op();
    } catch (err) {
      setError(serverErrorText(labels, err, link.url));
    } finally {
      setBusy(false);
    }
  };

  const send = () => act(async () => {
    const made = await client.finishReview(link.projectId, note);
    setNotice(made);
    setConfirming(false);
    setNote('');
    announce(labels.reviewFinishSent);
    // The counts of the list are the server's again.
    await onChanged();
  });

  const withdraw = () => act(async () => {
    if (!notice) return;
    await client.withdrawFinished(link.projectId, notice.id);
    announce(labels.reviewFinishWithdrawn);
    // An earlier notice of this account, if any, is the last word again.
    await load();
  });

  const errorLine = error && <p role="alert" className="m-0 text-[11px]" style={WARN}>{error}</p>;

  if (confirming) {
    return (
      <form
        aria-label={labels.reviewFinish}
        className="flex shrink-0 flex-col gap-1.5 border-t px-3 py-2 text-xs"
        style={{ borderColor: 'var(--rule)', backgroundColor: 'var(--surface)' }}
        onSubmit={(e) => { e.preventDefault(); void send(); }}
        onKeyDown={(e) => { if (e.key === 'Escape') setConfirming(false); }}
      >
        <p className="m-0" data-testid="finish-confirm">
          {labels.reviewFinishConfirm
            .replace('__n__', String(link.revision))
            .replace('__open__', () => openCountText(labels.reviewOpenCountOne, labels.reviewOpenCount, open))}
        </p>
        <label htmlFor={noteId} className="text-[11px] text-(--slate)">{labels.reviewFinishNote}</label>
        <input id={noteId} ref={noteRef} type="text" dir="auto" value={note} maxLength={2000} onChange={(e) => setNote(e.target.value)} className={FIELD} />
        <span className="flex flex-wrap gap-1.5">
          <Button type="submit" size="xs" variant="primary" icon={<Flag size={12} aria-hidden="true" />} disabled={busy}>{labels.reviewFinishSend}</Button>
          <Button size="xs" variant="ghost" disabled={busy} onClick={() => setConfirming(false)}>{labels.cancel}</Button>
        </span>
        {errorLine}
      </form>
    );
  }

  if (notice) {
    return (
      <section aria-label={labels.reviewFinish} className="flex shrink-0 flex-col gap-1 border-t px-3 py-2 text-xs" style={{ borderColor: 'var(--rule)' }}>
        <p role="status" className="m-0 flex items-center gap-1.5 font-semibold" data-testid="finish-state">
          <CheckCircle2 size={13} aria-hidden="true" className="shrink-0 text-(--brand)" />
          {labels.reviewFinished.replace('__date__', () => serverShortDate(notice.fecha, locale))}
        </p>
        {notice.nota && <p className="m-0 text-[11px] italic text-(--slate)" style={{ overflowWrap: 'anywhere' }}>{notice.nota}</p>}
        {after && <p className="m-0 text-[11px]" style={WARN}>{labels.reviewFinishAddedAfter}</p>}
        <span className="flex flex-wrap gap-1.5">
          {after && <Button size="xs" variant="primary" icon={<Flag size={12} aria-hidden="true" />} disabled={busy} onClick={() => setConfirming(true)}>{labels.reviewFinishAgain}</Button>}
          <Button size="xs" variant="outline" disabled={busy} onClick={() => void withdraw()}>{labels.reviewFinishWithdraw}</Button>
        </span>
        {errorLine}
      </section>
    );
  }

  return (
    <div className="flex shrink-0 flex-col gap-1 border-t px-3 py-2" style={{ borderColor: 'var(--rule)' }}>
      <Button size="sm" variant="primary" className="w-full justify-center" icon={<Flag size={13} aria-hidden="true" />} disabled={busy} onClick={() => setConfirming(true)}>
        {labels.reviewFinish}
      </Button>
      {errorLine}
    </div>
  );
}
