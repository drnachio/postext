// Chapters brought into the open book from files picked together (the
// Chapters panel's "Import chapters…", the Text panel's button): `.postext`
// books and loose Markdown chapters, gathered into one part for the join
// (#1727, #1886; the rules are postext's `gatherParts`, #1923). Each file is counted on its own: a `.postext` as its layout
// counts it (its `start` included), a Markdown chapter by the number its
// heading states (`{startAt=…}`), else the one its file is named after
// (`03-…md`), else the next one after the book's last. A chapter with no
// numbered heading keeps the number its file is named after, which says
// where it goes (`00-…md`: with the front matter).

import { gatherParts, isMarkdownFileName, markdownFileText, type PartPlace } from 'postext/bundle';
import { deriveChapterTitle, newChapter } from '../book/chapterOps.js';
import type { SandboxState } from '../context/SandboxContext.js';
import { generateChapterId } from '../storage/projects.js';
import { openBook, readPartBundle } from './partBundle.js';
import type { Chapter } from '../book/types.js';
import type { LoadedPreset } from './types.js';

/** A file picked to import: a .postext or a Markdown chapter. */
export interface PartImportFile {
  name: string;
  bytes: Uint8Array;
}

/** The files the importer opens. */
export const PART_IMPORT_ACCEPT = '.postext,.md,.markdown,application/zip,text/markdown';

/** A part gathered from several files: the chapters of all of them, each
 *  with its number and, for one with none, where it goes. */
export interface GatheredPart extends LoadedPreset {
  numbers: (number | null)[];
  places: (PartPlace | null)[];
  /** The file each chapter came from. */
  sources: string[];
}

export interface PartFilesRead {
  part: GatheredPart | null;
  /** The files that could not be read. */
  failed: string[];
}

export { fileNameNumber } from 'postext/bundle';

/** Read the picked files into one part for the open book, by postext's
 *  rules (`gatherParts`, the ones `postext join` follows): the design is
 *  the first `.postext`'s (with the font families of the others), or the
 *  book's when only Markdown comes. */
export async function readPartFiles(files: readonly PartImportFile[], state: SandboxState, untitled: (n: number) => string): Promise<PartFilesRead> {
  const book = openBook(state);
  const failed: string[] = [];
  const read: { name: string; part?: LoadedPreset; markdown?: string }[] = [];
  for (const file of files) {
    try {
      if (isMarkdownFileName(file.name)) read.push({ name: file.name, markdown: markdownFileText(file.bytes) });
      else read.push({ name: file.name, part: await readPartBundle(file.bytes, file.name, state.locale, untitled) });
    } catch (err) {
      console.error(err);
      failed.push(file.name);
    }
  }
  if (read.length === 0) return { part: null, failed };

  const gathered = gatherParts(book, read.map((r) => (r.part
    ? { name: r.name, side: { chapters: r.part.chapters, resources: r.part.resources, config: r.part.config, ...(r.part.start?.headings ? { start: r.part.start.headings } : {}) } }
    : { name: r.name, markdown: r.markdown!, title: deriveChapterTitle(r.markdown!, '') || undefined })));
  // A book's chapters come as they are (their ids, renamed references in
  // their text); a Markdown file's becomes a new chapter.
  const byOrder = gathered.order.map((i) => read[i]!);
  const chapters: Chapter[] = gathered.chapters.map((c) => ('id' in c ? c as Chapter : newChapter(generateChapterId(), c.title, c.markdown)));
  const first = byOrder.find((r) => r.part)?.part;
  const base: LoadedPreset = first ?? { summary: { id: read[0]!.name, name: read[0]!.name, source: 'private', available: true }, locale: state.locale, chapters: [], config: book.config, resources: [], blobs: [], fonts: [] };
  return {
    part: {
      ...base,
      start: undefined,
      chapters,
      resources: [...gathered.resources],
      blobs: byOrder.flatMap((r) => r.part?.blobs ?? []),
      fonts: byOrder.flatMap((r) => r.part?.fonts ?? []),
      config: gathered.config,
      numbers: gathered.numbers,
      places: gathered.places,
      sources: gathered.sources,
    },
    failed,
  };
}
