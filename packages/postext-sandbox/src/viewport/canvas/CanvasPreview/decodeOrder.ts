// The order the canvas decodes a book's pictures in (#1933).
//
// A heavy book takes a minute to decode whole. The pictures of the pages
// on screen go first, then the rest of the document laid out (the chapter,
// or the whole book in that scope), then the rest of the book.

import type { Resource, VDTDocument, VDTPage } from 'postext';

/** Rank of a picture on a page on screen. */
export const ON_SCREEN = 0;
/** …elsewhere in the document laid out. */
export const IN_DOCUMENT = 1;
/** …not in it (another chapter's). */
export const ELSEWHERE = 2;

/** The ids of the resources a page shows in its columns and floats. */
export function pageResourceIds(page: VDTPage | undefined, into: Set<string> = new Set()): Set<string> {
  if (!page) return into;
  for (const block of [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? [])]) {
    const id = block.resourceBlock?.resource.id;
    if (id) into.add(id);
  }
  return into;
}

const inDocument = new WeakMap<VDTDocument, Set<string>>();

/** The ids of the resources `doc` shows on any page (kept per document). */
export function documentResourceIds(doc: VDTDocument): Set<string> {
  let ids = inDocument.get(doc);
  if (!ids) {
    ids = new Set();
    for (const page of doc.pages) pageResourceIds(page, ids);
    inDocument.set(doc, ids);
  }
  return ids;
}

/** The ids of the resources the pages in `visible` show. */
export function onScreenResourceIds(doc: VDTDocument | null, visible: ReadonlySet<number>): Set<string> {
  const ids = new Set<string>();
  if (doc) for (const index of visible) pageResourceIds(doc.pages[index], ids);
  return ids;
}

/** A resource's rank: {@link ON_SCREEN}, {@link IN_DOCUMENT} or
 *  {@link ELSEWHERE}. With no document yet, every one ranks the same. */
export function decodeRanking(doc: VDTDocument | null, visible: ReadonlySet<number>): (r: Resource) => number {
  if (!doc) return () => ELSEWHERE;
  const now = onScreenResourceIds(doc, visible);
  const here = documentResourceIds(doc);
  return (r) => (now.has(r.id) ? ON_SCREEN : here.has(r.id) ? IN_DOCUMENT : ELSEWHERE);
}
