// Ephemeral books: a book opened from a server by someone who only reads or
// proofreads it (server/ephemeralBook.ts) lives in this tab's memory, not
// in the browser's storage. Its id, its chapters' ids and the ids of its
// files carry a mark (`ephemeral-`), and the storage modules (projects,
// blobs, fonts, layouts) keep whatever bears it here instead of IndexedDB:
// the rest of the Sandbox opens, lays out and paints it as any project.
// Nothing here outlives the tab; `forgetEphemeral` drops a book (closed,
// replaced by a newer revision, the session ended) or all of them.

import type { ChapterLayout } from '../book/types.js';
import type { BlobRecord } from './blobStore.js';
import type { StoredFontFile } from './fontStorage.js';
import type { ProjectRecord } from './projects.js';

export const EPHEMERAL_PREFIX = 'ephemeral-';

function uuid(): string {
  if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return crypto.randomUUID();
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

/** A new id for an ephemeral book, or (`kind` 'chapter') for one of its
 *  chapters. */
export function generateEphemeralId(kind: 'book' | 'chapter' = 'book'): string {
  return `${EPHEMERAL_PREFIX}${kind === 'chapter' ? 'chapter-' : ''}${uuid()}`;
}

/** Whether a book (or chapter) id is an ephemeral one. */
export function isEphemeralId(id: string | null | undefined): boolean {
  return typeof id === 'string' && id.startsWith(EPHEMERAL_PREFIX);
}

const FILE_ID = /^project(?:-font)?:(ephemeral-[^:]+):/;

/** The ephemeral book a file id (`projectFileId`, `projectFontFileId`)
 *  belongs to, or null for a file kept in storage. */
export function ephemeralOwnerOf(fileId: string): string | null {
  return FILE_ID.exec(fileId)?.[1] ?? null;
}

export const isEphemeralFile = (fileId: string): boolean => ephemeralOwnerOf(fileId) !== null;

/** What an ephemeral book holds, by kind. */
export interface EphemeralMemory {
  projects: Map<string, ProjectRecord>;
  blobs: Map<string, BlobRecord>;
  fonts: Map<string, StoredFontFile>;
  layouts: Map<string, ChapterLayout>;
}

export function createEphemeralMemory(): EphemeralMemory {
  return { projects: new Map(), blobs: new Map(), fonts: new Map(), layouts: new Map() };
}

/** Drop book `id` from `memory` (every book when no id is given): its
 *  record, its files and its chapters' layouts. */
export function forgetIn(memory: EphemeralMemory, id?: string): void {
  if (id === undefined) {
    memory.projects.clear();
    memory.blobs.clear();
    memory.fonts.clear();
    memory.layouts.clear();
    return;
  }
  const record = memory.projects.get(id);
  memory.projects.delete(id);
  for (const key of [...memory.blobs.keys()]) if (ephemeralOwnerOf(key) === id) memory.blobs.delete(key);
  for (const key of [...memory.fonts.keys()]) if (ephemeralOwnerOf(key) === id) memory.fonts.delete(key);
  if (record) {
    const chapters = [record, ...Object.values(record.editions ?? {})].flatMap((e) => e.chapters.map((c) => c.id));
    for (const chapterId of chapters) memory.layouts.delete(chapterId);
  }
}

/** This tab's ephemeral books. */
export const ephemeralMemory: EphemeralMemory = createEphemeralMemory();

/** Forget an ephemeral book of this tab, or all of them. */
export function forgetEphemeral(id?: string): void {
  forgetIn(ephemeralMemory, id);
}
