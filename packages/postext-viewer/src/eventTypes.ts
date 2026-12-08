/**
 * What the viewer tells of the pointer, the selection and the caret, and
 * a caret as a host gives it (#1764). Re-exported by `types.ts`.
 */
import type { CaretAffinity, CaretLine, TextRange, TextRect } from 'postext';

/** A point of a page under the pointer, and what is there. */
export interface ViewerPointerEvent {
  pageIndex: number;
  /** Sheet px. */
  x: number;
  y: number;
  /** The Markdown offset nearest the point, when there is text. */
  offset?: number;
  /** The chapter the offset counts in, on a carried page. */
  chapter?: number;
  blockId?: string;
  /** Ids of the marks under the point, the top one first. */
  annotations: string[];
  /**
   * The offset of the place in text nearest the point on its page, for a
   * point off the text too (a margin, the gap between two paragraphs, a
   * picture): where a caret put there would stand (`caretNear` of
   * `postext`). Absent on a page without text of this document. Worked
   * out when it is read.
   */
  readonly nearestOffset?: number;
  /** The side of `nearestOffset` the point is on, where a line wraps. */
  readonly nearestAffinity?: CaretAffinity;
  originalEvent: MouseEvent | PointerEvent;
}

/** An event the viewer acts on after its listeners ran, unless one of
 *  them refused it. */
export interface ViewerCancelable {
  /** Keep the viewer from doing what it would do next. */
  preventDefault(): void;
  readonly defaultPrevented: boolean;
}

/**
 * A press on a page (`pointerdown`), before the viewer acts on it.
 * `preventDefault()` makes the press the host's alone: the viewer starts
 * no selection, places no caret, and the click that ends it clears
 * nothing.
 */
export interface ViewerPressEvent extends ViewerPointerEvent, ViewerCancelable {
  /** 1 for a press, 2 for the second of a double click, 3 for the third
   *  of a triple click (within half a second and 5 CSS px of the last). */
  clicks: number;
}

/** A double click, before the viewer selects the word.
 *  `preventDefault()` leaves the selection as it is. */
export interface ViewerDoubleClickEvent extends ViewerPressEvent {
  /** The word there, when the viewer has the Markdown and there is one. */
  range: TextRange | null;
}

/** What changed a selection: the person's pointer, a key, or the host
 *  (`setSelection`, `setCaret`, `setDocument`). */
export type ViewerSource = 'pointer' | 'keyboard' | 'api';

export interface ViewerSelectionEvent {
  /** Null when nothing is selected. */
  range: TextRange | null;
  /** The Markdown in the range, when the viewer has it. */
  text: string;
  rects: TextRect[];
  /** Where the selection started and the end that moves: the range with
   *  its direction. The same offset when nothing is selected and the
   *  viewer holds a place (the last press, a caret); null when it holds
   *  none. */
  anchor: number | null;
  focus: number | null;
  source: ViewerSource;
  /** The page under the pointer, for a change the pointer made over a
   *  page. */
  pageIndex?: number;
}

/**
 * What the person asks the selection to become (`selectionrequest`),
 * before anything changes. In the default mode `preventDefault()` refuses
 * it; with `controlledSelection` the viewer changes nothing either way and
 * the host answers with `setSelection({ anchor, focus, affinity })`.
 */
export interface ViewerSelectionRequest extends ViewerCancelable {
  /** Null when the request is to hold no place at all (a click off the
   *  text in a viewer without a caret). */
  anchor: number | null;
  focus: number | null;
  affinity: CaretAffinity;
  /** The two in order; null when they are the same place. */
  range: TextRange | null;
  text: string;
  source: 'pointer' | 'keyboard';
  /** The gesture ended: the pointer was released, a word was double
   *  clicked, a key was pressed. False while a drag goes on. */
  final: boolean;
  pageIndex?: number;
  originalEvent?: Event;
}

/** A caret: where the selection started (`anchor`) and where it moves
 *  (`focus`), offsets in the Markdown; the same offset when nothing is
 *  selected. `affinity` is the side of the focus the caret stays with
 *  where a line wraps there (`CaretAffinity` of `postext`). */
export interface ViewerCaret {
  anchor: number;
  focus: number;
  affinity: CaretAffinity;
}

/** A caret as a host gives it: the anchor is the focus when absent, the
 *  affinity `'downstream'`. */
export interface CaretInput {
  anchor?: number;
  focus: number;
  affinity?: CaretAffinity;
}

export interface ViewerCaretEvent {
  /** Null when the viewer holds no place. */
  caret: ViewerCaret | null;
  source: ViewerSource;
  /** Where the caret is drawn (`caretRect` at its focus): a line across
   *  the text line, in sheet px. Null when it is on no page. */
  rect: CaretLine | null;
}
