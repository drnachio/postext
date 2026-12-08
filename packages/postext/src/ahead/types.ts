// The edited paragraph laid out ahead of the build (#1792): what a host
// gives and what it gets.
import type { PostextConfig, PostextContent } from '../types.js';
import type { BoundingBox, VDTDocument } from '../vdt.js';
import type { MeasurementCache } from '../measure/index.js';

/** A change to the Markdown a document was laid out from: the text from
 *  `start` to `end` replaced by `text`. */
export interface SourceEdit {
  start: number;
  end: number;
  text: string;
}

/** Why an edit was not laid out ahead (`LayoutAheadResult.refused`):
 *
 *  - `edit`: it is in the front matter, or holds a carriage return;
 *  - `paragraph`: it is not inside one paragraph, list item or quotation of
 *    the document's flow, nor inside a heading or an exercise the whole
 *    build lays out;
 *  - `lever`: the paragraph was set a line longer or shorter to level a
 *    column, and laid out alone with that lever it does not come out as
 *    the document has it, or no longer gains or loses the line after the
 *    edit; or it was not, and the edit changes whether it can take the
 *    line its column may ask of it (the build may move a lever);
 *  - `alone`: laid out alone, the paragraph does not come out as the
 *    document has it (it wraps a picture, it stands in a frame, its text
 *    depends on the rest of the chapter);
 *  - `structure`: after the edit the text is no longer that one paragraph
 *    (a marker typed at its start), or Enter or a join is in a list (the
 *    items after it are numbered again);
 *  - `lines`: its lines are not as many, or as tall, as they were;
 *  - `column`: a line that ends a column would change how it ends, or a
 *    note's call would move to another column;
 *  - `pages`: Enter or a join (#1843) would move lines into another column
 *    or page, or bring some back from one, or its page holds what reads
 *    where the lines of the column stand (a float, a note, a number in
 *    the margin); and no whole build is made (`budget` 0, or a book in
 *    several chapter styles);
 *  - `budget`: Enter or a join that its column cannot take, a letter its
 *    paragraph cannot take in place (#1846), or a letter in a heading
 *    (#1856) or an exercise (#1860), in a chapter whose whole build
 *    is not known to fit `budget` (none was timed yet, or the last few,
 *    times the chapter's pages, overrun it), or would not set the text as
 *    the worker does yet (a formula or a score, before the engine that
 *    sets it runs on this thread).
 *
 *  Enter and a join that are refused in their column, a letter refused in
 *  its paragraph for `lines`, `lever` or `column`, and a letter in a
 *  heading (its title's typed spaces included, #1856) or in an exercise
 *  (its statement, options, pairs and bank, #1860) are laid out by a
 *  build of the whole chapter when that build fits `budget`: the reason
 *  given is then `budget`, or the column's or the paragraph's when no
 *  whole build is made. */
export type LayoutAheadRefusal = 'edit' | 'paragraph' | 'lever' | 'alone' | 'structure' | 'lines' | 'column' | 'pages' | 'budget';

export interface LayoutAheadOptions {
  /** What the document is laid out from, apart from its Markdown: the
   *  resources, the continuation, the editing layout… as given to the
   *  build. */
  content?: Omit<PostextContent, 'markdown'>;
  config?: PostextConfig;
  /** The measurements kept between edits. One is made when absent. */
  cache?: MeasurementCache;
  /**
   * The milliseconds Enter or a join (#1843) may spend building the whole
   * chapter here when it changes more than its column, and a letter when
   * it changes more than its paragraph's lines (#1846) or is typed in a
   * heading (#1856) or an exercise (#1860): the build of the
   * text after the key on this thread, as the worker will build it. Each
   * such build is timed, and the next is made only when the median of the
   * last few (the time per page, times the chapter's pages) fits; the
   * first are timed when the host readies the caret's paragraph while idle
   * (an edit that changes nothing). Enter or a join whose build would not
   * fit, and that its column cannot take, is refused before anything is
   * laid out and waits for the worker (`budget`); so is a letter in a
   * paragraph the document shows a lever on, a letter in a heading or an
   * exercise, and
   * any other letter once its paragraph has refused it. The maths engine and the music engraver
   * are started on this thread when the chapter needs them, as the worker
   * starts them, and no whole build is made until they run. A letter its
   * paragraph takes is laid out there, never by a whole build. Default 14,
   * a build and its painting within the frame of the key; lower it where
   * the page's thread is slow or has other work in the frame. 0: never.
   */
  budget?: number;
}

/** An area of a page to paint again, in page coordinates. */
export interface LayoutAheadPaint {
  pageIndex: number;
  box: BoundingBox;
  /**
   * A move (#1848): the area holds what the painting before held at
   * another place, of the same page or of another one, as large as `box`
   * at (`x`, `y`) on page `pageIndex` of the document painted before. A
   * painter that keeps the paintings before may copy those pixels in
   * place of painting the area (`paintPageAreas`); one that does not
   * paints the area as any other. The areas of a page not named stand as
   * they were painted.
   */
  from?: { pageIndex: number; x: number; y: number };
}

/** An edit laid out ahead: the document with the paragraph's new lines,
 *  or why there is none. */
export type LayoutAheadResult =
  | {
      /** The document after the edit: the paragraph's blocks and their
       *  pages are new objects, as is everything that names a place in the
       *  source after the edit; the rest is the document's own. */
      document: VDTDocument;
      /** The Markdown after the edit. */
      markdown: string;
      /** What changed on the pages. */
      paint: LayoutAheadPaint[];
      /** Enter, a join or a letter laid out by a build of the whole chapter
       *  on this thread (`budget`), not in its column or paragraph alone. */
      whole?: true;
      refused?: undefined;
    }
  | { document: null; refused: LayoutAheadRefusal; markdown?: undefined; paint?: undefined; whole?: undefined };

export interface LayoutAhead {
  /**
   * `document`, laid out from `markdown`, after `edit`: when the edit is
   * inside one paragraph that keeps its lines' count and height, the
   * document with that paragraph's new lines. Enter and the key that joins
   * two paragraphs (an edit that puts a line feed in or takes one out,
   * #1843) give the document with the paragraphs they touch laid out again
   * and what follows in their column moved, when the column still holds it
   * all. A letter its paragraph cannot take in place (a line more or
   * fewer, a balancing lever that may move, a column that would end
   * otherwise, #1846), and Enter or a join its column cannot take, give
   * the document built whole here when that build fits `budget`
   * (`whole`), painted where its pages differ from those of `document`.
   * Nothing is guessed: any other edit is refused, and the host waits for
   * the build.
   *
   * A forecast, not the layout: the build of the same text is what the
   * page shows in the end.
   *
   * An edit that changes nothing (`start` equal to `end`, no text) gives
   * `document` back, and readies the paragraph at `start` for the keys to
   * come: called where the caret was put, when the host is idle, it makes
   * the first key there as quick as the ones after it, and times a whole
   * build of the chapter for the keys that need one (`budget`).
   */
  edit(document: VDTDocument, markdown: string, edit: SourceEdit): LayoutAheadResult;
  /**
   * Why `edit` would be refused, when the document alone tells it, without
   * laying anything out; `undefined` when `edit` may be laid out ahead. For
   * a host that asks for a frame before a key's layout: a key that waits
   * for the build need not ask for one, which would hold the build's
   * answer back until that frame is done.
   */
  declines(document: VDTDocument, markdown: string, edit: SourceEdit): LayoutAheadRefusal | undefined;
}
