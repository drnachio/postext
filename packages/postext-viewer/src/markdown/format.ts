/**
 * Bold and italic (#1791): the mark put round a range, or taken off it
 * when the whole range already has it. Runs that touch become one, and a
 * range that starts or ends inside a run cuts it there.
 */
import { wordRangeAt, type TextRange } from 'postext';
import type { TextEdit } from 'postext/annotate';
import { blockAt, isText, plainIndex, read } from './blocks.js';
import { divider, inlineOf, marked, type Inline } from './inline.js';
import { settle, type Ctx, type Step, type Want } from './settle.js';

/** The marks a format is written with: the one put, and the ones read. */
const FORMATS: Record<string, { put: string; test(mark: string): boolean }> = {
  formatBold: { put: '**', test: (m) => m.length === 2 && (m[0] === '*' || m[0] === '_') },
  formatItalic: { put: '*', test: (m) => m.length === 1 && (m[0] === '*' || m[0] === '_') },
};

export const isFormat = (inputType: string): boolean => inputType in FORMATS;

interface Piece {
  m: Inline;
  index: number;
  i: number;
  j: number;
  has: boolean[];
}

/** Put the format of `inputType` on a range, or take it off. A caret
 *  with nothing selected takes the word it is in. */
export function format(markdown: string, given: TextRange, inputType: string, ctx: Ctx): Step | null {
  const f = FORMATS[inputType];
  if (!f) return null;
  const r = read(markdown, ctx.parse);
  let range = given;
  if (range.start === range.end) {
    const b = r.blocks[blockAt(r, range.start, 'start')];
    const word = isText(b) ? wordRangeAt(markdown, range.start, { within: { start: b.sourceStart, end: b.sourceEnd } }) : null;
    if (!word) return null;
    range = word;
  }
  const A = blockAt(r, range.start, 'start');
  const B = blockAt(r, range.end, 'end');
  if (A < 0 || B < A) return null;
  const pieces: Piece[] = [];
  for (let index = A; index <= B; index++) {
    const b = r.blocks[index];
    if (!isText(b)) continue;
    const m = inlineOf(markdown, b);
    let i = index === A ? plainIndex(b, range.start) : 0;
    let j = index === B ? plainIndex(b, range.end) : m.start.length;
    // A mark does not open before a space nor close after one.
    while (i < j && /\s/.test(m.text[i]!)) i++;
    while (j > i && /\s/.test(m.text[j - 1]!)) j--;
    if (j > i) pieces.push({ m, index, i, j, has: marked(m, f.test) });
  }
  if (!pieces.length) return null;
  const on = !pieces.every((p) => p.has.slice(p.i, p.j).every(Boolean));
  const edits: TextEdit[] = [];
  const want: Want = { count: r.blocks.length, blocks: [] };
  for (const { m, index, i, j, has } of pieces) {
    want.blocks.push({ index, type: m.block.type, text: m.block.text });
    const mine = m.tokens.filter((t) => t.kind === 'mark' && t.pair >= 0 && f.test(t.text));
    const drop = (t: { at: number; text: string }) => edits.push({ start: t.at, end: t.at + t.text.length, text: '' });
    const put = (g: number) => edits.push({ start: divider(m, g), end: divider(m, g), text: f.put });
    // Between the first and the last character no run starts or ends.
    for (const t of mine) if (t.gap > i && t.gap < j) drop(t);
    if (on) {
      const before = mine.find((t) => t.gap === i && !t.opens);
      const after = mine.find((t) => t.gap === j && t.opens);
      // A run that ends where this one starts, or starts where it ends,
      // is the same run.
      if (!has[i]) {
        if (before) drop(before);
        else put(i);
      }
      if (!has[j - 1]) {
        if (after) drop(after);
        else put(j);
      }
    } else {
      // The run before closes after its last word and the run after
      // opens before its first: a run left holding only spaces goes.
      let c = i;
      while (c > 0 && /\s/.test(m.text[c - 1]!)) c--;
      let o = j;
      while (o < m.start.length && /\s/.test(m.text[o]!)) o++;
      const opened = mine.find((t) => t.opens && t.gap >= c && t.gap <= i);
      const closed = mine.find((t) => !t.opens && t.gap >= j && t.gap <= o);
      if (opened) drop(opened);
      else put(c);
      if (closed) drop(closed);
      else put(o);
    }
  }
  const first = pieces[0]!;
  const last = pieces[pieces.length - 1]!;
  return settle(markdown, [{
    edits,
    anchor: { at: first.m.start[first.i]!, bias: 'after' },
    caret: { at: last.m.end[last.j - 1]!, bias: 'before', affinity: 'upstream' },
  }], want, ctx, true);
}
