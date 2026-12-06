/**
 * Words written inside brackets that a caret walks letter by letter
 * (#1818): the text of a chip (`:chip[…]`), which is one character of its
 * paragraph and a box on the page, and the words of an exercise's bank
 * (`::bank[one | two]`), each a box of its own. A place among those
 * letters is inside the brackets; what is typed or deleted there changes
 * the words and leaves the brackets, and the block round them, as they
 * were.
 */
import type { ContentBlock } from 'postext';
import { isText, type Read } from './blocks.js';

export interface Label {
  kind: 'chip' | 'bank';
  /** The block that holds it: a chip's paragraph, a bank's own line. */
  host: number;
  /** A chip's place among the chips of its block. */
  nth: number;
  /** The words as a paragraph of their own: its text, where each
   *  character is written, and the inside of the brackets as its range. */
  block: ContentBlock;
  /** Where the whole of a chip is written, its attributes included. */
  outer: { start: number; end: number };
}

const ATTRS = /^\{[^{}\n]*\}/;

/** The bracket that closes the words: the first one after their last
 *  character that no backslash escapes. */
function closing(markdown: string, from: number, limit: number): number {
  for (let p = from; p < limit; p++) {
    if (markdown[p] === '\\') p++;
    else if (markdown[p] === ']') return p;
  }
  return -1;
}

/** The label a place of the file is among the letters of, the two ends
 *  of its words included; null anywhere else. */
export function labelAt(r: Read, offset: number): Label | null {
  const md = r.markdown;
  for (let host = 0; host < r.blocks.length; host++) {
    const b = r.blocks[host]!;
    if (offset < b.sourceStart || offset > b.sourceEnd) continue;
    if (b.type === 'directive' && b.directiveName === 'bank') {
      const open = md.indexOf('[', b.sourceStart);
      if (open < 0 || open >= b.sourceEnd) continue;
      const last = b.sourceMap[b.sourceMap.length - 1];
      const close = closing(md, last === undefined ? open + 1 : last + 1, b.sourceEnd);
      if (close < 0 || offset <= open || offset > close) continue;
      return { kind: 'bank', host, nth: 0, block: { ...b, type: 'paragraph', sourceStart: open + 1, sourceEnd: close }, outer: { start: b.sourceStart, end: b.sourceEnd } };
    }
    if (!isText(b)) continue;
    let at = 0;
    let nth = 0;
    for (const span of b.spans) {
      const chip = span.chip;
      const own = chip?.sourceOffsets;
      const base = b.sourceMap[at];
      at += span.text.length;
      if (!chip) continue;
      nth++;
      if (!own?.length || base === undefined || !md.startsWith(':chip[', base)) continue;
      const from = base + 6;
      const close = closing(md, base + own[own.length - 1]! + 1, b.sourceEnd);
      if (close < 0 || offset < from || offset > close) continue;
      const attrs = ATTRS.exec(md.slice(close + 1, b.sourceEnd));
      const block = { type: 'paragraph', text: chip.spans.map((s) => s.text).join(''), spans: chip.spans, sourceMap: own.map((o) => base + o), sourceStart: from, sourceEnd: close } as ContentBlock;
      return { kind: 'chip', host, nth: nth - 1, block, outer: { start: base, end: close + 1 + (attrs ? attrs[0].length : 0) } };
    }
  }
  return null;
}

/** The words of chip `nth` of a block, as they read; null when the
 *  block holds no such chip. */
function chipWords(b: ContentBlock | undefined, nth: number): string | null {
  const chip = b?.spans.filter((s) => s.chip)[nth]?.chip;
  return chip ? chip.spans.map((s) => s.text).join('') : null;
}

/** Whether the label reads `text` in the Markdown after an edit. */
export function labelReads(label: Label, text: string): (after: Read) => boolean {
  if (label.kind === 'bank') return (after) => after.blocks[label.host]?.text === text;
  return (after) => chipWords(after.blocks[label.host], label.nth) === text;
}

/** The same label in two readings of a text. */
export function sameLabel(a: Label | null, b: Label | null): boolean {
  return !!a && !!b && a.kind === b.kind && a.host === b.host && a.nth === b.nth;
}

/**
 * The words of a label as `[from, to)` of its text. A chip is one; the
 * words of a bank stand between its bars, without the spaces round them.
 */
export function labelWords(label: Label): Array<[number, number]> {
  const text = label.block.text;
  if (label.kind === 'chip') return [[0, text.length]];
  const out: Array<[number, number]> = [];
  let from = 0;
  for (let k = 0; k <= text.length; k++) {
    if (k < text.length && text[k] !== '|') continue;
    let a = from;
    let z = k;
    while (a < z && /\s/.test(text[a]!)) a++;
    while (z > a && /\s/.test(text[z - 1]!)) z--;
    if (z > a) out.push([a, z]);
    from = k + 1;
  }
  return out;
}

const blank = (c: string | undefined): boolean => c === ' ' || c === '\t';

/** A text of several lines as one: each line end a space, the spaces and
 *  tabs beside it gone. */
export function oneLine(text: string): string {
  const lines = text.split(/\r\n|\r|\n/);
  if (lines.length === 1) return text;
  return lines
    .map((line, i) => {
      let a = 0;
      let z = line.length;
      if (i > 0) while (a < z && blank(line[a])) a++;
      if (i < lines.length - 1) while (z > a && blank(line[z - 1])) z--;
      return line.slice(a, z);
    })
    .join(' ');
}
