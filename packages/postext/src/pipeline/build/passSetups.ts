// The setups of two passes compared (#1639): whether a pass over edited
// content may start from a checkpoint of the pass before it, and the
// numbers its checkpoints name the objects of a setup by.
import { SOURCE_KEYS } from './passMade.js';
import { ALL_OF_IT, HintGroupRead, groupHint, type SetupNames } from './passTape.js';
import { blockAfter, idAfter, leverAfter, leverBlock, type Renumber } from './passRenumber.js';

/** What a pass leaves of its setup for the next build's comparison. */
export interface PassSetup {
  roots: Record<string, unknown>;
  /** The text the blocks were read from. */
  body: string;
  /** Whether an object is on the pass's tape (state, not setup). */
  tracks: (value: object) => boolean;
  /** The reads of the hints the pass made, in order. */
  hintReads: [member: string, key: unknown][];
}

/** Members of a setup the comparison leaves alone: the text itself and
 *  its parse (the blocks made from it are compared one by one). */
const TEXT_KEYS = new Set(['markdown', 'markdownBody', 'parsedBody']);

/** A box's attribute that names the heading its dropped capital follows,
 *  by the heading's place written as text (`composed/wrap.ts`). */
const CAP_HEADING = '__capHeading';

/** Members of a setup that hold places in the source, every number under
 *  them one (#1847): those of a layout ({@link SOURCE_KEYS}), and those
 *  of the parse that no page holds: the character an index mark or an
 *  anchor is attached to (`IndexMark.anchor`), the ranges of inline code
 *  (`ContentBlock.inlineCode`), the lines of a listing
 *  (`CodeBlockInfo.lineStarts`), the text of a figure's label
 *  (`FigureLabel.textStart`), the value of a block's `slot`, the
 *  heading a box's dropped capital follows (`__capHeading`), and the
 *  parts of a comic page or strip as written (#1866: `ComicPageSource`,
 *  its panels' `::panel` lines and its script lines' keys and
 *  attributes). */
const PLACE_KEYS: ReadonlySet<string> = new Set([
  ...SOURCE_KEYS, 'anchor', 'inlineCode', 'lineStarts', 'textStart', 'textEnd', 'slot', CAP_HEADING,
  'attrsStart', 'attrsEnd', 'lineStart', 'lineEnd', 'keyStart', 'keyEnd',
]);

/** Members that hold a source range (`ComicSourceRange`, #1866), or a
 *  list of them: the body of a text panel (`ComicPanelSource.text`) and
 *  the text written before a comic's first panel (`stray`). Only a range
 *  under them holds places: `text` is the text of a block too. */
const RANGE_KEYS: ReadonlySet<string> = new Set(['text', 'stray']);

/** Members that hold a helper made from the members beside it, compared
 *  through them (#1866): the story a block stands in of a composed page or
 *  a comic's text panels (`PlannedComposedPage.storyAt`, over `stories`). */
const HELPER_KEYS: ReadonlySet<string> = new Set(['storyAt']);

/** Whether `value` is a source range: a start and an end, nothing more. */
function isRange(value: Record<string, unknown>): boolean {
  let keys = 0;
  for (const name in value) {
    if ((name !== 'start' && name !== 'end') || typeof value[name] !== 'number') return false;
    keys++;
  }
  return keys === 2;
}

/** The place in the source `value` holds under `key`, if any. */
function placeOf(value: unknown, key: string): number | undefined {
  if (typeof value === 'number') return value;
  return key === CAP_HEADING && typeof value === 'string' && /^\d+$/.test(value) ? Number(value) : undefined;
}

/** The numbers of the objects of a pass's setups, build after build. */
export class Names implements SetupNames {
  private readonly ids = new WeakMap<object, number>();
  private objects = new Map<number, object>();
  private next = 0;

  idOf(value: object): number | undefined {
    return this.ids.get(value);
  }

  byId(id: number): object | undefined {
    return this.objects.get(id);
  }

  name(value: object): number {
    let id = this.ids.get(value);
    if (id === undefined) {
      id = this.next++;
      this.ids.set(value, id);
      this.objects.set(id, value);
    }
    return id;
  }

  /** A new setup takes the numbers of the one before: each object of
   *  `pairs` its predecessor's. What the new setup has no pair for (what a
   *  changed block holds) is forgotten with the old setup. */
  succeed(pairs: ReadonlyMap<object, object>): void {
    const objects = new Map<number, object>();
    // Objects are named when a checkpoint holds them: most of the pairs
    // have no number, and the named ones are looked up instead (#1637).
    for (const [id, before] of this.objects) {
      const now = pairs.get(before);
      if (now === undefined) continue;
      this.ids.set(now, id);
      objects.set(id, now);
    }
    this.objects = objects;
  }
}

export interface Pairing {
  /** First place of the text that differs, and by how much its length. */
  at: number;
  delta: number;
  pairs: Map<object, object>;
  /** Content blocks that differ, by index (in the setup before). */
  changed: number[];
  tracksBefore: (value: object) => boolean;
  tracksNow: (value: object) => boolean;
  /** How many blocks more the setup has now (#1813). When it is not 0,
   *  the blocks before `cut` pair by their number, and those from `tail`
   *  on (numbered as before) with the blocks `shift` places further;
   *  between the two is what the edit changed. */
  shift: number;
  cut: number;
  tail: number;
  /** The blocks each setup has. */
  counts: readonly [before: number, now: number];
  /** While one block is tried against another: what was paired, to undo. */
  log?: object[];
}

/** Members that hold the number of a content block (#1813): where a box,
 *  a part or a section starts and ends, the block a float is first
 *  referred to in. Compared as numbers when the two setups have as many
 *  blocks; else by the block they name. */
const BLOCK_KEYS: ReadonlySet<string> = new Set([
  'startIdx', 'endIdx', 'firstBlockIdx', 'blockIdx', 'headingIdx', 'fenceIdx', 'openIdx', 'closeIdx', 'markerIdx', 'groupIdx', 'contentIndex', 'lastBlock',
  'startContentIndex',
]);

/** Members kept by block (#1813): a list with an entry for each block,
 *  or a map whose keys are block numbers. */
const BY_BLOCK: ReadonlySet<string> = new Set([
  'byBlock', 'byStart', 'byEnd', 'calloutPlan', 'floatsByFirstBlock', 'headingPrefixes', 'headingNumbers', 'chapterNumberByBlock',
  'composedPlans', 'comicTextPlans', 'paragraphContainers', 'dropCapTable', 'blocks',
]);

/** Whether `now` names, among the blocks now, the block `before` named. */
function sameBlock(before: number, now: unknown, p: Pairing): boolean {
  if (before < p.cut) return now === before;
  if (before >= p.tail) return now === before + p.shift;
  // A block the edit changed: the block at its place counted from the
  // first that changed, while there is one, or from the last (the block a
  // chapter ends with, when the edit is in its last paragraph).
  return (now === before && before < p.tail + p.shift) || (now === before + p.shift && now >= p.cut);
}

/** The number the block `index` (of the setup before) has now; undefined
 *  for a block the edit changed that has none at its place. */
function blockNow(index: number, p: Pairing): number | undefined {
  if (index < p.cut) return index;
  if (index >= p.tail) return index + p.shift;
  return index < p.tail + p.shift ? index : undefined;
}

/** A map by block number, or a list with an entry for each block: the
 *  entries of the blocks that pair must be equal. An entry of a block the
 *  edit changed is compared when both have one at its place. */
function sameByBlock(before: unknown[] | Map<unknown, unknown>, other: unknown[] | Map<unknown, unknown>, key: string, p: Pairing): boolean {
  if (Array.isArray(before)) {
    const now = other as unknown[];
    for (let i = 0; i < before.length; i++) {
      const j = blockNow(i, p);
      if (j !== undefined && !same(before[i], now[j], key, p)) return false;
    }
    return true;
  }
  const now = other as Map<unknown, unknown>;
  let paired = 0;
  for (const [k, v] of before) {
    if (typeof k !== 'number' || !Number.isInteger(k) || k < 0) return false;
    const j = blockNow(k, p);
    const changed = k >= p.cut && k < p.tail;
    if (j === undefined || (changed && !now.has(j))) continue;
    if (!now.has(j) || !same(v, now.get(j), key, p)) return false;
    if (!changed) paired++;
  }
  // Nothing more now, outside what the edit changed.
  let outside = 0;
  for (const k of now.keys()) {
    if (typeof k !== 'number') return false;
    if (k < p.cut || k >= p.tail + p.shift) outside++;
  }
  return outside === paired;
}

/** Whether `before` and `now` are equal for a layout: the same data, the
 *  places in the source after the edit moved by its length. Pairs the
 *  objects it finds equal. `key`: the member name they stand under. */
function same(before: unknown, now: unknown, key: string, p: Pairing): boolean {
  if (typeof before === 'function' && typeof now === 'function' && HELPER_KEYS.has(key)) return true;
  if (typeof before !== 'object' || before === null) {
    if (p.shift !== 0 && typeof before === 'number' && BLOCK_KEYS.has(key)) return sameBlock(before, now, p);
    if (Object.is(before, now)) return true;
    if (p.delta === 0 || !PLACE_KEYS.has(key)) return false;
    const a = placeOf(before, key);
    return a !== undefined && a >= p.at && placeOf(now, key) === a + p.delta;
  }
  // Objects are walked even when they are one object in both setups: the
  // pairing must hold every object the checkpoints may name.
  if (typeof now !== 'object' || now === null) return false;
  const other = now as object;
  const paired = p.pairs.get(before);
  if (paired !== undefined) return paired === other;
  const stateBefore = p.tracksBefore(before);
  if (stateBefore || p.tracksNow(other)) return stateBefore && p.tracksNow(other);
  p.pairs.set(before, other);
  p.log?.push(before);
  const byBlock = p.shift !== 0 && BY_BLOCK.has(key);
  if (Array.isArray(before)) {
    if (!Array.isArray(other)) return false;
    if (byBlock && before.length === p.counts[0] && other.length === p.counts[1]) return sameByBlock(before, other, key, p);
    if (other.length !== before.length) return false;
    const blocks = p.shift !== 0 && BLOCK_KEYS.has(key);
    // A source map holds a number per letter of its paragraph: numbers
    // are compared here, without a call each (#1637).
    const places = p.delta !== 0 && PLACE_KEYS.has(key);
    for (let i = 0; i < before.length; i++) {
      const a: unknown = before[i];
      const b: unknown = other[i];
      if (typeof a === 'number') {
        if (blocks ? sameBlock(a, b, p) : Object.is(a, b) || (places && a >= p.at && b === a + p.delta)) continue;
        return false;
      }
      if (!same(a, b, key, p)) return false;
    }
    return true;
  }
  if (before instanceof Map) {
    if (!(other instanceof Map)) return false;
    if (byBlock) return sameByBlock(before, other, key, p);
    if (other.size !== before.size) return false;
    const entries = other.entries();
    for (const [k, v] of before) {
      const [ok, ov] = entries.next().value as [unknown, unknown];
      if (!same(k, ok, '', p) || !same(v, ov, key, p)) return false;
    }
    return true;
  }
  if (before instanceof Set) {
    if (!(other instanceof Set)) return false;
    if (p.shift !== 0 && BLOCK_KEYS.has(key)) {
      // A set of block numbers: the same blocks, but for those the edit changed.
      let paired = 0;
      for (const item of before) {
        if (typeof item !== 'number') return false;
        if (item >= p.cut && item < p.tail) continue;
        if (!other.has(blockNow(item, p))) return false;
        paired++;
      }
      let outside = 0;
      for (const item of other) if (typeof item !== 'number' || item < p.cut || item >= p.tail + p.shift) outside++;
      return outside === paired;
    }
    if (other.size !== before.size) return false;
    const items = other.values();
    for (const item of before) if (!same(item, items.next().value, '', p)) return false;
    return true;
  }
  const proto = Object.getPrototypeOf(before) as unknown;
  if ((proto !== Object.prototype && proto !== null) || Object.getPrototypeOf(other) !== proto) return false;
  const a = before as Record<string, unknown>;
  const b = other as Record<string, unknown>;
  // Under a member that holds places in the source (`attrSources`: each
  // attribute's start and end) every number is one; so are the two of a
  // comic's source range.
  const places = PLACE_KEYS.has(key) || (RANGE_KEYS.has(key) && isRange(a));
  const under = places && !PLACE_KEYS.has(key) ? 'sourceStart' : key;
  for (const name in a) if (!same(a[name], b[name], places ? under : name, p)) return false;
  for (const name in b) if (!(name in a) && b[name] !== undefined) return false;
  return true;
}

/** The blocks the last comparison read, and what it found of them. */
let lastBlocks: { before: unknown[]; now: unknown[]; at: number; delta: number; changed: number[]; cut: number; tail: number; pairs: [object, object][] } | undefined;

/** Whether two lists hold the same objects, in order. */
function sameItems(a: readonly unknown[], b: readonly unknown[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

/**
 * Compare the setup of the pass before (`before`) with this pass's
 * (`now`). Undefined with the reason when they differ in more than the
 * blocks an edit changed; else the pairing, its `changed` the blocks that
 * differ. The roots are objects of named members: the text and its parse
 * are left out, a function that is a member of a root stands for itself
 * (the helpers a setup makes from what is compared here), and the content
 * blocks are compared one by one.
 */
export function pairSetups(before: PassSetup, roots: Record<string, unknown>, body: string, tracksNow: (value: object) => boolean): Pairing | string {
  let at = 0;
  const limit = Math.min(before.body.length, body.length);
  while (at < limit && before.body.charCodeAt(at) === body.charCodeAt(at)) at++;
  const p: Pairing = { at, delta: body.length - before.body.length, pairs: new Map(), changed: [], tracksBefore: before.tracks, tracksNow, shift: 0, cut: 0, tail: 0, counts: [0, 0] };
  // The content blocks first, each a zone of its own: a block that differs
  // is paired with its successor all the same, so that the lists that
  // hold it compare equal; what it holds stays unpaired.
  const blocksBefore = (before.roots.contentSetup as { contentBlocks?: unknown[] } | undefined)?.contentBlocks;
  const blocksNow = (roots.contentSetup as { contentBlocks?: unknown[] } | undefined)?.contentBlocks;
  if (!blocksBefore || !blocksNow) return 'the setup has no blocks';
  p.shift = blocksNow.length - blocksBefore.length;
  p.counts = [blocksBefore.length, blocksNow.length];
  p.cut = p.tail = blocksBefore.length;
  const known = lastBlocks !== undefined && lastBlocks.at === at && lastBlocks.delta === p.delta && sameItems(lastBlocks.before, blocksBefore) && sameItems(lastBlocks.now, blocksNow) ? lastBlocks : undefined;
  if (known) {
    // The passes of a build read the same blocks (#1637): the comparison
    // the first one made holds for the others.
    for (const [a, b] of known.pairs) p.pairs.set(a, b);
    p.changed.push(...known.changed);
    p.cut = known.cut;
    p.tail = known.tail;
  } else if (p.shift !== 0) {
    // A block more or fewer (a paragraph cut in two, two joined, #1813):
    // the blocks before the edit pair by their number, the blocks after it
    // from the end. A block tried against one that is not its successor
    // leaves no pair.
    const tried = (a: object, b: object): boolean => {
      p.log = [];
      const equal = same(a, b, '', p);
      if (!equal) for (const object of p.log) p.pairs.delete(object);
      p.log = undefined;
      return equal;
    };
    const most = Math.min(blocksBefore.length, blocksNow.length);
    let cut = 0;
    while (cut < most && tried(blocksBefore[cut] as object, blocksNow[cut] as object)) cut++;
    let after = 0;
    while (after < most - cut && tried(blocksBefore[blocksBefore.length - 1 - after] as object, blocksNow[blocksNow.length - 1 - after] as object)) after++;
    p.cut = cut;
    p.tail = blocksBefore.length - after;
    for (let i = p.cut; i < p.tail; i++) {
      p.changed.push(i);
      // Paired with the block at its place, as a block that differs is
      // when the blocks are as many: the lists that hold it compare equal.
      if (i < p.tail + p.shift) p.pairs.set(blocksBefore[i] as object, blocksNow[i] as object);
    }
    lastBlocks = { before: blocksBefore, now: blocksNow, at, delta: p.delta, changed: [...p.changed], cut: p.cut, tail: p.tail, pairs: [...p.pairs] };
  } else {
    for (let i = 0; i < blocksBefore.length; i++) {
      const a = blocksBefore[i] as object;
      const b = blocksNow[i] as object;
      if (same(a, b, '', p)) continue;
      p.changed.push(i);
      p.pairs.set(a, b);
    }
    lastBlocks = { before: blocksBefore, now: blocksNow, at, delta: p.delta, changed: [...p.changed], cut: p.cut, tail: p.tail, pairs: [...p.pairs] };
  }
  p.pairs.set(before.roots, roots);
  for (const rootName in before.roots) {
    if (rootName === 'hints') continue;
    const a = before.roots[rootName] as Record<string, unknown> | undefined;
    const b = roots[rootName] as Record<string, unknown> | undefined;
    if (a === undefined && b === undefined) continue;
    if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return `${rootName} changed`;
    p.pairs.set(a, b);
    for (const name in a) {
      if (TEXT_KEYS.has(name) || name === 'contentBlocks') continue;
      if (typeof a[name] === 'function' && typeof b[name] === 'function') continue;
      if (!same(a[name], b[name], name, p)) return `${rootName}.${name} changed`;
    }
    for (const name in b) if (!(name in a) && b[name] !== undefined) return `${rootName}.${name} is new`;
  }
  return p;
}

/** The hints kept by the key of a balancing lever, and by a block. */
const HINTS_BY_LEVER: ReadonlySet<string> = new Set(['balanceExtraPx', 'balanceLooseness', 'balanceUntracked', 'balanceLooseBudget']);
const HINTS_BY_BLOCK: ReadonlySet<string> = new Set(['bandCaps']);

/** The key the pass before asked the hint `member` for, as this pass
 *  would ask for it (#1824): a block after the edit has another number.
 *  Undefined for a block the edit changed. */
export function hintKeyAfter(member: string, key: unknown, r: Renumber): unknown {
  if (key instanceof HintGroupRead) {
    // The group is named by the block its band opens with.
    const colon = key.group.indexOf(':');
    const was = Number(key.group.slice(0, colon));
    const block = blockAfter(was, r);
    return block === undefined ? undefined : block === was ? key : new HintGroupRead(`${block}${key.group.slice(colon)}`);
  }
  // A float is named by its resource, or by the block it is made from.
  if (typeof key === 'string') return idAfter(key, r);
  if (typeof key !== 'number') return key;
  if (HINTS_BY_LEVER.has(member)) return leverAfter(key, r);
  return HINTS_BY_BLOCK.has(member) ? blockAfter(key, r) : key;
}

/** Whether a hint's value before (`a`) is the value now (`b`), a block it
 *  names read in the numbers of now. */
function sameHintValue(a: unknown, b: unknown, key: string, r: Renumber): boolean {
  if (typeof a !== 'object' || a === null) {
    if (typeof a === 'number' && BLOCK_KEYS.has(key)) return b === blockAfter(a, r);
    return Object.is(a, b);
  }
  if (typeof b !== 'object' || b === null) return false;
  if (Array.isArray(a)) return Array.isArray(b) && a.length === b.length && a.every((item, i) => sameHintValue(item, b[i], key, r));
  const x = a as Record<string, unknown>;
  const y = b as Record<string, unknown>;
  for (const name in x) if (!sameHintValue(x[name], y[name], name, r)) return false;
  for (const name in y) if (!(name in x) && y[name] !== undefined) return false;
  return true;
}

/** Whether the hint collection `member` holds now what it held before,
 *  entry for entry in the same order, read in the numbers of now. */
function sameHintsRenumbered(member: string, a: unknown, b: unknown, r: Renumber): boolean {
  if (a === undefined || b === undefined) return a === b;
  if (a instanceof Set) {
    if (!(b instanceof Set) || a.size !== b.size) return false;
    const items = b.values();
    for (const item of a) if (!Object.is(hintKeyAfter(member, item, r), items.next().value)) return false;
    return true;
  }
  if (!(a instanceof Map) || !(b instanceof Map) || a.size !== b.size) return false;
  const entries = b.entries();
  for (const [k, v] of a) {
    const [nk, nv] = entries.next().value as [unknown, unknown];
    if (!Object.is(hintKeyAfter(member, k, r), nk) || !sameHintValue(v, nv, member, r)) return false;
  }
  return true;
}

/**
 * Which of the reads the pass before made of its hints this pass's hints
 * answer the same way. `same`: how many from the first on; a checkpoint
 * taken before the first read that differs was reached under the same
 * answers, and a pass may start from it. `last`: the last read that
 * differs (-1: none); past it the pass before read only what this pass
 * would read, so a pass in the same state as that one at a checkpoint
 * taken after it goes on as that pass did, and may rejoin it there
 * (#1824: a lever on the page of the edit differs, those of the pages
 * after it do not). Pairs the hint objects found equal. A hint that is no
 * map or set (read with no note) must be equal, or none of the reads
 * counts.
 *
 * With a block more or fewer (#1813) a number names another block from
 * the first that changed on. For `same` a read that names one of those,
 * or reads a whole collection that holds one, says nothing of this pass
 * and the count stops there: the checkpoint a pass starts from holds what
 * the pass before read, in the numbers that pass had. (A lever's key that
 * is no block number is negative.) For `last` each read is asked of this
 * pass's hints by the number its block has now (#1824): the state a pass
 * rejoins in is compared in those numbers too.
 */
export function sameHintReads(before: PassSetup, hints: Record<string, unknown>, p: Pairing): { same: number; last: number } {
  const old = before.roots.hints as Record<string, unknown>;
  p.pairs.set(old, hints);
  const strict: Pairing = { ...p, delta: 0, shift: 0 };
  const moved = p.shift !== 0;
  const r: Renumber = { cut: p.cut, tail: p.tail, shift: p.shift, idCut: 0, idTail: 0, idShift: 0 };
  const none = { same: 0, last: Infinity };
  for (const member of new Set([...Object.keys(old), ...Object.keys(hints)])) {
    const a = old[member];
    const b = hints[member];
    if (a instanceof Map || a instanceof Set || b instanceof Map || b instanceof Set) {
      // A collection the pass before was not given left no read behind:
      // where that pass would have asked it is not known.
      if (a === undefined || a === null) return none;
      continue;
    }
    if (!same(a, b, member, strict)) return none;
  }
  const whole = new Map<string, boolean>();
  const wholeSame = (member: string): boolean => {
    let known = whole.get(member);
    if (known === undefined) whole.set(member, (known = moved ? sameHintsRenumbered(member, old[member], hints[member], r) : same(old[member], hints[member], member, { ...strict, pairs: new Map(p.pairs) })));
    return known;
  };
  const answered = (i: number): boolean => {
    const [member, asked] = before.hintReads[i]!;
    const a = old[member] as Map<unknown, unknown> | Set<unknown> | undefined;
    const b = hints[member] as Map<unknown, unknown> | Set<unknown> | undefined;
    if (asked === ALL_OF_IT || a === undefined || b === undefined) return wholeSame(member);
    const key = moved ? hintKeyAfter(member, asked, r) : asked;
    if (key === undefined) return false;
    if (asked instanceof HintGroupRead) {
      if (!(a instanceof Map) || !(b instanceof Map)) return false;
      const was = groupHint(member, a).get(asked.group) ?? [];
      const now = groupHint(member, b).get((key as HintGroupRead).group) ?? [];
      if (was.length !== now.length) return false;
      return was.every(([k, v], n) => (moved ? Object.is(hintKeyAfter(member, k, r), now[n]![0]) && sameHintValue(v, now[n]![1], member, r) : Object.is(k, now[n]![0]) && same(v, now[n]![1], member, strict)));
    }
    if (a.has(asked) !== b.has(key)) return false;
    return !(a instanceof Map && b instanceof Map) || (moved ? sameHintValue(a.get(asked), b.get(key), member, r) : same(a.get(asked), b.get(key), member, strict));
  };
  // The reads a checkpoint to start from may stand on: those of a block
  // before the edit, a lever of a part of one included (#1866).
  const later = (member: string, key: unknown): boolean => {
    if (typeof key !== 'number') return false;
    const block = HINTS_BY_LEVER.has(member) ? leverBlock(key) : Number.isInteger(key) && key >= 0 ? key : undefined;
    return block === undefined || block >= p.cut;
  };
  const holdsLater = (member: string, collection: Map<unknown, unknown> | Set<unknown> | undefined): boolean => {
    if (collection) for (const key of collection.keys()) if (later(member, key)) return true;
    return false;
  };
  const stands = (i: number): boolean => {
    if (!moved) return true;
    const [member, asked] = before.hintReads[i]!;
    const a = old[member] as Map<unknown, unknown> | Set<unknown> | undefined;
    const b = hints[member] as Map<unknown, unknown> | Set<unknown> | undefined;
    if (asked === ALL_OF_IT || a === undefined || b === undefined) return !holdsLater(member, a) && !holdsLater(member, b);
    if (later(member, asked)) return false;
    if (asked instanceof HintGroupRead) {
      if (later('', Number(asked.group.split(':', 1)[0]))) return false;
      const was = groupHint(member, a as Map<unknown, unknown>).get(asked.group) ?? [];
      const now = groupHint(member, b as Map<unknown, unknown>).get(asked.group) ?? [];
      return was.length === now.length && was.every(([k, v], n) => Object.is(k, now[n]![0]) && same(v, now[n]![1], member, strict));
    }
    return !(a instanceof Map && b instanceof Map) || same(a.get(asked), b.get(asked), member, strict);
  };
  let first = before.hintReads.length;
  let last = -1;
  for (let i = 0; i < before.hintReads.length; i++) {
    const answers = answered(i);
    if (first === before.hintReads.length && !(answers && stands(i))) first = i;
    if (!answers) last = i;
  }
  return { same: first, last };
}
