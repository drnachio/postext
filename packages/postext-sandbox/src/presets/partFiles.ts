// Chapters brought into the open book from files picked together (the
// Chapters panel's "Import chapters…", the Text panel's button): `.postext`
// books and loose Markdown chapters, gathered into one part for the join
// (#1727). Each file is counted on its own: a `.postext` as its layout
// counts it (its `start` included), a Markdown chapter by the number its
// heading states (`{startAt=…}`), else the one its file is named after
// (`03-…md`), else the next one after the book's last. A chapter with no
// numbered heading keeps the number its file is named after, which says
// where it goes (`00-…md`: with the front matter).

import type { CustomFontFamily, Resource } from 'postext';
import { bookNumbers, chapterNumbers, partPlaces, renameResourceInResources, withResourceRenamed, type PartPlace } from 'postext/bundle';
import { deriveChapterTitle, newChapter } from '../book/chapterOps.js';
import type { SandboxState } from '../context/SandboxContext.js';
import { generateChapterId } from '../storage/projects.js';
import { openBook, readPartBundle } from './partBundle.js';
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

export function isMarkdownFile(name: string): boolean {
  return /\.(md|markdown)$/i.test(name);
}

/** The number a file name starts with (`03-dusk.md` → 3), or null. */
export function fileNameNumber(name: string): number | null {
  const m = /^(\d{1,4})(?=[-_ .])/.exec(name.replace(/^.*[\\/]/, ''));
  return m ? Number(m[1]) : null;
}

/** A title read from a file name, for a chapter with no heading:
 *  `00-dedicatoria.md` → `Dedicatoria`. */
function nameTitle(name: string): string {
  const base = name.replace(/^.*[\\/]/, '').replace(/\.(md|markdown)$/i, '').replace(/^\d{1,4}[-_ .]+/, '').replace(/[-_]+/g, ' ').trim();
  return base ? base[0]!.toLocaleUpperCase() + base.slice(1) : name;
}

/** The text of a Markdown file, its line ends and its Unicode normalised
 *  once, as the importers do, so that positions stay put afterwards. */
function markdownText(bytes: Uint8Array): string {
  return new TextDecoder('utf-8').decode(bytes).replace(/^﻿/, '').replace(/\r\n?/g, '\n').normalize('NFC');
}

/** `id`, or `id-2`, `-3`… when taken. */
function freeId(id: string, taken: Set<string>): string {
  if (!taken.has(id)) return id;
  let n = 2;
  while (taken.has(`${id}-${n}`)) n++;
  return `${id}-${n}`;
}

/** Read the picked files into one part for the open book. The design is
 *  the first `.postext`'s (with the font families of the others), or the
 *  book's when only Markdown comes: a loose chapter is counted under it. */
export async function readPartFiles(files: readonly PartImportFile[], state: SandboxState, untitled: (n: number) => string): Promise<PartFilesRead> {
  const book = openBook(state);
  const failed: string[] = [];
  const parts: { name: string; part: LoadedPreset; numbers: (number | null)[]; places: (PartPlace | null)[] }[] = [];
  // Loose chapters with a numbered heading and no number of their own go after the book's last.
  let next = Math.max(0, ...bookNumbers(book).filter((n): n is number => n !== null));
  const ordered = [...files].sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
  for (const file of ordered) {
    try {
      if (isMarkdownFile(file.name)) {
        const markdown = markdownText(file.bytes);
        const fileNumber = fileNameNumber(file.name);
        const counted = chapterNumbers([{ markdown }], book.config)[0] ?? null;
        const states = /\{[^}\n]*\bstartAt\s*=/.test(markdown.split('\n').find((l) => /^#\s/.test(l)) ?? '');
        const number = counted === null ? null : states ? counted : (fileNumber ?? next + 1);
        if (number !== null) next = Math.max(next, number);
        const title = deriveChapterTitle(markdown, nameTitle(file.name));
        parts.push({
          name: file.name,
          part: { summary: { id: file.name, name: file.name, source: 'private', available: true }, locale: state.locale, chapters: [newChapter(generateChapterId(), title, markdown)], config: book.config, resources: [], blobs: [], fonts: [] },
          numbers: [number],
          places: [number === null && fileNumber !== null ? { number: fileNumber } : null],
        });
      } else {
        const part = await readPartBundle(file.bytes, file.name, state.locale, untitled);
        const numbers = chapterNumbers(part.chapters, part.config, part.start?.headings);
        for (const n of numbers) if (n !== null) next = Math.max(next, n);
        // Its chapters with no number go where their place in it says.
        const places = partPlaces({ chapters: part.chapters, resources: part.resources, config: part.config, numbers, ...(part.start?.headings ? { start: part.start.headings } : {}) });
        parts.push({ name: file.name, part, numbers, places });
      }
    } catch (err) {
      console.error(err);
      failed.push(file.name);
    }
  }
  if (parts.length === 0) return { part: null, failed };

  // One part: a later file's resource named as an earlier one's is renamed, with its chapters' references.
  const first = parts.find((p) => !isMarkdownFile(p.name))?.part ?? parts[0]!.part;
  const fonts: CustomFontFamily[] = [...(first.config.customFonts ?? [])];
  const taken = new Set<string>();
  // Each file is counted on its own: the numbers say it, not a `start`.
  const gathered: GatheredPart = { ...first, start: undefined, chapters: [], resources: [], blobs: [], fonts: [], numbers: [], places: [], sources: [] };
  for (const { name, part, numbers, places } of parts) {
    let chapters = part.chapters;
    let resources: Resource[] = part.resources;
    for (const r of part.resources) {
      if (!taken.has(r.id)) continue;
      const to = freeId(r.id, new Set([...taken, ...part.resources.map((x) => x.id)]));
      chapters = chapters.map((c) => ({ ...c, markdown: withResourceRenamed(c.markdown, r.id, to) }));
      const rewritten = new Map(renameResourceInResources(resources, r.id, to).map((x) => [x.resource.id, x.resource]));
      resources = resources.map((x) => (x.id === r.id ? { ...x, id: to } : (rewritten.get(x.id) ?? x)));
    }
    for (const r of resources) taken.add(r.id);
    for (const f of part.config.customFonts ?? []) if (!fonts.some((o) => o.name.toLowerCase() === f.name.toLowerCase())) fonts.push(f);
    gathered.chapters.push(...chapters);
    gathered.resources.push(...resources);
    gathered.blobs.push(...part.blobs);
    gathered.fonts.push(...part.fonts);
    gathered.numbers.push(...numbers);
    gathered.places.push(...places);
    gathered.sources.push(...chapters.map(() => name));
  }
  gathered.config = { ...first.config, ...(fonts.length > 0 ? { customFonts: fonts } : {}) };
  return { part: gathered, failed };
}
