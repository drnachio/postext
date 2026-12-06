/**
 * The text round the caret as the input surface holds it (#1791): the
 * block the caret is in, as it reads, with the selection in its
 * characters. An IME reconverts from it, a keyboard corrects and predicts
 * from it, a reader of the screen reads it. Pure: it is read from the
 * laid-out blocks and the Markdown. With the caret among the letters of
 * a chip it is the chip's words.
 */
import type { TextRange, VDTBlock, VDTDocument } from 'postext';
import { caretBlocks, chipTextAt } from 'postext/geometry';
import type { ViewerCaret } from '../types.js';
import type { MirrorRange } from './sort.js';

export interface Mirror {
  /** The block's text as it reads; empty when the caret is in no block. */
  text: string;
  /** The selection in the text's characters, in order. */
  start: number;
  end: number;
  /** Where each character is written in the Markdown. */
  map: readonly number[];
  /** The block's range in the Markdown. */
  from: number;
  to: number;
  /** The font the block is set in, as a canvas takes it. */
  font?: string;
}

const NONE: Mirror = { text: '', start: 0, end: 0, map: [], from: 0, to: 0 };

/** A character of a block as it reads: a line end of the file is a space,
 *  a hard break a line end. */
function shown(markdown: string, at: number): string {
  const c = markdown[at] ?? '';
  if (c === '\n' || c === '\r') return ' ';
  if (c === '\\' && (markdown[at + 1] === '\n' || markdown[at + 1] === '\r' || markdown[at + 1] === '\\')) return '\n';
  return c;
}

const own = (b: VDTBlock, chapter: number | undefined) =>
  b.sourceMap !== undefined && b.sourceStart !== undefined && b.sourceEnd !== undefined && (b.sourceChapter === undefined || b.sourceChapter === chapter);

/** The first character written at `offset` or after it. */
function indexOf(map: readonly number[], offset: number): number {
  let lo = 0;
  let hi = map.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (map[mid]! < offset) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** The block the caret's focus is in and the selection inside it. */
export function mirrorOf(doc: VDTDocument, markdown: string | undefined, caret: ViewerCaret | null, ownChapter?: number): Mirror {
  if (!caret || markdown === undefined) return NONE;
  const block = caretBlocks(doc).find((b) => own(b, ownChapter) && b.sourceStart! <= caret.focus && caret.focus <= b.sourceEnd!);
  if (!block) return NONE;
  // Among the letters of a chip or of a bank's word (#1818): the words
  // in the box, which are one character of the block's own text.
  const chip = chipTextAt(block, caret.focus);
  if (chip) {
    const a = indexOf(chip.map, caret.anchor);
    const f = indexOf(chip.map, caret.focus);
    const last = chip.map[chip.map.length - 1]!;
    return { text: chip.text, start: Math.min(a, f), end: Math.max(a, f), map: chip.map, from: chip.map[0]!, to: last + 1, font: block.fontString };
  }
  const map = block.sourceMap!;
  let text = '';
  for (const at of map) text += shown(markdown, at);
  const a = indexOf(map, caret.anchor);
  const f = indexOf(map, caret.focus);
  // A block set in several pieces has the whole text's map in each, and
  // the piece's own range.
  const from = Math.min(block.sourceStart!, map[0] ?? block.sourceStart!);
  const to = Math.max(block.sourceEnd!, map.length ? map[map.length - 1]! + 1 : block.sourceEnd!);
  return { text, start: Math.min(a, f), end: Math.max(a, f), map, from, to, font: block.fontString };
}

/** A range of the mirror's characters as a range of the Markdown: from
 *  where its first character is written to just past its last one, so
 *  that a mark that closes after it stays outside. */
export function mirrorRange(m: Mirror, range: MirrorRange): TextRange {
  const n = m.map.length;
  const first = Math.max(0, Math.min(n, range.start));
  const last = Math.max(first, Math.min(n, range.end));
  const start = first < n ? m.map[first]! : n ? m.map[n - 1]! + 1 : m.from;
  return { start, end: last > first ? m.map[last - 1]! + 1 : start };
}

/**
 * A range of the Markdown as it reads on the pages: the text without its
 * marks, a blank line between blocks. What a copy gives to a place that
 * takes plain text.
 */
export function plainReading(doc: VDTDocument, markdown: string, range: TextRange, ownChapter?: number): string {
  const parts: string[] = [];
  const seen = new Set<string>();
  for (const b of caretBlocks(doc)) {
    const map = b.sourceMap;
    if (!own(b, ownChapter) || !map?.length || map[map.length - 1]! < range.start || map[0]! >= range.end) continue;
    // A block set in several pieces (over a page, in columns) is read once.
    const key = `${map[0]}:${map.length}`;
    if (seen.has(key)) continue;
    seen.add(key);
    let text = '';
    for (const at of map) if (at >= range.start && at < range.end) text += shown(markdown, at);
    if (text) parts.push(text);
  }
  return parts.join('\n\n');
}
