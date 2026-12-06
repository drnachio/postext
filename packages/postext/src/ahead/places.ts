// Copies of a document's parts with their places in the source moved
// (#1792). The build's own move (`moveSourcePlaces`) is made in place, on
// pages the document before no longer needs; a document laid out ahead
// stands beside the one it was made from, so what moves is copied and what
// names no place after the edit is shared.
import { SOURCE_KEYS } from '../pipeline/build/passMade.js';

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
 * chosen: the blocks an edit replaces).
 */
export function withPlacesMoved<T>(value: T, at: number, delta: number, memo: Map<object, unknown>): T {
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
      const moved = withPlacesMoved(item, at, delta, memo);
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
      const moved = SOURCE_KEYS.has(key) ? movedPlaces(member, at, delta, memo) : withPlacesMoved(member, at, delta, memo);
      if (moved !== member) (copy ??= { ...object })[key] = moved;
    }
    out = copy ?? value;
  }
  memo.set(value, out);
  return out as T;
}
