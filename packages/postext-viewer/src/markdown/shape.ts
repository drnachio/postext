/**
 * Blocks that change kind or go away (#1791): a list item, a heading or
 * a quotation turned into a paragraph, an empty paragraph taken out, and
 * an empty paragraph at the end of a box moved out of it.
 */
import type { TextEdit } from 'postext/annotate';
import { isWritable, lineEnd, type Read } from './blocks.js';
import { inlineOf } from './inline.js';
import { settle, type Ctx, type Proposal, type Step, type Want } from './settle.js';

/** The caret at the start of block `index`'s text, in the text after. */
export const atTextStart = (index: number) => (after: Read) => {
  const b = after.blocks[index];
  if (!b) return null;
  const m = inlineOf(after.markdown, b);
  return { offset: m.start[0] ?? m.from, affinity: 'downstream' as const };
};

/** The caret after character `i - 1` of block `index`, in the text after;
 *  at the start of its text when `i` is 0. */
export const atTextIndex = (index: number, i: number) => (after: Read) => {
  const b = after.blocks[index];
  if (!b) return null;
  const m = inlineOf(after.markdown, b);
  if (i <= 0 || m.start.length === 0) return { offset: m.start[0] ?? m.from, affinity: 'downstream' as const };
  return { offset: m.end[Math.min(i, m.end.length) - 1]!, affinity: 'upstream' as const };
};

/**
 * Make a paragraph of a list item, a heading or a quotation: its marker
 * goes (and a heading's attributes with it), and an empty line parts it
 * from its neighbours where they stood on the lines next to it.
 */
export function toParagraph(r: Read, index: number, ctx: Ctx): Step | null {
  const md = r.markdown;
  const b = r.blocks[index]!;
  const m = inlineOf(md, b);
  const prev = r.blocks[index - 1];
  const next = r.blocks[index + 1];
  const tail = lineEnd(md, b.sourceEnd);
  const edits: TextEdit[] = [];
  if (prev && md.slice(lineEnd(md, prev.sourceEnd), b.sourceStart) === '\n') edits.push({ start: b.sourceStart, end: b.sourceStart, text: '\n' });
  if (b.type === 'blockquote') {
    // Every line of a quotation opens with its mark.
    let at = b.sourceStart;
    for (const line of md.slice(b.sourceStart, b.sourceEnd).split('\n')) {
      const mark = /^[ \t]*>[ \t]?/.exec(line)?.[0].length ?? 0;
      if (mark) edits.push({ start: at, end: at + mark, text: '' });
      at += line.length + 1;
    }
  } else if (m.from > b.sourceStart) edits.push({ start: b.sourceStart, end: m.from, text: '' });
  if (tail > b.sourceEnd) edits.push({ start: b.sourceEnd, end: tail, text: '' });
  const want: Want = { count: r.blocks.length, blocks: [{ index, type: 'paragraph', text: b.text, anchor: m.from }] };
  const single = next && md.slice(tail, next.sourceStart) === '\n';
  const proposals: Proposal[] = (single ? ['\n', '\n\n\n'] : ['', '\n', '\n\n']).map((feeds) => ({
    edits: feeds ? [...edits, { start: tail, end: tail, text: feeds }] : edits,
    place: atTextStart(index),
    caret: { at: m.from, bias: 'after', affinity: 'downstream' },
  }));
  return settle(md, proposals, want, ctx);
}

/** Take an empty paragraph out; the caret goes to the end of the text
 *  before it. */
export function dropEmpty(r: Read, index: number, ctx: Ctx): Step | null {
  const md = r.markdown;
  const b = r.blocks[index]!;
  const s = b.sourceStart;
  let before = index - 1;
  while (before >= 0 && !isWritable(r.blocks[before])) before--;
  if (before < 0) return null;
  const prev = r.blocks[index - 1];
  const next = r.blocks[index + 1];
  const want: Want = {
    count: r.blocks.length - 1,
    blocks: [
      ...(prev ? [{ index: index - 1, type: prev.type, text: prev.text }] : []),
      ...(next ? [{ index, type: next.type, text: next.text }] : []),
    ],
  };
  const ranges = [[s, s + 2], [s - 2, s], [s - 1, s + 1], [s - 1, s], [s, s + 1]].filter(([a, z]) => a! >= 0 && z! <= md.length && /^\n+$/.test(md.slice(a, z)));
  const place = (after: Read) => {
    const p = after.blocks[before];
    if (!p) return null;
    return { offset: inlineOf(after.markdown, p).to, affinity: 'upstream' as const };
  };
  return settle(md, ranges.map(([a, z]) => ({ edits: [{ start: a!, end: z!, text: '' }], place })), want, ctx);
}

/**
 * Enter in an empty paragraph that ends a box (a callout, an exercise, a
 * part): the paragraph leaves the box and stands after it.
 */
export function leaveBox(r: Read, index: number, ctx: Ctx): Step | null {
  const md = r.markdown;
  const b = r.blocks[index]!;
  const fence = r.blocks[index + 1]!;
  const prev = r.blocks[index - 1];
  const from = prev ? lineEnd(md, prev.sourceEnd) : b.sourceStart;
  const after = lineEnd(md, fence.sourceEnd);
  const want: Want = { count: r.blocks.length, blocks: [{ index, type: 'containerEnd' }, { index: index + 1, type: 'paragraph', text: '' }] };
  const proposals: Proposal[] = [2, 3, 4, 1].map((feeds) => ({
    edits: [
      { start: from, end: fence.sourceStart, text: prev ? '\n' : '' },
      { start: after, end: after, text: '\n'.repeat(feeds) },
    ],
    place: (read: Read) => (read.blocks[index + 1] ? { offset: read.blocks[index + 1]!.sourceStart, affinity: 'downstream' as const } : null),
  }));
  return settle(md, proposals, want, ctx);
}
