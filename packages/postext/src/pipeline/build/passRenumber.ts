// Block numbers after an edit that made a block or took one (#1824).
//
// Enter cuts a paragraph in two, the key that joins two paragraphs makes
// one of them: every content block after the edit has another number, and
// so has every block the pass makes from them (`block-N`, numbered as they
// are made). What the pass before left is told in the numbers it had: its
// checkpoints, the end of its tape, its pages. This file says which number
// each becomes, so that a pass can rejoin the one before across such an
// edit as it does after a letter (`passRejoin.ts`), and take its pages.
//
// Which numbers are block numbers is told by where they stand: the name of
// the member that holds them, or of the collection they are keys of. A
// map or a set of whole numbers this file does not know stops the rejoin
// as soon as it holds one a block after the edit could have.
//
// This file imports nothing of the engine but `passMade.ts`: the layout
// worker's client renumbers the pages it holds with it.

import { SOURCE_KEYS, forgetMove, noteMove, type Move } from './passMade.js';

/** How the numbers of one pass become those of the pass after an edit. */
export interface Renumber {
  /** Content blocks: those before `cut` keep their number, those from
   *  `tail` on are `shift` further; between the two is what the edit
   *  changed, which has no number now. */
  cut: number;
  tail: number;
  shift: number;
  /** The same for the numbers of the blocks a pass makes (`block-N`). */
  idCut: number;
  idTail: number;
  idShift: number;
}

/** The number the content block `n` has now. */
export function blockAfter(n: number, r: Renumber): number | undefined {
  if (n < r.cut) return n;
  return n >= r.tail ? n + r.shift : undefined;
}

/** The key of a balancing lever (`balanceKey`, `flexFigureKey`: a block
 *  number, or less than 0 a block number and a part; `flexFloatKey`, under
 *  all of them, names no block). */
export function leverAfter(key: number, r: Renumber): number | undefined {
  if (key >= 0) return Number.isInteger(key) ? blockAfter(key, r) : key;
  if (key <= -(2 ** 42) || !Number.isInteger(key)) return key;
  const part = -key % 1024;
  const block = blockAfter((-key - part) / 1024, r);
  return block === undefined ? undefined : -(block * 1024 + part);
}

/** The block a balancing lever's key names (see {@link leverAfter}):
 *  undefined for the lever of a floated picture, which names none (#1866:
 *  the part of a paragraph that resumes under a float band is keyed by
 *  its block and the part). */
export function leverBlock(key: number): number | undefined {
  if (!Number.isInteger(key)) return undefined;
  if (key >= 0) return key;
  if (key <= -(2 ** 42)) return undefined;
  return (-key - (-key % 1024)) / 1024;
}

/** The name of a block a pass made, and of what it made from it
 *  (`block-12`, `block-12-c3`, `block-12-cont-1`). */
const BLOCK_ID = /^block-(\d+)((?:-[A-Za-z0-9]+)*)$/;

/** The name a pass gives a box or a comic strip it floats, in the place
 *  of a resource's: the number of its content block (`callout:12`,
 *  `floats/strips.ts`), alone or at the head of a memo's key
 *  (`callout:12:340.00`). */
const FLOAT_NAME = /^(callout|comic):(\d+)(?![^:])/;

/** The name of the block a comic strip is set as: the number of its
 *  content block (`comic-strip-12`, `floats/strips.ts`), as a fresh build
 *  of the text gives it (#1850). */
const STRIP_NAME = /^comic-strip-(\d+)$/;

/** `text` when it names no strip; else the strip's name now, or nothing
 *  for a strip the edit changed. */
function stripIdAfter(text: string, r: Renumber): string | undefined {
  const found = STRIP_NAME.exec(text);
  if (!found) return text;
  const block = blockAfter(Number(found[1]), r);
  return block === undefined ? undefined : `comic-strip-${block}`;
}

/** `text` when it names no block a pass made; else that block's name now. */
function blockIdAfter(text: string, r: Renumber): string | undefined {
  const found = BLOCK_ID.exec(text);
  if (!found) return text;
  const n = Number(found[1]);
  if (n < r.idCut) return text;
  if (n < r.idTail) return undefined;
  return r.idShift === 0 ? text : `block-${n + r.idShift}${found[2]}`;
}

/** `text` when it names no block; else the name that block has now. For
 *  a text that stands where only a block or a float is named: a made
 *  page's `id`, `childIds` and `resourceId`, the key of a hint. A comic
 *  strip's block is named by its content block. */
export function idAfter(text: string, r: Renumber): string | undefined {
  const c = text.charCodeAt(0);
  if (c === 98 && text.charCodeAt(5) === 45) return blockIdAfter(text, r);
  if (c !== 99) return text;
  const found = FLOAT_NAME.exec(text);
  if (!found) return stripIdAfter(text, r);
  const block = blockAfter(Number(found[2]), r);
  return block === undefined ? undefined : `${found[1]}:${block}${text.slice(found[0].length)}`;
}

/** The members of a made page that hold such names. */
const NAME_KEYS: ReadonlySet<string> = new Set(['id', 'childIds', 'resourceId']);

/** Members of a pass's tape whose number is a content block's (and maps
 *  whose values are). */
const BLOCK_MEMBERS: ReadonlySet<string> = new Set([
  'startIdx', 'endIdx', 'firstBlockIdx', 'blockIdx', 'headingIdx', 'fenceIdx', 'openIdx', 'closeIdx', 'markerIdx', 'groupIdx', 'contentIndex', 'lastBlock',
  'startContentIndex', 'afterIdx', 'spanIndex', 'skipPartUntil', 'topFloatRefOf', 'noteAnchor', 'fenceEnd', 'firstChildIdx', 'lastChildIdx',
]);

/** Collections of the tape whose keys (a map's) or items (a set's) are
 *  content blocks. */
const BY_BLOCK: ReadonlySet<string> = new Set([
  'calloutsOutOfFlow', 'joiningLetterSpacing', 'dropCapNotes', 'headingLeftBand', 'spanHeadingOpenedHere', 'bandCapProposals',
  'spanPlacedInBand', 'bandCapsApplied', 'capSlack', 'cappedBandColumns', 'shortLists', 'calloutShortMoves', 'narrowNoted',
  'calloutFloats', 'looseStripBoxes', 'composedLaid', 'bandCaps',
]);

/** Collections kept by the key of a balancing lever. */
const BY_LEVER: ReadonlySet<string> = new Set([
  'looseOutcome', 'looseOffGrid', 'balanceExtraPx', 'balanceLooseness', 'balanceUntracked', 'balanceLooseBudget',
]);

/**
 * The spent gap. `state.inlineGapOwed` is the space a block left under
 * itself for the block right after it to collapse its top margin with,
 * and its member `afterIdx` names the block that left it. Every reader
 * (`blockDispatch.ts`, `sections.ts`) asks one thing of that number:
 * whether it is the block before the one being placed (`afterIdx === idx
 * - 1`). A pass about to place block `n` that holds a number under `n -
 * 1` therefore reads "no gap owed" whatever the number is, and so does
 * every block after it, which asks with a greater `idx`, until a block
 * writes the record anew. So two passes that each hold such a number
 * before their own next block stand alike though the numbers differ
 * ({@link bothSpent}), and a rejoin is not refused for them: after Enter
 * the pass before often names a block the edit removed, which has no
 * number in the list of blocks now. Such a number is copied as
 * {@link SPENT} (-2, under `idx - 1` for every block). A number that is
 * `n - 1` (a gap still owed) is compared as any block's number, and the
 * other members of the record (`pending`, `exact`, `container`) as they
 * are.
 */
const SPENT_AFTER = 'afterIdx';
const SPENT = -2;

/** Whether the numbers `live` and `old` under `key` say the same of a
 *  pass about to place its block `at.live` and of one about to place its
 *  block `at.old`, though they are not the same number: both name a block
 *  whose turn to be asked is past. */
export function bothSpent(live: unknown, old: number, key: string, at: { live: number; old: number }): boolean {
  return key === SPENT_AFTER && typeof live === 'number' && live < at.live - 1 && old < at.old - 1;
}

/** Collections whose whole numbers are pages, columns or counts. */
const NOT_BLOCKS: ReadonlySet<string> = new Set(['centredPages', 'forcedBreakPages', 'looseGained']);

/** Members and collections of the tape that hold the name of a float (a
 *  resource's, or `callout:12`), or a key that starts with one. Anywhere
 *  else a text of that shape may be another thing (the story of a comic
 *  panel is `comic:3`, by the panel's number): it stops the rejoin. */
const FLOAT_NAMED: ReadonlySet<string> = new Set([
  'resourceId', 'enqueuedFloatIds', 'floatMeasureMemo', 'tableMetricsMemo', 'naturalFloats', 'bodyCropDelta', 'cropTried',
]);

/** Maps kept by a text that starts with a block number and holds no other
 *  (`12:340.00:…`). */
const BLOCK_PREFIXED: ReadonlySet<string> = new Set(['bandVisits', 'stripGeometryMemo']);

/** A text that starts with a whole number and a colon. */
const NUMBER_HEAD = /^(\d+):/;

/** Maps kept by a text that starts with a block number (`12:0`), asked
 *  only for the block a band is about to open with. What such a map holds
 *  of the blocks the edit changed is each pass's own: those blocks are
 *  placed, and nothing asks for them again. */
const BY_BLOCK_TEXT: ReadonlySet<string> = new Set(['bandVisits']);

/** Whether the map of the tape under `key` is one of those: it is asked
 *  by key only, and the order of its entries says nothing (a pass that
 *  rejoined across such an edit holds its own entries last). */
export function keptByBlockText(key: string): boolean {
  return BY_BLOCK_TEXT.has(key);
}

/** Whether two such maps hold the same, whatever the order. */
export function sameUnordered(live: Map<unknown, unknown>, old: Map<unknown, unknown>): boolean {
  if (live.size !== old.size) return false;
  for (const [key, value] of old) if (!live.has(key) || !Object.is(live.get(key), value)) return false;
  return true;
}

/** The block a key of such a map starts with. */
const blockOfText = (key: unknown): number => (typeof key === 'string' ? Number(key.slice(0, key.indexOf(':'))) : NaN);

/** What the maps of `bindings` kept by such a text hold of the blocks the
 *  edit changed, as this pass numbers them. */
export function changedBlockEntries(bindings: ReadonlyMap<string, unknown>, r: Renumber): [name: string, key: unknown, value: unknown][] {
  const out: [string, unknown, unknown][] = [];
  for (const [name, map] of bindings) {
    if (!(map instanceof Map) || !BY_BLOCK_TEXT.has(name.slice(name.indexOf('.') + 1))) continue;
    for (const [key, value] of map) {
      const block = blockOfText(key);
      if (block >= r.cut && block < r.tail + r.shift) out.push([name, key, value]);
    }
  }
  return out;
}

/** Put `entries` ({@link changedBlockEntries}) into the maps of `bindings`. */
export function putChangedBlockEntries(bindings: ReadonlyMap<string, unknown>, entries: readonly [name: string, key: unknown, value: unknown][]): void {
  for (const [name, key, value] of entries) (bindings.get(name) as Map<unknown, unknown> | undefined)?.set(key, value);
}

/**
 * The numbers of one pass read as another's. Each method answers
 * `undefined` for a number that cannot be told: of a block the edit
 * changed, or in a collection this file does not know.
 */
export class Renumbering {
  /** The collection that last stopped a rejoin, for the benchmarks. */
  unknown: string | undefined;
  /** The list of the blocks made: its first `listHead` are the same
   *  blocks in both passes, and a place in it from `listFrom` on is
   *  `listShift` further now (`DocBlocks` of `passRejoin.ts`). */
  listHead = 0;
  listFrom = 0;
  listShift = 0;
  constructor(readonly r: Renumber) {}

  /** A number that stands under the member `key`. */
  leaf(value: number, key: string): number | undefined {
    if (key === SPENT_AFTER) return blockAfter(value, this.r) ?? SPENT;
    if (key === 'blockIdCounter') return value + this.r.idShift;
    // How far the notes called were looked for in the list of blocks.
    if (key === 'notesScanned') return value <= this.listHead ? value : value >= this.listFrom ? value + this.listShift : undefined;
    if (value < this.r.cut || !BLOCK_MEMBERS.has(key) || !Number.isInteger(value)) return value;
    return blockAfter(value, this.r);
  }

  /** A text that stands under the member (or in the collection) `key`. */
  text(value: string, key: string): string | undefined {
    const c = value.charCodeAt(0);
    if (c === 98 && value.charCodeAt(5) === 45) return blockIdAfter(value, this.r);
    if (c !== 99) return value;
    if (FLOAT_NAMED.has(key)) return idAfter(value, this.r);
    const found = FLOAT_NAME.exec(value);
    if (!found) {
      const strip = stripIdAfter(value, this.r);
      if (strip === undefined) this.unknown = key;
      return strip;
    }
    if (Number(found[2]) < this.r.cut) return value;
    this.unknown = key;
    return undefined;
  }

  /** Whether the map under `key` is kept by a text that starts with a
   *  block number: compared and copied entry by entry, without what it
   *  holds of the blocks the edit changed. */
  byBlockText(key: string): boolean {
    return BY_BLOCK_TEXT.has(key);
  }

  /** Whether the live map `live` holds what `old` held, the blocks the
   *  edit changed apart, whatever the order. */
  sameByBlockText(live: Map<unknown, unknown>, old: Map<unknown, unknown>): boolean {
    const { cut, tail, shift } = this.r;
    let paired = 0;
    for (const [key, value] of old) {
      const block = blockOfText(key);
      if (block >= cut && block < tail) continue;
      const now = this.entry(key, 'bandVisits');
      if (now === undefined || !live.has(now) || !Object.is(live.get(now), value)) return false;
      paired++;
    }
    let outside = 0;
    for (const key of live.keys()) {
      const block = blockOfText(key);
      if (!(block >= cut && block < tail + shift)) outside++;
    }
    return outside === paired;
  }

  /** Whether `key` (of the pass before) names a block the edit changed. */
  changedText(key: unknown): boolean {
    const block = blockOfText(key);
    return block >= this.r.cut && block < this.r.tail;
  }

  /** A key of the map, or an item of the set, that stands under `key`. */
  entry(value: unknown, key: string): unknown {
    if (typeof value === 'string') {
      const head = NUMBER_HEAD.exec(value);
      if (!head) return this.text(value, key);
      if (BLOCK_PREFIXED.has(key)) {
        const block = blockAfter(Number(head[1]), this.r);
        return block === undefined ? undefined : `${block}${value.slice(head[1]!.length)}`;
      }
      if (NOT_BLOCKS.has(key) || Number(head[1]) < this.r.cut) return value;
      this.unknown = key;
      return undefined;
    }
    if (typeof value !== 'number') return value;
    if (BY_BLOCK.has(key)) return value < 0 || !Number.isInteger(value) ? value : blockAfter(value, this.r);
    if (BY_LEVER.has(key)) return leverAfter(value, this.r);
    if (NOT_BLOCKS.has(key) || value < this.r.cut || !Number.isInteger(value)) return value;
    this.unknown = key;
    return undefined;
  }
}

// What the build before made of the pages a pass takes after such an edit.
// A made page names a content block under `contentIndex` and the blocks a
// pass made by their names (`id`, `childIds`), and nowhere else: the check
// of the rejoin (`__postextVerifyRejoin`) compares each page the pass
// before placed, read this way, with the page this pass places.

type Holder = Record<string | number, unknown>;

/** Where a page or a block holds block numbers, found once. */
interface NumberIndex {
  blocks: Holder[];
  names: [holder: Holder, key: string | number][];
}

const numberIndexes = new WeakMap<object, NumberIndex>();

function numberIndexOf(value: object): NumberIndex {
  let index = numberIndexes.get(value);
  if (index) return index;
  index = { blocks: [], names: [] };
  const seen = new Set<object>();
  const walk = (v: unknown, named: boolean): void => {
    if (typeof v !== 'object' || v === null || seen.has(v)) return;
    seen.add(v);
    if (Array.isArray(v)) {
      for (let i = 0; i < v.length; i++) {
        const item: unknown = v[i];
        if (typeof item === 'string') {
          if (named) index!.names.push([v as unknown as Holder, i]);
        } else walk(item, named);
      }
      return;
    }
    const proto = Object.getPrototypeOf(v) as unknown;
    if (proto !== Object.prototype && proto !== null) return;
    const object = v as Holder;
    for (const key in object) {
      if (key === 'segments' || SOURCE_KEYS.has(key)) continue;
      const member = object[key];
      if (typeof member === 'string') {
        if (NAME_KEYS.has(key)) index!.names.push([object, key]);
      } else if (typeof member === 'number') {
        if (key === 'contentIndex') index!.blocks.push(object);
      } else walk(member, NAME_KEYS.has(key));
    }
  };
  walk(value, false);
  numberIndexes.set(value, index);
  return index;
}

/** Whether every number `objects` (made pages, made blocks) hold can be
 *  told now: none is of a block the edit changed. */
export function canRenumber(objects: readonly object[], r: Renumber): boolean {
  for (const object of objects) {
    const index = numberIndexOf(object);
    for (const holder of index.blocks) {
      const n = holder.contentIndex as number;
      if (n >= r.cut && n < r.tail) return false;
    }
    for (const [holder, key] of index.names) if (idAfter(holder[key] as string, r) === undefined) return false;
  }
  return true;
}

/** Pages and blocks given other numbers, and what they held before. */
export interface Renumbered {
  objects: readonly object[];
  move: Move;
  undo: [holder: Holder, key: string | number, was: unknown][];
}

/** Give `objects` (made pages, made blocks: {@link canRenumber}) the
 *  numbers of now, in place, and note it against each for the host that
 *  holds a copy (`movesMadeOn`). */
export function renumberMade(objects: readonly object[], r: Renumber): Renumbered {
  const undo: Renumbered['undo'] = [];
  // A block is reached from its page and from the document's list: each
  // of its numbers is told once.
  const seen = new Set<Holder>();
  const named = new Map<Holder, Set<string | number>>();
  const move: Move = { at: 0, delta: 0, blocks: r };
  for (const object of objects) {
    const index = numberIndexOf(object);
    for (const holder of index.blocks) {
      if (seen.has(holder)) continue;
      seen.add(holder);
      const n = holder.contentIndex as number;
      if (n < r.tail || r.shift === 0) continue;
      undo.push([holder, 'contentIndex', n]);
      holder.contentIndex = n + r.shift;
    }
    for (const [holder, key] of index.names) {
      let keys = named.get(holder);
      if (!keys) named.set(holder, (keys = new Set()));
      if (keys.has(key)) continue;
      keys.add(key);
      const was = holder[key] as string;
      const now = idAfter(was, r);
      if (now === undefined || now === was) continue;
      undo.push([holder, key, was]);
      holder[key] = now;
    }
    noteMove(object, move);
  }
  return { objects, move, undo };
}

/** The builds that gave `list` other numbers did not end: the numbers
 *  they had, and nothing told the host. False when one of them was frozen
 *  since (the checks freeze the pages a pass takes, `__postextGuardTaken`)
 *  and nothing was put back: the pages of the build before are then not
 *  what that build made, and no later build may start from them. */
export function undoRenumbering(list: readonly Renumbered[]): boolean {
  for (const { undo } of list) for (const [holder] of undo) if (Object.isFrozen(holder)) return false;
  for (let i = list.length - 1; i >= 0; i--) {
    const { objects, move, undo } = list[i]!;
    for (let j = undo.length - 1; j >= 0; j--) undo[j]![0][undo[j]![1]] = undo[j]![2];
    for (const object of objects) forgetMove(object, move);
  }
  return true;
}

/** Give everything under `value` (a page, a block, as a host holds its
 *  copy) the numbers of now, in place. `seen`: one set for everything one
 *  edit renumbers. */
export function renumberCopy(value: unknown, r: Renumber, seen: Set<object>, named = false): void {
  if (typeof value !== 'object' || value === null || seen.has(value)) return;
  seen.add(value);
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      const item: unknown = value[i];
      if (typeof item === 'string') {
        if (named) value[i] = idAfter(item, r) ?? item;
      } else renumberCopy(item, r, seen, named);
    }
    return;
  }
  const object = value as Holder;
  for (const key in object) {
    if (key === 'segments' || SOURCE_KEYS.has(key)) continue;
    const member = object[key];
    if (typeof member === 'string') {
      if (NAME_KEYS.has(key)) object[key] = idAfter(member, r) ?? member;
    } else if (typeof member === 'number') {
      if (key === 'contentIndex' && member >= r.tail) object[key] = member + r.shift;
    } else renumberCopy(member, r, seen, NAME_KEYS.has(key));
  }
}

/**
 * Whether `now` (a page this pass placed) is `was` (the page the pass
 * before placed there) read in the numbers of now, its places in the
 * source moved by the edit: where the two first differ, or nothing. For
 * the check of a rejoin. `setup`: an object of a setup, left alone.
 */
export function differsRenumbered(now: unknown, was: unknown, r: Renumber | undefined, at: number, delta: number, setup: (value: object) => boolean): string | undefined {
  const seen = new Set<object>();
  const walk = (a: unknown, b: unknown, key: string, source: boolean, path: string): string | undefined => {
    if (typeof b !== 'object' || b === null) {
      if (typeof b === 'number') {
        if (source) return Object.is(a, b >= at ? b + delta : b) ? undefined : path;
        return Object.is(a, r && key === 'contentIndex' ? blockAfter(b, r) : b) ? undefined : path;
      }
      return a === (r && typeof b === 'string' && NAME_KEYS.has(key) ? idAfter(b, r) : b) ? undefined : path;
    }
    if (typeof a !== 'object' || a === null) return path;
    if (a === b || seen.has(b) || setup(b) || setup(a)) return undefined;
    seen.add(b);
    if (Array.isArray(b)) {
      if (!Array.isArray(a) || a.length !== b.length) return `${path}.length`;
      for (let i = 0; i < b.length; i++) {
        const d = walk(a[i], b[i], key, source, `${path}.${i}`);
        if (d) return d;
      }
      return undefined;
    }
    const proto = Object.getPrototypeOf(b) as unknown;
    if (proto !== Object.prototype && proto !== null) return undefined;
    const x = a as Holder;
    const y = b as Holder;
    for (const k in y) {
      if (k === 'segments') continue;
      const d = walk(x[k], y[k], k, source || SOURCE_KEYS.has(k), `${path}.${k}`);
      if (d) return d;
    }
    for (const k in x) if (!(k in y) && x[k] !== undefined) return `${path}.${k}`;
    return undefined;
  };
  return walk(now, was, '', false, 'page');
}
