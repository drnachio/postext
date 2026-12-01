// What a linked book says about the server's revisions: whether the
// server went on past the revision the book was opened at, whether the
// book changed since that revision, which notice that makes, and when to
// ask the server again. No React: the hooks (useServerRevision.ts,
// bookSignature.ts) and the boxes that show the notices use it.

import { canSave, type ServerLink } from './connection.js';

/** The server's revision when it is past the one the book was opened at,
 *  or null (not known, or not newer). */
export function newerRevision(opened: number, current: number | null | undefined): number | null {
  return typeof current === 'number' && current > opened ? current : null;
}

/** Whether the book differs from its revision: `same` while it is as the
 *  revision has it, `changed` when it is not, `pending` while that is not
 *  known yet (just opened, or being fingerprinted). */
export type SinceRevision = 'same' | 'changed' | 'pending';

/**
 * What the fingerprints say. `wanted` is the link's (undefined for a link
 * made before fingerprints were kept, which counts as changed; null until
 * the book just opened is fingerprinted); `taken` the book's last one, and
 * `fresh` whether it was taken of the book as it is now. A book changed
 * since a fingerprint that disagreed still counts as changed while it is
 * taken again, so the notice does not blink as one types.
 */
export function sinceRevision(wanted: string | null | undefined, taken: string | null, fresh: boolean): SinceRevision {
  if (wanted === undefined) return 'changed';
  if (wanted === null || taken === null) return 'pending';
  if (taken !== wanted) return 'changed';
  return fresh ? 'same' : 'pending';
}

export type LinkNotice =
  | { kind: 'none' }
  /** To a proofreader or a reader: a newer book, to open instead. */
  | { kind: 'newVersion'; revision: number }
  /** To whoever saves, or an earlier revision: the server is past this
   *  book, and opening its version loses nothing here. */
  | { kind: 'serverAhead'; revision: number }
  /** To whoever saves, with changes not saved: saving would be refused
   *  (409) until the server's version is opened. */
  | { kind: 'serverAheadConflict'; revision: number };

/** The notice a linked book shows for the server's `current` revision. */
export function linkNotice(link: ServerLink | null, current: number | null | undefined, since: SinceRevision): LinkNotice {
  if (!link) return { kind: 'none' };
  const revision = newerRevision(link.revision, current);
  if (revision === null) return { kind: 'none' };
  if (!link.readOnly && !canSave(link)) return { kind: 'newVersion', revision };
  if (canSave(link) && since === 'changed') return { kind: 'serverAheadConflict', revision };
  return { kind: 'serverAhead', revision };
}

/** Whether "Unsaved changes" shows: a book this person saves, changed
 *  since its revision. */
export function showsUnsaved(link: ServerLink | null, since: SinceRevision): boolean {
  return canSave(link) && since === 'changed';
}

/** Whether closing the tab asks first: only for a linked book with
 *  changes not saved to the server. */
export const warnsOnUnload = showsUnsaved;

/** How often the server is asked while the page is seen. */
export const REVISION_POLL_MS = 60_000;

export interface RevisionWatchDeps {
  /** The server's current revision of the project; throws when it cannot
   *  say (no network, no session). */
  fetchRevision: () => Promise<number | null>;
  onRevision: (revision: number) => void;
  /** Whether the page is seen now. */
  visible: () => boolean;
  /** Calls `listener` when the page is shown or hidden; returns how to
   *  stop. */
  onVisibility: (listener: () => void) => () => void;
  setInterval: (fn: () => void, ms: number) => unknown;
  clearInterval: (handle: unknown) => void;
  intervalMs?: number;
}

/**
 * Ask the server for the project's revision now and every minute while
 * the page is seen, and again each time it is shown. A failed answer says
 * nothing and stops nothing; one at a time. Returns how to stop.
 */
export function watchRevision(deps: RevisionWatchDeps): () => void {
  let stopped = false;
  let asking = false;
  let timer: unknown = null;
  const ask = () => {
    if (stopped || asking || !deps.visible()) return;
    asking = true;
    deps.fetchRevision().then(
      (revision) => {
        asking = false;
        if (!stopped && typeof revision === 'number') deps.onRevision(revision);
      },
      () => {
        asking = false;
      },
    );
  };
  const arm = () => {
    if (timer !== null) deps.clearInterval(timer);
    timer = deps.visible() ? deps.setInterval(ask, deps.intervalMs ?? REVISION_POLL_MS) : null;
  };
  const off = deps.onVisibility(() => {
    arm();
    ask();
  });
  arm();
  ask();
  return () => {
    stopped = true;
    off();
    if (timer !== null) deps.clearInterval(timer);
  };
}
