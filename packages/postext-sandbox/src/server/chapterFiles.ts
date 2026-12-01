// Which chapter of the book on screen is which file of the bundle on the
// server. A suggestion names its chapter by the chapter's `file` in the
// bundle (`chapters/es/01-capitulo-1.md`); the Sandbox knows chapters by
// ids of its own, made when the bundle was opened. The bundle lists its
// chapters in the book's order, as the Sandbox reads them, so the n-th
// chapter of the book is the n-th file of the edition opened.

import { isBundleManifest, pickChapterSpecs } from 'postext/bundle';
import { openBundleZip } from '../presets/zip.js';

/** Chapter id → the chapter's file in the bundle. */
export type ChapterFiles = Record<string, string>;

/** The files of `manifest`'s chapters in `locale`, paired with the book's
 *  chapter ids in order; null when the manifest cannot be read or the two
 *  lists differ in length (the book is not the bundle). */
export function chapterFilesOf(manifest: unknown, locale: string, chapterIds: readonly string[]): ChapterFiles | null {
  if (!isBundleManifest(manifest)) return null;
  const specs = pickChapterSpecs(manifest, locale);
  if (specs.length !== chapterIds.length) return null;
  const out: ChapterFiles = {};
  chapterIds.forEach((id, i) => {
    out[id] = specs[i]!.file;
  });
  return out;
}

/** The same, read from a bundle's bytes (the one just uploaded). */
export function chapterFilesOfBundle(bytes: Uint8Array, locale: string, chapterIds: readonly string[]): ChapterFiles | null {
  try {
    return chapterFilesOf(openBundleZip(bytes).manifest, locale, chapterIds);
  } catch {
    return null;
  }
}

/** The chapter a suggestion is about: by its file; else, when the file is
 *  not the book's any more (the chapter was renamed since), the one
 *  chapter with the title the server gave it. */
export function chapterForSuggestion(
  files: ChapterFiles,
  chapters: readonly { id: string; title: string }[],
  s: { capitulo: string; tituloCapitulo?: string | null },
): string | null {
  for (const c of chapters) if (files[c.id] === s.capitulo) return c.id;
  const title = s.tituloCapitulo?.trim();
  if (!title) return null;
  const same = chapters.filter((c) => c.title.trim() === title);
  return same.length === 1 ? same[0]!.id : null;
}
