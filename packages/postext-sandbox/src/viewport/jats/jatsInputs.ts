// What the JATS tab and the Checks panel write (#2006), from the book on
// screen: no layout is needed, the writers read the chapters' Markdown.

import { extractFrontmatter } from 'postext';
import type { BitsSettings, JatsSettings } from 'postext/jats';
import type { BookStart } from '../../book/types.js';
import { frontmatterRange } from '../../book/frontmatter.js';
import { jatsCompileOptions, bitsCompileOptions, loadJatsChoices } from '../../export/jats/jatsOptions.js';
import type { JatsScope } from './jatsPrefs.js';

export interface JatsChapter {
  id: string;
  markdown: string;
}

/** One build: a JATS article of `chapters` (the first one's front matter
 *  is the article's), or the book in BITS. */
export type JatsBuildSpec = { chapters: JatsChapter[]; start?: BookStart } & (
  | { kind: 'jats'; settings: JatsSettings }
  | { kind: 'bits'; settings: BitsSettings; title?: string }
);

/** Whether the book is a journal article: its first chapter's front matter
 *  has an `article` key. Its JATS checks then go to the Checks panel. */
export function isArticleBook(chapters: readonly JatsChapter[]): boolean {
  const first = chapters[0];
  if (!first || !first.markdown.startsWith('---')) return false;
  try {
    const meta = extractFrontmatter(first.markdown).metadata as Record<string, unknown> | undefined;
    return !!meta && meta.article !== undefined;
  } catch {
    return false;
  }
}

/** The chapters of the open chapter's article: the chapter itself, after
 *  the first chapter's front matter when it is another one (the book's
 *  article metadata lives there). */
export function chapterArticle(chapters: readonly JatsChapter[], activeId: string): JatsChapter[] {
  const index = Math.max(0, chapters.findIndex((c) => c.id === activeId));
  const active = chapters[index];
  if (!active) return [];
  const first = chapters[0]!;
  if (index === 0) return [{ id: active.id, markdown: active.markdown }];
  const range = frontmatterRange(first.markdown);
  return range ? [{ id: first.id, markdown: first.markdown.slice(0, range.end) }, { id: active.id, markdown: active.markdown }] : [{ id: active.id, markdown: active.markdown }];
}

/** The book's export choices (the Export JATS… dialog's, kept per book):
 *  the tab writes what the export would. */
export function jatsSpec(
  bookKey: string, chapters: readonly JatsChapter[], scope: JatsScope | 'article',
  activeId: string, title?: string, start?: BookStart,
): JatsBuildSpec {
  const choices = loadJatsChoices(bookKey);
  const source = {
    chapters: scope === 'chapter' ? chapterArticle(chapters, activeId)
      : chapters.map(({ id, markdown }) => ({ id, markdown })),
    ...(start ? { start } : {}),
  };
  if (scope === 'book') return { ...source, kind: 'bits', settings: bitsCompileOptions(choices).settings, ...(title ? { title } : {}) };
  return { ...source, kind: 'jats', settings: jatsCompileOptions({ ...choices, output: 'xml' }).settings };
}

/** Two specs that write the same file. */
export function sameSpec(a: JatsBuildSpec, b: JatsBuildSpec): boolean {
  return a.kind === b.kind && JSON.stringify(a.start) === JSON.stringify(b.start)
    && JSON.stringify(a.settings) === JSON.stringify(b.settings) && a.chapters.length === b.chapters.length
    && a.chapters.every((c, i) => c.id === b.chapters[i]!.id && c.markdown === b.chapters[i]!.markdown);
}
