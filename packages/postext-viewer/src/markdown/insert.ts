/**
 * Text coming in (#1791): characters typed or pasted, Enter, and a line
 * break, each by the kind of block the caret is in.
 */
import type { ContentBlock } from 'postext';
import type { TextEdit } from 'postext/annotate';
import { blockAt, contentEnd, contentStart, lineEnd, lineStart, markerOf, plainIndex, read, type Read } from './blocks.js';
import { cutAt, divider, gapRange, inlineOf, mergeEdits, removeText, type Inline } from './inline.js';
import { labelAt, labelReads, oneLine, sameLabel } from './label.js';
import { atTextStart, leaveBox, toParagraph } from './shape.js';
import { markerAt, settle, type Ctx, type Proposal, type Step, type Want } from './settle.js';
import { escapeText, writeText } from './escape.js';
import { isStanza, verseEnter } from './verse.js';

export { escapeText };

/** The characters the engine may read as markup inside a line: one
 *  written bare is escaped when what is typed later makes it markup. */
const isSpecial = (ch: string) => '*_^~+`@$[]:!'.includes(ch);

/** Backslashes of the text right before a marker that opens the line: the
 *  engine takes the last of them for the marker's escape (#1795). */
const ESCAPED_MARKER = /^[ \t]*(?:\\+(?=[-#>]|::)|\d+\\+(?=[.)]))/;

/** A line of text as a paragraph of its own: its marks escaped, and the
 *  marker it may open with. */
export function escapeLine(text: string): string {
  const out = writeText(text, '').text;
  const taken = ESCAPED_MARKER.exec(out);
  if (taken) return out.slice(0, taken[0].length) + '\\' + out.slice(taken[0].length);
  const k = markerAt(out);
  return k < 0 || out[k] === '\\' ? out : out.slice(0, k) + '\\' + out.slice(k);
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/** Where text typed at `offset` goes in the file: the offset itself
 *  between two characters, never inside an escape, a mark's run or what
 *  stands for one character. */
export function typingPlace(m: Inline, offset: number): { at: number; index: number } {
  const index = plainIndex(m.block, offset);
  const gap = gapRange(m, index);
  let at = clamp(offset, gap.start, gap.end);
  if (m.tokens.some((t) => t.gap === index && at > t.at && at < t.at + t.text.length)) at = divider(m, index);
  return { at, index };
}

const insertion = (at: number, text: string): TextEdit => ({ start: at, end: at, text });

/** Characters typed or pasted at a place, none of them a line end. */
export function insertText(markdown: string, offset: number, text: string, ctx: Ctx, end = offset): Step | null {
  if (!text) return null;
  const r = read(markdown, ctx.parse);
  // Among the letters of a chip or of a bank's word: the words inside
  // the brackets are typed in, and a line end is a space there.
  const label = labelAt(r, offset);
  if (label) {
    const over = end > offset && sameLabel(label, labelAt(r, end)) ? { i: plainIndex(label.block, offset), j: plainIndex(label.block, end) } : undefined;
    const reads = (now: string): Want => ({ count: r.blocks.length, blocks: [{ index: label.host, type: r.blocks[label.host]!.type }], reads: labelReads(label, now) });
    return typeAt(inlineOf(markdown, label.block), offset, oneLine(text), ctx, reads, over);
  }
  const index = blockAt(r, offset, 'start');
  const b = r.blocks[index];
  if (!b) {
    const at = clamp(offset, 0, markdown.length);
    return settle(markdown, [{ edits: [insertion(at, ctx.literal ? text : escapeLine(text))], caret: { at, bias: 'after', affinity: 'upstream' } }], null, ctx);
  }
  if (b.type === 'code') {
    const at = clamp(offset, contentStart(markdown, b), contentEnd(markdown, b));
    return settle(markdown, [{ edits: [insertion(at, text)], caret: { at, bias: 'after', affinity: 'upstream' } }], null, ctx);
  }
  return typeAt(inlineOf(markdown, b), offset, text, ctx, (now, at) => ({ count: r.blocks.length, blocks: [{ index, type: b.type, text: now, anchor: at }] }));
}

/**
 * Type `text` at a place of a block's words, read as `m`. `wantOf` says
 * what the blocks should be once the words read `now`, the place of the
 * typing given for the marker a line may come to open with. `over`: the
 * characters of the words the text takes the place of.
 */
export function typeAt(m: Inline, offset: number, text: string, ctx: Ctx, wantOf: (now: string, at: number) => Want, over?: { i: number; j: number }): Step | null {
  const { markdown, block: b } = m;
  if (over && over.j > over.i) {
    // What is selected goes and the text comes in its place, in one
    // change: the brackets round the words are never left empty.
    const at = m.start[over.i]!;
    const caret = { at, bias: 'after' as const, affinity: 'upstream' as const };
    const now = b.text.slice(0, over.i) + text + b.text.slice(over.j);
    const gone = removeText(m, over.i, over.j);
    const whole = { start: at, end: m.end[over.j - 1]!, text: '' };
    const put = (edits: TextEdit[], typed: string): TextEdit[] => mergeEdits([insertion(at, typed), ...edits]);
    if (ctx.literal) return settle(markdown, [{ edits: put([whole], text), caret }], null, ctx);
    const escaped = escapeText(text);
    return settle(markdown, [put(gone, text), put(gone, escaped), put([whole], text), put([whole], escaped)].map((edits) => ({ edits, caret })), wantOf(now, at), ctx);
  }
  const { at, index: i } = typingPlace(m, offset);
  // A quotation written `>` alone takes a space before its first word.
  // So does what follows two backslashes written with no space after them
  // (#1809): the space ends the break, and in a heading, where the break
  // needs none, a space typed there would be read as that one.
  const glued = b.text[i - 1] === '\u2028' && at >= 2 && markdown[at - 1] === '\\' && markdown[at - 2] === '\\' && (b.type !== 'heading' || text[0] === ' ');
  const lead = glued || (b.type === 'blockquote' && m.start.length === 0 && at === m.from && markdown[at - 1] === '>') ? ' ' : '';
  const caret = { at, bias: 'after' as const, affinity: 'upstream' as const };
  if (ctx.literal) return settle(markdown, [{ edits: [insertion(at, lead + text)], caret }], null, ctx);
  const want = wantOf(b.text.slice(0, i) + text + b.text.slice(i), at);
  const escaped = escapeText(text);
  const proposals: Proposal[] = [{ edits: [insertion(at, lead + text)], caret }];
  if (escaped !== text) proposals.push({ edits: [insertion(at, lead + escaped)], caret });
  // A mark typed earlier may only now find its pair (`$a` then `$`, `@`
  // then a letter): the one before the caret is escaped, then all of them.
  const bare = m.start.map((s, k) => (m.end[k]! - s === 1 && isSpecial(b.text[k]!) ? k : -1)).filter((k) => k >= 0);
  const near = bare.filter((k) => k < i).pop();
  if (near !== undefined) proposals.push({ edits: [insertion(at, lead + escaped), insertion(m.start[near]!, '\\')], caret });
  if (bare.length > (near !== undefined ? 1 : 0)) proposals.push({ edits: [insertion(at, lead + escaped), ...bare.map((k) => insertion(m.start[k]!, '\\'))], caret });
  // The text with the backslashes beside it, written by what follows
  // them in the file (#1801).
  let before = 0;
  while (before < i && b.text[i - 1 - before] === '\\' && m.end[i - 1 - before] === (before === 0 ? at : m.start[i - before])) before++;
  let behind = 0;
  while (i + behind < m.start.length && b.text[i + behind] === '\\' && m.start[i + behind] === (behind === 0 ? at : m.end[i + behind - 1])) behind++;
  const from = before > 0 ? m.start[i - before]! : at;
  const to = behind > 0 ? m.end[i + behind - 1]! : at;
  const written = writeText('\\'.repeat(before) + text + '\\'.repeat(behind), to >= m.to ? '' : markdown.slice(to, Math.min(m.to, to + 2)));
  const typedEnd = from + lead.length + written.ends[before + text.length - 1]!;
  proposals.push({ edits: [{ start: from, end: to, text: lead + written.text }], place: () => ({ offset: typedEnd, affinity: 'upstream' }) });
  return settle(markdown, proposals, want, ctx);
}

/** The marker of the item after one written with `marker`: the same
 *  bullet, the next number, an empty box. */
function nextMarker(marker: string): string {
  const m = /^([ \t]*)(?:([-*+])|(\d+)([.)]))([ \t]+)(\[[ xX]\][ \t]*)?/.exec(marker);
  if (!m) return marker;
  const bullet = m[2] ?? `${Number(m[3]) + 1}${m[4]}`;
  return `${m[1]}${bullet}${m[5]}${m[6] ? '[ ] ' : ''}`;
}

/** The numbers of the items after `index` at its depth, each one more. */
function renumber(r: Read, index: number): TextEdit[] {
  const b = r.blocks[index]!;
  const edits: TextEdit[] = [];
  if (b.listKind !== 'ordered') return edits;
  for (let x = index + 1; x < r.blocks.length; x++) {
    const nb = r.blocks[x]!;
    if (nb.type !== 'listItem' || (nb.depth ?? 1) < (b.depth ?? 1)) break;
    if ((nb.depth ?? 1) > (b.depth ?? 1) || nb.listKind !== 'ordered') continue;
    const m = /^([ \t]*)(\d+)/.exec(r.markdown.slice(nb.sourceStart, nb.sourceEnd));
    if (!m) break;
    const at = nb.sourceStart + m[1]!.length;
    edits.push({ start: at, end: at + m[2]!.length, text: String(Number(m[2]) + 1) });
  }
  return edits;
}

/** A new line inside a listing, indented as the line it leaves. */
function codeLine(markdown: string, b: ContentBlock, offset: number, ctx: Ctx): Step | null {
  const at = clamp(offset, contentStart(markdown, b), contentEnd(markdown, b));
  const indent = /^[ \t]*/.exec(markdown.slice(lineStart(markdown, at), at))![0];
  return settle(markdown, [{ edits: [insertion(at, '\n' + indent)], caret: { at, bias: 'after', affinity: 'downstream' } }], null, ctx);
}

/** The caret at the start of block `index` in the text after. */
const atBlock = (index: number) => (after: Read) => (after.blocks[index] ? { offset: after.blocks[index]!.sourceStart, affinity: 'downstream' as const } : null);

/**
 * Enter. In a paragraph it cuts the paragraph in two (an empty one at
 * its end); in a list item it opens the next item, and an empty item
 * leaves the list; a heading keeps what is before the caret and a
 * paragraph takes the rest; a quotation is cut into two quotations, and
 * an empty one becomes a paragraph; an empty paragraph that ends a box
 * leaves the box; a listing gets a line; a poem's stanza gets a line of
 * verse (`verse.ts`).
 */
export function insertParagraph(markdown: string, offset: number, ctx: Ctx): Step | null {
  const r = read(markdown, ctx.parse);
  if (labelAt(r, offset)?.kind === 'bank') return null;
  const index = blockAt(r, offset, 'start');
  const b = r.blocks[index];
  if (!b) {
    const at = clamp(offset, 0, markdown.length);
    return settle(markdown, [{ edits: [insertion(at, '\n\n')], caret: { at, bias: 'after', affinity: 'downstream' } }], null, ctx);
  }
  if (b.type === 'code') return codeLine(markdown, b, offset, ctx);
  if (isStanza(b)) return verseEnter(r, index, offset, ctx);
  const m = inlineOf(markdown, b);
  const n = m.start.length;
  const count = r.blocks.length + 1;
  if (n === 0) {
    if (b.type === 'listItem' || b.type === 'blockquote') return toParagraph(r, index, ctx);
    if (r.blocks[index + 1]?.type === 'containerEnd') return leaveBox(r, index, ctx);
    const want: Want = { count, blocks: [{ index, type: 'paragraph', text: '' }, { index: index + 1, type: 'paragraph', text: '' }] };
    return settle(markdown, [2, 3, 4, 1].map((k) => ({ edits: [insertion(b.sourceStart, '\n'.repeat(k))], place: atBlock(index + 1) })), want, ctx);
  }
  const cut = cutAt(m, plainIndex(b, offset));
  const i = cut.index;
  // Spaces that would open the new block are indentation there: they go.
  let skip = 0;
  if (!cut.open && m.start[i] === cut.at) {
    while (i + skip < n && /[ \t]/.test(b.text[i + skip]!) && m.end[i + skip]! - m.start[i + skip]! === 1 && (i + skip + 1 === n || m.start[i + skip + 1] === m.end[i + skip])) skip++;
  }
  // Nothing but spaces after the caret: they stay where they are, at
  // the end of the block, and the new one opens empty.
  const atEnd = i + skip === n;
  if (atEnd) skip = 0;
  const rest = skip ? m.end[i + skip - 1]! : cut.at;
  const head = b.text.slice(0, i);
  const tail = atEnd ? '' : b.text.slice(i + skip);
  const second = atTextStart(index + 1);
  if (b.type === 'heading') {
    const end = lineEnd(markdown, b.sourceEnd);
    if (i === 0) {
      const want: Want = { count, blocks: [{ index, type: 'paragraph', text: '' }, { index: index + 1, type: 'heading', text: b.text }] };
      return settle(markdown, [2, 3, 4].map((k) => ({ edits: [insertion(b.sourceStart, '\n'.repeat(k))], place: second })), want, ctx);
    }
    if (!tail) {
      const want: Want = { count, blocks: [{ index, type: 'heading', text: b.text }, { index: index + 1, type: 'paragraph', text: '' }] };
      return settle(markdown, [2, 3, 4, 1].map((k) => ({ edits: [insertion(end, '\n'.repeat(k))], place: atBlock(index + 1) })), want, ctx);
    }
    // What is after the caret becomes a paragraph under the heading.
    const want: Want = { count, blocks: [{ index, type: 'heading', text: head }, { index: index + 1, type: 'paragraph', text: tail, anchor: end }] };
    const moved = cut.open + markdown.slice(rest, m.to);
    return settle(markdown, [{ edits: [{ start: cut.at, end: m.to, text: cut.close }, insertion(end, '\n\n' + moved)], place: second }], want, ctx);
  }
  if (b.type === 'listItem') {
    const want: Want = { count, blocks: [{ index, type: 'listItem', text: head }, { index: index + 1, type: 'listItem', text: tail }] };
    const marker = nextMarker(markerOf(markdown, b));
    return settle(markdown, [{ edits: [{ start: cut.at, end: rest, text: `${cut.close}\n${marker}${cut.open}` }, ...renumber(r, index)], place: second }], want, ctx);
  }
  if (b.type === 'blockquote') {
    const want: Want = { count, blocks: [{ index, type: 'blockquote', text: head }, { index: index + 1, type: 'blockquote', text: tail }] };
    return settle(markdown, [{ edits: [{ start: cut.at, end: rest, text: `${cut.close}\n\n> ${cut.open}` }], place: second }], want, ctx);
  }
  if (!tail) {
    const want: Want = { count, blocks: [{ index, type: 'paragraph', text: b.text }, { index: index + 1, type: 'paragraph', text: '' }] };
    return settle(markdown, [2, 3, 4, 1].map((k) => ({ edits: [insertion(m.to, '\n'.repeat(k))], place: atBlock(index + 1) })), want, ctx);
  }
  const want: Want = { count, blocks: [{ index, type: 'paragraph', text: head, anchor: b.sourceStart }, { index: index + 1, type: 'paragraph', text: tail, anchor: cut.at }] };
  return settle(markdown, [2, 3, 4].map((k) => ({ edits: [{ start: cut.at, end: rest, text: cut.close + '\n'.repeat(k) + cut.open }], place: second })), want, ctx);
}

/**
 * A line break that stays in the block (Shift + Enter): a backslash at
 * the line's end in a paragraph or a quotation, two backslashes and a
 * space in a heading or a list item (which are one line of the file), a
 * line in a listing, a line of verse in a poem.
 */
export function insertLineBreak(markdown: string, offset: number, ctx: Ctx): Step | null {
  const r = read(markdown, ctx.parse);
  if (labelAt(r, offset)?.kind === 'bank') return null;
  const index = blockAt(r, offset, 'start');
  const b = r.blocks[index];
  if (!b) return null;
  if (b.type === 'code') return codeLine(markdown, b, offset, ctx);
  if (isStanza(b)) return verseEnter(r, index, offset, ctx, true);
  const m = inlineOf(markdown, b);
  const { at } = typingPlace(m, offset);
  // After two backslashes a space ends the break: what follows it, a
  // space included, is the text of the line the break opens (#1809).
  const text = b.type === 'paragraph' ? '\\\n' : b.type === 'blockquote' ? '\\\n> ' : '\\\\ ';
  const want: Want = { count: r.blocks.length, blocks: [{ index, type: b.type, anchor: at }] };
  return settle(markdown, [{ edits: [insertion(at, text)], caret: { at, bias: 'after', affinity: 'downstream' } }], want, ctx);
}
