// The spaces the whole-book editing check (`check-editing.ts`) types: at
// the end of every paragraph (`--spaces`), where the line after a forced
// break begins (`--opening`, #1809) and where a heading's title begins
// (`--headings`, #1822).
import { parseMarkdown } from 'postext';

const BREAK = '\u2028';
const TEXT = new Set(['paragraph', 'heading', 'listItem', 'blockquote']);

/** For each line of a text, whether it is running text: not a line of a
 *  fenced block (a code listing, a display formula between `$$`), nor one
 *  that opens or closes it. */
export function runningLines(lines: readonly string[]): boolean[] {
  let fence: string | undefined;
  return lines.map((line) => {
    const mark = /^\s*(`{3,}|~{3,}|\$\$)/.exec(line)?.[1];
    if (mark && fence === undefined) fence = mark[0] === '$' ? (line.trim().length > 2 && line.trim().endsWith('$$') ? undefined : '$$') : mark;
    else if (mark && fence !== undefined && mark.startsWith(fence)) fence = undefined;
    else return fence === undefined;
    return false;
  });
}

/** `markdown` with a space typed at the end of every paragraph of running
 *  text: a line that opens with a letter and stands before a blank line,
 *  outside a fence. A line of a listing is no paragraph: a listing keeps
 *  every character, and a space typed there makes its line wider (#1835). */
export function spaced(markdown: string): string {
  const lines = markdown.split('\n');
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const running = runningLines(lines);
  for (let i = body; i < lines.length; i++) {
    if (running[i] && /^\p{L}/u.test(lines[i]!) && !/[\\|]$/.test(lines[i]!) && (lines[i + 1] ?? '') === '') lines[i] += ' ';
  }
  return lines.join('\n');
}

/** `markdown` with the spaces typed before each offset of `at` (sorted),
 *  and the offsets of every space typed, those of `typed` moved by them. */
function typedAt(markdown: string, typed: readonly number[], at: readonly number[]): { markdown: string; typed: number[] } {
  let out = '';
  let from = 0;
  for (const s of at) {
    out += `${markdown.slice(from, s)} `;
    from = s;
  }
  // Each offset moves by the spaces typed before it.
  const before = (offset: number, own: boolean): number => at.filter((s) => (own ? s < offset : s <= offset)).length;
  const all = [...typed.map((o) => o + before(o, false)), ...at.map((s) => s + before(s, true))].sort((x, y) => x - y);
  return { markdown: out + markdown.slice(from), typed: all };
}

/**
 * `typed.markdown` with a space typed too where the line after each
 * forced break of a paragraph, a heading, a list item or a quotation
 * begins, and the offsets of every space typed, in order. A break written
 * `\\` with no space after it is left: the first space there ends it.
 */
export function withBreakSpaces(typed: { markdown: string; typed: number[] }): { markdown: string; typed: number[] } {
  const { markdown } = typed;
  const at: number[] = [];
  for (const b of parseMarkdown(markdown, { editing: true })) {
    if (!TEXT.has(b.type)) continue;
    for (let k = b.text.indexOf(BREAK); k >= 0 && k + 1 < b.sourceMap.length; k = b.text.indexOf(BREAK, k + 1)) {
      const s = b.sourceMap[k + 1]!;
      if (b.text[k + 1] !== BREAK && b.text[k + 1] !== ' ' && markdown[s - 1] !== '\\') at.push(s);
    }
  }
  if (at.length === 0) return typed;
  return typedAt(markdown, typed.typed, at.sort((x, y) => x - y));
}

/**
 * `typed.markdown` with a space typed too where the title of every
 * heading begins, after the marker's own space (`--headings`, #1822), and
 * the offsets of every space typed, in order. A title that opens with a
 * space, or with a mark that is no character of it, is left.
 */
export function withHeadingSpaces(typed: { markdown: string; typed: number[] }): { markdown: string; typed: number[] } {
  const { markdown } = typed;
  const at: number[] = [];
  for (const b of parseMarkdown(markdown, { editing: true })) {
    if (b.type !== 'heading' || b.text.length === 0 || b.text[0] === ' ' || b.text[0] === '\u3000') continue;
    const s = b.sourceMap[0]!;
    if (markdown[s - 1] === ' ' && markdown[s] === b.text[0]) at.push(s);
  }
  if (at.length === 0) return typed;
  return typedAt(markdown, typed.typed, at.sort((x, y) => x - y));
}

/** A block's text without the spaces the check types: the one it opens
 *  with and the one after each forced break. */
export function untyped(text: string): string {
  return text.replace(/^ /, '').replaceAll(`${BREAK} `, BREAK);
}
