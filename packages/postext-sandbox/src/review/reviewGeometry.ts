// Where a suggestion's text is on the pages: the pieces of each line its
// range covers (a bidi line gives more than one), or for an insertion the
// point it goes in, measured as the canvas measures the selection
// (overlay.ts). A page set in a vertical or mirrored flow, a frame turned
// on its page, a band title and text a story carried in from another
// chapter are left out: the margin bar still marks their lines.

import type { VDTBlock, VDTDocument } from 'postext';
import { blockFrameMatrix } from '../viewport/composed/frameHit.js';
import { bandTitleBlocks, isHiddenUnderBand } from '../viewport/canvas/CanvasPreview/bandTitle.js';
import { plainRangeInLine, sourceToPlainIndex, xForPlainInLine } from '../viewport/canvas/CanvasPreview/geometry.js';

/** A piece of a line, in page px: `x1`–`x2` across, the line's box down. */
export interface RangePiece {
  x1: number;
  x2: number;
  y: number;
  height: number;
  baseline: number;
}

/** The pieces a range covers on one page, in reading order. */
export interface PagePieces {
  pageIndex: number;
  pieces: RangePiece[];
}

/** The shift a block's frame puts it at, or null when the frame turns,
 *  scales or slants it. */
function shiftOf(doc: VDTDocument, block: VDTBlock): { dx: number; dy: number } | null {
  const m = blockFrameMatrix(doc.pages[block.pageIndex], block.id);
  if (!m) return { dx: 0, dy: 0 };
  const [a, b, c, d, e, f] = m;
  return a === 1 && b === 0 && c === 0 && d === 1 ? { dx: e, dy: f } : null;
}

/** The blocks of plain flow text a range may be in. */
function* textBlocks(doc: VDTDocument): Generator<{ block: VDTBlock; dx: number; dy: number }> {
  const bands = new Map<number, ReturnType<typeof bandTitleBlocks>>();
  for (const block of doc.blocks) {
    if (block.sourceStart === undefined || block.sourceEnd === undefined || block.sourceChapter !== undefined) continue;
    const page = doc.pages[block.pageIndex];
    if (!page || page.flow) continue;
    let titles = bands.get(block.pageIndex);
    if (!titles) bands.set(block.pageIndex, (titles = bandTitleBlocks(doc, block.pageIndex)));
    if (isHiddenUnderBand(block, titles)) continue;
    const shift = shiftOf(doc, block);
    if (shift) yield { block, ...shift };
  }
}

function push(out: PagePieces[], pageIndex: number, piece: RangePiece): void {
  const last = out[out.length - 1];
  if (last && last.pageIndex === pageIndex) last.pieces.push(piece);
  else out.push({ pageIndex, pieces: [piece] });
}

/** The pieces of lines `from`–`to` (document offsets) covers; for an
 *  empty range, the point it stands at (a piece with no width). */
export function rangePieces(doc: VDTDocument, from: number, to: number): PagePieces[] {
  return to > from ? spanPieces(doc, from, to) : pointPieces(doc, from);
}

function spanPieces(doc: VDTDocument, from: number, to: number): PagePieces[] {
  const out: PagePieces[] = [];
  for (const { block, dx, dy } of textBlocks(doc)) {
    if (block.sourceEnd! <= from || block.sourceStart! >= to) continue;
    const prefixLen = block.plainPrefixLen ?? 0;
    const plainEnd = prefixLen + (block.sourceMap?.length ?? 0);
    const plainFrom = from <= block.sourceStart! ? prefixLen : (sourceToPlainIndex(block, from) ?? prefixLen);
    const plainTo = to >= block.sourceEnd! ? plainEnd : (sourceToPlainIndex(block, to) ?? plainEnd);
    for (const line of block.lines) {
      if (line.plainStart === undefined || line.plainEnd === undefined) continue;
      const lo = Math.max(plainFrom, line.plainStart);
      const hi = Math.min(plainTo, line.plainEnd);
      if (hi <= lo) continue;
      for (const { x1, x2 } of plainRangeInLine(block, line, lo - line.plainStart, hi - line.plainStart, false)) {
        push(out, block.pageIndex, { x1: x1 + dx, x2: x2 + dx, y: line.bbox.y + dy, height: line.bbox.height, baseline: line.baseline + dy });
      }
    }
  }
  return out;
}

function pointPieces(doc: VDTDocument, at: number): PagePieces[] {
  let fallback: { block: VDTBlock; dx: number; dy: number } | null = null;
  for (const hit of textBlocks(doc)) {
    const { block } = hit;
    if (at < block.sourceStart! || at > block.sourceEnd!) continue;
    // A point between two blocks belongs to the one it opens.
    if (at === block.sourceEnd) {
      fallback ??= hit;
      continue;
    }
    return caretIn(hit.block, at, hit.dx, hit.dy);
  }
  return fallback ? caretIn(fallback.block, at, fallback.dx, fallback.dy) : [];
}

function caretIn(block: VDTBlock, at: number, dx: number, dy: number): PagePieces[] {
  const prefixLen = block.plainPrefixLen ?? 0;
  const plainLen = prefixLen + (block.sourceMap?.length ?? 0);
  const plain = Math.min(sourceToPlainIndex(block, at) ?? prefixLen, plainLen);
  for (const line of block.lines) {
    if (line.plainStart === undefined || line.plainEnd === undefined) continue;
    if (plain < line.plainStart || plain > line.plainEnd) continue;
    const x = xForPlainInLine(block, line, plain - line.plainStart, false) + dx;
    return [{ pageIndex: block.pageIndex, pieces: [{ x1: x, x2: x, y: line.bbox.y + dy, height: line.bbox.height, baseline: line.baseline + dy }] }];
  }
  return [];
}
