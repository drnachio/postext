// The text changes that add, change, remove and import glossary entries
// (#1990). Each touches the lines of the entries it is about and nothing
// else: the other entries of a block keep every byte, comments and quoting
// included. The panel and the tools dispatch the same plans.

import type { GlossaryEntry } from 'postext';
import type { TextChange } from '../book/textChanges.js';
import { bookGlossary, glossaryUsesOf, type GlossaryChapter } from './bookGlossary.js';
import { entryRemovalRange, findEntrySpan, termsSourcesOf, type EntrySpan, type TermsBlockSource } from './termsSource.js';
import { DEFAULT_TERMS_STYLE, cleanEntry, isValidEntryId, serializeEntry, serializeTermsBlock } from './termsYaml.js';

/** The changes to one chapter, on the text it holds now. */
export interface ChapterEdit {
  chapterId: string;
  changes: TextChange[];
  baseLength: number;
}

export type GlossaryRefusal = 'invalidId' | 'takenId' | 'notFound' | 'notEditable' | 'noChapter';

export type GlossaryPlan =
  | { ok: true; edits: ChapterEdit[]; chapterId: string; renamedUses: number }
  | { ok: false; reason: GlossaryRefusal };

/** Where the panel adds entries when none is chosen: the last chapter
 *  with a `:::terms` block, else the chapter on screen. */
export function defaultGlossaryChapter(chapters: readonly GlossaryChapter[], activeChapterId: string): string {
  for (let i = chapters.length - 1; i >= 0; i--) {
    if (termsSourcesOf(chapters[i]!.markdown).length > 0) return chapters[i]!.id;
  }
  return activeChapterId;
}

/** The change that adds `entries` to a chapter: at the end of its last
 *  `:::terms` block, in the way that block writes its entries, or in a new
 *  block at the end of the chapter. */
export function addEntriesChange(markdown: string, entries: readonly GlossaryEntry[]): TextChange | null {
  if (entries.length === 0) return null;
  const blocks = termsSourcesOf(markdown);
  const block = blocks[blocks.length - 1];
  if (!block) {
    const prefix = markdown === '' || markdown.endsWith('\n\n') ? '' : markdown.endsWith('\n') ? '\n' : '\n\n';
    return { from: markdown.length, to: markdown.length, insert: `${prefix}${serializeTermsBlock(entries, DEFAULT_TERMS_STYLE)}\n`, expect: '' };
  }
  const sep = block.style.blankBetween ? '\n\n' : '\n';
  // Written like the entry before it.
  const style = { ...block.style, fieldIndent: block.entries[block.entries.length - 1]?.fieldIndent ?? block.style.fieldIndent };
  const body = entries.map((e) => serializeEntry(e, style)).join(sep);
  const at = block.closed ? block.bodyTo : markdown.length;
  const lineStart = at === 0 || markdown[at - 1] === '\n';
  const lead = (lineStart ? '' : '\n') + (block.entries.length > 0 && block.style.blankBetween ? '\n' : '');
  return { from: at, to: at, insert: `${lead}${body}\n`, expect: '' };
}

/** The style an entry is rewritten in: its block's, with its own indent. */
const ownStyle = (block: TermsBlockSource, span: EntrySpan) => ({ ...block.style, fieldIndent: span.fieldIndent ?? block.style.fieldIndent });

function chapterOfId(chapters: readonly GlossaryChapter[], id: string) {
  for (const chapter of chapters) {
    const found = findEntrySpan(chapter.markdown, id);
    if (found) return { chapter, ...found };
  }
  return null;
}

/** Rewrite the uses of `from` to name `to`, in every chapter. */
function renameUses(chapters: readonly GlossaryChapter[], from: string, to: string): Map<string, TextChange[]> {
  const out = new Map<string, TextChange[]>();
  for (const chapter of chapters) {
    for (const use of glossaryUsesOf(chapter.markdown)) {
      if (use.id !== from) continue;
      const text = chapter.markdown.slice(use.from, use.to);
      const open = text.lastIndexOf('{') + 1;
      const lead = /^\s*#?/.exec(text.slice(open))![0].length;
      const start = use.from + open + lead;
      const list = out.get(chapter.id) ?? [];
      list.push({ from: start, to: start + from.length, insert: to, expect: from });
      out.set(chapter.id, list);
    }
  }
  return out;
}

function collect(chapters: readonly GlossaryChapter[], byChapter: Map<string, TextChange[]>): ChapterEdit[] {
  const out: ChapterEdit[] = [];
  for (const chapter of chapters) {
    const changes = byChapter.get(chapter.id);
    if (changes && changes.length > 0) out.push({ chapterId: chapter.id, changes, baseLength: chapter.markdown.length });
  }
  return out;
}

const push = (map: Map<string, TextChange[]>, chapterId: string, change: TextChange) => {
  const list = map.get(chapterId) ?? [];
  list.push(change);
  map.set(chapterId, list);
};

export interface SaveOptions {
  /** The id of the entry being changed; absent for a new entry. */
  originalId?: string;
  /** The chapter a new entry is added to. */
  chapterId?: string;
  /** A changed id also renames the uses in the text (default true). */
  renameUses?: boolean;
}

/** Add an entry, or change one (`originalId`) where it is written. */
export function planSaveEntry(chapters: readonly GlossaryChapter[], raw: GlossaryEntry, options: SaveOptions = {}): GlossaryPlan {
  const entry = cleanEntry(raw);
  if (!isValidEntryId(entry.id)) return { ok: false, reason: 'invalidId' };
  const known = new Set(bookGlossary(chapters).entries.map((e) => e.entry.id));
  const byChapter = new Map<string, TextChange[]>();
  let renamed = 0;
  if (options.originalId !== undefined) {
    if (!known.has(options.originalId)) return { ok: false, reason: 'notFound' };
    if (entry.id !== options.originalId && known.has(entry.id)) return { ok: false, reason: 'takenId' };
    const at = chapterOfId(chapters, options.originalId);
    if (!at) return { ok: false, reason: 'notEditable' };
    const text = at.chapter.markdown.slice(at.span.from, at.span.to);
    push(byChapter, at.chapter.id, { from: at.span.from, to: at.span.to, insert: serializeEntry(entry, ownStyle(at.block, at.span)), expect: text });
    if (entry.id !== options.originalId && options.renameUses !== false) {
      for (const [chapterId, changes] of renameUses(chapters, options.originalId, entry.id)) {
        for (const c of changes) push(byChapter, chapterId, c);
        renamed += changes.length;
      }
    }
    return { ok: true, edits: collect(chapters, byChapter), chapterId: at.chapter.id, renamedUses: renamed };
  }
  if (known.has(entry.id)) return { ok: false, reason: 'takenId' };
  const target = chapters.find((c) => c.id === options.chapterId);
  if (!target) return { ok: false, reason: 'noChapter' };
  const change = addEntriesChange(target.markdown, [entry]);
  if (change) push(byChapter, target.id, change);
  return { ok: true, edits: collect(chapters, byChapter), chapterId: target.id, renamedUses: 0 };
}

/** Take an entry out of the block that writes it. Its uses stay (they
 *  print the id and are reported, so nothing is lost silently). */
export function planDeleteEntry(chapters: readonly GlossaryChapter[], id: string): GlossaryPlan {
  const at = chapterOfId(chapters, id);
  if (!at) return { ok: false, reason: bookGlossary(chapters).entries.some((e) => e.entry.id === id) ? 'notEditable' : 'notFound' };
  const range = entryRemovalRange(at.chapter.markdown, at.block, at.span);
  const change: TextChange = { from: range.from, to: range.to, insert: '', expect: at.chapter.markdown.slice(range.from, range.to) };
  return { ok: true, edits: [{ chapterId: at.chapter.id, changes: [change], baseLength: at.chapter.markdown.length }], chapterId: at.chapter.id, renamedUses: 0 };
}

/** What an import does with one entry of the file. */
export type ImportStatus = 'add' | 'replace' | 'skip' | 'repeat' | 'invalid';

export interface ImportItem {
  entry: GlossaryEntry;
  status: ImportStatus;
  /** The chapter that already defines the id (a conflict). */
  existingChapter?: number;
}

export interface ImportPlan {
  items: ImportItem[];
  edits: ChapterEdit[];
  added: number;
  replaced: number;
  skipped: number;
}

/** Import `incoming` into `chapterId`: new ids are added to its last
 *  `:::terms` block (or a new one), ids the book has are left alone
 *  (`skip`) or written over where they stand (`replace`). An id repeated
 *  in the file counts once, as postext reads it. */
export function planImport(chapters: readonly GlossaryChapter[], incoming: readonly GlossaryEntry[], chapterId: string, conflict: 'skip' | 'replace'): ImportPlan {
  const book = bookGlossary(chapters);
  const known = new Map(book.entries.map((e) => [e.entry.id, e]));
  const seen = new Set<string>();
  const items: ImportItem[] = [];
  const adds: GlossaryEntry[] = [];
  const byChapter = new Map<string, TextChange[]>();
  for (const raw of incoming) {
    const entry = cleanEntry(raw);
    if (!isValidEntryId(entry.id)) { items.push({ entry, status: 'invalid' }); continue; }
    if (seen.has(entry.id)) { items.push({ entry, status: 'repeat' }); continue; }
    seen.add(entry.id);
    const existing = known.get(entry.id);
    if (!existing) {
      items.push({ entry, status: 'add' });
      adds.push(entry);
      continue;
    }
    const at = conflict === 'replace' ? chapterOfId(chapters, entry.id) : null;
    if (!at) { items.push({ entry, status: 'skip', existingChapter: existing.chapterIndex }); continue; }
    push(byChapter, at.chapter.id, { from: at.span.from, to: at.span.to, insert: serializeEntry(entry, ownStyle(at.block, at.span)), expect: at.chapter.markdown.slice(at.span.from, at.span.to) });
    items.push({ entry, status: 'replace', existingChapter: existing.chapterIndex });
  }
  const target = chapters.find((c) => c.id === chapterId);
  if (target && adds.length > 0) {
    const change = addEntriesChange(target.markdown, adds);
    if (change) push(byChapter, target.id, change);
  } else if (!target) {
    for (const item of items) if (item.status === 'add') item.status = 'skip';
  }
  const count = (s: ImportStatus) => items.filter((i) => i.status === s).length;
  return { items, edits: collect(chapters, byChapter), added: count('add'), replaced: count('replace'), skipped: count('skip') + count('repeat') + count('invalid') };
}
