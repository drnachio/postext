// Design text in Chinese or Japanese (#637): a heading design or an opener,
// a running head, a page design or a part page whose text composes as CJK
// is broken and spaced by the body's composer (`measure/cjk/cjkCompose.ts`):
// the line-start and line-end rules of `cjk.lineBreak`, the mark widths of
// `cjk.punctuationWidth` and `compressAdjacent`, the Han–Latin space,
// hanging punctuation and the book-title rule. Its lines come back as
// design runs: a mark that gave up blank, or a space whose width is not
// its glyph's, is a run of its own whose `width` is its box and whose
// `inkOffset` places the glyph in it, as on a body segment; a dash of a
// 破折号 keeps the stretch that joins the pair into one rule (`inkScale`,
// #652).
//
// Spaces a row begins with. The composer drops them, as it does where a
// paragraph of the body begins. The ones a person typed in a title the
// editing layout mirrors (#1822) go the way the body's do
// (`pipeline/blocks/editingLines.ts`): no-break spaces while the lines are
// cut, spaces again once they are, in a run of their own as wide as the
// renderers paint it.

import type { InlineSpan } from '../parse/types.js';
import type { VDTLine } from '../vdt.js';
import { composeCjkParagraph, composesAsCjk } from '../measure/cjk/cjkCompose.js';
import { getCjkComposition } from '../measure/cjk/cjkPunctuation.js';
import type { DesignTextRun } from './richText.js';

/** The fonts a CJK design text is set in: the element's, and the ones its
 *  inline marks pick (bold, italic). */
export interface CjkDesignFonts {
  normal: string;
  bold: string;
  italic: string;
  boldItalic: string;
}

/** A line of CJK design text: its text, width (a hung mark left out),
 *  runs (absent when the line is one run in the element's font at the
 *  glyphs' own advances) and where it starts in its room. */
export interface CjkDesignLine {
  text: string;
  width: number;
  runs?: DesignTextRun[];
  xOffset: number;
}

/** Whether a design text (one paragraph or line of it) is set by the CJK
 *  composer: the document composes design text (`cjk.composeDesignText`,
 *  on unless a configuration stored before #637 pins it off) and the text
 *  composes as CJK, as a body paragraph would. */
export function composesDesignAsCjk(text: string): boolean {
  return getCjkComposition().plainDesignText !== true && composesAsCjk(text);
}

/** Room for one line when a text is laid out on its natural width. */
const UNBOUNDED_PX = 1e7;

const NO_BREAK_SPACE = '\u00a0';

/** `spans` with the `count` spaces before their first character that is
 *  none as no-break spaces: what a line keeps where it starts. The spaces
 *  before those (a template's, ahead of the title) stay the composer's to
 *  drop. */
function withOpeningSpaces(spans: InlineSpan[], count: number): InlineSpan[] {
  const leading = (text: string): number => {
    let n = 0;
    while (text[n] === ' ') n++;
    return n;
  };
  let total = 0;
  for (const span of spans) {
    const n = leading(span.text);
    total += n;
    if (n < span.text.length) break;
  }
  let skip = Math.max(0, total - count);
  let left = total - skip;
  return spans.map((span) => {
    if (left === 0) return span;
    const n = leading(span.text);
    const kept = Math.min(skip, n);
    skip -= kept;
    left -= n - kept;
    return n === kept ? span : { ...span, text: span.text.slice(0, kept) + NO_BREAK_SPACE.repeat(n - kept) + span.text.slice(n) };
  });
}

/** `line`, the first of a row measured through {@link withOpeningSpaces},
 *  with those `count` characters as the spaces they are: each run of them
 *  as wide as `measureIn` finds its spaces, and the line with it. */
function restoreOpeningSpaces(line: CjkDesignLine, count: number, fonts: CjkDesignFonts, measureIn: (text: string, font: string) => number): CjkDesignLine {
  const lead = (text: string, most: number): number => {
    let n = 0;
    while (n < most && text[n] === NO_BREAK_SPACE) n++;
    return n;
  };
  const total = lead(line.text, count);
  if (total === 0) return line;
  const text = ' '.repeat(total) + line.text.slice(total);
  /** How much wider `n` spaces are than the no-break spaces measured. */
  const wider = (n: number, font: string): number => measureIn(' '.repeat(n), font) - measureIn(NO_BREAK_SPACE.repeat(n), font);
  if (!line.runs) return { ...line, text, width: line.width + wider(total, fonts.normal) };
  let left = total;
  let width = line.width;
  const runs = line.runs.map((run) => {
    const n = left === 0 || run.chip ? 0 : lead(run.text, left);
    left = n > 0 && n === run.text.length ? left - n : 0;
    if (n === 0) return run;
    const spaces = ' '.repeat(n);
    // A run of nothing else is as wide as its spaces; one that goes on
    // into letters keeps what the composer gave them.
    const set = n === run.text.length ? measureIn(spaces, run.fontString) : run.width + wider(n, run.fontString);
    width += set - run.width;
    const next: DesignTextRun = { ...run, text: spaces + run.text.slice(n), width: set };
    if (n === run.text.length) delete next.inkOffset;
    return next;
  });
  return { ...line, text, width, runs };
}

/**
 * Compose one paragraph of design text (no newline in it) with the CJK
 * composer: `spans` in `fonts`, lines `maxWidth` wide less `indents[i]`
 * (the last repeating; the line starts that far in), or one line when
 * `maxWidth` is undefined. `measureIn` measures a run's text as the
 * renderers paint it (tracking included), so a run whose box is its
 * glyphs' advance carries no `inkOffset`. `seams` are where the rule of
 * 二、三日 stops reading (#724).
 */
export function composeCjkDesignParagraph(
  spans: InlineSpan[],
  fonts: CjkDesignFonts,
  maxWidth: number | undefined,
  lineHeightPx: number,
  letterSpacingPx: number,
  measureIn: (text: string, font: string) => number,
  indents: readonly number[] = [],
  /** Where a number the layout wrote meets a text mirrored from the
   *  document, as offsets into the paragraph (#724,
   *  `MeasureBlockOptions.numberSeams`). */
  seams: readonly number[] = [],
  /** How many of the spaces the paragraph begins with a person typed in
   *  the editing layout (#1822): the first line keeps them. */
  typedSpaces = 0,
): CjkDesignLine[] {
  const measured = composeCjkParagraph(typedSpaces > 0 ? withOpeningSpaces(spans, typedSpaces) : spans, fonts.normal, fonts.bold, fonts.italic, fonts.boldItalic, maxWidth ?? UNBOUNDED_PX, lineHeightPx, {
    textAlign: 'left',
    ...(letterSpacingPx !== 0 ? { letterSpacingPx } : {}),
    ...(indents.some((x) => x > 0) ? { lineIndentsPx: indents } : {}),
    ...(seams.length > 0 ? { numberSeams: seams } : {}),
  });
  const lines = measured.lines.map((line) => designLineOf(line, fonts, measureIn));
  if (typedSpaces > 0 && lines.length > 0) lines[0] = restoreOpeningSpaces(lines[0]!, typedSpaces, fonts, measureIn);
  return lines;
}

/** A composed line as design runs (see the module comment). */
export function designLineOf(line: VDTLine, fonts: CjkDesignFonts, measureIn: (text: string, font: string) => number): CjkDesignLine {
  const runs: DesignTextRun[] = [];
  // Room a Han–Latin space (no text) left before the first run.
  let lead = 0;
  for (const seg of line.segments ?? []) {
    if (seg.text === '') {
      if (!(seg.width > 0)) continue;
      const prev = runs[runs.length - 1];
      if (prev) {
        prev.width += seg.width;
        prev.inkOffset ??= 0;
      } else lead += seg.width;
      continue;
    }
    const font = seg.fontString ?? (seg.bold ? (seg.italic ? fonts.boldItalic : fonts.bold) : seg.italic ? fonts.italic : fonts.normal);
    const run: DesignTextRun = { text: seg.text, fontString: font, width: seg.width };
    if (seg.baselineShift) run.baselineShift = seg.baselineShift;
    if (seg.stacked) run.stacked = true;
    if (seg.tcy) run.tcy = true;
    else if (seg.orientation) run.orientation = seg.orientation;
    if (seg.inkOffset !== undefined) run.inkOffset = seg.inkOffset;
    else if (!seg.stacked && Math.abs(measureIn(seg.text, font) - seg.width) > 0.01) run.inkOffset = 0;
    // A dash of a 破折号: its offset is where the stretched glyph starts
    // (`dashRule`), so the run keeps the stretch too (#652).
    if (seg.inkScale !== undefined) run.inkScale = seg.inkScale;
    // A heading title's chip (#1162): its box, as wide as the segment.
    if (seg.chip) {
      run.chip = seg.chip;
      delete run.inkOffset;
    }
    if (lead > 0) {
      run.width += lead;
      run.inkOffset = (run.inkOffset ?? 0) + lead;
      lead = 0;
    }
    runs.push(run);
  }
  const text = runs.map((r) => r.text).join('');
  const width = line.bbox.width;
  const plain = runs.length === 1 && runs[0]!.fontString === fonts.normal && runs[0]!.inkOffset === undefined && runs[0]!.inkScale === undefined
    && !runs[0]!.baselineShift && !runs[0]!.tcy && !runs[0]!.orientation && !runs[0]!.chip;
  return { text, width, ...(plain || runs.length === 0 ? {} : { runs }), xOffset: line.bbox.x };
}
