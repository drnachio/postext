'use client';

// The book's suggestions: open ones or all, by chapter, by author; each
// with the old text struck through and the new one, its comment, author
// and date. A click goes to its place, in the text and on the page. Ones
// whose text is not found any more are listed apart, to decide by hand.
// The editor in charge accepts (the change is applied, one Undo step) or
// rejects (no text changes); Export review saves the server's CSV and the
// book's PDF. On the proofreader's screen (`simple`) the list shows open
// ones or all, and nothing else to choose.

import { useEffect, useMemo, useState } from 'react';
import { FileSpreadsheet, FileText, RefreshCw } from 'lucide-react';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector, useSandboxStateGetter, useSandboxStore } from '../context/SandboxContext.js';
import { canTakeOut } from '../storage/takeOut.js';
import { useCompileBook } from '../export/useCompileBook.js';
import { slugify } from '../panels/resources/slugify.js';
import type { ServerClient, Suggestion, SuggestionPatch } from '../server/client.js';
import { canDecide, canSuggest, serverStore, useServerConnection, type ServerLink } from '../server/connection.js';
import { serverErrorText } from '../server/useServer.js';
import { downloadBytes } from '../storage/persistence.js';
import { announce, Button, IconButton, SegmentedControl, Select } from '../ui/index.js';
import { movedAnchors, placeOf, planAcceptance, withMoved, writeReviewEdits, type ReviewBook } from './reviewActions.js';
import { selectSuggestion, takeReviewAuthor, useReviewAuthorRequest, useSelectedSuggestion, type ReviewSuggestions } from './reviewStore.js';
import { SuggestionItem } from './SuggestionItem.js';

const ALL = '*';

export function SuggestionList({ link, client, book, data, onChanged, simple = false }: {
  link: ServerLink;
  client: ServerClient | null;
  book: ReviewBook;
  data: ReviewSuggestions | null;
  onChanged: () => Promise<void> | void;
  simple?: boolean;
}) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const store = useSandboxStore();
  const getState = useSandboxStateGetter();
  const activeProjectId = useSandboxSelector((s) => s.activeProjectId);
  const compileBook = useCompileBook();
  const selected = useSelectedSuggestion();
  const [show, setShow] = useState<'open' | 'all'>('open');
  const [chapter, setChapter] = useState(ALL);
  const [author, setAuthor] = useState(ALL);
  const [busy, setBusy] = useState(false);
  // A work-table link to review one person's suggestions: the open ones,
  // theirs.
  const requested = useReviewAuthorRequest(activeProjectId);
  useEffect(() => {
    if (!requested || !activeProjectId) return;
    setAuthor(requested);
    setShow('open');
    takeReviewAuthor(activeProjectId);
  }, [requested, activeProjectId]);
  const [message, setMessage] = useState<{ text: string; warn?: boolean } | null>(null);
  const decides = canDecide(link) && client !== null;
  // The account signed in (as the server says it now, else as it said on
  // signing in) changes and withdraws its own open ones.
  const signedIn = useServerConnection()?.account.id;
  const [asked, setAsked] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    client?.me().then((r) => { if (live) setAsked(r.cuenta.id); }, () => undefined);
    return () => { live = false; };
  }, [client]);
  const me = asked ?? signedIn;
  const owns = (s: Suggestion) => canSuggest(link) && client !== null && !!me && s.autor.id === me;

  const all = useMemo(() => withMoved(data?.list ?? [], link.moved), [data, link.moved]);
  const placed = useMemo(() => all.map((s) => ({ s, place: placeOf(book, link.files, s) })), [all, book, link.files]);
  const order = (id: string | null) => (id ? book.chapters.findIndex((c) => c.id === id) : book.chapters.length);
  const shown = placed
    .filter(({ s, place }) => (show === 'all' || s.estado === 'abierta')
      && (chapter === ALL || place.chapterId === chapter)
      && (author === ALL || s.autor.id === author))
    .sort((a, b) => order(a.place.chapterId) - order(b.place.chapterId) || (a.place.range?.start ?? 0) - (b.place.range?.start ?? 0));
  const anchored = shown.filter((x) => x.place.range || x.s.tipo === 'comentario');
  const lost = shown.filter((x) => !x.place.range && x.s.tipo !== 'comentario');
  const authors = [...new Map(all.map((s) => [s.autor.id, s.autor.nombre])).entries()];
  const chapterIds = [...new Set(placed.map((x) => x.place.chapterId).filter((id): id is string => id !== null))];

  const goTo = (s: Suggestion) => {
    selectSuggestion(s.id);
    const place = placeOf(getState(), link.files, s);
    if (!place.chapterId || !place.range) return;
    dispatch({ type: 'SET_PENDING_EDITOR_FOCUS', payload: { chapterId: place.chapterId, anchor: place.range.start, head: place.range.end, selectWord: false } });
  };

  /** Run `op` against the server; resolves to whether it went through. */
  const run = async (op: () => Promise<void>): Promise<boolean> => {
    if (busy || !client) return false;
    setBusy(true);
    setMessage(null);
    let ok = false;
    try {
      await op();
      ok = true;
    } catch (err) {
      setMessage({ text: serverErrorText(labels, err, link.url), warn: true });
    } finally {
      setBusy(false);
      await onChanged();
    }
    return ok;
  };

  /** Accept: each decided on the server, then applied here as one step.
   *  `manual`: accepted as they are, their text changed by hand. */
  const accept = (list: Suggestion[], manual = false) => run(async () => {
    const plan = manual ? { edits: [], applied: list.map((s) => s.id), skipped: [] } : planAcceptance(getState(), link.files, list);
    const decided: string[] = [];
    for (const id of plan.applied) {
      await client!.decide(link.projectId, id, 'aceptada');
      decided.push(id);
    }
    // Planned again on the text as it is now, with the ones decided.
    const now = getState();
    const final = manual ? plan : planAcceptance(now, link.files, list.filter((s) => decided.includes(s.id)));
    // The open ones of the same chapters, carried past the changes.
    const others = all.filter((s) => s.estado === 'abierta' && !decided.includes(s.id));
    const moved = { ...Object.fromEntries(Object.entries(link.moved ?? {}).filter(([id]) => !decided.includes(id))), ...movedAnchors(now, link.files, final.edits, others) };
    writeReviewEdits(dispatch, store.history, final.edits, now.activeChapterId);
    if (activeProjectId) serverStore().updateLink(activeProjectId, { applied: [...new Set([...(link.applied ?? []), ...decided])], moved });
    const text = labels.reviewAccepted.replace('__count__', String(decided.length))
      + (plan.skipped.length > 0 ? ` ${labels.reviewSkipped.replace('__count__', String(plan.skipped.length))}` : '');
    setMessage({ text, warn: plan.skipped.length > 0 });
    announce(text);
  });

  const reject = (s: Suggestion) => run(async () => {
    await client!.decide(link.projectId, s.id, 'rechazada');
    announce(labels.reviewRejected);
  });

  const edit = (s: Suggestion, patch: SuggestionPatch) => run(async () => {
    await client!.editSuggestion(link.projectId, s.id, patch);
    announce(patch.estado === 'retirada' ? labels.reviewWithdrawn : labels.reviewEdited);
  });

  const exportCsv = () => run(async () => {
    const bytes = await client!.suggestionsCsv(link.projectId);
    downloadBytes(bytes, `${slugify(link.projectName) || 'review'}-r${link.revision}.csv`, 'text/csv');
  });

  const openShown = anchored.filter((x) => x.s.estado === 'abierta').map((x) => x.s);

  return (
    <section className="flex flex-col gap-1.5" aria-label={labels.reviewSuggestions}>
      <div className="flex flex-wrap items-center gap-1">
        <h3 className="m-0 flex-1 text-[13px] font-semibold">{labels.reviewSuggestions}</h3>
        <IconButton label={labels.serverRefresh} icon={<RefreshCw size={13} />} onClick={() => void onChanged()} disabled={!client || data?.loading} />
        {!simple && canTakeOut(activeProjectId) && <IconButton label={labels.reviewExportCsv} icon={<FileSpreadsheet size={13} />} onClick={() => void exportCsv()} disabled={!client || busy} />}
        {!simple && activeProjectId && canTakeOut(activeProjectId) && <IconButton label={labels.reviewExportPdf} icon={<FileText size={13} />} onClick={() => void compileBook(activeProjectId, 'pdf')} />}
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        <SegmentedControl
          size="sm"
          value={show}
          onValueChange={setShow}
          ariaLabel={labels.reviewSuggestions}
          options={[{ value: 'open', label: labels.reviewFilterOpen }, { value: 'all', label: labels.reviewFilterAll }]}
        />
        {!simple && (<>
        <Select
          size="sm"
          value={chapter}
          onValueChange={setChapter}
          ariaLabel={labels.reviewFilterChapter}
          options={[{ value: ALL, label: labels.reviewAllChapters }, ...chapterIds.map((id) => ({ value: id, label: book.chapters.find((c) => c.id === id)?.title ?? id }))]}
          className="min-w-[110px] flex-1"
        />
        <Select
          size="sm"
          value={author}
          onValueChange={setAuthor}
          ariaLabel={labels.reviewFilterAuthor}
          options={[{ value: ALL, label: labels.reviewAllAuthors }, ...authors.map(([id, name]) => ({ value: id, label: name }))]}
          className="min-w-[110px] flex-1"
        />
        </>)}
      </div>
      {decides && openShown.length > 1 && (
        <div>
          <Button size="xs" variant="primary" disabled={busy} onClick={() => void accept(openShown)}>
            {labels.reviewAcceptAll.replace('__count__', String(openShown.length))}
          </Button>
        </div>
      )}
      {message && <p role={message.warn ? 'alert' : 'status'} className="m-0 text-[11px]" style={message.warn ? { color: 'var(--pt-warning, #d97706)' } : undefined}>{message.text}</p>}
      {data?.error && <p role="alert" className="m-0 text-[11px]" style={{ color: 'var(--pt-warning, #d97706)' }}>{data.error}</p>}
      {data?.loading && all.length === 0 && <p role="status" className="m-0 text-[11px] text-(--slate)">{labels.reviewLoading}</p>}
      {!data?.loading && shown.length === 0 && <p className="m-0 text-[11px] text-(--slate)">{labels.reviewEmpty}</p>}
      <ul className="m-0 flex list-none flex-col p-0">
        {anchored.map(({ s, place }) => (
          <SuggestionItem key={s.id} s={s} chapterTitle={titleOf(book, place.chapterId, s)} selected={selected === s.id} lost={false} decides={decides} own={owns(s)} busy={busy}
            onGo={() => goTo(s)} onAccept={() => void accept([s])} onReject={() => void reject(s)} onEdit={(patch) => edit(s, patch)} />
        ))}
      </ul>
      {lost.length > 0 && (
        <>
          <h4 className="m-0 mt-1 text-[11px] font-semibold" style={{ color: 'var(--pt-warning, #d97706)' }}>{labels.reviewUnanchoredGroup.replace('__count__', String(lost.length))}</h4>
          <ul className="m-0 flex list-none flex-col p-0">
            {lost.map(({ s, place }) => (
              <SuggestionItem key={s.id} s={s} chapterTitle={titleOf(book, place.chapterId, s)} selected={selected === s.id} lost decides={decides} own={owns(s)} busy={busy}
                onGo={() => goTo(s)} onAccept={() => void accept([s], true)} onReject={() => void reject(s)} onEdit={(patch) => edit(s, patch)} />
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

/** The chapter's title in the book, else the one the server gave. */
function titleOf(book: ReviewBook, chapterId: string | null, s: Suggestion): string {
  return (chapterId ? book.chapters.find((c) => c.id === chapterId)?.title : undefined) ?? s.tituloCapitulo ?? s.capitulo;
}
