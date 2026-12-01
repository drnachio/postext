'use client';

// Opening the book a work-table link names (`#shared=<pid>&server=<url>`,
// see sharedLink.ts). With a session on that server the book opens at its
// last revision with the account's role, as Open does in Shared projects;
// without one the Books panel asks to connect, the address written, and
// the book opens once connected. A link for one account (`cuenta`) does
// not open with a session of another: the panel says so and offers to
// change accounts, the link waiting. A link to review one person's suggestions
// (`revisar`) opens it, to the editor in charge, in review mode with the
// list showing that person's open ones. The link leaves the fragment as
// soon as it is read, so reloading does not ask again. A reload with an
// ephemeral book open (a proofreader's, a reader's: ephemeralBook.ts)
// waits the same way for its book, opened again at the last revision.

import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { useSandboxDispatch, useSandboxLabels, useSandboxProjects, useSandboxSelector } from '../context/SandboxContext.js';
import { hasWindow } from '../env/window.js';
import { announce } from '../ui/index.js';
import { serverStore, useServerConnection } from './connection.js';
import { openCurrentBook } from './serverActions.js';
import { leftoverToReopen } from './ephemeralBook.js';
import { parseSharedLink, reviewAuthorOf, sharedLinkStep, withoutSharedLink, type SharedLinkRequest, type SharedLinkTarget } from './sharedLink.js';
import { serverErrorText, sessionClient } from './useServer.js';
import { requestReviewAuthor, setReviewMode } from '../review/reviewStore.js';

// The link waiting for a connection to its server: this visit only.
let pending: SharedLinkTarget | null = null;
const listeners = new Set<() => void>();
function setPending(next: SharedLinkTarget | null): void {
  pending = next;
  for (const l of [...listeners]) l();
}
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

/** The link waiting for a connection, for the Books panel. */
export function usePendingSharedLink(): SharedLinkTarget | null {
  return useSyncExternalStore(subscribe, () => pending, () => null);
}

function readRequest(): SharedLinkRequest {
  return !hasWindow() ? { kind: 'none' } : parseSharedLink(window.location.hash);
}

function clearFragment(): void {
  const next = withoutSharedLink(window.location.hash);
  try {
    // An empty fragment still needs a target: `''` would keep the old hash.
    window.history.replaceState(window.history.state, '', next || window.location.pathname + window.location.search);
  } catch {
    // Some embedding contexts forbid history writes.
  }
}

export function useSharedLink(): void {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const storeReady = useSandboxSelector((s) => s.storeReady);
  const { projects, activate, importBundleBytes, rename, remove } = useSandboxProjects();
  const conn = useServerConnection();
  const target = usePendingSharedLink();
  // Read as the page opens, before the fragment is written over.
  const [request] = useState(readRequest);
  const latest = useRef({ projects, activate, importBundleBytes, rename, remove, labels });
  latest.current = { projects, activate, importBundleBytes, rename, remove, labels };
  const shownFor = useRef<string | null>(null);
  const started = useRef<SharedLinkTarget | null>(null);

  useEffect(() => {
    if (request.kind === 'none') {
      const left = leftoverToReopen(serverStore().leftovers());
      if (left) setPending({ url: left.url, projectId: left.projectId, reopen: true });
      return;
    }
    clearFragment();
    if (request.kind === 'open') {
      setPending(request.target);
    } else {
      dispatch({ type: 'SET_PANEL', payload: 'projects' });
      dispatch({ type: 'SET_PROJECT_NOTICE', payload: latest.current.labels.serverLinkInvalid });
      announce(latest.current.labels.serverLinkInvalid);
    }
  }, [request, dispatch]);

  useEffect(() => {
    if (!target || !storeReady) return;
    const step = sharedLinkStep(target, conn);
    if (step !== 'open' || !conn) {
      // Ask in the Books panel, once for each step.
      const key = `${step}:${conn?.url ?? ''}:${conn?.account.id ?? ''}`;
      if (shownFor.current !== key) {
        shownFor.current = key;
        dispatch({ type: 'SET_PANEL', payload: 'projects' });
      }
      return;
    }
    if (started.current === target) return;
    started.current = target;
    setPending(null);
    const { labels: l, projects: local, ...deps } = latest.current;
    const client = sessionClient(conn.url, conn.token);
    const notice = (text: string) => {
      dispatch({ type: 'SET_PANEL', payload: 'projects' });
      dispatch({ type: 'SET_PROJECT_NOTICE', payload: text });
      announce(text);
    };
    void (async () => {
      try {
        const project = (await client.projects()).find((p) => p.id === target.projectId);
        if (!project) return notice(l.serverLinkNotShared);
        if (project.revision === 0) return notice(l.serverLinkNoBook.replace('__project__', () => project.nombre));
        const { localId, revision } = await openCurrentBook(client, project, local.map((p) => p.id), deps);
        announce(l.serverOpened.replace('__project__', () => project.nombre).replace('__n__', String(revision)));
        const author = reviewAuthorOf(target, project.papel);
        if (author) {
          requestReviewAuthor(localId, author);
          setReviewMode(localId, true);
        }
        // A proofreader, or the editor in charge reviewing, goes to the
        // text and its suggestions.
        if (project.papel === 'correccion' || author) dispatch({ type: 'SET_PANEL', payload: 'markdown' });
      } catch (err) {
        const text = serverErrorText(l, err, client.url);
        // A session that ended asks to connect again, the link still waiting.
        if (!serverStore().connection()) {
          shownFor.current = null;
          started.current = null;
          setPending({ ...target });
        }
        notice(text);
      }
    })();
  }, [target, conn, storeReady, dispatch]);
}
