/**
 * Runs of inline text for the exercise expansion (#1225): a block's plain
 * text, its spans and its source map kept together, so a piece cut from a
 * block (an option, the right side of a pair) or a word the engine adds (a
 * label, a number) stays mapped to the source the Sandbox points at.
 */

import type { ContentBlock, InlineSpan } from '../parse/index.js';
import { sliceSpan } from '../parse/links.js';
import { keepsTyped } from '../parse/editing.js';
import { BREAK_PLACEHOLDER, CHIP_PLACEHOLDER } from '../parse/inlineFormatting.js';

/** A block's inline content: `text` is the spans joined, `sourceMap` one
 *  offset per character of it. */
export interface Run {
  text: string;
  spans: InlineSpan[];
  sourceMap: number[];
  /** Read from a block of the editing layout that keeps what a person
   *  typed (`ContentBlock.editing`, #1860): a block set from it keeps it
   *  too. */
  typed?: true;
  /** Where the line a forced break that ends the run opens stands in the
   *  source (#1867): the end of the block it was read from. */
  breakEnd?: number;
  /** An empty run's place in the source, in the editing layout (#1863):
   *  where the words of an empty part of an exercise (a paragraph of its
   *  statement, a side of a pair) are typed. A part set from it keeps a
   *  caret there. */
  place?: number;
}

export const EMPTY_RUN: Run = { text: '', spans: [], sourceMap: [] };

/** An empty run whose words are typed at `place` (#1863). */
export function emptyAt(place: number): Run {
  return { ...EMPTY_RUN, spans: [], sourceMap: [], place };
}

/** Where the words of an empty list item are typed (#1863): its first
 *  typed space, else just past its marker. */
export function itemPlace(block: Pick<ContentBlock, 'sourceMap' | 'sourceEnd'>): number {
  return block.sourceMap[0] ?? block.sourceEnd;
}

export function runOf(block: Pick<ContentBlock, 'text' | 'spans' | 'sourceMap'> & Partial<Pick<ContentBlock, 'editing' | 'sourceEnd'>>): Run {
  const run: Run = { text: block.text, spans: block.spans, sourceMap: block.sourceMap, ...(block.editing ? { typed: true as const } : {}) };
  if (block.editing && endsInBreak(block.text)) run.breakEnd = block.sourceEnd;
  return run;
}

/** Whether `text` ends in a forced break, and the spaces typed after it. */
function endsInBreak(text: string): boolean {
  let end = text.length;
  while (end > 0 && text.charCodeAt(end - 1) === 0x20) end--;
  return end > 0 && text[end - 1] === BREAK_PLACEHOLDER;
}

/** The characters a piece cut from an item leaves at the item's end, when
 *  they are white space only the editing layout keeps: spaces and forced
 *  breaks (#1860, #1867). */
function isTypedTail(code: number): boolean {
  return code === 0x20 || code === 0x2028;
}

/** `run` with the spaces typed at the end of `block`, the item it is cut
 *  from, in the editing layout (#1860). */
export function typedRun(run: Run, block: Pick<ContentBlock, 'text' | 'spans' | 'sourceMap' | 'editing' | 'sourceEnd'>): Run {
  return joinRuns(run, typedEnd(block));
}

/** The spaces and forced breaks typed at the end of `block` in the
 *  editing layout (#1860, #1867), which a piece cut from it and trimmed
 *  (an option, the right side of a pair) leaves out: set after that
 *  piece, they have their place there, and a break its line. */
export function typedEnd(block: Pick<ContentBlock, 'text' | 'spans' | 'sourceMap' | 'editing' | 'sourceEnd'>): Run {
  if (!block.editing) return EMPTY_RUN;
  let end = block.text.length;
  while (end > 0 && isTypedTail(block.text.charCodeAt(end - 1))) end--;
  return end === block.text.length || end === 0 ? EMPTY_RUN : sliceRun(runOf(block), end);
}

/** `[start, end)` of a run. */
export function sliceRun(run: Run, start: number, end: number = run.text.length): Run {
  start = Math.max(0, Math.min(start, run.text.length));
  end = Math.max(start, Math.min(end, run.text.length));
  const spans: InlineSpan[] = [];
  let at = 0;
  for (const s of run.spans) {
    const a = at;
    const b = at + s.text.length;
    at = b;
    if (b <= start || a >= end) continue;
    const from = Math.max(start, a) - a;
    const to = Math.min(end, b) - a;
    spans.push(from === 0 && to === s.text.length ? s : sliceSpan(s, from, to));
  }
  return {
    text: run.text.slice(start, end), spans, sourceMap: run.sourceMap.slice(start, end), ...(run.typed ? { typed: true as const } : {}),
    ...(run.breakEnd !== undefined && end === run.text.length ? { breakEnd: run.breakEnd } : {}),
  };
}

/** The runs one after another. */
export function joinRuns(...runs: Run[]): Run {
  const out: Run = { text: '', spans: [], sourceMap: [] };
  for (const r of runs) {
    out.text += r.text;
    out.spans.push(...r.spans);
    out.sourceMap.push(...r.sourceMap);
    if (r.typed) out.typed = true;
    // The run that ends the text says where its final break opens a line.
    if (r.breakEnd !== undefined) out.breakEnd = r.breakEnd;
    else if (r.text !== '') delete out.breakEnd;
  }
  return out;
}

/** Words the engine sets (a label, a number), mapped to `at`. */
export function textRun(text: string, at: number, style: Partial<InlineSpan> = {}): Run {
  if (text === '') return EMPTY_RUN;
  return { text, spans: [{ text, bold: false, italic: false, ...style }], sourceMap: new Array<number>(text.length).fill(at) };
}

/** A run whose spans are all set bold (or `italic`). */
export function styledRun(run: Run, style: Partial<Pick<InlineSpan, 'bold' | 'italic'>>): Run {
  return { ...run, spans: run.spans.map((s) => ({ ...s, ...style })) };
}

/** The run with the white space at its ends taken off. `keep`: the ends
 *  where a forced break stays, with what is past it (#1877). */
export function trimRun(run: Run, keep: { start?: boolean; end?: boolean } = {}): Run {
  let a = 0;
  let b = run.text.length;
  while (a < b && /\s/u.test(run.text[a]!) && !(keep.start && run.text[a] === BREAK_PLACEHOLDER)) a++;
  while (b > a && /\s/u.test(run.text[b - 1]!) && !(keep.end && run.text[b - 1] === BREAK_PLACEHOLDER)) b--;
  return a === 0 && b === run.text.length ? run : sliceRun(run, a, b);
}

/** The run cut at every match of `sep` (a plain-text pattern), trimmed. */
export function splitRun(run: Run, sep: RegExp): Run[] {
  const out: Run[] = [];
  const re = new RegExp(sep.source, sep.flags.includes('g') ? sep.flags : sep.flags + 'g');
  let last = 0;
  for (let m = re.exec(run.text); m; m = re.exec(run.text)) {
    if (m[0].length === 0) { re.lastIndex++; continue; }
    out.push(trimRun(sliceRun(run, last, m.index)));
    last = m.index + m[0].length;
  }
  out.push(trimRun(sliceRun(run, last)));
  return out;
}

/** Where the words of a chip stand in the source, counted from the chip's
 *  own offset `at` (`chip.sourceOffsets`, #1811): when the run is text of
 *  the source read in order from `at` (a word of the bank, a word to mark),
 *  not words the engine sets. */
export function chipSource(run: Run, at: number): { sourceOffsets?: number[] } {
  const map = run.sourceMap;
  if (map.length === 0 || map.length !== run.text.length || map[0] !== at) return {};
  for (let i = 1; i < map.length; i++) if (map[i]! <= map[i - 1]!) return {};
  return { sourceOffsets: map.map((o) => o - at) };
}

/** A run that repeats text set elsewhere (an option in the answer key):
 *  every character at the offset of its first word of the source, so the
 *  caret of that text stays where the exercise sets it (#1812). */
export function repeatedRun(run: Run, anchor: number): Run {
  const at = run.sourceMap.find((o) => o !== anchor) ?? anchor;
  return { ...run, sourceMap: run.sourceMap.map(() => at) };
}

/** The plain text of a run, its chips' words included. */
export function plain(run: Run | InlineSpan[]): string {
  const spans = Array.isArray(run) ? run : run.spans;
  return spans.map((s) => (s.chip ? plain(s.chip.spans) : s.tab ? ' ' : s.text)).join('');
}

/** A word the exercise prints from an item of its list (a word to find):
 *  set as the engine's, and read where the item writes it when it prints
 *  as written (#1812). */
export function wordRun(word: string, item: Pick<ContentBlock, 'text' | 'spans' | 'sourceMap'> | undefined, at: number): Run {
  const written = item ? trimRun(runOf(item)) : undefined;
  const run = textRun(word, at);
  return written && written.text === word && word !== '' ? { ...run, sourceMap: written.sourceMap } : run;
}

/** A content block of `type` holding `run`. */
export function blockOfRun(type: ContentBlock['type'], run: Run, fields: Partial<ContentBlock> = {}): ContentBlock {
  const start = run.sourceMap.length > 0 ? Math.min(...run.sourceMap) : (fields.sourceStart ?? 0);
  const end = run.sourceMap.length > 0 ? Math.max(...run.sourceMap) + 1 : (fields.sourceEnd ?? start);
  // What a person typed in the editing layout has its place (#1860).
  const typed = run.typed && run.text !== '' && keepsTyped(run.text) ? { editing: true as const } : {};
  const opened = typed.editing && run.breakEnd !== undefined && endsInBreak(run.text) ? { breakEnd: run.breakEnd } : {};
  return { type, text: run.text, spans: run.spans, sourceMap: run.sourceMap, sourceStart: start, sourceEnd: end, ...typed, ...opened, ...fields };
}

/** A chip span holding `run`. */
export function chipSpan(style: string, run: Run, extra: Partial<NonNullable<InlineSpan['chip']>> = {}): InlineSpan {
  return { text: CHIP_PLACEHOLDER, bold: false, italic: false, chip: { style, spans: run.spans.length > 0 ? run.spans : [{ text: run.text, bold: false, italic: false }], ...extra } };
}

/** A run of one chip, mapped to `at`. */
export function chipRun(style: string, run: Run, at: number, extra: Partial<NonNullable<InlineSpan['chip']>> = {}): Run {
  return { text: CHIP_PLACEHOLDER, spans: [chipSpan(style, run, { ...chipSource(run, at), ...extra })], sourceMap: [at] };
}
