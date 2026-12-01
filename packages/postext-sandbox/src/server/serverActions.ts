// What the Server section does with the book: open a project's book from
// the server as a local book linked to it, and save the book on screen
// back as a new revision. The bundle travels as the Sandbox's own import
// and export make it; the link (connection.ts) remembers the project, the
// revision it started from, the role, and which chapter is which file.
// A proofreader or a reader opens it as an ephemeral book instead, kept
// in this tab's memory only (ephemeralBook.ts).

import { openBundleZip } from '../presets/zip.js';
import { getProject } from '../storage/projects.js';
import { chapterFilesOf, chapterFilesOfBundle } from './chapterFiles.js';
import type { ServerClient, ServerProject, ServerRevision } from './client.js';
import { serverStore, type ServerLink } from './connection.js';
import { carriedOver, copiesToForget, linkedBookAmong, opensEphemeral } from './ephemeralBook.js';

export interface OpenFromServerDeps {
  importBundleBytes: (bytes: Uint8Array, fileName: string, opts?: { ephemeral?: boolean }) => Promise<string>;
  rename: (id: string, name: string) => Promise<void>;
}

/**
 * Download `project`'s book (its current revision, or `revision` opened
 * read only) and open it as a new local book linked to the project, or
 * as an ephemeral one for a proofreader or a reader (a reload's leftover
 * link at that revision lends it what it had gathered). Resolves to the
 * book's id and the revision opened.
 */
export async function openFromServer(
  client: ServerClient,
  project: Pick<ServerProject, 'id' | 'nombre' | 'papel'>,
  deps: OpenFromServerDeps,
  opts: { revision?: number; readOnly?: boolean; name?: string } = {},
): Promise<{ localId: string; revision: number }> {
  const { bytes, revision } = await client.book(project.id, opts.revision);
  const ephemeral = opensEphemeral(project.papel);
  const localId = await deps.importBundleBytes(bytes, `${project.nombre}.postext`, ephemeral ? { ephemeral } : undefined);
  const record = await getProject(localId);
  const locale = record?.locale ?? '';
  const chapterIds = record?.chapters.map((c) => c.id) ?? [];
  const files = chapterFilesOf(openBundleZip(bytes).manifest, locale, chapterIds) ?? {};
  const link: ServerLink = {
    url: client.url,
    projectId: project.id,
    projectName: project.nombre,
    revision,
    role: project.papel,
    locale,
    files,
    signature: null,
    ...(opts.readOnly ? { readOnly: true } : {}),
  };
  serverStore().setLink(localId, ephemeral ? carriedOver(link, serverStore().leftovers()) : link);
  if (opts.name && !ephemeral) await deps.rename(localId, opts.name);
  return { localId, revision };
}

export interface SaveToServerDeps {
  packProject: () => Promise<{ bytes: Uint8Array; warnings: string[] }>;
  /** The chapter ids of the book on screen, in order. */
  chapterIds: () => string[];
  /** The fingerprint of the book as it is saved (bookSignature.ts). */
  signature?: () => Promise<string>;
}

/**
 * Save the book on screen (local book `localId`, linked by `link`) as the
 * project's next revision, over the revision it started from. A ServerError
 * 409 means someone saved meanwhile: nothing is saved and the link is left
 * as it was. On success the link moves to the new revision, takes the
 * book's fingerprint as saved and forgets the suggestions it applied (the
 * note named them).
 */
export async function saveToServer(
  client: ServerClient,
  localId: string,
  link: ServerLink,
  deps: SaveToServerDeps,
  note?: string,
): Promise<{ entry: ServerRevision; warnings: string[] }> {
  const signature = await deps.signature?.().catch(() => undefined);
  const packed = await deps.packProject();
  const entry = await client.saveBook(link.projectId, packed.bytes, link.revision, note);
  const files = chapterFilesOfBundle(packed.bytes, link.locale, deps.chapterIds()) ?? link.files;
  serverStore().updateLink(localId, { revision: entry.revision, files, applied: [], ...(signature ? { signature } : {}) });
  return { entry, warnings: packed.warnings };
}

/** The book already linked to `projectId` at its `revision` (not an
 *  earlier one opened to look at), among `localIds`, of the kind `role`
 *  opens (ephemeralBook.ts). */
export function linkedBookOf(localIds: readonly string[], url: string, projectId: string, revision: number, role: ServerProject['papel']): string | null {
  const store = serverStore();
  return linkedBookAmong(localIds, (id) => store.link(id), url, projectId, revision, role);
}

export interface OpenCurrentDeps extends OpenFromServerDeps {
  activate: (id: string) => Promise<void>;
  /** Delete a stored book that is not on screen. */
  remove?: (id: string, opts: { offScreen: true }) => Promise<void>;
}

/** Open `project`'s book at its current revision: the book already
 *  linked to it there (among `localIds`), with the account's role now, or
 *  a new one downloaded. Opened as an ephemeral book, the copies a
 *  proofreader or a reader kept of it before go (`copiesToForget`).
 *  Resolves to the book and the revision opened. */
export async function openCurrentBook(
  client: ServerClient,
  project: Pick<ServerProject, 'id' | 'nombre' | 'papel' | 'revision'>,
  localIds: readonly string[],
  deps: OpenCurrentDeps,
): Promise<{ localId: string; revision: number }> {
  const already = linkedBookOf(localIds, client.url, project.id, project.revision, project.papel);
  if (!already) {
    const opened = await openFromServer(client, project, deps);
    if (opensEphemeral(project.papel) && deps.remove) {
      const store = serverStore();
      for (const id of copiesToForget(localIds, (x) => store.link(x), client.url, project.id)) {
        await deps.remove(id, { offScreen: true }).catch(() => undefined);
        store.setLink(id, null);
      }
    }
    return opened;
  }
  // The role is the account's now: another person may have signed in in
  // this browser since the book was opened.
  serverStore().updateLink(already, { role: project.papel, projectName: project.nombre });
  await deps.activate(already);
  return { localId: already, revision: project.revision };
}
