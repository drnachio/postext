// Who keeps a copy of a server's book. Whoever saves it (the editor in
// charge, the designer) opens it as a local book linked to the project, and
// works on that copy. Whoever only reads or proofreads it opens it as an
// ephemeral book (storage/ephemeral.ts): in this tab's memory, never among
// their books, always the server's revision. These are the decisions, pure:
// which kind of book a role opens, which open book serves again, what of a
// book's link survives a reload, which old copies go, and when a change of
// session closes the book.

import { isEphemeralId } from '../storage/ephemeral.js';
import type { ServerRole } from './client.js';
import type { ServerLink } from './connection.js';

/** Roles that open the server's book without keeping a copy. */
export const EPHEMERAL_ROLES: readonly ServerRole[] = ['correccion', 'lectura'];

export const opensEphemeral = (role: ServerRole): boolean => EPHEMERAL_ROLES.includes(role);

type LinkOf = (id: string) => ServerLink | null;

/** The open book linked to `projectId` of `url` at its `revision` (not an
 *  earlier one opened to look at), among `ids`, of the kind `role` opens:
 *  an ephemeral one for a proofreader or a reader, a stored one otherwise. */
export function linkedBookAmong(ids: readonly string[], linkOf: LinkOf, url: string, projectId: string, revision: number, role: ServerRole): string | null {
  const ephemeral = opensEphemeral(role);
  for (const id of ids) {
    if (isEphemeralId(id) !== ephemeral) continue;
    const l = linkOf(id);
    if (l && l.url === url && l.projectId === projectId && l.revision === revision && !l.readOnly) return id;
  }
  return null;
}

/** The stored copies of a project (`url`, `projectId`) a proofreader or a
 *  reader kept before their books were ephemeral: deleted once the project
 *  opens as an ephemeral book. A book with no link, or linked with a role
 *  that saves (editor in charge, design), is never one. */
export function copiesToForget(ids: readonly string[], linkOf: LinkOf, url: string, projectId: string): string[] {
  return ids.filter((id) => {
    if (isEphemeralId(id)) return false;
    const l = linkOf(id);
    return !!l && l.url === url && l.projectId === projectId && opensEphemeral(l.role);
  });
}

/** A book opened again after a reload: what its link had gathered at that
 *  same revision (suggestions applied, deliveries, anchors carried past
 *  accepted ones) is kept. Another revision starts clean. */
export function carriedOver(link: ServerLink, leftovers: Record<string, ServerLink>): ServerLink {
  const before = Object.values(leftovers).find((l) => l.url === link.url && l.projectId === link.projectId && l.revision === link.revision && !l.readOnly && !link.readOnly);
  if (!before) return link;
  return {
    ...link,
    ...(before.applied ? { applied: before.applied } : {}),
    ...(before.delivered ? { delivered: before.delivered } : {}),
    ...(before.moved ? { moved: before.moved } : {}),
  };
}

/** The ephemeral book to open again after a reload: the last one linked. */
export function leftoverToReopen(leftovers: Record<string, ServerLink>): ServerLink | null {
  const all = Object.values(leftovers);
  return all.length > 0 ? all[all.length - 1]! : null;
}

/** What tells one session from another: the server and the account. */
export function sessionKey(conn: { url: string; account: { id: string } } | null): string {
  return conn ? `${conn.url}|${conn.account.id}` : '';
}

/** Whether going from session `before` to `now` ends the ephemeral books:
 *  disconnecting, a session that expired, another account or server. The
 *  first session heard (`before` null) ends nothing. */
export function sessionEnded(before: string | null, now: string): boolean {
  return before !== null && before !== '' && before !== now;
}
