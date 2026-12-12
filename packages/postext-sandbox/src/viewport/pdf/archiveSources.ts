// What a PDF/A-3 or PDF/A-4f copy attaches (#1962,
// `pdfGeneration.archive.attach`): the chapters' Markdown, the config as
// the author wrote it, and the resources whose tables go in as CSV. The
// PDF tab and the Books panel's compiler hand them to the writer as
// `archiveSources`.

import { resolvePdfGenerationConfig, stripConfigDefaults, type PostextConfig, type Resource } from 'postext';
import type { ArchiveSources } from 'postext-pdf';
import { chapterFileName } from 'postext/bundle';

/** The sources of `chapters` (the book's chapters in order, or the one a
 *  chapter PDF holds: `only` names it), or undefined when the config asks
 *  for no attachment, so nothing crosses to the writer for nothing. Each
 *  chapter is named as the bundle names it (`01-introduction.md`); the
 *  config is the one the Sandbox stores, its defaults stripped. */
export function pdfArchiveSources(
  chapters: readonly { id: string; title: string; markdown: string }[],
  config: PostextConfig,
  resources: readonly Resource[],
  only?: string,
): ArchiveSources | undefined {
  const attach = resolvePdfGenerationConfig(config.pdfGeneration).archive.attach;
  if (attach.length === 0) return undefined;
  const taken = new Set<string>();
  const named = chapters.map((c, i) => ({ id: c.id, name: chapterFileName(i, c.title, taken, chapters.length).replace(/^chapters\//, ''), text: c.markdown }));
  const markdown = named.filter((c) => only === undefined || c.id === only).map(({ name, text }) => ({ name, text }));
  return {
    ...(attach.includes('source') && markdown.length > 0 ? { markdown } : {}),
    ...(attach.includes('config') ? { config: stripConfigDefaults(config) } : {}),
    ...(attach.includes('data') ? { resources: [...resources] } : {}),
  };
}
