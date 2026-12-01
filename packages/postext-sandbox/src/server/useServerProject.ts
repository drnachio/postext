'use client';

// The project of a linked book as the server has it now: asked when the
// book is on screen, every minute while the page is seen and each time
// it is shown again (revisionNotice.ts `watchRevision`). With no session,
// or no network, it stays as it was last heard and nothing is said.

import { useEffect, useState } from 'react';
import { hasWindow } from '../env/window.js';
import type { ServerClient, ServerProject } from './client.js';
import type { ServerLink } from './connection.js';
import { watchRevision } from './revisionNotice.js';

/** The linked project as last heard from the server, or null. */
export function useServerProject(link: ServerLink | null, client: ServerClient | null): ServerProject | null {
  const [heard, setHeard] = useState<{ key: string; project: ServerProject } | null>(null);
  const projectId = link?.projectId ?? null;
  const key = client && projectId ? `${client.url}|${projectId}` : '';

  useEffect(() => {
    if (!client || !projectId || !hasWindow()) return;
    let latest: ServerProject | null = null;
    return watchRevision({
      fetchRevision: async () => {
        latest = (await client.projects()).find((p) => p.id === projectId) ?? null;
        return latest?.revision ?? null;
      },
      onRevision: () => {
        const project = latest;
        if (project) setHeard((prev) => (prev?.key === key && prev.project.revision === project.revision && prev.project.papel === project.papel ? prev : { key, project }));
      },
      visible: () => document.visibilityState !== 'hidden',
      onVisibility: (listener) => {
        document.addEventListener('visibilitychange', listener);
        return () => document.removeEventListener('visibilitychange', listener);
      },
      setInterval: (fn, ms) => window.setInterval(fn, ms),
      clearInterval: (h) => window.clearInterval(h as number),
    });
  }, [client, projectId, key]);

  return heard?.key === key ? heard.project : null;
}
