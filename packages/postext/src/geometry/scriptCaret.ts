/**
 * The caret in a superscript and in a subscript (#1816).
 *
 * A script is set smaller than its line, raised or lowered. A caret inside
 * it takes the script's own box: the line's box at the script's size,
 * about the script's baseline. A person then sees whether what is typed
 * next goes into the script or into the text beside it.
 *
 * A subscript and a superscript that touch are set one over the other
 * (`VDTLineSegment.stacked`): the first advances nothing and the second is
 * painted at the same x, as wide as the wider of the two. Their three
 * stops are three places: before the first at the left of its box, after
 * it at the right of its own letters, before the second at the left of
 * that one's box, after it at the right of its letters. A point on the
 * pair is told by its height: over the subscript, or over the superscript.
 */
import type { VDTBlock, VDTLine } from '../vdt.js';
import { fontPx } from './fontPx.js';
import type { PlacedSegment } from './placement.js';
import { alongPlaced } from './segmentLetters.js';
import type { VDTSegment } from './segmentText.js';
import { letterCuts, letterStarts } from './wordLetters.js';

/** The box a caret takes across the line, in the block's own frame. */
export interface CaretBox {
  top: number;
  bottom: number;
}

/**
 * The box of a caret in `seg` when it is a superscript or a subscript:
 * the line's box at the size of the script, about its shifted baseline,
 * kept inside the line. Undefined for any other segment.
 */
export function scriptBox(block: Pick<VDTBlock, 'fontString'>, line: Pick<VDTLine, 'bbox' | 'baseline'>, seg: VDTSegment): CaretBox | undefined {
  if (!seg.script || seg.kind !== 'text') return undefined;
  const size = fontPx(seg.fontString);
  const whole = fontPx(block.fontString);
  if (!size || !whole || size >= whole) return undefined;
  const scale = size / whole;
  const top = line.bbox.y;
  const bottom = top + line.bbox.height;
  const baseline = line.baseline + (seg.baselineShift ?? 0);
  return {
    top: Math.max(top, Math.min(bottom, baseline - (line.baseline - top) * scale)),
    bottom: Math.min(bottom, Math.max(top, baseline + (bottom - line.baseline) * scale)),
  };
}

/** The width of a script's own letters; null where nothing can measure. */
function ownWidth(lang: string | undefined, seg: VDTSegment): number | null {
  const font = seg.fontString;
  if (!font || seg.text.length === 0) return null;
  return letterStarts(lang, seg.text, font)?.[seg.text.length] ?? null;
}

/**
 * Gives the two scripts of each stack of `placed` the extent of their own
 * letters, from the x they share: the wider one the pair's advance, the
 * other its letters with the tracking the pair was set with. Where the
 * letters cannot be measured both take the pair's advance. A pair set
 * against the direction of its frame is left as it was placed.
 */
export function placeStacks(placed: PlacedSegment[], lang: string | undefined): void {
  for (let i = 0; i + 1 < placed.length; i++) {
    const a = placed[i]!;
    const b = placed[i + 1]!;
    if (!a.seg.stacked || b.seg.kind !== 'text' || a.reversed || b.reversed || a.x !== b.x) continue;
    const pair = b.width;
    const wa = ownWidth(lang, a.seg);
    const wb = ownWidth(lang, b.seg);
    if (wa === null || wb === null) {
      a.width = pair;
    } else {
      const la = letterCuts(a.seg.text).length - 1;
      const lb = letterCuts(b.seg.text).length - 1;
      const track = Math.max(0, pair - Math.max(wa, wb)) / Math.max(1, la, lb);
      a.width = Math.min(pair, wa + track * la);
      b.width = Math.min(pair, wb + track * lb);
    }
    i++;
  }
}

/** How far `y` is from a box across the line: 0 inside it. */
function across(box: CaretBox | undefined, y: number): number {
  if (!box) return 0;
  return y < box.top ? box.top - y : y > box.bottom ? y - box.bottom : 0;
}

/**
 * Of two scripts set one over the other, the one a point is on: `hit` is
 * the placed segment under the point along the line. The one whose letters
 * and box are nearer the point; where both hold it, the one whose middle
 * is nearer. Any other segment is answered as it is. `x` and `y` are in
 * the block's frame.
 */
export function stackedAt(placed: readonly PlacedSegment[], hit: PlacedSegment, x: number, y: number): PlacedSegment {
  const i = placed.indexOf(hit);
  let first = hit.seg.stacked ? i : i > 0 && placed[i - 1]!.seg.stacked ? i - 1 : -1;
  // A point on the edge the pair shares with the text before it is the
  // pair's.
  if (first < 0 && placed[i + 1]?.seg.stacked && placed[i + 1]!.x === x) first = i + 1;
  const a = placed[first];
  const b = placed[first + 1];
  if (!a || !b || !a.box || !b.box || a.x !== b.x) return hit;
  const off = (p: PlacedSegment): number => (x < p.x ? p.x - x : x > p.x + p.width ? x - p.x - p.width : 0) + across(p.box, y);
  const middle = (p: PlacedSegment): number => Math.abs((p.box!.top + p.box!.bottom) / 2 - y);
  const [da, db] = [off(a), off(b)];
  if (da !== db) return da < db ? a : b;
  return middle(a) <= middle(b) ? a : b;
}

/** A place of a caret on a line: its x and its box, in the block's frame. */
export interface CaretPlace extends CaretBox {
  x: number;
}

/**
 * Where a caret without a side stands at plain offset `within` of a line
 * (from the line's start) that holds a script there: null when neither
 * the text that ends at the offset nor the one that starts at it is a
 * script, and the caret stands as on any line.
 *
 * `offset` is the caret's place in the Markdown and `block` the block
 * whose `sourceMap` reads it. The offset right after a character stays
 * with that character, the offset of a character with it: after the last
 * letter of a subscript the caret is in the subscript, and past the mark
 * that closes it, in the text that follows. Between the two (the marks
 * between a subscript and the superscript over it) it stands in the text
 * that is no script, else in the one that starts there.
 */
export function scriptCaretIn(placed: readonly PlacedSegment[], block: Pick<VDTBlock, 'sourceMap' | 'plainPrefixLen'>, line: Pick<VDTLine, 'bbox' | 'plainStart'>, within: number, offset: number): CaretPlace | null {
  let before: PlacedSegment | undefined;
  let after: PlacedSegment | undefined;
  for (const p of placed) {
    if (p.plainLen <= 0) continue;
    if (!after && within >= p.plainStart && within < p.plainStart + p.plainLen) after = p;
    if (within > p.plainStart && within <= p.plainStart + p.plainLen) before = p;
  }
  if (!before?.box && !after?.box) return null;
  const map = block.sourceMap;
  const i = (line.plainStart ?? 0) + within - (block.plainPrefixLen ?? 0);
  const starts = map !== undefined && i >= 0 && i < map.length && map[i] === offset;
  const follows = !starts && map !== undefined && i > 0 && i <= map.length && map[i - 1]! + 1 === offset;
  const plain = (q: PlacedSegment | undefined): PlacedSegment | undefined => (q && !q.box ? q : undefined);
  const p = (starts ? after : follows ? before : plain(after) ?? plain(before)) ?? after ?? before!;
  const dx = alongPlaced(p, Math.max(0, Math.min(p.plainLen, within - p.plainStart)));
  const x = p.reversed ? p.x + p.width - dx : p.x + dx;
  return { x, top: p.box?.top ?? line.bbox.y, bottom: p.box?.bottom ?? line.bbox.y + line.bbox.height };
}
