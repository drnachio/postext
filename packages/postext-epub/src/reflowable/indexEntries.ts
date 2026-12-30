import type { VDTBlock } from 'postext';

// A glossary can link to the page where the term was used. Keep the
// explicit entry type when inferring an index from page links.
const mightBeIndex = (block: VDTBlock): boolean => block.glossEntry === undefined && block.bibEntry === undefined;
const hasPageLink = (block: VDTBlock): boolean => block.lines.some((l) => l.segments?.some((g) => g.pageLink !== undefined));
const rangeKey = (block: VDTBlock): string => `${block.sourceStart ?? ''}:${block.sourceEnd ?? ''}`;

/** All entries of a printed `:::index` carry its source range, including
 *  cross-references (`See …`) that have no page links of their own. */
export function indexEntriesOf(blocks: readonly VDTBlock[]): (block: VDTBlock) => boolean {
  const ranges = new Set<string>();
  for (const b of blocks) {
    if (mightBeIndex(b) && b.sourceStart !== undefined && hasPageLink(b)) ranges.add(rangeKey(b));
  }
  return (block) => block.indexLevel !== undefined || (mightBeIndex(block)
    && (hasPageLink(block) || (block.sourceStart !== undefined && ranges.has(rangeKey(block)))));
}
