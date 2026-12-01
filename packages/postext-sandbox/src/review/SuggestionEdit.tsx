'use client';

// One's own open suggestion, changed in place: its new text (a
// replacement or an insertion) and its comment, as the box that made it
// asks for them. The server keeps its anchor; only the author may change
// it, while it is open.

import { useId, useState } from 'react';
import { useSandboxLabels } from '../context/SandboxContext.js';
import type { Suggestion, SuggestionPatch } from '../server/client.js';
import { Button } from '../ui/index.js';
import { cleanNew, sendOnEnter } from './SuggestBox.js';

const FIELD = 'min-w-0 w-full rounded border border-(--pt-control-border) bg-transparent px-1.5 py-1 text-xs';

/** What changed between a suggestion and the fields as edited; null when
 *  they cannot be sent (a replacement or insertion without new text, a
 *  replacement that changes nothing, a comment without words). */
export function suggestionPatch(s: Pick<Suggestion, 'tipo' | 'nuevo' | 'comentario' | 'ancla'>, nuevo: string, comment: string): SuggestionPatch | null {
  const needsText = s.tipo === 'sustitucion' || s.tipo === 'insercion';
  const text = cleanNew(nuevo);
  const note = comment.trim();
  if (needsText && (!text || (s.tipo === 'sustitucion' && text === s.ancla.texto))) return null;
  if (s.tipo === 'comentario' && !note) return null;
  const patch: SuggestionPatch = {};
  if (needsText && text !== s.nuevo) patch.nuevo = text;
  if (note !== s.comentario) patch.comentario = note;
  return patch;
}

export function SuggestionEdit({ s, busy, onSave, onCancel }: {
  s: Suggestion;
  busy: boolean;
  onSave: (patch: SuggestionPatch) => void;
  onCancel: () => void;
}) {
  const labels = useSandboxLabels();
  const ids = useId();
  const [nuevo, setNuevo] = useState(s.nuevo);
  const [comment, setComment] = useState(s.comentario);
  const needsText = s.tipo === 'sustitucion' || s.tipo === 'insercion';
  const patch = suggestionPatch(s, nuevo, comment);
  const ready = !!patch && Object.keys(patch).length > 0;

  return (
    <form className="flex flex-col gap-1.5" aria-label={labels.reviewEdit} onSubmit={(e) => { e.preventDefault(); if (ready) onSave(patch); }}>
      {needsText && (
        <>
          <label htmlFor={`${ids}-new`} className="text-[11px] text-(--slate)">{labels.reviewNewText}</label>
          <textarea id={`${ids}-new`} dir="auto" rows={2} value={nuevo} onChange={(e) => setNuevo(e.target.value)} onKeyDown={sendOnEnter} className={FIELD} autoFocus />
        </>
      )}
      <label htmlFor={`${ids}-comment`} className="text-[11px] text-(--slate)">{s.tipo === 'comentario' ? labels.reviewComment : labels.reviewCommentOptional}</label>
      <textarea id={`${ids}-comment`} dir="auto" rows={2} value={comment} onChange={(e) => setComment(e.target.value)} onKeyDown={sendOnEnter} className={FIELD} autoFocus={!needsText} />
      <div className="flex flex-wrap justify-end gap-1.5">
        <Button type="button" size="xs" variant="outline" onClick={onCancel}>{labels.wordCancel}</Button>
        <Button type="submit" size="xs" variant="primary" disabled={!ready || busy}>{labels.reviewEditSave}</Button>
      </div>
    </form>
  );
}
