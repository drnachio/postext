/**
 * Where the letters of a word begin as the word is painted (#1828).
 *
 * The layout sets a word, or the part of one between two places it may be
 * divided at, as one piece: its width, and nothing of the letters inside
 * it. A caret among them stands at the edge of a letter, so the word is
 * measured here in the face it is painted in, letter by letter.
 *
 * A letter begins where the text up to it ends, less what the face takes
 * off between the two (the kerning of `AV`, which a prefix measured alone
 * does not have): the width of the text through the letter, less the
 * letter's own. Where that is far from the end of the text before it (a
 * ligature, a letter the face draws otherwise beside its neighbour), the
 * end of the text before it stands. A word of a script that joins its
 * letters is measured as a title a design paints is ({@link prefixShares}:
 * each letter in the form it has inside the word).
 *
 * A book sets the same words in the same faces on every page, and words
 * share their first letters (`the`, `then`, `there`): every text measured
 * is kept by face, and so are the letters of every word. A whole-book
 * check asks each word once.
 */
import { joinsLetters } from '../writing/bidi/joining.js';
import { prefixShares } from './bandPrefix.js';
import { measureInLanguage } from './measureLanguage.js';

const graphemes = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : undefined;

/** What is kept of each face: the width of every text measured in it and
 *  the letters of every word asked. */
interface Face {
  widths: Map<string, number | null>;
  words: Map<string, Float64Array | null>;
}

/** Language and font → what was measured in them. */
const FACES = new Map<string, Face>();
/** Texts and words kept per face before the memory starts over. */
const MAX_WIDTHS = 131072;
const MAX_WORDS = 32768;

function faceOf(lang: string | undefined, font: string): Face {
  const key = lang === undefined ? font : `${lang}\u0000${font}`;
  let face = FACES.get(key);
  if (!face) FACES.set(key, (face = { widths: new Map(), words: new Map() }));
  return face;
}

function widthIn(face: Face, lang: string | undefined, font: string, text: string): number | null {
  let width = face.widths.get(text);
  if (width === undefined) {
    width = measureInLanguage(lang, text, font);
    if (face.widths.size >= MAX_WIDTHS) face.widths.clear();
    face.widths.set(text, width);
  }
  return width;
}

/** Where the letters of `text` start, as offsets into it, with its length
 *  last: a letter with the marks set on it is one. */
export function letterCuts(text: string): number[] {
  const cuts: number[] = [];
  if (graphemes && /[^\u0000-˿]/.test(text)) for (const g of graphemes.segment(text)) cuts.push(g.index);
  else for (let i = 0; i < text.length; i++) cuts.push(i);
  cuts.push(text.length);
  return cuts;
}

/**
 * How far along `text`, set in `font` (a CSS font shorthand) with no
 * tracking, each of its characters begins, px, in the order the text
 * reads: `starts[k]` for character `k`, `starts[n]` the width of the
 * whole. A character inside a letter (a mark set on it, the second half of
 * a pair) begins where its letter does. Never decreasing. Null where
 * nothing can measure (no canvas: node, the tests of other modules).
 */
export function letterStarts(lang: string | undefined, text: string, font: string): Float64Array | null {
  const face = faceOf(lang, font);
  let starts = face.words.get(text);
  if (starts === undefined) {
    starts = measureStarts(face, lang, text, font);
    if (face.words.size >= MAX_WORDS) face.words.clear();
    face.words.set(text, starts);
  }
  return starts;
}

function measureStarts(face: Face, lang: string | undefined, text: string, font: string): Float64Array | null {
  const n = text.length;
  const full = n > 0 ? widthIn(face, lang, font, text) : null;
  if (full === null || !(full > 0)) return null;
  const starts = new Float64Array(n + 1);
  starts[n] = full;
  const cuts = letterCuts(text);
  const letters = cuts.length - 1;
  if (joinsLetters(text)) {
    const shares = prefixShares(lang, text, font);
    if (!shares) return null;
    for (let g = 1; g < letters; g++) starts[cuts[g]!] = Math.max(starts[cuts[g - 1]!]!, shares[cuts[g]!]! * full);
  } else {
    for (let g = 1; g < letters; g++) {
      const from = cuts[g]!;
      const to = cuts[g + 1]!;
      const before = widthIn(face, lang, font, text.slice(0, from));
      const through = to === n ? full : widthIn(face, lang, font, text.slice(0, to));
      const own = widthIn(face, lang, font, text.slice(from, to));
      if (before === null || through === null || own === null) return null;
      // The end of the text before the letter, moved by the kerning
      // between the two: never by more than a part of the letter.
      const kerned = through - own;
      const at = Math.abs(kerned - before) <= 0.35 * Math.min(own, before - starts[cuts[g - 1]!]!) ? kerned : before;
      starts[from] = Math.min(full, Math.max(starts[cuts[g - 1]!]!, at));
    }
  }
  for (let g = 0; g < letters; g++) for (let k = cuts[g]! + 1; k < cuts[g + 1]!; k++) starts[k] = starts[cuts[g]!]!;
  return starts;
}
