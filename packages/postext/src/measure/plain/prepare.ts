// Plain-text measurement and preparation: measures each segment via the
// engine's canvas caches (`measure/canvas.ts`), optionally skipping overflow
// grapheme fits and soft-hyphen joined narrowing for callers that break lines
// themselves (Knuth–Plass).
import {
  getMeasureLanguage,
  measureRunWidth,
  measureTextWidth,
  onTextWidthCacheClear,
  widthMapFor,
} from '../canvas.js';
import { hasCJK } from '../cjk/cjk.js';
import { analyzeText, findGraphemeEnds } from './lineBreaks.js';
import {
  FLAG_UNBROKEN,
  KIND_BITS,
  KIND_HARD_BREAK,
  KIND_PRESERVED_SPACE,
  KIND_SOFT_HYPHEN,
  KIND_SPACE,
  KIND_TAB,
  KIND_TEXT,
  KIND_ZERO_WIDTH_BREAK,
  KIND_ZERO_WIDTH_GLUE,
  SEGMENT_KINDS,
  type PrepareOptions,
  type PreparedTextWithSegments,
  type SegmentBreakKind,
} from './types.js';

export const LINE_FIT_EPSILON = 0.005;
const PREFIX_FIT_MIN_WIDTH = 80;
const MAX_PREFIX_FIT_GRAPHEMES = 96;
const WORD_SUM_ROUNDING = 2 ** -17;
const NUMERIC_RUN_RE = /^[\p{Nd}:\-/×,.+\u2013\u2014]+$/u;
const HOST_LANGUAGE = 'inherit';

type FitMode = 'sum-graphemes' | 'pair-context' | 'reshaped-lines';

interface SegmentFit {
  mode: FitMode;
  advances: number[] | null;
  lineStartExtras: number[] | null;
}

// Per-language, per-font grapheme-fit cache for overflow word breaking.
// Cleared automatically whenever text width caches are cleared or evicted.
const fitCacheByLanguage = new Map<string, Map<string, Map<string, SegmentFit>>>();

export function clearPlainCache(): void {
  fitCacheByLanguage.clear();
}

onTextWidthCacheClear(clearPlainCache);

function fitMapFor(font: string): Map<string, SegmentFit> {
  const langKey = getMeasureLanguage() ?? HOST_LANGUAGE;
  let byFont = fitCacheByLanguage.get(langKey);
  if (byFont === undefined) {
    byFont = new Map();
    fitCacheByLanguage.set(langKey, byFont);
  }
  let bySeg = byFont.get(font);
  if (bySeg === undefined) {
    bySeg = new Map();
    byFont.set(font, bySeg);
  }
  return bySeg;
}

function zeros(count: number): number[] {
  const out: number[] = [];
  for (let i = 0; i < count; i++) out.push(0);
  return out;
}

function addUpTo(advances: readonly number[], width: number): boolean {
  let sum = 0;
  for (let i = 0; i < advances.length; i++) sum += advances[i]!;
  return Math.abs(sum - width) <= width * WORD_SUM_ROUNDING;
}

function measureFitAdvances(
  seg: string,
  ends: Int32Array,
  count: number,
  from: 'sum-graphemes' | 'pair-context' | 'segment-prefixes',
  widthOf: (text: string) => number,
): number[] {
  const prefixes = from === 'segment-prefixes';
  const pairs = from === 'pair-context';
  const advances: number[] = [];
  let previousStart = 0;
  let previousWidth = 0;
  for (let i = 0, start = 0; i < count; start = ends[i++]!) {
    const end = ends[i]!;
    if (prefixes) {
      const width = widthOf(seg.slice(0, end));
      advances.push(width - previousWidth);
      previousWidth = width;
      continue;
    }
    const width = widthOf(seg.slice(start, end));
    advances.push(pairs && i > 0 ? widthOf(seg.slice(previousStart, end)) - previousWidth : width);
    previousStart = start;
    previousWidth = width;
  }
  return advances;
}

function getSegmentFit(
  seg: string,
  segWidth: number,
  mode: FitMode,
  widthOf: (text: string) => number,
  fitMap: Map<string, SegmentFit>,
): SegmentFit {
  const cached = fitMap.get(seg);
  if (cached !== undefined && cached.mode === mode) return cached;

  const ends = new Int32Array(seg.length);
  const count = findGraphemeEnds(seg, 0, seg.length, ends);
  if (count <= 1) {
    const fit: SegmentFit = { mode, advances: null, lineStartExtras: null };
    fitMap.set(seg, fit);
    return fit;
  }

  let advances: number[];
  let lineStartExtras: number[] | null = null;
  if (mode === 'reshaped-lines') {
    const alone = measureFitAdvances(seg, ends, count, 'sum-graphemes', widthOf);
    advances = alone;
    if (!addUpTo(alone, segWidth)) {
      advances = measureFitAdvances(seg, ends, count, 'pair-context', widthOf);
      const keepPairs = count > MAX_PREFIX_FIT_GRAPHEMES || addUpTo(advances, segWidth);
      if (!keepPairs) {
        advances = measureFitAdvances(seg, ends, count, 'segment-prefixes', widthOf);
      }
      lineStartExtras = [0];
      for (let i = 1; i < count; i++) lineStartExtras.push(alone[i]! - advances[i]!);
    }
  } else {
    advances = measureFitAdvances(seg, ends, count, mode, widthOf);
  }

  const fit: SegmentFit = { mode, advances, lineStartExtras };
  fitMap.set(seg, fit);
  return fit;
}

function getJoinedNarrowing(
  texts: readonly string[],
  flags: readonly number[],
  index: number,
  before: string | null,
  beforeWidth: number,
  widthOf: (text: string) => number,
): number {
  if (before === null) return 0;
  let next = index + 1;
  while (next < flags.length && (flags[next]! & KIND_BITS) === KIND_SOFT_HYPHEN) next++;
  if (next >= flags.length || (flags[next]! & KIND_BITS) !== KIND_TEXT) return 0;
  const after = texts[next]!;
  const apart = beforeWidth + widthOf(after);
  const together = widthOf(before + after);
  return apart - together > LINE_FIT_EPSILON ? apart - together : 0;
}

function addIdeographicSpaceHangs(
  normalized: string,
  starts: readonly number[],
  flags: readonly number[],
  discretionaryHyphenWidth: number,
  widthOf: (text: string) => number,
): number[] | null {
  let trims: number[] | null = null;
  const count = flags.length;
  for (let i = 0; i < count; i++) {
    const end = i + 1 < count ? starts[i + 1]! : normalized.length;
    if ((flags[i]! & KIND_BITS) !== KIND_TEXT || normalized.charCodeAt(end - 1) !== 0x3000) continue;
    if (i + 1 < count) {
      const next = flags[i + 1]! & KIND_BITS;
      if (next !== KIND_HARD_BREAK && next !== KIND_SPACE && !(next === KIND_TEXT && (flags[i + 1]! & FLAG_UNBROKEN) === 0)) {
        continue;
      }
    }
    let start = end - 1;
    while (start > starts[i]! && normalized.charCodeAt(start - 1) === 0x3000) start--;
    const run = normalized.slice(start, end);
    const afterSoftHyphen = i > 0 && start === starts[i]! && normalized.charCodeAt(start - 1) === 0xAD;
    const hang = widthOf(run) - (afterSoftHyphen ? discretionaryHyphenWidth : 0);
    if (hang <= 0) continue;
    trims ??= zeros(count);
    trims[i] = trims[i]! + hang;
  }
  return trims;
}

export function prepareWithSegments(
  text: string,
  font: string,
  options?: PrepareOptions,
): PreparedTextWithSegments {
  const whiteSpace = options?.whiteSpace ?? 'normal';
  const widthsOnly = options?.segmentWidthsOnly === true;
  const analysis = analyzeText(text, whiteSpace);
  const { normalized, texts, starts, flags } = analysis;
  const count = flags.length;

  const textHasCjk = hasCJK(normalized);
  const cachedMap = textHasCjk ? null : widthMapFor(font);
  const widthOf = (s: string): number => {
    if (cachedMap !== null) {
      const hit = cachedMap.get(s);
      if (hit !== undefined) return hit;
      return measureTextWidth(s, font);
    }
    return measureRunWidth(s, font);
  };

  const fitMap = widthsOnly ? null : fitMapFor(font);
  const widths: number[] = new Array(count);
  const segmentFlags = new Uint8Array(count);
  const kinds: SegmentBreakKind[] = new Array(count);
  const breakableFitAdvances: (number[] | null)[] = new Array(count);
  let breakableLineStartExtras: (number[] | null)[] | null = null;
  let discretionaryHyphenContexts: number[] | null = null;

  const hasSpace = normalized.includes(' ');
  const hasTab = whiteSpace === 'pre-wrap' && normalized.includes('\t');
  const spaceWidth = hasSpace || hasTab ? widthOf(' ') : 0;
  const tabStopAdvance = spaceWidth * 8;
  let minimumTabAdvance = 0;

  let simpleKinds = true;
  let previousJoinablePiece: string | null = null;
  let previousJoinableWidth = 0;

  for (let i = 0; i < count; i++) {
    const seg = texts[i]!;
    const flag = flags[i]!;
    const kind = flag & KIND_BITS;
    let width = 0;
    let fitAdvances: number[] | null = null;

    switch (kind) {
      case KIND_TEXT: {
        width = widthOf(seg);
        previousJoinablePiece = seg;
        previousJoinableWidth = width;
        if (!widthsOnly && seg.length > 1) {
          const mode: FitMode = NUMERIC_RUN_RE.test(seg)
            ? 'pair-context'
            : width < PREFIX_FIT_MIN_WIDTH
              ? 'sum-graphemes'
              : 'reshaped-lines';
          const fit = getSegmentFit(seg, width, mode, widthOf, fitMap!);
          fitAdvances = fit.advances;
          if (fit.lineStartExtras !== null) {
            (breakableLineStartExtras ??= new Array<number[] | null>(count).fill(null))[i] = fit.lineStartExtras;
          }
        }
        break;
      }
      case KIND_SPACE:
      case KIND_PRESERVED_SPACE:
      case KIND_ZERO_WIDTH_BREAK:
        width = seg === ' ' ? spaceWidth : widthOf(seg);
        break;
      case KIND_TAB:
        if (minimumTabAdvance === 0) minimumTabAdvance = spaceWidth / 2;
        break;
      case KIND_SOFT_HYPHEN:
      case KIND_ZERO_WIDTH_GLUE:
      case KIND_HARD_BREAK:
        break;
    }

    if (kind !== KIND_TEXT && kind !== KIND_SPACE && kind !== KIND_ZERO_WIDTH_BREAK) {
      simpleKinds = false;
    }
    if (kind !== KIND_TEXT && kind !== KIND_SOFT_HYPHEN) {
      previousJoinablePiece = null;
    }

    segmentFlags[i] = flag;
    kinds[i] = SEGMENT_KINDS[kind]!;
    widths[i] = width;
    breakableFitAdvances[i] = fitAdvances;

    if (kind !== KIND_TEXT && seg.charCodeAt(0) === 0xAD) {
      discretionaryHyphenContexts ??= zeros(i);
      discretionaryHyphenContexts[i] = widthsOnly
        ? 0
        : getJoinedNarrowing(texts, flags, i, previousJoinablePiece, previousJoinableWidth, widthOf);
    } else if (discretionaryHyphenContexts !== null) {
      discretionaryHyphenContexts[i] = 0;
    }
  }

  const discretionaryHyphenWidth = widthsOnly || discretionaryHyphenContexts === null ? 0 : widthOf('-');
  const lineEndTrims = !widthsOnly && normalized.includes('\u3000')
    ? addIdeographicSpaceHangs(normalized, starts, flags, discretionaryHyphenWidth, widthOf)
    : null;

  return {
    segments: texts,
    kinds,
    widths,
    _segmentFlags: segmentFlags,
    _simpleLineWalkFastPath: simpleKinds && !analysis.hasUnbroken,
    _breakableFitAdvances: breakableFitAdvances,
    _breakableLineStartExtras: breakableLineStartExtras,
    _discretionaryHyphenWidth: discretionaryHyphenWidth,
    _discretionaryHyphenContexts: discretionaryHyphenContexts,
    _lineEndTrims: lineEndTrims,
    _tabStopAdvance: tabStopAdvance,
    _minimumTabAdvance: minimumTabAdvance,
  };
}
