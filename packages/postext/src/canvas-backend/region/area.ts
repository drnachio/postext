// A page painted over an area of its own bitmap (#1792,
// `RenderPageOptions.region`): which pages can be, the area in bitmap
// pixels, and the text that is too far from it to paint anything in it.
import type { BoundingBox, VDTBlock, VDTPage } from '../../vdt.js';

/** The options of a painting that decide whether it can be made by area. */
interface AreaOptions {
  printPreview?: unknown;
  pageNegative?: boolean;
  finishes?: string;
}

/** Whether a page painted with `options` can be painted by area: nothing
 *  of it is made from the whole bitmap. */
export function paintsByArea(page: VDTPage, options: AreaOptions): boolean {
  return !options.printPreview && !options.pageNegative && !page.dieCut && options.finishes !== 'sheen' && options.finishes !== 'map';
}

/** `region` (page coordinates) in bitmap pixels, widened to whole ones and
 *  kept inside the bitmap. */
export function bitmapArea(region: BoundingBox, inset: number, sx: number, sy: number, width: number, height: number): BoundingBox {
  const x0 = Math.max(0, Math.floor((region.x - inset) * sx));
  const y0 = Math.max(0, Math.floor((region.y - inset) * sy));
  const x1 = Math.min(width, Math.ceil((region.x + region.width - inset) * sx));
  const y1 = Math.min(height, Math.ceil((region.y + region.height - inset) * sy));
  return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
}

/** Whether a block of the flow paints nothing in `band` (flow
 *  coordinates): a block of text whose lines are more than two of its
 *  lines away from it, above or below. Everything else is painted. */
export function outsideBand(block: VDTBlock, band: BoundingBox): boolean {
  if (block.type !== 'paragraph' && block.type !== 'listItem' && block.type !== 'blockquote') return false;
  if (block.designOverlay || block.dropCap || block.callout || block.comic || block.turn || block.lines.length === 0) return false;
  const room = 2 * (block.lines[0]!.bbox.height || 0);
  if (room <= 0) return false;
  return block.bbox.y - room > band.y + band.height || block.bbox.y + block.bbox.height + room < band.y;
}
