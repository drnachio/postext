'use client';

// A suggestion for the text selected: on a page (a drag there selects it
// in the editor) or in the read-only editor itself; on the proofreader's
// screen, in the band above the page (`banner`), the form unfolding there. Replace with…, Delete,
// Insert (at the caret, or after the selection) or Comment; the anchor is
// made from the chapter's text and sent with the chapter's file in the
// bundle, against the revision the book was opened at.

import { useId, useState, type KeyboardEvent } from 'react';
import { useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import { ServerError, type ServerClient, type SuggestionKind } from '../server/client.js';
import type { ServerLink } from '../server/connection.js';
import { serverErrorText } from '../server/useServer.js';
import { announce, Button } from '../ui/index.js';
import { makeAnchor } from './anchors.js';
import { chapterText, type ReviewBook } from './reviewActions.js';

const FIELD = 'min-w-0 w-full rounded border border-(--pt-control-border) bg-transparent px-1.5 py-1 text-xs';
const SNIPPET = 90;
/** The band above the page shows less of a selection, on one line. */
const BANNER_SNIPPET = 70;

/** Enter sends the suggestion, as in a chat box; Shift+Enter breaks the
 *  line. Otherwise a proofreader who ends with Enter leaves a line break
 *  inside the paragraph it replaces. */
export function sendOnEnter(e: KeyboardEvent<HTMLTextAreaElement>) {
  if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return;
  e.preventDefault();
  e.currentTarget.form?.requestSubmit();
}

/** The new text as sent: without the line breaks it ends on. */
export const cleanNew = (text: string) => text.replace(/[\r\n]+$/, '');

/** The selection a form was opened on. */
interface Target {
  kind: SuggestionKind;
  chapterId: string;
  from: number;
  to: number;
}

/** A long selection, cut in the middle for the box. */
export function snippet(text: string, max = SNIPPET): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  if (flat.length <= max) return flat;
  const half = Math.floor((max - 1) / 2);
  return `${flat.slice(0, half)}…${flat.slice(flat.length - half)}`;
}

export function SuggestBox({ link, client, book, onSent, banner = false }: { link: ServerLink; client: ServerClient; book: ReviewBook; onSent: () => void; banner?: boolean }) {
  const labels = useSandboxLabels();
  const selection = useSandboxSelector((s) => s.selection);
  const ids = useId();
  const [target, setTarget] = useState<Target | null>(null);
  const [nuevo, setNuevo] = useState('');
  const [comment, setComment] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const file = link.files[book.activeChapterId];
  const from = Math.min(selection.from, selection.to);
  const to = Math.max(selection.from, selection.to);
  const selected = book.markdown.slice(from, to);
  const hasText = to > from;
  // A selection of white space alone is no text to replace, delete or
  // comment on; an insertion still goes after it.
  const onText = hasText && selected.trim().length > 0;

  const start = (kind: SuggestionKind) => {
    setError(null);
    setNuevo(kind === 'sustitucion' ? selected : '');
    setComment('');
    // An insertion goes at the caret, or after the text selected.
    setTarget({ kind, chapterId: book.activeChapterId, from: kind === 'insercion' ? to : from, to });
  };

  const send = async () => {
    if (!target || busy) return;
    const text = chapterText(book, target.chapterId) ?? '';
    const chapterFile = link.files[target.chapterId];
    if (!chapterFile) return;
    setBusy(true);
    setError(null);
    try {
      await client.createSuggestion(link.projectId, {
        capitulo: chapterFile,
        revision: link.revision,
        ancla: makeAnchor(text, target.from, target.to),
        tipo: target.kind,
        nuevo: target.kind === 'supresion' || target.kind === 'comentario' ? '' : cleanNew(nuevo),
        comentario: comment.trim(),
      });
      setTarget(null);
      announce(labels.reviewSent);
      onSent();
    } catch (err) {
      setError(err instanceof ServerError && err.key === 'ancla_no_coincide' ? labels.reviewAnchorMismatch : serverErrorText(labels, err, link.url));
    } finally {
      setBusy(false);
    }
  };

  if (!file) return <p className="m-0 text-[11px] text-(--slate)">{labels.reviewChapterNotOnServer}</p>;
  const hint = banner ? labels.reviewPageHint : labels.reviewSelectHint;

  if (target) {
    const needsText = target.kind === 'sustitucion' || target.kind === 'insercion';
    const quoted = book.markdown.slice(target.from, target.to);
    const ready = needsText ? cleanNew(nuevo).length > 0 && (target.kind === 'insercion' || cleanNew(nuevo) !== quoted) : target.kind !== 'comentario' || comment.trim().length > 0;
    return (
      <form className={banner ? 'grid grid-cols-1 gap-1.5 sm:grid-cols-2' : 'flex flex-col gap-1.5'} onSubmit={(e) => { e.preventDefault(); void send(); }} aria-label={kindLabel(labels, target.kind)}>
        <p className={banner ? 'm-0 font-semibold sm:col-span-2' : 'm-0 font-semibold'} style={{ overflowWrap: 'anywhere' }}>
          {kindLabel(labels, target.kind)}
          {banner && quoted && <> <del className="font-normal">{snippet(quoted, BANNER_SNIPPET)}</del></>}
        </p>
        {!banner && quoted && <p className="m-0 text-[11px]" style={{ overflowWrap: 'anywhere' }}><del>{snippet(quoted)}</del></p>}
        {needsText && (
          <div className="flex flex-col gap-1">
            <label htmlFor={`${ids}-new`} className="text-[11px] text-(--slate)">{labels.reviewNewText}</label>
            <textarea id={`${ids}-new`} dir="auto" rows={2} value={nuevo} onChange={(e) => setNuevo(e.target.value)} onKeyDown={sendOnEnter} onFocus={(e) => e.currentTarget.select()} className={FIELD} autoFocus />
          </div>
        )}
        <div className={banner && !needsText ? 'flex flex-col gap-1 sm:col-span-2' : 'flex flex-col gap-1'}>
          <label htmlFor={`${ids}-comment`} className="text-[11px] text-(--slate)">{target.kind === 'comentario' ? labels.reviewComment : labels.reviewCommentOptional}</label>
          <textarea id={`${ids}-comment`} dir="auto" rows={2} value={comment} onChange={(e) => setComment(e.target.value)} onKeyDown={sendOnEnter} className={FIELD} autoFocus={!needsText} />
        </div>
        {error && <p role="alert" className={banner ? 'm-0 text-[11px] sm:col-span-2' : 'm-0 text-[11px]'} style={{ color: 'var(--pt-warning, #d97706)' }}>{error}</p>}
        <div className={banner ? 'flex flex-wrap justify-end gap-1.5 sm:col-span-2' : 'flex flex-wrap justify-end gap-1.5'}>
          <Button type="button" size="xs" variant="outline" onClick={() => setTarget(null)}>{labels.wordCancel}</Button>
          <Button type="submit" size="xs" variant="primary" disabled={!ready || busy}>{labels.reviewSend}</Button>
        </div>
      </form>
    );
  }

  return (
    <div className={banner ? 'flex flex-wrap items-center gap-x-3 gap-y-1.5' : 'flex flex-col gap-1.5'}>
      <p className={banner ? 'm-0 min-w-0 flex-1 truncate text-xs' : 'm-0 text-[11px] text-(--slate)'} style={banner ? { color: hasText ? undefined : 'var(--slate)' } : { overflowWrap: 'anywhere' }}>
        {hasText ? labels.reviewSelection.replace('__text__', () => snippet(selected, banner ? BANNER_SNIPPET : SNIPPET)) : hint}
      </p>
      <div className="flex flex-wrap gap-1.5">
        <Button size="xs" variant="outline" disabled={!onText} onClick={() => start('sustitucion')}>{labels.reviewReplace}</Button>
        <Button size="xs" variant="outline" disabled={!onText} onClick={() => start('supresion')}>{labels.reviewDelete}</Button>
        <Button size="xs" variant="outline" onClick={() => start('insercion')}>{labels.reviewInsert}</Button>
        <Button size="xs" variant="outline" disabled={hasText && !onText} onClick={() => start('comentario')}>{labels.reviewComment}</Button>
      </div>
    </div>
  );
}

/** The name of a kind of suggestion. */
export function kindLabel(labels: ReturnType<typeof useSandboxLabels>, kind: SuggestionKind): string {
  switch (kind) {
    case 'sustitucion':
      return labels.reviewKindReplace;
    case 'insercion':
      return labels.reviewKindInsert;
    case 'supresion':
      return labels.reviewKindDelete;
    default:
      return labels.reviewKindComment;
  }
}
