/**
 * Keys in a poem set line by line (#1872). Each stanza of a `:::verse`
 * block is a paragraph block whose lines are lines of the file, and an
 * empty line of verse is a backslash alone on its line (#1868); a single
 * backslash that ends a line of text ends it, unprinted. Enter writes a
 * line feed and, on the side of it that would be left with no text, a
 * backslash; Backspace and Delete over a line's end take its backslash
 * and the indent of the line after with the line feed; a blank line
 * parts two stanzas.
 */
import type { ContentBlock } from 'postext';
import type { TextEdit } from 'postext/annotate';
import { lineEnd, lineStart, plainIndex, type Read } from './blocks.js';
import { settle, type Ctx, type Proposal, type Step, type Want } from './settle.js';
import { dropEmpty } from './shape.js';

/** Whether a block is a stanza of a poem set line by line. */
export const isStanza = (b: ContentBlock | undefined): boolean => !!b?.verse?.stanza;

/** Whether two blocks are stanzas of one poem. */
const samePoem = (a: ContentBlock | undefined, b: ContentBlock | undefined): boolean =>
  isStanza(a) && isStanza(b) && a!.verse!.stanza!.poem === b!.verse!.stanza!.poem;

/** A line of a poem in the file. */
interface VerseLine {
  start: number;
  /** Where its words start: past its indent and its step mark (`+ `). */
  text: number;
  /** Where its words end: at the backslash that ends it, or its end. */
  stop: number;
  /** A single backslash ends it, at `stop`. */
  backslash: boolean;
  /** The end of the line, before its line feed. */
  end: number;
}

/** The line of the poem `at` is on, read as the parser reads it. */
function verseLine(md: string, at: number): VerseLine {
  const start = lineStart(md, at);
  const end = lineEnd(md, at);
  const raw = md.slice(start, end);
  let p = 0;
  while (raw[p] === ' ' || raw[p] === '\t' || raw[p] === '　') p++;
  if (raw[p] === '+' && (raw[p + 1] === ' ' || raw[p + 1] === '\t')) {
    p++;
    while (raw[p] === ' ' || raw[p] === '\t') p++;
  }
  const last = raw.trimEnd().length - 1;
  const backslash = last >= p && raw[last] === '\\' && raw[last - 1] !== '\\';
  return { start, text: start + p, stop: backslash ? start + last : end, backslash, end };
}

const isEmpty = (md: string, line: VerseLine) => line.backslash && md.slice(line.text, line.stop).trim() === '';

/** A place on the last line of stanza `b`. Its range's end is no such
 *  place: the last stanza of a poem ends with the poem's closing fence
 *  (#1875). An empty last line stands where its text ends, at its
 *  backslash (`breakEnd`). */
function lastLineAt(b: ContentBlock): number {
  const n = b.text.length;
  return n === 0 || b.text[n - 1] === '\n' ? b.breakEnd ?? b.sourceEnd : b.sourceMap[n - 1]!;
}

/** The line of stanza `b` that the caret at `offset` stands on. */
function lineOfCaret(md: string, b: ContentBlock, offset: number): VerseLine {
  const i = plainIndex(b, offset);
  return verseLine(md, i < b.sourceMap.length ? b.sourceMap[i]! : lastLineAt(b));
}

/** The closing fence of the poem after `from`, past blank lines: its
 *  line's start and end. Null when the poem is not closed there. */
function closingFence(md: string, from: number): { start: number; end: number } | null {
  let at = from;
  while (at < md.length) {
    const start = at + 1;
    const end = lineEnd(md, start);
    const line = md.slice(start, end).trim();
    if (line === ':::') return { start, end };
    if (line !== '') return null;
    at = end;
  }
  return null;
}

/**
 * Enter on the empty line that alone makes the poem's last stanza: the
 * stanza goes and an empty paragraph stands after the poem. When it is
 * the poem's only stanza, the poem goes and the empty paragraph takes its
 * place.
 */
function leavePoem(r: Read, index: number, line: VerseLine, ctx: Ctx): Step | null {
  const md = r.markdown;
  const b = r.blocks[index]!;
  const fence = closingFence(md, line.end);
  if (!fence) return null;
  const want: Want = { count: r.blocks.length, blocks: [{ index, type: 'paragraph', text: '' }], reads: (after) => !after.blocks[index]?.verse };
  const place = (after: Read) => (after.blocks[index] ? { offset: after.blocks[index]!.sourceStart, affinity: 'downstream' as const } : null);
  const prev = r.blocks[index - 1];
  let proposals: Proposal[];
  if (samePoem(prev, b)) {
    const from = lineEnd(md, lastLineAt(prev!));
    proposals = [2, 3, 4, 1].map((feeds) => ({
      edits: [
        { start: from, end: fence.start, text: '\n' },
        { start: fence.end, end: fence.end, text: '\n'.repeat(feeds) },
      ],
      place,
    }));
  } else {
    const start = lineStart(md, b.sourceStart);
    proposals = ['', '\n', '\n\n', '\n\n\n'].map((text) => ({ edits: [{ start, end: fence.end, text }], place }));
  }
  return settle(md, proposals, want, ctx, true);
}

/**
 * Enter in a stanza (`lineBreak`: Shift + Enter, which only writes the
 * line). A line feed at the caret, with a backslash before it when no
 * text stands before the caret on its line (the line feed then goes at
 * the line's start, which keeps its indent and its step), and a backslash
 * after it when nothing stands after the caret on its line. Enter on the
 * empty last line of a stanza starts the next stanza with it; on the
 * empty line that alone makes the poem's last stanza it leaves the poem.
 */
export function verseEnter(r: Read, index: number, offset: number, ctx: Ctx, lineBreak = false): Step | null {
  const md = r.markdown;
  const b = r.blocks[index]!;
  const stanza = b.verse!.stanza!;
  const line = lineOfCaret(md, b, offset);
  const at = Math.max(line.text, Math.min(line.stop, offset));
  if (!lineBreak && isEmpty(md, line) && verseLine(md, lastLineAt(b)).start === line.start) {
    if (stanza.lines.length > 1) {
      // A blank line before it: the empty line opens the next stanza.
      const want: Want = { count: r.blocks.length + 1, blocks: [{ index, type: 'paragraph', text: b.text.slice(0, -1) }, { index: index + 1, type: 'paragraph', text: '' }] };
      return settle(md, [{ edits: [{ start: line.start, end: line.start, text: '\n' }], caret: { at: line.stop, bias: 'after', affinity: 'downstream' } }], want, ctx);
    }
    if (stanza.last) {
      const left = leavePoem(r, index, line, ctx);
      if (left) return left;
    }
  }
  const before = md.slice(line.text, at).trim() !== '';
  let edit: TextEdit;
  let escaped: TextEdit | null = null;
  let proposal: Pick<Proposal, 'caret' | 'place'>;
  if (!before) {
    edit = { start: line.start, end: line.start, text: '\\\n' };
    proposal = { caret: { at, bias: 'after', affinity: 'downstream' } };
  } else if (md.slice(at, line.stop).trim() === '') {
    // Spaces typed at the line's end stay there.
    edit = { start: line.stop, end: line.stop, text: line.backslash ? '\n' : '\n\\' };
    proposal = { place: () => ({ offset: line.stop + 1, affinity: 'downstream' }) };
  } else {
    // The spaces after the caret would be the new line's indent: they go.
    let to = at;
    while (md[to] === ' ' || md[to] === '\t') to++;
    edit = { start: at, end: to, text: '\n' };
    // A plus sign and a space would open a stepped line.
    if (md[to] === '+' && (md[to + 1] === ' ' || md[to + 1] === '\t')) escaped = { ...edit, text: '\n\\' };
    proposal = { place: () => ({ offset: at + 1, affinity: 'downstream' }) };
  }
  const i = plainIndex(b, edit.start);
  const j = plainIndex(b, edit.end);
  const want: Want = { count: r.blocks.length, blocks: [{ index, type: 'paragraph', text: b.text.slice(0, i) + '\n' + b.text.slice(j) }] };
  const proposals: Proposal[] = [{ edits: [edit], ...proposal }];
  if (escaped) proposals.unshift({ edits: [escaped], ...proposal });
  return settle(md, proposals, want, ctx);
}

/**
 * Backspace or Delete over the line feed of character `s` of stanza
 * `index`: an empty line on either side goes whole; otherwise the two
 * lines join, and the backslash that ended the first and the indent and
 * step of the second go with the line feed.
 */
function joinLines(r: Read, index: number, s: number, ctx: Ctx): Step | null {
  const md = r.markdown;
  const b = r.blocks[index]!;
  const a = verseLine(md, b.sourceMap[s]!);
  const c = verseLine(md, a.end + 1);
  let edit: TextEdit;
  let caret: Proposal['caret'];
  if (isEmpty(md, c)) {
    edit = { start: a.end, end: c.end, text: '' };
    caret = { at: a.stop, bias: 'before', affinity: 'upstream' };
  } else if (isEmpty(md, a)) {
    edit = { start: a.start, end: c.start, text: '' };
    caret = { at: c.text, bias: 'after', affinity: 'downstream' };
  } else {
    edit = { start: a.stop, end: c.text, text: '' };
    caret = { at: a.stop, bias: 'before', affinity: 'upstream' };
  }
  const want: Want = { count: r.blocks.length, blocks: [{ index, type: 'paragraph', text: b.text.slice(0, s) + b.text.slice(s + 1) }] };
  return settle(md, [{ edits: [edit], caret }], want, ctx);
}

/** Stanza `index + 1` joins stanza `index`: the blank lines between them
 *  go, and their lines stay as they are. */
function joinStanzas(r: Read, index: number, backward: boolean, ctx: Ctx): Step | null {
  const md = r.markdown;
  const a = r.blocks[index]!;
  const b = r.blocks[index + 1]!;
  const from = lineEnd(md, lastLineAt(a));
  const first = verseLine(md, b.sourceMap[0] ?? b.breakEnd ?? b.sourceEnd);
  const caret: Proposal['caret'] = backward ? { at: first.text, bias: 'after', affinity: 'downstream' } : { at: verseLine(md, lastLineAt(a)).stop, bias: 'before', affinity: 'upstream' };
  const want: Want = { count: r.blocks.length - 1, blocks: [{ index, type: 'paragraph', text: `${a.text}\n${b.text}` }] };
  return settle(md, [{ edits: [{ start: from, end: first.start, text: '\n' }], caret }], want, ctx);
}

/**
 * A delete that takes no text but a line's end, at character `i` of
 * block `index` (or between blocks `index` and `index + 1`, `i` past the
 * first's text). Undefined when no poem is concerned; null when the
 * delete does nothing: the fences of a poem stay, and no text goes into
 * it or out of it.
 */
export function verseRemove(r: Read, index: number, i: number, backward: boolean, ctx: Ctx): Step | null | undefined {
  const b = r.blocks[index];
  if (!b) return undefined;
  if (backward && i === 0) {
    const prev = r.blocks[index - 1];
    if (samePoem(prev, b)) return joinStanzas(r, index - 1, true, ctx);
    if (isStanza(b)) return null;
    if (isStanza(prev)) {
      if (b.text !== '') return null;
      // The caret goes to the end of the poem's last line.
      const step = dropEmpty(r, index, ctx);
      return step && { ...step, caret: verseLine(r.markdown, lastLineAt(prev)).stop, affinity: 'upstream' };
    }
    return undefined;
  }
  if (!backward && i >= b.text.length) {
    const next = r.blocks[index + 1];
    if (samePoem(b, next)) return joinStanzas(r, index, false, ctx);
    if (isStanza(b) || isStanza(next)) return null;
    return undefined;
  }
  if (!isStanza(b)) return undefined;
  const s = backward ? i - 1 : i;
  if (b.text[s] === '\n') return joinLines(r, index, s, ctx);
  return undefined;
}
