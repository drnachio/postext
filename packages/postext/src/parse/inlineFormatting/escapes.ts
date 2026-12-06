// Backslash escapes for what the inline readings take for markup beyond
// the marks (#1801): a bracket, the mark of an image, the colon of a
// directive, and the backslash itself.
//
//   \[  \]     a bracket as text: no link, image, note mark, citation or
//              bracketed directive opens or closes there
//   \!         before `[`: the mark as text, and the link after it a link
//   \:         before a letter: the colon as text, and no directive
//   \\         before a character a backslash escapes: one backslash,
//              and the character is read as markup
//
// A run of backslashes before such a character reads in pairs, each pair
// one backslash, and an odd one left over is the escape. The marks that
// had an escape before (`* _ ^ ~ + `` ` `` @ $`) keep theirs where it was
// read (`protectEscapes`, the maths pass): here only the pairs before them
// are taken.
//
// In the body (`pairs`), where `\\` before a space or at a line's end is a
// forced break and `\\` glued to a letter prints both, a run of three or
// more before a space, a line end or the end of the block reads in pairs
// too, up to its last one or two: of an even run the last two are the
// break (`a\\\\ b` is a backslash and a break), of an odd run the last
// one is what a backslash alone is there (`a\\\ b` is two backslashes and
// a space). At the end of the block that last one is not printed: a
// paragraph that ends with a backslash is written `end\\\`, the pair for
// the backslash and the third to say that the pair is no break. One or
// two backslashes there are what they were. A title, a caption and a cell
// keep `\\` as their break wherever it stands.
//
// Runs after `protectCodeSpans`, before every inline reading, so none of
// them needs to know: an escaped character is a private-use placeholder
// they do not read, restored in the spans (`restoreEscapes`). A formula,
// a directive's attributes and a link's destination are data: they get
// their characters back as written (`unreadEscapes`).
import { READ_BASE } from './markup.js';

const read = (c: string): string => String.fromCharCode(READ_BASE + c.charCodeAt(0));
/** Two backslashes read as one. */
const PAIR = read('\\');
/** The marks whose own escape is read later. */
const MARKS = '*_^~+`@$';

const isLetter = (c: string | undefined): boolean => c !== undefined && ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'));

/** Whether a backslash escapes `text[at]` here (the marks that had an
 *  escape before are not told: theirs is read later). */
const fresh = (text: string, at: number): boolean => {
  const c = text[at];
  return c === '[' || c === ']' || (c === '!' && text[at + 1] === '[') || (c === ':' && isLetter(text[at + 1]));
};

/** Whether the text ends at `end` (a line feed added for a break ends
 *  it too). */
const endsAt = (text: string, end: number): boolean => end >= text.length || (text[end] === '\n' && end + 1 === text.length);

/** How many pairs of a run of `n` backslashes that ends before `end`
 *  read as one backslash each, in body text. */
function pairsIn(text: string, end: number, n: number): number {
  if (n < 2) return 0;
  const next = text[end];
  if (fresh(text, end) || (next !== undefined && MARKS.includes(next))) return n >> 1;
  // Before a break or the end: all but the last one or two.
  if (next === undefined || next === ' ' || next === '\t' || next === '\n') return (n - 1) >> 1;
  return 0;
}

/** The escapes of `text` read ({@link PAIR} and the escaped characters
 *  behind placeholders, their backslashes dropped). `pairs`: body text. */
export function readEscapes(text: string, pairs = false): string {
  let at = text.indexOf('\\');
  if (at < 0) return text;
  let out = '';
  let pos = 0;
  while (at >= 0) {
    let end = at + 1;
    while (text.charCodeAt(end) === 0x5c) end++;
    const n = end - at;
    const k = pairs ? pairsIn(text, end, n) : 0;
    const escapes = (n & 1) === 1 && fresh(text, end);
    if (k > 0 || escapes) {
      // The third of three at the end of the block is not printed.
      const closes = k > 0 && (n & 1) === 1 && endsAt(text, end);
      out += text.slice(pos, at) + PAIR.repeat(k) + '\\'.repeat(n - 2 * k - (escapes || closes ? 1 : 0)) + (escapes ? read(text[end]!) : '');
      if (escapes) end++;
      pos = end;
    }
    at = text.indexOf('\\', end);
  }
  return pos === 0 ? text : out + text.slice(pos);
}

/** Where each pair of backslashes that body text reads as one stands in
 *  `text` (its first backslash): for the source map, which gives both to
 *  the one character. `text` with its inline code protected. */
export function pairPlaces(text: string): number[] {
  const out: number[] = [];
  for (let at = text.indexOf('\\\\'); at >= 0; ) {
    let end = at + 2;
    while (text.charCodeAt(end) === 0x5c) end++;
    const k = pairsIn(text, end, end - at);
    for (let i = 0; i < k; i++) out.push(at + 2 * i);
    at = text.indexOf('\\\\', end);
  }
  return out;
}
