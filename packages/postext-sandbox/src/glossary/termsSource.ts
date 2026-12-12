// Where each entry of a chapter's `:::terms` blocks is written (#1990), so
// that one entry can be replaced, removed or added and every other byte of
// the block stays as the author wrote it.

import { termsBlocksOf } from 'postext';
import { DEFAULT_TERMS_STYLE, type TermsStyle } from './termsYaml.js';

/** One entry's lines in a chapter: `from` the start of its first line,
 *  `to` the end of its last non-blank line (before the newline). */
export interface EntrySpan {
  id: string;
  from: number;
  to: number;
  /** The indent of its fields, when it has a field on a line of its own. */
  fieldIndent?: string;
}

/** A `:::terms` block of a chapter, with its entries. */
export interface TermsBlockSource {
  /** The start of the `:::terms` line and the end of the closing fence. */
  from: number;
  to: number;
  /** The body: from after the opening line to the start of the closing
   *  fence (the end of the text when the block is not closed). */
  bodyFrom: number;
  bodyTo: number;
  closed: boolean;
  style: TermsStyle;
  entries: EntrySpan[];
}

const unquote = (raw: string): string => {
  const s = raw.trim();
  if (s.length >= 2 && s.startsWith('"') && s.endsWith('"')) {
    try { return JSON.parse(s) as string; } catch { return s.slice(1, -1); }
  }
  if (s.length >= 2 && s.startsWith("'") && s.endsWith("'")) return s.slice(1, -1).replace(/''/g, "'");
  return s;
};

const MAP_KEY_RE = /^(\s*)("(?:[^"\\]|\\.)*"|'(?:[^']|'')*'|[^\s#'"-][^:#]*?|-[^\s:#][^:#]*?)\s*:(?:\s|$)/;
const LIST_ITEM_RE = /^(\s*)-(?:\s|$)/;
const ID_FIELD_RE = /^\s*(?:-\s+)?id\s*:\s*(.*?)\s*(?:\s#.*)?$/;

interface Line { start: number; end: number; text: string }

function linesOf(text: string, from: number, to: number): Line[] {
  const out: Line[] = [];
  let at = from;
  while (at < to) {
    const nl = text.indexOf('\n', at);
    const end = nl === -1 || nl > to ? to : nl;
    out.push({ start: at, end, text: text.slice(at, end) });
    at = end + 1;
  }
  return out;
}

const isBlank = (l: Line) => l.text.trim() === '';
const isComment = (l: Line) => l.text.trim().startsWith('#');
const indentOf = (l: Line) => /^\s*/.exec(l.text)![0];

/** The entries of one body and how it writes them. */
function readBody(markdown: string, bodyFrom: number, bodyTo: number): { style: TermsStyle; entries: EntrySpan[] } {
  const lines = linesOf(markdown, bodyFrom, bodyTo);
  const first = lines.find((l) => !isBlank(l) && !isComment(l));
  if (!first) return { style: DEFAULT_TERMS_STYLE, entries: [] };
  const entryIndent = indentOf(first);
  const form: TermsStyle['form'] = LIST_ITEM_RE.test(first.text) ? 'list' : 'map';
  // Lines that open an entry: at the entries' indent, not blank or a comment.
  const opens = lines.flatMap((l, i) => (!isBlank(l) && !isComment(l) && indentOf(l) === entryIndent ? [i] : []));
  const entries: EntrySpan[] = [];
  let blankBetween = false;
  let fieldIndent: string | undefined;
  let prevLast = -1;
  for (let k = 0; k < opens.length; k++) {
    const start = opens[k]!;
    const next = k + 1 < opens.length ? opens[k + 1]! : lines.length;
    let last = next - 1;
    while (last > start && (isBlank(lines[last]!) || isComment(lines[last]!))) last--;
    if (prevLast >= 0 && lines.slice(prevLast + 1, start).some(isBlank)) blankBetween = true;
    prevLast = last;
    const own = lines.slice(start, last + 1);
    const field = own.slice(1).find((l) => !isBlank(l) && !isComment(l));
    const ownIndent = field ? indentOf(field) : undefined;
    if (fieldIndent === undefined) fieldIndent = ownIndent;
    let id: string | undefined;
    if (form === 'map') {
      const m = MAP_KEY_RE.exec(own[0]!.text);
      if (m) id = unquote(m[2]!);
    } else {
      for (const l of own) {
        const m = ID_FIELD_RE.exec(l.text);
        if (m && m[1] !== '') { id = unquote(m[1]!); break; }
      }
    }
    if (id !== undefined && id !== '') entries.push({ id, from: own[0]!.start, to: own[own.length - 1]!.end, ...(ownIndent !== undefined ? { fieldIndent: ownIndent } : {}) });
  }
  return { style: { form, entryIndent, fieldIndent: fieldIndent ?? `${entryIndent}  `, blankBetween }, entries };
}

/** Every `:::terms` block of a chapter's text, with its entries. */
export function termsSourcesOf(markdown: string): TermsBlockSource[] {
  return termsBlocksOf(markdown).map((block) => {
    const nl = markdown.indexOf('\n', block.sourceStart);
    const bodyFrom = nl === -1 || nl >= block.sourceEnd ? block.sourceEnd : nl + 1;
    const bodyTo = bodyFrom + block.body.length;
    // A closed block ends with its fence line, after the body.
    const isClosed = bodyTo < block.sourceEnd;
    const { style, entries } = readBody(markdown, bodyFrom, bodyTo);
    return { from: block.sourceStart, to: block.sourceEnd, bodyFrom, bodyTo, closed: isClosed, style, entries };
  });
}

/** Where `id` is written in `markdown`: its block and its lines. */
export function findEntrySpan(markdown: string, id: string): { block: TermsBlockSource; span: EntrySpan } | null {
  for (const block of termsSourcesOf(markdown)) {
    const span = block.entries.find((e) => e.id === id);
    if (span) return { block, span };
  }
  return null;
}

/** The range that takes an entry's lines out whole: through the newline
 *  after it, and the blank line before it when entries are kept apart by
 *  one (so the block keeps its rhythm). */
export function entryRemovalRange(markdown: string, block: TermsBlockSource, span: EntrySpan): { from: number; to: number } {
  let to = span.to;
  if (markdown[to] === '\n') to += 1;
  let from = span.from;
  if (block.style.blankBetween) {
    // The blank lines between this entry and what comes before it.
    let back = from;
    while (back > block.bodyFrom) {
      const prevStart = markdown.lastIndexOf('\n', back - 2) + 1;
      if (markdown.slice(prevStart, back - 1).trim() !== '') break;
      back = prevStart;
    }
    if (back < from) from = back;
    else {
      // The first entry: the blank lines after it go instead.
      while (to < block.bodyTo) {
        const nl = markdown.indexOf('\n', to);
        const end = nl === -1 ? markdown.length : nl;
        if (markdown.slice(to, end).trim() !== '') break;
        to = nl === -1 ? end : nl + 1;
      }
    }
  }
  return { from, to };
}
