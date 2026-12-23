// Give a wider substitute face room on the free side of the measured
// title. The opposite edge stays pinned to its original place.
import type { DisplayItem, DisplayRect } from '../../paint/displayList/types.js';
import { mapRect, type Frame } from '../../paint/displayList/frame.js';

type TextItem = Extract<DisplayItem, { kind: 'text' }>;
const EPS = 0.01;

/** Physical bounds of neighbors, including text on a vertical sheet.
 *  The rest of the Word layer planner works in unturned coordinates. */
export function sheetRects(items: readonly DisplayItem[], rects: DisplayRect[]): DisplayRect[] {
  if (!items.some(i => 'rotate' in i && i.rotate)) return rects;
  return rects.map((r, i) => {
    const item = items[i]!;
    if (!('rotate' in item) || !item.rotate) return r;
    const theta = item.rotate * Math.PI / 180;
    const sin = Math.abs(Math.sin(theta));
    const cos = Math.abs(Math.cos(theta));
    const width = r.width * cos + r.height * sin;
    const height = r.height * cos + r.width * sin;
    return { x: r.x + (r.width - width) / 2, y: r.y + (r.height - height) / 2, width, height };
  });
}

/** Keep an inset label within its padding. For a title that starts at
 *  the edge of its slot, let only the unpinned side use empty room. */
export function extendTitle(box: DisplayRect, item: TextItem, rects: readonly DisplayRect[]): void {
  const callout = item.role === 'callout';
  if (!callout && item.role !== 'heading' && item.role !== 'opener') return;
  const vertical = callout && item.rotate === 90 && item.lines.every(l => l.vertical);
  if ((item.rotate && !vertical) || (callout && item.clip)) return;
  const slot = item.bbox;
  const rtl = callout && !vertical && item.lines[0]?.rtl === true;
  if (item.lines.some(l => !!l.rtl !== rtl || !!l.vertical !== vertical ||
    (rtl ? l.align !== 'right' || Math.abs(l.x + l.width - (slot.x + slot.width)) > EPS
         : l.align !== 'left' || Math.abs(l.x - slot.x) > EPS))) return;
  let left = slot.x;
  let right = slot.x + slot.width;
  const oldRight = box.x + box.width;
  if (rtl ? left >= box.x : right <= oldRight) return;
  // Rotate page obstacles back around the original slot centre.
  const cx = slot.x + slot.width / 2;
  const cy = slot.y + slot.height / 2;
  const unturn: Frame | undefined = vertical ? [0, -1, 1, 0, cx - cy, cx + cy] : undefined;
  for (const rect of rects) {
    const r = unturn ? mapRect(unturn, rect) : rect;
    if (Math.min(box.y + box.height, r.y + r.height) - Math.max(box.y, r.y) <= EPS) continue;
    if (rtl) {
      const edge = r.x + r.width;
      if (edge < right - EPS && edge > left) left = edge;
    } else if (r.x > left + EPS && r.x < right) {
      right = r.x;
    }
  }
  if (rtl) {
    box.x = Math.min(left, box.x);
    box.width = oldRight - box.x;
  } else {
    box.width = Math.max(box.width, right - box.x);
  }
}
