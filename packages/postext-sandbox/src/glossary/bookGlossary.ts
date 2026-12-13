// The glossary of a whole book (#1990): every entry its chapters define,
// where it is written and where the text uses it, for the Glossary panel
// and the tools.

import { entriesOfMarkdown, entryKind, headwordOf, type GlossaryEntry, type GlossaryEntryKind } from 'postext';
import { findEntrySpan, type EntrySpan } from './termsSource.js';

/** A chapter as the glossary reads it. */
export interface GlossaryChapter {
  id: string;
  title: string;
  markdown: string;
}

/** One use of an entry: `:gls{id}` and its variants. */
export interface GlossaryUse {
  id: string;
  from: number;
  to: number;
}

/** The uses of one entry in one chapter. */
export interface ChapterUses {
  chapterId: string;
  chapterIndex: number;
  count: number;
  /** The first use, to jump to. */
  first: { from: number; to: number };
}

export interface BookGlossaryEntry {
  entry: GlossaryEntry;
  kind: GlossaryEntryKind;
  headword: string;
  /** The chapter that defines it (the first, when two do). */
  chapterId: string;
  chapterIndex: number;
  /** Its lines in that chapter, when the panel can find them. */
  span: EntrySpan | null;
  uses: ChapterUses[];
  useCount: number;
  /** Other chapters that define the same id again (only the first counts). */
  redefinedIn: number[];
}

export interface BookGlossary {
  entries: BookGlossaryEntry[];
  /** Ids used in the text that no entry defines. */
  undefinedIds: string[];
}

const USE_RE = /:(?:gls|Gls|glspl|Glspl)(?:\[[^\]\n]*\])?\{([^}\n]*)\}/g;
const FENCE_RE = /^\s*(`{3,}|~{3,})/;
const TERMS_OPEN_RE = /^\s*:::\s*terms\b/;
const FENCE_CLOSE_RE = /^\s*:{3,}\s*$/;

/** The uses in a chapter's text, outside code and `:::terms` blocks. */
export function glossaryUsesOf(markdown: string): GlossaryUse[] {
  if (!markdown.includes(':gls') && !markdown.includes(':Gls')) return [];
  const out: GlossaryUse[] = [];
  let code: string | null = null;
  let inTerms = false;
  let at = 0;
  while (at <= markdown.length) {
    const nl = markdown.indexOf('\n', at);
    const end = nl === -1 ? markdown.length : nl;
    const line = markdown.slice(at, end);
    if (code) {
      if (line.trim().startsWith(code)) code = null;
    } else if (inTerms) {
      if (FENCE_CLOSE_RE.test(line)) inTerms = false;
    } else {
      const fence = FENCE_RE.exec(line);
      if (fence) code = fence[1]![0]!.repeat(fence[1]!.length);
      else if (TERMS_OPEN_RE.test(line)) inTerms = true;
      else if (line.includes(':gls') || line.includes(':Gls')) {
        // Inline code is left as written: blank it out, offsets kept.
        const masked = line.replace(/(`+)[^`]*?\1/g, (m) => ' '.repeat(m.length));
        for (const m of masked.matchAll(USE_RE)) {
          const id = (m[1]!.trim().split(/\s+/)[0] ?? '').replace(/^#/, '');
          if (id !== '') out.push({ id, from: at + m.index!, to: at + m.index! + m[0].length });
        }
      }
    }
    if (nl === -1) break;
    at = nl + 1;
  }
  return out;
}

/** Every entry of the book in the order the chapters define them. */
export function bookGlossary(chapters: readonly GlossaryChapter[]): BookGlossary {
  const byId = new Map<string, BookGlossaryEntry>();
  const entries: BookGlossaryEntry[] = [];
  chapters.forEach((chapter, chapterIndex) => {
    for (const entry of entriesOfMarkdown(chapter.markdown)) {
      const known = byId.get(entry.id);
      if (known) {
        if (known.chapterIndex !== chapterIndex) known.redefinedIn.push(chapterIndex);
        continue;
      }
      const item: BookGlossaryEntry = {
        entry,
        kind: entryKind(entry),
        headword: headwordOf(entry),
        chapterId: chapter.id,
        chapterIndex,
        span: findEntrySpan(chapter.markdown, entry.id)?.span ?? null,
        uses: [],
        useCount: 0,
        redefinedIn: [],
      };
      byId.set(entry.id, item);
      entries.push(item);
    }
  });
  const undefinedIds = new Set<string>();
  chapters.forEach((chapter, chapterIndex) => {
    const counts = new Map<string, ChapterUses>();
    for (const use of glossaryUsesOf(chapter.markdown)) {
      const item = byId.get(use.id);
      if (!item) { undefinedIds.add(use.id); continue; }
      const c = counts.get(use.id);
      if (c) c.count++;
      else {
        const next: ChapterUses = { chapterId: chapter.id, chapterIndex, count: 1, first: { from: use.from, to: use.to } };
        counts.set(use.id, next);
        item.uses.push(next);
      }
      item.useCount++;
    }
  });
  return { entries, undefinedIds: [...undefinedIds] };
}
