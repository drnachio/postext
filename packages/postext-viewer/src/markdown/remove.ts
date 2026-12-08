/**
 * Text going away (#1791): a range inside a block, a range over several
 * blocks (which joins what is left of the first and of the last), and
 * the two deletes that take no text: Backspace at the start of a block
 * and Delete at its end.
 */
import type { ContentBlock, TextRange } from 'postext';
import { applyEdits, mapOffset, type TextEdit } from 'postext/annotate';
import { blockAt, isText, isWritable, lineEnd, plainIndex, read, type Read } from './blocks.js';
import { inlineOf, mergeEdits, removeText, type Inline } from './inline.js';
import { atTextIndex, dropEmpty, toParagraph } from './shape.js';
import { settle, type Ctx, type Proposal, type Step, type Want } from './settle.js';
import { writeText } from './escape.js';
import { verseRemove } from './verse.js';

/** Which way a delete goes: it decides what a delete that takes no text
 *  does. `'range'`: a selection replaced or cut. */
export type RemoveMode = 'backward' | 'forward' | 'range';

const isFence = (b: ContentBlock) => b.type === 'containerStart' || b.type === 'containerEnd';

/** Characters `[i, j)` of one block. */
function removeWithin(r: Read, index: number, m: Inline, i: number, j: number, ctx: Ctx): Step | null {
  const b = m.block;
  const want: Want = { count: r.blocks.length, blocks: [{ index, type: b.type, text: b.text.slice(0, i) + b.text.slice(j), anchor: b.sourceStart }] };
  const place = atTextIndex(index, i);
  const caret = { at: i > 0 ? m.end[i - 1]! : m.start[j] ?? m.to, bias: 'before' as const, affinity: i > 0 ? 'upstream' as const : 'downstream' as const };
  const proposals: Proposal[] = [
    { edits: removeText(m, i, j), place, caret },
    { edits: [{ start: m.start[i]!, end: m.end[j - 1]!, text: '' }], place, caret },
  ];
  // The backslashes left before the place are written by what follows
  // them now (#1801).
  let run = 0;
  while (run < i && b.text[i - 1 - run] === '\\' && (run === 0 || m.end[i - 1 - run] === m.start[i - run])) run++;
  if (run > 0) {
    const first = proposals[0]!.edits;
    const from = m.start[i - run]!;
    const to = m.end[i - 1]!;
    const applied = applyEdits(r.markdown, first);
    const at = mapOffset(applied.map, to, 'before');
    const end = mapOffset(applied.map, m.to, 'after');
    const written = writeText('\\'.repeat(run), at >= end ? '' : applied.markdown.slice(at, Math.min(end, at + 2))).text;
    if (written !== r.markdown.slice(from, to)) proposals.push({ edits: mergeEdits([{ start: from, end: to, text: written }, ...first]), place });
  }
  if (b.type === 'heading' && i === 0 && j === m.start.length) {
    // A heading holds no empty line: without its text it is a paragraph.
    const empty: Want = { count: r.blocks.length, blocks: [{ index, type: 'paragraph', text: '' }] };
    const whole: Proposal = { edits: [{ start: b.sourceStart, end: lineEnd(r.markdown, b.sourceEnd), text: '' }], place };
    return settle(r.markdown, [whole], empty, ctx) ?? settle(r.markdown, proposals, want, ctx);
  }
  return settle(r.markdown, proposals, want, ctx);
}

/**
 * From character `i` of block `A` to character `j` of block `B`: the
 * text between goes, with the blocks that stand whole in it, and what is
 * left of `B` joins what is left of `A` (which keeps its kind). A box
 * that only opens or only closes in the range keeps its fence, and then
 * the two blocks stay apart. `boundary`: the range holds no text; it is
 * refused when something other than text stands in it.
 */
function removeAcross(r: Read, A: number, i: number, B: number, j: number, ctx: Ctx, boundary: boolean): Step | null {
  const md = r.markdown;
  const a = r.blocks[A]!;
  const b = r.blocks[B]!;
  const ma = inlineOf(md, a);
  const mb = inlineOf(md, b);
  const inner = r.blocks.slice(A + 1, B);
  const fences = inner.filter(isFence);
  const kept = fences.filter((f) => fences.filter((g) => g.containerId === f.containerId).length < 2);
  if (boundary && (kept.length || inner.some((x) => !isFence(x) && !isWritable(x)))) return null;
  const edits: TextEdit[] = [...removeText(ma, i, ma.start.length), ...removeText(mb, 0, j)];
  const tail = lineEnd(md, a.sourceEnd);
  const place = atTextIndex(A, i);
  const caret = { at: i > 0 ? ma.end[i - 1]! : ma.from, bias: 'before' as const, affinity: i > 0 ? 'upstream' as const : 'downstream' as const };
  if (kept.length || !isText(a) || !isText(b)) {
    // The two stay apart: only what stands whole between them goes.
    if (inner.length > kept.length) {
      const lines = kept.map((f) => md.slice(f.sourceStart, lineEnd(md, f.sourceEnd)));
      edits.push({ start: tail, end: b.sourceStart, text: lines.length ? `\n${lines.join('\n')}\n` : '\n\n' });
    }
    if (!edits.length) return null;
    return settle(md, [{ edits: mergeEdits(edits), place, caret }], null, ctx);
  }
  // What A's line holds after its text (a heading's attributes) stays
  // at the end of the line; B's own goes with its marker.
  const trailer = md.slice(ma.to, tail);
  edits.push({ start: ma.to, end: mb.from, text: '' });
  const end = lineEnd(md, b.sourceEnd);
  if (trailer || end > mb.to) edits.push({ start: mb.to, end, text: trailer });
  // B's further lines open as A's do; a block of one line takes them on it.
  if (a.type !== b.type) {
    const oneLine = a.type === 'heading' || a.type === 'listItem';
    const prefix = a.type === 'blockquote' ? '> ' : '';
    for (let k = j; k < mb.start.length; k++) {
      const s = b.sourceMap[k]!;
      const hard = md[s] === '\\' && (md[s + 1] === '\n' || md[s + 1] === '\r');
      if (md[s] !== '\n' && md[s] !== '\r' && !hard) continue;
      const text = hard ? (oneLine ? '\\\\ ' : `\\\n${prefix}`) : oneLine ? ' ' : `\n${prefix}`;
      edits.push({ start: mb.start[k]!, end: mb.end[k]!, text });
    }
  }
  const want: Want = { count: r.blocks.length - (B - A), blocks: [{ index: A, type: a.type, text: a.text.slice(0, i) + b.text.slice(j), anchor: a.sourceStart }] };
  return settle(md, [{ edits: mergeEdits(edits), place, caret }], want, ctx);
}

/**
 * Backspace on the empty paragraph that ends a box, after a block of
 * text: the paragraph goes with the blank line Enter gave it, and the
 * box's closing fence stands on the line under the text again (#1824).
 */
function closeUnderText(r: Read, index: number, ctx: Ctx): Step | null {
  const prev = r.blocks[index - 1]!;
  const next = r.blocks[index + 1];
  if (r.blocks[index]!.text !== '' || next?.type !== 'containerEnd') return null;
  const m = inlineOf(r.markdown, prev);
  const i = prev.text.length;
  const want: Want = {
    count: r.blocks.length - 1,
    blocks: [{ index: index - 1, type: prev.type, text: prev.text, anchor: prev.sourceStart }, { index, type: next.type, text: next.text }],
  };
  const caret = { at: i > 0 ? m.end[i - 1]! : m.from, bias: 'before' as const, affinity: i > 0 ? 'upstream' as const : 'downstream' as const };
  return settle(r.markdown, [{ edits: [{ start: lineEnd(r.markdown, prev.sourceEnd), end: next.sourceStart, text: '\n' }], place: atTextIndex(index - 1, i), caret }], want, ctx);
}

/**
 * Backspace where a block's text starts. A list item, a heading or a
 * quotation first becomes a paragraph; a paragraph joins the text block
 * before it; an empty paragraph after something that is not text (a
 * picture, the end of a box) goes away. In a poem a stanza joins the one
 * before, and nothing joins across the poem's fences (`verse.ts`).
 */
function atStart(r: Read, index: number, ctx: Ctx): Step | null {
  const verse = verseRemove(r, index, 0, true, ctx);
  if (verse !== undefined) return verse;
  const b = r.blocks[index]!;
  if (b.type === 'listItem' || b.type === 'heading' || b.type === 'blockquote') return toParagraph(r, index, ctx);
  if (b.type !== 'paragraph') return null;
  const prev = r.blocks[index - 1];
  if (isText(prev)) return closeUnderText(r, index, ctx) ?? removeAcross(r, index - 1, prev.text.length, index, 0, ctx, true);
  if (b.text === '') return dropEmpty(r, index, ctx);
  return null;
}

/** Delete where a block's text ends: the text block after it joins it. */
function atEnd(r: Read, index: number, ctx: Ctx): Step | null {
  const a = r.blocks[index]!;
  const verse = verseRemove(r, index, a.text.length, false, ctx);
  if (verse !== undefined) return verse;
  const next = r.blocks[index + 1];
  if (!isText(a) || !isText(next)) return null;
  return removeAcross(r, index, a.text.length, index + 1, 0, ctx, true);
}

/** What a delete takes when its range is the caret alone. */
export type RemoveUnit = 'character' | 'word' | 'line';

let segmenters: { grapheme: Intl.Segmenter; word: Intl.Segmenter } | null = null;

/**
 * The end of the unit a delete takes from character `i` of a text, read
 * from the text alone: a character as a person counts them, a word with
 * the spaces between it and the caret, or as far as the block's edge or
 * the break nearest to the caret (a line of code, a line ended by a hard
 * break). A host whose layout is behind its text has no lines of the page
 * to go by; the viewer gives the range itself when it has.
 */
export function unitEnd(text: string, i: number, unit: RemoveUnit, backward: boolean): number {
  segmenters ??= { grapheme: new Intl.Segmenter(undefined, { granularity: 'grapheme' }), word: new Intl.Segmenter(undefined, { granularity: 'word' }) };
  if (unit === 'line') {
    // A line of code ends with a feed; a hard break reads as U+2028.
    if (backward) {
      let k = i;
      while (k > 0 && text[k - 1] !== '\n' && text[k - 1] !== '\u2028') k--;
      return k;
    }
    let k = i;
    while (k < text.length && text[k] !== '\n' && text[k] !== '\u2028') k++;
    return k;
  }
  const from = backward ? Math.max(0, i - 200) : i;
  const piece = backward ? text.slice(from, i) : text.slice(i, i + 200);
  const parts = [...segmenters[unit === 'word' ? 'word' : 'grapheme'].segment(piece)];
  if (!parts.length) return i;
  if (unit === 'character') return backward ? from + parts[parts.length - 1]!.index : i + parts[0]!.segment.length;
  if (backward) {
    let k = parts.length - 1;
    while (k > 0 && !parts[k]!.isWordLike) k--;
    return from + parts[k]!.index;
  }
  let k = 0;
  while (k < parts.length - 1 && !parts[k]!.isWordLike) k++;
  return i + parts[k]!.index + parts[k]!.segment.length;
}

/** Take a range of the Markdown away. A range that is the caret alone
 *  takes `unit` from the text before it or after it. Null when there is
 *  nothing a delete does there. */
export function remove(markdown: string, range: TextRange, mode: RemoveMode, ctx: Ctx, unit?: RemoveUnit): Step | null {
  const r = read(markdown, ctx.parse);
  const collapsed = range.start === range.end;
  const A = blockAt(r, range.start, 'start');
  const B = collapsed ? A : blockAt(r, range.end, 'end');
  const a = r.blocks[A];
  const b = r.blocks[B];
  if (!a || !b || A > B) return null;
  const i = plainIndex(a, range.start);
  const j = plainIndex(b, range.end);
  if (A === B) {
    if (j > i) return removeWithin(r, A, inlineOf(markdown, a), i, j, ctx);
    // A line's end in a poem (#1872).
    if (collapsed && unit === 'character' && mode !== 'range' && i > 0 && i < a.text.length) {
      const verse = verseRemove(r, A, i, mode === 'backward', ctx);
      if (verse !== undefined) return verse;
    }
    if (mode === 'backward' && i === 0) return atStart(r, A, ctx);
    if (mode === 'forward' && i >= a.text.length) return atEnd(r, A, ctx);
    if (!collapsed || !unit || mode === 'range') return null;
    const to = unitEnd(a.text, i, unit, mode === 'backward');
    if (to === i) return null;
    return removeWithin(r, A, inlineOf(markdown, a), Math.min(i, to), Math.max(i, to), ctx);
  }
  const boundary = i >= a.text.length && j === 0 && !r.blocks.slice(A + 1, B).some(isWritable);
  if (boundary && mode === 'backward') return atStart(r, B, ctx);
  if (boundary && mode === 'forward') {
    const verse = verseRemove(r, A, a.text.length, false, ctx);
    if (verse !== undefined) return verse;
  }
  return removeAcross(r, A, i, B, j, ctx, boundary);
}
