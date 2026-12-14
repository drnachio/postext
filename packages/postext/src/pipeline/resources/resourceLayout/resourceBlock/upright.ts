// Narrowing a rotated picture's upright frame to its scaled width (for both
// upright resources on vertical pages and turned figures on horizontal pages),
// and moving a laid-out resource block along x (#1278, #2116).
import { type ResolvedResourceBlock, createBoundingBox } from '../../../../vdt.js';
import type { ResourceLayoutInput } from '../input.js';
import type { ResourceBlockLayout } from '../resourceBlock.js';

/** The share of its first width a rotated picture keeps when its frame
 *  narrows (see `narrowRotatedPicture`): it may give up a quarter, about
 *  two caption lines in a full tier or band. */
const UPRIGHT_MIN_PICTURE_SHARE = 0.75;

/**
 * Narrow a rotated picture's upright frame to the width the picture actually
 * took after fitting across the band (`input.columnWidth`). The frame is first
 * tried `maxLength` wide, which gives the picture its largest size (the
 * caption on the fewest lines). A picture shrunk by the band's cross-width (or
 * a bitmap narrower than `maxLength`) gives its excess width back, and the
 * block is laid out again at the picture's width so its caption bar, caption
 * lines and note fit the picture rather than stretching across the rest of the
 * page (or a continuous scroll surface). A narrower frame is taken only while
 * it fits the band and the picture keeps `UPRIGHT_MIN_PICTURE_SHARE` of its
 * first width; otherwise bisection finds the least width at which it still
 * does.
 */
export function narrowRotatedPicture(
  input: ResourceLayoutInput,
  maxLength: number,
  at: (length: number) => ResourceBlockLayout,
): ResourceBlockLayout {
  let length = Math.max(1, maxLength);
  let out = at(length);
  const k = input.resource.kind;
  if (k === 'bitmap' || k === 'svg' || k === 'video' || k === 'diagram') {
    const floor = out.block.bodyRect.width * UPRIGHT_MIN_PICTURE_SHARE;
    const holds = (o: ResourceBlockLayout) =>
      o.block.rotation!.height <= input.columnWidth + 0.5 && o.block.bodyRect.width >= floor;
    let settled = false;
    for (let round = 0; round < 4; round++) {
      const used = out.block.bodyRect.width;
      if (!(used > 0) || used >= length - 0.5) {
        settled = true;
        break;
      }
      const next = at(Math.max(1, used));
      if (!holds(next)) break;
      length = Math.max(1, used);
      out = next;
    }
    if (!settled) {
      let lo = Math.max(1, floor);
      let hi = length;
      for (let step = 0; step < 12 && hi - lo > 0.5; step++) {
        const mid = (lo + hi) / 2;
        const o = at(mid);
        if (holds(o)) {
          hi = mid;
          out = o;
        } else {
          lo = mid;
        }
      }
    }
  }
  return out;
}

/**
 * A resource set upright on a vertical page (see `ResourceLayoutInput.
 * upright`): a counter-clockwise rotated block whose upright frame is narrowed
 * to its picture's width. The origin is block-relative (`originX` 0, `originY`
 * the block's height in the flow), as `offsetResourceBlockToAbsolute` expects.
 */
export function layoutUprightResourceBlock(
  input: ResourceLayoutInput,
  maxLength: number,
  layoutIn: (next: ResourceLayoutInput) => ResourceBlockLayout,
): ResourceBlockLayout {
  const base: ResourceLayoutInput = { ...input, upright: undefined, rotate: 'ccw' };
  const out = narrowRotatedPicture(base, maxLength, (length) => layoutIn({ ...base, rotatedLength: length }));
  const rotation = out.block.rotation!;
  rotation.originX = 0;
  rotation.originY = out.totalHeight;
  return out;
}

/** Shift a resolved resource block's geometry right by `dx` (an inline
 *  resource narrower than its column, set per `placement.align`). */
export function shiftResourceBlockX(rb: ResolvedResourceBlock, dx: number): void {
  if (!dx) return;
  rb.bodyRect = createBoundingBox(rb.bodyRect.x + dx, rb.bodyRect.y, rb.bodyRect.width, rb.bodyRect.height);
  for (const ln of [...rb.captionLines, ...rb.noteLines, ...rb.continuesLines]) ln.bbox.x += dx;
  if (rb.captionBar) rb.captionBar.rect.x += dx;
  if (rb.table) {
    for (const cell of rb.table.cells) {
      cell.rect.x += dx;
      if (cell.image) cell.image.rect.x += dx;
      for (const cl of cell.lines) cl.bbox.x += dx;
    }
  }
}
