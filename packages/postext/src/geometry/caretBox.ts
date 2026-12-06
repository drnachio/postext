/**
 * The box an offset of the source is in (#1827).
 *
 * A box (an exercise, a callout) is written with marks of its own: the
 * line that opens it and the one that closes it, the arrow of a pair to
 * join, the bar of a word bank. The page shows none of them, so an offset
 * inside one has no character to stand at: it stands in the text of the
 * box nearest it, never in a text outside the box, however near that one
 * is in the source.
 *
 * A box's range runs from the fence that opens it to the end of the fence
 * that closes it: an exercise's as a callout's (`exercises/expand.ts`).
 */
import type { VDTBlock, VDTDocument } from '../vdt.js';

const BOXES = new WeakMap<VDTDocument, VDTBlock[]>();

/** The scope a caret is asked in: see `inCaretScope`. */
interface BoxScope {
  ownChapter?: number;
  pages?: { from: number; to: number };
}

/**
 * The range of the source of the smallest box that holds `offset`, among
 * the boxes of the document's own file on the pages asked. Undefined
 * outside every box.
 */
export function boxAround(doc: VDTDocument, offset: number, scope?: BoxScope): { start: number; end: number } | undefined {
  let boxes = BOXES.get(doc);
  if (!boxes) {
    boxes = doc.blocks.filter((b) => b.type === 'callout' && b.sourceStart !== undefined && b.sourceEnd !== undefined && b.sourceEnd > b.sourceStart);
    BOXES.set(doc, boxes);
  }
  let best: { start: number; end: number } | undefined;
  for (const b of boxes) {
    if (offset < b.sourceStart! || offset > b.sourceEnd!) continue;
    if (b.sourceChapter !== undefined && b.sourceChapter !== scope?.ownChapter) continue;
    if (scope?.pages && (b.pageIndex < scope.pages.from || b.pageIndex >= scope.pages.to)) continue;
    if (!best || b.sourceEnd! - b.sourceStart! < best.end - best.start) best = { start: b.sourceStart!, end: b.sourceEnd! };
  }
  return best;
}
