'use client';

// One suggestion in the review's list: its kind and chapter, the old text
// struck through and the new one, its comment, author and date, and its
// decision once taken. The summary is a button that goes to its place;
// the editor in charge has Accept and Reject on an open one, and its
// author Edit and Withdraw.

import { useState } from 'react';
import { useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import type { Suggestion, SuggestionPatch } from '../server/client.js';
import { serverDate } from '../server/useServer.js';
import { Button, ConfirmPopover, RowTag } from '../ui/index.js';
import { cn } from '../ui/cn.js';
import { kindLabel, snippet } from './SuggestBox.js';
import { SuggestionEdit } from './SuggestionEdit.js';

export function SuggestionItem({ s, chapterTitle, selected, lost, decides, own, busy, onGo, onAccept, onReject, onEdit }: {
  s: Suggestion;
  chapterTitle: string;
  selected: boolean;
  /** Its text is not found in the chapter any more. */
  lost: boolean;
  decides: boolean;
  /** Made by the account signed in, which may change or withdraw it. */
  own: boolean;
  busy: boolean;
  onGo: () => void;
  onAccept: () => void;
  onReject: () => void;
  /** Resolves once the server has it (the form then closes). */
  onEdit: (patch: SuggestionPatch) => Promise<boolean>;
}) {
  const labels = useSandboxLabels();
  const [editing, setEditing] = useState(false);
  const open = s.estado === 'abierta';
  const locale = useSandboxSelector((st) => st.locale);
  const state = stateLabel(labels, s.estado);
  return (
    <li
      className={cn('flex flex-col gap-1 border-t border-(--rule) py-1.5', selected && 'bg-(--surface)')}
      data-suggestion={s.id}
      aria-current={selected || undefined}
    >
      <button
        type="button"
        onClick={onGo}
        className="flex cursor-pointer flex-col gap-0.5 rounded border-0 bg-transparent p-0 text-start text-xs text-(--foreground) focus-visible:outline-2 focus-visible:outline-offset-1 outline-(--brand-hover)"
      >
        <span className="flex flex-wrap items-center gap-1.5">
          <RowTag accent={s.estado === 'abierta'}>{kindLabel(labels, s.tipo)}</RowTag>
          {s.estado !== 'abierta' && <RowTag>{state}</RowTag>}
          <span className="min-w-0 flex-1 truncate text-[11px] text-(--slate)">{chapterTitle}</span>
        </span>
        {(s.ancla.texto || s.nuevo) && (
          <span className="text-[12px]" style={{ overflowWrap: 'anywhere' }}>
            {s.ancla.texto && s.tipo !== 'comentario' && <del className="text-(--slate)">{snippet(s.ancla.texto)}</del>}
            {s.ancla.texto && s.tipo !== 'comentario' && s.nuevo && ' '}
            {s.nuevo && <ins className="no-underline" style={{ color: 'var(--brand)' }}>{snippet(s.nuevo)}</ins>}
            {s.tipo === 'comentario' && s.ancla.texto && <q>{snippet(s.ancla.texto)}</q>}
          </span>
        )}
        {s.comentario && <span className="text-[11px] italic" style={{ overflowWrap: 'anywhere' }}>{s.comentario}</span>}
        <span className="text-[10px] text-(--slate)">
          {labels.reviewBy.replace('__name__', () => s.autor.nombre).replace('__date__', () => serverDate(s.creada, locale))}
          {s.decision ? ` · ${labels.reviewDecidedBy.replace('__state__', () => state).replace('__name__', () => s.decision!.por.nombre)}` : ''}
        </span>
        {lost && <span className="text-[11px]" style={{ color: 'var(--pt-warning, #d97706)' }}>{labels.reviewUnanchored}</span>}
      </button>
      {editing && open && own
        ? <SuggestionEdit s={s} busy={busy} onCancel={() => setEditing(false)} onSave={(patch) => void onEdit(patch).then((ok) => { if (ok) setEditing(false); })} />
        : open && (decides || own) && (
          <span className="flex flex-wrap gap-1.5">
            {decides && <Button size="xs" variant="primary" disabled={busy} onClick={onAccept}>{lost ? labels.reviewAcceptManual : labels.reviewAccept}</Button>}
            {decides && <Button size="xs" variant="outline" disabled={busy} onClick={onReject}>{labels.reviewReject}</Button>}
            {own && <Button size="xs" variant="outline" disabled={busy} onClick={() => setEditing(true)}>{labels.reviewEdit}</Button>}
            {own && (
              <ConfirmPopover message={labels.reviewWithdrawConfirm} confirmLabel={labels.reviewWithdraw} onConfirm={() => void onEdit({ estado: 'retirada' })}>
                {({ open: confirm }) => <Button size="xs" variant="outline" disabled={busy} onClick={confirm}>{labels.reviewWithdraw}</Button>}
              </ConfirmPopover>
            )}
          </span>
        )}
    </li>
  );
}

function stateLabel(labels: ReturnType<typeof useSandboxLabels>, state: Suggestion['estado']): string {
  switch (state) {
    case 'abierta':
      return labels.reviewStateOpen;
    case 'aceptada':
      return labels.reviewStateAccepted;
    case 'rechazada':
      return labels.reviewStateRejected;
    default:
      return labels.reviewStateWithdrawn;
  }
}
