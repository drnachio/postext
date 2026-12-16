/**
 * Paragraphs with given line breaks (#2285):
 *
 * A paragraph may carry explicit line-break positions (`{breaks="42:a1b2c3,87-:d4e5f6"}`
 * or programmatic `ContentBlock.givenBreaks` / `MeasureBlockOptions.givenBreaks`):
 *
 * 1. **Breaks at given offsets**: each entry breaks at a UTF-16 offset in the
 *    paragraph's plain text. When `hyphen: true` (a trailing `-` in the
 *    attribute, e.g. `87-`), the break falls inside a word and draws a forced
 *    discretionary hyphen (`line.hyphenated = true`, `line.hardHyphen` unset,
 *    `line.hardBreak` unset) so the word stays whole in PDF `/ActualText`,
 *    HTML selection/copy, and reflowable EPUB.
 * 2. **Justified forced lines**: non-last forced lines in a justified paragraph
 *    justify across their line measure, borrowing tracking within
 *    `maxJustifyTracking` via `adjustLine` + `trackSegments` (shared with
 *    `measureForcedBreaks` / `justifyHardBreaks`).
 * 3. **Re-break from the first edited line**: when entries include a per-line
 *    hash (`lineBreakHash`), lines `0..k-1` whose text matches their hash stay
 *    pinned; from the first mismatched line `k` onward, the remainder of the
 *    paragraph is handed to the normal paragraph breaker (Knuth–Plass / CJK /
 *    greedy) with shifted indents, insets, and measures.
 */

import type { InlineSpan } from '../../parse/types.js';
import { sliceSpan } from '../../parse/links.js';
import type { VDTLine, VDTLineSegment } from '../../vdt.js';
import type { MeasureBlockOptions, MeasuredBlock } from '../types.js';
import { lineIndentAt, lineWidthAt } from '../types.js';
import { pieceOptions } from '../hardBreaks.js';
import { justifiedSpaceRatios } from '../spaceRatios.js';
import { adjustLine } from '../../knuthPlass/breakpoints/adjust.js';
import { trackSegments } from '../../knuthPlass/tracking.js';
import { graphemeCount } from '../graphemes.js';
import { measureTextWidth } from '../canvas.js';
import { hasCJK } from '../cjk/cjk.js';
import { joiningScriptIn } from '../rtl/joining.js';

/** One given line break inside a paragraph (#2285). */
export interface GivenLineBreak {
  /** UTF-16 offset in the paragraph's plain text where this line ends. */
  offset: number;
  /** Break falls inside a word and appends a forced discretionary hyphen. */
  hyphen?: true;
  /** Optional 6-hex-character FNV-1a hash of the line's plain text (`lineBreakHash`),
   *  used to detect the first edited line when the paragraph is edited. */
  hash?: string;
}

/** Deterministic 6-hex FNV-1a hash of a line's plain text for edit detection (#2285). */
export function lineBreakHash(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return ((h >>> 0) & 0xffffff).toString(16).padStart(6, '0');
}

/** Parse a `breaks="42:a1b2c3,87-:d4e5f6"` attribute value into `GivenLineBreak[]`.
 *  Returns `undefined` when empty or malformed. */
export function parseGivenBreaks(spec: string): GivenLineBreak[] | undefined {
  const parts = spec.split(',').map((s) => s.trim()).filter(Boolean);
  if (parts.length === 0) return undefined;
  const out: GivenLineBreak[] = [];
  for (const part of parts) {
    const m = /^(\d+)(-)?(?::([0-9a-fA-F]{4,8}))?$/.exec(part);
    if (!m) return undefined;
    const offset = Number(m[1]);
    if (!Number.isSafeInteger(offset) || offset <= 0) return undefined;
    out.push({
      offset,
      ...(m[2] === '-' ? { hyphen: true as const } : {}),
      ...(m[3] ? { hash: m[3].toLowerCase() } : {}),
    });
  }
  return out;
}

/** Serialize `GivenLineBreak[]` back to the `breaks="…"` attribute syntax. */
export function formatGivenBreaks(breaks: readonly GivenLineBreak[]): string {
  return breaks.map((b) => `${b.offset}${b.hyphen ? '-' : ''}${b.hash ? `:${b.hash}` : ''}`).join(',');
}

/** Compute per-line `GivenLineBreak[]` with hashes from a plain text and break
 *  specifications (useful for converters and tests). */
export function stampGivenBreakHashes(
  plainText: string,
  breaks: readonly { offset: number; hyphen?: boolean }[],
): GivenLineBreak[] {
  const out: GivenLineBreak[] = [];
  let start = 0;
  for (const b of breaks) {
    const end = Math.min(plainText.length, Math.max(start, b.offset));
    const slice = plainText.slice(start, end);
    out.push({
      offset: end,
      ...(b.hyphen ? { hyphen: true as const } : {}),
      hash: lineBreakHash(slice),
    });
    start = !b.hyphen && plainText[end] === ' ' ? end + 1 : end;
  }
  return out;
}

/** Slice a span list to `[from, to)` in plain-text UTF-16 offsets. */
function sliceSpansRange(spans: readonly InlineSpan[], from: number, to: number): InlineSpan[] {
  if (to <= from) return [];
  const out: InlineSpan[] = [];
  let pos = 0;
  for (const span of spans) {
    const start = pos;
    const end = start + span.text.length;
    pos = end;
    if (end <= from) continue;
    if (start >= to) break;
    const a = Math.max(0, from - start);
    const b = Math.min(span.text.length, to - start);
    if (b > a) {
      out.push(a === 0 && b === span.text.length ? span : sliceSpan(span, a, b));
    }
  }
  return out;
}

/** Justify a forced/given non-last line across `lineMaxWidth`, borrowing
 *  tracking within `options.justifyTrackingPx` (`maxJustifyTracking`) before
 *  computing `justifiedSpaceRatios`. Shared by `measureGivenBreaks` (#2285)
 *  and `measureForcedBreaks` (#1502). */
export function justifyLineWithTracking(
  line: VDTLine,
  lineMaxWidth: number,
  normalSpaceWidth: number,
  options: MeasureBlockOptions | undefined,
): VDTLine {
  const segments = line.segments;
  if (!segments || segments.length === 0 || line.tabbed || line.wordOverflow) return line;
  const maxStretch = options?.maxStretchRatio ?? 1.5;
  const minShrink = options?.minShrinkRatio ?? 0.8;
  const maxTrack = options?.justifyTrackingPx ?? 0;

  let naturalWidth = 0;
  let spaceCount = 0;
  let trackableChars = 0;
  let hasChip = false;
  for (const seg of segments) {
    naturalWidth += seg.width;
    if (seg.kind === 'space' && !seg.autospace) {
      spaceCount++;
    } else if (seg.kind === 'text') {
      if (seg.chip) hasChip = true;
      else if (!seg.sideMarker && !joiningScriptIn(seg.text)) {
        trackableChars += graphemeCount(seg.text);
      }
    }
  }
  if (spaceCount === 0) return line;

  let outSegments: VDTLineSegment[] = segments;
  let outBbox = line.bbox;
  let extraTracking = 0;

  if (maxTrack > 0 && trackableChars > 0 && !hasChip) {
    const stretch = spaceCount * normalSpaceWidth * Math.max(0, maxStretch - 1);
    const shrink = spaceCount * normalSpaceWidth * Math.max(0, 1 - minShrink);
    const adj = adjustLine(lineMaxWidth - naturalWidth, stretch, shrink, trackableChars, maxTrack, true);
    if (adj.tracking !== 0) {
      outSegments = segments.map((s) => ({ ...s }));
      const delta = trackSegments(outSegments, adj.tracking);
      outBbox = { ...line.bbox, width: line.bbox.width + delta };
      extraTracking = adj.tracking;
    }
  }

  const ratios = justifiedSpaceRatios(outSegments, lineMaxWidth, normalSpaceWidth);
  if (ratios.justifiedSpaceRatio === undefined) return line;
  return {
    ...line,
    bbox: outBbox,
    segments: outSegments,
    ...ratios,
    ...(extraTracking !== 0 ? { letterSpacing: (line.letterSpacing ?? 0) + extraTracking } : {}),
    isLastLine: false,
  };
}

function pickSegmentFontForHyphen(
  seg: VDTLineSegment,
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
): string {
  if (seg.fontString) return seg.fontString;
  if (seg.bold && seg.italic) return boldItalicFont;
  if (seg.bold) return boldFont;
  if (seg.italic) return italicFont;
  return normalFont;
}

/** Measure a paragraph with `options.givenBreaks` (#2285). Keeps every leading
 *  line whose offset and hash still match `plainText`, and delegates the
 *  remainder from the first edited line onward to `measureRemainder`. */
export function measureGivenBreaks(
  spans: InlineSpan[],
  plainText: string,
  normalFont: string,
  boldFont: string,
  italicFont: string,
  boldItalicFont: string,
  maxWidthPx: number,
  lineHeightPx: number,
  options: MeasureBlockOptions | undefined,
  measurePiece: (piece: InlineSpan[], opts: MeasureBlockOptions | undefined, widthPx: number) => MeasuredBlock,
  normalSpaceWidth: () => number,
): MeasuredBlock {
  const given = options?.givenBreaks ?? [];
  const { givenBreaks: _drop, ...baseOpts } = options ?? {};
  void _drop;

  // 1. Validate leading lines up to the first edited line `k`.
  const validLines: { start: number; end: number; nextStart: number; hyphen: boolean }[] = [];
  let cursor = 0;
  for (const brk of given) {
    const end = brk.offset;
    if (end <= cursor || end > plainText.length) break;
    if (brk.hash !== undefined && lineBreakHash(plainText.slice(cursor, end)) !== brk.hash) break;
    const isHyphen = brk.hyphen === true;
    if (isHyphen) {
      if (end >= plainText.length || /\s/.test(plainText[end - 1]!) || /\s/.test(plainText[end]!)) break;
    } else if (end < plainText.length) {
      const nextCh = plainText[end]!;
      const prevCh = plainText[end - 1]!;
      const okBoundary = /\s/.test(nextCh) || /[-–—/\u2010]/.test(prevCh) || hasCJK(prevCh + nextCh);
      if (!okBoundary) break;
    }
    const nextStart = !isHyphen && end < plainText.length && plainText[end] === ' ' ? end + 1 : end;
    validLines.push({ start: cursor, end, nextStart, hyphen: isHyphen });
    cursor = nextStart;
  }

  // If the very first line was edited, re-break the entire paragraph normally.
  if (validLines.length === 0) {
    return measurePiece(spans, baseOpts, maxWidthPx);
  }

  const pinnedLines: VDTLine[] = [];
  const justify = options?.textAlign === 'justify';
  const blockTracking = options?.letterSpacingPx ?? 0;

  for (let li = 0; li < validLines.length; li++) {
    const entry = validLines[li]!;
    const slice = sliceSpansRange(spans, entry.start, entry.end);
    if (slice.length === 0) continue;
    const indent = lineIndentAt(options, li);
    // Measure as a single un-wrapped line (huge measure) so the exact given slice stays on one line.
    const singleOpts: MeasureBlockOptions = {
      ...baseOpts,
      textAlign: 'left',
      optimal: false,
      optimalRagged: undefined,
      hyphenate: false,
      firstLineIndentPx: indent,
      hangingIndent: false,
      lineIndentsPx: undefined,
      restWidths: undefined,
      lineInsets: undefined,
      runtPenalty: 0,
      looseness: 0,
      keepBreaks: undefined,
      breakAt: undefined,
    };
    const m = measurePiece(slice, singleOpts, 1e6);
    const rawLine = m.lines[0];
    if (!rawLine) continue;

    let line: VDTLine = {
      ...rawLine,
      bbox: { ...rawLine.bbox, x: indent, y: pinnedLines.length * lineHeightPx },
      baseline: rawLine.baseline + pinnedLines.length * lineHeightPx,
      segments: rawLine.segments ? rawLine.segments.map((s) => ({ ...s })) : undefined,
      isLastLine: entry.nextStart >= plainText.length,
    };

    // Append forced discretionary hyphen (`hyphenated: true`, `hardHyphen` unset, `hardBreak` unset).
    if (entry.hyphen && line.segments && line.segments.length > 0) {
      let lastIdx = line.segments.length - 1;
      while (lastIdx >= 0 && line.segments[lastIdx]!.kind === 'space') lastIdx--;
      if (lastIdx >= 0) {
        const last = line.segments[lastIdx]!;
        if (last.kind === 'text' && !last.chip) {
          const segFont = pickSegmentFontForHyphen(last, normalFont, boldFont, italicFont, boldItalicFont);
          const hyphenW = measureTextWidth('-', segFont) + blockTracking + (last.tracking ?? 0);
          last.text += '-';
          last.width += hyphenW;
          line.text += '-';
          line.bbox = { ...line.bbox, width: line.bbox.width + hyphenW };
          line.hyphenated = true;
          line.givenBreakHyphen = true;
        }
      }
    }

    // Justify forced non-last lines across their line measure, borrowing tracking within maxJustifyTracking.
    if (justify && entry.nextStart < plainText.length) {
      const targetWidth = lineWidthAt(maxWidthPx, options, pinnedLines.length);
      line = justifyLineWithTracking(line, targetWidth, normalSpaceWidth(), options);
    }

    pinnedLines.push(line);
  }

  // 2. Remainder from the first edited line (or the final unpinned line) onward.
  if (cursor < plainText.length) {
    const tailSpans = sliceSpansRange(spans, cursor, plainText.length);
    if (tailSpans.length > 0) {
      const n = pinnedLines.length;
      const tailOpts = pieceOptions(baseOpts, maxWidthPx, n > 0 ? 1 : 0, n, true, options?.looseness ?? 0);
      const tailMeasured = measurePiece(tailSpans, tailOpts, maxWidthPx);
      const yShift = n * lineHeightPx;
      const shiftedTail = tailMeasured.lines.map((l) => ({
        ...l,
        bbox: { ...l.bbox, y: l.bbox.y + yShift },
        baseline: l.baseline + yShift,
      }));
      const lines = [...pinnedLines, ...shiftedTail];
      return {
        lines,
        totalHeight: lines.length * lineHeightPx,
        ...(tailMeasured.lastLineRunt ? { lastLineRunt: true } : {}),
      };
    }
  }

  if (pinnedLines.length > 0) {
    pinnedLines[pinnedLines.length - 1] = { ...pinnedLines[pinnedLines.length - 1]!, isLastLine: true };
  }
  return {
    lines: pinnedLines,
    totalHeight: pinnedLines.length * lineHeightPx,
  };
}
