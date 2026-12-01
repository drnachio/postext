// What happened to a chapter since the book and the outside last agreed
// on it (its base fingerprint, `Chapter.baseHash`): nothing, changed only
// outside, only here, on both sides (a clash), or no telling (no base).
// What an update proposes for each row follows: the contract of the
// bundle's origin stamp (postext_servidor/ORIGEN.md). Pure, the
// fingerprinting aside.

import type { ChapterUpdateBook, UpdateTarget } from './chapterUpdate.js';
import { hashesById } from './chapterHash.js';

/** One chapter's state:
 *  - `same`: the incoming text is the book's.
 *  - `outside`: changed outside only (incoming ≠ base, current = base).
 *  - `here`: changed here only (incoming = base): nothing new comes.
 *  - `clash`: changed on both sides.
 *  - `nobase`: the book keeps no base for it; the texts differ.
 *  - `new`: no chapter of the book; it is added. */
export type ChapterChange = 'same' | 'outside' | 'here' | 'clash' | 'nobase' | 'new';

/** Fingerprints of one pairing: the incoming text, the book's text now,
 *  and the book's base (none when it keeps none). `steady`: the file's
 *  origin stamp says its source sent this same text last time, so nothing
 *  new comes from there (see `OriginNote.steady`). */
export interface ChangeHashes {
  incoming: string;
  current: string;
  base?: string;
  steady?: boolean;
}

export function classifyChange({ incoming, current, base, steady }: ChangeHashes): ChapterChange {
  if (incoming === current) return 'same';
  if (steady) return 'here';
  if (!base) return 'nobase';
  if (incoming === base) return 'here';
  return current === base ? 'outside' : 'clash';
}

/** Whether an update proposes to write a chapter in that state. */
export const proposesReplacing = (change: ChapterChange): boolean => change === 'outside' || change === 'nobase' || change === 'new';

/** Whether a row counts as changed in the summary. */
export const countsAsChanged = (change: ChapterChange): boolean => change !== 'same' && change !== 'here';

/** What the book is compared through: its chapters' current fingerprints
 *  and bases, by chapter id. */
export interface BookHashes {
  current: ReadonlyMap<string, string>;
  base: ReadonlyMap<string, string>;
}

/** The fingerprints of a book's chapters (the one on screen as its editor
 *  holds it) and the bases they keep. */
export async function bookHashesOf(book: Pick<ChapterUpdateBook, 'chapters' | 'activeChapterId' | 'markdown'>): Promise<BookHashes> {
  const current = await hashesById(book.chapters.map((c) => ({ id: c.id, markdown: c.id === book.activeChapterId ? book.markdown : c.markdown })));
  return {
    current: new Map(Object.entries(current)),
    base: new Map(book.chapters.flatMap((c) => (c.baseHash ? [[c.id, c.baseHash] as const] : []))),
  };
}

/** The state of an incoming chapter (fingerprint `incoming`) set to go to
 *  `target`; a skipped row is judged against `paired`, the chapter it was
 *  first paired with. Null for a row with nothing to compare. */
export function changeOf(target: UpdateTarget, paired: UpdateTarget, incoming: string, book: BookHashes, steady?: ReadonlySet<string>): ChapterChange | null {
  const t = target.kind === 'skip' ? paired : target;
  if (t.kind === 'append') return 'new';
  if (t.kind !== 'chapter') return null;
  const current = book.current.get(t.id);
  if (current === undefined) return null;
  return classifyChange({ incoming, current, base: book.base.get(t.id), steady: steady?.has(incoming) ?? false });
}

/** The targets proposed once the states are known: a chapter that is the
 *  same, changed only here, or clashes is left out (skipped); the rest go
 *  where they were paired. */
export function preselectTargets(paired: readonly UpdateTarget[], incoming: readonly string[], book: BookHashes, steady?: ReadonlySet<string>): UpdateTarget[] {
  return paired.map((t, i) => {
    const change = changeOf(t, t, incoming[i] ?? '', book, steady);
    return change && !proposesReplacing(change) ? { kind: 'skip' } : t;
  });
}

/** The summary line's counts: rows with something new, of all rows, and
 *  the clashes among them. */
export function changeCounts(changes: readonly (ChapterChange | null)[]): { changed: number; total: number; clashes: number } {
  let changed = 0;
  let clashes = 0;
  for (const c of changes) {
    if (c && countsAsChanged(c)) changed++;
    if (c === 'clash') clashes++;
  }
  return { changed, total: changes.length, clashes };
}
