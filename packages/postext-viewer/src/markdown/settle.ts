/**
 * Trying an edit and reading it back (#1791). Each operation of
 * `applyEdit` proposes the Markdown it would write, in order of
 * preference, and says what the blocks should be afterwards; the parser
 * reads each proposal and the first one that reads as wanted is taken.
 * Text that Markdown would take for syntax is found this way, by the
 * engine's own reading, and not by rules written a second time.
 */
import type { CaretAffinity, ContentBlock, ParseOptions } from 'postext';
import { applyEdits, mapOffset, type OffsetBias, type TextEdit } from 'postext/annotate';
import { lineEnd, lineStart, read, type Read } from './blocks.js';

export interface Ctx {
  /** How the host's layout reads Markdown. */
  parse: ParseOptions | undefined;
  /** Typed text is Markdown (`syntax: 'markdown'`): nothing is escaped. */
  literal: boolean;
}

/** One stage of an edit: the text after it and where the caret is. */
export interface Step {
  markdown: string;
  caret: number;
  affinity: CaretAffinity;
  /** The other end of the selection, when the edit leaves one. */
  anchor?: number;
  /** The change, as replacements of the text the stage started from. */
  edits: TextEdit[];
}

/** What the blocks should be after a proposal. */
export interface Want {
  /** How many blocks the text holds. */
  count: number;
  blocks: Array<{
    index: number;
    type: ContentBlock['type'];
    text?: string;
    /** A place of the text before the edit that ends up on the block's
     *  first line: where a marker read by mistake is escaped. */
    anchor?: number;
  }>;
  /** What else the text must read as: the words of a chip, which are
   *  no text of its block (#1818). */
  reads?: (after: Read) => boolean;
}

export interface Proposal {
  edits: TextEdit[];
  /** The caret, as a place of the text before carried through the edits… */
  caret?: { at: number; bias: OffsetBias; affinity: CaretAffinity };
  /** …or read from the text after them. */
  place?: (after: Read) => { offset: number; affinity: CaretAffinity } | null;
  /** The other end of the selection the edit leaves, carried likewise. */
  anchor?: { at: number; bias: OffsetBias };
}

/** The change between two texts as one replacement. */
export function between(before: string, after: string): TextEdit[] {
  if (before === after) return [];
  const most = Math.min(before.length, after.length);
  let p = 0;
  while (p < most && before.charCodeAt(p) === after.charCodeAt(p)) p++;
  let s = 0;
  while (s < most - p && before.charCodeAt(before.length - 1 - s) === after.charCodeAt(after.length - 1 - s)) s++;
  return [{ start: p, end: before.length - s, text: after.slice(p, after.length - s) }];
}

/** 2: reads as wanted. 1: the right blocks, another text in one of them.
 *  0: other blocks. */
function grade(after: Read, want: Want | null): 0 | 1 | 2 {
  if (!want) return 2;
  if (after.blocks.length !== want.count) return 0;
  let exact = true;
  for (const w of want.blocks) {
    const b = after.blocks[w.index];
    if (!b || b.type !== w.type) return 0;
    if (w.text !== undefined && b.text !== w.text) exact = false;
  }
  return exact && (want.reads?.(after) ?? true) ? 2 : 1;
}

/** A marker that opens a line and what escapes it: the place of the
 *  backslash from the line's start, or -1. */
export function markerAt(line: string): number {
  const m = /^([ \t]*)(?:(#{1,6})(?=[ \t]|$)|([-+*])(?=[ \t]|$)|(\d+)([.)])(?=[ \t]|$)|(>)|(:::)|(```|~~~)|(\|))/.exec(line);
  if (!m) return -1;
  const indent = m[1]!.length;
  return m[4] !== undefined ? indent + m[4].length : indent;
}

/** Escape the markers that open the lines at `places`. Null when none
 *  of the lines opens with one. */
function protect(markdown: string, places: number[]): { markdown: string; at: number[] } | null {
  const at: number[] = [];
  for (const place of places) {
    const from = lineStart(markdown, Math.min(place, markdown.length));
    const k = markerAt(markdown.slice(from, lineEnd(markdown, from)));
    if (k >= 0 && !at.includes(from + k)) at.push(from + k);
  }
  if (!at.length) return null;
  at.sort((a, b) => a - b);
  let out = '';
  let last = 0;
  for (const p of at) {
    out += markdown.slice(last, p) + '\\';
    last = p;
  }
  return { markdown: out + markdown.slice(last), at };
}

/**
 * Take the first proposal that reads as wanted. One whose blocks come
 * out wrong is tried again with the markers at its lines' starts
 * escaped. When none reads as wanted, the one that reads nearest does:
 * the right blocks before the right text, the earlier proposal before
 * the later; with `strict`, none.
 */
export function settle(markdown: string, proposals: Proposal[], want: Want | null, ctx: Ctx, strict = false): Step | null {
  let best: { grade: number; step: Step } | null = null;
  for (const p of proposals) {
    const edits = [...p.edits].map((e, i) => ({ e, i })).sort((a, b) => a.e.start - b.e.start || a.e.end - b.e.end || a.i - b.i).map(({ e }) => e);
    const applied = applyEdits(markdown, edits);
    let text = applied.markdown;
    let after = read(text, ctx.parse);
    let g = grade(after, want);
    let shifts: number[] = [];
    if (g < 2 && want && !ctx.literal) {
      const places = want.blocks.filter((w) => w.anchor !== undefined && w.type === 'paragraph').map((w) => mapOffset(applied.map, w.anchor!, 'after'));
      const guarded = protect(text, places);
      if (guarded) {
        const again = read(guarded.markdown, ctx.parse);
        const g2 = grade(again, want);
        if (g2 > g) {
          text = guarded.markdown;
          after = again;
          g = g2;
          shifts = guarded.at;
        }
      }
    }
    let caret: { offset: number; affinity: CaretAffinity } | null = null;
    if (p.place) caret = p.place(after);
    if (!caret && p.caret) {
      const at = mapOffset(applied.map, p.caret.at, p.caret.bias);
      caret = { offset: at + shifts.filter((s) => s <= at).length, affinity: p.caret.affinity };
    }
    if (!caret) continue;
    const step: Step = { markdown: text, caret: caret.offset, affinity: caret.affinity, edits: shifts.length ? between(markdown, text) : edits };
    if (p.anchor) {
      const at = mapOffset(applied.map, p.anchor.at, p.anchor.bias);
      step.anchor = at + shifts.filter((s) => s <= at).length;
    }
    if (g === 2) return step;
    if (!best || g > best.grade) best = { grade: g, step };
  }
  return strict ? null : best?.step ?? null;
}
