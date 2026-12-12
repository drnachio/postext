// The book the BITS tests write (#2005): a preface and the contents, two
// parts of chapters with figures, a table, formulas, notes, citations and
// index marks, then the glossary, the works cited and the index. The
// figures and the table are the article fixture's.

// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import type { PostextConfig } from '../../types.js';

const read = readFile as (path: URL, encoding: 'utf8') => string;

export const BOOK_FILES = ['00-front.md', '01-water.md', '02-air.md', '03-back.md'];

export const BOOK_CHAPTERS = BOOK_FILES.map((file) => ({ id: file, markdown: read(new URL(`./book/${file}`, import.meta.url), 'utf8') }));

/** Chapters numbered 1, 2…, sections 1.1, 1.2…; the front and back
 *  matter's headings unnumbered (`book/config.json`, as `postext
 *  --config` reads it). */
export const BOOK_CONFIG = JSON.parse(read(new URL('./book/config.json', import.meta.url), 'utf8')) as PostextConfig;
