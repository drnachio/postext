// The finished-review notices of a book, read for the screen: the last
// one of the account signed in for the revision open, the last of each
// person for the editor in charge, and whether suggestions came after.
// No React: the components (FinishReview, FinishedNotices) only show it.

import type { FinishedReview, Suggestion } from '../server/client.js';

const time = (iso: string): number => {
  const t = Date.parse(iso);
  return Number.isNaN(t) ? 0 : t;
};

/** The newest notice of `accountId` on `revision`, or null. The server
 *  lists them the newest first; they are sorted again all the same. */
export function myLastNotice(list: readonly FinishedReview[], accountId: string | null | undefined, revision: number): FinishedReview | null {
  if (!accountId) return null;
  return newestFirst(list).find((n) => n.por.id === accountId && n.revision === revision) ?? null;
}

/** The newest notice of each person on `revision`, the newest first. */
export function lastNoticeByPerson(list: readonly FinishedReview[], revision: number): FinishedReview[] {
  const seen = new Set<string>();
  const out: FinishedReview[] = [];
  for (const n of newestFirst(list)) {
    if (n.revision !== revision || seen.has(n.por.id)) continue;
    seen.add(n.por.id);
    out.push(n);
  }
  return out;
}

/** The open suggestions of `accountId`, as the server counts them on a
 *  notice. */
export function openSuggestionsOf(list: readonly Suggestion[], accountId: string | null | undefined): number {
  return accountId ? list.filter((s) => s.autor.id === accountId && s.estado === 'abierta').length : 0;
}

/** Whether `accountId` made a suggestion (not withdrawn) after `notice`. */
export function suggestedAfter(list: readonly Suggestion[], accountId: string | null | undefined, notice: FinishedReview | null): boolean {
  if (!accountId || !notice) return false;
  const at = time(notice.fecha);
  return list.some((s) => s.autor.id === accountId && s.estado !== 'retirada' && time(s.creada) > at);
}

/** A count of open suggestions in words: `one` for 1, `other` with
 *  __count__ otherwise. */
export function openCountText(one: string, other: string, count: number): string {
  return count === 1 ? one : other.replace('__count__', String(count));
}

function newestFirst(list: readonly FinishedReview[]): FinishedReview[] {
  return [...list].sort((a, b) => time(b.fecha) - time(a.fecha));
}
