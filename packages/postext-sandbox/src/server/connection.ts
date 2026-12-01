// The connection to a shared-projects server and the books it opened,
// remembered in this browser: the server's address and the session token
// (never the password), and for each local book opened from the server
// the project, revision and role it is linked to and which chapter is
// which file of the bundle. Nothing here is the book's: a book that was
// never opened from a server has no link and nothing changes for it.
// The link of an ephemeral book (one read or proofread, never kept: see
// storage/ephemeral.ts) lives in this tab's sessionStorage instead: a
// reload opens its book again from the server (useSharedLink.ts), and
// closing the tab forgets it.

import { useSyncExternalStore } from 'react';
import type { ServerAccount, ServerRole, SuggestionAnchor } from './client.js';
import type { ChapterFiles } from './chapterFiles.js';
import { isEphemeralId } from '../storage/ephemeral.js';

export interface ServerConnection {
  url: string;
  token: string;
  account: ServerAccount;
  /** When the token stops working (ISO date), as the server said. */
  expires?: string;
}

/** A local book opened from the server. */
export interface ServerLink {
  url: string;
  projectId: string;
  projectName: string;
  /** The revision the book on screen started from: the base of a save,
   *  the revision suggestions are made on. */
  revision: number;
  role: ServerRole;
  /** The edition opened (the bundle's chapters in that language). */
  locale: string;
  files: ChapterFiles;
  /** An earlier revision, opened to look at: never saved over the
   *  current one. */
  readOnly?: boolean;
  /** Suggestions accepted and applied here since the last save: the note
   *  of the next one names them. */
  applied?: string[];
  /** Deliveries of the inbox applied here since the last save: the note
   *  of the next one names them, and the server hears its revision. */
  delivered?: string[];
  /** Open suggestions' anchors carried past those accepted here, by id:
   *  one next to an accepted one is found though its context changed. */
  moved?: Record<string, SuggestionAnchor>;
  /** The fingerprint of the book as the linked revision has it (see
   *  bookSignature.ts); null until the book just opened is on screen. */
  signature?: string | null;
}

export interface KeyValueStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

const CONNECTION_KEY = 'postext-sandbox-server';
const LINKS_KEY = 'postext-sandbox-server-links';
const LAST_URL_KEY = 'postext-sandbox-server-url';
/** In sessionStorage: the links of the ephemeral books of this tab. */
const EPHEMERAL_LINKS_KEY = 'postext-sandbox-server-ephemeral-links';

/** Roles that save the book. */
export const SAVING_ROLES: readonly ServerRole[] = ['diseno', 'jefe'];
/** Roles that make suggestions. */
export const SUGGESTING_ROLES: readonly ServerRole[] = ['correccion', 'jefe'];

export const canSave = (link: ServerLink | null | undefined): boolean => !!link && !link.readOnly && SAVING_ROLES.includes(link.role);
export const canSuggest = (link: ServerLink | null | undefined): boolean => !!link && !link.readOnly && SUGGESTING_ROLES.includes(link.role);
export const canDecide = (link: ServerLink | null | undefined): boolean => !!link && !link.readOnly && link.role === 'jefe';
/** Whether the text of a linked book is kept as the server has it: a
 *  proofreader or a reader does not change it, nor anyone an earlier
 *  revision. */
export const textLocked = (link: ServerLink | null | undefined): boolean => !!link && (link.readOnly === true || !SAVING_ROLES.includes(link.role));

export interface ServerStore {
  connection(): ServerConnection | null;
  setConnection(next: ServerConnection | null): void;
  /** The address last connected to, kept after disconnecting. */
  lastUrl(): string;
  link(localId: string | null | undefined): ServerLink | null;
  setLink(localId: string, next: ServerLink | null): void;
  updateLink(localId: string, patch: Partial<ServerLink>): void;
  /** The links of ephemeral books the tab had before it was reloaded
   *  (their books are gone with the page), by the id they had. */
  leftovers(): Record<string, ServerLink>;
  /** Forget every ephemeral book's link, and the leftovers. */
  clearEphemeral(): void;
  subscribe(listener: () => void): () => void;
  /** Bumped on every change, for `useSyncExternalStore`. */
  version(): number;
}

function readJson<T>(storage: KeyValueStorage | null, key: string): T | null {
  try {
    const raw = storage?.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

function writeJson(storage: KeyValueStorage | null, key: string, value: unknown): void {
  try {
    if (value === null) storage?.removeItem(key);
    else storage?.setItem(key, JSON.stringify(value));
  } catch {
    // Blocked storage: kept for this visit only.
  }
}

const without = (all: Record<string, ServerLink>, id: string): Record<string, ServerLink> =>
  Object.fromEntries(Object.entries(all).filter(([k]) => k !== id));

/** A store over `storage` (the browser's localStorage by default), with
 *  ephemeral books' links over `session` (sessionStorage). */
export function createServerStore(storage: KeyValueStorage | null, session: KeyValueStorage | null = null): ServerStore {
  let connection = readJson<ServerConnection>(storage, CONNECTION_KEY);
  let links = readJson<Record<string, ServerLink>>(storage, LINKS_KEY) ?? {};
  // The books of the page before a reload are gone: their links wait, as
  // leftovers, until a book of this page is linked or they are cleared.
  let leftovers = readJson<Record<string, ServerLink>>(session, EPHEMERAL_LINKS_KEY) ?? {};
  let ephemeral: Record<string, ServerLink> = {};
  let version = 0;
  const listeners = new Set<() => void>();
  const emit = () => {
    version++;
    for (const l of [...listeners]) l();
  };
  const setLink = (id: string, next: ServerLink | null) => {
    if (isEphemeralId(id)) {
      ephemeral = next ? { ...without(ephemeral, id), [id]: next } : without(ephemeral, id);
      if (next) leftovers = {};
      const kept = Object.keys(ephemeral).length > 0 ? ephemeral : Object.keys(leftovers).length > 0 ? leftovers : null;
      writeJson(session, EPHEMERAL_LINKS_KEY, kept);
    } else {
      links = next ? { ...without(links, id), [id]: next } : without(links, id);
      writeJson(storage, LINKS_KEY, Object.keys(links).length > 0 ? links : null);
    }
    emit();
  };
  return {
    connection: () => connection,
    setConnection(next) {
      connection = next;
      writeJson(storage, CONNECTION_KEY, next);
      if (next) writeJson(storage, LAST_URL_KEY, next.url);
      emit();
    },
    lastUrl: () => connection?.url ?? readJson<string>(storage, LAST_URL_KEY) ?? '',
    link: (id) => (!id ? null : (isEphemeralId(id) ? ephemeral[id] : links[id]) ?? null),
    setLink,
    updateLink(id, patch) {
      const cur = isEphemeralId(id) ? ephemeral[id] : links[id];
      if (cur) setLink(id, { ...cur, ...patch });
    },
    leftovers: () => leftovers,
    clearEphemeral() {
      ephemeral = {};
      leftovers = {};
      writeJson(session, EPHEMERAL_LINKS_KEY, null);
      emit();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    version: () => version,
  };
}

function browserStorage(kind: 'localStorage' | 'sessionStorage'): KeyValueStorage | null {
  try {
    return globalThis[kind] ?? null;
  } catch {
    return null;
  }
}

let shared: ServerStore | null = null;
/** The Sandbox's store, made on first use. */
export function serverStore(): ServerStore {
  shared ??= createServerStore(browserStorage('localStorage'), browserStorage('sessionStorage'));
  return shared;
}

function useServerVersion(): number {
  const store = serverStore();
  return useSyncExternalStore(store.subscribe, store.version, () => 0);
}

export function useServerConnection(): ServerConnection | null {
  useServerVersion();
  return serverStore().connection();
}

export function useServerLink(localId: string | null | undefined): ServerLink | null {
  useServerVersion();
  return serverStore().link(localId);
}
