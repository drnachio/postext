// The spaces the whole-book editing check (`check-editing.ts --opening`)
// types where the line after a forced break begins (#1809).
import { parseMarkdown } from 'postext';

const BREAK = '\u2028';
const TEXT = new Set(['paragraph', 'heading', 'listItem', 'blockquote']);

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
  at.sort((x, y) => x - y);
  let out = '';
  let from = 0;
  for (const s of at) {
    out += `${markdown.slice(from, s)} `;
    from = s;
  }
  // Each offset moves by the spaces typed before it.
  const before = (offset: number, own: boolean): number => at.filter((s) => (own ? s < offset : s <= offset)).length;
  const all = [...typed.typed.map((o) => o + before(o, false)), ...at.map((s) => s + before(s, true))].sort((x, y) => x - y);
  return { markdown: out + markdown.slice(from), typed: all };
}

/** A block's text without the spaces the check types: the one it opens
 *  with and the one after each forced break. */
export function untyped(text: string): string {
  return text.replace(/^ /, '').replaceAll(`${BREAK} `, BREAK);
}
