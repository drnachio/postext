// Where a pass over edited content rejoins the pass before it (#1639).
//
// A pass that started from a checkpoint before an edit places the pages
// the edit changed. Most edits change a page or two: after them the pass
// is where the pass before was at the same block, and from there on it
// would do what that pass did. `tapeRejoins` says when: the live tape
// against the checkpoint the pass before left at that block.
//
// The two are in the same state when everything on the tape is equal,
// but for two things. The places in the source after the edit are moved
// by its length. And the closed pages are not looked into: the pages the
// edit changed are other pages now, so a closed object of the one tape is
// matched with the closed object that stands in its place on the other.
// Counters are compared as they are: a paragraph the edit made break
// into one block more has moved every block number after it, and the two
// passes do not rejoin. But when the edit itself made a block or took one
// (Enter, the key that joins two paragraphs, #1824): then every number
// of the pass before is read as the number its block has now
// (`passRenumber.ts`).

import { SOURCE_KEYS } from './passMade.js';
import { SetupRef, type PassTape, type TapeImage } from './passTape.js';
import { bothSpent, keptByBlockText, sameUnordered, type Renumbering } from './passRenumber.js';

type Plain = Record<string, unknown>;

/** Every item of `list` is a number, a string or nothing. */
const flat = (list: readonly unknown[]): boolean => {
  for (const item of list) if (typeof item === 'object' && item !== null) return false;
  return true;
};

/** How the list of the blocks made stands in the two passes when the edit
 *  changed how many there are: the live list is `live` long, the last
 *  `tail` of each are the same blocks, one for one. */
export interface DocBlocks {
  live: number;
  old: number;
  tail: number;
}

/**
 * Whether the live `tape` is in the state `image` holds (a checkpoint of
 * the pass before, taken before the same block), the text having become
 * `delta` longer at `at` since. Returns the closed objects of the image
 * with the live closed object in the place of each; when the two states
 * differ, where the first difference is (for the benchmarks). `renumber`:
 * the numbers of the image are those of other blocks now; `docBlocks` is
 * then filled with how the two lists of blocks stand. `next`: the block
 * each of the two passes is about to place (`bothSpent`).
 */
export function tapeRejoins(tape: PassTape, image: TapeImage, at: number, delta: number, renumber?: Renumbering, docBlocks?: DocBlocks, next?: { live: number; old: number }): Map<object, object> | string {
  const names = tape.names;
  if (!names || image.opaque) return 'the checkpoint cannot be read by another pass';
  const { bindings, variables, tables, kept } = tape.parts();
  const closed = new Map<object, object>();
  const open = new Map<object, object>();
  const sideOf = new Map<object, { table: string; value: unknown }[]>();
  for (const entry of image.side) {
    const list = sideOf.get(entry.key);
    if (list) list.push(entry);
    else sideOf.set(entry.key, [entry]);
  }

  /** Where the walk is, for the report of a difference. */
  const path: string[] = [];
  let differs = '';
  const no = (): false => {
    if (!differs) differs = path.join('.');
    return false;
  };
  /** The collection of whole numbers that stopped it, not known to be of
   *  blocks or not. */
  const unknown = (): string => (renumber?.unknown ? `(${renumber.unknown} is not known) ` : '');

  /** The list of the blocks made, in the image of the pass before. */
  const oldBlocks = renumber ? (image.bindings.get('pass.doc') as { blocks?: unknown } | undefined)?.blocks : undefined;
  /** That list against the live one, from their ends: a block the pass
   *  was still setting must be equal in both; a closed one stands for the
   *  closed one of the same name, while there is one. */
  const sameBlockLists = (live: unknown[], old: unknown[]): boolean => {
    let tail = 0;
    while (tail < live.length && tail < old.length) {
      const a = live[live.length - 1 - tail] as { id?: unknown };
      const b = old[old.length - 1 - tail] as { id?: unknown };
      if (a === b) break;
      const frozen = Object.isFrozen(b);
      if (frozen !== Object.isFrozen(a)) break;
      if (!frozen) {
        path.push(String(old.length - 1 - tail));
        if (!same(a, b, false, false, 'blocks')) return no();
        path.pop();
      } else {
        if (typeof b.id !== 'string' || renumber!.text(b.id, 'id') !== a.id) break;
        const paired = closed.get(b);
        if (paired !== undefined && paired !== a) break;
        closed.set(b, a);
      }
      tail++;
    }
    if (docBlocks) Object.assign(docBlocks, { live: live.length, old: old.length, tail });
    let head = 0;
    while (head < live.length - tail && head < old.length - tail && live[head] === old[head]) head++;
    renumber!.listHead = head;
    renumber!.listFrom = old.length - tail;
    renumber!.listShift = live.length - old.length;
    return true;
  };

  /** `source`: under a member that holds places in the source. `word`: a
   *  word of a line, read whole even where a test has frozen it. `key`:
   *  the member (or the collection of the tape) the two stand under. */
  const same = (live: unknown, old: unknown, source: boolean, word: boolean, key: string): boolean => {
    if (old instanceof SetupRef) return typeof live === 'object' && live !== null && names.idOf(live) === old.id;
    if (typeof old !== 'object' || old === null) {
      if (renumber && !source && !word) {
        if (typeof old === 'number') return live !== undefined && (Object.is(live, renumber.leaf(old, key)) || (next !== undefined && bothSpent(live, old, key, next)));
        if (typeof old === 'string') return live !== undefined && live === renumber.text(old, key);
      }
      if (Object.is(live, old)) return true;
      if (next && typeof old === 'number' && bothSpent(live, old, key, next)) return true;
      return source && typeof old === 'number' && delta !== 0 && old >= at && live === old + delta;
    }
    if (typeof live !== 'object' || live === null || kept.has(live)) return false;
    if (old === oldBlocks && Array.isArray(live)) return sameBlockLists(live, old as unknown[]);
    // A list of numbers or strings (a line's visual order, its places in
    // the source) is read by value: one shared with the measurement cache
    // may have been frozen by a page closed after the image was taken, or
    // copied by it, and its identity says nothing (#1660).
    if (!word && Array.isArray(old) && Array.isArray(live) && flat(old)) {
      if (live.length !== old.length) return false;
      for (let i = 0; i < old.length; i++) {
        const l = live[i] as unknown;
        if (typeof l === 'object' && l !== null) return false;
        if (renumber && !source) {
          if (!same(l, old[i], false, false, key)) return false;
        } else if (!Object.is(l, old[i]) && !(source && typeof old[i] === 'number' && delta !== 0 && (old[i] as number) >= at && l === (old[i] as number) + delta)) return false;
      }
      return true;
    }
    const frozen = Object.isFrozen(old);
    if (!word) {
      if (frozen !== Object.isFrozen(live)) return false;
      if (frozen) {
        const paired = closed.get(old);
        if (paired !== undefined) return paired === live;
        closed.set(old, live);
        return true;
      }
    }
    const paired = open.get(old);
    if (paired !== undefined) return paired === live;
    open.set(old, live);
    if (Array.isArray(old)) {
      if (!Array.isArray(live) || live.length !== old.length) return false;
      for (let i = 0; i < old.length; i++) {
        path.push(String(i));
        if (!same(live[i], old[i], source, word, key)) return no();
        path.pop();
      }
    } else if (old instanceof Map) {
      if (!(live instanceof Map)) return false;
      if (keptByBlockText(key)) return (renumber ? renumber.sameByBlockText(live, old) : sameUnordered(live, old)) || no();
      if (live.size !== old.size) return false;
      const entries = live.entries();
      for (const [k, v] of old) {
        const [lk, lv] = entries.next().value as [unknown, unknown];
        if (renumber && typeof k !== 'object' ? k !== undefined && !Object.is(lk, renumber.entry(k, key)) : !same(lk, k, false, false, key)) return no();
        if (!same(lv, v, source, false, key)) return no();
      }
    } else if (old instanceof Set) {
      if (!(live instanceof Set) || live.size !== old.size) return false;
      const items = live.values();
      for (const item of old) {
        const l = items.next().value as unknown;
        if (renumber && typeof item !== 'object' ? item !== undefined && !Object.is(l, renumber.entry(item, key)) : !same(l, item, false, false, key)) return no();
      }
    } else {
      const proto = Object.getPrototypeOf(old) as unknown;
      if ((proto !== Object.prototype && proto !== null) || Object.getPrototypeOf(live) !== proto) return live === old;
      const a = live as Plain;
      const b = old as Plain;
      for (const key in b) {
        const inSource = source || SOURCE_KEYS.has(key);
        path.push(key);
        if (!same(a[key], b[key], inSource, key === 'segments', key)) return no();
        path.pop();
      }
      for (const key in a) if (!(key in b) && a[key] !== undefined) return no();
    }
    if (word) return true;
    // What the side tables hold of the two objects.
    const entries = sideOf.get(old);
    for (const { name, table } of tables) {
      const entry = entries?.find((e) => e.table === name);
      if (table.has(live) !== (entry !== undefined)) return false;
      if (entry && table instanceof WeakMap && !same(table.get(live), entry.value, false, false, name.slice(name.indexOf('.') + 1))) return false;
    }
    return true;
  };

  for (const [name, value] of bindings) {
    path.length = 0;
    path.push(name);
    if (!image.bindings.has(name) || !same(value, image.bindings.get(name), false, false, name.slice(name.indexOf('.') + 1))) return unknown() + (differs || name);
  }
  for (const [name, v] of variables) {
    if (!same(v.get(), image.variables.get(name), false, false, name.slice(name.indexOf('.') + 1))) return unknown() + name;
  }
  return closed;
}

/** Every object of `values` (pages), the words of their lines apart. */
export function objectsOf(values: readonly unknown[]): Set<object> {
  const out = new Set<object>();
  const walk = (value: unknown): void => {
    if (typeof value !== 'object' || value === null || out.has(value)) return;
    const array = Array.isArray(value);
    if (!array) {
      const proto = Object.getPrototypeOf(value) as unknown;
      if (proto !== Object.prototype && proto !== null) return;
    }
    out.add(value);
    if (array) for (const item of value as unknown[]) walk(item);
    else for (const key in value) if (key !== 'segments') walk((value as Plain)[key]);
  };
  for (const value of values) walk(value);
  return out;
}
