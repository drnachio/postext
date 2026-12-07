// The levers of column balancing, as the layout ahead of a letter reads
// them (#1824, #1842): the line a lever gave a paragraph, and the lines the
// build may ask of one it did not.
import type { VDTBlock, VDTDocument, VDTPage } from '../vdt.js';
import { collectColumnGaps } from '../pipeline/columns/columnBalancing/columnGaps.js';
import { near } from './alike.js';

/** The line a balancing lever gave a paragraph or took from it
 *  (`VDTBalancing.extraLines`), and whether it took it with no tracking. */
export interface Lever {
  lines: number;
  untracked: boolean;
}

/** The lever of `part`'s paragraph and of `other`'s is the same one. */
export const sameLever = (part: VDTBlock, other: VDTBlock): boolean =>
  part.balancing?.extraLines === other.balancing?.extraLines && near(part.balancing?.tracking ?? 0, other.balancing?.tracking ?? 0);

/**
 * The lines the build may ask of `part`, a paragraph no lever was used on
 * (#1824): one more (1), and one fewer (-1) with `fillShortColumns`; none
 * where no lever asks.
 *
 * Column balancing offers a line to the paragraphs that stand whole in a
 * column that ends short, and keeps it on the first that takes it
 * (`proposeBalanceLines`, `measureLooseParagraph`). All it reads of a
 * paragraph is how many lines it has, as it is and with the line asked of
 * it. A key that leaves it on its lines changes the first of those for no
 * pass; where the second is the same too, every pass of the build decides
 * as it did, and the levers stay where they were. Where it is not (the
 * paragraph can take the line now, or no longer can), the build may bring
 * the lever here or take it elsewhere, which a paragraph laid out alone
 * does not tell: the caller asks both and waits for the build when they
 * differ.
 *
 * A column was offered levers if it ends short with this paragraph among
 * those it offers the line to (`collectColumnGaps`), or if a lever was
 * used on its page or on a page before it: what closed the column's gap
 * may be a line an earlier column passed on. A box moved down into the
 * room under its foot where it closes a column (`trailingCallout`) is not
 * one: it passes no line on, and a column whose box takes its room offers
 * its paragraphs no line (`takeBoxRoom` comes before them in either
 * `closingBox` order). Nor is one in a column after the paragraph's on
 * its page, where the columns share nothing but the page (no float, no
 * band cut level, no box across them): a later column passes no line
 * back. #1842: a box closing the chapter's last page had every paragraph
 * of the chapter asked, on every key, and a heading set lower in the
 * column beside, every paragraph of the column before it.
 */
export function linesAsked(document: VDTDocument, part: VDTBlock): readonly number[] {
  const balancing = document.config?.headings?.balancing;
  if (!balancing?.enabled || !balancing.looseParagraphs || !document.config.bodyText?.optimalLineBreaking) return NO_LINES;
  if (part.type !== 'paragraph' || part.containerId !== undefined || part.lines.length < 2) return NO_LINES;
  if (!document.pages[part.pageIndex]?.columns[part.columnIndex]?.blocks.includes(part)) return NO_LINES;
  const asked = balancing.fillShortColumns ? LONGER_OR_SHORTER : LONGER;
  for (let p = 0; p <= part.pageIndex; p++) {
    const page = document.pages[p]!;
    const last = p === part.pageIndex && columnsApart(page) ? part.columnIndex : Infinity;
    if (page.floats?.some(levelled) || page.columns.some((c, i) => i <= last && c.blocks.some(levelled))) return asked;
  }
  const gap = collectColumnGaps(document, NO_PAGES).find((g) => g.pageIndex === part.pageIndex && g.columnIndex === part.columnIndex);
  return gap !== undefined && gap.gapLines > 0 && gap.candidates.some((c) => c.kind === 'looseParagraph' && c.contentIndex === part.contentIndex) ? asked : NO_LINES;
}

/** Whether a lever used on `b` may have closed a column's gap (see
 *  {@link linesAsked}): any but a box moved down where it closes its
 *  column. */
function levelled(b: VDTBlock): boolean {
  const levers = b.balancing?.levers;
  return levers !== undefined && !(levers.length > 0 && levers.every((lever) => lever === 'trailingCallout'));
}

/** Whether the text columns of `page` share nothing but the page: no
 *  float over them, no band cut level, no column but a text column. What
 *  is set in one of them then decides nothing of a column before it. */
function columnsApart(page: VDTPage): boolean {
  return !page.floats?.length && page.columns.every((c) => (c.kind ?? 'text') === 'text' && c.band === undefined && !c.bandCapped && !c.trailingCap);
}

const NO_PAGES: ReadonlySet<number> = new Set();
export const NO_LINES: readonly number[] = [];
const LONGER: readonly number[] = [1];
const LONGER_OR_SHORTER: readonly number[] = [1, -1];
