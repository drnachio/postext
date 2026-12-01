'use client';

// The life of ephemeral books (a proofreader's, a reader's: see
// ephemeralBook.ts). Leaving one for another book forgets it: its memory
// (storage/ephemeral.ts), its link and its place in the state. Ending the
// session (disconnecting, a session that expired, another account) closes
// the one on screen, back to the last book kept in this browser, and
// forgets every one, the links a reload would open again included.

import { useEffect, useRef } from 'react';
import { useSandboxDispatch, useSandboxSelector, useSandboxStore } from '../context/SandboxContext.js';
import { forgetEphemeral, isEphemeralId } from '../storage/ephemeral.js';
import { loadPresetId, loadProjectId } from '../storage/persistence.js';
import { serverStore, useServerConnection } from './connection.js';
import { sessionEnded, sessionKey } from './ephemeralBook.js';

export function useEphemeralBook(): void {
  const store = useSandboxStore();
  const dispatch = useSandboxDispatch();
  const activeId = useSandboxSelector((s) => s.activeProjectId);
  const key = sessionKey(useServerConnection());
  const shown = useRef<string | null>(null);
  const session = useRef<string | null>(null);

  useEffect(() => {
    const before = shown.current;
    shown.current = activeId;
    if (!before || !isEphemeralId(before) || before === activeId) return;
    forgetEphemeral(before);
    serverStore().setLink(before, null);
    dispatch({ type: 'REMOVE_PROJECT_SUMMARY', payload: before });
  }, [activeId, dispatch]);

  useEffect(() => {
    const before = session.current;
    session.current = key;
    if (!sessionEnded(before, key)) return;
    void (async () => {
      const s = store.getSnapshot();
      const id = s.activeProjectId;
      if (id && isEphemeralId(id)) {
        // Back to the book the browser keeps as the last one open: the
        // ephemeral one never took its place there.
        const { activate, remove } = store.projectActions;
        const kept = loadProjectId();
        const preset = loadPresetId();
        try {
          if (kept && !isEphemeralId(kept) && s.projects.some((p) => p.id === kept)) await activate(kept);
          else if (!preset || !(await store.loadPreset(preset))) await remove(id);
        } catch {
          await remove(id).catch(() => undefined);
        }
      }
      forgetEphemeral();
      serverStore().clearEphemeral();
      for (const p of store.getSnapshot().projects) {
        if (isEphemeralId(p.id)) dispatch({ type: 'REMOVE_PROJECT_SUMMARY', payload: p.id });
      }
    })();
  }, [key, store, dispatch]);
}
