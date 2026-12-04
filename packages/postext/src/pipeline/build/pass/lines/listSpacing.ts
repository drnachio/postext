// Column balancing's list-spacing lever (`headings.balancing.shrinkListSpacing`,
// #1768): a list's top margin and item spacing are off the grid, so the item
// at a column's foot can fall a fraction of a line short of one more line.
// The lever takes that space back in the column, by just what the line needs.
import type { VDTBlock, VDTColumn } from '../../../../vdt.js';
import { offsetBlock } from '../../../callouts/calloutLayout/geometry.js';
import { chooseParagraphSplit, type OrphanWidowConfig } from '../../../blocks/orphanWidow.js';

/** Tolerance against floating-point drift, as the line room uses. */
const EPS = 0.01;

/** What the lever needs to know about the item being set. */
export interface ListSpacingInput {
  col: VDTColumn;
  /** Space above the item now (its list's top margin or item spacing). */
  spacingBefore: number;
  /** Whether that space is the list's top margin (the item opens the
   *  list), not the space between two items. */
  opensList: boolean;
  /** The item's list opens on a grid line (`snapTopToGrid`): its top
   *  space is the grid's, not the list's to give. */
  snapTop: boolean;
  /** Lines of the item still to set. */
  lineCount: number;
  lineHeight: number;
  canSplit: boolean;
  split: OrphanWidowConfig;
}

/** What the lever decided: the space taken from above this item and from
 *  above the items already set in the column, per block to move up. */
export interface ListSpacingShrink {
  /** Taken from the space above this item. */
  fromSpacing: number;
  /** Taken above each block set earlier in the column (cumulative moves
   *  are applied by `applyListSpacingShrink`). */
  placed: { block: VDTBlock; px: number }[];
  total: number;
}

/** The run of list items closing `col` (hidden blocks skipped), with the
 *  space above each: the list's top margin above the first, the item
 *  spacing between the others. */
function trailingListGaps(col: VDTColumn): { block: VDTBlock; gap: number; opensList: boolean }[] {
  const visible = col.blocks.filter((b) => !b.hidden);
  let start = visible.length;
  while (start > 0 && visible[start - 1]!.type === 'listItem' && visible[start - 1]!.containerId === undefined) start--;
  const out: { block: VDTBlock; gap: number; opensList: boolean }[] = [];
  for (let i = start; i < visible.length; i++) {
    const b = visible[i]!;
    const prev = visible[i - 1];
    // A list item opening the column (or a continuation there) has no space
    // above it to give.
    if (!prev || b.id.includes('-cont-')) continue;
    const gap = b.bbox.y - (prev.bbox.y + prev.bbox.height);
    if (gap > EPS) out.push({ block: b, gap, opensList: i === start });
  }
  return out;
}

/** How many lines of the item stay in a column with room for `fit` lines
 *  (the orphan and widow rules), or all of them when they fit whole. */
function linesKept(input: ListSpacingInput, fit: number): number {
  if (input.lineCount <= fit) return input.lineCount;
  if (!input.canSplit || fit < 1) return 0;
  return chooseParagraphSplit(input.lineCount, fit, input.split).splitAt;
}

/**
 * Whether taking back some of the list's off-grid space in the column lets
 * the item keep one more line there, and how much to take from where.
 * `null` when the room is already a whole number of lines, when the
 * column's list space is not enough, or when the rules would not keep the
 * extra line anyway.
 */
export function planListSpacingShrink(input: ListSpacingInput): ListSpacingShrink | null {
  const { col, spacingBefore, lineHeight } = input;
  const room = col.availableHeight - spacingBefore;
  const fit = Math.max(0, Math.floor((room + EPS) / lineHeight));
  if (input.lineCount <= fit) return null;
  const need = (fit + 1) * lineHeight - room;
  if (!(need > EPS)) return null;
  if (linesKept(input, fit + 1) <= linesKept(input, fit)) return null;

  // The givers: the list's top margin first, then the item spacing, evenly.
  const gaps = trailingListGaps(col);
  type Giver = { block: VDTBlock | null; gap: number; top: boolean };
  const givers: Giver[] = gaps
    .filter((g) => !(g.opensList && input.snapTop))
    .map((g) => ({ block: g.block, gap: g.gap, top: g.opensList }));
  if (spacingBefore > EPS && !(input.opensList && input.snapTop)) {
    givers.push({ block: null, gap: spacingBefore, top: input.opensList });
  }
  const capacity = givers.reduce((s, g) => s + g.gap, 0);
  if (capacity + EPS < need) return null;

  const taken = new Map<Giver, number>();
  let left = need;
  for (const g of givers.filter((x) => x.top)) {
    const t = Math.min(g.gap, left);
    taken.set(g, t);
    left -= t;
  }
  // Even shares between items, a smaller gap giving all it has and the
  // others the rest.
  let items = givers.filter((x) => !x.top).sort((a, b) => a.gap - b.gap);
  while (left > EPS / 10 && items.length > 0) {
    const share = left / items.length;
    const smallest = items[0]!;
    if (smallest.gap <= share) {
      taken.set(smallest, smallest.gap);
      left -= smallest.gap;
      items = items.slice(1);
      continue;
    }
    for (const g of items) taken.set(g, share);
    left = 0;
  }

  let fromSpacing = 0;
  const placed: { block: VDTBlock; px: number }[] = [];
  for (const [g, px] of taken) {
    if (!(px > 0)) continue;
    if (g.block === null) fromSpacing += px;
    else placed.push({ block: g.block, px });
  }
  return { fromSpacing, placed, total: need };
}

/** Moves the blocks of `col` up by the space the plan takes above them
 *  (each block by everything taken at or above it) and gives the column
 *  that room back. The space above the item being set is the caller's. */
export function applyListSpacingShrink(col: VDTColumn, plan: ListSpacingShrink): void {
  if (plan.placed.length === 0) return;
  const at = new Map(plan.placed.map((p) => [p.block, p.px]));
  let shift = 0;
  for (const b of col.blocks) {
    shift += at.get(b) ?? 0;
    if (shift > 0) offsetBlock(b, 0, -shift);
  }
  col.availableHeight += shift;
}
