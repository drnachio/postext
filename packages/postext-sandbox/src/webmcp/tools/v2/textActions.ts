// Chapter-level structured actions: article front matter, GFM normalisation
// and migrating configuration text to Markdown.

import type { TextMigrationOptions } from 'postext';
import { readArticleForm, writeArticleForm } from '../../../article/articleEdit.js';
import { articleFormFrom, articleFromForm, type ArticleForm } from '../../../article/articleForm.js';
import { articleFieldErrors } from '../../../article/articleValidation.js';
import { chapterGfmNormalization, hasGfmToNormalize, writeGfmNormalization } from '../../../book/normalizeGfm.js';
import { bookKeyOf, changedResources, migrateBook, saveMigrationSnapshot, writeBook, type MigrationSnapshot } from '../../../migrate/textMigration.js';
import { chapterText, editChapter, stateReaches } from '../../chapterEdits.js';
import { chapterOf, type SandboxToolHost } from '../../host.js';
import { ToolError } from '../../modelContext.js';
import { layoutAnswer, UNDO_HINT } from '../book.js';

const isPlainObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);

/** Merge `patch` into `base` for article metadata: plain objects merge
 *  key by key, `null` removes a key, arrays and scalars replace. */
function mergeArticleObject(base: Record<string, unknown>, patch: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = { ...base };
  for (const [key, value] of Object.entries(patch)) {
    if (value === null || value === undefined) {
      delete out[key];
    } else if (isPlainObject(value) && isPlainObject(out[key])) {
      out[key] = mergeArticleObject(out[key], value);
    } else {
      out[key] = value;
    }
  }
  return out;
}

/** Merge a partial {@link ArticleForm} onto `existing`, keeping nested
 *  sub-objects' `rest` keys untouched when omitted. */
function mergeArticleForm(existing: ArticleForm, patch: Record<string, unknown>): ArticleForm {
  const next: ArticleForm = {
    ...existing,
    journal: isPlainObject(patch.journal) ? { ...existing.journal, ...(patch.journal as Partial<ArticleForm['journal']>) } : existing.journal,
    dates: isPlainObject(patch.dates) ? { ...existing.dates, ...(patch.dates as Partial<ArticleForm['dates']>) } : existing.dates,
    license: isPlainObject(patch.license) ? { ...existing.license, ...(patch.license as Partial<ArticleForm['license']>) } : existing.license,
    copyright: isPlainObject(patch.copyright) ? { ...existing.copyright, ...(patch.copyright as Partial<ArticleForm['copyright']>) } : existing.copyright,
  };
  for (const key of ['type', 'title', 'shortTitle', 'volume', 'issue', 'fpage', 'lpage', 'elocation', 'doi', 'keywords', 'abstract', 'authors', 'affiliations', 'funding', 'rest', 'order'] as const) {
    if (patch[key] !== undefined) (next as unknown as Record<string, unknown>)[key] = patch[key];
  }
  return next;
}

/** Read a chapter's `article` front matter as structured metadata, along
 *  with any validation errors the article form checks (#1964). */
export function readArticleMetadata(host: SandboxToolHost, chapterRef?: unknown): Record<string, unknown> {
  const s = host.store.getSnapshot();
  const { chapter, index } = chapterOf(s, chapterRef);
  const text = chapterText(s, chapter.id)!;
  const { form, error } = readArticleForm(text);
  const errors = Object.fromEntries(articleFieldErrors(form));
  return {
    chapter: index + 1,
    title: chapter.title,
    ...(error ? { error } : {}),
    article: articleFromForm(form),
    form,
    ...(Object.keys(errors).length > 0 ? { errors } : {}),
    valid: !error && Object.keys(errors).length === 0,
  };
}

/** Update a chapter's `article` front matter through the article form
 *  helpers, as one undoable text edit (#1964). */
export async function writeArticleMetadata(host: SandboxToolHost, args: Record<string, unknown>, signal?: AbortSignal): Promise<Record<string, unknown>> {
  const s = host.store.getSnapshot();
  const { chapter, index } = chapterOf(s, args.chapter);
  const before = chapterText(s, chapter.id)!;
  const parsed = readArticleForm(before);
  if (parsed.error) throw new ToolError(`Front matter could not be parsed: ${parsed.error}`);
  let nextForm: ArticleForm;
  if (isPlainObject(args.form)) {
    nextForm = mergeArticleForm(parsed.form, args.form);
  } else if (isPlainObject(args.article)) {
    const merged = args.replace === true
      ? args.article
      : mergeArticleObject(articleFromForm(parsed.form), args.article);
    nextForm = articleFormFrom(merged);
  } else {
    throw new ToolError('Give "article" (an object of article metadata fields) or "form" to write.');
  }
  const errors = Object.fromEntries(articleFieldErrors(nextForm));
  const after = writeArticleForm(before, nextForm);
  const changed = await editChapter(host, chapter.id, before, after);
  return {
    chapter: index + 1,
    title: chapter.title,
    changed,
    article: articleFromForm(nextForm),
    ...(Object.keys(errors).length > 0 ? { errors } : {}),
    valid: Object.keys(errors).length === 0,
    ...(changed ? { undo: UNDO_HINT } : {}),
    ...(await layoutAnswer(host, args.wait, signal)),
  };
}

/** Rewrite a chapter's GitHub-flavoured Markdown tables, standalone images
 *  and reference/autolinks into Postext syntax and resources, as one
 *  grouped step of the undo history (#1950). */
export async function normalizeChapterGfm(host: SandboxToolHost, args: Record<string, unknown> = {}, signal?: AbortSignal): Promise<Record<string, unknown>> {
  const { store } = host;
  const s = store.getSnapshot();
  const { chapter, index } = chapterOf(s, args.chapter);
  const text = chapterText(s, chapter.id)!;
  const norm = chapterGfmNormalization(text, s.resources, s.config);
  if (!norm) throw new ToolError('The chapter could not be normalised.');
  if (!hasGfmToNormalize(norm)) {
    return { chapter: index + 1, title: chapter.title, changed: false, tables: 0, images: 0, links: 0, addedResources: [] };
  }
  if (args.dryRun === true) {
    return {
      chapter: index + 1,
      title: chapter.title,
      changed: false,
      dryRun: true,
      tables: norm.tables,
      images: norm.images,
      links: norm.links,
      addedResources: norm.added.map((r) => r.id),
    };
  }
  const applied = writeGfmNormalization(
    store.dispatch,
    store.history,
    { chapterId: chapter.id, activeChapterId: s.activeChapterId, from: text, current: chapterText(store.getSnapshot(), chapter.id)! },
    norm,
  );
  if (!applied) throw new ToolError('The chapter changed while normalising; try again.');
  await stateReaches(host, () => chapterText(store.getSnapshot(), chapter.id) === norm.markdown, 5000);
  return {
    chapter: index + 1,
    title: chapter.title,
    changed: true,
    tables: norm.tables,
    images: norm.images,
    links: norm.links,
    addedResources: norm.added.map((r) => r.id),
    undo: 'sandbox_undo takes this back.',
    ...(await layoutAnswer(host, args.wait, signal)),
  };
}

/** Move content text stored in configuration (`contentInConfig`) into the
 *  book's Markdown chapters and page templates, as the Checks panel's
 *  migration dialog does (#874). */
export async function migrateTextToMarkdown(host: SandboxToolHost, args: Record<string, unknown> = {}, signal?: AbortSignal): Promise<Record<string, unknown>> {
  const { store } = host;
  const s = store.getSnapshot();
  const options: TextMigrationOptions = {
    shareTemplates: args.shareTemplates !== false,
    highlightsToChips: args.highlightsToChips !== false,
    unusedStyles: args.unusedStyles === 'keep' ? 'keep' : 'remove',
    ...(typeof args.merge === 'boolean' ? { merge: args.merge } : {}),
    ...(args.labelsOnPictures === true ? { labelsOnPictures: true } : {}),
  };
  const result = migrateBook({ config: s.config, chapters: s.chapters, resources: s.resources }, options);
  if (args.dryRun === true) {
    return { changed: false, dryRun: true, wouldChange: !result.unchanged, report: result.report };
  }
  if (result.unchanged) {
    return { changed: false, report: result.report };
  }
  const snap: MigrationSnapshot = {
    version: 1,
    savedAt: Date.now(),
    config: s.config,
    chapters: s.chapters.map((c) => ({ ...c })),
    activeChapterId: s.activeChapterId,
    movedChars: result.report.movedChars,
    templates: result.report.templates.length,
    resources: changedResources(s.resources, result.resources).map((r) => s.resources.find((o) => o.id === r.id)!),
  };
  await saveMigrationSnapshot(bookKeyOf(s), snap);
  const record = writeBook(
    store.dispatch,
    store.getSnapshot(),
    result.config,
    new Map(result.chapters.map((c) => [c.id, c.markdown])),
    result.resources,
  );
  await stateReaches(host, () => store.getSnapshot().config === result.config, 5000);
  return {
    changed: true,
    report: result.report,
    chaptersRewritten: record.chapters,
    resourcesRewritten: record.resources,
    undoSteps: record.steps,
    undo: 'sandbox_undo takes these steps back.',
    ...(await layoutAnswer(host, args.wait, signal)),
  };
}
