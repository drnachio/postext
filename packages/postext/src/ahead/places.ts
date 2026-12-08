// Copies of a document's parts with their places in the source moved
// (#1792). The build's own move (`moveSourcePlaces`) is made in place, on
// pages the document before no longer needs; a document laid out ahead
// stands beside the one it was made from, so what moves is copied and what
// names no place after the edit is shared.
import { BODY_SOURCE_KEYS, SOURCE_KEYS } from '../pipeline/build/passMade.js';
import type { VDTDocument } from '../vdt/document.js';
import type { VDTAnchor } from '../vdt/lines.js';

/** A member that holds places (a number, a list, a record per attribute)
 *  with those at or after `at` moved by `delta`; itself when none is. */
function movedPlaces(places: unknown, at: number, delta: number, memo: Map<object, unknown>): unknown {
  if (typeof places === 'number') return places >= at ? places + delta : places;
  if (typeof places !== 'object' || places === null) return places;
  const done = memo.get(places);
  if (done !== undefined) return done;
  let out: unknown;
  if (Array.isArray(places)) {
    let copy: unknown[] | undefined;
    for (let i = 0; i < places.length; i++) {
      const n: unknown = places[i];
      const m = typeof n === 'number' ? (n >= at ? n + delta : n) : movedPlaces(n, at, delta, memo);
      if (m !== n) (copy ??= places.slice())[i] = m;
    }
    out = copy ?? places;
  } else {
    let copy: Record<string, unknown> | undefined;
    for (const key in places) {
      const n = (places as Record<string, unknown>)[key];
      const m = movedPlaces(n, at, delta, memo);
      if (m !== n) (copy ??= { ...(places as Record<string, unknown>) })[key] = m;
    }
    out = copy ?? places;
  }
  memo.set(places, out);
  return out;
}

/**
 * `value` with every place in the source it names (as the build names
 * them) at or after `at` moved by `delta`. What holds none is returned as
 * it is, and what holds one is copied down to it, so that an object met
 * twice is copied once (`memo`, which may be given with copies already
 * chosen: the blocks an edit replaces). `bodyAt`: the edit's place in the
 * chapter's body, which moves the places a document names in it (see
 * {@link withDocumentPlacesMoved}); none move without it.
 */
export function withPlacesMoved<T>(value: T, at: number, delta: number, memo: Map<object, unknown>, bodyAt?: number): T {
  if (typeof value !== 'object' || value === null) return value;
  const done = memo.get(value);
  if (done !== undefined) return done as T;
  // Until its copy is known, the object stands for itself (nothing in a
  // document holds itself, but a walk must end).
  memo.set(value, value);
  let out: unknown;
  if (Array.isArray(value)) {
    let copy: unknown[] | undefined;
    for (let i = 0; i < value.length; i++) {
      const item: unknown = value[i];
      const moved = withPlacesMoved(item, at, delta, memo, bodyAt);
      if (moved !== item) (copy ??= value.slice())[i] = moved;
    }
    out = copy ?? value;
  } else {
    const object = value as Record<string, unknown>;
    let copy: Record<string, unknown> | undefined;
    for (const key in object) {
      // The words of a line name no place.
      if (key === 'segments') continue;
      const member = object[key];
      const moved = SOURCE_KEYS.has(key)
        ? movedPlaces(member, at, delta, memo)
        : BODY_SOURCE_KEYS.has(key)
          ? bodyAt === undefined ? member : movedPlaces(member, bodyAt, delta, memo)
          : withPlacesMoved(member, at, delta, memo, bodyAt);
      if (moved !== member) (copy ??= { ...object })[key] = moved;
    }
    out = copy ?? value;
  }
  memo.set(value, out);
  return out as T;
}

/** Each of `list`'s entries whose `sourceStart` is in this chapter's body
 *  (`own`) with that place moved; the list itself when none moves. */
function bodyListMoved<E extends { sourceStart?: number }>(list: E[], bodyAt: number, delta: number, own: (e: E) => boolean): E[] {
  let copy: E[] | undefined;
  list.forEach((e, i) => {
    if (e.sourceStart === undefined || e.sourceStart < bodyAt || !own(e)) return;
    (copy ??= list.slice())[i] = { ...e, sourceStart: e.sourceStart + delta };
  });
  return copy ?? list;
}

/**
 * A document with its places in the source moved by an edit at `at` (see
 * {@link withPlacesMoved}), and the places it names in its chapter's body
 * (`body`: where the body starts, past the front matter) moved as a build
 * of the text after the edit names them (#1871): where each index mark
 * and each anchor of the chapter is, and, when the document makes its
 * contents from its own headings (`ownOutline`: the host gave no book
 * outline), the heading each contents entry lists. What came from other
 * chapters (`carriedOutline`, an anchor with a `chapter`), or from a book
 * outline the host gave, names places in other texts and stays. An edit
 * in the front matter moves no place in the body.
 */
export function withDocumentPlacesMoved(document: VDTDocument, at: number, delta: number, memo: Map<object, unknown>, body: number, ownOutline: boolean): VDTDocument {
  const bodyAt = at >= body ? at - body : Infinity;
  if (document.indexMarks) memo.set(document.indexMarks, bodyListMoved(document.indexMarks, bodyAt, delta, () => true));
  if (document.anchors) memo.set(document.anchors, bodyListMoved<VDTAnchor>(document.anchors, bodyAt, delta, (a) => a.chapter === undefined));
  if (document.carriedOutline) memo.set(document.carriedOutline, document.carriedOutline);
  return withPlacesMoved(document, at, delta, memo, ownOutline && bodyAt !== Infinity ? bodyAt : undefined);
}
