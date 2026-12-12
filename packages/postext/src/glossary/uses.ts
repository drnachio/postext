// The uses of a glossary in the text (#1961): `:gls{id}` and its variants,
// rewritten before the parser reads the text into the words they print —
// an abbreviation's long and short forms on its first use, the short form
// after — with an invisible index mark that records the page of each use
// for the list's back-references.
//
//   :gls{pdfua}            PDF for Universal Accessibility (PDF/UA), then PDF/UA
//   :Gls{kerning}          the term with a capital (a sentence's start)
//   :glspl{pdf} :Glspl{…}  plural
//   :gls{pdfua short}      a form of its own: short, long, full, term
//   :gls[the standard]{pdfua}  words of the author's, linked to the entry

import { Emitter } from '../parse/blockParser/textEmitter.js';
import type { GlossaryEntry, GlossaryCarry, ResolvedGlossaryConfig } from '../types/structure/glossary.js';
import { entriesOfMarkdown, entryKind, mergeEntries } from './entries.js';
import { glossUseTitle } from './mark.js';
import { stripInlineFormatting } from '../parse/inlineFormatting/parse.js';
import { marginFootnoteLabel, marginNoteMarkdown, marginUseKey } from './margin/definition.js';

/** The index the uses' marks go to: the list reads their pages from it. */
export const GLOSSARY_INDEX = 'postext-glossary';
/** The anchor of an entry in a printed list, which uses link to. */
export const glossaryAnchorId = (id: string): string => `gls-${id}`;

/** What a parse is given to read the uses of a document. */
export interface GlossaryParseContext {
  config: Pick<ResolvedGlossaryConfig, 'firstUse' | 'link'>;
  carry?: GlossaryCarry;
}

export interface GlossaryUseIssue {
  problem: 'undefined';
  id: string;
  sourceStart: number;
  sourceEnd: number;
}

export interface GlossaryUseResult {
  text: string;
  toOriginal: (offset: number) => number;
  issues: GlossaryUseIssue[];
  /** The entries first used in this text (scope `book`), in order. */
  firstUsed: string[];
  /** Every entry used, in order of first use. */
  used: string[];
}

const USE_RE = /:(gls|Gls|glspl|Glspl)(?=[[{])/g;
const CODE_FENCE_RE = /^\s*(`{3,}|~{3,})/;
const TERMS_OPEN_RE = /^\s*:::\s*terms\b/;
const FENCE_CLOSE_RE = /^\s*:{3,}\s*$/;
const HEADING_RE = /^\s{0,3}(#{1,6})\s/;

/** Whether `text` may hold a use (a quick test before the pass runs). */
export function hasGlossaryUses(text: string): boolean {
  return text.includes(':gls') || text.includes(':Gls');
}

interface UseOptions {
  id: string;
  form?: 'short' | 'long' | 'full' | 'term' | 'symbol';
  plural: boolean;
  caseMode?: 'capitalize' | 'upper' | 'lower';
  link?: boolean;
}

/** `{pdfua short plural}`: the id first, then flags and `key=value`. */
function readOptions(body: string, name: string): UseOptions | undefined {
  const tokens = body.match(/[^\s=]+="[^"]*"|[^\s=]+='[^']*'|[^\s=]+=[^\s]+|[^\s]+/g) ?? [];
  const out: UseOptions = { id: '', plural: name === 'glspl' || name === 'Glspl' };
  if (name === 'Gls' || name === 'Glspl') out.caseMode = 'capitalize';
  for (const token of tokens) {
    const eq = token.indexOf('=');
    if (eq < 0) {
      if (out.id === '') { out.id = token.replace(/^#/, ''); continue; }
      if (token === 'plural') out.plural = true;
      else if (token === 'short' || token === 'long' || token === 'full' || token === 'term' || token === 'symbol') out.form = token;
      else if (token === 'cap' || token === 'capitalize') out.caseMode = 'capitalize';
      else if (token === 'upper' || token === 'lower') out.caseMode = token;
      else if (token === 'nolink') out.link = false;
      continue;
    }
    const key = token.slice(0, eq);
    const value = token.slice(eq + 1).replace(/^(["'])(.*)\1$/, '$2');
    if (key === 'id') out.id = value;
    else if (key === 'form' && ['short', 'long', 'full', 'term', 'symbol'].includes(value)) out.form = value as UseOptions['form'];
    else if (key === 'case' && ['capitalize', 'upper', 'lower'].includes(value)) out.caseMode = value as UseOptions['caseMode'];
    else if (key === 'plural') out.plural = value !== 'false';
    else if (key === 'link') out.link = value !== 'false' && value !== 'none';
  }
  return out.id === '' ? undefined : out;
}

const plural = (word: string | undefined, given: string | undefined): string | undefined =>
  given ?? (word === undefined ? undefined : `${word}s`);

/** An abbreviation's short and long forms as a use prints them, and the
 *  form it takes. */
function acronymForms(entry: GlossaryEntry, opts: Pick<UseOptions, 'form' | 'plural'>, first: boolean, firstForm: ResolvedGlossaryConfig['firstUse']['form']): { short: string; long: string; form: ResolvedGlossaryConfig['firstUse']['form'] } {
  const short = (opts.plural ? plural(entry.short, entry.shortPlural) : entry.short) ?? entry.id;
  const long = (opts.plural ? plural(entry.long, entry.longPlural) : entry.long) ?? short;
  const form = opts.form === 'full' ? 'long-short' : opts.form === 'long' ? 'long' : opts.form === 'short' ? 'short' : opts.form === 'term' ? 'long' : first ? firstForm : 'short';
  return { short, long, form };
}

/** The words a use prints, as inline Markdown. */
export function useText(entry: GlossaryEntry, opts: Pick<UseOptions, 'form' | 'plural'>, first: boolean, firstForm: ResolvedGlossaryConfig['firstUse']['form']): string {
  const kind = entryKind(entry);
  if (kind === 'symbol' && (opts.form === undefined || opts.form === 'symbol')) return entry.symbol ?? entry.term ?? entry.id;
  if (kind === 'acronym') {
    const { short, long, form } = acronymForms(entry, opts, first, firstForm);
    if (form === 'long-short') return long === short ? short : `${long} (${short})`;
    if (form === 'short-long') return long === short ? short : `${short} (${long})`;
    return form === 'long' ? long : short;
  }
  const term = entry.term ?? entry.long ?? entry.id;
  return (opts.plural ? plural(term, entry.plural ?? entry.longPlural) : term) ?? entry.id;
}

/** The title of a use's link saying what its words are (#1988): an
 *  abbreviation's short form with its expansion, a term's first use; none
 *  for any other use. */
function useMark(entry: GlossaryEntry, opts: UseOptions, own: string | undefined, first: boolean, live: boolean, firstForm: ResolvedGlossaryConfig['firstUse']['form']): string | undefined {
  if (own !== undefined) return undefined;
  const kind = entryKind(entry);
  if (kind === 'term') return first ? glossUseTitle('dfn', live) : undefined;
  if (kind !== 'acronym') return undefined;
  const { short, long, form } = acronymForms(entry, opts, first, firstForm);
  if (form !== 'short' || long === short) return undefined;
  return glossUseTitle('abbr', live, stripInlineFormatting(long));
}

/** The first letter of the text (past any opening marks) in upper case. */
function capitalize(text: string, mode: UseOptions['caseMode']): string {
  if (mode === 'upper') return text.toLocaleUpperCase();
  if (mode === 'lower') return text.toLocaleLowerCase();
  if (mode !== 'capitalize') return text;
  return text.replace(/\p{L}/u, (c) => c.toLocaleUpperCase());
}


/**
 * The text with its glossary uses written out, or undefined when it has
 * none (and no `:::terms` block). Entries come from the `carry` (the book's)
 * and the text's own `:::terms` blocks.
 */
export function applyGlossaryUses(markdown: string, ctx: GlossaryParseContext): GlossaryUseResult | undefined {
  if (!hasGlossaryUses(markdown)) return undefined;
  const entries = mergeEntries(ctx.carry?.entries, entriesOfMarkdown(markdown));
  const byId = new Map(entries.map((e) => [e.id, e]));
  const { firstUse, link } = ctx.config;
  const seenBook = new Set(firstUse.scope === 'book' ? ctx.carry?.used ?? [] : []);
  let seen = new Set(seenBook);
  const firstUsed: string[] = [];
  const used: string[] = [];
  const usedSet = new Set<string>();
  const issues: GlossaryUseIssue[] = [];
  // The uses whose margin definition fell back to a footnote (#1989), by
  // each entry's count of uses, and the notes they call.
  const footnoted = new Set(ctx.carry?.marginFootnotes ?? []);
  const useCount = new Map<string, number>();
  const notes: string[] = [];
  const out = new Emitter(markdown.length).bind(markdown);
  let copied = 0;
  let at = 0;
  let code: string | undefined;
  let terms = false;
  while (at < markdown.length) {
    const nl = markdown.indexOf('\n', at);
    const end = nl === -1 ? markdown.length : nl + 1;
    const line = markdown.slice(at, end);
    if (code) {
      if (line.trimStart().startsWith(code)) code = undefined;
    } else if (terms) {
      if (FENCE_CLOSE_RE.test(line)) terms = false;
    } else {
      const fence = CODE_FENCE_RE.exec(line);
      if (fence) code = fence[1]![0]!.repeat(fence[1]!.length);
      else if (TERMS_OPEN_RE.test(line)) terms = true;
      else {
        const heading = HEADING_RE.exec(line);
        // A chapter opens at each level-1 heading.
        if (heading && heading[1] === '#' && firstUse.scope === 'chapter') seen = new Set();
        copied = readLine(at, end, !!heading);
      }
    }
    at = end;
  }
  out.copy(copied, markdown.length);
  if (notes.length > 0) out.insert(`\n\n${notes.join('\n\n')}\n`, markdown.length);
  return { text: out.text, toOriginal: out.toOriginal(), issues, firstUsed, used };

  /** The uses of one line (`inHeading`: printed as later uses, unmarked). */
  function readLine(start: number, end: number, inHeading: boolean): number {
    let k = start;
    // Brackets open before a use: one inside a link's text is not marked
    // as a link of its own (#1988).
    let depth = 0;
    while (k < end) {
      const c = markdown[k];
      if (c === '\\') { k += 2; continue; }
      if (c === '[') depth++;
      else if (c === ']') depth = Math.max(0, depth - 1);
      if (c === '`') {
        let ticks = 1;
        while (markdown[k + ticks] === '`') ticks++;
        const close = markdown.indexOf('`'.repeat(ticks), k + ticks);
        k = close < 0 || close >= end ? k + ticks : close + ticks;
        continue;
      }
      if (c !== ':' || markdown[k - 1] === ':' || markdown[k - 1] === '\\') { k++; continue; }
      USE_RE.lastIndex = k;
      const m = USE_RE.exec(markdown);
      if (!m || m.index !== k) { k++; continue; }
      let p = k + m[0].length;
      let own: string | undefined;
      if (markdown[p] === '[') {
        const close = markdown.indexOf(']', p + 1);
        if (close < 0 || close >= end) { k = p; continue; }
        own = markdown.slice(p + 1, close);
        p = close + 1;
      }
      if (markdown[p] !== '{') { k = p; continue; }
      const close = markdown.indexOf('}', p + 1);
      if (close < 0 || close >= end) { k = p; continue; }
      const opts = readOptions(markdown.slice(p + 1, close), m[1]!);
      if (!opts) { k = close + 1; continue; }
      copied = writeUse(copied, k, close + 1, opts, own, inHeading, depth > 0);
      k = close + 1;
    }
    return copied;
  }

  /** A use counted as its index mark is (every use outside a heading):
   *  the footnote its margin definition fell back to, when it did. */
  function footnoteUse(entry: GlossaryEntry, at: number): void {
    const n = (useCount.get(entry.id) ?? 0) + 1;
    useCount.set(entry.id, n);
    if (footnoted.size === 0 || !footnoted.has(marginUseKey(entry.id, n))) return;
    const text = marginNoteMarkdown(entry, true);
    if (text === undefined) return;
    const label = marginFootnoteLabel(entry.id, n);
    out.insert(`[^${label}]`, at);
    notes.push(`[^${label}]: ${text}`);
  }

  function writeUse(from: number, start: number, end: number, opts: UseOptions, own: string | undefined, inHeading: boolean, inLink: boolean): number {
    out.copy(from, start);
    const entry = byId.get(opts.id);
    if (!entry) {
      issues.push({ problem: 'undefined', id: opts.id, sourceStart: start, sourceEnd: end });
      out.insert(own ?? opts.id, start);
      return end;
    }
    const first = !inHeading && own === undefined && firstUse.scope !== 'none' && !seen.has(entry.id);
    if (!inHeading && own === undefined) {
      if (!seen.has(entry.id)) {
        seen.add(entry.id);
        if (firstUse.scope === 'book' && !seenBook.has(entry.id)) firstUsed.push(entry.id);
      }
    }
    if (!usedSet.has(entry.id)) { usedSet.add(entry.id); used.push(entry.id); }
    let words = own ?? capitalize(useText(entry, opts, first, firstUse.form), opts.caseMode);
    if (first && firstUse.italic && entryKind(entry) === 'term') words = `*${words}*`;
    const linked = !inHeading && opts.link !== false && (opts.link === true || link === 'all' || (link === 'first' && (first || own !== undefined)));
    if (!inHeading) out.insert(`:index{term="${entry.id.replace(/["!]/g, '')}" index="${GLOSSARY_INDEX}"}`, start);
    // Words holding a bracket would end the link's text early: they print
    // unlinked and unmarked.
    const plain = /[[\]]/.test(words);
    const mark = inHeading || inLink || plain ? undefined : useMark(entry, opts, own, first, linked, firstUse.form);
    out.insert(!plain && (linked || mark) ? `[${words}](#${glossaryAnchorId(entry.id)}${mark ? ` ${mark}` : ''})` : words, start);
    if (!inHeading) footnoteUse(entry, start);
    return end;
  }
}
