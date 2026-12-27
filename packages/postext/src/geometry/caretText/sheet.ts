/** Caret places on the sheet and back: the line a place is drawn with, the
 *  Markdown offset it stands for and the side a point of the page names. */
import type { VDTBlock, VDTDocument, VDTLine } from '../../vdt.js';
import { flowToPage } from '../../vdt.js';
import { pieceOrigin } from '../caretPieces.js';
import { blockChips, chipStopAt } from '../chipText.js';
import { blockFrameMatrix, fromBlockSpace, intoBlockSpace, type FramePoint } from '../frameSpace.js';
import type { CaretLine, TextGeometryOptions } from '../rangeGeometry.js';
import { caretSpot, plainOf, type CaretSpot } from './spots.js';
import { caretRuns, indexOf, type CaretAffinity } from './walk.js';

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
