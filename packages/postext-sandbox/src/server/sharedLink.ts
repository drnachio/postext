// A link to open a shared book, as the server's work table makes it:
// `<Sandbox>#shared=<project id>&server=<server address>`, and to the
// editor in charge, to review what one person suggested, with
// `&revisar=<account id>`; and, for the account of whoever used the table,
// `&cuenta=<account id>`. It carries no token: the book opens with this browser's own session with that server,
// or asks to connect first. Reading the fragment, checking it and choosing
// what to do live here; the hook (useSharedLink.ts) does it.

import { normalizeServerUrl, type ServerRole } from './client.js';

/** A project id as the server makes them. */
const PROJECT_ID = /^p_[0-9a-f]{16}$/;
/** An account id as the server makes them. */
const ACCOUNT_ID = /^c_[0-9a-f]{16}$/;

const KEYS = ['shared', 'server', 'revisar', 'cuenta'] as const;

export interface SharedLinkTarget {
  /** The server's address, normalized as the connection keeps it. */
  url: string;
  projectId: string;
  /** The account whose suggestions to review (`revisar`), when the link
   *  names a right one. */
  review?: string;
  /** The account the link is for (`cuenta`), when it names a right one:
   *  a session with another one does not open the book. */
  account?: string;
  /** Not a link: the ephemeral book the tab had open before a reload,
   *  opened again (ephemeralBook.ts). Without a session it says so as a
   *  linked book does (SignInNotice). */
  reopen?: boolean;
}

export type SharedLinkRequest =
  /** The fragment asks for nothing. */
  | { kind: 'none' }
  /** It asks, but the project or the server is not right: ignored. */
  | { kind: 'invalid'; hash: string }
  | { kind: 'open'; target: SharedLinkTarget; hash: string };

function partsOf(hash: string): string[] {
  const body = hash.startsWith('#') ? hash.slice(1) : hash;
  return body ? body.split('&') : [];
}

function keyOf(part: string): string {
  const eq = part.indexOf('=');
  return eq < 0 ? part : part.slice(0, eq);
}

function valueOf(parts: string[], key: string): string | null {
  const part = parts.find((p) => keyOf(p) === key);
  if (part === undefined) return null;
  try {
    return decodeURIComponent(part.slice(key.length + 1));
  } catch {
    return '';
  }
}

/** The fragment without the link's parts, the rest as it was (`''` when
 *  nothing is left). */
export function withoutSharedLink(hash: string): string {
  const rest = partsOf(hash).filter((p) => !(KEYS as readonly string[]).includes(keyOf(p)));
  return rest.length > 0 ? `#${rest.join('&')}` : '';
}

/** A server address a link may name: http or https, no user or password
 *  in it. Normalized, or null. */
export function sharedLinkServer(raw: string): string | null {
  let url: URL;
  try {
    url = new URL(raw.trim());
  } catch {
    return null;
  }
  if (url.username || url.password) return null;
  return normalizeServerUrl(raw);
}

/** What the fragment asks. */
export function parseSharedLink(hash: string): SharedLinkRequest {
  const parts = partsOf(hash);
  if (!parts.some((p) => (KEYS as readonly string[]).includes(keyOf(p)))) return { kind: 'none' };
  const rest = withoutSharedLink(hash);
  const projectId = valueOf(parts, 'shared');
  const server = valueOf(parts, 'server');
  const url = server === null ? null : sharedLinkServer(server);
  if (projectId === null || !PROJECT_ID.test(projectId) || url === null) return { kind: 'invalid', hash: rest };
  // An account that is not right is ignored: the book still opens.
  const account = (key: string) => {
    const id = valueOf(parts, key);
    return id !== null && ACCOUNT_ID.test(id) ? id : null;
  };
  const review = account('revisar');
  const forAccount = account('cuenta');
  const target: SharedLinkTarget = { url, projectId, ...(review ? { review } : {}), ...(forAccount ? { account: forAccount } : {}) };
  return { kind: 'open', target, hash: rest };
}

/** The author whose suggestions the book opens filtered by: the link's,
 *  to the editor in charge only (who reviews); to anyone else the book
 *  just opens. */
export function reviewAuthorOf(target: SharedLinkTarget, role: ServerRole): string | null {
  return target.review && role === 'jefe' ? target.review : null;
}

/** What to do for a link: open the book, ask to connect to its server,
 *  ask to leave the server this browser is connected to first, or, signed
 *  in there with another account than the link's, to change accounts. */
export type SharedLinkStep = 'open' | 'connect' | 'otherServer' | 'otherAccount';

export function sharedLinkStep(target: SharedLinkTarget, connection: { url: string; account?: { id: string } } | null): SharedLinkStep {
  if (!connection) return 'connect';
  if (connection.url !== target.url) return 'otherServer';
  return target.account && connection.account?.id !== target.account ? 'otherAccount' : 'open';
}

/** Who a session is, to say so: the name, and the email when known. */
export function accountText(account: { nombre: string; correo?: string }): string {
  const email = account.correo?.trim();
  return email ? `${account.nombre} (${email})` : account.nombre;
}
