// The first-line indent a paragraph is set with: flush after a heading, a
// `:::space` line or at the head of a box when the body text says so, and
// after a display formula when the paragraph continues the one it cut.
// Split out of measureContentBlock.ts (#2020).
import type { ContentBlock } from '../../../parse/index.js';
import type { ResolvedConfig } from '../../../vdt.js';
import { isMarkerBlock } from '../buildHelpers.js';
import { containerStartOf } from './helpers.js';
import { flowIsAsked, leftTheFlow } from './flowReads.js';
import type { BlockMeasureContext } from './types.js';

/** What may set a paragraph flush looking back from it: a heading or a
 *  `:::space` line before it (`opener`), and whether it is the first
 *  paragraph of a box (`inBox`). A box that
 *  left the flow (set in the side column, floated or fixed) and a floated
 *  figure are no block before it in its column: they are looked past
 *  (EF-67). A box that ends before the paragraph is no head of a box: its
 *  text is the block before it. */
export function flushOpener(
  contentBlocks: readonly ContentBlock[],
  blockIdx: number,
  ctx: Pick<BlockMeasureContext, 'leftFlow' | 'floatedIds'>,
): { opener?: 'heading' | 'space'; inBox: boolean } {
  let prevIdx = blockIdx - 1;
  let afterSpace = false;
  let inBox = false;
  // Boxes closed between the paragraph and the block looked at.
  let closed = 0;
  while (prevIdx >= 0) {
    const prev = contentBlocks[prevIdx]!;
    if (prev.type === 'containerEnd' && flowIsAsked(ctx.leftFlow)) {
      const start = containerStartOf(contentBlocks, prevIdx);
      if (start !== undefined && leftTheFlow(ctx.leftFlow, start)) {
        prevIdx = start - 1;
        continue;
      }
    }
    if (prev.type === 'resourceBlock' && prev.resourceId !== undefined && ctx.floatedIds.has(prev.resourceId)) {
      prevIdx--;
      continue;
    }
    if (prev.type !== 'directive' && !isMarkerBlock(prev)) break;
    if (prev.directiveName === 'space') afterSpace = true;
    if (prev.type === 'containerEnd') closed++;
    else if (prev.type === 'containerStart') {
      if (closed > 0) closed--;
      else if (prev.containerName === 'callout') inBox = true;
    }
    prevIdx--;
  }
  if (afterSpace) return { opener: 'space', inBox };
  if (prevIdx >= 0 && contentBlocks[prevIdx]!.type === 'heading') return { opener: 'heading', inBox };
  return { inBox };
}

/** The first-line indent of a block measured with `indent`. Only regular
 *  paragraphs without hanging indent are set flush; list items and
 *  hanging-indent paragraphs keep theirs.
 *
 *  - After a heading or a `:::space` line, with
 *    `bodyText.indentAfterHeading: false`: the typographic convention of
 *    many scientific publications and book styles.
 *  - At the head of a box (#2020), with `bodyText.indentFirstInBox: false`
 *    (the default when `indentAfterHeading` is `false`): the box opens its
 *    text as a heading does.
 *  - After a display formula (EF-85): a paragraph written right under the
 *    closing `$$` continues the one the formula interrupted, and is set
 *    flush as in TeX; with `math.indentAfterDisplay: false`, so is any
 *    paragraph that follows a display formula. */
export function firstLineIndentOf(
  indent: number,
  rawBlock: ContentBlock,
  blockIdx: number,
  vdtType: string,
  hangingIndent: boolean | undefined,
  resolved: ResolvedConfig,
  ctx: BlockMeasureContext,
): number {
  if (vdtType !== 'paragraph' || hangingIndent || indent === 0) return indent;
  const body = resolved.bodyText;
  if (blockIdx > 0 && (!body.indentAfterHeading || !body.indentFirstInBox)) {
    const { opener, inBox } = flushOpener(ctx.contentBlocks, blockIdx, ctx);
    if ((opener !== undefined && !body.indentAfterHeading) || (inBox && !body.indentFirstInBox)) return 0;
  }
  if (rawBlock.continuesParagraph) return 0;
  if (!resolved.math.indentAfterDisplay && ctx.contentBlocks[blockIdx - 1]?.type === 'mathDisplay') return 0;
  return indent;
}
