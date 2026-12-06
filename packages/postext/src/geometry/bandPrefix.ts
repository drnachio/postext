/**
 * How far along a line of a title each of its characters begins (#1819).
 *
 * The caret of a title a design paints is placed by the width of the text
 * before it, measured on a canvas. In a script that joins its letters the
 * text before the caret, measured alone, ends in a letter in its final
 * form, which is not the form the letter has inside the word: often wider
 * (Amiri sets a final beh 73 px wide at 79 px, and the same beh joined to
 * the next letter 19 px), so a caret stood past the letters that follow
 * it. And a face may set two letters as one glyph, or one above the other
 * (beh over hah in Amiri), so that the second adds nothing to the width
 * and the carets before it and after it stood at one place.
 *
 * Here the text before a caret that stands between two joined letters is
 * measured with a joiner after it (a tatweel in Arabic, a zero-width
 * joiner elsewhere), the joiner's own width taken off: its last letter
 * takes the form it has in the word. The places never go back along the
 * line, and letters that add no width of their own share the width of the
 * letter before them, as the letters of a ligature share its glyph.
 */
import { joiningTypeOf, joinsLetters, joinsWithNext } from '../writing/bidi/joining.js';
import { measureInLanguage } from './measureLanguage.js';

const TATWEEL = 'ـ';
const ZWJ = '‍';
const ARABIC = /[؀-ۿݐ-ݿࡰ-ࣿﭐ-﷿ﹰ-﻿]/;
const LETTER = /\p{L}/u;

const graphemes = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : undefined;

/** The last few lines measured: a caret, a selection and a hit test ask
 *  the same line many times. */
const HELD = new Map<string, Float64Array | null>();
const KEEP = 64;

/** The joiner that stands for the letter after `text`, which its last
 *  letter is joined to; `''` when it is joined to none. */
function joinerAfter(text: string, whole: string): string {
  let k = text.length - 1;
  while (k > 0 && joiningTypeOf(whole.codePointAt(k)!) === 'T') k--;
  if (k > 0 && whole.charCodeAt(k) >= 0xDC00 && whole.charCodeAt(k) <= 0xDFFF) k--;
  if (k < 0 || !joinsWithNext(whole, k)) return '';
  return ARABIC.test(whole[k]!) ? TATWEEL : ZWJ;
}

/**
 * The width of every prefix of `text` as a share of the whole line:
 * `shares[n]` for its first `n` characters, from 0 to 1 and never
 * decreasing. Null where nothing can measure.
 */
export function prefixShares(lang: string | undefined, text: string, font: string): Float64Array | null {
  const key = `${lang ?? ''}\u0000${font}\u0000${text}`;
  const held = HELD.get(key);
  if (held !== undefined) return held;
  const made = measureShares(lang, text, font);
  if (HELD.size >= KEEP) HELD.delete(HELD.keys().next().value!);
  HELD.set(key, made);
  return made;
}

function measureShares(lang: string | undefined, text: string, font: string): Float64Array | null {
  const n = text.length;
  const full = n > 0 ? measureInLanguage(lang, text, font) : null;
  if (full === null || !(full > 0)) return null;
  const joined = joinsLetters(text);
  const widths = new Float64Array(n + 1);
  const joiners = new Map<string, number>();
  for (let k = 1; k < n; k++) {
    const prefix = text.slice(0, k);
    const joiner = joined ? joinerAfter(prefix, text) : '';
    let own = 0;
    if (joiner) {
      own = joiners.get(joiner) ?? measureInLanguage(lang, joiner, font) ?? 0;
      joiners.set(joiner, own);
    }
    const w = measureInLanguage(lang, prefix + joiner, font);
    if (w === null) return null;
    widths[k] = w - own;
  }
  widths[n] = full;
  // A text that joins no letters is measured as it always was.
  if (joined) settle(text, widths, full);
  for (let k = 0; k <= n; k++) widths[k] = Math.max(0, Math.min(1, widths[k]! / full));
  return widths;
}

/** Keep the places in order along the line, and give the letters that
 *  add no width a share of the letter before them. */
function settle(text: string, widths: Float64Array, full: number): void {
  const n = text.length;
  for (let k = 1; k <= n; k++) widths[k] = Math.min(full, Math.max(widths[k - 1]!, widths[k]!));
  // Where each letter begins: the marks set on a letter are part of it.
  const starts: number[] = [];
  if (graphemes) for (const g of graphemes.segment(text)) starts.push(g.index);
  else for (let k = 0; k < n; k++) starts.push(k);
  starts.push(n);
  const letters = starts.length - 1;
  const least = (full / Math.max(1, letters)) * 0.02;
  const adds = (g: number): boolean => widths[starts[g + 1]!]! - widths[starts[g]!]! > least;
  for (let g = 1; g < letters; g++) {
    if (adds(g) || !LETTER.test(text.slice(starts[g]!, starts[g + 1]!)) || !LETTER.test(text.slice(starts[g - 1]!, starts[g]!))) continue;
    // Letters `g - 1` to `to - 1` are set as one: each takes a share.
    let to = g + 1;
    while (to < letters && !adds(to) && LETTER.test(text.slice(starts[to]!, starts[to + 1]!))) to++;
    const from = widths[starts[g - 1]!]!;
    const span = widths[starts[to]!]! - from;
    const count = to - (g - 1);
    for (let j = g; j < to; j++) widths[starts[j]!] = from + (span * (j - (g - 1))) / count;
    // Inside a letter, after its base: where the letter ends.
    for (let j = g - 1; j < to; j++) for (let k = starts[j]! + 1; k < starts[j + 1]!; k++) widths[k] = widths[starts[j + 1]!]!;
    g = to - 1;
  }
}
