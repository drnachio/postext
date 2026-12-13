// The entries of a glossary (#1961): read from the `:::terms` blocks of the
// Markdown, a YAML map keyed by id (or a list of entries with an `id`).

import matter from 'gray-matter';
import type { GlossaryEntry, GlossaryEntryKind } from '../types/structure/glossary.js';
import { stripInlineFormatting } from '../parse/inlineFormatting.js';

function refuseCode(): never {
  throw new Error('a JavaScript block is not run');
}

/** A `:::terms` block of the text: its body and where it is. */
export interface TermsBlock {
  body: string;
  sourceStart: number;
  sourceEnd: number;
}

/** Something a `:::terms` block could not give. */
export interface TermsIssue {
  problem: 'unreadable' | 'duplicate' | 'noId';
  id?: string;
  message?: string;
  sourceStart: number;
  sourceEnd: number;
}

const FENCE_OPEN_RE = /^:::\s*terms\s*(?:\{[^}]*\}\s*)?$/;
const FENCE_CLOSE_RE = /^:{3,}\s*$/;
const CODE_FENCE_RE = /^(`{3,}|~{3,})/;

/** The `:::terms` blocks of `markdown`, outside code fences. */
export function termsBlocksOf(markdown: string): TermsBlock[] {
  if (!markdown.includes(':::') || !/:::\s*terms/.test(markdown)) return [];
  const out: TermsBlock[] = [];
  let at = 0;
  let code: string | undefined;
  let open: { start: number; bodyStart: number } | undefined;
  while (at <= markdown.length) {
    const nl = markdown.indexOf('\n', at);
    const end = nl === -1 ? markdown.length : nl;
    const line = markdown.slice(at, end).trim();
    if (open) {
      if (FENCE_CLOSE_RE.test(line)) {
        out.push({ body: markdown.slice(open.bodyStart, at), sourceStart: open.start, sourceEnd: end });
        open = undefined;
      }
    } else if (code) {
      if (line.startsWith(code)) code = undefined;
    } else {
      const fence = CODE_FENCE_RE.exec(line);
      if (fence) code = fence[1]![0]!.repeat(fence[1]!.length);
      else if (FENCE_OPEN_RE.test(line)) open = { start: at, bodyStart: nl === -1 ? end : nl + 1 };
    }
    if (nl === -1) break;
    at = nl + 1;
  }
  if (open) out.push({ body: markdown.slice(open.bodyStart), sourceStart: open.start, sourceEnd: markdown.length });
  return out;
}

const STRING_KEYS = ['kind', 'term', 'plural', 'short', 'shortPlural', 'long', 'longPlural', 'symbol', 'unit', 'description', 'sort', 'list'] as const;

const asList = (value: unknown): string[] | undefined => {
  if (typeof value === 'string') return value.split(',').map((s) => s.trim()).filter((s) => s !== '');
  if (Array.isArray(value)) return value.map((v) => String(v).trim()).filter((s) => s !== '');
  return undefined;
};

/** One entry from its YAML value, or undefined when it holds nothing. */
export function normalizeEntry(id: string, raw: unknown): GlossaryEntry | undefined {
  const clean = id.trim();
  if (clean === '' || typeof raw !== 'object' || raw === null) return undefined;
  const src = raw as Record<string, unknown>;
  const entry: GlossaryEntry = { id: clean };
  for (const key of STRING_KEYS) {
    const value = src[key];
    if (typeof value === 'string' || typeof value === 'number') (entry as unknown as Record<string, string>)[key] = String(value);
  }
  if (entry.kind !== undefined && entry.kind !== 'term' && entry.kind !== 'acronym' && entry.kind !== 'symbol') delete entry.kind;
  const see = asList(src.see);
  if (see?.length) entry.see = see;
  const seeAlso = asList(src.seeAlso ?? src['see-also']);
  if (seeAlso?.length) entry.seeAlso = seeAlso;
  // Out of the unmarked-use check (#1991): `check: false` (or `no`).
  if (src.check === false || src.check === 'false' || src.check === 'no') entry.check = false;
  return entry;
}

/** The entries of one `:::terms` body, in the order written. */
export function entriesOfTerms(block: TermsBlock, issues?: TermsIssue[]): GlossaryEntry[] {
  const trimmed = block.body.trim();
  if (trimmed === '') return [];
  const at = { sourceStart: block.sourceStart, sourceEnd: block.sourceEnd };
  let data: unknown;
  try {
    // YAML only: a JavaScript engine is never run on the text.
    data = matter(`---\nterms:\n${block.body.replace(/^/gm, '  ')}\n---\n`, { engines: { js: refuseCode, javascript: refuseCode } }).data.terms;
  } catch (e) {
    issues?.push({ problem: 'unreadable', message: (e as Error).message.split('\n')[0], ...at });
    return [];
  }
  const out: GlossaryEntry[] = [];
  if (Array.isArray(data)) {
    for (const item of data) {
      const id = typeof item === 'object' && item !== null ? (item as { id?: unknown }).id : undefined;
      if (typeof id !== 'string' && typeof id !== 'number') {
        issues?.push({ problem: 'noId', ...at });
        continue;
      }
      const entry = normalizeEntry(String(id), item);
      if (entry) out.push(entry);
    }
  } else if (typeof data === 'object' && data !== null) {
    for (const [id, value] of Object.entries(data)) {
      const entry = normalizeEntry(id, value);
      if (entry) out.push(entry);
    }
  } else {
    issues?.push({ problem: 'unreadable', message: 'not a map of entries', ...at });
  }
  return out;
}

/** The entries `markdown` defines, a first definition of an id kept. */
export function entriesOfMarkdown(markdown: string, issues?: TermsIssue[]): GlossaryEntry[] {
  const out: GlossaryEntry[] = [];
  const seen = new Set<string>();
  for (const block of termsBlocksOf(markdown)) {
    for (const entry of entriesOfTerms(block, issues)) {
      if (seen.has(entry.id)) {
        issues?.push({ problem: 'duplicate', id: entry.id, sourceStart: block.sourceStart, sourceEnd: block.sourceEnd });
        continue;
      }
      seen.add(entry.id);
      out.push(entry);
    }
  }
  return out;
}

/** `later` added after `earlier`, an id already there kept. */
export function mergeEntries(earlier: readonly GlossaryEntry[] | undefined, later: readonly GlossaryEntry[]): GlossaryEntry[] {
  if (!earlier || earlier.length === 0) return [...later];
  if (later.length === 0) return [...earlier];
  const ids = new Set(earlier.map((e) => e.id));
  return [...earlier, ...later.filter((e) => !ids.has(e.id))];
}

export function entryKind(entry: GlossaryEntry): GlossaryEntryKind {
  if (entry.kind) return entry.kind;
  if (entry.short !== undefined) return 'acronym';
  if (entry.symbol !== undefined) return 'symbol';
  return 'term';
}

/** The list an entry prints in. */
export function entryList(entry: GlossaryEntry): string {
  if (entry.list) return entry.list;
  const kind = entryKind(entry);
  return kind === 'acronym' ? 'abbreviations' : kind === 'symbol' ? 'symbols' : 'main';
}

/** The entry's headword as written (inline Markdown). */
export function headwordOf(entry: GlossaryEntry): string {
  const kind = entryKind(entry);
  if (kind === 'acronym') return entry.short ?? entry.term ?? entry.id;
  if (kind === 'symbol') return entry.symbol ?? entry.term ?? entry.id;
  return entry.term ?? entry.id;
}

/** The key an entry sorts by: its `sort`, else its headword's text. */
export function sortKeyOf(entry: GlossaryEntry): string {
  return entry.sort ?? stripInlineFormatting(headwordOf(entry)).replace(/\$/g, '').trim();
}
