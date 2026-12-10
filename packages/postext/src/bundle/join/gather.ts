// Several files gathered into one part to join a book (#1886, #1923): the
// Sandbox's "Import chapters…", `sandbox_import_chapters` and `postext join`
// read `.postext` books and loose Markdown chapters the same way. Each file
// is counted on its own: a book as its layout counts it (its `start`
// included), a Markdown chapter by the number its heading states
// (`{startAt=…}`), else the one its file is named after (`03-….md`, the
// names Postext gives chapter files), else the one after the book's last.
// A chapter with no numbered heading has no number; the one its file is
// named after says where it goes (`00-….md`: with the front matter).

import { extractFrontmatter } from '../../parse/frontmatter.js';
import type { CustomFontFamily, PostextConfig } from '../../types.js';
import { chapterBody, chapterNumbers, numberedChapterHeading } from './numbers.js';
import { bookNumbers, partPlaces, type JoinSide, type PartPlace } from './plan.js';
import { renameResourceInResources, withResourceRenamed, type ResourceRefFields } from './refs.js';

/** Whether a file name is a Markdown chapter's (`.md`, `.markdown`). */
export function isMarkdownFileName(name: string): boolean {
  return /\.(md|markdown)$/i.test(name);
}

const baseName = (name: string) => name.replace(/^.*[\\/]/, '');

/** The number a file name starts with (`03-dusk.md` → 3), or null. */
export function fileNameNumber(name: string): number | null {
  const m = /^(\d{1,4})(?=[-_ .])/.exec(baseName(name));
  return m ? Number(m[1]) : null;
}

/** A title read from a file name: `00-dedicatoria.md` → `Dedicatoria`. */
export function fileNameTitle(name: string): string {
  const base = baseName(name).replace(/\.(md|markdown)$/i, '').replace(/^\d{1,4}[-_ .]+/, '').replace(/[-_]+/g, ' ').trim();
  return base ? base[0]!.toLocaleUpperCase() + base.slice(1) : name;
}

/** A Markdown file's text as the importers read it: UTF-8, its byte-order
 *  mark dropped, its line ends and Unicode normalised once, so that
 *  positions stay put afterwards. */
export function markdownFileText(bytes: Uint8Array): string {
  return new TextDecoder('utf-8').decode(bytes).replace(/^﻿/, '').replace(/\r\n?/g, '\n').normalize('NFC');
}

/** A chapter's title: its first level-1 heading, else its front matter's
 *  `title`, else `fallback`. */
export function markdownChapterTitle(markdown: string, config: PostextConfig, fallback: string): string {
  const heading = chapterBody(markdown, config).blocks.find((b) => b.type === 'heading' && b.level === 1);
  const text = heading?.text.trim();
  if (text) return text;
  const title = extractFrontmatter(markdown).metadata.title;
  return typeof title === 'string' && title.trim() ? title.trim() : fallback;
}

/** One file to gather: a book read as a join side, or a Markdown chapter
 *  (its text, and the title to give it when the caller has its own way of
 *  reading one). */
export type GatherInput<R extends ResourceRefFields> =
  | { name: string; side: JoinSide<R> }
  | { name: string; markdown: string; title?: string };

/** A part gathered from several files: their chapters in the order of the
 *  file names, each with its number and, for one with none, its place. */
export interface GatheredPart<R extends ResourceRefFields> extends JoinSide<R> {
  numbers: (number | null)[];
  places: (PartPlace | null)[];
  /** The name of the file each chapter came from. */
  sources: string[];
  /** For each resource, the index in `inputs` of the file it came from
   *  (its files are that file's). */
  resourceSources: number[];
  /** The index in `inputs` of each file, in the order gathered. */
  order: number[];
}

/** `id`, or `id-2`, `-3`… when taken. */
function freeId(id: string, taken: Set<string>): string {
  if (!taken.has(id)) return id;
  let n = 2;
  while (taken.has(`${id}-${n}`)) n++;
  return `${id}-${n}`;
}

/**
 * Gather `inputs` into one part to join `book`. The design is the first
 * book's (with the font families of the others), or `book`'s when only
 * Markdown comes: a loose chapter is counted under it. A later file's
 * resource named as an earlier one's is renamed, with every reference to
 * it in that file's chapters and resources.
 */
export function gatherParts<R extends ResourceRefFields>(book: JoinSide<ResourceRefFields>, inputs: readonly GatherInput<R>[]): GatheredPart<R> {
  const order = inputs.map((_, i) => i).sort((a, b) => inputs[a]!.name.localeCompare(inputs[b]!.name, undefined, { numeric: true }));
  // Loose chapters with a numbered heading and no number of their own go after the book's last.
  let next = Math.max(0, ...bookNumbers(book).filter((n): n is number => n !== null));
  const firstBook = order.map((i) => inputs[i]!).find((p): p is { name: string; side: JoinSide<R> } => 'side' in p);
  const config = firstBook?.side.config ?? book.config;
  const fonts: CustomFontFamily[] = [...(config.customFonts ?? [])];
  const allChapters: { title: string; markdown: string }[] = [];
  const allResources: R[] = [];
  const out: GatheredPart<R> = { chapters: allChapters, resources: allResources, config, numbers: [], places: [], sources: [], resourceSources: [], order };
  const taken = new Set<string>();
  for (const index of order) {
    const input = inputs[index]!;
    if (!('side' in input)) {
      const markdown = input.markdown;
      const fileNumber = fileNameNumber(input.name);
      const heading = numberedChapterHeading(chapterBody(markdown, book.config));
      const counted = heading ? chapterNumbers([{ markdown }], book.config)[0] ?? null : null;
      const number = counted === null ? null : heading?.attrs?.startAt !== undefined ? counted : (fileNumber ?? next + 1);
      if (number !== null) next = Math.max(next, number);
      allChapters.push({ title: input.title ?? markdownChapterTitle(markdown, book.config, fileNameTitle(input.name)), markdown });
      out.numbers.push(number);
      out.places.push(number === null && fileNumber !== null ? { number: fileNumber } : null);
      out.sources.push(input.name);
      continue;
    }
    const side = input.side;
    const numbers = side.numbers ? side.chapters.map((_, i) => side.numbers![i] ?? null) : chapterNumbers(side.chapters, side.config, side.start);
    for (const n of numbers) if (n !== null) next = Math.max(next, n);
    // Its chapters with no number go where their place in it says.
    const places = partPlaces({ ...side, numbers });
    let chapters = side.chapters;
    let resources: R[] = [...side.resources];
    for (const r of side.resources) {
      if (!taken.has(r.id)) continue;
      const to = freeId(r.id, new Set([...taken, ...side.resources.map((x) => x.id)]));
      chapters = chapters.map((c) => ({ ...c, markdown: withResourceRenamed(c.markdown, r.id, to) }));
      const rewritten = new Map(renameResourceInResources(resources, r.id, to).map((x) => [x.resource.id, x.resource]));
      resources = resources.map((x) => (x.id === r.id ? { ...x, id: to } : (rewritten.get(x.id) ?? x)));
    }
    for (const r of resources) taken.add(r.id);
    for (const f of side.config.customFonts ?? []) if (!fonts.some((o) => o.name.toLowerCase() === f.name.toLowerCase())) fonts.push(f);
    allChapters.push(...chapters);
    allResources.push(...resources);
    out.resourceSources.push(...resources.map(() => index));
    out.numbers.push(...numbers);
    out.places.push(...places);
    out.sources.push(...chapters.map(() => input.name));
  }
  out.config = { ...config, ...(fonts.length > 0 ? { customFonts: fonts } : {}) };
  return out;
}
