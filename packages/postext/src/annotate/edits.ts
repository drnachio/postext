/**
 * Applying edits to a chapter's Markdown and carrying the anchors through
 * them (#1762): a host accepts a few changes at once and its other notes
 * keep their words. Pure string work; when an edit is applied, and by
 * whom, is the host's business.
 */
import { textAnchor, type AnchorRange, type TextAnchor } from './anchors.js';

/** Replace `[start, end)` of the Markdown with `text` (an insertion when
 *  `start === end`, a deletion when `text` is empty). */
export interface TextEdit extends AnchorRange {
  text: string;
}

/** Where the offsets of the Markdown before the edits went. */
export interface OffsetMap {
  /** The edits applied, in order of the text, with the length they had in
   *  the old Markdown and the one they have in the new. */
  readonly steps: ReadonlyArray<{ start: number; oldLength: number; newLength: number }>;
}

/** Which side of an insertion an offset at it ends up on. */
export type OffsetBias = 'before' | 'after';

/** An anchor carried through edits: remade on the new Markdown, and
 *  `touched` when an edit changed its own text. */
export interface CarriedAnchor {
  anchor: TextAnchor;
  touched: boolean;
}

export interface EditResult {
  markdown: string;
  map: OffsetMap;
  /** The anchors given, in their order, carried through the edits. */
  anchors: CarriedAnchor[];
}

/**
 * Where `offset` of the Markdown before the edits is after them. An offset
 * inside a replaced range goes to the replacement's start (`before`) or
 * end (`after`); one at an insertion point stays before the inserted text
 * (`before`) or goes past it (`after`, the default).
 */
export function mapOffset(map: OffsetMap, offset: number, bias: OffsetBias = 'after'): number {
  let delta = 0;
  for (const step of map.steps) {
    if (offset < step.start) break;
    const end = step.start + step.oldLength;
    if (step.oldLength === 0) {
      // An insertion at the offset: past it only with bias `after`.
      if (offset === step.start && bias === 'before') break;
    } else if (offset < end) {
      return step.start + delta + (bias === 'before' ? 0 : step.newLength);
    }
    delta += step.newLength - step.oldLength;
  }
  return offset + delta;
}

/** The edits in order of the text, checked: within the file, none
 *  overlapping another (two insertions at one point keep their order). */
function ordered(markdown: string, edits: readonly TextEdit[]): TextEdit[] {
  const sorted = edits
    .map((e, i) => ({ e, i }))
    .sort((a, b) => a.e.start - b.e.start || a.e.end - b.e.end || a.i - b.i)
    .map(({ e }) => e);
  let last = 0;
  for (const e of sorted) {
    if (e.start > e.end || e.start < 0 || e.end > markdown.length) throw new RangeError(`An edit [${e.start}, ${e.end}) is outside the Markdown (length ${markdown.length}).`);
    if (e.start < last) throw new RangeError(`Edits overlap at ${e.start}: apply them one after another instead.`);
    last = e.end;
  }
  return sorted;
}

/**
 * Apply `edits`, all given against `markdown`, and carry `anchors` (made on
 * `markdown`) through them. Edits may come in any order; overlapping ones
 * are refused with a `RangeError`. An anchor keeps its words: text
 * inserted at its ends stays out of it; an anchor whose own text an edit
 * changes is `touched` and covers what took its place.
 */
export function applyEdits(markdown: string, edits: readonly TextEdit[], anchors: readonly TextAnchor[] = []): EditResult {
  const steps: Array<{ start: number; oldLength: number; newLength: number }> = [];
  let out = '';
  let at = 0;
  for (const e of ordered(markdown, edits)) {
    out += markdown.slice(at, e.start) + e.text;
    at = e.end;
    steps.push({ start: e.start, oldLength: e.end - e.start, newLength: e.text.length });
  }
  out += markdown.slice(at);
  const map: OffsetMap = { steps };
  const carried = anchors.map((a): CarriedAnchor => {
    const collapsed = a.start === a.end;
    const touched = steps.some((s) => {
      const end = s.start + s.oldLength;
      return s.oldLength > 0 ? s.start < a.end && end > a.start : !collapsed && s.start > a.start && s.start < a.end;
    });
    const start = mapOffset(map, a.start, collapsed ? 'before' : 'after');
    const end = Math.max(start, mapOffset(map, a.end, 'before'));
    // A touched anchor covers its whole replacement.
    const range = touched
      ? { start: Math.min(start, mapOffset(map, a.start, 'before')), end: Math.max(end, mapOffset(map, a.end, 'after')) }
      : { start, end };
    const context = Math.max(a.before.length, a.after.length);
    return { anchor: textAnchor(out, range, { context }), touched };
  });
  return { markdown: out, map, anchors: carried };
}
