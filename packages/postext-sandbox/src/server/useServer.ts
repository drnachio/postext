'use client';

// The Server section's hooks: the client of the connected server, and the
// words for what went wrong.

import { useMemo } from 'react';
import type { SandboxLabels } from '../types/index.js';
import { createServerClient, ServerError, type ServerClient, type ServerRole } from './client.js';
import { serverStore, useServerConnection, type ServerLink } from './connection.js';

/** A client with the session `token`: a 401 to any of its calls ends
 *  that session in this browser (the books opened stay as they are), so
 *  whatever was linked to the server asks to sign in again. */
export function sessionClient(url: string, token: string): ServerClient {
  return createServerClient({
    url,
    token,
    onSessionEnd: () => {
      const store = serverStore();
      if (store.connection()?.token === token) store.setConnection(null);
    },
  });
}

/** The client of the server this browser is connected to, or null. */
export function useServerClient(): ServerClient | null {
  const conn = useServerConnection();
  const url = conn?.url;
  const token = conn?.token;
  return useMemo(() => (url && token ? sessionClient(url, token) : null), [url, token]);
}

/** The client for a linked book: the connection's, when it is to the
 *  server the book came from. */
export function useLinkClient(link: ServerLink | null): ServerClient | null {
  const client = useServerClient();
  return client && link && client.url === link.url ? client : null;
}

/** What went wrong, in the reader's words. A session that ended is
 *  forgotten, so the section asks to connect again. */
export function serverErrorText(labels: SandboxLabels, err: unknown, url = ''): string {
  if (err instanceof ServerError) {
    if (err.key === 'red') return labels.serverErrorNetwork.replace('__server__', () => url);
    if (err.status === 401 && err.key === 'credenciales') return labels.serverErrorCredentials;
    if (err.status === 401) {
      serverStore().setConnection(null);
      return labels.serverErrorSession;
    }
    if (err.status === 403) return labels.serverErrorForbidden;
    return labels.serverErrorOther.replace('__message__', () => err.message);
  }
  return labels.serverErrorOther.replace('__message__', () => (err instanceof Error ? err.message : String(err)));
}

/** A role's name. */
export function roleName(labels: SandboxLabels, role: ServerRole): string {
  switch (role) {
    case 'diseno':
      return labels.serverRoleDesign;
    case 'jefe':
      return labels.serverRoleEditor;
    case 'correccion':
      return labels.serverRoleProofreading;
    default:
      return labels.serverRoleReading;
  }
}

/** A date of the server (ISO), as the reader writes dates. */
export function serverDate(iso: string | null | undefined, locale: string): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  try {
    return d.toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' });
  } catch {
    return d.toISOString();
  }
}

/** A date of the server (ISO), short: the day, the month and the time, as
 *  the reader writes them ("26 nov, 10:40"). */
export function serverShortDate(iso: string | null | undefined, locale: string): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  try {
    return d.toLocaleString(locale, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
  } catch {
    return d.toISOString();
  }
}
