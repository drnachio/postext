/**
 * The empty parts of an exercise in the editing layout (#1863).
 *
 * Enter inside an exercise leaves a part with no words: a paragraph of the
 * statement, an option, a pair or a side of one, a word of the bank. Print
 * gives such a part no place. The editing layout sets each where its words
 * will be typed, as a run with no letters mapped to that offset: an empty
 * run with a `place` in a text a box draws, a chip of no width elsewhere.
 */
import type { ContentBlock } from '../parse/index.js';
import { BREAK_PLACEHOLDER, PLACE_CHIP_STYLE } from '../parse/inlineFormatting.js';
import { EMPTY_RUN, chipRun, emptyAt, itemPlace, joinRuns, runOf, sliceRun, trimRun, typedEnd, typedRun, type Run } from './text.js';

/** The place of an empty part in a paragraph: a chip of no width and no
 *  words, mapped to where its words are typed, that a caret stands at. */
export function placeRun(at: number): Run {
  return chipRun(PLACE_CHIP_STYLE, EMPTY_RUN, at, { sourceOffsets: [] });
}

/** The words of an option, a statement or an item to order: the text of
 *  `block` with the spaces typed after it (#1860), or, in the editing
 *  layout, `place` of where its words go when it has none. */
export function itemRun(text: Run, block: ContentBlock, editing: boolean, place: (at: number) => Run): Run {
  const run = typedRun(text, block);
  return run.text === '' && editing ? place(itemPlace(block)) : run;
}

/** A side of a pair as it is set: in the editing layout, the place of its
 *  words when it has none. `drawn`: set in a box's design, which takes the
 *  empty run with its place; elsewhere `place` sets it. */
export function sideRun(run: Run, drawn: boolean, editing: boolean, place: (at: number) => Run): Run {
  if (editing && !drawn) return opened(run, place);
  if (run.text !== '' || run.place === undefined || !editing) return run;
  return drawn ? emptyAt(run.place) : place(run.place);
}

/** A side set in a row of text in the editing layout: the place of its
 *  words when it has none, and before a forced break that opens it the
 *  place of the break (#1877). The row's line ends there, after what the
 *  engine sets before the side, and the caret before the break stands on
 *  it. */
function opened(run: Run, place: (at: number) => Run): Run {
  if (run.text === '' && run.place !== undefined) return place(run.place);
  if (!run.text.startsWith(BREAK_PLACEHOLDER)) return run;
  // The place takes the break's offset and the break the next one, of its
  // second backslash: a caret walks characters with offsets of their own.
  const at = run.sourceMap[0]!;
  return joinRuns(place(at), { ...sliceRun(run, 0, 1), sourceMap: [at + 1] }, sliceRun(run, 1));
}

/** The left column of a match in the editing layout (#1877): `lefts` from
 *  the first row, then the items with no arrow yet, `open`, each on a row
 *  of its own after the `rows` of the two columns. */
export function openRows(lefts: readonly Run[], rows: number, open: readonly Run[]): Run[] {
  const column = [...lefts];
  open.forEach((run, j) => (column[rows + j] = run));
  return column;
}

/** A right side of a pair set in a row of text, in the editing layout
 *  (#1877): the line a forced break in it opens starts at `tab`, the stop
 *  of the right column, mapped to the character after the break's (a
 *  caret walks characters with offsets of their own). A break that opens
 *  the side leaves its place on the row's line first. A break at the
 *  side's end opens its empty line at the row's start, as every final
 *  break does (#1867). */
export function breaksInColumn(run: Run, tab: (at: number) => Run): Run {
  run = opened(run, placeRun);
  const parts: Run[] = [];
  let from = 0;
  for (let i = run.text.indexOf(BREAK_PLACEHOLDER); i !== -1 && i + 1 < run.text.length; i = run.text.indexOf(BREAK_PLACEHOLDER, i + 1)) {
    parts.push(sliceRun(run, from, i + 1), tab(run.sourceMap[i]! + 1));
    from = i + 1;
  }
  return parts.length === 0 ? run : joinRuns(...parts, sliceRun(run, from));
}

/** An empty word of a bank: where its words are typed, and the index of
 *  the word of a `::bank` line written before it (-1: none). */
export interface EmptyWord {
  after: number;
  at: number;
}

/**
 * The words of the `::bank` lines `banks`, pushed onto `words`. In the
 * editing layout a word with nothing written (`margin |  | column`) is an
 * empty word, after the word written before it. `typed`: the spaces typed
 * after each line's last word (#1860), which an empty last word holds
 * instead. `at`: the exercise's offset, for a bank with no character.
 */
export function readBankLines(blocks: readonly ContentBlock[], banks: readonly number[], words: Run[], editing: boolean, at: number): { empty: EmptyWord[]; typed: Run[] } {
  const empty: EmptyWord[] = [];
  const typed: Run[] = [];
  let before = -1;
  for (const k of banks) {
    const b = blocks[k]!;
    if (!b.text.trim()) {
      typed.push(typedEnd(b));
      continue;
    }
    const run = runOf(b);
    let last = 0;
    let emptyLast = false;
    for (let j = 0; j <= run.text.length; j++) {
      if (j < run.text.length && run.text[j] !== '|') continue;
      const w = trimRun(sliceRun(run, last, j));
      if (w.text) before = words.push(w) - 1;
      else if (editing) empty.push({ after: before, at: emptyWordAt(run, last, j, at) });
      emptyLast = !w.text;
      last = j + 1;
    }
    if (!(editing && emptyLast)) typed.push(typedEnd(b));
  }
  return { empty, typed };
}

/** Where the words of an empty word of a bank are typed: after the space
 *  that follows the bar before it (`margin | ` + the word), or right after
 *  the bar. `[from, to)`: what the bank's `run` holds between the two bars,
 *  or between a bar and an end. */
function emptyWordAt(run: Run, from: number, to: number, at: number): number {
  const map = run.sourceMap;
  if (from < to) return map[from]! + (run.text[from] === ' ' ? 1 : 0);
  // Nothing between them: at the bar after, or just past the last
  // character before the bank's end.
  return map[from] ?? (map.length > 0 ? map[map.length - 1]! + 1 : at);
}

/** The chips of a bank in `order`, each empty word after the word written
 *  before it (the ones after none first), `separator` between them. */
export function bankChips(order: readonly number[], empty: readonly EmptyWord[], chipOf: (k: number, pos: number) => Run, emptyChip: (at: number) => Run, separator: () => Run): Run[] {
  const parts: Run[] = [];
  const chip = (run: Run): void => {
    if (parts.length > 0) parts.push(separator());
    parts.push(run);
  };
  const emptyAfter = (k: number): void => {
    for (const e of empty) if (e.after === k) chip(emptyChip(e.at));
  };
  emptyAfter(-1);
  for (let pos = 0; pos < order.length; pos++) {
    const k = order[pos]!;
    chip(chipOf(k, pos));
    emptyAfter(k);
  }
  return parts;
}
