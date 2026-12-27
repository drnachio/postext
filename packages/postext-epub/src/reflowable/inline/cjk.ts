// Vertical digit cells and the space after a Japanese question mark.

import type { VDTLineSegment } from 'postext';
import { graphemesOf, verticalRuns } from 'postext';
import type { InlineContext } from './context.js';

/** Japanese marks a one-em space follows (`cjk.spaceAfterQuestion`). */
export const QUESTION = /[？！‼⁇⁈⁉]$/u;

/** What takes no space after a ？ or ！: a closing bracket or another mark. */
export const NO_AKI_BEFORE = /^[」』）〕］｝〉》】〙〗”’？！‼⁇⁈⁉]/u;

/** Whether the segment before `i` (a footnote marker glued to the mark
 *  aside) ends with a ？ or ！. */
export function afterQuestion(segs: readonly VDTLineSegment[], i: number): boolean {
  for (let j = i - 1; j >= 0; j--) {
    const prev = segs[j]!;
    if (prev.footnoteId !== undefined) continue;
    return prev.kind === 'text' && QUESTION.test(prev.text);
  }
  return false;
}

/** `text` split at the runs vertical CJK sets in one upright cell
 *  (see {@link InlineContext.tcy}): `[text, tcy][]`, in order. */
export function tcyRuns(text: string, tcy: NonNullable<InlineContext['tcy']>): [string, boolean][] {
  if (!/[0-9!?！？]/.test(text)) return [[text, false]];
  const out: [string, boolean][] = [];
  for (const run of verticalRuns(graphemesOf(text), tcy.region, tcy.uprightDigits)) {
    const cell = run.glyph.orient === 'tcy';
    const last = out[out.length - 1];
    if (last && !cell && !last[1]) last[0] += run.text;
    else out.push([run.text, cell]);
  }
  return out;
}
