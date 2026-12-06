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
 *  - `edit`: not a change inside one line of text (it holds a line feed, or
 *    it is in the front matter);
 *  - `paragraph`: it is not inside one paragraph, list item or quotation of
 *    the document's flow;
 *  - `lever`: the paragraph was set a line longer or shorter to level a
 *    column, and laid out alone with that lever it does not come out as
 *    the document has it, or no longer gains or loses the line after the
 *    edit; or it was not, and the edit changes whether it can take the
 *    line its column may ask of it (the build may move a lever);
 *  - `alone`: laid out alone, the paragraph does not come out as the
 *    document has it (it wraps a picture, it stands in a frame, its text
 *    depends on the rest of the chapter);
 *  - `structure`: after the edit the text is no longer that one paragraph
 *    (a marker typed at its start);
 *  - `lines`: its lines are not as many, or as tall, as they were;
 *  - `column`: a line that ends a column would change how it ends, or a
 *    note's call would move to another column. */
export type LayoutAheadRefusal = 'edit' | 'paragraph' | 'lever' | 'alone' | 'structure' | 'lines' | 'column';

export interface LayoutAheadOptions {
  /** What the document is laid out from, apart from its Markdown: the
   *  resources, the continuation, the editing layout… as given to the
   *  build. */
  content?: Omit<PostextContent, 'markdown'>;
  config?: PostextConfig;
  /** The measurements kept between edits. One is made when absent. */
  cache?: MeasurementCache;
}

/** An area of a page to paint again, in page coordinates. */
export interface LayoutAheadPaint {
  pageIndex: number;
  box: BoundingBox;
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
      refused?: undefined;
    }
  | { document: null; refused: LayoutAheadRefusal; markdown?: undefined; paint?: undefined };

export interface LayoutAhead {
  /**
   * `document`, laid out from `markdown`, after `edit`: when the edit is
   * inside one paragraph that keeps its lines' count and height, the
   * document with that paragraph's new lines. Nothing is guessed: any
   * other edit is refused, and the host waits for the build.
   *
   * A forecast, not the layout: the build of the same text is what the
   * page shows in the end.
   *
   * An edit that changes nothing (`start` equal to `end`, no text) gives
   * `document` back, and readies the paragraph at `start` for the keys to
   * come: called where the caret was put, when the host is idle, it makes
   * the first key there as quick as the ones after it.
   */
  edit(document: VDTDocument, markdown: string, edit: SourceEdit): LayoutAheadResult;
}
