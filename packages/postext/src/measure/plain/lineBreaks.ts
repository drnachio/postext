// Whitespace normalization, Blink-compatible line-break analysis (fast Latin-1
// pair table + UAX #14 fallback), segment splitting, and grapheme boundaries.
import {
  FLAG_RETURNABLE,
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
  type WhiteSpaceMode,
} from './types.js';
import { markUax14Breaks } from './uax14.js';

export interface TextAnalysis {
  normalized: string;
  texts: string[];
  starts: number[];
  flags: number[];
  hasUnbroken: boolean;
}

const BREAK = 1;

// --- Whitespace normalization ---

const COLLAPSIBLE_RUN_RE = /[ \t\n\r\f]{2,}|[\t\n\r\f]/g;
const NEEDS_NORMALIZATION_RE = /[\t\n\r\f]| {2,}|^ | $/;
const COMBINING_MARK_RE = /\p{M}/u;

function isBlinkSegmentBreakRunSpace(code: number): boolean {
  return code === 0x20 || code === 0x09 || code === 0x0A || code === 0x0D;
}

/** Blink CSS segment break transformation in normal white-space: deletes a
 *  collapsible run containing LF when a ZWSP immediately precedes or follows it. */
function removeSkippableSegmentBreaks(text: string): string {
  if (!text.includes('\n') || !text.includes('\u200B')) return text;
  let result = '';
  let copied = 0;
  for (let newline = text.indexOf('\n'); newline !== -1;) {
    let start = newline;
    for (let i = newline - 1; i >= 0 && isBlinkSegmentBreakRunSpace(text.charCodeAt(i)); i--) start = i;
    let end = newline + 1;
    let i = end;
    for (; i < text.length && isBlinkSegmentBreakRunSpace(text.charCodeAt(i)); i++) end = i + 1;
    newline = text.indexOf('\n', i);
    if (text.charCodeAt(start - 1) !== 0x200B && text.charCodeAt(end) !== 0x200B) continue;
    result += text.slice(copied, start);
    copied = end;
  }
  return copied === 0 ? text : result + text.slice(copied);
}

function collapseWhitespaceNormal(text: string): string {
  if (!NEEDS_NORMALIZATION_RE.test(text)) return text;
  let normalized = text.replace(COLLAPSIBLE_RUN_RE, ' ');
  if (normalized.charCodeAt(0) === 0x20) normalized = normalized.slice(1);
  if (normalized.length > 0 && normalized.charCodeAt(normalized.length - 1) === 0x20) {
    normalized = normalized.slice(0, -1);
  }
  return normalized;
}

function normalizeWhitespacePreWrap(text: string): string {
  if (!/[\r\f]/.test(text)) return text;
  return text.replace(/\r\n/g, '\n').replace(/[\r\f]/g, '\n');
}

// --- Blink fast Latin-1 break pair table (0x21..0xFF x 0x21..0xFF) ---

type CodeRange = number | readonly [number, number];

// Exact 14 distinct row bitmasks of Chromium's kFastLineBreakTable
// (third_party/blink/renderer/platform/text/character_property_data_generator.cc).
// Characters not listed in rows below (182 of 223) default to breaking only
// before U+00B4 (BB).
const FAST_TABLE_SPECS: readonly (readonly [readonly CodeRange[], readonly CodeRange[]])[] = [
  [[[0x27, 0x28], 0x5b, 0x7b, [0xa0, 0xa1], 0xab, 0xb4, 0xbb, 0xbf], []],
  [[0x21, 0x7d], [0x28, 0x3c, 0x5b, 0x7b, [0xa1, 0xaa], 0xac, [0xae, 0xba], [0xbc, 0xff]]],
  [[0x22], [0x28, 0x3c, 0x5b, 0x7b]],
  [[0x23, 0x26, 0x2a, [0x3d, 0x3e], 0x7e], [0x28, 0x3c, 0x5b, 0x7b, 0xb4]],
  [[0x24], [[0xa1, 0xa5], [0xb0, 0xb1], 0xb4, 0xbf]],
  [[0x25, 0x29, [0x2b, 0x2c], 0x2e, [0x3a, 0x3b], [0x5c, 0x5d]], [0x28, 0x3c, 0x5b, 0x7b, [0xa1, 0xa5], [0xb0, 0xb1], 0xb4, 0xbf]],
  [[0x2d], [[0x22, 0x23], [0x25, 0x28], [0x2a, 0x2b], 0x2d, [0x3c, 0x3e], [0x40, 0x5c], [0x5e, 0x7c], [0x7e, 0x7f], [0xa0, 0xa5], [0xb0, 0xb1], 0xb4, 0xbf]],
  [[0x2f], [[0xa1, 0xaa], 0xac, [0xae, 0xba], [0xbc, 0xff]]],
  [[0x3f], [[0x23, 0x26], 0x28, [0x2a, 0x2b], 0x2d, [0x30, 0x39], [0x3c, 0x3e], [0x40, 0x5c], [0x5e, 0x7c], [0x7e, 0x7f], [0xa1, 0xaa], 0xac, [0xae, 0xba], [0xbc, 0xff]]],
  [[0x7c], [0x28, 0x3c, 0x5b, 0x7b, [0xa0, 0xaa], 0xac, [0xae, 0xba], [0xbc, 0xff]]],
  [[0x85], [[0x21, 0xff]]],
  [[[0xa2, 0xa5], [0xb0, 0xb1]], [[0x24, 0x25], 0x28, 0x2b, [0x5b, 0x5c], 0x7b, [0xa1, 0xa5], [0xb0, 0xb1], 0xb4, 0xbf]],
  [[0xad], [[0x23, 0x26], 0x28, [0x2a, 0x2b], [0x30, 0x39], [0x3c, 0x3e], [0x40, 0x5c], [0x5e, 0x7b], 0x7e, [0xa0, 0xaa], 0xac, [0xae, 0xba], [0xbc, 0xff]]],
];

let fastBreakTable: Uint8Array | null = null;

function expandRanges(ranges: readonly CodeRange[], cb: (code: number) => void): void {
  for (let i = 0; i < ranges.length; i++) {
    const r = ranges[i]!;
    if (typeof r === 'number') cb(r);
    else for (let c = r[0]; c <= r[1]; c++) cb(c);
  }
}

function getFastBreakTable(): Uint8Array {
  if (fastBreakTable !== null) return fastBreakTable;
  const table = new Uint8Array(223 * 28);
  const b4x = 0xb4 - 0x21;
  const b4Byte = b4x >> 3;
  const b4Bit = 1 << (b4x & 7);
  for (let r = 0; r < 223; r++) table[r * 28 + b4Byte] = b4Bit;
  for (let s = 0; s < FAST_TABLE_SPECS.length; s++) {
    const [rows, cols] = FAST_TABLE_SPECS[s]!;
    const mask = new Uint8Array(28);
    expandRanges(cols, (col) => {
      const x = col - 0x21;
      mask[x >> 3] = mask[x >> 3]! | (1 << (x & 7));
    });
    expandRanges(rows, (row) => {
      table.set(mask, (row - 0x21) * 28);
    });
  }
  return (fastBreakTable = table);
}

const NO_BREAK = 0;
const CAN_BREAK = 1;
const UNKNOWN = 2;

function shouldBreakFast(pairs: Uint8Array, lastLast: number, last: number, ch: number): number {
  if (last < 0x21 || ch < 0x21) return NO_BREAK;
  if (last === 0x2D) {
    if (ch <= 0x7F) {
      if (ch >= 0x30 && ch <= 0x39) {
        const lower = lastLast | 0x20;
        return (lastLast >= 0x30 && lastLast <= 0x39) || (lower >= 0x61 && lower <= 0x7A) ? CAN_BREAK : NO_BREAK;
      }
    } else {
      return UNKNOWN;
    }
  }
  if (last <= 0xFF && ch <= 0xFF) {
    const x = ch - 0x21;
    return (pairs[(last - 0x21) * 28 + (x >> 3)]! & (1 << (x & 7))) !== 0 ? CAN_BREAK : NO_BREAK;
  }
  return UNKNOWN;
}

function isBlinkBreakableSpace(c: number): boolean {
  return c === 0x20 || c === 0x09 || c === 0x0A;
}

function getBlinkLineBreaks(text: string): Uint8Array {
  const length = text.length;
  const breaks = new Uint8Array(length + 1);
  if (length < 2) return breaks;
  const pairs = getFastBreakTable();
  let uax14: Uint8Array | null = null;
  let lastLast = 0;
  let last = text.charCodeAt(0);
  for (let i = 1; i < length; lastLast = last, last = text.charCodeAt(i), i++) {
    const ch = text.charCodeAt(i);
    if (isBlinkBreakableSpace(ch)) continue;
    if (isBlinkBreakableSpace(last)) {
      breaks[i] = BREAK;
      continue;
    }
    const fast = shouldBreakFast(pairs, lastLast, last, ch);
    if (fast === CAN_BREAK) {
      breaks[i] = BREAK;
      continue;
    }
    if (fast === NO_BREAK) continue;
    if (uax14 === null) {
      uax14 = new Uint8Array(length + 1);
      markUax14Breaks(text, uax14, BREAK);
    }
    if (uax14[i] === BREAK) breaks[i] = BREAK;
  }
  return breaks;
}

// --- Segment splitting ---

function classifySegmentBreakCode(code: number, whiteSpace: WhiteSpaceMode): number {
  if (whiteSpace === 'pre-wrap') {
    if (code === 0x20) return KIND_PRESERVED_SPACE;
    if (code === 0x09) return KIND_TAB;
    if (code === 0x0A) return KIND_HARD_BREAK;
  }
  if (code === 0x20) return KIND_SPACE;
  if (code === 0x200B) return KIND_ZERO_WIDTH_BREAK;
  if (code === 0x00AD) return KIND_SOFT_HYPHEN;
  return KIND_TEXT;
}

function gathersKind(kind: number): boolean {
  return kind === KIND_TEXT || kind === KIND_SPACE || kind === KIND_PRESERVED_SPACE || kind === KIND_SOFT_HYPHEN;
}

function isControlSegmentCode(code: number): boolean {
  return code < 0x20 || (code >= 0x7F && code <= 0x9F) || code === 0x2028 || code === 0x2029;
}

function segmentAtLineBreaks(normalized: string, breaks: Uint8Array, whiteSpace: WhiteSpaceMode): TextAnalysis {
  const starts: number[] = [];
  const flags: number[] = [];
  let lastAlone = false;
  let markRun = false;
  let lastKind = -1;

  for (let i = 0; i < normalized.length; i++) {
    const code = normalized.charCodeAt(i);
    const kind = classifySegmentBreakCode(code, whiteSpace);
    const alone = kind === KIND_TEXT && isControlSegmentCode(code);
    const unbroken = (breaks[i]! & BREAK) === 0;
    if (
      unbroken
      && !alone
      && !lastAlone
      && !(markRun && !COMBINING_MARK_RE.test(normalized[i]!))
      && kind === lastKind
      && gathersKind(kind)
    ) {
      continue;
    }
    markRun = unbroken
      && kind === KIND_TEXT
      && COMBINING_MARK_RE.test(normalized[i]!)
      && (lastAlone || lastKind === KIND_ZERO_WIDTH_BREAK || lastKind === KIND_SOFT_HYPHEN);
    starts.push(i);
    flags.push(kind);
    lastKind = kind;
    lastAlone = alone;
  }

  let hasUnbroken = false;
  const count = flags.length;
  for (let j = count - 2; j >= 0; j--) {
    const kind = flags[j]! & KIND_BITS;
    const next = flags[j + 1]! & KIND_BITS;
    if ((breaks[starts[j + 1]!]! & BREAK) !== 0 || kind === KIND_HARD_BREAK) continue;
    if (next === KIND_TEXT || next === KIND_ZERO_WIDTH_GLUE) {
      if (kind === KIND_ZERO_WIDTH_BREAK || kind === KIND_SOFT_HYPHEN) {
        flags[j] = (flags[j]! & ~KIND_BITS) | KIND_ZERO_WIDTH_GLUE;
      }
    } else {
      continue;
    }
    flags[j + 1] = flags[j + 1]! | FLAG_UNBROKEN;
    hasUnbroken = true;
  }
  if (hasUnbroken) {
    for (let j = 0; j < count; j++) {
      if ((flags[j]! & FLAG_UNBROKEN) === 0) flags[j] = flags[j]! | FLAG_RETURNABLE;
    }
  }

  const texts: string[] = [];
  for (let j = 0; j < count; j++) {
    texts.push(normalized.slice(starts[j]!, j + 1 < count ? starts[j + 1]! : normalized.length));
  }
  return { normalized, texts, starts, flags, hasUnbroken };
}

export function analyzeText(text: string, whiteSpace: WhiteSpaceMode = 'normal'): TextAnalysis {
  const preserve = whiteSpace === 'pre-wrap';
  const source = preserve ? text : removeSkippableSegmentBreaks(text);
  const normalized = preserve ? normalizeWhitespacePreWrap(text) : collapseWhitespaceNormal(source);
  const breaks = getBlinkLineBreaks(normalized);
  return segmentAtLineBreaks(normalized, breaks, whiteSpace);
}

// --- Grapheme cluster boundaries ---

let graphemeSegmenter: Intl.Segmenter | null = null;

/** Writes the UTF-16 end offsets of each grapheme cluster in `text[start..end)`
 *  into `ends` (if non-null) and returns the cluster count. Fast ASCII path
 *  avoids Intl.Segmenter for plain Latin strings. */
export function findGraphemeEnds(text: string, start: number, end: number, ends: Int32Array | null): number {
  let isSimpleAscii = true;
  for (let i = start; i < end; i++) {
    const c = text.charCodeAt(i);
    if (c >= 0x80 || c === 0x0D) {
      isSimpleAscii = false;
      break;
    }
  }
  if (isSimpleAscii) {
    const count = end - start;
    if (ends !== null) {
      for (let i = 0; i < count; i++) ends[i] = start + i + 1;
    }
    return count;
  }
  const seg = (graphemeSegmenter ??= new Intl.Segmenter(undefined, { granularity: 'grapheme' }));
  const slice = start === 0 && end === text.length ? text : text.slice(start, end);
  let count = 0;
  for (const g of seg.segment(slice)) {
    if (ends !== null) ends[count] = start + g.index + g.segment.length;
    count++;
  }
  return count;
}
