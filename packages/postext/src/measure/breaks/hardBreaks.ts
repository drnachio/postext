/**
 * Forced line breaks inside a paragraph (#620): the parser writes a
 * backslash ending a source line, or `\\`, as `BREAK_PLACEHOLDER` (U+2028,
 * LINE SEPARATOR). The text between two breaks is broken on its own, by
 * whichever breaker sets the paragraph (Knuth–Plass or line by line, the
 * word-by-word breaker or the CJK composer): a forced break splits a
 * Knuth–Plass paragraph into independent problems (the break is an infinite
 * penalty after glue that fills the line), so breaking each piece alone
 * finds the same lines. The pieces are then stacked as one paragraph:
 *
 * - every option that counts lines counts them through the whole paragraph:
 *   a piece that starts on line `n` gets the indents, the measures
 *   (`restWidths`), the lines that should not end on a hyphen
 *   (`avoidHyphenAtLines`) and the kept breaks (`keepBreaks`) of lines
 *   `n`, `n + 1`…;
 * - the line before a break is set at its natural width, as a paragraph's
 *   last line is (`isLastLine`), and flagged `hardBreak`; with
 *   `justifyForcedBreaks` (#1502) a justified paragraph justifies it
 *   instead, unless it holds a tab stop or a word wider than its measure.
 *   A piece whose last line could not be justified (one word, or word
 *   spaces past the ragged limit) is then set a line shorter when the
 *   breaker can: without a runt penalty it would rather leave a word alone
 *   on a line than shrink the spaces of the line before, which is right
 *   before a line set short and wrong before one set to the measure. Lines
 *   kept from another setting, each a piece, stay one line that way;
 * - the runt penalty and `lastLineRunt` are the last piece's, the
 *   paragraph's end; `looseness` is taken by the last piece that can take
 *   it, then the one before;
 * - the break trace (`MeasuredBlock.breaks`) numbers the item positions of
 *   piece `k` from `k × PIECE_STRIDE`, so a trace cut to its first lines
 *   still tells each piece its own.
 *
 * Two breaks in a row are one (the parser merges them); a piece with no
 * text sets no line.
 */

import type { InlineSpan } from '../../parse/types.js';
import { sliceSpan } from '../../parse/links.js';
import type { VDTLine } from '../../vdt.js';
import type { BreakTrace, LineWidthStep, MeasureBlockOptions, MeasuredBlock } from '../types.js';
import { lineIndentAt, lineMeasure, lineWidthAt, type LineInsetStep } from '../types.js';
import { justifiedSpaceRatios } from '../spaceRatios.js';
import { justifyLineWithTracking } from './givenBreaks.js';
import { RAGGED_SPACE_RATIO } from '../../knuthPlass/constants.js';

/** The forced line break in a paragraph's text (`BREAK_PLACEHOLDER`). */
export const FORCED_BREAK = ' ';

/** Where the item positions of each piece start in a combined break trace. */
export const PIECE_STRIDE = 1 << 24;

/** The spans cut at the forced breaks, the breaks dropped. A span set
 *  whole (a reference, a formula) holds none. With `breakAt` (#2275,
 *  `MeasureBlockOptions.breakAt`), also cut at that offset of the text,
 *  where no character is dropped. */
export function splitAtForcedBreaks(spans: readonly InlineSpan[], breakAt?: number): InlineSpan[][] {
  const pieces: InlineSpan[][] = [[]];
  let pos = 0;
  for (const span of spans) {
    const start = pos;
    pos += span.text.length;
    const cutInside = breakAt !== undefined && breakAt > start && breakAt < pos ? breakAt - start : undefined;
    if (breakAt === start && start > 0 && pieces[pieces.length - 1]!.length > 0) pieces.push([]);
    if (!span.text.includes(FORCED_BREAK) && cutInside === undefined) {
      pieces[pieces.length - 1]!.push(span);
      continue;
    }
    let from = 0;
    for (let i = 0; i <= span.text.length; i++) {
      const forced = i < span.text.length && span.text[i] === FORCED_BREAK;
      if (i < span.text.length && !forced && i !== cutInside) continue;
      if (i > from) pieces[pieces.length - 1]!.push(sliceSpan(span, from, i));
      if (i < span.text.length) pieces.push([]);
      from = forced ? i + 1 : i;
    }
  }
  return pieces;
}

/** The indents of lines `n`, `n + 1`… as a table (see `lineIndentsPx`),
 *  or none when they are all 0. */
function indentsFrom(options: MeasureBlockOptions | undefined, n: number): number[] | undefined {
  const until = Math.max(n, (options?.lineIndentsPx?.length ?? 2) - 1);
  const table: number[] = [];
  for (let li = n; li <= until; li++) table.push(lineIndentAt(options, li));
  return table.some((v) => v > 0) ? table : undefined;
}

/** The options of the piece that starts on line `n` of the paragraph
 *  (see the module comment). */
export function pieceOptions(
  options: MeasureBlockOptions | undefined,
  maxWidthPx: number,
  piece: number,
  n: number,
  last: boolean,
  looseness: number,
): MeasureBlockOptions {
  const { firstLineIndentPx: _first, hangingIndent: _hanging, lineIndentsPx: _table, justifyForcedBreaks: _justify, breakAt: _at, givenBreaks: _given, labelColumnPx, labelLength, numberSeams, restWidths, lineInsets, avoidHyphenAtLines, keepBreaks, looseness: _loose, runtPenalty, ...rest } = options ?? {};
  void _first;
  void _hanging;
  void _table;
  void _loose;
  void _justify;
  void _at;
  void _given;
  const out: MeasureBlockOptions = { ...rest };
  if (n === 0) {
    if (options?.firstLineIndentPx !== undefined) out.firstLineIndentPx = options.firstLineIndentPx;
    if (options?.hangingIndent !== undefined) out.hangingIndent = options.hangingIndent;
    if (options?.lineIndentsPx !== undefined) out.lineIndentsPx = options.lineIndentsPx;
  } else {
    const table = indentsFrom(options, n);
    if (table) out.lineIndentsPx = table;
  }
  // A bibliography entry's label column: its first line's.
  if (labelColumnPx !== undefined && piece === 0) out.labelColumnPx = labelColumnPx;
  // A heading's number (#679) opens its first piece.
  if (labelLength && piece === 0) out.labelLength = labelLength;
  // Seams are offsets into the whole text (#724): the first piece's.
  if (numberSeams?.length && piece === 0) out.numberSeams = numberSeams;
  if (restWidths && restWidths.length > 0) {
    const steps: LineWidthStep[] = [];
    const at = lineMeasure(maxWidthPx, restWidths, n);
    if (restWidths.some((s) => s.fromLine <= n)) steps.push({ fromLine: 0, maxWidthPx: at });
    for (const s of restWidths) if (s.fromLine > n) steps.push({ fromLine: s.fromLine - n, maxWidthPx: s.maxWidthPx });
    if (steps.length > 0) out.restWidths = steps;
  }
  // The lines set short beside a wrapped picture (#627), counted from the
  // piece's first line.
  if (lineInsets && lineInsets.length > 0) {
    const steps: LineInsetStep[] = [];
    for (const s of lineInsets) {
      if (s.toLine !== undefined && s.toLine < n) continue;
      steps.push({ ...s, fromLine: Math.max(0, s.fromLine - n), ...(s.toLine !== undefined ? { toLine: s.toLine - n } : {}) });
    }
    if (steps.length > 0) out.lineInsets = steps;
  }
  if (avoidHyphenAtLines) {
    const lines = avoidHyphenAtLines.filter((l) => l > n).map((l) => l - n);
    if (lines.length > 0) out.avoidHyphenAtLines = lines;
  }
  if (keepBreaks) {
    const at = keepBreaks.at.filter((a) => a >= piece * PIECE_STRIDE && a < (piece + 1) * PIECE_STRIDE).map((a) => a - piece * PIECE_STRIDE);
    if (at.length > 0) out.keepBreaks = { path: keepBreaks.path, at };
  }
  // A short last line before a forced break is the author's: the runt
  // penalty weighs the paragraph's own end only.
  if (runtPenalty !== undefined) out.runtPenalty = last ? runtPenalty : 0;
  if (looseness !== 0) out.looseness = looseness;
  return out;
}

/** Lines `lines` moved down by `dy`. */
function shifted(lines: readonly VDTLine[], dy: number): VDTLine[] {
  if (dy === 0) return [...lines];
  return lines.map((line) => ({ ...line, bbox: { ...line.bbox, y: line.bbox.y + dy }, baseline: line.baseline + dy }));
}

/**
 * Measure a paragraph whose spans hold forced line breaks (see the module
 * comment): `measurePiece` breaks the text of one piece with the options
 * given, as the paragraph's own breaker would.
 */
export function measureForcedBreaks(
  spans: readonly InlineSpan[],
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  measurePiece: (piece: InlineSpan[], options: MeasureBlockOptions) => MeasuredBlock,
  /** The regular word space (px, with the block's tracking): the unit of
   *  a justified line's ratios. Asked only with `justifyForcedBreaks`. */
  normalSpaceWidth?: () => number,
): MeasuredBlock {
  const pieces = splitAtForcedBreaks(spans, options?.breakAt);
  const lastPiece = pieces.length - 1;
  // A placeholder (a formula, a reference, a note marker) is no
  // whitespace: only a piece of spaces sets nothing.
  const blank = (piece: InlineSpan[]) => piece.every((s) => s.text.trim() === '');
  const justifies = options?.justifyForcedBreaks === true && options.textAlign === 'justify' && normalSpaceWidth !== undefined;
  /** Line `li` of the paragraph, the end of a piece, cannot be justified. */
  const tooShort = (line: VDTLine, li: number): boolean => {
    if (line.tabbed || line.wordOverflow || !line.segments) return false;
    const ratio = justifiedSpaceRatios(line.segments, lineWidthAt(maxWidthPx, options, li), normalSpaceWidth!()).justifiedSpaceRatio;
    return ratio === undefined || ratio > RAGGED_SPACE_RATIO;
  };
  const measureAll = (loose: readonly number[]): { results: (MeasuredBlock | null)[]; starts: number[] } => {
    const results: (MeasuredBlock | null)[] = [];
    const starts: number[] = [];
    let n = 0;
    pieces.forEach((piece, k) => {
      starts.push(n);
      if (blank(piece)) {
        results.push(null);
        return;
      }
      let r = measurePiece(piece, pieceOptions(options, maxWidthPx, k, n, k === lastPiece, loose[k] ?? 0));
      // A piece that ends on a line too short to justify (#1502): a line
      // shorter, when the breaker can set it so.
      if (justifies && k < lastPiece && r.lines.length > 1 && tooShort(r.lines[r.lines.length - 1]!, n + r.lines.length - 1)) {
        const tighter = measurePiece(piece, pieceOptions(options, maxWidthPx, k, n, false, (loose[k] ?? 0) - 1));
        if (tighter.lines.length > 0 && tighter.lines.length < r.lines.length) r = tighter;
      }
      results.push(r);
      n += r.lines.length;
    });
    return { results, starts };
  };
  let { results, starts } = measureAll([]);
  // Looseness: the last piece that can set itself that many lines longer
  // (or shorter) does, then the one before for what is left.
  const wanted = options?.looseness ?? 0;
  if (wanted !== 0) {
    const loose: number[] = pieces.map(() => 0);
    let remaining = wanted;
    for (let k = lastPiece; k >= 0 && remaining !== 0; k--) {
      const base = results[k];
      if (!base) continue;
      const trial = measurePiece(pieces[k]!, pieceOptions(options, maxWidthPx, k, starts[k]!, k === lastPiece, remaining));
      const delta = trial.lines.length - base.lines.length;
      if (delta === 0 || Math.sign(delta) !== Math.sign(remaining)) continue;
      loose[k] = remaining;
      remaining -= delta;
    }
    if (loose.some((v) => v !== 0)) ({ results, starts } = measureAll(loose));
  }

  const lines: VDTLine[] = [];
  let totalHeight = 0;
  const traces: number[] = [];
  let tracePath: BreakTrace['path'] | undefined;
  let traced = true;
  let lastMeasured: MeasuredBlock | undefined;
  results.forEach((r, k) => {
    if (!r || r.lines.length === 0) return;
    const placed = shifted(r.lines, lines.length * lineHeightPx);
    if (k < lastPiece) {
      const end = placed[placed.length - 1]!;
      const { justifiedSpaceRatio: _ratio, justifiedSpaceLimitRatio: _limit, ...ragged } = end;
      void _ratio;
      void _limit;
      // Justified (#1502, #2285): the line takes the measure of its place in
      // the paragraph, borrowing tracking within `maxJustifyTracking` when set.
      if (justifies && !end.tabbed && !end.wordOverflow && end.segments) {
        const lineW = lineWidthAt(maxWidthPx, options, lines.length + placed.length - 1);
        const jLine = justifyLineWithTracking(ragged, lineW, normalSpaceWidth!(), options);
        placed[placed.length - 1] = jLine.justifiedSpaceRatio !== undefined
          ? { ...jLine, isLastLine: false, hardBreak: true }
          : { ...ragged, isLastLine: true, hardBreak: true };
      } else {
        placed[placed.length - 1] = { ...ragged, isLastLine: true, hardBreak: true };
      }
    }
    lines.push(...placed);
    totalHeight += r.totalHeight;
    if (r.breaks && (tracePath === undefined || tracePath === r.breaks.path)) {
      tracePath = r.breaks.path;
      for (const a of r.breaks.at) traces.push(a + k * PIECE_STRIDE);
    } else {
      traced = false;
    }
    lastMeasured = r;
  });
  // The paragraph ends on its last line: a trailing break (none: the
  // parser keeps one at the end of a block as text) leaves no flag behind.
  const tail = lines[lines.length - 1];
  if (tail?.hardBreak) {
    const { hardBreak: _flag, ...end } = tail;
    void _flag;
    lines[lines.length - 1] = end;
  }
  return {
    lines,
    totalHeight,
    ...(traced && tracePath !== undefined ? { breaks: { path: tracePath, at: traces } } : {}),
    ...(lastMeasured?.lastLineRunt && results[lastPiece] === lastMeasured ? { lastLineRunt: true } : {}),
  };
}
