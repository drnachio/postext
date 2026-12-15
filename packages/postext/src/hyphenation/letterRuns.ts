// Dividing a word of the Latin-script languages of #1965 (Polish,
// Icelandic, Welsh, Slovak…).
import type { Hyphenator } from './liang.js';

const SOFT_HYPHEN = '\u{00AD}';
const ZWSP = '\u{200B}';

/**
 * A word run as hypher's `hyphenateText` reads one, with every letter and
 * combining mark of Unicode in it: hypher's own class stops at letters such
 * as the Icelandic þ and ð, the Welsh ŵ and ŷ or the Slovak ĺ, and would
 * divide the pieces on either side as words of their own. Digits, `_`, the
 * apostrophe, the soft hyphen and the zero-width joiner stay in the run, as
 * in hypher's, and so does the zero-width non-joiner of Indic words
 * (#2014), which their patterns read.
 */
const RUN_RE = /([\p{L}\p{M}\p{Nd}_'\u{00AD}\u{200C}\u{200D}\u{2019}]+)/u;

/**
 * `run` in lower case, letter for letter, in `language`'s rules: the
 * Turkish dotted İ is `i` and the dotless I is `ı`. A letter whose lower
 * case is longer (İ outside Turkish: `i` and a combining dot) stays as
 * written, so the pieces hypher returns line up with the run.
 */
function lowerLetters(run: string, language: string): string {
  let out = '';
  for (const ch of run) {
    const lower = ch.toLocaleLowerCase(language);
    out += lower.length === ch.length ? lower : ch;
  }
  return out;
}

/**
 * `word` (one whitespace-free token) with soft hyphens where `hyphenator`'s
 * patterns divide it: hypher's `hyphenateText`, word runs read as
 * {@link RUN_RE} and put in lower case in `language` before the patterns
 * read them. A run of `minWordLength` characters or more is divided; a
 * slash between two runs gets the zero-width space hypher gives it.
 */
export function hyphenateLetterRuns(hyphenator: Hyphenator, word: string, minWordLength: number, language: string): string {
  const parts = word.split(RUN_RE);
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i]!;
    if (i % 2 === 0) {
      if (part.includes('/') && i !== 0 && i !== parts.length - 1) parts[i] = part + ZWSP;
    } else if (part.length >= minWordLength) {
      let out = '';
      let at = 0;
      for (const piece of hyphenator.hyphenate(lowerLetters(part, language))) {
        out += (at > 0 ? SOFT_HYPHEN : '') + part.slice(at, at + piece.length);
        at += piece.length;
      }
      parts[i] = out + part.slice(at);
    }
  }
  return parts.join('');
}
