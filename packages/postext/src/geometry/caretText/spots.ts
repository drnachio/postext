/** A Markdown offset resolved to a place a caret can stand at. */
import type { VDTBlock, VDTDocument, VDTLine } from '../../vdt.js';
import { boxAround } from '../caretBox.js';
import { pieceOrigin, rowGroup } from '../caretPieces.js';
import { blockChips, chipPlain, chipStopFor } from '../chipText.js';
import { sourceToPlainIndex } from '../textGeometry.js';
import { caretRuns, inCaretScope, indexOf, lineEdges, runAt, type CaretAffinity, type CaretRun, type CaretScope } from './walk.js';

/** A caret place: a plain offset of a block on one of its lines. */
export interface CaretSpot {
  /** The block's place among the blocks a caret walks ({@link caretBlocks}). */
  blockIndex: number;
  lineIndex: number;
  block: VDTBlock;
  line: VDTLine;
  runs: CaretRun[];
  run: CaretRun;
  plain: number;
}

function spotOn(doc: VDTDocument, blockIndex: number, lineIndex: number, plain: number, affinity: CaretAffinity | undefined): CaretSpot {
  const block = indexOf(doc).blocks[blockIndex]!;
  const line = block.lines[lineIndex]!;
  const runs = caretRuns(doc, block, line);
  const { first, last } = lineEdges(runs);
  const at = Math.max(first, Math.min(last, plain));
  return { blockIndex, lineIndex, block, line, runs, run: runAt(runs, at, affinity), plain: at };
}

/** The id of a note the layout wrote: the address of a printed link
 *  (`LINK_NOTE_PREFIX`) or a citation set as a note
 *  (`CITATION_NOTE_PREFIX`). No `[^id]` an author writes takes either. */
const WRITTEN_NOTE = /^(?:__postext-link:|__cite-)/;

/** Whether the layout wrote `block`: such a note takes the source range of
 *  the block that calls it (a piece of it carried to the next column, the
 *  end of that range alone), and its text is none of the source's. */
export function isWrittenNote(block: VDTBlock): boolean {
  return block.footnoteNote !== undefined && WRITTEN_NOTE.test(block.footnoteNote);
}

/** Where plain offset `from` of `block` and `to` after it stand across
 *  `line`, px in the block's frame: the two ends of a stretch of one run
 *  (letters of a chip). Null when no run of the line holds both. */
export function plainSpanX(doc: VDTDocument, block: VDTBlock, line: VDTLine, from: number, to: number): { x1: number; x2: number } | null {
  const run = caretRuns(doc, block, line).find((r) => from >= r.from && to <= r.to);
  if (!run) return null;
  const a = run.x(from);
  const b = run.x(to);
  return { x1: Math.min(a, b), x2: Math.max(a, b) };
}

/** Where the first line of `block` starts in its text: past the start of
 *  the text in a part that goes on from the column or page before. */
function firstPlain(block: VDTBlock): number {
  for (const line of block.lines) if (line.plainStart !== undefined) return line.plainStart;
  return 0;
}

/** The plain offset of a block a Markdown offset inside its range names:
 *  between two whole ones among the letters of a chip. */
export function plainOf(block: VDTBlock, offset: number): number {
  const prefix = block.plainPrefixLen ?? 0;
  if (offset < block.sourceStart!) return prefix;
  // A part of a paragraph that goes on from the column before starts
  // where its first line does (#1861): a line a forced break or a verse's
  // line feed ends a column before, not the paragraph's first character.
  if (offset === block.sourceStart! && !(firstPlain(block) > prefix)) return prefix;
  const plain = sourceToPlainIndex(block, offset) ?? prefix;
  // Past a chip's own offset, among its letters: the stop of the offset.
  const chips = blockChips(pieceOrigin(block) ?? block);
  const map = block.sourceMap!;
  const at = plain - prefix;
  const chip = chips.size > 0 && at > 0 && map[at] !== offset ? chips.get(plain - 1) : undefined;
  if (!chip) return plain;
  const rel = offset - map[at - 1]!;
  // Past its last letter, and where the block ends with that letter (a word
  // of a bank): after the chip.
  if (rel > chip.offsets[chip.offsets.length - 1]! || offset >= block.sourceEnd!) return plain;
  return chipPlain(plain - 1, chip, chipStopFor(chip, rel));
}

/**
 * The place a caret at `offset` stands at, by its affinity: null when no
 * walked block holds the offset (a blank line between two paragraphs, a
 * title an opener band paints, a comic's lettering).
 */
export function caretSpot(doc: VDTDocument, offset: number, affinity?: CaretAffinity, scope?: CaretScope): CaretSpot | null {
  const { blocks } = indexOf(doc);
  // The smallest block that holds the offset: a list item, not the list.
  // A note the layout wrote takes the range of the block that calls it:
  // the caret of that block's text stays in the block (#1807), and such a
  // note answers only for an offset nothing else holds.
  const smallest = (written: boolean): number[] => {
    let size = Infinity;
    let held: number[] = [];
    for (let i = 0; i < blocks.length; i++) {
      const b = blocks[i]!;
      if (offset < b.sourceStart! || offset > b.sourceEnd! || !inCaretScope(b, scope)) continue;
      if (!written && isWrittenNote(b)) continue;
      const span = b.sourceEnd! - b.sourceStart!;
      if (span > size) continue;
      if (span < size) { size = span; held = []; }
      held.push(i);
    }
    return held;
  };
  let held = smallest(false);
  if (held.length === 0) held = smallest(true);
  if (held.length === 0) return null;
  // A paragraph that goes on in the next column is one block for each
  // part, each with its own range: where a word is divided between two of
  // them the offset is the end of one and the start of the other, and
  // both hold it (#1826).
  const map = blocks[held[0]!]!.sourceMap;
  if (map && held.length === 1 && !pieceOrigin(blocks[held[0]!]!)) {
    held = blocks.flatMap((b, i) => (b.sourceMap === map && !pieceOrigin(b) && offset >= b.sourceStart! && offset <= b.sourceEnd! && inCaretScope(b, scope) ? [i] : []));
  }
  // Every line of its pieces that holds the plain offset: two where a
  // line wraps at it, and the affinity picks.
  const on: [number, number, number][] = [];
  let nearest: [number, number, number] | undefined;
  for (const i of held) {
    const block = blocks[i]!;
    const plain = plainOf(block, offset);
    block.lines.forEach((line, li) => {
      if (line.plainStart === undefined || line.plainEnd === undefined) return;
      const { first, last } = lineEdges(caretRuns(doc, block, line));
      if (plain >= first && plain <= last) on.push([i, li, plain]);
      else if (plain > last || !nearest) nearest = [i, li, plain];
    });
  }
  const pick = on.length > 0 ? (affinity === 'downstream' ? on[on.length - 1]! : on[0]!) : nearest;
  return pick ? spotOn(doc, pick[0], pick[1], pick[2], affinity) : null;
}

/**
 * {@link caretSpot}, else the end of the walked block before the offset or
 * the start of the one after it, whichever is nearer (the one before on a
 * tie), among the texts of the box the offset is in when it is in one.
 * Null when the pages hold no text to walk.
 */
export function caretSpotNear(doc: VDTDocument, offset: number, affinity?: CaretAffinity, scope?: CaretScope): CaretSpot | null {
  const exact = caretSpot(doc, offset, affinity, scope);
  if (exact) return exact;
  const { blocks } = indexOf(doc);
  const box = boxAround(doc, offset, scope);
  for (const within of box ? [box, undefined] : [undefined]) {
    let before = -1;
    let after = -1;
    for (let i = 0; i < blocks.length; i++) {
      const b = blocks[i]!;
      if (!inCaretScope(b, scope) || isWrittenNote(b)) continue;
      if (within && (b.sourceStart! < within.start || b.sourceEnd! > within.end)) continue;
      if (b.sourceEnd! < offset && (before < 0 || b.sourceEnd! >= blocks[before]!.sourceEnd!)) before = i;
      if (b.sourceStart! > offset && (after < 0 || b.sourceStart! < blocks[after]!.sourceStart!)) after = i;
    }
    if (before < 0 && after < 0) continue;
    if (after >= 0 && (before < 0 || offset - blocks[before]!.sourceEnd! > blocks[after]!.sourceStart! - offset)) return blockEdge(doc, after, 'start');
    // Where the block's own last offset stands: after the last letter of
    // a word of a bank, not past its box.
    const own = caretSpot(doc, blocks[before]!.sourceEnd!, 'upstream', scope);
    return own && own.block === blocks[before] ? own : blockEdge(doc, before, 'end');
  }
  return null;
}

/**
 * The place of an offset that only the walked text knows: in a piece of a
 * paragraph the layout composed or in a text a box draws, at its nearer
 * end when the offset is beside one (#1812, #1827), or among a chip's
 * letters (#1811). Null for any other offset: its block answers by its
 * own range.
 */
export function writtenSpot(doc: VDTDocument, offset: number, affinity?: CaretAffinity, scope?: CaretScope): CaretSpot | null {
  const index = indexOf(doc);
  index.chips ??= doc.blocks.some((b) => blockChips(b).size > 0);
  if (index.pieces.size === 0 && !index.chips) return null;
  const spot = caretSpotNear(doc, offset, affinity, scope);
  return spot && (rowGroup(spot.block) || !Number.isInteger(spot.plain)) ? spot : null;
}

/** The first place of a walked block, or its last. */
export function blockEdge(doc: VDTDocument, blockIndex: number, edge: 'start' | 'end'): CaretSpot {
  const block = indexOf(doc).blocks[blockIndex]!;
  const lines = block.lines.map((l, i) => (l.plainStart !== undefined && l.plainEnd !== undefined ? i : -1)).filter((i) => i >= 0);
  const li = edge === 'start' ? lines[0]! : lines[lines.length - 1]!;
  const { first, last } = lineEdges(caretRuns(doc, block, block.lines[li]!));
  return edge === 'start' ? spotOn(doc, blockIndex, li, first, 'downstream') : spotOn(doc, blockIndex, li, last, 'upstream');
}
