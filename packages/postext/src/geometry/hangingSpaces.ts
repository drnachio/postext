// What stands past a line's end, and where a caret stands on a line: the
// spaces that hang there in the editing layout (#1788,
// `VDTLine.hangingSpaces`) and its lines without text, a mark hung past
// the measure (#1832), the place of a caret without a side (#1816). A
// document laid out without the editing option stamps no hanging spaces,
// and the functions that read them answer as the geometry always did.
import type { VDTBlock, VDTLine } from '../vdt.js';
import { alignedTrailingTracking, placeLineSegments } from './placement.js';
import { scriptCaretIn, type CaretPlace } from './scriptCaret.js';
import { xForPlainInLine } from './textGeometry.js';

/** The last plain offset a caret on `line` may stand at: its end, or past
 *  the spaces that hang after it. */
export function lineCaretEnd(line: Pick<VDTLine, 'plainEnd' | 'hangingSpaces'>): number {
  return (line.plainEnd ?? 0) + (line.hangingSpaces?.count ?? 0);
}

/** Where a line's hanging spaces stand: `x` (flow frame) of the line's end,
 *  where the first begins, the signed advance of each along the frame's x
 *  (`step`: negative where the text there runs towards the left) and how
 *  many there are. */
export interface LineHang {
  x: number;
  step: number;
  count: number;
}

/** The hanging spaces of `line`, or null when the layout stamped none
 *  (`VDTLine.hangingSpaces`). An empty line answers with `count` 0: `x` is
 *  where its caret stands and `step` one space in the direction it is
 *  typed in. */
export function lineHang(block: VDTBlock, line: VDTLine, mirrored: boolean): LineHang | null {
  const hang = line.hangingSpaces;
  if (!hang || line.plainStart === undefined || line.plainEnd === undefined) return null;
  const length = line.plainEnd - line.plainStart;
  const x = xForPlainInLine(block, line, length, mirrored);
  // The spaces go on in the direction of the text they follow; on a line
  // without text, in the block's: against the frame when the block is set
  // against it (its lines carry a `measure`).
  let reversed = line.measure !== undefined && !line.measure.wrap;
  for (const p of placeLineSegments(block, line, mirrored) ?? []) if (p.plainLen > 0) reversed = p.reversed;
  return { x, step: reversed ? -hang.advance : hang.advance, count: hang.count };
}

/** {@link xForPlainInLine} for a caret: an offset past the line's last
 *  character stands after that many of its hanging spaces. */
export function caretXInLine(block: VDTBlock, line: VDTLine, within: number, mirrored: boolean, lang?: string): number {
  const length = Math.max(0, (line.plainEnd ?? 0) - (line.plainStart ?? 0));
  if (within <= length) return xForPlainInLine(block, line, within, mirrored, lang);
  const hang = lineHang(block, line, mirrored);
  if (!hang) return xForPlainInLine(block, line, length, mirrored);
  return hang.x + hang.step * Math.min(within - length, hang.count);
}

/**
 * The place of a caret without a side at plain offset `within` of a line:
 * {@link caretXInLine} across the line's box, or, where the text that
 * ends or starts at the offset is a superscript or a subscript, the place
 * `offset` (the caret's place in the Markdown) is written in
 * ({@link scriptCaretIn}, #1816). For a host that draws its own caret.
 */
export function caretPlaceInLine(block: VDTBlock, line: VDTLine, within: number, mirrored: boolean, lang: string | undefined, offset: number): CaretPlace {
  const length = Math.max(0, (line.plainEnd ?? 0) - (line.plainStart ?? 0));
  const placed = within <= length && line.segments?.some((s) => s.script !== undefined) ? placeLineSegments(block, line, mirrored, true, lang) : null;
  const script = placed ? scriptCaretIn(placed, block, line, within, offset) : null;
  return script ?? { x: caretXInLine(block, line, within, mirrored, lang), top: line.bbox.y, bottom: line.bbox.y + line.bbox.height };
}

/**
 * The x extent (flow frame) a plain range `[from, to)` of the block covers
 * past the end of `line`: its hanging spaces in the range, or, on a line
 * without text that the range runs over (`whole`), one space's advance, as
 * an editor shows a selected empty line. Null when the range holds neither.
 */
export function hangRangeInLine(block: VDTBlock, line: VDTLine, from: number, to: number, whole: boolean, mirrored: boolean): { x1: number; x2: number } | null {
  const hang = lineHang(block, line, mirrored);
  if (!hang || line.plainEnd === undefined) return null;
  const lo = Math.max(from, line.plainEnd);
  const hi = Math.min(to, line.plainEnd + hang.count);
  let a: number;
  let b: number;
  if (hi > lo) {
    a = hang.x + hang.step * (lo - line.plainEnd);
    b = hang.x + hang.step * (hi - line.plainEnd);
  } else if (whole && hang.count === 0 && line.plainEnd === line.plainStart) {
    a = hang.x;
    b = hang.x + hang.step;
  } else {
    return null;
  }
  return { x1: Math.min(a, b), x2: Math.max(a, b) };
}

/** How many of `line`'s hanging spaces a point at `x` (flow frame) is
 *  past: 0 at the line's end or before it. */
export function hangingSpacesAt(block: VDTBlock, line: VDTLine, x: number, mirrored: boolean): number {
  const hang = lineHang(block, line, mirrored);
  if (!hang || hang.count === 0) return 0;
  return Math.max(0, Math.min(hang.count, Math.round((x - hang.x) / hang.step)));
}

/** Whether a point (the block's frame) is over the spaces that hang past
 *  the end of one of `block`'s lines. */
export function overHangingSpaces(block: VDTBlock, x: number, y: number, mirrored: boolean): boolean {
  for (const line of block.lines) {
    if (!line.hangingSpaces || line.hangingSpaces.count === 0) continue;
    if (y < line.bbox.y || y > line.bbox.y + line.bbox.height) continue;
    const hang = lineHang(block, line, mirrored);
    if (!hang) continue;
    const far = hang.x + hang.step * hang.count;
    if (x >= Math.min(hang.x, far) - 0.5 && x <= Math.max(hang.x, far) + 0.5) return true;
  }
  return false;
}

/** Whether a point (the block's frame) is over a mark hung past the end of
 *  one of `block`'s lines (`cjk.hangingPunctuation`, a segment flagged
 *  `hangs`): the line's measure leaves the mark out, so it stands outside
 *  the block's box, and the caret after it at its far edge. The trailing
 *  advance excluded when aligning tracked text can stand there too. */
export function overHungMark(block: VDTBlock, x: number, y: number, mirrored: boolean): boolean {
  for (const line of block.lines) {
    if (y < line.bbox.y || y > line.bbox.y + line.bbox.height) continue;
    // A word in a plain paragraph may carry a hanging U+3000 (#2541).
    // Only the actual placed interval is clickable past the block.
    const terminal = line.measure?.wrap && line.segments?.at(-1)?.text.endsWith('\u3000');
    const trailing = alignedTrailingTracking(block, line);
    if (!terminal && trailing <= 0 && !line.segments?.some((s) => s.hangs)) continue;
    const placed = placeLineSegments(block, line, mirrored) ?? [];
    for (const p of placed) {
      if (trailing > 0 && x >= p.x + p.width - trailing - 0.5 && x <= p.x + p.width + 0.5
          && p.x + p.width > block.bbox.x + block.bbox.width) return true;
      if ((p.seg.hangs || (terminal && p === placed.at(-1)))
          && x >= p.x - 0.5 && x <= p.x + p.width + 0.5) return true;
    }
  }
  return false;
}
