/**
 * Graphemes: what canvas `letterSpacing` and CSS `letter-spacing` space
 * apart. Tracking is counted per grapheme, not per UTF-16 unit, so a
 * supplementary-plane ideograph (𠺕), an emoji or a letter with a combining
 * accent takes one share of it, as the renderers paint it.
 */

import { clingsToAfter } from './wordLists/scripts.js';

const segmenter = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/** Text whose graphemes are not one UTF-16 unit each: combining marks,
 *  joiners and variation selectors, surrogate pairs, CR LF and conjoining
 *  Hangul jamo. Anything else counts its length. */
const COMPLEX_RE = /[\p{M}\u200D\uFE00-\uFE0F\u1100-\u11FF\u{10000}-\u{10FFFF}\uD800-\uDFFF]|\r\n/u;

/** True when `text` cannot match {@link COMPLEX_RE}: BMP code units with no
 *  combining marks, joiners, variation selectors, Hangul jamo, surrogates,
 *  or CR LF (#2160, #2176). */
export function isSimpleGraphemes(text: string): boolean {
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (c < 0x0300) {
      if (c === 0x0d && text.charCodeAt(i + 1) === 0x0a) return false;
      continue;
    }
    if (c >= 0x4e00 && c <= 0x9fff) continue;
    if (c >= 0x3000 && c <= 0x4dbf && (c < 0x302a || c > 0x302f) && c !== 0x3099 && c !== 0x309a) continue;
    if (c >= 0xff00 && c <= 0xffef) continue;
    if (c >= 0x2000 && c <= 0x206f && c !== 0x200d) continue;
    return !COMPLEX_RE.test(text);
  }
  return true;
}

/** How many graphemes `text` holds. */
export function graphemeCount(text: string): number {
  if (isSimpleGraphemes(text)) return text.length;
  let n = 0;
  const it = segmenter.segment(text)[Symbol.iterator]();
  while (!it.next().done) n++;
  return n;
}

/** The graphemes of `text`, in order. */
export function graphemesOf(text: string): string[] {
  if (isSimpleGraphemes(text)) return Array.from(text);
  return Array.from(segmenter.segment(text), (g) => g.segment);
}

/** The last grapheme of `text` ('' when empty). */
export function lastGrapheme(text: string): string {
  if (text.length === 0) return '';
  const tail = text.length > 24 ? text.slice(-24) : text;
  if (isSimpleGraphemes(tail)) return text[text.length - 1]!;
  const all = graphemesOf(tail);
  return all[all.length - 1] ?? '';
}

/** The viramas of the Indic scripts (Devanagari to Malayalam, and
 *  Sinhala's al-lakuna), the Khmer coeng and the Myanmar virama (#2015):
 *  a consonant after one joins it into a conjunct or stacks under it. */
const VIRAMA_RE = /[्্੍્୍்్್്්្္]/;
/** A mark, or a joiner or non-joiner: never the first character of a piece. */
const CLINGS_RE = /[\p{M}‌‍]/u;

/**
 * Whether a word may be cut between `text[at - 1]` and `text[at]` without
 * parting a grapheme cluster (#2014): not inside a surrogate pair, not
 * before a mark or a joiner (an Indic vowel sign, a combining accent), not
 * after a zero-width joiner, and not after a virama, so a conjunct (क्ष,
 * ष्ट्र) stays whole even where the runtime's segmenter predates the
 * conjunct rule of Unicode 15.1 (GB9c). Then only at a boundary the
 * segmenter itself finds (an emoji sequence, CR LF).
 */
export function cutsBetweenGraphemes(text: string, at: number): boolean {
  if (at <= 0 || at >= text.length) return true;
  const before = text.charCodeAt(at - 1);
  if (before >= 0xd800 && before <= 0xdbff) return false;
  const next = text[at]!;
  const prev = text[at - 1]!;
  if (CLINGS_RE.test(next) || prev === '‍' || VIRAMA_RE.test(prev)) return false;
  // Nor after a Thai or Lao vowel written before its consonant (เ ແ).
  if (clingsToAfter(before)) return false;
  const around = text.slice(Math.max(0, at - 12), Math.min(text.length, at + 12));
  if (!COMPLEX_RE.test(around)) return true;
  const offset = at - Math.max(0, at - 12);
  for (const g of segmenter.segment(around)) {
    if (g.index === offset) return true;
    if (g.index > offset) return false;
  }
  return false;
}
