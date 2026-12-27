// The embedding levels of a paragraph's runs, for its bidi isolates.

import { bidiClassOf } from 'postext';
import type { InlineItem } from '../model.js';

/** The level the first strong letter of `text` asks for over a paragraph
 *  at level `base`: the lowest odd level from `base` for a right-to-left
 *  letter (UAX #9 classes R, AL), the lowest even one for a left-to-right
 *  letter (L); undefined when it has none (spaces, digits, punctuation). */
function strongLevel(text: string, base: number): number | undefined {
  for (const ch of text) {
    const cls = bidiClassOf(ch.codePointAt(0)!);
    if (cls === 'L') return base % 2 === 0 ? base : base + 1;
    if (cls === 'R' || cls === 'AL') return base % 2 === 1 ? base : base + 1;
  }
  return undefined;
}

/** Whether `items` hold a letter of either direction. */
export function hasStrong(items: readonly InlineItem[]): boolean {
  return items.some((i) => i.t === 'raw' || (i.t === 'text' && strongLevel(i.text, 0) !== undefined));
}

/**
 * The embedding level of every item of a paragraph whose own level is
 * `base` (0 left to right, 1 right to left), or undefined when none rises
 * above it (every left-to-right paragraph of a left-to-right book, every
 * Arabic one with no Latin or digit run). The levels are the engine's
 * (`InlineItem.lvl`), as it resolved the paragraph with the author's
 * isolates (`:ltr[…]`, `:rtl[…]`). An item without one — a line with no
 * right-to-left run, a heading set from its source title, the space
 * that joins two lines — takes the level its first strong letter asks
 * for, and a neutral one (a space, a page start, an anchor, digits) the
 * lower of its neighbours' when both rise above `base`, else `base`: as
 * UAX #9 resolves a neutral between two runs of one direction (N1).
 */
export function bidiLevels(items: readonly InlineItem[], base: number): number[] | undefined {
  const known: (number | undefined)[] = items.map((item) => {
    const lvl = item.t === 'text' || item.t === 'raw' ? item.lvl : undefined;
    // Below the paragraph's level: a segment the engine gave no level of
    // its own (a verse gap, an inserted mark).
    if (lvl !== undefined && lvl >= base) return lvl;
    return item.t === 'text' ? strongLevel(item.text, base) : undefined;
  });
  if (!known.some((l) => l !== undefined && l > base)) return undefined;
  // The nearest known level after each item.
  const after = new Array<number | undefined>(items.length);
  for (let i = items.length - 1, next: number | undefined; i >= 0; i--) {
    after[i] = next;
    if (known[i] !== undefined) next = known[i];
  }
  const out = new Array<number>(items.length);
  let prev: number | undefined;
  for (let i = 0; i < items.length; i++) {
    const own = known[i];
    if (own !== undefined) {
      out[i] = prev = own;
      continue;
    }
    const next = after[i];
    out[i] = prev !== undefined && next !== undefined ? Math.max(base, Math.min(prev, next)) : base;
  }
  return out;
}
