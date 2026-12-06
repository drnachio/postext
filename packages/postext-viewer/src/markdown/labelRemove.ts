/**
 * Text going away among the letters of a chip or of a bank's word
 * (#1818). The letters go and the brackets stay; a chip left with no
 * letter goes whole, and so does a word of a bank, with the bar that
 * parted it from the next. The edge of a chip's box is no character: a
 * Backspace right after the box takes the chip's last letter, and one at
 * its first letter takes what stands before the box. The words of a bank
 * are apart: a delete at the edge of one takes nothing.
 */
import type { TextRange } from 'postext';
import { applyEdits, mapOffset, type TextEdit } from 'postext/annotate';
import { plainIndex, read, type Read } from './blocks.js';
import { inlineOf, mergeEdits, removeText } from './inline.js';
import { labelAt, labelReads, labelWords, sameLabel, type Label } from './label.js';
import { remove as removeBlocks, unitEnd, type RemoveMode, type RemoveUnit } from './remove.js';
import { between, settle, type Ctx, type Proposal, type Step, type Want } from './settle.js';

/** Characters `[i, j)` of a label's words. */
function removeIn(r: Read, label: Label, i: number, j: number, ctx: Ctx): Step | null {
  const md = r.markdown;
  const text = label.block.text;
  if (label.kind === 'chip' && i <= 0 && j >= text.length) return removeBlocks(md, label.outer, 'range', ctx);
  const m = inlineOf(md, label.block);
  const edits: TextEdit[] = [];
  let now = '';
  let last = 0;
  let caret = -1;
  const words = labelWords(label);
  words.forEach(([a, z], k) => {
    let from = Math.max(a, i);
    let to = Math.min(z, j);
    if (to <= from) return;
    if (label.kind === 'bank' && from === a && to === z) {
      // The whole word: the bar after it goes too, or the one before it
      // when it is the last.
      const next = words[k + 1];
      const prev = words[k - 1];
      if (next) to = next[0];
      else if (prev) from = prev[1];
    }
    edits.push(...(to - from === Math.min(z, j) - Math.max(a, i) ? removeText(m, from, to) : [{ start: m.start[from]!, end: m.end[to - 1]!, text: '' }]));
    now += text.slice(last, from);
    last = to;
    if (caret < 0) caret = from;
  });
  if (caret < 0) return null;
  now += text.slice(last);
  const host = r.blocks[label.host]!;
  const want: Want = { count: r.blocks.length, blocks: [{ index: label.host, type: host.type }], reads: labelReads(label, now) };
  const at = caret > 0 ? m.end[caret - 1]! : m.start[caret]!;
  const place = { at, bias: 'before' as const, affinity: caret > 0 ? 'upstream' as const : 'downstream' as const };
  const proposals: Proposal[] = [{ edits: mergeEdits(edits), caret: place }];
  if (label.kind === 'chip') proposals.push({ edits: [{ start: m.start[i]!, end: m.end[j - 1]!, text: '' }], caret: place });
  return settle(md, proposals, want, ctx);
}

/** The unit a delete takes from character `i` of a label's words, kept
 *  inside the word the caret is in. */
function unitIn(label: Label, i: number, unit: RemoveUnit, backward: boolean): [number, number] | null {
  const word = labelWords(label).find(([a, z]) => (backward ? a < i && i <= z : a <= i && i < z));
  if (!word) return null;
  const to = Math.max(word[0], Math.min(word[1], unitEnd(label.block.text, i, unit, backward)));
  return to === i ? null : [Math.min(i, to), Math.max(i, to)];
}

/** One step after another on the same text, told as one change. */
function chain(markdown: string, stages: Array<(md: string) => Step | null>): Step | null {
  let step: Step | null = null;
  let text = markdown;
  for (const stage of stages) {
    const next = stage(text);
    if (!next) continue;
    step = step ? { ...next, edits: between(markdown, next.markdown) } : next;
    text = next.markdown;
  }
  return step;
}

/** A step with the caret at a place of the text before it. */
function caretAt(markdown: string, step: Step | null, at: number, bias: 'before' | 'after'): Step | null {
  if (!step) return null;
  return { markdown: step.markdown, edits: step.edits, caret: mapOffset(applyEdits(markdown, step.edits).map, at, bias), affinity: bias === 'after' ? 'downstream' : 'upstream' };
}

/**
 * Take a range of the Markdown away, the letters of chips and of bank
 * words by the letter. A range from the text into a chip takes the text
 * and the letters selected; a range that holds nothing but the edge of a
 * chip's box takes the unit beyond the edge, the way the delete goes.
 */
export function remove(markdown: string, range: TextRange, mode: RemoveMode, ctx: Ctx, unit?: RemoveUnit): Step | null {
  const r = read(markdown, ctx.parse);
  const a = labelAt(r, range.start);
  const b = range.end === range.start ? a : labelAt(r, range.end);
  if (!a && !b) return removeBlocks(markdown, range, mode, ctx, unit);
  const backward = mode === 'backward';
  const i = a ? plainIndex(a.block, range.start) : 0;
  const j = b ? plainIndex(b.block, range.end) : 0;
  const na = a ? a.block.text.length : 0;
  if (sameLabel(a, b)) {
    if (j > i) return removeIn(r, a!, i, j, ctx);
    if (range.start !== range.end || !unit || mode === 'range') return null;
    const taken = unitIn(a!, i, unit, backward);
    if (taken) return removeIn(r, a!, taken[0], taken[1], ctx);
    if (a!.kind === 'bank') return null;
    // At the edge of the chip's words: what stands beyond the box.
    if (backward && i === 0) return caretAt(markdown, removeBlocks(markdown, { start: a!.outer.start, end: a!.outer.start }, mode, ctx, unit), a!.block.sourceStart, 'after');
    if (!backward && i >= na) return caretAt(markdown, removeBlocks(markdown, { start: a!.outer.end, end: a!.outer.end }, mode, ctx, unit), range.start, 'before');
    return null;
  }
  // The words of a bank are a line of their own: only they are touched.
  if (a?.kind === 'bank' || b?.kind === 'bank') {
    return chain(markdown, [
      (md) => (b?.kind === 'bank' && j > 0 ? removeIn(read(md, ctx.parse), b, 0, j, ctx) : null),
      (md) => (a?.kind === 'bank' && i < na ? removeIn(read(md, ctx.parse), a, i, na, ctx) : null),
    ]);
  }
  // The letters selected of the chip the range ends in, the text between
  // the two, and the letters selected of the chip it starts in: from the
  // end of the text to its start, so that each place still stands.
  const whole = { start: a && i > 0 ? a.outer.end : a ? a.outer.start : range.start, end: b && j < b.block.text.length ? b.outer.start : b ? b.outer.end : range.end };
  const tail = b && j > 0 && j < b.block.text.length ? b : null;
  const head = a && i > 0 && i < na ? a : null;
  if (!tail && !head && whole.end <= whole.start) {
    // Nothing but the edge of a box.
    if (!unit || mode === 'range') return null;
    if (backward && a) return removeIn(r, a, unitEnd(a.block.text, na, unit, true), na, ctx);
    if (backward && b) return caretAt(markdown, removeBlocks(markdown, { start: b.outer.start, end: b.outer.start }, mode, ctx, unit), b.block.sourceStart, 'after');
    if (b) return removeIn(r, b, 0, unitEnd(b.block.text, 0, unit, false), ctx);
    return caretAt(markdown, removeBlocks(markdown, { start: a!.outer.end, end: a!.outer.end }, mode, ctx, unit), range.start, 'before');
  }
  return chain(markdown, [
    (md) => (tail ? removeIn(read(md, ctx.parse), labelAt(read(md, ctx.parse), range.end) ?? tail, 0, j, ctx) : null),
    (md) => (whole.end > whole.start ? removeBlocks(md, whole, 'range', ctx) : null),
    (md) => {
      if (!head) return null;
      const now = read(md, ctx.parse);
      const label = labelAt(now, range.start);
      return label ? removeIn(now, label, i, label.block.text.length, ctx) : null;
    },
  ]);
}
