/**
 * The box a print-on-demand platform keeps on the back cover for its
 * barcode (#1775): where it falls on a sheet, the text frame that stops
 * above it, and what of a design stands in it.
 */

import type { CoverConfig, SheetRect } from '../types/output/cover.js';
import type { BarcodeBox } from '../types/output/production.js';
import { coverElementRect } from './coverDesign.js';
import type { ProductionSheet } from './geometry.js';

/** The box on a sheet, mm from the sheet's top-left: in the back panel's
 *  corner by the spine and the foot, whichever side the spine is on. */
export function barcodeBoxRect(sheet: ProductionSheet, box: BarcodeBox): SheetRect | undefined {
  const back = sheet.zones.find((z) => z.name === 'back');
  const spine = sheet.zones.find((z) => z.name === 'spine');
  if (!back || !spine) return undefined;
  const r = back.rect;
  const spineOnRight = spine.rect.x >= r.x + r.width - 0.01;
  const x = spineOnRight ? r.x + r.width - box.fromSpine - box.width : r.x + box.fromSpine;
  return { x, y: r.y + r.height - box.fromFoot - box.height, width: box.width, height: box.height };
}

const meets = (a: SheetRect, b: SheetRect): boolean =>
  a.x < b.x + b.width - 0.01 && b.x < a.x + a.width - 0.01 && a.y < b.y + b.height - 0.01 && b.y < a.y + a.height - 0.01;

/** What of a design stands in the box: pictures, catalogues, logos and
 *  text boxes, by id or name. Boxes and shapes may run under it as
 *  ground; the platform prints a white box over them. */
export function barcodeBoxClutter(
  sheet: ProductionSheet,
  cover: Omit<CoverConfig, 'sheets'> | undefined,
  box: SheetRect,
  textBoxes: ReadonlyMap<string, SheetRect>,
): string[] {
  const out: string[] = [];
  for (const el of [...(cover?.elements ?? []), ...(cover?.effects ?? []), ...(cover?.logos ?? [])]) {
    if (el.kind !== 'image' && el.kind !== 'catalogue') continue;
    const rect = coverElementRect(sheet, el);
    if (rect && meets(rect, box)) out.push(el.id);
  }
  for (const [name, rect] of textBoxes) if (meets(rect, box)) out.push(name);
  return out;
}

/** The height a frame over `safe` keeps so it ends above the box, or
 *  undefined when the box is not under it. */
export function heightAboveBox(safe: SheetRect, box: SheetRect): number | undefined {
  if (!meets(safe, box)) return undefined;
  return Math.max(0, box.y - safe.y);
}
