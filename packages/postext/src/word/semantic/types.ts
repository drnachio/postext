// Shared input of the Word writers (#1390, #1392) and the importer (#1395).

import type { LayoutContinuation, PostextConfig, Resource } from '../../types.js';
import type { ExportTrace } from '../anchors/trace.js';
import type { ExportMap } from '../anchors/types.js';
import type { WordFontPlan } from '../fonts/types.js';

/** One chapter of the book as the writers take it: its id (Sandbox
 *  chapter id or CLI file name), its title and its whole Markdown file,
 *  front matter included. */
export interface WordChapterInput {
  id: string;
  title?: string;
  markdown: string;
}

/** Where a book that continues a longer one starts: its heading counters
 *  and page numbering. */
export type BookStart = Pick<LayoutContinuation, 'headings' | 'pageNumbering'>;

/** Something `semanticDocx` had to set differently from the book. */
export interface SemanticWarning {
  code: string;
  message: string;
  chapter?: string;
}

/** Options of `semanticDocx`: the chapters, design, resources, fonts and
 *  metadata. */
export interface SemanticDocxOptions {
  chapters: WordChapterInput[];
  config: PostextConfig;
  /** How the document looks (#1458). `book` (default): the book's design
   *  as far as Word allows: page, columns, fonts, openers, boxes, running
   *  heads. `plain`: content only, a neutral page and neutral styles whose
   *  names still say what each paragraph is, for correcting the words. */
  design?: SemanticDesign;
  resources?: Resource[];
  resourceBytes?: (fileId: string) => Uint8Array | undefined;
  rasterizeSvg?: (svg: string, widthPx: number, heightPx: number) => Promise<Uint8Array | undefined>;
  fonts?: WordFontPlan;
  title?: string;
  author?: string;
  /** ISO timestamp: a fixed value makes the output byte-identical. */
  date?: string;
  exportId?: string;
  /** Where the book starts when it continues a longer one (`preset.json`'s
   *  `start`): the heading counters its first chapter counts on from and
   *  the page numbering in effect. */
  start?: BookStart;
  onWarning?: (w: SemanticWarning) => void;
}

/** The look of the flow document: the book's design, or content only. */
export type SemanticDesign = 'book' | 'plain';

/** What the writer leaves of an export besides the file: its map, and the
 *  trace the file's custom properties carry (`anchors/trace.ts`). */
export interface SemanticExportMap {
  map: ExportMap;
  trace: ExportTrace;
  /** The XML of the text parts as written: the body's content, each
   *  note, the style definitions. */
  parts: { body: string; footnotes: readonly string[]; styles: string };
}
