// Fast-path helpers for `sourceMapping.ts` (#2228): avoid multiple block
// slices, regex skip scanners, and duplicate source-map arrays on plain
// single-span paragraphs.
import type { InlineSpan } from '../types.js';

/** Bit flags returned by {@link scanSkipDelimiters} for `[from, end)`. */
export const HAS_COLON = 1;
export const HAS_BACKTICK = 2;
export const HAS_BRACE = 4;
export const HAS_LINK_CLOSE = 8;

/** Single-pass check for characters that can open a skip range in
 *  `computeSourceMap`: `:`, `` ` ``, `{`, or `](`. */
export function scanSkipDelimiters(markdown: string, from: number, end: number): number {
  let flags = 0;
  for (let i = from; i < end; i++) {
    const c = markdown.charCodeAt(i);
    if (c === 0x3a) flags |= HAS_COLON;
    else if (c === 0x60) flags |= HAS_BACKTICK;
    else if (c === 0x7b) flags |= HAS_BRACE;
    else if (c === 0x5d && i + 1 < end && markdown.charCodeAt(i + 1) === 0x28) flags |= HAS_LINK_CLOSE;
  }
  return flags;
}

/**
 * Fast path for `buildBlockMapping` when the block is a single plain span
 * whose text matches `markdown[blockSrcStart..blockSrcEnd)` character for
 * character with no collapsible whitespace changes, escapes, markup skips,
 * links, tabs or placeholders. Returns `null` to fall back to the general
 * alignment path whenever any non-trivial construct may be present.
 */
export function tryPlainBlockMapping(
  markdown: string,
  blockSrcStart: number,
  blockSrcEnd: number,
  rawSpans: InlineSpan[],
  keep: boolean,
  quoted: boolean,
  extraSkips: ReadonlyArray<readonly [number, number]> | undefined,
  firstPlaceholder: number,
  placeholders: ReadonlySet<number>,
): { text: string; spans: InlineSpan[]; sourceMap: number[] } | null {
  if (rawSpans.length !== 1 || quoted || (extraSkips !== undefined && extraSkips.length > 0)) return null;
  const span = rawSpans[0]!;
  if (span.tab || span.links) return null;
  const rawText = span.text;
  const len = rawText.length;
  if (len === 0 || len !== blockSrcEnd - blockSrcStart) return null;
  let prevSpace = false;
  for (let i = 0; i < len; i++) {
    const c = rawText.charCodeAt(i);
    if (c !== markdown.charCodeAt(blockSrcStart + i)) return null;
    if (c <= 0x20) {
      if (c === 0x20) {
        if (i === 0 || (!keep && (i === len - 1 || prevSpace))) return null;
        prevSpace = true;
      } else if (c >= 0x09 && c <= 0x0d && c !== 0x0b) {
        return null;
      } else {
        prevSpace = false;
      }
    } else {
      prevSpace = false;
      if (c === 0x5c || c === 0x7b) return null;
      if (c === 0x3a && i + 1 < len) {
        const nx = rawText.charCodeAt(i + 1);
        if ((nx >= 0x41 && nx <= 0x5a) || (nx >= 0x61 && nx <= 0x7a)) return null;
      } else if (c === 0x5d && i + 1 < len && rawText.charCodeAt(i + 1) === 0x28) {
        return null;
      } else if (c >= firstPlaceholder && placeholders.has(c)) {
        return null;
      }
    }
  }
  const sourceMap = new Array<number>(len);
  for (let i = 0; i < len; i++) sourceMap[i] = blockSrcStart + i;
  return { text: rawText, spans: [{ ...span }], sourceMap };
}
