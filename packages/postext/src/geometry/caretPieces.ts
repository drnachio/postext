/**
 * The text a person wrote inside a paragraph the layout composed (#1812).
 *
 * An exercise sets its statement, its options and its pairs in paragraphs
 * of its own making: a number, a letter or a box the engine writes, then
 * the words of the source, in the order the exercise prints them (shuffled,
 * side by side in a row). Such a paragraph has no range of the source of
 * its own (`sourceStart` and `sourceEnd` both name the exercise), and its
 * `sourceMap` holds the engine's words at one offset and the author's at
 * theirs. The caret walks each stretch of the author's words as a
 * paragraph: a piece, with the range of its characters.
 */
import type { VDTBlock, VDTLine } from '../vdt.js';
import { blockChips, closedChips, writtenChips } from './chipText.js';
import type { CaretRun } from './caretText.js';

const ORIGIN = new WeakMap<VDTBlock, VDTBlock>();
const LINE = new WeakMap<VDTLine, VDTLine>();

/** The paragraph a piece was cut from; undefined for any other block. */
export function pieceOrigin(block: VDTBlock): VDTBlock | undefined {
  return ORIGIN.get(block);
}

/** The line of the page a piece's line is a stretch of; for a line of a
 *  text a box draws, the line of the texts beside it that stands for
 *  their row. */
export function pieceLine(line: VDTLine): VDTLine {
  return LINE.get(line) ?? line;
}

const GROUP = new WeakMap<VDTBlock, object>();

/** What holds the walked blocks set side by side with `block`: the
 *  paragraph a piece was cut from, the box that draws a text. */
export function rowGroup(block: VDTBlock): object | undefined {
  return ORIGIN.get(block) ?? GROUP.get(block);
}

/** The texts a box draws (the two columns of pairs to join) stand beside
 *  one another: the lines of `blocks` that share a height are one row. */
export function besideEachOther(blocks: readonly VDTBlock[], box: object): void {
  const rows: VDTLine[] = [];
  for (const block of blocks) {
    GROUP.set(block, box);
    for (const line of block.lines) {
      const mid = line.bbox.y + line.bbox.height / 2;
      const row = rows.find((r) => mid > r.bbox.y && mid < r.bbox.y + r.bbox.height);
      if (row) LINE.set(line, row);
      else rows.push(line);
    }
  }
}

/** Whether the layout composed `block`: it names one place of the source
 *  and maps some of its characters elsewhere. */
function isComposed(block: VDTBlock): boolean {
  const at = block.sourceStart;
  return at !== undefined && at === block.sourceEnd && !!block.sourceMap && block.sourceMap.some((o) => o !== at) && !opensOnly(block);
}

/** Whether `block` is the piece of a paragraph split over pages that
 *  holds only the empty line its final forced break opens (#1867): its
 *  range is that line's place, as a composed paragraph's is its anchor,
 *  but no character of its map is on it. */
function opensOnly(block: VDTBlock): boolean {
  const end = (block.plainPrefixLen ?? 0) + block.sourceMap!.length;
  return block.lines.every((l) => l.plainStart === end && l.plainEnd === end);
}

/**
 * The stretches of `map` that mirror the source, as `[from, to)` indices.
 * What the engine writes maps to one offset: the paragraph's own, or one
 * its characters share. A character is the author's when no neighbour
 * shares its offset; the last of a run that shares one is too when the
 * text goes on from it (a number set before a sentence takes the offset of
 * the sentence's first letter).
 */
function stretches(map: readonly number[], anchor: number): Array<[number, number]> {
  const own = (i: number): boolean => {
    const v = map[i]!;
    if (v === anchor || map[i + 1] === v) return false;
    return map[i - 1] !== v || map[i + 1] === v + 1;
  };
  const out: Array<[number, number]> = [];
  let from = -1;
  for (let i = 0; i <= map.length; i++) {
    const mine = i < map.length && own(i);
    // A stretch ends where the engine's words begin, and where the offsets
    // stop rising: two options set side by side, the later one first.
    if (from >= 0 && (!mine || map[i]! <= map[i - 1]!)) {
      out.push([from, i]);
      from = -1;
    }
    if (mine && from < 0) from = i;
  }
  return out;
}

const STRETCHES = new WeakMap<VDTBlock, Array<[number, number]>>();

/** The stretches of a composed paragraph a caret walks, as indices into
 *  its map. A chip alone that takes no caret among its letters is none:
 *  it stands for text set elsewhere (a word bank's copy of a blank's
 *  answer), and the caret of its offset stays where the sentence has it. */
function walked(block: VDTBlock): Array<[number, number]> {
  let held = STRETCHES.get(block);
  if (held) return held;
  const prefix = block.plainPrefixLen ?? 0;
  const closed = closedChips(block);
  held = stretches(block.sourceMap!, block.sourceStart!).filter(([a, b]) => !(b - a === 1 && closed.has(prefix + a)));
  STRETCHES.set(block, held);
  return held;
}

/** The offset of the source a point at index `i` of the map of `block`
 *  names when a stretch of a person's words ends there, in a paragraph the
 *  layout composed: one past its last character, where the map names what
 *  the layout writes next. Undefined anywhere else. */
export function stretchEnd(block: VDTBlock, i: number): number | undefined {
  if (i <= 0 || !isComposed(block)) return undefined;
  const all = walked(block);
  if (!all.some(([, b]) => b === i) || all.some(([a]) => a === i)) return undefined;
  const last = blockChips(block).get((block.plainPrefixLen ?? 0) + i - 1);
  return block.sourceMap![i - 1]! + (last ? last.offsets[last.offsets.length - 1]! : 1);
}

/** Whether `line` is the line a forced break that ends a stretch of a
 *  person's words opens (`ContentBlock.breakEnd`): it starts at plain `to`
 *  and the layout placed it past the break, whose offset is `brk` (empty
 *  at the end of the text, holding what the layout writes after it, as
 *  a statement's marks, elsewhere). The caller makes sure no stretch
 *  starts there. */
function isOpenedLine(line: VDTLine, to: number, brk: number): boolean {
  return line.plainStart === to && line.sourceStart !== undefined && line.sourceStart > brk;
}

/** The one place at plain `at` in a line's runs, where a line a forced
 *  break opens starts. */
function placeAt(runs: readonly CaretRun[], at: number): CaretRun[] {
  const run = runs.find((r) => r.from <= at && at <= r.to);
  if (!run) return [];
  const x = run.x(at);
  return [{ ...run, from: at, to: at, marks: [at], left: x, right: x }];
}

/** The runs of a line within `[from, to]` of the block's plain text. */
function clip(runs: readonly CaretRun[], from: number, to: number): CaretRun[] {
  const out: CaretRun[] = [];
  for (const run of runs) {
    const a = Math.max(run.from, from);
    const b = Math.min(run.to, to);
    const marks = run.marks.filter((m) => m >= a && m <= b);
    if (b < a || marks.length < (run.place ? 1 : 2)) continue;
    const xa = run.x(a);
    const xb = run.x(b);
    out.push({ ...run, from: a, to: b, marks, left: Math.min(xa, xb), right: Math.max(xa, xb) });
  }
  return out;
}

/** A piece of a composed paragraph as a walked block, and its lines' runs. */
export interface WrittenPiece {
  block: VDTBlock;
  runs: Map<VDTLine, CaretRun[]>;
}

/**
 * The pieces of `block`, in the order it prints them: null when the layout
 * did not compose it, or when it holds no word of the source. `runsOf`
 * gives the runs of one of its lines.
 */
export function writtenPieces(block: VDTBlock, runsOf: (line: VDTLine) => CaretRun[]): WrittenPiece[] | null {
  if (!isComposed(block)) return null;
  const map = block.sourceMap!;
  const prefix = block.plainPrefixLen ?? 0;
  const chips = blockChips(block);
  const out: WrittenPiece[] = [];
  const starts = new Set(walked(block).map(([a]) => a));
  for (const [a, b] of walked(block)) {
    const from = prefix + a;
    const to = prefix + b;
    const runs = new Map<VDTLine, CaretRun[]>();
    const lines: VDTLine[] = [];
    let opened: VDTLine | undefined;
    for (const line of block.lines) {
      if (line.plainStart === undefined || line.plainEnd === undefined || line.plainEnd < from || line.plainStart > to) continue;
      // The line a forced break that ends the stretch opens (#1867): the
      // piece's last line, its start the place past the break.
      if (!opened && !starts.has(b) && isOpenedLine(line, to, map[b - 1]!)) {
        opened = line;
        if (line.plainEnd === to) {
          LINE.set(line, line);
          runs.set(line, runsOf(line));
          lines.push(line);
        } else {
          const own: VDTLine = { ...line, plainEnd: to };
          delete own.hangingSpaces;
          LINE.set(own, line);
          runs.set(own, placeAt(runsOf(line), to));
          lines.push(own);
        }
        continue;
      }
      const held = clip(runsOf(line), from, to);
      if (held.length === 0) continue;
      const own: VDTLine = { ...line, plainStart: Math.max(line.plainStart, from), plainEnd: Math.min(line.plainEnd, to) };
      delete own.hangingSpaces;
      LINE.set(own, line);
      runs.set(own, held);
      lines.push(own);
    }
    if (lines.length === 0) continue;
    // A chip that ends the piece: the range reaches past its last letter.
    const last = chips.get(to - 1);
    const end = map[b - 1]! + (last ? last.offsets[last.offsets.length - 1]! : 1);
    const piece: VDTBlock = {
      ...block,
      lines,
      sourceStart: map[a]!,
      sourceEnd: opened ? Math.max(end, opened.plainEnd === to ? opened.sourceEnd ?? end : opened.sourceStart!) : end,
      sourceMap: map.slice(a, b),
      plainPrefixLen: from,
    };
    ORIGIN.set(piece, block);
    out.push({ block: piece, runs });
  }
  return out.length > 0 ? out : null;
}

/**
 * The words of the chip a Markdown offset stands among the letters of, in
 * `block` (one of the blocks a caret walks): the text as it was written
 * and where each of its characters is in the Markdown. Null when the
 * offset is not among a chip's letters. What an input surface holds while
 * a person writes there (#1818).
 */
export function chipTextAt(block: VDTBlock, offset: number): { text: string; map: number[] } | null {
  const map = block.sourceMap;
  if (!map) return null;
  const chips = writtenChips(pieceOrigin(block) ?? block);
  if (chips.size === 0) return null;
  const prefix = block.plainPrefixLen ?? 0;
  for (let i = 0; i < map.length; i++) {
    const chip = chips.get(prefix + i);
    const own = chip?.sourceOffsets;
    if (!chip || !own?.length) continue;
    const base = map[i]!;
    if (offset < base + own[0]! || offset > base + own[own.length - 1]! + 1) continue;
    return { text: chip.runs.map((r) => r.text).join(''), map: own.map((o) => base + o) };
  }
  return null;
}
