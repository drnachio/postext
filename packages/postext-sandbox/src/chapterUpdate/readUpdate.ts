// Reading the file chapters are updated from (./chapterUpdate): a Markdown
// file is one chapter; a `.postext` bundle (or the zip of one) gives its
// chapters, its resources and their pictures, read as a project import
// reads them, with the bundle's origin stamp when it carries one. Its
// configuration, fonts and pagination are read and left aside: the book's
// design stays the book's.

import { deriveChapterTitle } from '../book/chapterOps.js';
import { invalidateResourceImage } from '../controls/media/resourceImages.js';
import { slugify } from '../panels/resources/slugify.js';
import { parseBundle } from '../presets/bundle.js';
import { openBundleZip } from '../presets/zip.js';
import type { LoadedPresetBlob } from '../presets/types.js';
import { putBlobAt } from '../storage/blobStore.js';
import { generateId } from '../storage/ids.js';
import type { ChapterUpdateSource } from './chapterUpdate.js';
import { ORIGIN_FILE, parseOrigin } from './origin.js';

/** A file picked to update chapters from. */
export interface ChapterUpdateFile {
  name: string;
  bytes: Uint8Array;
}

/** What the file input takes. */
export const CHAPTER_UPDATE_ACCEPT = '.postext,.zip,.md,.markdown,text/markdown,application/zip';

const MARKDOWN_NAME = /\.(md|markdown|txt)$/i;

/** Whether a file is read as one Markdown chapter (by its name, else by
 *  not being a zip). */
export function isMarkdownUpdate(file: ChapterUpdateFile): boolean {
  if (MARKDOWN_NAME.test(file.name)) return true;
  // A zip starts with "PK".
  return !(file.bytes[0] === 0x50 && file.bytes[1] === 0x4b);
}

/**
 * The chapters a file brings. Throws when a bundle cannot be read (no
 * `preset.json`, a file it lists missing). `untitled` names a chapter
 * without a heading (1-based). The pictures get file ids of their own,
 * never the book's: undoing the update puts back resources whose pictures
 * are still there.
 */
export async function readChapterUpdate(
  file: ChapterUpdateFile,
  opts: { locale: string; untitled: (n: number) => string },
): Promise<ChapterUpdateSource> {
  if (isMarkdownUpdate(file)) {
    const markdown = new TextDecoder().decode(file.bytes).replace(/\r\n?/g, '\n');
    const title = deriveChapterTitle(markdown, file.name.replace(MARKDOWN_NAME, '') || opts.untitled(1));
    return { name: file.name, kind: 'markdown', chapters: [{ title, markdown }], resources: [], blobs: [] };
  }
  const opened = openBundleZip(file.bytes);
  const manifestId = (opened.manifest as { id?: unknown } | null)?.id;
  const id = typeof manifestId === 'string' && manifestId ? manifestId : slugify(file.name) || 'update';
  const batch = generateId('update');
  const loaded = await parseBundle(opened.manifest, opened.readFile, {
    locale: opts.locale,
    summary: { id, name: id, source: 'private', available: true },
    ids: { blob: (f) => `update:${batch}:${slugify(f)}`, font: (f) => `update-font:${batch}:${slugify(f)}` },
    chapterIds: () => generateId('chapter'),
    untitledChapter: opts.untitled,
  });
  // Where the bundle says it comes from, when it says (./origin).
  const origin = parseOrigin(opened.files.get(ORIGIN_FILE));
  return {
    name: file.name,
    kind: 'bundle',
    ...(origin ? { origin } : {}),
    chapters: loaded.chapters.map((c) => ({ title: c.title, markdown: c.markdown })),
    resources: loaded.resources,
    blobs: loaded.blobs,
  };
}

/** Store the pictures an update writes, before its resources go in. */
export async function storeUpdateBlobs(blobs: readonly LoadedPresetBlob[]): Promise<void> {
  await Promise.all(blobs.map(async (b) => {
    await putBlobAt(b.fileId, b.bytes, b.mime);
    invalidateResourceImage(b.fileId);
  }));
}
