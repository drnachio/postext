// A sandbox project is a *book*: one shared configuration, font set and
// resource set, plus one markdown document per chapter. These types are the
// vocabulary shared by state, storage records and preset bundles.

import type { CitationContext } from 'postext';
import type { DocumentMetadata, LayoutContinuation, NumeralStyle, OutlineEntry, StoryJump } from 'postext';
import type { BundleStart } from 'postext/bundle';

/** Where a book starts when it is part of a longer one (#695): what its
 *  first chapter is laid out after (the pages before it, the numbering in
 *  effect, the heading counters, the open part). A bundle carries it as
 *  `preset.json`'s `start`; the Sandbox keeps it with the book and hands
 *  it to the planner. No panel edits it: it is data of the book. */
export type BookStart = BundleStart;

export interface Chapter {
  /** Stable across rename/reorder; unique across projects. Random for a
   *  new or cloned chapter; derived from the preset id and chapter file for
   *  a chapter a preset applies (`presetChapterId`), so re-applying the
   *  preset keeps the ids and the layout records keyed on them. */
  id: string;
  /** Shown in the UI only; never injected into the markdown. */
  title: string;
  markdown: string;
  createdAt: number;
  updatedAt: number;
}

/** What a viewer lays out: every chapter, as one continuous document
 *  (`'book'`), or just the active chapter, continued after the ones before
 *  it (`'chapter'`). The PDF tab and the canvas each keep their own scope;
 *  the HTML preview always shows the active chapter. */
export type LayoutScope = 'book' | 'chapter';

/** The book-shaped content slice shared by state, records and bundles. */
export interface BookContent {
  /** Book order; always at least one chapter. */
  chapters: Chapter[];
  /** One of `chapters[].id`. */
  activeChapterId: string;
  /** What the canvas lays out for this book (see {@link LayoutScope}).
   *  Absent means `'chapter'`. Kept with the book: a short novel reads as
   *  one document, a textbook one chapter at a time. */
  canvasScope?: LayoutScope;
  /** Where the book starts, when it holds part of a longer one (see
   *  {@link BookStart}). Absent: at page 1, with every counter at zero. */
  start?: BookStart;
  /** The Markdown of the book's print cover (#1669): a
   *  `:::frame{slot="…"}` per zone the cover fills (the back cover, the
   *  flaps, the front and the spine when they differ from the metadata),
   *  written as the bundle's `cover.md`. Absent: no cover text. */
  coverMarkdown?: string;
}

/** Where one chapter's text sits inside the composed document. */
export interface BookSegment {
  chapterId: string;
  /** Position in the composed book (0-based). */
  index: number;
  /** Book offset of the chapter's first character. */
  start: number;
  /** Exclusive; `end - start === chapter.markdown.length`. */
  end: number;
  /** 0-based book line of the chapter's first line. */
  lineStart: number;
  lineCount: number;
}

export interface ComposedBook {
  markdown: string;
  /** Book metadata (front matter of the first chapter), handed to the engine
   *  as `PostextContent.metadata` so it applies in chapter-only mode too. */
  metadata: DocumentMetadata;
  segments: BookSegment[];
  /** `'book'` when every chapter is included, else the one included id. */
  scope: 'book' | { only: string };
}

/** Where a chapter's pages sit in the book, derived from the chapter
 *  layouts (see {@link ChapterLayout}) of it and every chapter before it. */
export interface ChapterPages {
  /** 0-based index of the chapter's first content page in the book. */
  pageIndex: number;
  /** Numeric page value shown on that page (respects `startAt` and a
   *  `:::numbering` restart at the chapter's head). */
  pageNumberValue: number;
  /** Page-number format on that page (`upper-roman` front matter…). */
  pageNumberFormat: NumeralStyle;
  /** Numeric page value and format of the chapter's last page. */
  lastPageNumberValue: number;
  lastPageNumberFormat: NumeralStyle;
  /** Content pages (leading parity padding excluded). */
  pageCount: number;
}

export type BookPages = Record<string, ChapterPages>;

/** How a page of a chapter is numbered, in terms the record keeps valid
 *  when the chapters before it shift: `delta` pages after the number the
 *  chapter inherits (its first page's) while no `:::numbering{startAt=…}`
 *  restarts the count before the page, else the absolute `value` the
 *  restart set. */
export type ChapterPageNumber = { delta: number } | { value: number };

/** Where an outline entry of a chapter landed, in terms that stay valid
 *  when the chapters before it shift: the page's index within the chapter
 *  and how it is numbered (see {@link ChapterPageNumber}). */
export interface OutlinePage {
  /** 0-based index of the page among the chapter's own pages. */
  index: number;
  number: ChapterPageNumber;
  format: NumeralStyle;
}

/** Where an index mark, anchor or heading written in a story this chapter
 *  received from another one landed (#988), keyed as the sending chapter's
 *  outline entry is: `chapter` is its position in the book, `sourceStart`
 *  the offset of the thing in that chapter's body. */
export interface CarriedOutlinePage {
  chapter: number;
  kind: 'indexMark' | 'anchor' | 'heading';
  sourceStart: number;
  page: OutlinePage;
}

/** What the last layout of a chapter on its own recorded, with the inputs
 *  it was built from so a stale record is told from a current one. Page
 *  numbers are not part of the inputs: a chapter's page count only depends
 *  on the parity and format it starts with, so shifting the chapters before
 *  it keeps the record valid. Nor is the book outline a chapter printing
 *  the contents was laid out with: its pages hold while the contents' rows
 *  go stale (see {@link ChapterPlan.outlineStale}). Plain data: records
 *  persist with the book (storage, bundles) so reopening it needs no
 *  relayout, and the fingerprints (`layoutKeys.ts`) tell a current record
 *  from a stale one. */
export interface ChapterLayout {
  chapterId: string;
  markdown: string;
  /** `pagesConfigKeyOf` / `resourcesKeyOf` of the inputs, `layoutEngineKey` of
   *  the session that laid the chapter out. */
  configKey: string;
  resourcesKey: string;
  engine: string;
  /** {@link ChapterPlan.continuationKey} at build time. */
  continuationKey: string;
  pageCount: number;
  /** Pages at the start holding no content (parity padding before the
   *  chapter opener). */
  leadingBlankPages: number;
  /** How the first content page is numbered (see {@link ChapterPageNumber})
   *  and the format printed on it. */
  firstContentPageNumber: ChapterPageNumber;
  firstContentPageFormat: NumeralStyle;
  /** How the last page is numbered, so the next chapter's first number
   *  follows whatever numbering the chapter ends on. */
  lastPageNumber: ChapterPageNumber;
  /** Page-number format on the last page. */
  lastPageFormat: NumeralStyle;
  /** The number of the last line the chapter counted (`lineNumbers`,
   *  #621): `delta` from the number it inherited (or from `startAt − 1`
   *  when it inherited none), `value` when the count started again inside
   *  the chapter. Absent when line numbers are off. */
  lastLineNumber?: ChapterPageNumber;
  /** Calls generated by CSL, in addition to the notes in the source. */
  citationFootnotes?: number;
  /** The layout was made while the worker lacked a file its faces asked
   *  for (#757): its pages are a fallback's, not the chapter's. Held for
   *  the session so the chapters after it can be numbered meanwhile, never
   *  stored nor put in a bundle, and dropped when the faces arrive. */
  withoutFaces?: true;
  /** Why the TypeScript engine laid the chapter out in a session of the
   *  native one (#2805): kept, so that the notice survives a reload. */
  engineFallback?: string;
  /** The stories of the chapter that jump into a page of a later chapter
   *  (#943, `VDTDocument.pendingJumps`), and a fingerprint of them: the
   *  chapter that has the page is laid out with them, and goes stale when
   *  they change. Absent when none does. */
  jumps?: StoryJump[];
  jumpsKey?: string;
  /** Where each entry of the chapter's outline (its headings and parts, in
   *  the order `contentOutline` gives them from the text) landed; null for
   *  an entry that reached no page. The book's table of contents is
   *  assembled from these, placed on the current page chain. */
  outlinePages: (OutlinePage | null)[];
  /** Where the index marks, anchors and headings of the stories the chapter
   *  received landed (#988); the sending chapters' outline entries take
   *  their pages from here. Absent when it received none or they hold
   *  none. */
  carriedOutline?: CarriedOutlinePage[];
  /** {@link ChapterPlan.outlineKey} at build time: the book outline a
   *  chapter printing the contents was laid out with (`''` otherwise). */
  outlineKey: string;
}

/** The part a chapter belongs to (`:::part{number="…" title="…"}`). */
export interface ChapterPart {
  number: string;
  title: string;
}

/** How one chapter is laid out on its own, continued after the chapters
 *  before it. */
export interface ChapterPlan {
  chapterId: string;
  index: number;
  /** The chapter's number: the ordinal of its first numbered level-1
   *  heading, counted over the book. Null when it opens no numbered
   *  chapter — the front matter (headings styled `numbered: false`) or a
   *  chapter without a level-1 heading. */
  number: number | null;
  /** The part the chapter belongs to: the one open at its first level-1
   *  heading (a part fence at its start, else the part inherited from the
   *  chapters before it; a chapter without a heading, the last part it
   *  opens). Absent in a book without parts, and for the chapters before
   *  the first part. */
  part?: ChapterPart;
  /** What the engine inherits. `undefined` for the first chapter (a
   *  self-contained document) unless the book says where it starts
   *  ({@link BookStart}), which is then what its first chapter inherits;
   *  the counters alone while the pages of a
   *  preceding chapter are still unknown, with one page before it and the
   *  numbering one on when the chapter opens with a heading that breaks to
   *  an even page (`opensOnEvenPage`). When the configuration prints
   *  `{bookTotalPages}` and every chapter is paginated, every chapter — the
   *  first one too — also gets the book's page count (`bookPageCount`),
   *  which is not part of {@link continuationKey}: it moves no page. */
  continuation: LayoutContinuation | undefined;
  /** Part of the inherited footnote count supplied by preceding layouts.
   *  A fresh print chain replaces it with the count it actually gets. */
  citationFootnotesBefore?: number;
  /** Whether `continuation` carries the page fields (offset and numbering)
   *  — false while a preceding chapter still has no current layout. */
  paginated: boolean;
  /** Fingerprint of everything the chapter's page count depends on besides
   *  its own text, config and resources: the counters it inherits, the
   *  parity of its first page and the page-number format it starts with. */
  continuationKey: string;
  /** The `id` of every page fence of the chapters after this one, with the
   *  position of the chapter that has it (`content.laterPageIds`, #943):
   *  only for a chapter with composed pages in a book whose configuration
   *  sends a story to a page by its id. */
  laterPageIds?: Record<string, number>;
  /** The book's outline, handed to the engine as `content.outline` — only
   *  for a chapter printing the contents (`:::toc`), which depends on the
   *  headings and pages of every chapter, or the index (`:::index`), which
   *  depends on the index marks and pages of every chapter. */
  outline?: OutlineEntry[];
  /** The chapter's share of the book's citations (#272), handed to the
   *  engine as `content.citations`; absent when the book cites nothing. */
  citations?: CitationContext;
  /** Fingerprint of `outline` (`''` when the chapter prints no contents),
   *  and of `citations`. */
  outlineKey: string;
  /** The current layout record, when one matches every input its pages
   *  depend on (text, configuration, resources, engine, what it inherits). */
  layout: ChapterLayout | null;
  /** True when `layout` was built with another book outline than the
   *  current one: the chapter's pages are known and the chapters after it
   *  stay paginated, but its contents print outdated rows until it is laid
   *  out again. Only a chapter printing the contents can be stale. */
  outlineStale: boolean;
}

export interface BookPlan {
  chapters: ChapterPlan[];
  byId: Record<string, ChapterPlan>;
  /** Pages of every chapter whose layout (and its predecessors') is known. */
  bookPages: BookPages;
  /** The chapter to lay out next in the background: the first one whose
   *  pages are unknown, in book order — else, once every chapter is
   *  paginated, the first one whose contents are stale
   *  ({@link ChapterPlan.outlineStale}). Null when nothing is left. */
  pendingChapterId: string | null;
}
