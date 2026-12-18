import type { InlineSpan, MathMeta, ParseIssue } from './types.js';
import { injectPlaceholderSpans } from './injectSpans.js';
import { unreadEscapes } from './inlineFormatting/markup.js';
import { destinationEnd, linkDestinationRanges } from './inlineFormatting/links.js';

/** Object Replacement Character — atomic plain-text placeholder for a math
 *  span. One code unit per formula so `sourceMap` stays 1-to-1. */
export const MATH_PLACEHOLDER = '\uFFFC';

/** `[start, end)` of each stretch of `text` whose `$` signs are text, in
 *  order (#2430): a whole image `![alt](dest)`, read as
 *  `replaceLinkSyntax` reads it (its alt text describes a picture, and
 *  "$85/hr" there is a price), and each link destination. */
export function mathFreeRanges(text: string): Array<readonly [number, number]> {
  if (!text.includes('](')) return [];
  const images: Array<readonly [number, number]> = [];
  for (let at = text.indexOf('!['); at >= 0; ) {
    const close = text.indexOf('](', at + 2);
    if (close < 0) break;
    const nl = text.indexOf('\n', at + 2);
    if (nl >= 0 && nl < close) {
      at = text.indexOf('![', nl + 1);
      continue;
    }
    let end = destinationEnd(text, close + 2);
    if (end <= close + 3) {
      const paren = text.indexOf(')', close + 2);
      const lineEnd = text.indexOf('\n', close + 2);
      if (paren < 0 || (lineEnd >= 0 && lineEnd < paren)) {
        at = lineEnd < 0 ? -1 : text.indexOf('![', lineEnd + 1);
        continue;
      }
      end = paren + 1;
    }
    images.push([at, end]);
    at = text.indexOf('![', end);
  }
  const out = [...images];
  for (const range of linkDestinationRanges(text)) {
    if (!images.some(([a, b]) => range[0] >= a && range[0] < b)) out.push(range);
  }
  return out.sort((a, b) => a[0] - b[0]);
}

/** Extract inline `$...$` math spans from a line's text.
 *  - Returns a cleaned text where each match is replaced by `MATH_PLACEHOLDER`.
 *  - Returns the list of math metadata aligned with the order of placeholders.
 *  - Detects unclosed `$` (odd number of unescaped `$` in the text).
 *
 *  `absOffsets[i]` is the absolute source offset of `text[i]` in the original
 *  markdown; used to emit accurate `sourceStart`/`sourceEnd` on each math
 *  span. When the caller cannot provide an exact map (e.g. text has been
 *  reassembled from multiple source lines) it can pass `null` and math
 *  offsets will default to the block's source range.
 */
export function extractInlineMath(
  text: string,
  absOffsets: number[] | null,
  fallbackStart: number,
  fallbackEnd: number,
  /** Pandoc's rule (`tex_math_dollars`), for snippets (#541): an opening
   *  `$` has no space after it, a closing one no space before it and no
   *  digit after it, so the prices of "$5 to $10" stay text. A `$` that
   *  opens nothing is text, and raises no `unclosedMath`. */
  strict = false,
): { cleaned: string; maths: MathMeta[]; issues: ParseIssue[] } {
  // Fast path: no `$` anywhere means no math and no escapes to unescape.
  if (text.indexOf('$') < 0) {
    return { cleaned: text, maths: [], issues: [] };
  }
  const maths: MathMeta[] = [];
  const issues: ParseIssue[] = [];
  // Images and link destinations are passed over whole (#2430): a `$` in
  // them opens nothing, and a formula outside closes before them.
  const free = mathFreeRanges(text);
  let nextFree = 0;
  let freeAt = free.length > 0 ? free[0]![0] : Infinity;
  // Cleaned output is assembled from slices of `text` (plus placeholders and
  // unescaped `$`) instead of per-character concatenation. `segStart` marks
  // the beginning of the literal run not yet flushed into `parts`.
  const parts: string[] = [];
  let segStart = 0;
  let i = 0;
  const absAt = (idx: number): number => {
    if (absOffsets && idx < absOffsets.length) return absOffsets[idx]!;
    if (absOffsets && absOffsets.length > 0) return absOffsets[absOffsets.length - 1]! + (idx - (absOffsets.length - 1));
    return fallbackStart + idx;
  };
  while (i < text.length) {
    if (i >= freeAt) {
      i = Math.max(i, free[nextFree]![1]);
      nextFree++;
      freeAt = nextFree < free.length ? free[nextFree]![0] : Infinity;
      continue;
    }
    const ch = text[i]!;
    if (ch === '\\' && text[i + 1] === '$' && strict) {
      // A snippet's escapes were read before (`protectDollarEscapes`): one
      // left is in a link destination, which reads its own.
      i += 2;
      continue;
    }
    if (ch === '\\' && text[i + 1] === '$') {
      // Escaped dollar sign — keep as literal `$` in output.
      parts.push(text.slice(segStart, i), '$');
      i += 2;
      segStart = i;
      continue;
    }
    if (ch !== '$') {
      i++;
      continue;
    }
    // Found a '$'. Skip display-math `$$` sequences — those are handled at
    // block level, so inside a paragraph we treat `$$` as literal (it stays
    // part of the running literal segment).
    if (text[i + 1] === '$') {
      i += 2;
      continue;
    }
    if (strict && (i + 1 >= text.length || /\s/.test(text[i + 1]!))) {
      i++;
      continue;
    }
    // Scan for the matching closing `$`, honouring `\$` escapes.
    let j = i + 1;
    let foundClose = -1;
    while (j < text.length) {
      if (text[j] === '\\' && text[j + 1] === '$') {
        j += 2;
        continue;
      }
      if (text[j] === '$' && strict && (/\s/.test(text[j - 1]!) || /\d/.test(text[j + 1] ?? ''))) {
        j++;
        continue;
      }
      if (text[j] === '$') {
        foundClose = j;
        break;
      }
      // Bail on newline — inline math must be on a single line — and
      // before an image or a link destination.
      if (text[j] === '\n' || j >= freeAt) break;
      j++;
    }
    if (foundClose < 0 && strict) {
      i++;
      continue;
    }
    if (foundClose < 0) {
      issues.push({
        kind: 'unclosedMath',
        delimiter: '$',
        sourceStart: absAt(i),
        sourceEnd: fallbackEnd,
        tex: unreadEscapes(text.slice(i + 1)),
      });
      // Keep the rest verbatim (covered by the final segment flush).
      break;
    }
    const tex = unreadEscapes(text.slice(i + 1, foundClose)).replace(/\\\$/g, '$');
    maths.push({ tex, sourceStart: absAt(i), sourceEnd: absAt(foundClose) + 1 });
    parts.push(text.slice(segStart, i), MATH_PLACEHOLDER);
    i = foundClose + 1;
    segStart = i;
  }
  if (segStart < text.length) parts.push(text.slice(segStart));
  return { cleaned: parts.join(''), maths, issues };
}

/** Walk an InlineSpan list and attach MathMeta to each `\uFFFC` occurrence
 *  in order. Splits plain-text spans around the placeholder so the math
 *  span is its own entry (carrying the ambient bold/italic). */
export function injectMathSpans(spans: InlineSpan[], maths: MathMeta[]): InlineSpan[] {
  return injectPlaceholderSpans(spans, maths, MATH_PLACEHOLDER, (meta, bold, italic) => ({
    text: MATH_PLACEHOLDER,
    bold,
    italic,
    math: meta,
  }));
}

/** Align each math placeholder's `sourceMap[i]` entry with its formula.
 *  Where the map already points at the formula's opening `$`, the map is
 *  right and the span's `sourceStart`/`sourceEnd` take it: those were read
 *  from the line after its references, chips and citations had shrunk to
 *  one character, and drift after each one (#1215). Otherwise the entry
 *  takes the span's `sourceStart`. */
export function fixMathSourceMap(markdown: string, text: string, spans: InlineSpan[], sourceMap: number[]): void {
  if (sourceMap.length === 0) return;
  // Walk spans in order, tracking plain-text position. Each math span
  // contributes exactly one placeholder char.
  let p = 0;
  for (const span of spans) {
    if (span.math && p < sourceMap.length) {
      const at = sourceMap[p]!;
      if (markdown[at] === '$') {
        if (at !== span.math.sourceStart) span.math = { ...span.math, sourceStart: at, sourceEnd: at + span.math.sourceEnd - span.math.sourceStart };
      } else {
        sourceMap[p] = span.math.sourceStart;
      }
    }
    p += span.text.length;
    if (p > text.length) break;
  }
}
