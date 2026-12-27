// The markup of a block that prints nothing, as `computeSourceMap` skips it:
// the openers and closers of highlight marks, underlines and small caps, the
// references, and the code spans where they are text. Split out of
// sourceMapping.ts.
import { CHIP_PLACEHOLDER, MARK_OPENER, SMALLCAPS_OPENER, UNDERLINE_OPENER, extractInlineChips, extractInlineRefs, readMarkAt, readUnderlineAt } from '../inlineFormatting.js';
import { escapedAt } from '../inlineFormatting/markup.js';

/** A `:smallcaps[` at `r` that the parser took as markup: its closing `]`
 *  comes later on the same line (an unclosed one stays literal text). */
export function isSmallCapsOpenerAt(markdown: string, r: number, end: number): boolean {
  if (!markdown.startsWith(SMALLCAPS_OPENER, r)) return false;
  for (let j = r + SMALLCAPS_OPENER.length; j < end; j++) {
    const c = markdown[j]!;
    if (c === '\n') return false;
    if (c === '\\') { j++; continue; }
    if (c === ']') return j > r + SMALLCAPS_OPENER.length;
  }
  return false;
}

/** The markup of the highlight marks (`:mark[`, and `]{…}` after the
 *  text, #888) and of the underlines (`:underline[` and `]`, #1465) of
 *  `[from, end)`, which prints nothing: `[start, end)` source offsets in
 *  order. One in inline code (`code`) is text. */
export function markSourceSkips(markdown: string, from: number, end: number, code: Array<[number, number]>): Array<[number, number]> {
  const out: Array<[number, number]> = [];
  // Read in the block's own text (a mark reads forward only), so a block
  // costs its own length, not the document's.
  const block = markdown.slice(from, end);
  for (let k = block.indexOf(MARK_OPENER); k >= 0; k = block.indexOf(MARK_OPENER, k + 1)) {
    const at = from + k;
    if (code.some(([s, e]) => at >= s && at < e) || escapedAt(block, k)) continue;
    const read = readMarkAt(block, k);
    if (!read) continue;
    const close = at + MARK_OPENER.length + read.inner.length;
    out.push([at, at + MARK_OPENER.length], [close, from + read.end]);
  }
  // So does an underline's (`:underline[` and its `]`, #1465).
  for (let k = block.indexOf(UNDERLINE_OPENER); k >= 0; k = block.indexOf(UNDERLINE_OPENER, k + 1)) {
    const at = from + k;
    if (code.some(([s, e]) => at >= s && at < e) || escapedAt(block, k)) continue;
    const read = readUnderlineAt(block, k);
    if (read) out.push([at, at + UNDERLINE_OPENER.length], [from + read.end - 1, from + read.end]);
  }
  return out.length > 1 ? out.sort((a, b) => a[0] - b[0]) : out;
}

/** Whether a reference opens at `r`: `:ref{`, or LaTeX's `\ref{` or
 *  `\eqref{` (#530). */
export function refOpenerAt(markdown: string, r: number): boolean {
  const c = markdown[r];
  if (c === ':') return markdown.startsWith(':ref{', r);
  if (c === '\\') return markdown.startsWith('\\ref{', r) || markdown.startsWith('\\eqref{', r);
  return false;
}

// Read chips before cross-references as in the snippet parser. The
// fixed-width mask keeps all original offsets, including those after
// a multi-unit label. A chip can immediately follow a bare ID (#2604).
export function sourceRefs(markdown: string, from: number, end: number, hasChips: boolean) {
  let block = markdown.slice(from, end);
  if (hasChips) {
    const { chips } = extractInlineChips(block, 0);
    let at = 0;
    let masked = '';
    for (const chip of chips) {
      masked += block.slice(at, chip.sourceStart) + CHIP_PLACEHOLDER.repeat(chip.sourceEnd - chip.sourceStart);
      at = chip.sourceEnd;
    }
    if (at) block = masked + block.slice(at);
  }
  return extractInlineRefs(block, from).refs;
}

// Closing markup followed by the same escaped punctuation must
// leave the printed characters pointing at the escape payloads.
// Preserve literal copies and visible backslashes in code.
export function afterClosers(source: string, start: number, end: number, text: string, p: number): number {
  const ch = text[p]!;
  let slash = start + 1;
  while (slash < end && source[slash] === ch) slash++;
  if (slash + 1 >= end || source[slash] !== '\\' || source[slash + 1] !== ch) return start;
  let escaped = 1;
  while (slash + 2 * escaped + 1 < end && source[slash + 2 * escaped] === '\\' && source[slash + 2 * escaped + 1] === ch) escaped++;
  let visible = 1;
  while (text[p + visible] === ch) visible++;
  return text[p + visible] !== '\\' && visible <= escaped ? slash + 1 : start;
}

/** The inline code spans (`` `…` ``) of `[from, end)` that may hold a
 *  mark (`:name[`), as `[start, end)` source offsets in order; none when
 *  the block has no such mark. */
export function roleCodeSpans(markdown: string, from: number, end: number): Array<[number, number]> {
  const slice = markdown.slice(from, end);
  if (!slice.includes('`') || !/:[A-Za-z]+\[/.test(slice)) return [];
  const out: Array<[number, number]> = [];
  const re = /(?<!\\)`[^`\n]+?`/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(slice)) !== null) out.push([from + m.index, from + m.index + m[0].length]);
  return out;
}
