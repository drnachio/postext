// Greedy line walker for prepared plain text (`layoutNextLine`), matching
// Blink's line-breaking geometry: fast path for simple text, full walker for
// soft hyphens, unbroken boundaries, preserved spaces, tabs, and grapheme-level
// emergency overflow breaking.
import { findGraphemeEnds } from './lineBreaks.js';
import { LINE_FIT_EPSILON } from './prepare.js';
import {
  FLAG_RETURNABLE,
  FLAG_UNBROKEN,
  KIND_BITS,
  KIND_CONTROL,
  KIND_HARD_BREAK,
  KIND_PRESERVED_SPACE,
  KIND_SOFT_HYPHEN,
  KIND_SPACE,
  KIND_TAB,
  KIND_ZERO_WIDTH_BREAK,
  KIND_ZERO_WIDTH_GLUE,
  type LayoutCursor,
  type LayoutLine,
  type PreparedTextWithSegments,
} from './types.js';

const BREAK_AFTER_KINDS =
  (1 << KIND_SPACE)
  | (1 << KIND_ZERO_WIDTH_BREAK)
  | (1 << KIND_SOFT_HYPHEN)
  | (1 << KIND_PRESERVED_SPACE)
  | (1 << KIND_TAB);

const HANGING_KINDS = (1 << KIND_PRESERVED_SPACE) | (1 << KIND_TAB);

const TEXT_START_CURSOR: LayoutCursor = { segmentIndex: 0, graphemeIndex: 0 };

function breaksAfterKind(kind: number): boolean {
  return ((1 << kind) & BREAK_AFTER_KINDS) !== 0;
}

function isDiscretionaryLineEnd(
  segmentFlags: Uint8Array,
  segmentCount: number,
  endSegmentIndex: number,
  endGraphemeIndex: number,
): boolean {
  return endGraphemeIndex === 0
    && endSegmentIndex > 0
    && endSegmentIndex < segmentCount
    && (segmentFlags[endSegmentIndex - 1]! & KIND_BITS) === KIND_SOFT_HYPHEN;
}

function consumesAtLineStart(kind: number, atChunkStart: boolean): boolean {
  return kind === KIND_SPACE || kind === KIND_SOFT_HYPHEN || (kind === KIND_ZERO_WIDTH_BREAK && !atChunkStart);
}

function getTabAdvance(position: number, tabStopAdvance: number, minimumAdvance: number): number {
  if (tabStopAdvance <= 0) return 0;
  const pastStop = position - Math.floor(position / tabStopAdvance) * tabStopAdvance;
  const advance = tabStopAdvance - pastStop;
  return advance < minimumAdvance ? advance + tabStopAdvance : advance;
}

function normalizePreparedLineStart(prepared: PreparedTextWithSegments, cursor: LayoutCursor): boolean {
  const segmentFlags = prepared._segmentFlags;
  const segmentCount = prepared.widths.length;
  let segmentIndex = cursor.segmentIndex;
  if (segmentIndex >= segmentCount) return false;
  if (cursor.graphemeIndex > 0) return true;
  let atChunkStart = segmentIndex === 0 || (segmentFlags[segmentIndex - 1]! & KIND_BITS) === KIND_HARD_BREAK;
  while (true) {
    const kind = segmentFlags[segmentIndex]! & KIND_BITS;
    if (kind === KIND_HARD_BREAK) {
      if (atChunkStart) {
        cursor.segmentIndex = segmentIndex;
        cursor.graphemeIndex = 0;
        return true;
      }
      if (++segmentIndex >= segmentCount) return false;
      cursor.segmentIndex = segmentIndex;
      cursor.graphemeIndex = 0;
      atChunkStart = true;
    } else if (consumesAtLineStart(kind, atChunkStart)) {
      if (++segmentIndex >= segmentCount) return false;
    } else {
      cursor.segmentIndex = segmentIndex;
      cursor.graphemeIndex = 0;
      return true;
    }
  }
}

function returnsFromUnfitHyphen(
  prepared: PreparedTextWithSegments,
  lineStartSegmentIndex: number,
  breakSegmentIndex: number,
  breakWidth: number,
  fitLimit: number,
): boolean {
  const contexts = prepared._discretionaryHyphenContexts;
  const segmentFlags = prepared._segmentFlags;
  const softHyphenIndex = breakSegmentIndex - 1;
  if (
    softHyphenIndex < lineStartSegmentIndex
    || (segmentFlags[softHyphenIndex]! & KIND_BITS) !== KIND_SOFT_HYPHEN
    || breakWidth <= fitLimit
  ) {
    return false;
  }
  const overflow = breakWidth - fitLimit;
  let narrowing = 0;
  if (contexts !== null) {
    for (let i = lineStartSegmentIndex; i < softHyphenIndex; i++) narrowing += contexts[i]!;
  }
  return narrowing < overflow;
}

function stepPreparedSimpleLineGeometry(
  prepared: PreparedTextWithSegments,
  cursor: LayoutCursor,
  maxWidth: number,
): number {
  const widths = prepared.widths;
  const segmentFlags = prepared._segmentFlags;
  const breakableFitAdvances = prepared._breakableFitAdvances;
  const lineEndTrims = prepared._lineEndTrims;
  const fitLimit = Math.max(0, maxWidth) + LINE_FIT_EPSILON;
  const start = cursor.segmentIndex;

  const startAdvances = breakableFitAdvances[start]!;
  const startW = widths[start]!;
  const startTrim = lineEndTrims === null ? 0 : lineEndTrims[start]!;
  let lineW: number;
  let endTrimmed = 0;

  if (cursor.graphemeIndex > 0 || (startW - startTrim > fitLimit && startAdvances !== null)) {
    const startExtras = prepared._breakableLineStartExtras?.[start] ?? null;
    let g = cursor.graphemeIndex + 1;
    lineW = startExtras === null ? startAdvances[g - 1]! : startAdvances[g - 1]! + startExtras[g - 1]!;
    for (; g < startAdvances.length; g++) {
      if (lineW + startAdvances[g]! > fitLimit) {
        cursor.graphemeIndex = g;
        return lineW;
      }
      lineW += startAdvances[g]!;
    }
  } else {
    lineW = startW;
    if (startW > fitLimit) endTrimmed = startTrim;
  }

  for (let i = start + 1; i < widths.length; i++) {
    const w = widths[i]!;
    const endTrim = lineEndTrims === null ? 0 : lineEndTrims[i]!;
    if (lineW + w - endTrim > fitLimit) {
      const hangs = breaksAfterKind(segmentFlags[i]! & KIND_BITS);
      cursor.segmentIndex = hangs ? i + 1 : i;
      cursor.graphemeIndex = 0;
      return !hangs && breaksAfterKind(segmentFlags[i - 1]! & KIND_BITS)
        ? lineW - widths[i - 1]!
        : lineW - endTrimmed;
    }
    lineW += w;
    endTrimmed = lineW > fitLimit ? endTrim : 0;
  }
  cursor.segmentIndex = widths.length;
  cursor.graphemeIndex = 0;
  return lineW - endTrimmed;
}

function stepPreparedComplexLineGeometry(
  prepared: PreparedTextWithSegments,
  cursor: LayoutCursor,
  maxWidth: number,
): number | null {
  const widths = prepared.widths;
  const segmentFlags = prepared._segmentFlags;
  const breakableFitAdvances = prepared._breakableFitAdvances;
  const discretionaryHyphenWidth = prepared._discretionaryHyphenWidth;
  const lineEndTrims = prepared._lineEndTrims;
  const tabStopAdvance = prepared._tabStopAdvance;
  const minimumTabAdvance = prepared._minimumTabAdvance;
  const segmentCount = widths.length;

  const availableWidth = Math.max(0, maxWidth);
  const fitLimit = availableWidth + LINE_FIT_EPSILON;
  const retreatsFromUnfitHyphen = prepared._discretionaryHyphenContexts !== null;

  const lineStartSegmentIndex = cursor.segmentIndex;
  const lineStartGraphemeIndex = cursor.graphemeIndex;

  if ((segmentFlags[lineStartSegmentIndex]! & KIND_BITS) === KIND_HARD_BREAK) {
    cursor.segmentIndex = lineStartSegmentIndex + 1;
    cursor.graphemeIndex = 0;
    return 0;
  }

  let lineW = 0;
  let hasContent = false;
  let lineEndSegmentIndex = lineStartSegmentIndex;
  let lineEndGraphemeIndex = lineStartGraphemeIndex;
  let pendingBreakSegmentIndex = -1;
  let pendingBreakWidth = 0;
  let fitBreakSegmentIndex = -1;
  let fitBreakPaintWidth = 0;
  let hangEndSegmentIndex = -1;
  let hangStartWidth = 0;
  let lineEndTrimmed = 0;
  let endSegmentIndex = -1;
  let endGraphemeIndex = 0;
  let endWidth = 0;
  let returnsFromHyphen = false;

  decided: {
    let consumedEndSegmentIndex: number;
    for (let i = lineStartSegmentIndex; ; i++) {
      if (i >= segmentCount) {
        consumedEndSegmentIndex = segmentCount;
        break;
      }
      let fillStart: number;
      const flags = segmentFlags[i]!;
      const kind = flags & KIND_BITS;
      if (kind === KIND_HARD_BREAK) {
        consumedEndSegmentIndex = i + 1;
        break;
      }
      const breakAfter = ((1 << kind) & BREAK_AFTER_KINDS) !== 0;
      const startGraphemeIndex = i === lineStartSegmentIndex ? lineStartGraphemeIndex : 0;
      const w = kind !== KIND_TAB
        ? widths[i]!
        : getTabAdvance(lineW, tabStopAdvance, minimumTabAdvance);
      const endTrim = lineEndTrims === null ? 0 : lineEndTrims[i]!;

      if (kind === KIND_SOFT_HYPHEN && startGraphemeIndex === 0) {
        if (hasContent) {
          lineEndSegmentIndex = i + 1;
          lineEndGraphemeIndex = 0;
          if (i + 1 < segmentCount && (segmentFlags[i + 1]! & KIND_BITS) !== KIND_HARD_BREAK) {
            pendingBreakSegmentIndex = i + 1;
            pendingBreakWidth = lineW + discretionaryHyphenWidth;
            if (retreatsFromUnfitHyphen && pendingBreakWidth <= fitLimit) {
              fitBreakSegmentIndex = pendingBreakSegmentIndex;
              fitBreakPaintWidth = pendingBreakWidth;
            }
          }
        }
        continue;
      }

      const fitAdvance = breakAfter ? (kind === KIND_TAB ? w : 0) : (w !== 0 || kind === KIND_CONTROL ? w : 0);
      const hangs = ((1 << kind) & HANGING_KINDS) !== 0;
      if (hangs) {
        if (hangEndSegmentIndex !== i) hangStartWidth = lineW - lineEndTrimmed;
        hangEndSegmentIndex = i + 1;
      }

      if (!hasContent) {
        if (startGraphemeIndex > 0) {
          fillStart = startGraphemeIndex;
        } else if (fitAdvance - endTrim > fitLimit && breakableFitAdvances[i] !== null && !hangs) {
          fillStart = 0;
        } else {
          hasContent = true;
          lineEndSegmentIndex = i + 1;
          lineEndGraphemeIndex = 0;
          lineW = w;
          lineEndTrimmed = fitAdvance > fitLimit ? endTrim : 0;
          if (breakAfter && (i + 1 === segmentCount || (segmentFlags[i + 1]! & FLAG_UNBROKEN) === 0)) {
            pendingBreakSegmentIndex = i + 1;
            pendingBreakWidth = hangs ? hangStartWidth : kind === KIND_TAB ? lineW : lineW - w;
          }
          if (retreatsFromUnfitHyphen && breakAfter && pendingBreakWidth + discretionaryHyphenWidth <= fitLimit) {
            fitBreakSegmentIndex = pendingBreakSegmentIndex;
            fitBreakPaintWidth = pendingBreakWidth;
          }
          continue;
        }
      } else {
        const newFitW = hangs ? hangStartWidth : lineW + fitAdvance;
        if (newFitW - endTrim > fitLimit) {
          const contentW = lineW - lineEndTrimmed;
          if (
            breakAfter
            && (hangs || kind !== KIND_TAB)
            && (contentW <= fitLimit || (pendingBreakSegmentIndex < 0 && (kind === KIND_SPACE || kind === KIND_ZERO_WIDTH_BREAK)))
          ) {
            endWidth = hangs ? hangStartWidth : contentW;
            lineW += w;
            endSegmentIndex = i + 1;
            endGraphemeIndex = 0;
            break decided;
          }
          const unbroken = (flags & FLAG_UNBROKEN) !== 0;
          if (unbroken && pendingBreakSegmentIndex >= 0) {
            lineEndSegmentIndex = pendingBreakSegmentIndex;
            lineEndGraphemeIndex = 0;
          }
          if (!unbroken || pendingBreakSegmentIndex >= 0) {
            returnsFromHyphen = true;
            break decided;
          }
          if (breakableFitAdvances[i] === null) {
            returnsFromHyphen = true;
            break decided;
          }
          fillStart = 0;
        } else {
          if ((flags & FLAG_RETURNABLE) !== 0 && !breakAfter && pendingBreakSegmentIndex !== i) {
            pendingBreakSegmentIndex = i;
            pendingBreakWidth = lineW;
          }
          if (
            retreatsFromUnfitHyphen
            && !breakAfter
            && (flags & FLAG_UNBROKEN) === 0
            && i > lineStartSegmentIndex
            && !breaksAfterKind(segmentFlags[i - 1]! & KIND_BITS)
            && lineW + discretionaryHyphenWidth <= fitLimit
          ) {
            fitBreakSegmentIndex = i;
            fitBreakPaintWidth = lineW;
          }
          lineEndSegmentIndex = i + 1;
          lineEndGraphemeIndex = 0;
          lineW += w;
          if (fitAdvance !== 0 && !hangs) lineEndTrimmed = newFitW > fitLimit ? endTrim : 0;
          if (breakAfter && (i + 1 === segmentCount || (segmentFlags[i + 1]! & FLAG_UNBROKEN) === 0)) {
            pendingBreakSegmentIndex = i + 1;
            pendingBreakWidth = hangs ? hangStartWidth : kind === KIND_TAB ? lineW : lineW - w - lineEndTrimmed;
          }
          if (retreatsFromUnfitHyphen && breakAfter && pendingBreakWidth + discretionaryHyphenWidth <= fitLimit) {
            fitBreakSegmentIndex = pendingBreakSegmentIndex;
            fitBreakPaintWidth = pendingBreakWidth;
          }
          continue;
        }
      }

      const fitAdvances = breakableFitAdvances[i]!;
      const fitCount = fitAdvances.length;
      for (let g = fillStart; g < fitCount; g++) {
        const baseGw = fitAdvances[g]!;
        if (!hasContent) {
          hasContent = true;
          lineEndSegmentIndex = i;
          lineEndGraphemeIndex = g + 1;
          const startExtras = prepared._breakableLineStartExtras?.[i] ?? null;
          lineW = startExtras === null ? baseGw : baseGw + startExtras[g]!;
        } else {
          const candidateWidth = lineW + baseGw;
          if (candidateWidth > fitLimit) break decided;
          lineW = candidateWidth;
          lineEndSegmentIndex = i;
          lineEndGraphemeIndex = g + 1;
        }
      }
      if (hasContent && lineEndSegmentIndex === i && lineEndGraphemeIndex === fitCount) {
        lineEndSegmentIndex = i + 1;
        lineEndGraphemeIndex = 0;
      }
    }
    endSegmentIndex = consumedEndSegmentIndex;
    endGraphemeIndex = 0;
    if (pendingBreakSegmentIndex === consumedEndSegmentIndex && lineEndGraphemeIndex === 0) {
      endWidth = pendingBreakWidth;
      returnsFromHyphen = true;
    } else {
      endWidth = lineW - lineEndTrimmed;
    }
  }

  if (!hasContent) return null;

  if (
    returnsFromHyphen
    && fitBreakSegmentIndex >= 0
    && pendingBreakSegmentIndex === lineEndSegmentIndex
    && lineEndGraphemeIndex === 0
    && returnsFromUnfitHyphen(prepared, lineStartSegmentIndex, lineEndSegmentIndex, pendingBreakWidth, fitLimit)
  ) {
    endSegmentIndex = fitBreakSegmentIndex;
    endGraphemeIndex = 0;
    endWidth = fitBreakPaintWidth;
  } else if (endSegmentIndex < 0) {
    endSegmentIndex = lineEndSegmentIndex;
    endGraphemeIndex = lineEndGraphemeIndex;
    endWidth = pendingBreakSegmentIndex === lineEndSegmentIndex && lineEndGraphemeIndex === 0
      ? pendingBreakWidth
      : lineW - lineEndTrimmed;
  }

  cursor.segmentIndex = endSegmentIndex;
  cursor.graphemeIndex = endGraphemeIndex;

  const hangsWhereUnfit = endGraphemeIndex === 0
    && hangEndSegmentIndex >= 0
    && (endSegmentIndex === hangEndSegmentIndex || endSegmentIndex === hangEndSegmentIndex + 1)
    && (hangEndSegmentIndex === segmentCount || (segmentFlags[hangEndSegmentIndex]! & KIND_BITS) === KIND_HARD_BREAK);
  const paintWidth = hangsWhereUnfit ? lineW - lineEndTrimmed : endWidth;
  return hangsWhereUnfit ? Math.max(hangStartWidth, Math.min(paintWidth, availableWidth)) : paintWidth;
}

// --- Line text materialization ---

const graphemeEndCaches = new WeakMap<PreparedTextWithSegments, Map<number, Int32Array>>();

function getGraphemeStart(prepared: PreparedTextWithSegments, segmentIndex: number, graphemeIndex: number): number {
  if (graphemeIndex === 0) return 0;
  let cache = graphemeEndCaches.get(prepared);
  if (cache === undefined) {
    cache = new Map();
    graphemeEndCaches.set(prepared, cache);
  }
  let ends = cache.get(segmentIndex);
  if (ends === undefined) {
    const seg = prepared.segments[segmentIndex]!;
    ends = new Int32Array(seg.length);
    findGraphemeEnds(seg, 0, seg.length, ends);
    cache.set(segmentIndex, ends);
  }
  return ends[graphemeIndex - 1]!;
}

function buildLineTextFromRange(
  prepared: PreparedTextWithSegments,
  startSegmentIndex: number,
  startGraphemeIndex: number,
  endSegmentIndex: number,
  endGraphemeIndex: number,
): string {
  const segmentFlags = prepared._segmentFlags;
  const segmentCount = prepared.segments.length;
  const segmentEnd = endSegmentIndex < segmentCount ? endSegmentIndex : segmentCount;
  let text = '';
  for (let i = startSegmentIndex; i < segmentEnd; i++) {
    const kind = segmentFlags[i]! & KIND_BITS;
    if (
      kind === KIND_SOFT_HYPHEN
      || kind === KIND_HARD_BREAK
      || ((kind === KIND_ZERO_WIDTH_GLUE || kind === KIND_ZERO_WIDTH_BREAK) && prepared.segments[i]!.charCodeAt(0) === 0x00AD)
    ) {
      continue;
    }
    if (i === startSegmentIndex && startGraphemeIndex > 0) {
      text += prepared.segments[i]!.slice(getGraphemeStart(prepared, i, startGraphemeIndex));
    } else {
      text += prepared.segments[i]!;
    }
  }
  if (endGraphemeIndex > 0 && endSegmentIndex < segmentCount) {
    const from = startSegmentIndex === endSegmentIndex ? startGraphemeIndex : 0;
    text += prepared.segments[endSegmentIndex]!.slice(
      getGraphemeStart(prepared, endSegmentIndex, from),
      getGraphemeStart(prepared, endSegmentIndex, endGraphemeIndex),
    );
  }
  return isDiscretionaryLineEnd(segmentFlags, segmentCount, endSegmentIndex, endGraphemeIndex) ? text + '-' : text;
}

export function layoutNextLine(
  prepared: PreparedTextWithSegments,
  maxWidth: number,
  start: LayoutCursor = TEXT_START_CURSOR,
): LayoutLine | null {
  const end: LayoutCursor = { segmentIndex: start.segmentIndex, graphemeIndex: start.graphemeIndex };
  if (!normalizePreparedLineStart(prepared, end)) return null;
  const lineStart: LayoutCursor = { segmentIndex: end.segmentIndex, graphemeIndex: end.graphemeIndex };
  const rawWidth = prepared._simpleLineWalkFastPath
    ? stepPreparedSimpleLineGeometry(prepared, end, maxWidth)
    : stepPreparedComplexLineGeometry(prepared, end, maxWidth);
  if (rawWidth === null) return null;
  const text = buildLineTextFromRange(prepared, lineStart.segmentIndex, lineStart.graphemeIndex, end.segmentIndex, end.graphemeIndex);
  return { text, width: Math.max(0, rawWidth), start: lineStart, end };
}
