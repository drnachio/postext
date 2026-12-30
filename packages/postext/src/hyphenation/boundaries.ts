export const SOFT_HYPHEN = '­';

// Alternation, not a class: V8 in Node 26 fails `/[\p{L}…]$/u` on an
// astral letter at the end of the string (`𝒜`, CJK extension Han), where
// `/\p{L}$/u` matches (#1438).
const WORD_CHARACTER_END_RE = /(?:\p{L}|\p{M}|\p{N})$/u;
const WORD_CHARACTER_START_RE = /^[\p{L}\p{M}\p{N}]/u;

/**
 * Whether the soft hyphen typed at `at` in `text` is a break opportunity
 * (#700): only between two letters, combining marks or digits. One typed at
 * the edge of a word, after an opening bracket or quotation mark, or before
 * closing punctuation (`­Alice`, `(­Alice)`, `Alice­,`) breaks nothing and
 * prints no hyphen: the line would end on a hyphen after a whole word, or on
 * one its bracket carries. The word it stands in still gets no dictionary
 * point, so a soft hyphen before the first letter keeps that occurrence of
 * the word whole. Of soft hyphens typed in a row, the first counts.
 */
export function softHyphenBreaks(text: string, at: number): boolean {
  if (at <= 0 || text[at - 1] === SOFT_HYPHEN) return false;
  let next = at + 1;
  while (text[next] === SOFT_HYPHEN) next++;
  return WORD_CHARACTER_END_RE.test(text.slice(Math.max(0, at - 2), at)) && WORD_CHARACTER_START_RE.test(text.slice(next, next + 2));
}

/**
 * `hyphenated` — `source` as written, or with the dictionary's soft hyphens
 * and slash joints added — without the soft hyphens of `source` that are no
 * break ({@link softHyphenBreaks}), for a breaker that takes every soft
 * hyphen it is given (pretext, the design text's word cutter). The
 * dictionary's own points stay.
 */
export function withoutEdgeSoftHyphens(source: string, hyphenated: string = source): string {
  if (!source.includes(SOFT_HYPHEN)) return hyphenated;
  let out = '';
  let j = 0;
  for (let i = 0; i < hyphenated.length; i++) {
    const ch = hyphenated[i]!;
    if (j < source.length && ch === source[j]) {
      if (ch !== SOFT_HYPHEN || softHyphenBreaks(source, j)) out += ch;
      j++;
    } else {
      out += ch;
    }
  }
  return out;
}

/** A hyphen between two letters: the word is a compound. */
const COMPOUND_RE = /\p{L}-\p{L}/u;

/**
 * {@link hyphenateText} with the active dictionary, leaving every compound
 * whole: a whitespace-delimited word with a hyphen between two letters
 * ("after-dinner") gets no soft hyphen, so it breaks only after its own
 * hyphen (`HyphenationConfig.compounds: false`). The soft hyphens the text
 * carries stay.
 */
export function keepingCompounds(text: string, hyphenateText: (word: string) => string): string {
  if (!text.includes('-')) return hyphenateText(text);
  let out = '';
  let i = 0;
  const n = text.length;
  while (i < n) {
    let j = i;
    const space = isSpace(text.charCodeAt(j));
    while (j < n && isSpace(text.charCodeAt(j)) === space) j++;
    const piece = text.slice(i, j);
    out += space || COMPOUND_RE.test(piece) ? piece : hyphenateText(piece);
    i = j;
  }
  return out;
}

const ZWSP = '\u200B';

/**
 * `hyphenated` — {@link hyphenateText} of `word` — without the zero-width
 * spaces the dictionary puts after a slash (`entrada/` U+200B `salida`). The
 * plain breaker takes them as break opportunities; text laid out word by
 * word (the rich breaker, design text) breaks only at the soft hyphens, and
 * the character must not ride along into its line text. A zero-width space
 * the word itself carries stays.
 */
export function withoutSlashJoints(word: string, hyphenated: string): string {
  if (!hyphenated.includes(ZWSP)) return hyphenated;
  let out = '';
  let j = 0;
  for (let i = 0; i < hyphenated.length; i++) {
    const ch = hyphenated[i]!;
    if (j < word.length && ch === word[j]) {
      out += ch;
      j++;
    } else if (ch !== ZWSP) {
      out += ch;
    }
  }
  return out;
}

export function isSpace(code: number): boolean {
  // The whitespace `\s` matches. A no-break space is one too: it is no
  // break opportunity (the breakers keep it inside the word it glues), but
  // the dictionary hyphenates the words on either side of it on their own.
  // The ideographic space U+3000 is a character of CJK text, not a space.
  return code === 0x20 || (code >= 0x09 && code <= 0x0d) || code === 0xa0 || code === 0x1680
    || (code >= 0x2000 && code <= 0x200a) || code === 0x2028 || code === 0x2029 || code === 0x202f
    || code === 0x205f || code === 0xfeff;
}
