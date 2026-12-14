// The conditions pass of a parse (#1960): the version of the text the
// parser reads (`conditions/apply.ts`), and its offsets mapped back.

import { applyConditions } from '../conditions/apply.js';
import { applyGlossaryUses } from '../glossary/uses.js';
import { applyMathMLInput } from '../math/mathmlInput/pass.js';
import type { ContentBlock, ParseIssue, ParseOptions } from './types.js';
import { attachIndexMarks, remapParseOffsets, type IndexMarkExtraction } from './indexMarks.js';

/** No declared axis, the `pdf` output: what a text with condition marks is
 *  read against when the parse is given no conditions. */
const NO_CONDITIONS = { axes: {}, values: { output: 'pdf' }, variables: {} };

/** The text the parser reads, and its offsets back to `markdown` when the
 *  conditions (#1960), the glossary uses (#1961) or MathML (#2105) changed
 *  it. */
export function conditionsPass(markdown: string, options?: ParseOptions): { text: string; toOriginal?: (offset: number) => number } {
  const applied = applyConditions(markdown, options?.conditions ?? NO_CONDITIONS);
  const text = applied ? applied.text : markdown;
  const uses = applyGlossaryUses(text, options?.glossary ?? NO_GLOSSARY);
  const read = uses ? { text: uses.text, toOriginal: composeOffsets(applied?.toOriginal, uses.toOriginal) } : applied ? { text, toOriginal: applied.toOriginal } : { text };
  const mathml = options?.mathml ? applyMathMLInput(read.text) : undefined;
  if (!mathml) return read;
  return { text: mathml.text, toOriginal: composeOffsets(read.toOriginal, mathml.toOriginal) };
}

/** Uses read with the defaults when the parse is given no glossary. */
const NO_GLOSSARY = { config: { firstUse: { scope: 'book', form: 'long-short', italic: false }, link: 'first' } } as const;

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
  if (marks) {
    // The marks were read in the rewritten text: their offsets go back to
    // the Markdown as the blocks' do.
    if (conditionsToOriginal) {
      for (const { mark } of marks.marks) {
        mark.sourceStart = conditionsToOriginal(mark.sourceStart);
        mark.sourceEnd = conditionsToOriginal(mark.sourceEnd);
        if (mark.anchor >= 0) mark.anchor = conditionsToOriginal(mark.anchor);
      }
    }
    attachIndexMarks(result.blocks, marks.marks);
  }
  remapParseOffsets(result, composeOffsets(conditionsToOriginal, marks?.toOriginal));
}
