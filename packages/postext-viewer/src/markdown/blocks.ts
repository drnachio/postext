/**
 * The blocks of a chapter's Markdown as the engine reads them (#1791):
 * which block an offset is in, where its text starts after its marker,
 * and what stands between two blocks. `applyEdit` asks the parser itself,
 * so a rule the engine changes is followed without being written twice.
 */
import { parseMarkdown, type ContentBlock, type ParseOptions } from 'postext';

/** A text read: its blocks in order. */
export interface Read {
  markdown: string;
  blocks: ContentBlock[];
}

let held: { key: string; reads: Read[] } = { key: '', reads: [] };

/** The blocks of `markdown`. The last few texts read are kept: the text
 *  an edit answers is the one the next edit starts from. */
export function read(markdown: string, options: ParseOptions | undefined): Read {
  const key = JSON.stringify(options ?? {});
  if (held.key !== key) held = { key, reads: [] };
  const found = held.reads.find((r) => r.markdown === markdown);
  if (found) return found;
  const made: Read = { markdown, blocks: parseMarkdown(markdown, { ...options, editing: true }) };
  held.reads.unshift(made);
  held.reads.length = Math.min(held.reads.length, 4);
  return made;
}

const textKind = (b: ContentBlock): boolean => b.type === 'paragraph' || b.type === 'heading' || b.type === 'listItem' || b.type === 'blockquote';

/** Whether a block holds a line of text a caret writes in, with marks:
 *  a paragraph, a heading, a list item or a quotation. */
export function isText(b: ContentBlock | undefined): b is ContentBlock {
  return !!b && textKind(b);
}

/** Whether a caret writes in the block at all: text, or a listing. */
export function isWritable(b: ContentBlock | undefined): b is ContentBlock {
  return !!b && (textKind(b) || (b.type === 'code' && !b.score));
}

const MARKER: Partial<Record<ContentBlock['type'], RegExp>> = {
  heading: /^[ \t]*#{1,6}[ \t]*/,
  listItem: /^[ \t]*(?:[-*+]|\d+[.)])(?:[ \t]+\[[ xX]\])?[ \t]*/,
  blockquote: /^[ \t]*>[ \t]?/,
  paragraph: /^[ \t]*/,
};

/** What opens each further line of a block in the file. */
export const LINE_PREFIX: Partial<Record<ContentBlock['type'], RegExp>> = {
  blockquote: /^[ \t]*>[ \t]?/,
  paragraph: /^[ \t]*/,
  heading: /^[ \t]*/,
  listItem: /^[ \t]*/,
};

/** Where a block's text starts in the file: past its marker (`# `, `- `,
 *  `1. `, `> `) and its indentation. For a listing, its first line. */
export function contentStart(markdown: string, b: ContentBlock): number {
  if (b.type === 'code') {
    const first = markdown.indexOf('\n', b.sourceStart);
    return first < 0 || first >= b.sourceEnd ? b.sourceEnd : first + 1;
  }
  const m = MARKER[b.type]?.exec(markdown.slice(b.sourceStart, b.sourceEnd));
  const at = b.sourceStart + (m ? m[0].length : 0);
  const first = b.sourceMap[0];
  return first === undefined ? Math.min(at, b.sourceEnd) : Math.min(at, first);
}

/** Where a block's text ends in the file. For a listing, the end of its
 *  last line (before the closing fence). */
export function contentEnd(markdown: string, b: ContentBlock): number {
  if (b.type !== 'code') return b.sourceEnd;
  const last = b.sourceMap[b.sourceMap.length - 1];
  if (last !== undefined) return last + 1;
  return contentStart(markdown, b);
}

/** The marker of a block as written, its indentation included. */
export function markerOf(markdown: string, b: ContentBlock): string {
  return markdown.slice(b.sourceStart, contentStart(markdown, b));
}

/** The end of the line `at` is on. */
export function lineEnd(markdown: string, at: number): number {
  const i = markdown.indexOf('\n', at);
  return i < 0 ? markdown.length : i;
}

/** The start of the line `at` is on. */
export function lineStart(markdown: string, at: number): number {
  return markdown.lastIndexOf('\n', at - 1) + 1;
}

/**
 * The block a place of the file belongs to, among those a caret writes
 * in, for the start of a range or for its end. Where two blocks touch at
 * the offset the start is the later one's and the end the earlier one's;
 * between two blocks the start is the next one's and the end the one
 * before. -1 when there is no such block.
 */
export function blockAt(r: Read, offset: number, side: 'start' | 'end'): number {
  const { blocks } = r;
  let before = -1;
  let after = -1;
  let first = -1;
  let last = -1;
  for (let i = 0; i < blocks.length; i++) {
    const b = blocks[i]!;
    if (!isWritable(b)) continue;
    if (offset >= b.sourceStart && offset <= b.sourceEnd) {
      if (first < 0) first = i;
      last = i;
    } else if (b.sourceEnd < offset) before = i;
    else if (after < 0) after = i;
  }
  if (first >= 0) return side === 'start' ? last : first;
  return side === 'start' ? (after >= 0 ? after : before) : before >= 0 ? before : after;
}

/** The plain index of a file offset in a block: the first character of
 *  its text written at or after the offset. */
export function plainIndex(b: ContentBlock, offset: number): number {
  const map = b.sourceMap;
  let lo = 0;
  let hi = map.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (map[mid]! < offset) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/**
 * The line feeds to add at `at` (the end of a line, or of the file) so
 * that an empty paragraph stands right after it, and where that paragraph
 * is once they are added. An empty paragraph needs three empty lines
 * round it inside the text and one line feed pair at its end.
 */
export function emptyParagraphAfter(markdown: string, at: number): { text: string; offset: number } {
  let feeds = 0;
  while (markdown[at + feeds] === '\n') feeds++;
  const wanted = at + feeds >= markdown.length ? 2 : 4;
  return { text: '\n'.repeat(Math.max(0, wanted - feeds)), offset: at + 2 };
}
