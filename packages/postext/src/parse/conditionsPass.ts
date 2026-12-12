// The conditions pass of a parse (#1960): the version of the text the
// parser reads (`conditions/apply.ts`), and its offsets mapped back.

import { applyConditions } from '../conditions/apply.js';
import type { ContentBlock, ParseIssue, ParseOptions } from './types.js';
import { attachIndexMarks, remapParseOffsets, type IndexMarkExtraction } from './indexMarks.js';

/** No declared axis, the `pdf` output: what a text with condition marks is
 *  read against when the parse is given no conditions. */
const NO_CONDITIONS = { axes: {}, values: { output: 'pdf' }, variables: {} };

/** The text the parser reads, and its offsets back to `markdown` when the
 *  conditions changed it. */
export function conditionsPass(markdown: string, options?: ParseOptions): { text: string; toOriginal?: (offset: number) => number } {
  const applied = applyConditions(markdown, options?.conditions ?? NO_CONDITIONS);
  return applied ? { text: applied.text, toOriginal: applied.toOriginal } : { text: markdown };
}

/** Two offset maps one after the other: `inner` (the index marks') maps
 *  into the text `outer` (the conditions') maps back to the Markdown. */
export function composeOffsets(outer?: (offset: number) => number, inner?: (offset: number) => number): (offset: number) => number {
  if (outer && inner) return (offset) => outer(inner(offset));
  return outer ?? inner ?? ((offset) => offset);
}

/** Attach the index marks a parse took out and map its offsets back to the
 *  Markdown as written, through the conditions' map when they ran. */
export function finishRead(
  result: { blocks: ContentBlock[]; issues: ParseIssue[] },
  conditionsToOriginal: ((offset: number) => number) | undefined,
  marks: IndexMarkExtraction | null | undefined,
): void {
  if (marks) attachIndexMarks(result.blocks, marks.marks);
  remapParseOffsets(result, composeOffsets(conditionsToOriginal, marks?.toOriginal));
}
