// The round-trip importer's public shapes (#1395): what a corrected export
// brings back, and the report of every edit found in it.

import type { Resource } from '../../types/resources/resources.js';
import type { WordChapterInput } from '../semantic/types.js';
import type { ExportName } from '../anchors/types.js';

/** The book as it stands now, which the edits are merged into. */
export interface DocxEditSource {
  chapters: WordChapterInput[];
  resources?: Resource[];
}

/** An edit found in a `.docx` that came back from Word, and whether it
 *  applied. */
export interface DocxEdit {
  /** Chapter id of a Markdown edit. */
  chapter?: string;
  /** Resource of a caption, note, alt text or table cell edit. */
  resourceId?: string;
  /** `caption`, `note`, `alt`, `cell:<row>:<col>` or `label`. */
  field?: string;
  /** Range in the current text (the export-time text for a conflict that
   *  could not be carried over). */
  start: number;
  end: number;
  before: string;
  after: string;
  kind: 'text' | 'format' | 'paragraph' | 'tracked';
  status: 'applied' | 'conflict' | 'rejected';
  /** Why an edit did not apply. `ambiguous-heading-map` rejects edits to a
   *  heading with overlapping source claims in an early preview facsimile.
   *  `heading-attribute` protects the property when an edit would break
   *  its Markdown delimiters. A changed property name or delimiter in the
   *  live chapter can cause a `changed-since-export` conflict.
   *  `heading-copies` reports incompatible readings of one attribute
   *  in repeated logical paragraphs. Each distinct alternative is a
   *  conflict on the same exported range. The current value stays intact.
   *  `ambiguous-figure-map` protects a caption or note whose catalog
   *  address may refer to a Markdown override. `figure-copies` reports
   *  competing changes to a repeated caption or note. `figure-syntax`
   *  protects a caption or note whose enclosing markup would break.
   *  `callout-syntax`, `callout-copies`, and `ambiguous-callout-map`
   *  identify unsafe values, conflicting prints and unverifiable ranges
   *  for a box title or label.
   *  On an edit that did apply, something to know about
   *  it: `bookmark-unpaired`, a passage whose bookmark the editor took
   *  away, read as deleted because the text that stands around its place
   *  could not be told from text typed there (it comes in as added);
   *  `bookmark-placed`, a passage whose bookmark the editor took away,
   *  read from the text most like it among the unmarked text that stands
   *  around its place (the rest comes in as added). */
  reason?: string;
  /** An edit inside a printed citation (#1516): the keys of the works it
   *  cites (`simmons1991`, `a; b`). `reason` `citation`: a change to the
   *  text the processor writes from the bibliography (the author's name,
   *  the title, "Ibid."); `citation-part`: a change to a part the author
   *  wrote (a locator, a prefix, a suffix) that is printed otherwise than
   *  it is written, so it cannot go into the source as typed: `start`,
   *  `end` are that part's range in the source, `before` and `after` the
   *  part as printed and as corrected. */
  citation?: string;
  /** Which part the author wrote the edit is in: `prefix` ("see also"),
   *  `locator` ("346–47") or `suffix` ("emphasis added"). */
  citationPart?: 'prefix' | 'locator' | 'suffix';
}

/** A Word comment, with the text it was made on. */
export interface DocxComment {
  chapter?: string;
  resourceId?: string;
  /** Source range in the current text (-1 when the comment is not on
   *  exported text). */
  start: number;
  end: number;
  author?: string;
  text: string;
}

/**
 * Something the import has to say about the file as a whole (#1458).
 * `map-rebuilt`: the file came back without its export map (Google Docs
 * drops it) and the map was written again from the book. `book-changed`:
 * the book is not as it was when the file was exported, so the file was
 * compared with the book as it is now, and a change made in the book
 * since may read as an edit. `book-unverified`: a file written before the
 * exports said what the book was like; the same holds, unknown.
 * `writer-changed`: the file was written by another version of postext,
 * so its text was matched with the book's passage by passage.
 * `chapters-missing`: chapters the file was exported with are no longer
 * in the book.
 */
export interface DocxImportNote {
  code: 'map-rebuilt' | 'book-changed' | 'book-unverified' | 'writer-changed' | 'chapters-missing';
  /** `book-changed`: the chapters whose text changed (none: a resource
   *  or a setting did). */
  chapters?: string[];
  /** `book-changed` on a file that does not say what the book was like:
   *  the book changed, or the version of postext that writes it did. */
  unverified?: boolean;
  /** `book-changed`: passages of the book the file has no text for, and
   *  passages of the file the book no longer has; neither is touched.
   *  `chapters-missing`: how many chapters. */
  unplaced?: number;
  foreign?: number;
  count?: number;
}

/** What `applyDocxEdits` returns: the chapters and resources with the edits
 *  in, the edits and the comments. */
export interface DocxEditResult {
  /** The export the file is, by the name the user chose it by (#1517):
   *  `formatted` (the flow document with the book's design), `semantic`
   *  (content only) or `facsimile` (the pages, placed). */
  variant: ExportName;
  /** The writer that made the file, as its properties name it: the flow
   *  writer (`semantic`, whatever its design) or the page facsimile
   *  (`formatted`, its name before #1458). */
  writer: 'semantic' | 'formatted';
  /** The design of a flow document (absent in files written before
   *  #1458, and in the facsimile). */
  design?: 'book' | 'plain';
  exportId: string;
  /** Every chapter of the source, edits applied. */
  chapters: WordChapterInput[];
  /** Updated resources (deep copies) when a resource field changed. */
  resources?: Resource[];
  edits: DocxEdit[];
  comments: DocxComment[];
  changed: boolean;
  /** What to tell the user about the import as a whole. */
  notes?: DocxImportNote[];
}
