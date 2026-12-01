// A linked book with no good session with its server: no token, or the
// server refused it (it expired, or was closed, as after a new password).
// The book stays as it is here, but nothing of the server's is heard
// (suggestions, notices, revisions), so it says so and offers Sign in,
// which opens Books › Shared projects with the server's address written.
// The decision is pure; the request to sign in is a tiny store the Books
// panel (and the proofreader's column) listens to.

import { useSyncExternalStore } from 'react';

/** Whether a linked book has to ask to sign in: it came from a server and
 *  this browser has no session with that one. */
export function needsSignIn(link: { url: string } | null | undefined, connection: { url: string; token?: string } | null): boolean {
  if (!link) return false;
  return !connection || !connection.token || connection.url !== link.url;
}

/** Asked to sign in to a server: its address, and a count so that asking
 *  again unfolds the panel again. */
export interface SignInRequest {
  url: string;
  n: number;
}

let request: SignInRequest | null = null;
const listeners = new Set<() => void>();
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

/** Ask to sign in to `url`. */
export function requestSignIn(url: string): void {
  request = { url, n: (request?.n ?? 0) + 1 };
  for (const l of [...listeners]) l();
}

/** The last request to sign in, or null. */
export function useSignInRequest(): SignInRequest | null {
  return useSyncExternalStore(subscribe, () => request, () => null);
}
