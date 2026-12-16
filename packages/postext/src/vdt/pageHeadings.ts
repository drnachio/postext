import type { VDTBlock } from './blocks.js';
import type { VDTPage } from './pages.js';

/** A continuation of a heading cut across columns: it is listed where it
 *  starts. */
const CONTINUED = /-cont-\d+$/;

/** The key of a heading's source: its content index in the chapter it
 *  came from. Undefined for a heading with no content index. */
function sourceKey(block: VDTBlock): string | undefined {
  return block.contentIndex === undefined ? undefined : `${block.sourceChapter ?? ''}:${block.contentIndex}`;
}

/**
 * The heading blocks of a page in reading order (#2277): those of its
 * columns, in column order, and those of its floats (the frames of a
 * composed page, a floated box) merged in by source order: each float
 * heading goes before the first column heading that comes later in the
 * source. Hidden (structural) headings are included. Each heading appears
 * once, where it starts: a piece continued from another column (`-cont-`)
 * is left out, and so is a heading whose source `seen` already holds
 * (pass one set for every page of a document to list a heading cut across
 * pages once).
 */
export function pageHeadingBlocks(page: Pick<VDTPage, 'columns' | 'floats'>, seen: Set<string> = new Set()): VDTBlock[] {
  const take = (block: VDTBlock): boolean => {
    if (block.type !== 'heading' || CONTINUED.test(block.id)) return false;
    const key = sourceKey(block);
    if (key === undefined) return true;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  };
  const columns: VDTBlock[] = [];
  for (const col of page.columns) for (const block of col.blocks) if (take(block)) columns.push(block);
  const floats = (page.floats ?? []).filter(take);
  if (floats.length === 0) return columns;
  const at = (b: VDTBlock): number => b.contentIndex ?? Infinity;
  floats.sort((a, b) => (at(a) === at(b) ? 0 : at(a) < at(b) ? -1 : 1));
  const out: VDTBlock[] = [];
  let f = 0;
  for (const block of columns) {
    const index = block.contentIndex;
    if (index !== undefined) while (f < floats.length && at(floats[f]!) < index) out.push(floats[f++]!);
    out.push(block);
  }
  while (f < floats.length) out.push(floats[f++]!);
  return out;
}
