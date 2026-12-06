/**
 * Text written as Markdown that reads as that text (#1791, #1801). A
 * backslash sets the character after it as itself where the engine would
 * read markup; a backslash of the text is written by what follows it in
 * the file, because the engine reads it by what follows it:
 *
 *   before a character a backslash escapes   `\\`
 *   before a space                           `\` (of several, the last)
 *   at the end of the block                  `\\`, and one more after the last
 *   before anything else                     `\`
 */

/** The marks the engine reads inside a line. */
const MARKS = '*_^~+`@$';

const isLetter = (c: string | undefined): boolean => c !== undefined && ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'));

/** Whether `c`, with `next` after it, is written with a backslash. */
function escaped(c: string, next: string | undefined, nextIsBare: boolean): boolean {
  if (MARKS.includes(c) || c === '[' || c === ']') return true;
  if (c === ':') return isLetter(next);
  // The bracket after it, when this text holds it, is escaped itself.
  return c === '!' && nextIsBare && next === '[';
}

/** Whether a backslash right before `file` (what follows in the file)
 *  would escape it, or run into the backslashes of a break or an escape. */
function escapes(file: string): boolean {
  const c = file[0];
  if (c === undefined) return false;
  return c === '\\' || MARKS.includes(c) || c === '[' || c === ']' || (c === ':' && isLetter(file[1])) || (c === '!' && file[1] === '[');
}

export interface Written {
  text: string;
  /** `ends[k]`: how much of `text` is written once character `k` is. */
  ends: number[];
}

/**
 * `text` as Markdown that reads as that text inside a line. `after`: the
 * characters of the file that follow it (`''` at the end of its block);
 * without it the text is taken to stand before a letter.
 */
export function writeText(text: string, after?: string): Written {
  let out = '';
  const ends: number[] = [];
  for (let i = 0; i < text.length; ) {
    const c = text[i]!;
    if (c !== '\\') {
      const inside = i + 1 < text.length;
      const next = inside ? text[i + 1] : after?.[0];
      out += escaped(c, next, !inside) ? `\\${c}` : c;
      ends.push(out.length);
      i++;
      continue;
    }
    let j = i + 1;
    while (text[j] === '\\') j++;
    const k = j - i;
    const next = text[j];
    let how: 'pairs' | 'space' | 'end' | 'plain';
    if (next !== undefined) how = escaped(next, text[j + 1] ?? after?.[0], j + 1 >= text.length) ? 'pairs' : next === ' ' || next === '\t' ? 'space' : 'plain';
    else if (after === undefined) how = 'plain';
    else if (after === '') how = 'end';
    else how = escapes(after) ? 'pairs' : after[0] === ' ' || after[0] === '\t' || after[0] === '\n' ? 'space' : 'plain';
    for (let x = 0; x < k; x++) {
      const last = x === k - 1;
      out += how === 'plain' || (how === 'space' && last) ? '\\' : how === 'end' && last ? '\\\\\\' : '\\\\';
      ends.push(out.length);
    }
    i = j;
  }
  return { text: out, ends };
}

/** Text as Markdown that reads as that text inside a line. */
export function escapeText(text: string): string {
  return writeText(text).text;
}
