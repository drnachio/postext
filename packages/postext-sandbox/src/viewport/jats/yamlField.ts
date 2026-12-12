// Where a front matter field is written (#2006): the line of
// `article.authors.1.orcid` in a chapter's YAML block, read by indentation
// (block maps, `- ` list items, flow maps and lists on one line). A path
// that goes past what is written lands on the deepest part found.

import { frontmatterRange } from '../../book/frontmatter.js';

export interface TextRange {
  start: number;
  end: number;
}

interface Line {
  start: number;
  text: string;
  /** Columns before the content; a `- ` item's content stands after it. */
  indent: number;
  blank: boolean;
}

function linesOf(markdown: string, end: number): Line[] {
  const out: Line[] = [];
  let pos = 0;
  while (pos < end) {
    const nl = markdown.indexOf('\n', pos);
    const stop = nl < 0 || nl > end ? end : nl;
    const text = markdown.slice(pos, stop).replace(/\r$/, '');
    const indent = text.length - text.trimStart().length;
    out.push({ start: pos, text, indent, blank: text.trim() === '' || text.trimStart().startsWith('#') });
    pos = stop + 1;
  }
  return out;
}

const range = (l: Line): TextRange => ({ start: l.start + l.indent, end: l.start + l.text.length });

/** Where a line's content starts: past a `- ` item mark. */
const contentCol = (l: Line): number => l.indent + (l.text.trimStart().startsWith('- ') ? 2 : 0);
const isItem = (l: Line): boolean => l.text.trimStart().startsWith('- ');
const isIndex = (seg: string): boolean => /^\d+$/.test(seg);

/** The range of the line that writes `path` (dot-separated, list items by
 *  index from 0) in `markdown`'s front matter; null without one. The
 *  leading `---` line when not even the path's first key is there. */
export function frontmatterFieldRange(markdown: string, path: string): TextRange | null {
  const fm = frontmatterRange(markdown);
  if (!fm) return null;
  const lines = linesOf(markdown, fm.end);
  // Inside the `---` lines.
  let from = 1;
  let to = Math.max(1, lines.length - 1);
  let col = 0;
  let found: TextRange = { start: 0, end: 3 };
  for (const seg of path.split('.').filter(Boolean)) {
    let hit = -1;
    if (isIndex(seg)) {
      const first = lines.slice(from, to).find((l) => !l.blank && isItem(l));
      const items: number[] = [];
      for (let i = from; i < to; i++) if (!lines[i]!.blank && isItem(lines[i]!) && lines[i]!.indent === first?.indent) items.push(i);
      hit = items[Number(seg)] ?? -1;
      if (hit < 0) break;
      const itemIndent = lines[hit]!.indent;
      let end = hit + 1;
      while (end < to && (lines[end]!.blank || lines[end]!.indent > itemIndent)) end++;
      found = range(lines[hit]!);
      from = hit;
      to = end;
      col = itemIndent + 2;
      continue;
    }
    const key = new RegExp(`^${seg.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*:`);
    for (let i = from; i < to; i++) {
      const l = lines[i]!;
      if (!l.blank && contentCol(l) === col && key.test(l.text.slice(col))) { hit = i; break; }
    }
    if (hit < 0) break;
    const line = lines[hit]!;
    found = range(line);
    // A flow map or list on the line holds the rest of the path.
    const value = line.text.slice(line.text.indexOf(':', col) + 1).trim();
    if (value.startsWith('{') || value.startsWith('[')) break;
    // Its value: the lines after it indented deeper, or a list at its own
    // column.
    let end = hit + 1;
    while (end < to && (lines[end]!.blank || lines[end]!.indent > col || (lines[end]!.indent === col && isItem(lines[end]!)))) end++;
    const firstChild = lines.slice(hit + 1, end).find((l) => !l.blank);
    from = hit + 1;
    to = end;
    col = firstChild ? firstChild.indent : col + 2;
  }
  return found;
}
