/**
 * Page role classification. Runs once after placement (at the top of
 * `buildHeadersAndFooters`) and stamps `page.role` so design slots can filter
 * elements per page kind (`DesignElement.pages`).
 *
 * Roles, in precedence order:
 *  - `'blank'`  — parity / force-blank padding pages;
 *  - `'part'`   — part-divider pages (`page.partInfo` set), even when the
 *                 body column is empty (the opener design is the content);
 *  - `'comic'`  — a comic page (`page.comic` set, `:::page`);
 *  - `'composed'` — a composed page (`page.composed` set, `::::page`);
 *  - `'plate'`  — a full-page plate set to the trim or the bleed covers it
 *                 (#1461): design elements skip it unless they name it;
 *  - `'blank'`  — any other page with no content at all (no column blocks
 *                 and no floats);
 *  - `'opener'` — the first block in reading order is a heading whose level
 *                 spans the page or forces a page break before it: the
 *                 first page of a chapter;
 *  - `'body'`   — everything else.
 */

import type { PageRole } from '../../types.js';
import type { ResolvedConfig, VDTBlock, VDTDocument, VDTPage } from '../../vdt.js';
import { createHeadingLevelResolver, flowHeadingStyleId, type HeadingLevelResolver } from '../sections/headingStyles.js';
import { standsAsMade } from '../build/passMade.js';

/** First block of the page in reading order (columns in index order), or
 *  `undefined` when the page holds no column content. */
function firstBlockInReadingOrder(page: VDTPage): VDTBlock | undefined {
  for (const col of page.columns) {
    if (col.blocks.length > 0) return col.blocks[0];
  }
  return undefined;
}

/** The edge a full-page plate on `page` reaches (#1461), when one is set
 *  to the trim or the bleed. */
export function edgePlateOf(page: VDTPage): 'trim' | 'bleed' | undefined {
  for (const b of page.floats ?? []) {
    const rb = b.resourceBlock;
    if (rb?.plateArea && !rb.rotation) return rb.plateArea;
  }
  return undefined;
}

function pageIsEmpty(page: VDTPage): boolean {
  if (page.floats && page.floats.length > 0) return false;
  return page.columns.every((c) => c.blocks.length === 0);
}

/** Classify one page. Pure — does not mutate the page. */
export function classifyPage(
  page: VDTPage,
  resolved: ResolvedConfig,
  levels: HeadingLevelResolver = createHeadingLevelResolver(resolved),
): PageRole {
  if (page.blankForParity || page.blankForForce) return 'blank';
  if (page.partInfo) return 'part';
  if (page.comic) return 'comic';
  if (page.composed) return 'composed';
  if (edgePlateOf(page)) return 'plate';
  if (pageIsEmpty(page)) return 'blank';
  const first = firstBlockInReadingOrder(page);
  if (first && first.type === 'heading' && first.headingLevel !== undefined) {
    const level = levels.forLevel(first.headingLevel, flowHeadingStyleId(first));
    if (level && (level.span === 'page' || level.breakBefore.enabled)) return 'opener';
  }
  return 'body';
}

/** Stamp `page.role` on every page of `doc`. */
export function classifyPages(doc: VDTDocument, resolved: ResolvedConfig = doc.config): void {
  const levels = createHeadingLevelResolver(resolved);
  for (const page of doc.pages) {
    // A page kept from the build before has its role (#1639).
    if (standsAsMade(page)) continue;
    page.role = classifyPage(page, resolved, levels);
  }
}
