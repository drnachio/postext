import type { InlineSpan } from './types.js';
import { TAB_PLACEHOLDER } from './inlineFormatting.js';
import { tryPlainBlockMapping } from './inlineFormatting/plainBlockMapping.js';
import { FIRST_PLACEHOLDER, PLACEHOLDERS, computeSourceMap } from './sourceMapping/computeSourceMap.js';
import { collapsible, normalizeWhitespaceInSpans } from './sourceMapping/whitespace.js';

export { computeSourceMap };

const TAB_CODE = TAB_PLACEHOLDER.charCodeAt(0);

/**
 * Build normalized text, spans, and sourceMap for a block. The plain text is
 * whitespace-normalized to match pretext's internal normalization so that the
 * per-character `sourceMap` aligns with rendered line segments.
 */
export function buildBlockMapping(
  markdown: string,
  blockSrcStart: number,
  blockSrcEnd: number,
  rawSpans: InlineSpan[],
  /** The editing layout (`ParseOptions.editing`, #1788): the spaces of the
   *  text are kept, each with its place in the source, the ones that open
   *  it too (#1805). */
  keep = false,
  /** The block is a quotation: see `computeSourceMap`. */
  quoted = false,
  /** Source ranges that print nothing: see `computeSourceMap`. */
  extraSkips?: ReadonlyArray<readonly [number, number]>,
): { text: string; spans: InlineSpan[]; sourceMap: number[] } {
  const fast = tryPlainBlockMapping(markdown, blockSrcStart, blockSrcEnd, rawSpans, keep, quoted, extraSkips, FIRST_PLACEHOLDER, PLACEHOLDERS);
  if (fast !== null) return fast;
  const rawText = rawSpans.map((s) => s.text).join('');
  const rawSourceMap = computeSourceMap(markdown, blockSrcStart, blockSrcEnd, rawText, keep, quoted, extraSkips);

  const spans = normalizeWhitespaceInSpans(rawSpans, keep);
  const text = spans.map((s) => s.text).join('');

  // Walk the raw text building the same normalization, and project each kept
  // normalized character onto the rawSourceMap to obtain the source offset.
  const sourceMap: number[] = [];
  let inSpace = true;
  let lead = !keep;
  // Whether the last entry is a collapsed space (a tab drops it, #622).
  let collapsed = false;
  for (let i = 0; i < rawText.length; i++) {
    const ch = rawText.charCodeAt(i);
    if (ch === TAB_CODE) {
      if (collapsed) sourceMap.pop();
      sourceMap.push(rawSourceMap[i] ?? blockSrcEnd);
      inSpace = true;
      lead = true;
      collapsed = false;
      continue;
    }
    if (keep && ch === 0x20 && !lead) {
      sourceMap.push(rawSourceMap[i] ?? blockSrcEnd);
      collapsed = true;
      inSpace = true;
    } else if (collapsible(ch)) {
      if (!inSpace) {
        sourceMap.push(rawSourceMap[i] ?? blockSrcEnd);
        inSpace = true;
        collapsed = true;
      }
    } else {
      collapsed = false;
      sourceMap.push(rawSourceMap[i] ?? blockSrcEnd);
      inSpace = false;
      lead = false;
    }
  }
  if (sourceMap.length > text.length) sourceMap.length = text.length;

  return { text, spans, sourceMap };
}
