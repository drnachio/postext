/** The text a caret walks: its blocks in reading order, each line cut into
 *  the runs it is painted in. */
import type { VDTBlock, VDTDocument, VDTLine } from '../../vdt.js';
import { bandCaretTitles, bandTitleBlocks, bandTitleOwner, isHiddenUnderBand, mirrorsSource, type BandCaretTitle } from '../bandTitle.js';
import { walkedTitle } from '../bandCaret.js';
import { besideEachOther, stretchEnd, writtenPieces } from '../caretPieces.js';
import { chipPlain, chipStopAt, chipStops, isEmptyChip } from '../chipText.js';
import { isMirroredPage, placeLineSegments, xInPlaced } from '../placement.js';
import { documentShapingLanguage } from '../measureLanguage.js';
import { everyUnit, segmentStops } from '../segmentLetters.js';
import { xForPlainInLine } from '../textGeometry.js';
import type { TextGeometryOptions } from '../rangeGeometry.js';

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

/** The walked text of a document, made once. */
export function indexOf(doc: VDTDocument): TextIndex {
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
