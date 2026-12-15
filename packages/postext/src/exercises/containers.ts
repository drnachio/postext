// The room across an exercise has where its fence stands (#2206): the
// column, less every box written around the fence and narrowed to one
// sub-column by every `:::columns` group around it, as the layout will set
// them. Drawn parts (grids, answer areas) are sized from it.
import type { ContentBlock } from '../parse/index.js';
import { parseLengthText } from '../defaults/text/tabStops.js';
import { dimensionToPx } from '../units.js';

/** What the containers around a fence take from its room, from the config. */
export interface ContainerRooms {
  /** The room a box style takes across (padding, stripe, icon and marker
   *  columns, the frame's line), points, by style id. */
  boxInsets: ReadonlyMap<string, number>;
  /** A box style's gap between the sub-columns of a group, points, and its
   *  text's size (the `em` a fence's `gap` is read in), by style id. */
  boxColumnGaps: ReadonlyMap<string, number>;
  boxEms: ReadonlyMap<string, number>;
  /** The style a `:::callout` with no known `type` takes. */
  defaultBox?: string;
  /** A group in the running text: its gap (a body line) and whether such
   *  groups are set at all (`layout.flowColumns`). */
  textColumnGapPt: number;
  textEmPt: number;
  flowColumns: boolean;
}

/** Most sub-columns a `:::columns` group sets. */
const MAX_COLUMNS = 6;

/**
 * The room across at each block of `blocks` (by index), points: `measurePt`
 * less the boxes around it, a sub-column of the groups around it. The
 * exercise's own style `box` is not counted here.
 */
export function roomsAcross(blocks: readonly ContentBlock[], measurePt: number, rooms: ContainerRooms | undefined): number[] {
  const out = new Array<number>(blocks.length).fill(measurePt);
  if (!rooms) return out;
  const stack: { id: number | undefined; room: number; box: string | undefined }[] = [];
  let room = measurePt;
  let box: string | undefined;
  blocks.forEach((b, i) => {
    out[i] = room;
    if (b.type === 'containerStart' && (b.containerName === 'callout' || b.containerName === 'columns')) {
      stack.push({ id: b.containerId, room, box });
      if (b.containerName === 'callout') {
        const type = b.containerAttrs?.type;
        box = type !== undefined && rooms.boxInsets.has(type) ? type : rooms.defaultBox;
        room = Math.max(1, room - (box !== undefined ? rooms.boxInsets.get(box) ?? 0 : 0));
      } else if (box !== undefined || rooms.flowColumns) {
        const count = Math.min(MAX_COLUMNS, Math.max(1, Number.parseInt(b.containerAttrs?.count ?? '2', 10) || 2));
        const em = box !== undefined ? rooms.boxEms.get(box) ?? rooms.textEmPt : rooms.textEmPt;
        const fallback = box !== undefined ? rooms.boxColumnGaps.get(box) ?? rooms.textColumnGapPt : rooms.textColumnGapPt;
        const typed = b.containerAttrs?.gap !== undefined ? parseLengthText(b.containerAttrs.gap) : undefined;
        // Points: a length read at 72 dpi.
        const gap = typed ? dimensionToPx(typed, 72, em) : fallback;
        room = Math.max(1, (room - (count - 1) * (Number.isFinite(gap) && gap >= 0 ? gap : fallback)) / count);
      }
    } else if (b.type === 'containerEnd' && (b.containerName === 'callout' || b.containerName === 'columns')) {
      // The container closing: the room of the one it was opened in.
      const k = stack.map((s) => s.id).lastIndexOf(b.containerId);
      if (k >= 0) {
        ({ room, box } = stack[k]!);
        stack.length = k;
      }
    }
  });
  return out;
}
