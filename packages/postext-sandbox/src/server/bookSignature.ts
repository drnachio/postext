'use client';

// Whether the book on screen changed since the server's revision it is
// linked to: a fingerprint of what a save sends (the chapters' titles and
// texts, the design, the resources, the cover and where the book starts),
// taken when the book is opened from the server and when it is saved, and
// compared with the book as it is now. Save to server has nothing to send
// while they agree. A link made before this was kept has no fingerprint:
// the book then counts as changed, as before. The book on screen is
// watched once (useBookChangesWatch, in the Sandbox's shell): the boxes
// that show "Unsaved changes" read what it found, and closing the tab
// asks first while a book saved to a server has changes not saved there.

import { useEffect, useState, useSyncExternalStore } from 'react';
import { stripConfigDefaults, type PostextConfig } from 'postext';
import { sha256Hex, sortedJson } from '../chapterUpdate/chapterHash.js';
import { useSandboxSelector } from '../context/SandboxContext.js';
import { hasWindow } from '../env/window.js';
import { serverStore, useServerLink, type ServerLink } from './connection.js';
import { sinceRevision, warnsOnUnload, type SinceRevision } from './revisionNotice.js';

/** The book as the fingerprint reads it (the Sandbox's state). */
export interface SignedBook {
  chapters: readonly { id: string; title: string; markdown: string }[];
  activeChapterId: string;
  /** The chapter on screen as typed. */
  markdown: string;
  config: PostextConfig;
  resources: readonly object[];
  coverMarkdown?: string | undefined;
  bookStart?: unknown;
}

/** When a resource was made or last touched is not its content. */
const STAMPS = new Set(['createdAt', 'updatedAt']);

/** The fingerprint of what a save of `book` sends. */
export function bookSignature(book: SignedBook): Promise<string> {
  const content = {
    chapters: book.chapters.map((c) => [c.id, c.title, c.id === book.activeChapterId ? book.markdown : c.markdown]),
    // As it is kept: a value spelt out that is the default is no change.
    config: stripConfigDefaults(book.config),
    resources: book.resources.map((r) => Object.fromEntries(Object.entries(r).filter(([k]) => !STAMPS.has(k)))),
    cover: book.coverMarkdown ?? '',
    start: book.bookStart ?? null,
  };
  return sha256Hex(new TextEncoder().encode(sortedJson(content)));
}

/** How long the book rests before it is fingerprinted again. */
const SETTLE_MS = 250;

/**
 * Whether the book on screen (`localId`, linked by `link`) is as the
 * revision it is linked to has it. A link just opened from the server
 * (`signature: null`) takes the fingerprint of the book once it is on
 * screen: its chapters are the ones the link knows.
 */
function useSinceRevisionOf(localId: string | null, link: ServerLink | null): SinceRevision {
  const activeProjectId = useSandboxSelector((s) => s.activeProjectId);
  const chapters = useSandboxSelector((s) => s.chapters);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  const markdown = useSandboxSelector((s) => s.markdown);
  const config = useSandboxSelector((s) => s.config);
  const resources = useSandboxSelector((s) => s.resources);
  const coverMarkdown = useSandboxSelector((s) => s.coverMarkdown);
  const bookStart = useSandboxSelector((s) => s.bookStart);
  // A book on its way is not fingerprinted half opened.
  const settled = useSandboxSelector((s) => s.storeReady && !s.booting && !s.bookLoading);
  // The fingerprint with what it was taken of: a book changed since is
  // not known to agree until it is taken again.
  const [current, setCurrent] = useState<{ localId: string; signature: string; of: readonly unknown[] } | null>(null);
  const inputs = [chapters, markdown, config, resources, coverMarkdown, bookStart] as const;
  const wanted = link?.signature;
  const known = link ? Object.keys(link.files).sort().join('\n') : '';

  useEffect(() => {
    if (!localId || wanted === undefined || activeProjectId !== localId || !settled) return;
    let live = true;
    const timer = setTimeout(() => {
      void bookSignature({ chapters, activeChapterId, markdown, config, resources, coverMarkdown, bookStart }).then((signature) => {
        if (!live) return;
        setCurrent({ localId, signature, of: [chapters, markdown, config, resources, coverMarkdown, bookStart] });
        if (wanted === null && chapters.map((c) => c.id).sort().join('\n') === known) serverStore().updateLink(localId, { signature });
      }, () => undefined);
    }, SETTLE_MS);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [localId, wanted, known, activeProjectId, settled, chapters, activeChapterId, markdown, config, resources, coverMarkdown, bookStart]);

  if (!localId || !link) return 'pending';
  const mine = current?.localId === localId ? current : null;
  return sinceRevision(wanted, mine?.signature ?? null, !!mine && inputs.every((v, i) => mine.of[i] === v));
}

// What the watch found, for the boxes that show it.
let found: { localId: string | null; since: SinceRevision } = { localId: null, since: 'pending' };
const listeners = new Set<() => void>();
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

/** Watch the book on screen against the revision it is linked to; mounted
 *  once. Closing the tab asks first while it has changes not saved to
 *  the server. */
export function useBookChangesWatch(): void {
  const localId = useSandboxSelector((s) => s.activeProjectId);
  const link = useServerLink(localId);
  const since = useSinceRevisionOf(localId, link);
  useEffect(() => {
    if (found.localId === localId && found.since === since) return;
    found = { localId, since };
    for (const l of [...listeners]) l();
  }, [localId, since]);
  const warn = warnsOnUnload(link, since);
  useEffect(() => {
    if (!warn || !hasWindow()) return;
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      // Older browsers ask only when a value is set.
      e.returnValue = '';
    };
    window.addEventListener('beforeunload', onBeforeUnload);
    return () => window.removeEventListener('beforeunload', onBeforeUnload);
  }, [warn]);
}

/** Whether the book `localId` (the one on screen) differs from its
 *  revision, as the watch found. */
export function useSinceRevision(localId: string | null): SinceRevision {
  const now = useSyncExternalStore(subscribe, () => found, () => found);
  return localId && now.localId === localId ? now.since : 'pending';
}

/** Whether the book on screen (`localId`) is as its revision has it. */
export function useUnchangedSinceRevision(localId: string | null): boolean {
  return useSinceRevision(localId) === 'same';
}
