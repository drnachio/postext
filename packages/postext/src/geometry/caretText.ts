/**
 * The places a caret can stand on the pages (#1790): the lines of the
 * document's own text in reading order, each cut into the runs it is
 * painted in, and a Markdown offset resolved to one of those places.
 *
 * {@link moveCaret} walks them; {@link caretRect} draws the one an offset
 * and an affinity name. Everything is read from the laid-out document with
 * the placement the backends paint with ({@link placeLineSegments}).
 */
import type { VDTBlock, VDTDocument, VDTLine } from '../vdt.js';
import { flowToPage } from '../vdt.js';
import { bandCaretTitles, bandTitleBlocks, bandTitleOwner, isHiddenUnderBand, mirrorsSource, type BandCaretTitle } from './bandTitle.js';
import { walkedTitle } from './bandCaret.js';
import { boxAround } from './caretBox.js';
import { besideEachOther, pieceOrigin, rowGroup, stretchEnd, writtenPieces } from './caretPieces.js';
import { blockChips, chipPlain, chipStopAt, chipStopFor, chipStops, isEmptyChip } from './chipText.js';
import { blockFrameMatrix, fromBlockSpace, intoBlockSpace, type FramePoint } from './frameSpace.js';
import { isMirroredPage, placeLineSegments, xInPlaced } from './placement.js';
import { documentShapingLanguage } from './measureLanguage.js';
import { everyUnit, segmentStops } from './segmentLetters.js';
import { sourceToPlainIndex, xForPlainInLine } from './textGeometry.js';
import type { CaretLine, TextGeometryOptions } from './rangeGeometry.js';

/**
 * Which of the two characters round an offset the caret stays with: the
 * one before it (`'upstream'`) or the one after it (`'downstream'`). The
 * two are painted apart where a line wraps between them (the end of one
 * line, the start of the next) and where the direction of the text turns
 * (the end of a left-to-right run, the start of the right-to-left run
 * after it); everywhere else both name the same place.
 */
export type CaretAffinity = 'upstream' | 'downstream';

/** A caret in a chapter's Markdown: an offset and the side it stays with. */
export interface CaretPosition {
  offset: number;
  /** Absent: the end of the line where a line wraps at the offset, and the
   *  character after the offset where the direction turns, as
   *  {@link caretRect} has always answered. */
  affinity?: CaretAffinity;
}

/** Which blocks the caret walks: the pages and the file of the document. */
export type CaretScope = Pick<TextGeometryOptions, 'ownChapter' | 'pages'>;

/** A stretch of a line painted in one piece and one direction. */
export interface CaretRun {
  /** Its range in the block's plain text. */
  from: number;
  to: number;
  /** Its characters run towards the left of the flow frame. */
  reversed: boolean;
  /** The plain offsets a caret stops at, ascending, both ends included. */
  marks: number[];
  /** Its extent along the line (flow frame, the block's own space). */
  left: number;
  right: number;
  /** The x of a plain offset in it. */
  x(plain: number): number;
  /** Set on a drop cap's run, and on a script's (#1816): the caret spans
   *  the initial, or the script's own box, not the line. */
  top?: number;
  bottom?: number;
  /** The run of an empty chip (#1863): one place, `from` and `to` alike. */
  place?: true;
}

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

interface TextIndex {
  blocks: VDTBlock[];
  runs: WeakMap<VDTLine, CaretRun[]>;
  /** The pieces of each paragraph the layout composed (#1812). */
  pieces: Map<VDTBlock, VDTBlock[]>;
  /** Whether a block holds a chip with letters to stand among (#1811). */
  chips?: boolean;
  origins?: Map<VDTBlock, number>;
}

const INDEX = new WeakMap<VDTDocument, TextIndex>();

function indexOf(doc: VDTDocument): TextIndex {
  let index = INDEX.get(doc);
  if (index) return index;
  const blocks: VDTBlock[] = [];
  const runs = new WeakMap<VDTLine, CaretRun[]>();
  const pieces = new Map<VDTBlock, VDTBlock[]>();
  // Held from here on: the runs of a composed paragraph's lines are asked
  // while its pieces are cut.
  index = { blocks, runs, pieces };
  INDEX.set(doc, index);
  const titles = new Map<number, ReturnType<typeof bandTitleBlocks>>();
  // A heading a design paints (in a band, in its own overlay) is walked
  // through the title the design set, in the heading's place (#1810).
  // A part's title stands for no block: it is walked before the first
  // text of its page or of a later one.
  const painted = new Map<VDTBlock, BandCaretTitle[]>();
  const parts: BandCaretTitle[] = [];
  // The words of the document a box draws (an exercise's pairs to join)
  // are walked where the box stands (#1812).
  const boxed = new Map<string, BandCaretTitle[]>();
  const anchored = new Map<string, string>();
  for (const t of bandCaretTitles(doc)) {
    if (t.part) parts.push(t);
    const box = t.heading || t.part || !mirrorsSource(t.title) ? undefined : bandTitleOwner(t.title);
    if (box !== undefined) boxed.set(box, [...(boxed.get(box) ?? []), t]);
    if (!t.heading) continue;
    const list = painted.get(t.heading);
    if (list) list.push(t);
    else painted.set(t.heading, [t]);
  }
  const walk = (t: BandCaretTitle): void => {
    const walked = walkedTitle(doc, t);
    if (!walked) return;
    blocks.push(walked.block);
    for (const [line, held] of walked.runs) runs.set(line, held);
  };
  let part = 0;
  for (const block of doc.blocks) {
    while (part < parts.length && block.pageIndex >= parts[part]!.pageIndex) walk(parts[part++]!);
    const drawn = painted.get(block);
    if (drawn) {
      drawn.forEach(walk);
      continue;
    }
    const texts = block.type === 'callout' && block.designOverlay ? boxed.get(block.id)?.filter((t) => t.pageIndex === block.pageIndex) : undefined;
    if (texts && texts.length > 0) {
      // The title the fence writes (`title="…"`) heads the box: walked
      // before the texts its design draws and its first block (#1888).
      const isTitle = (t: BandCaretTitle) => t.title.attr === 'title' && t.title.elementId === undefined;
      texts.filter(isTitle).forEach(walk);
      const from = blocks.length;
      texts.filter((t) => !isTitle(t)).forEach(walk);
      if (blocks.length > from) besideEachOther(blocks.slice(from), block);
    }
    if (block.lines.length === 0 || block.type === 'callout' || block.designOverlay || block.hidden) continue;
    if (block.sourceStart === undefined || block.sourceEnd === undefined || !block.sourceMap) continue;
    if (!block.lines.some((l) => l.plainStart !== undefined && l.plainEnd !== undefined)) continue;
    let band = titles.get(block.pageIndex);
    if (!band) titles.set(block.pageIndex, band = bandTitleBlocks(doc, block.pageIndex));
    if (band.length > 0 && isHiddenUnderBand(block, band)) continue;
    // A paragraph the layout composed (an exercise's) is walked through
    // the stretches of it a person wrote (#1812). One that prints only
    // what the layout writes (a heading over an exercise's clues) names
    // one place of the source, as every such paragraph of its exercise
    // does: the first of them stands for that place, the others for none.
    const written = writtenPieces(block, (line) => caretRuns(doc, block, line));
    if (block.sourceStart === block.sourceEnd && block.sourceMap.length > 0) {
      const place = `${block.sourceChapter ?? ''}:${block.sourceStart}`;
      const first = anchored.get(place);
      if (first !== undefined && first !== block.id && !written) continue;
      if (first === undefined) anchored.set(place, block.id);
    }
    if (!written) {
      blocks.push(block);
      continue;
    }
    pieces.set(block, written.map((w) => w.block));
    for (const w of written) {
      blocks.push(w.block);
      for (const [line, held] of w.runs) runs.set(line, held);
    }
  }
  while (part < parts.length) walk(parts[part++]!);
  return index;
}

/** The pieces a paragraph the layout composed is walked through, in the
 *  order it prints them; undefined for any other block. */
export function caretPieces(doc: VDTDocument, block: VDTBlock): readonly VDTBlock[] | undefined {
  return indexOf(doc).pieces.get(block);
}

/** The blocks whose text a caret walks, in reading order: those with lines
 *  of the Markdown painted where they stand (not a heading an opener band
 *  paints, nor a box round other blocks). */
export function caretBlocks(doc: VDTDocument): readonly VDTBlock[] {
  return indexOf(doc).blocks;
}

/** Whether `block` is text of the document's own file on the pages asked. */
export function inCaretScope(block: VDTBlock, scope: CaretScope | undefined): boolean {
  if (block.sourceChapter !== undefined && block.sourceChapter !== scope?.ownChapter) return false;
  const p = scope?.pages;
  return !p || (block.pageIndex >= p.from && block.pageIndex < p.to);
}

/** Whether two blocks hold the same text: a paragraph split over columns
 *  or pages is one block per piece, each with the whole paragraph's range. */
export function sameText(a: VDTBlock, b: VDTBlock): boolean {
  return a === b || (a.sourceStart === b.sourceStart && a.sourceEnd === b.sourceEnd && a.sourceMap?.length === b.sourceMap?.length);
}

function runOf(from: number, to: number, reversed: boolean, marks: number[], x: (plain: number) => number): CaretRun {
  const a = x(from);
  const b = x(to);
  return { from, to, reversed, marks, x, left: Math.min(a, b), right: Math.max(a, b) };
}

/** The runs of a line a caret stands in, in the order of the text. Never
 *  empty: a line without text is one run of one place. */
export function caretRuns(doc: VDTDocument, block: VDTBlock, line: VDTLine): CaretRun[] {
  const index = indexOf(doc);
  const held = index.runs.get(line);
  if (held) return held;
  const mirrored = isMirroredPage(doc, block.pageIndex);
  const prefix = block.plainPrefixLen ?? 0;
  const start = line.plainStart ?? 0;
  const end = line.plainEnd ?? start;
  const all: CaretRun[] = [];
  const cap = block.dropCap;
  if (cap && cap.plainEnd === start && block.lines.find((l) => l.plainStart !== undefined) === line) {
    const run = runOf(cap.plainStart, cap.plainEnd, false, [cap.plainStart, cap.plainEnd], (plain) => (plain <= cap.plainStart ? cap.x : cap.x + cap.width));
    all.push({ ...run, top: cap.baselineY - cap.fontSizePx, bottom: cap.baselineY });
  }
  const placed = placeLineSegments(block, line, mirrored, true, documentShapingLanguage(doc));
  if (placed) {
    for (const p of placed) {
      if (p.plainLen <= 0) continue;
      const from = start + p.plainStart;
      // A chip's letters, between the place before its box and the one
      // after it (#1811).
      const chip = p.seg.kind === 'chip' && p.seg.chip && p.plainLen === 1 ? chipStops(p.seg.chip, mirrored, documentShapingLanguage(doc)) : null;
      if (chip && isEmptyChip(chip)) {
        // An empty chip (#1863): one place, where its words begin.
        const x = p.x + chip.xs[0]!;
        all.push({ from, to: from, reversed: false, marks: [from], x: () => x, left: p.x, right: p.x + p.width, place: true });
        continue;
      }
      if (chip) {
        // A word of a bank is a chip with no mark of its own around its
        // letters: the place before its box is its first letter's and the
        // one after it its last letter's end, one stop each and not two
        // (#1836).
        const last = chip.xs.length - 1;
        const opens = chip.offsets[0] === 0;
        const closes = stretchEnd(block, from + 1 - prefix) === block.sourceMap![from - prefix]! + chip.offsets[last]!;
        const x = (plain: number): number => {
          const k = chipStopAt(from, chip, plain) ?? (opens && plain <= from ? 0 : closes && plain > from ? last : null);
          return k === null ? xInPlaced(p, plain <= from ? 0 : 1) : p.x + chip.xs[k]!;
        };
        const stops = chip.xs.map((_, k) => chipPlain(from, chip, k)).slice(opens ? 1 : 0, closes ? last : undefined);
        const run = runOf(from, from + 1, chip.xs[last]! < chip.xs[0]!, [from, ...stops, from + 1], x);
        all.push({ ...run, left: Math.min(run.left, p.x), right: Math.max(run.right, p.x + p.width) });
        continue;
      }
      const run = runOf(from, from + p.plainLen, p.reversed, segmentStops(p).map((m) => from + m), (plain) => xInPlaced(p, Math.max(0, Math.min(p.plainLen, plain - from))));
      // A script's caret takes the script's own box (#1816).
      // A click in the padding belongs to the code even when a neighbouring
      // run ends closer. The caret itself still stands at the glyph edge.
      if (p.code) {
        run.left = p.x;
        run.right = p.x + p.width;
      }
      all.push(p.box ? { ...run, ...p.box } : run);
    }
  } else if (end > start) {
    all.push(runOf(start, end, mirrored, everyUnit(end - start).map((m) => start + m), (plain) => xForPlainInLine(block, line, plain - start, mirrored)));
  }
  // The editing layout (#1788): the spaces typed past the line's end, each
  // a place of its own.
  const hang = (line as { hangingSpaces?: { count: number; advance: number } }).hangingSpaces;
  if (hang && hang.count > 0) {
    const last = all[all.length - 1];
    const reversed = last ? last.reversed : mirrored;
    const x0 = xForPlainInLine(block, line, end - start, mirrored);
    const step = reversed ? -hang.advance : hang.advance;
    all.push(runOf(end, end + hang.count, reversed, everyUnit(hang.count).map((m) => end + m), (plain) => x0 + step * (plain - end)));
  }
  // A numbering the layout put before the text is no place for a caret.
  let runs = all
    .map((r) => (r.from >= prefix ? r : { ...r, from: Math.max(r.from, prefix), marks: r.marks.filter((m) => m >= prefix) }))
    .filter((r) => r.marks.length >= 2 || (r.place && r.marks.length === 1));
  if (runs.length === 0) {
    const at = Math.max(start, Math.min(prefix, end));
    runs = [runOf(at, at, mirrored, [at], () => xForPlainInLine(block, line, at - start, mirrored))];
  }
  index.runs.set(line, runs);
  return runs;
}

/** The first and the last plain offset of a line's places. */
export function lineEdges(runs: CaretRun[]): { first: number; last: number } {
  return { first: runs[0]!.from, last: runs[runs.length - 1]!.to };
}

/** The run of a line a caret at `plain` stays in, by its affinity. */
export function runAt(runs: CaretRun[], plain: number, affinity: CaretAffinity | undefined): CaretRun {
  let before: CaretRun | undefined;
  let after: CaretRun | undefined;
  for (const run of runs) {
    if (!after && plain >= run.from && plain < run.to) after = run;
    if (plain > run.from && plain <= run.to) before = run;
    if (run.from === run.to && plain === run.from) after ??= run;
  }
  const run = affinity === 'upstream' ? before ?? after : after ?? before;
  if (run) return run;
  return plain <= runs[0]!.from ? runs[0]! : runs[runs.length - 1]!;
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

/** The block's own frame → the sheet. */
function toSheet(doc: VDTDocument, block: VDTBlock): (x: number, y: number) => FramePoint {
  const page = doc.pages[block.pageIndex];
  const m = page ? blockFrameMatrix(page, block.id) : null;
  return (x, y) => {
    const f = fromBlockSpace(m, x, y);
    return page ? flowToPage(page, f.x, f.y) : f;
  };
}

/** A sheet point of `block`'s page in the block's own frame. */
export function intoBlockFrame(doc: VDTDocument, block: VDTBlock, flow: FramePoint): FramePoint {
  const page = doc.pages[block.pageIndex];
  return intoBlockSpace(page ? blockFrameMatrix(page, block.id) : null, flow.x, flow.y);
}

/** The x of a place along its line (flow frame, the block's own space). */
export function spotX(spot: CaretSpot): number {
  return spot.run.x(spot.plain);
}

/** The caret's line at a place, on the sheet. */
export function spotCaret(doc: VDTDocument, spot: CaretSpot): CaretLine {
  const map = toSheet(doc, spot.block);
  const x = spotX(spot);
  const top = spot.run.top ?? spot.line.bbox.y;
  const bottom = spot.run.bottom ?? spot.line.bbox.y + spot.line.bbox.height;
  return { pageIndex: spot.block.pageIndex, blockId: spot.block.id, from: map(x, top), to: map(x, bottom) };
}

/** {@link caretRect} for a caret that names its side: null when the offset
 *  is on no walked line, and the caller answers as it always did. */
export function sidedCaretRect(doc: VDTDocument, offset: number, affinity: CaretAffinity, options?: TextGeometryOptions): CaretLine | null {
  if (options?.chapter !== undefined && options.chapter !== options.ownChapter) return null;
  const spot = caretSpot(doc, offset, affinity, options);
  return spot ? spotCaret(doc, spot) : null;
}

/** How many characters of the Markdown stand for the plain character
 *  written at `at`: an escape and a character reference are longer than
 *  what they print. */
function writtenLength(markdown: string | undefined, at: number): number {
  if (!markdown) return 1;
  const ch = markdown.charCodeAt(at);
  if (ch === 92 /* \ */ && at + 1 < markdown.length && /[!-/:-@[-`{-~]/.test(markdown[at + 1]!)) return 2;
  if (ch === 38 /* & */) {
    const m = /^&(?:#\d{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z][A-Za-z0-9]{1,31});/.exec(markdown.slice(at, at + 40));
    if (m) return m[0].length;
  }
  return 1;
}

/**
 * The Markdown offset of a place, by the side the caret stays with: just
 * past the character before it (`'upstream'`: after a bold word, outside
 * the mark that opens the next one) or at the character after it
 * (`'downstream'`: inside the mark that opens there). `markdown` lets an
 * escape and a character reference count whole.
 */
export function spotOffset(block: VDTBlock, plain: number, affinity: CaretAffinity, markdown?: string): number {
  const map = block.sourceMap!;
  const i = plain - (block.plainPrefixLen ?? 0);
  if (map.length === 0) return block.sourceStart!;
  if (i <= 0) return map[0]!;
  // Among a chip's letters, and just past its box: after the whole chip.
  const chips = blockChips(pieceOrigin(block) ?? block);
  const chip = chips.size > 0 ? chips.get(Math.ceil(plain) - 1) : undefined;
  if (chip && !Number.isInteger(i)) return map[Math.floor(i)]! + chip.offsets[chipStopAt(Math.floor(plain), chip, plain) ?? 0]!;
  if (chip && affinity === 'upstream') return i < map.length && map[i]! > map[i - 1]! ? map[i]! : block.sourceEnd!;
  if (affinity === 'downstream' && i < map.length) return map[i]!;
  const at = map[Math.min(i, map.length) - 1]!;
  const next = i < map.length && map[i]! > at ? map[i]! : block.sourceEnd!;
  return Math.max(at + 1, Math.min(at + writtenLength(markdown, at), next));
}

/**
 * Which side a point of the page names for the offset {@link caretAt}
 * answered there: `'upstream'` when the point is on the run that ends at
 * the offset (the end of a line, the end of a run before the direction
 * turns), `'downstream'` otherwise. Undefined off the walked text.
 */
export function affinityAt(doc: VDTDocument, blockId: string, offset: number, flow: FramePoint): CaretAffinity | undefined {
  const { blocks } = indexOf(doc);
  const block = blocks.find((b) => b.id === blockId && offset >= b.sourceStart! && offset <= b.sourceEnd!);
  if (!block) return undefined;
  const p = intoBlockFrame(doc, block, flow);
  let line: VDTLine | undefined;
  let best = Infinity;
  for (const l of block.lines) {
    if (l.plainStart === undefined || l.plainEnd === undefined) continue;
    const d = p.y < l.bbox.y ? l.bbox.y - p.y : p.y > l.bbox.y + l.bbox.height ? p.y - l.bbox.y - l.bbox.height : 0;
    if (d < best) { best = d; line = l; }
  }
  if (!line) return undefined;
  const runs = caretRuns(doc, block, line);
  const plain = plainOf(block, offset);
  // The run under the point: of two scripts set one over the other, the
  // one whose box holds it, or whose middle is nearer (`stackedAt`).
  let under = runs[0]!;
  let [gap, mid] = [Infinity, Infinity];
  for (const run of runs) {
    const boxed = run.top !== undefined && run.bottom !== undefined;
    const d = Math.max(0, run.left - p.x, p.x - run.right) + (boxed ? Math.max(0, run.top! - p.y, p.y - run.bottom!) : 0);
    const m = boxed ? Math.abs((run.top! + run.bottom!) / 2 - p.y) : Infinity;
    if (d < gap || (d === gap && m < mid)) [gap, mid, under] = [d, m, run];
  }
  return plain >= under.to && under.to > under.from ? 'upstream' : 'downstream';
}

/** Where the lines of a block start: the left of its column in the flow
 *  frame, or of the block itself in a frame of a composed page. A goal
 *  position across the line is kept from it, so a caret that moves down
 *  into the next column stands as far into it. */
export function lineOrigin(doc: VDTDocument, block: VDTBlock): number {
  const index = indexOf(doc);
  if (!index.origins) {
    index.origins = new Map();
    for (const page of doc.pages) {
      for (const column of page.columns) for (const b of column.blocks) index.origins.set(b, column.bbox.x);
    }
  }
  return index.origins.get(pieceOrigin(block) ?? block) ?? block.bbox.x;
}
