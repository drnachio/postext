// Chapter layout records (`ChapterLayout`: page counts, numbering, the
// outline) kept in the 'layouts' object store of the shared sandbox DB,
// keyed by chapter id — unique across projects and the working book, so one
// store serves them all. A record is plain data; whether it still applies is
// the planner's call (`chapterLayoutIsCurrent`), so reopening a book shows
// its pagination at once and only what changed is laid out again. Each
// layout engine has a record of its own (#2805), so a session of one does
// not cost the other its pagination.

import { isNativeEngineKey } from '../book/layoutKeys.js';
import type { ChapterLayout } from '../book/types.js';
import { settledLayoutEngine } from '../worker/layoutEngine.js';
import { LAYOUTS_STORE, hasIndexedDB, runInStore } from './blobStore.js';

/** What the native engine's record of a chapter is stored under. */
const NATIVE_SLOT = '|native';
const nativeSlot = (chapterId: string): string => chapterId + NATIVE_SLOT;
const chapterOfSlot = (slot: string): string => (slot.endsWith(NATIVE_SLOT) ? slot.slice(0, -NATIVE_SLOT.length) : slot);

/** The stored records of `chapterIds` (those that exist) of the engine in
 *  effect, by chapter id. */
export async function getChapterLayouts(chapterIds: readonly string[]): Promise<Record<string, ChapterLayout>> {
  if (!hasIndexedDB() || chapterIds.length === 0) return {};
  const native = (await settledLayoutEngine()).engine === 'native';
  const wanted = new Map(chapterIds.map((id) => [native ? nativeSlot(id) : id, id]));
  const all = await runInStore<ChapterLayout[]>(LAYOUTS_STORE, 'readonly', (store) => store.getAll() as IDBRequest<ChapterLayout[]>);
  const out: Record<string, ChapterLayout> = {};
  for (const layout of all) {
    const chapterId = wanted.get(layout.chapterId);
    if (chapterId !== undefined) out[chapterId] = native ? { ...layout, chapterId } : layout;
  }
  return out;
}

/** Write (or replace) records, in one transaction. */
export function putChapterLayouts(records: readonly ChapterLayout[]): Promise<void> {
  // A layout made without a face it asked for is not the chapter's (#757):
  // stored, the next visit would take it for current.
  const layouts = records.filter((layout) => !layout.withoutFaces)
    .map((layout) => (isNativeEngineKey(layout.engine) ? { ...layout, chapterId: nativeSlot(layout.chapterId) } : layout));
  if (!hasIndexedDB() || layouts.length === 0) return Promise.resolve();
  return runInStore(LAYOUTS_STORE, 'readwrite', (store) => {
    let last: IDBRequest<IDBValidKey> | undefined;
    for (const layout of layouts) last = store.put(layout) as IDBRequest<IDBValidKey>;
    return last!;
  }).then(() => undefined);
}

export function deleteChapterLayouts(chapterIds: readonly string[]): Promise<void> {
  if (!hasIndexedDB() || chapterIds.length === 0) return Promise.resolve();
  return runInStore(LAYOUTS_STORE, 'readwrite', (store) => {
    let last: IDBRequest | undefined;
    for (const id of chapterIds) for (const slot of new Set([chapterOfSlot(id), nativeSlot(chapterOfSlot(id))])) last = store.delete(slot);
    return last!;
  }).then(() => undefined);
}

/** Drop the records of chapters no book holds any more (a deleted project,
 *  a replaced working book). */
export async function pruneChapterLayoutStore(keepChapterIds: ReadonlySet<string>): Promise<void> {
  if (!hasIndexedDB()) return;
  const keys = await runInStore<IDBValidKey[]>(LAYOUTS_STORE, 'readonly', (store) => store.getAllKeys());
  const stale = keys.filter((k): k is string => typeof k === 'string' && !keepChapterIds.has(chapterOfSlot(k)));
  await deleteChapterLayouts(stale);
}
