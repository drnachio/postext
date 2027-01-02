// Pages a build with tapes takes as the build before made them (#1639):
// how the steps after the placing tell them, and what is done to them
// instead of making them again. This file imports nothing of the engine.
//
// Two kinds of page stand as made. A page before the edit is the object
// the build before finished, frozen: a step that writes to it throws,
// and the build is done again from nothing. A page after the place where
// the new layout rejoined the old one is that object too, with its places
// in the source moved by the edit, in place: it cannot be frozen (the next
// letter moves them again), so it carries a mark instead.

const MADE = Symbol('made by the build before');

/** True once any object has been marked or frozen as made in this runtime;
 *  lets `standsAsMade` avoid slow `Object.isFrozen` VM calls on fresh builds. */
let anyMade = false;

/** Record that a tape closed (froze) one or more pages in this runtime. */
export function noteFrozenMade(): void {
  anyMade = true;
}

/** Where a block or a line stands in the source: an edit moves these, for
 *  everything after it, by its length. `breakEnd`: a composed paragraph's
 *  place past a final forced break (`ContentBlock.breakEnd`, #1867). */
export const SOURCE_KEYS: ReadonlySet<string> = new Set(['sourceStart', 'sourceEnd', 'sourceMap', 'attrSources', 'titleSourceStart', 'titleSourceEnd', 'breakEnd']);

/** Places in the chapter's body, front matter left out, that a block
 *  names (#1871): where the heading a contents entry lists starts
 *  (`tocEntry.headingSource`). An edit moves them by the body's offsets,
 *  and only when the document makes its contents from its own headings
 *  (`ahead/places.ts`). No painter reads them. */
export const BODY_SOURCE_KEYS: ReadonlySet<string> = new Set(['headingSource']);

// An edit can reach nested records supplied by a host. Follow only the
// record's own data, never a path through a prototype or constructor.
function fieldName(key: string): boolean {
  return key !== '__proto__' && key !== 'constructor' && key !== 'prototype';
}

function ownField(record: object, key: string): boolean {
  return fieldName(key) && Object.hasOwn(record, key);
}

// Read the actual stored value before descending or writing. An inherited
// field or an accessor returning a shared object is never a source record.
function ownData(record: object, key: string): unknown {
  if (!fieldName(key)) return undefined;
  const field = Object.getOwnPropertyDescriptor(record, key);
  return field && Object.hasOwn(field, 'value') ? field.value : undefined;
}

/** Whether `value` (a page, a block, a line) stands as the build before
 *  made it: every step after the placing leaves it alone. */
export function standsAsMade(value: object): boolean {
  if (!anyMade) return false;
  return (value as { [MADE]?: true })[MADE] === true || Object.isFrozen(value);
}

/** Mark `value` and every object it holds (the words of its lines apart)
 *  as made. Once per object: a page keeps its mark build after build. */
export function markMade(value: unknown): void {
  if (typeof value !== 'object' || value === null || standsAsMade(value)) return;
  anyMade = true;
  if (Array.isArray(value)) {
    for (const item of value) markMade(item);
    return;
  }
  const proto = Object.getPrototypeOf(value) as unknown;
  if (proto !== Object.prototype && proto !== null) return;
  Object.defineProperty(value, MADE, { value: true });
  for (const key in value) if (key !== 'segments' && ownField(value, key)) markMade((value as Record<string, unknown>)[key]);
}

/** A copy of `value`, frozen or not, that can be written to: the words
 *  of its lines are shared. For a made page that has to be moved in the
 *  source and was frozen by an earlier build. */
export function unfrozenCopy<T>(value: T, done = new Map<object, object>()): T {
  if (typeof value !== 'object' || value === null) return value;
  const known = done.get(value);
  if (known !== undefined) return known as T;
  if (Array.isArray(value)) {
    const list: unknown[] = [];
    done.set(value, list);
    for (const item of value) list.push(unfrozenCopy(item, done));
    return list as T;
  }
  const proto = Object.getPrototypeOf(value) as unknown;
  if (proto !== Object.prototype && proto !== null) return value;
  const out: Record<string, unknown> = {};
  done.set(value, out);
  for (const key in value) {
    if (!ownField(value, key)) continue;
    const member = (value as Record<string, unknown>)[key];
    out[key] = key === 'segments' && Array.isArray(member) ? [...(member as unknown[])] : unfrozenCopy(member, done);
  }
  return out as T;
}

/** A place in the source after an edit at `at` that made the text
 *  `delta` longer. */
const moved = (place: number, at: number, delta: number): number => (place >= at ? place + delta : place);

/** What rides with a page: things kept beside it that name places in
 *  the source (the warnings a check gave its lines), moved when it is. */
const riders = new WeakMap<object, object[]>();

/** `value` rides with `page`. */
export function ridesWith(page: object, value: object): void {
  const list = riders.get(page);
  if (list) list.push(value);
  else riders.set(page, [value]);
}

/** Move every number under `places` (a member that holds places in the
 *  source: a number, a list of them, or per attribute its start and end). */
function movePlacesUnder(places: Record<string | number, unknown>, at: number, delta: number, seen: Set<object>): void {
  if (seen.has(places)) return;
  seen.add(places);
  // A source map is a list of hundreds of numbers, a whole chapter's tens
  // of thousands: walked by index (#1644), not by key, which names each
  // index as a string.
  if (Array.isArray(places)) {
    for (let i = 0; i < places.length; i++) {
      if (!Object.hasOwn(places, i)) continue;
      const n: unknown = places[i];
      if (typeof n === 'number') {
        if (n >= at) places[i] = n + delta;
      } else if (typeof n === 'object' && n !== null) movePlacesUnder(n as Record<string, unknown>, at, delta, seen);
    }
    return;
  }
  for (const k in places) {
    const n = ownData(places, k);
    if (typeof n === 'number') places[k] = moved(n, at, delta);
    else if (typeof n === 'object' && n !== null) movePlacesUnder(n as Record<string, unknown>, at, delta, seen);
  }
}

/** Move, in place, every place in the source `value` names (see
 *  {@link SOURCE_KEYS}) that is at or after `at` by `delta`. `seen`: one
 *  set for everything moved by one edit, since two blocks of a paragraph
 *  cut by a page share their source map. */
export function moveSourcePlaces(value: unknown, at: number, delta: number, seen: Set<object>): void {
  if (typeof value !== 'object' || value === null || seen.has(value)) return;
  seen.add(value);
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) if (Object.hasOwn(value, i)) moveSourcePlaces(value[i], at, delta, seen);
    return;
  }
  const object = value as Record<string, unknown>;
  for (const key in object) {
    const member = ownData(object, key);
    if (!SOURCE_KEYS.has(key)) {
      if (key !== 'segments') moveSourcePlaces(member, at, delta, seen);
    } else if (typeof member === 'number') object[key] = moved(member, at, delta);
    else if (typeof member === 'object' && member !== null) movePlacesUnder(member as Record<string, unknown>, at, delta, seen);
  }
  const riding = riders.get(value);
  if (riding) moveSourcePlaces(riding, at, delta, seen);
}

/** The last place in the source anything of `value` names, -1 when it
 *  names none. */
export function lastPlaceOf(value: unknown, seen = new Set<object>(), places = false): number {
  if (typeof value === 'number') return places ? value : -1;
  if (typeof value !== 'object' || value === null || seen.has(value)) return -1;
  seen.add(value);
  let last = -1;
  if (Array.isArray(value)) {
    for (const item of value) last = Math.max(last, lastPlaceOf(item, seen, places));
    return last;
  }
  for (const key in value) {
    if (!ownField(value, key) || (key === 'segments' && !places)) continue;
    last = Math.max(last, lastPlaceOf((value as Record<string, unknown>)[key], seen, places || SOURCE_KEYS.has(key)));
  }
  return last;
}

/** `place` after `moves` are made, in order: a place read from a page
 *  whose moves still wait. */
export function placeAfter(place: number, moves: readonly { at: number; delta: number }[]): number {
  for (const move of moves) if (place >= move.at) place += move.delta;
  return place;
}

/** Whether something on `value` (a page) was set from text the edit
 *  changed: a source range that meets `[at, end]`, its places read after
 *  `moves`. A page that names places after the edit only (notes at its
 *  foot whose text is at the end of the chapter) is not: it stands with
 *  its places moved (#1637). */
export function touchesEdit(value: unknown, at: number, end: number, moves: readonly { at: number; delta: number }[], seen = new Set<object>()): boolean {
  if (typeof value !== 'object' || value === null || seen.has(value)) return false;
  seen.add(value);
  if (Array.isArray(value)) return value.some((item) => touchesEdit(item, at, end, moves, seen));
  const { sourceStart, sourceEnd } = value as { sourceStart?: unknown; sourceEnd?: unknown };
  if (typeof sourceStart === 'number') {
    const last = typeof sourceEnd === 'number' ? sourceEnd : sourceStart;
    if (placeAfter(sourceStart, moves) <= end && placeAfter(last, moves) >= at) return true;
  }
  for (const key in value) {
    if (key === 'segments' || SOURCE_KEYS.has(key) || !ownField(value, key)) continue;
    if (touchesEdit((value as Record<string, unknown>)[key], at, end, moves, seen)) return true;
  }
  return false;
}

/** Of `pages` (a pass's, its last apart), those that stand from the pass
 *  before (`old`, its pages as placed and as made), from the first on
 *  while they do (#1660). A page is kept when it is the page the pass
 *  before placed and what was made of it names no place the edit at `at`
 *  moved (a note set at its foot may be written after the edit, wherever
 *  it is cited); one that names such places but holds nothing set from
 *  the text the edit changed stands with its places moved, as a page
 *  taken after a rejoin does. Places are read as the moves that wait on a
 *  page leave them. */
export function frontPages(
  old: { placed: { pages: readonly object[] }; made: { pages: readonly object[] }; lastPlace: (number | undefined)[]; moves?: WaitingMoves },
  pages: readonly object[],
  at: number,
  delta: number,
  /** The edit changed the number of content blocks (#1813): a page that
   *  names a place after it may name a block after it too, by a number
   *  that is another now. Such a page does not stand. */
  renumbered = false,
): { kept: number[]; moved: number[] } {
  const owed = new Set<object>(old.moves?.objects);
  const waiting = (page: object) => (owed.has(page) ? old.moves!.list : []);
  const end = at + Math.max(0, -delta);
  const kept: number[] = [];
  const moved: number[] = [];
  for (let i = 0; i < pages.length - 1 && pages[i] === old.placed.pages[i]; i++) {
    const made = old.made.pages[i]!;
    if (delta === 0 || placeAfter((old.lastPlace[i] ??= lastPlaceOf(made)), waiting(made)) < at) kept.push(i);
    else if (!renumbered && !touchesEdit(made, at, end, waiting(made))) moved.push(i);
    else break;
  }
  return { kept, moved };
}

// Moves that wait (#1639). A build has several passes and only the last
// one's document goes out; the pages each of the others took from the
// build before need their places in the source only if a later build
// reads them. So a pass leaves the moves of its taken pages undone, and
// they are made when its document is the one that goes out
// ({@link settleMoves}), when another edit changes which pages are taken,
// or when eight have gathered.

/** A move of the places in the source: those at or after `at`, by `delta`.
 *  With `blocks`, no place moves: the blocks are given other numbers
 *  (`passRenumber.ts`, #1824). */
export interface Move {
  at: number;
  delta: number;
  blocks?: { cut: number; tail: number; shift: number; idCut: number; idTail: number; idShift: number };
}

/** The moves not yet made on the pages a pass took, in order. */
export interface WaitingMoves {
  /** The pages (and the blocks no page holds) they are owed to. */
  objects: object[];
  list: { at: number; delta: number }[];
}

/** Where a page or a block names places in the source, found once (#1637):
 *  a page taken from the build before keeps its shape build after build,
 *  and walking all of it for each move was most of the cost of moving. */
interface PlaceIndex {
  /** Objects with members that are places, and those members. */
  holders: { holder: Record<string, unknown>; keys: string[] }[];
  /** Lists of places (source maps). */
  lists: unknown[][];
}

const placeIndexes = new WeakMap<object, PlaceIndex>();

function placeIndexOf(value: object): PlaceIndex {
  let index = placeIndexes.get(value);
  if (index) return index;
  index = { holders: [], lists: [] };
  const seen = new Set<object>();
  const under = (places: Record<string | number, unknown>): void => {
    if (seen.has(places)) return;
    seen.add(places);
    if (Array.isArray(places)) {
      index!.lists.push(places);
      for (let i = 0; i < places.length; i++) {
        if (!Object.hasOwn(places, i)) continue;
        const n: unknown = places[i];
        if (typeof n === 'object' && n !== null) under(n as Record<string, unknown>);
      }
      return;
    }
    const keys: string[] = [];
    for (const k in places) {
      const n = ownData(places, k);
      if (typeof n === 'number') keys.push(k);
      else if (typeof n === 'object' && n !== null) under(n as Record<string, unknown>);
    }
    if (keys.length > 0) index!.holders.push({ holder: places as Record<string, unknown>, keys });
  };
  const walk = (v: unknown): void => {
    if (typeof v !== 'object' || v === null || seen.has(v)) return;
    seen.add(v);
    if (Array.isArray(v)) {
      for (let i = 0; i < v.length; i++) if (Object.hasOwn(v, i)) walk(v[i]);
      return;
    }
    const object = v as Record<string, unknown>;
    const keys: string[] = [];
    for (const key in object) {
      const member = ownData(object, key);
      if (!SOURCE_KEYS.has(key)) {
        if (key !== 'segments') walk(member);
      } else if (typeof member === 'number') keys.push(key);
      else if (typeof member === 'object' && member !== null) under(member as Record<string, unknown>);
    }
    if (keys.length > 0) index!.holders.push({ holder: object, keys });
  };
  walk(value);
  placeIndexes.set(value, index);
  return index;
}

/** Move the places `value` names by its index; `seen`, the objects and
 *  lists one move has moved (two blocks of a paragraph cut by a page
 *  share their source map). */
function moveIndexed(value: object, at: number, delta: number, seen: Set<object>): void {
  if (seen.has(value)) return;
  const index = placeIndexOf(value);
  for (const { holder, keys } of index.holders) {
    if (seen.has(holder)) continue;
    seen.add(holder);
    for (const key of keys) {
      const n = ownData(holder, key);
      if (typeof n === 'number' && n >= at) holder[key] = n + delta;
    }
  }
  for (const list of index.lists) {
    if (seen.has(list)) continue;
    seen.add(list);
    for (let i = 0; i < list.length; i++) {
      if (!Object.hasOwn(list, i)) continue;
      const n = list[i];
      if (typeof n === 'number' && n >= at) list[i] = n + delta;
    }
  }
  const riding = riders.get(value);
  if (riding) moveSourcePlaces(riding, at, delta, seen);
}

/** Make the moves that wait, and forget them. Each is noted against the
 *  pages and blocks it was made on ({@link movesMadeOn}). */
export function makeMoves(moves: WaitingMoves): void {
  if (moves.list.length === 0) return;
  for (const move of moves.list) {
    const seen = new Set<object>();
    for (const object of moves.objects) moveIndexed(object, move.at, move.delta, seen);
  }
  const made = [...moves.list];
  for (const object of moves.objects) {
    const noted = journal.get(object);
    if (noted) noted.push(...made);
    else journal.set(object, [...made]);
  }
  moves.list.length = 0;
}

/** The moves made on each page and block since it was last asked: what a
 *  host that holds a copy of the page has to do to its copy (#1642). */
const journal = new WeakMap<object, Move[]>();

/** The moves made on `object` (a page, a block) since this was last
 *  asked of it, in order; then none. */
export function movesMadeOn(object: object): Move[] | undefined {
  const made = journal.get(object);
  if (made) journal.delete(object);
  return made;
}

/** `move` was made on `object`. */
export function noteMove(object: object, move: Move): void {
  const noted = journal.get(object);
  if (noted) noted.push(move);
  else journal.set(object, [move]);
}

/** `move` was undone on `object`: its host is not told of it. */
export function forgetMove(object: object, move: Move): void {
  const noted = journal.get(object);
  const i = noted ? noted.lastIndexOf(move) : -1;
  if (i >= 0) noted!.splice(i, 1);
}

/** The moves that wait on a page, by the page: the document that goes
 *  out may be another object than the pass's (index marks, chapter runs),
 *  its pages are the pass's. */
const waiting = new WeakMap<object, WaitingMoves>();

/** The pages and blocks of `moves` hold places that wait to be moved. */
export function movesWait(moves: WaitingMoves): void {
  for (const object of moves.objects) waiting.set(object, moves);
}

/** `pages` are the pages of the document that goes out: their moves are
 *  made. */
export function settleMoves(pages: readonly object[]): void {
  for (const page of pages) {
    const moves = waiting.get(page);
    if (moves && moves.list.length > 0) makeMoves(moves);
  }
}

/** The pages that have been through the marks set after the passes
 *  (vowel ink, colours, underlines, highlights). */
const marked = new WeakSet<object>();

/** A page kept from the build before never had its marks: it was made by
 *  a pass that was not its build's last. A `TypeError`, as a write to a
 *  frozen page is: the build is done again. */
export class PageWithoutMarks extends TypeError {
  constructor() {
    super('A page kept from the build before never had its marks set');
  }
}

/** The marks are about to be set on `pages`: a page that stands as made
 *  and never had them (it was made by a pass that was not the build's
 *  last) cannot take them now, nor the steps after the passes that pass
 *  over made pages. Throws {@link PageWithoutMarks}. Asked before the
 *  moves of the edit are made ({@link settleMoves}), so that the pages of
 *  the build before are left as they were and the build can be done again
 *  from them (#1637). */
export function beforeMarks(pages: readonly object[]): void {
  for (const page of pages) {
    if (standsAsMade(page) && !marked.has(page)) throw new PageWithoutMarks();
  }
}

/** `page` has been through the marks set after the passes. */
export function hadMarks(page: object): boolean {
  return marked.has(page);
}

/** `to` stands for `from` (a copy that can be written to): it has had
 *  its marks if `from` had. */
export function carryMarks(from: object, to: object): void {
  if (marked.has(from)) marked.add(to);
}

/** The marks are set on `pages`. */
export function afterMarks(pages: readonly object[]): void {
  for (const page of pages) marked.add(page);
}
