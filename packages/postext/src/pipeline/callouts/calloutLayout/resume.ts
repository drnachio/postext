/**
 * Where a cut paragraph goes on, as a position in its text (#2275).
 *
 * A box cut inside a paragraph used to record how many of the paragraph's
 * lines the fragment before the cut set, and the fragment after it dropped
 * as many of its own. Both fragments set the paragraph the same way only
 * when they set it in the same style at the same width. A composed page's
 * frames each set the story they share in their own style (font,
 * tracking, padding, list indent): the receiving frame breaks the
 * paragraph into other lines, and dropping a count of them lost or
 * repeated words at the cut. The cut now also records the offset in the
 * paragraph's plain text where its first line past the cut starts
 * (`CalloutCut.resume`). The fragment after it starts at the line of its
 * own setting that starts there; when none does, it sets the paragraph
 * again with a line forced to start there (`MeasureBlockOptions.breakAt`),
 * which every breaker honours, so each word is set by exactly one
 * fragment.
 *
 * The offset leaves the heading number out (`VDTBlock.plainPrefixLen`): a
 * frame may number the heading in another style.
 */
import type { VDTBlock, VDTLine } from '../../../vdt.js';

/** The `resume` of a cut after the first `line` lines of `block` (a child
 *  as this fragment laid it), when its line `line` knows where it starts. */
export function resumeAt(block: Pick<VDTBlock, 'lines' | 'plainPrefixLen'>, line: number): { resume?: number } {
  const start = block.lines[line]?.plainStart;
  return start === undefined ? {} : { resume: Math.max(0, start - (block.plainPrefixLen ?? 0)) };
}

/** Where the text of each line of `block` starts, as `resumeAt` gives it. */
export function lineResumes(block: Pick<VDTBlock, 'lines' | 'plainPrefixLen'>): (number | undefined)[] {
  return block.lines.map((_, i) => resumeAt(block, i).resume);
}

/** The index of the line of `lines` that starts at `resume` (an offset
 *  without the heading number, which is `prefixLen` long in this
 *  setting), or -1 when none does. `hint` (the line count the cut
 *  carries) is tried first. */
export function lineStartingAt(lines: readonly Pick<VDTLine, 'plainStart'>[], prefixLen: number, resume: number, hint?: number): number {
  const at = resume + prefixLen;
  if (hint !== undefined && lines[hint]?.plainStart === at) return hint;
  return lines.findIndex((l) => l.plainStart === at);
}

/** The last piece of a remeasured prefix can end on whitespace. The
 *  breaker may put that space alone on a final line before the forced cut.
 *  Both that empty line and the next word then start at the cut. Only
 *  discard the former when the latter actually consumes text (#2496). */
export function lineAfterForcedCut(
  lines: readonly Pick<VDTLine, 'plainStart' | 'plainEnd' | 'hardBreak'>[],
  prefixLen: number,
  resume: number,
): number {
  const i = lineStartingAt(lines, prefixLen, resume);
  const end = lines[i];
  const next = lines[i + 1];
  const at = resume + prefixLen;
  if (end?.hardBreak && end.plainEnd === at && next?.plainStart === at && (next.plainEnd ?? at) > at) return i + 1;
  return i;
}

/** The last line of `lines` that starts before `resume` (as
 *  {@link lineStartingAt} reads it), or -1: where a fragment goes on when
 *  no line of its setting starts at the offset, even set again with a
 *  forced break there (a code block, which breaks its own lines). It may
 *  set again the end of a line the fragment before it set, and never
 *  leaves text out. */
export function lineBefore(lines: readonly Pick<VDTLine, 'plainStart'>[], prefixLen: number, resume: number): number {
  const at = resume + prefixLen;
  for (let i = lines.length - 1; i > 0; i--) if ((lines[i]!.plainStart ?? Infinity) < at) return i;
  return -1;
}
